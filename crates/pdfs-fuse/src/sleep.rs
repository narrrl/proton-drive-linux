//! Answer every request parked on the network before the system sleeps.
//!
//! A suspend freezes `user.slice`, and the daemon with it. A program waiting on
//! the mount sits in an uninterruptible FUSE wait, so the freezer cannot stop
//! it, and the suspend aborts. NetworkManager takes the link down in the same
//! second the suspend starts, so a read in flight then has no way to finish,
//! and the daemon, frozen, cannot fail it either. The laptop retried 50 times
//! in one night and stayed awake with the lid closed (`docs/BUGS.md` B311,
//! issue #236).
//!
//! So the daemon holds a logind *delay* inhibitor for sleep and listens for
//! `PrepareForSleep`. When the system is about to sleep it closes the [`GATE`]:
//! every remote call a handler waits on ([`crate::link::bounded_by`]) and every
//! read fetch gives up at once, as if the link had dropped, and handlers take
//! their offline paths. Once the FUSE workers are idle, or after
//! [`SETTLE_MAX`], it lets go of the lock and the suspend goes ahead. On
//! resume it opens the gate and takes a new lock; the link probe brings the
//! mount back online as after any outage.
//!
//! Without a system bus or logind nothing happens, as in `inhibit.rs`.

use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use dbus::blocking::Connection;
use dbus::message::MatchRule;
use tokio::sync::watch;
use tracing::{debug, info, warn};

use crate::Core;
use crate::systemd;

/// How long the daemon waits for its FUSE workers to finish before it lets the
/// suspend go ahead. Under logind's default `InhibitDelayMaxSec` of 5 s, past
/// which logind goes ahead without us.
const SETTLE_MAX: Duration = Duration::from_secs(3);

/// How often the workers are looked at while settling.
const SETTLE_POLL: Duration = Duration::from_millis(50);

/// How long the watchdog may go without a ping across a sleep. A failed
/// suspend keeps the daemon frozen for a minute of cgroup freeze plus 20 s per
/// kernel attempt, past the unit's two minutes.
const SLEEP_WATCHDOG: Duration = Duration::from_secs(600);

/// How long a D-Bus call to logind may take.
const DBUS_TIMEOUT: Duration = Duration::from_secs(5);

/// How long one turn of the listener waits for a message before it checks for
/// shutdown.
const TURN: Duration = Duration::from_secs(1);

/// Delay before connecting again after the system bus went away, doubled up to
/// [`RECONNECT_MAX`].
const RECONNECT_MIN: Duration = Duration::from_secs(5);
const RECONNECT_MAX: Duration = Duration::from_secs(60);

/// Whether the system is going to sleep. Closed by [`enter`](Gate::enter),
/// opened by [`leave`](Gate::leave).
pub(crate) struct Gate {
    sleeping: AtomicBool,
    changed: watch::Sender<bool>,
}

/// The process's gate: a suspend affects every mount the daemon serves.
pub(crate) static GATE: LazyLock<Gate> = LazyLock::new(Gate::new);

impl Gate {
    pub(crate) fn new() -> Self {
        Self {
            sleeping: AtomicBool::new(false),
            changed: watch::Sender::new(false),
        }
    }

    /// Whether the system is going to sleep.
    pub(crate) fn is_sleeping(&self) -> bool {
        self.sleeping.load(Ordering::Acquire)
    }

    /// Resolve once the system is going to sleep: at once if it already is.
    /// Cancel-safe.
    pub(crate) async fn entered(&self) {
        let mut changed = self.changed.subscribe();
        // `wait_for` looks at the current value first, so a sleep that began
        // before the subscription is not missed.
        let _ = changed.wait_for(|sleeping| *sleeping).await;
    }

    /// The system is going to sleep: fail every wait on the network.
    pub(crate) fn enter(&self) {
        self.sleeping.store(true, Ordering::Release);
        self.changed.send_replace(true);
    }

    /// The system is awake again.
    pub(crate) fn leave(&self) {
        self.sleeping.store(false, Ordering::Release);
        self.changed.send_replace(false);
    }
}

/// Whether the system is going to sleep.
pub(crate) fn is_sleeping() -> bool {
    GATE.is_sleeping()
}

/// Run until the daemon stops, holding a sleep delay lock and answering
/// `PrepareForSleep`.
pub(crate) fn run(core: &Core) {
    let mut backoff = RECONNECT_MIN;
    loop {
        match listen(core) {
            Ok(()) => return,
            Err(Unavailable(error)) => {
                debug!(%error, "no logind on the system bus; not watching for sleep");
                return;
            }
            Err(Lost(error)) => {
                warn!(%error, "lost the system bus while watching for sleep; connecting again");
            }
        }
        // A sleep announced while disconnected cannot be answered; do not leave
        // the gate closed for good.
        if GATE.is_sleeping() {
            wake(core);
        }
        if !core.shutdown.sleep(backoff) {
            return;
        }
        backoff = (backoff * 2).min(RECONNECT_MAX);
    }
}

/// Why [`listen`] returned before shutdown.
enum Failure {
    /// No system bus or logind to start with: nothing to do.
    Unavailable(dbus::Error),
    /// The connection worked and then failed: try again later.
    Lost(dbus::Error),
}
use Failure::{Lost, Unavailable};

/// Connect, take the lock, and answer sleeps until shutdown.
fn listen(core: &Core) -> Result<(), Failure> {
    let conn = Connection::new_system().map_err(Unavailable)?;
    let (tx, rx) = mpsc::channel::<bool>();
    let rule = MatchRule::new_signal("org.freedesktop.login1.Manager", "PrepareForSleep");
    conn.add_match(rule, move |(start,): (bool,), _, _| {
        let _ = tx.send(start);
        true
    })
    .map_err(Unavailable)?;
    let mut lock = Some(inhibit(&conn).map_err(Unavailable)?);
    debug!("holding a sleep delay lock");

    loop {
        if core.shutdown.is_stopping() {
            return Ok(());
        }
        conn.process(TURN).map_err(Lost)?;
        while let Ok(start) = rx.try_recv() {
            if start {
                // Drop the lock only once the parked requests are answered;
                // dropping it is what lets the suspend go ahead.
                settle(core);
                lock = None;
            } else {
                wake(core);
                if lock.is_none() {
                    lock = Some(inhibit(&conn).map_err(Lost)?);
                }
            }
        }
    }
}

/// Take a sleep delay lock. Closing the descriptor releases it.
fn inhibit(conn: &Connection) -> Result<dbus::arg::OwnedFd, dbus::Error> {
    let login1 = conn.with_proxy(
        "org.freedesktop.login1",
        "/org/freedesktop/login1",
        DBUS_TIMEOUT,
    );
    let (fd,): (dbus::arg::OwnedFd,) = login1.method_call(
        "org.freedesktop.login1.Manager",
        "Inhibit",
        (
            "sleep",
            "Proton Drive",
            "Answering open files before sleep",
            "delay",
        ),
    )?;
    Ok(fd)
}

/// The system is about to sleep: close the gate, and give the workers until
/// [`SETTLE_MAX`] to answer what they hold.
fn settle(core: &Core) {
    let started = Instant::now();
    GATE.enter();
    systemd::stretch_watchdog(SLEEP_WATCHDOG);
    core.mark_offline("suspend", &"the system is going to sleep");
    core.link.wake();
    let busy = wait_idle(|| core.workers.busy(), SETTLE_MAX, SETTLE_POLL);
    if busy == 0 {
        info!(
            ms = started.elapsed().as_millis() as u64,
            "system is going to sleep; requests answered"
        );
    } else {
        warn!(
            busy,
            "system is going to sleep with FUSE workers still busy"
        );
    }
}

/// The system is awake: open the gate. The link probe brings the mount back
/// online.
fn wake(core: &Core) {
    GATE.leave();
    core.link.wake();
    systemd::restore_watchdog();
    info!("system woke up");
}

/// Poll `busy` until it reports zero or `budget` runs out. Returns the last
/// count.
fn wait_idle(busy: impl Fn() -> usize, budget: Duration, every: Duration) -> usize {
    let deadline = Instant::now() + budget;
    loop {
        let now = busy();
        if now == 0 || Instant::now() >= deadline {
            return now;
        }
        std::thread::sleep(every);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::AtomicUsize;

    #[tokio::test]
    async fn entered_resolves_when_the_gate_closes() {
        let gate = Arc::new(Gate::new());
        let waiter = tokio::spawn({
            let gate = gate.clone();
            async move { gate.entered().await }
        });
        tokio::task::yield_now().await;
        assert!(!waiter.is_finished());
        gate.enter();
        tokio::time::timeout(Duration::from_secs(1), waiter)
            .await
            .expect("entered resolves")
            .unwrap();
    }

    #[tokio::test]
    async fn a_closed_gate_resolves_at_once() {
        let gate = Gate::new();
        gate.enter();
        tokio::time::timeout(Duration::from_millis(100), gate.entered())
            .await
            .expect("already sleeping");
    }

    #[tokio::test]
    async fn leaving_opens_the_gate_again() {
        let gate = Gate::new();
        gate.enter();
        gate.leave();
        assert!(!gate.is_sleeping());
        assert!(
            tokio::time::timeout(Duration::from_millis(50), gate.entered())
                .await
                .is_err()
        );
    }

    /// Needs a system bus with logind: `cargo test -p pdfs-fuse -- --ignored
    /// takes_a_sleep_delay_lock`.
    #[test]
    #[ignore = "needs logind on the system bus"]
    fn takes_a_sleep_delay_lock() {
        let conn = Connection::new_system().expect("system bus");
        let _lock = inhibit(&conn).expect("logind grants a delay lock");
        let listed = std::process::Command::new("systemd-inhibit")
            .arg("--list")
            .output()
            .expect("systemd-inhibit");
        let listed = String::from_utf8_lossy(&listed.stdout);
        assert!(
            listed.lines().any(|line| line.contains("Proton Drive")
                && line.contains("sleep")
                && line.contains("delay")),
            "{listed}"
        );
    }

    #[test]
    fn settling_stops_when_the_workers_are_idle() {
        let left = AtomicUsize::new(3);
        let busy = || left.fetch_sub(1, Ordering::Relaxed).saturating_sub(1);
        let started = Instant::now();
        assert_eq!(
            wait_idle(busy, Duration::from_secs(5), Duration::from_millis(1)),
            0
        );
        assert!(started.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn settling_gives_up_after_its_budget() {
        let started = Instant::now();
        assert_eq!(
            wait_idle(|| 2, Duration::from_millis(30), Duration::from_millis(5)),
            2
        );
        assert!(started.elapsed() >= Duration::from_millis(30));
    }
}
