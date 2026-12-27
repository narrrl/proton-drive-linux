//! Noticing that the network went away mid-session, and that it came back.
//!
//! The mount used to learn it was offline only at startup: a daemon that had
//! connected once kept `online` true for the rest of its life, so a Wi-Fi drop
//! turned every create, mkdir, delete and rename into a two-minute wait for an
//! `EIO`, while the queue that exists for exactly this sat unused. Now any
//! remote call a handler waits on reports a failure to reach Proton through
//! [`Core::lost_link`], which flips the mount offline; the handler then takes its
//! queued path, and the probe thread here flips it back when Proton answers.

use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use parking_lot::{Condvar, Mutex};
use pdfs_core::error::session_revoked;
use proton_drive_rs::proton_sdk::api::ResponseCode;
use proton_drive_rs::proton_sdk::error::{ProtonApiError, ProtonError};
use tracing::{debug, info, warn};

use std::sync::Arc;

use pdfs_core::shutdown::Shutdown;
use pdfs_drive::DriveApi;

use crate::{Core, ONLINE_PROBE_MAX, ONLINE_PROBE_MIN};

/// How long a remote call a FUSE handler is waiting on may take before the link
/// is treated as down.
///
/// The SDK's own budget for one request is four attempts of up to 30 seconds
/// each, so a dead link held the caller for about two minutes. A metadata call
/// that has had no answer in 20 seconds is not going to be one the user wants to
/// keep waiting for; queueing the change is the better answer.
pub(crate) const INTERACTIVE_CALL_TIMEOUT: Duration = Duration::from_secs(20);

/// How long a mount thread waits on a remote read that answers a batch: a
/// chunk of file sizes, or the list of shares. Longer than an interactive call,
/// since its answer grows with the batch, but well short of the SDK's own retry
/// budget, which held a worker for minutes on a stalled link
/// (`docs/BUGS.md` B220).
pub(crate) const BATCH_CALL_TIMEOUT: Duration = Duration::from_secs(60);

/// How long one probe may wait for an answer. A probe is a single small request,
/// and a probe stuck in the SDK's retry budget would delay noticing the link is
/// back by as long as it waits.
const PROBE_TIMEOUT: Duration = Duration::from_secs(10);

/// First delay between probes after a drop seen mid-session, and the ceiling it
/// doubles to while the outage is young. A blip should end in seconds, not in
/// the minutes [`ONLINE_PROBE_MAX`] allows.
const PROBE_AFTER_DROP: Duration = Duration::from_secs(2);
const PROBE_YOUNG_MAX: Duration = Duration::from_secs(30);
/// How long an outage counts as young. Past it the probe backs off to
/// [`ONLINE_PROBE_MAX`], because a laptop can sit offline for days and each
/// probe is a real API round trip.
const YOUNG_OUTAGE: Duration = Duration::from_secs(10 * 60);

/// How often the idle probe thread checks for teardown while the link is up.
const IDLE_CHECK: Duration = Duration::from_secs(1);

/// The shared half of the online flag: when the link went down, and a condvar
/// that fires on every change so waiters need not poll.
#[derive(Default)]
pub(crate) struct Link {
    /// False while the API is unreachable and we are serving the cached tree.
    /// Set by the probe thread; read by front-ends through
    /// `Response::Status` so the UI can say so rather than leaving the user to
    /// infer it from a wall of EIO.
    online: AtomicBool,
    lost_at: Mutex<Option<Instant>>,
    changed: Condvar,
    /// Folders listed from the DB alone while offline, to relist once back.
    pub(crate) stale_listings: Mutex<std::collections::HashSet<u64>>,
    /// Proton refused the session itself ([`session_revoked`]). The mount is
    /// offline then, but no probe brings it back: only a new login does, and
    /// that restarts the daemon. Read by front-ends through `Response::Status`,
    /// so they can ask the user to sign in again rather than say "offline".
    pub(crate) session_expired: AtomicBool,
    /// Proton refused the session, but only because another process rotated
    /// it (`pdfs unlock`): the keyring holds the live tokens. The mount loop
    /// ends the mount for the daemon to mount again from the keyring.
    pub(crate) resume_stored: AtomicBool,
    /// Proton answered the root lookup, but with an error no connection fixes,
    /// such as a key that does not decrypt. Read by front-ends through
    /// `Response::Status`, so they show the error rather than "offline".
    root_error: Mutex<Option<String>>,
}

impl Link {
    /// The link of a mount that comes up online or from the cache, with
    /// Proton refusing its session or its root, or not.
    pub(crate) fn starting(
        online: bool,
        session_expired: bool,
        root_error: Option<String>,
    ) -> Self {
        Self {
            online: AtomicBool::new(online),
            session_expired: AtomicBool::new(session_expired),
            root_error: Mutex::new(root_error),
            ..Default::default()
        }
    }

    /// Why Proton's answer could not open the root, while it cannot.
    pub(crate) fn root_error(&self) -> Option<String> {
        self.root_error.lock().clone()
    }

    /// Record why the root cannot be opened, or that it can. Returns whether
    /// that changed, so each new error is logged once.
    fn set_root_error(&self, error: Option<String>) -> bool {
        let mut current = self.root_error.lock();
        let changed = *current != error;
        *current = error;
        changed
    }

    /// Whether the mount currently believes Proton is reachable.
    pub(crate) fn is_online(&self) -> bool {
        self.online.load(Ordering::Relaxed)
    }

    /// Whether Proton refused the session itself, so the mount stays offline
    /// until the user signs in again.
    pub(crate) fn session_expired(&self) -> bool {
        self.session_expired.load(Ordering::Relaxed)
    }

    /// Flip the mount offline and wake the probe. Only the first caller of an
    /// outage logs it; the rest are the same outage.
    pub(crate) fn go_offline(&self, what: &str, error: &dyn std::fmt::Display) {
        let mut lost_at = self.lost_at.lock();
        if self.online.swap(false, Ordering::Relaxed) {
            *lost_at = Some(Instant::now());
            warn!(during = what, %error,
                  "lost the connection to Proton; queueing changes until it returns");
            self.changed.notify_all();
        }
    }

    /// Flip the mount back online and wake everything waiting for it.
    fn go_online(&self) {
        let mut lost_at = self.lost_at.lock();
        self.online.store(true, Ordering::Relaxed);
        match lost_at.take() {
            Some(since) => {
                info!(
                    offline_secs = since.elapsed().as_secs(),
                    "connection to Proton is back"
                )
            }
            None => info!("back online"),
        }
        self.changed.notify_all();
    }

    /// Wait up to `budget` for the link to come back. Returns whether it is up.
    ///
    /// Gives up at once while the system is going to sleep: a caller parked
    /// here across the freeze would abort the suspend (`docs/BUGS.md` B311).
    pub(crate) fn wait_online(&self, budget: Duration, shutdown: &Shutdown) -> bool {
        let deadline = Instant::now() + budget;
        let mut lost_at = self.lost_at.lock();
        while !self.is_online() {
            if shutdown.is_stopping()
                || crate::sleep::is_sleeping()
                || self.changed.wait_until(&mut lost_at, deadline).timed_out()
            {
                return self.is_online();
            }
        }
        true
    }

    /// Wake every thread waiting on the link, so it looks again: the system
    /// is going to sleep, or woke up.
    pub(crate) fn wake(&self) {
        let _guard = self.lost_at.lock();
        self.changed.notify_all();
    }

    /// Wait while the link is up. Returns `false` if the daemon is stopping.
    fn wait_offline(&self, shutdown: &Shutdown) -> bool {
        let mut lost_at = self.lost_at.lock();
        while self.is_online() {
            if shutdown.is_stopping() {
                return false;
            }
            self.changed.wait_for(&mut lost_at, IDLE_CHECK);
        }
        true
    }

    /// When the current outage began, if the link is down.
    fn lost_at(&self) -> Option<Instant> {
        *self.lost_at.lock()
    }
}

pub(crate) use pdfs_drive::is_network_error;

/// Whether Proton could not answer `e`'s call now, but may later without
/// anything changing here: no network, or Proton reached but busy or down
/// (429, a 5xx). The mount stays offline then and keeps probing; any other
/// answer is one that no wait fixes (B267).
pub(crate) fn answer_can_come_later(e: &ProtonError) -> bool {
    is_network_error(e)
        || matches!(e, ProtonError::Api(api)
        if api.http_status == 429
            || api.http_status >= 500
            || matches!(
                api.code,
                ResponseCode::TooManyRequests
                    | ResponseCode::ServiceUnavailable
                    | ResponseCode::Offline
            ))
}

/// The error a call reports when it runs past `after` without an answer.
/// Whether `error` is [`no_answer`]: our own limit ran out, not the server's.
pub(crate) fn is_no_answer(error: &ProtonError) -> bool {
    matches!(
        error,
        ProtonError::Api(ProtonApiError { code: ResponseCode::RequestTimeout, message, .. })
            if message.starts_with("no answer within")
    )
}

pub(crate) fn no_answer(after: Duration) -> ProtonError {
    ProtonError::Api(ProtonApiError {
        code: ResponseCode::RequestTimeout,
        http_status: 408,
        message: format!("no answer within {}s", after.as_secs()),
        details: None,
    })
}

/// The slowest upload rate an upload's deadline allows for, past the
/// metadata budget it starts with. Far below any link that works, so only a
/// transfer that has stopped moving runs into it.
const SLOWEST_UPLOAD: u64 = 32 * 1024;

/// How many uploads can share the upload cap at once: one per drain worker
/// and one per mirror sync task.
const UPLOAD_SLOTS: u64 = (crate::DRAIN_WORKERS + crate::sync::SYNC_CONCURRENCY) as u64;

/// How long an upload of `len` bytes may take before the link is treated as
/// down: the budget of a metadata call, plus the bytes at [`SLOWEST_UPLOAD`].
///
/// An upload cap of `cap` bytes per second (`0` for none) is shared by every
/// upload running, so each may get as little as its share of it. Below
/// [`SLOWEST_UPLOAD`] a share counts as the slowest rate instead: measured
/// against the fixed rate, a large file under a low cap ran out of time on
/// every attempt, took the mount offline each time, and started over from
/// its first byte.
pub(crate) fn upload_deadline(len: u64, cap: u64) -> Duration {
    let slowest = match cap {
        0 => SLOWEST_UPLOAD,
        cap => SLOWEST_UPLOAD.min((cap / UPLOAD_SLOTS).max(1)),
    };
    INTERACTIVE_CALL_TIMEOUT + Duration::from_secs(len / slowest)
}

/// Run a remote call, giving up after [`INTERACTIVE_CALL_TIMEOUT`].
pub(crate) fn bounded<T>(
    call: impl Future<Output = Result<T, ProtonError>>,
) -> impl Future<Output = Result<T, ProtonError>> {
    bounded_by(INTERACTIVE_CALL_TIMEOUT, call)
}

/// Run a remote call, giving up after `limit`, or as soon as the system is
/// going to sleep (`docs/BUGS.md` B311).
///
/// The call is boxed: an SDK call takes 100 kB and more, and without a box
/// every future it is awaited through holds all of it, and moves it on its
/// stack in a build that is not optimized (`docs/BUGS.md` B431).
pub(crate) fn bounded_by<T>(
    limit: Duration,
    call: impl Future<Output = Result<T, ProtonError>>,
) -> impl Future<Output = Result<T, ProtonError>> {
    bounded_by_gate(&crate::sleep::GATE, limit, Box::pin(call))
}

/// [`bounded_by`] against a given sleep gate.
async fn bounded_by_gate<T>(
    gate: &crate::sleep::Gate,
    limit: Duration,
    call: impl Future<Output = Result<T, ProtonError>>,
) -> Result<T, ProtonError> {
    tokio::select! {
        result = tokio::time::timeout(limit, call) => match result {
            Ok(result) => result,
            Err(_) => Err(no_answer(limit)),
        },
        () = gate.entered() => Err(going_to_sleep()),
    }
}

/// The error a call reports when the system goes to sleep while it waits. A
/// network error, so callers take the path they take for a lost link.
pub(crate) fn going_to_sleep() -> ProtonError {
    ProtonError::Api(ProtonApiError {
        code: ResponseCode::RequestTimeout,
        http_status: 408,
        message: "the system is going to sleep".to_string(),
        details: None,
    })
}

/// The next delay between probes, given the current one and how long the
/// outage has lasted.
fn next_probe_delay(delay: Duration, outage: Duration) -> Duration {
    let cap = if outage < YOUNG_OUTAGE {
        PROBE_YOUNG_MAX
    } else {
        ONLINE_PROBE_MAX
    };
    (delay * 2).min(cap)
}

impl Core {
    /// Whether the mount currently believes Proton is reachable.
    pub(crate) fn is_online(&self) -> bool {
        self.link.is_online()
    }

    /// Run a remote call a caller is waiting on, giving up after
    /// [`INTERACTIVE_CALL_TIMEOUT`]. The timer is built inside the runtime: a
    /// FUSE worker has no reactor of its own.
    pub(crate) fn block_on_bounded<T>(
        &self,
        call: impl Future<Output = Result<T, ProtonError>>,
    ) -> Result<T, ProtonError> {
        self.rt.block_on(bounded(call))
    }

    /// Run a remote call, giving up after `limit`: an upload, whose budget
    /// grows with its size ([`upload_deadline`]).
    pub(crate) fn block_on_within<T>(
        &self,
        limit: Duration,
        call: impl Future<Output = Result<T, ProtonError>>,
    ) -> Result<T, ProtonError> {
        self.rt.block_on(bounded_by(limit, call))
    }

    /// Whether Proton refused the session itself, so nothing reaches it until
    /// the user signs in again.
    pub(crate) fn session_expired(&self) -> bool {
        self.link.session_expired()
    }

    /// Why Proton's answer could not open the root, while it cannot.
    pub(crate) fn root_error(&self) -> Option<String> {
        self.link.root_error()
    }

    /// Report a failed remote call. Returns whether it failed for want of a
    /// network, or of a session, in which case the mount is now offline and the
    /// caller should take its queued path instead of failing.
    pub(crate) fn lost_link(&self, e: &ProtonError, what: &str) -> bool {
        if session_revoked(e) {
            self.mark_session_expired(what, e);
            return true;
        }
        if !is_network_error(e) {
            return false;
        }
        self.mark_offline(what, e);
        true
    }

    /// Flip the mount offline for good: Proton refused the session, and only a
    /// new login brings it back. Changes stay queued for the daemon that login
    /// starts. Only the first caller logs it.
    ///
    /// Unless the keyring holds a newer session than the refused one: then
    /// the mount ends, for the daemon to mount again on that one.
    pub(crate) fn mark_session_expired(&self, what: &str, error: &dyn std::fmt::Display) {
        if let Some(gallery) = &self.gallery {
            gallery.cancel();
        }
        if self.link.resume_stored.load(Ordering::Relaxed) {
            return self.mark_offline(what, error);
        }
        if pdfs_core::auth::stored_session_is_newer() {
            info!(during = what, %error,
                  "Proton refused a session another process has since refreshed; resuming it");
            self.link.resume_stored.store(true, Ordering::Relaxed);
            return self.mark_offline(what, error);
        }
        if !self.link.session_expired.swap(true, Ordering::Relaxed) {
            warn!(during = what, %error,
                  "Proton refused the session; run `pdfs login` to sign in again");
        }
        self.mark_offline(what, error);
    }

    /// Flip the mount offline and wake the probe. See [`Link::go_offline`].
    pub(crate) fn mark_offline(&self, what: &str, error: &dyn std::fmt::Display) {
        self.link.go_offline(what, error);
    }

    /// Wait up to `budget` for the link to come back. Returns whether it is up.
    pub(crate) fn wait_online(&self, budget: Duration) -> bool {
        self.link.wait_online(budget, &self.shutdown)
    }

    /// Wait out `interval` before a background poll of Proton, and while the
    /// link is down, until it is back. Returns as soon as it comes back, so the
    /// poll catches up on what changed during the outage at once instead of
    /// one interval later. A poll into a dead link would only wait out the
    /// SDK's retries and fail.
    pub(crate) async fn next_poll(&self, interval: Duration) {
        let due = Instant::now() + interval;
        let mut was_offline = false;
        loop {
            if !self.is_online() {
                was_offline = true;
            } else if was_offline || Instant::now() >= due {
                return;
            }
            tokio::time::sleep(IDLE_CHECK).await;
        }
    }

    /// The online probe, with this daemon as its host.
    pub(crate) fn online_probe(&self) -> OnlineProbe {
        OnlineProbe {
            link: self.link.clone(),
            drive: self.drive.clone(),
            rt: self.rt.clone(),
            shutdown: self.shutdown.clone(),
            host: Arc::new(self.clone()),
        }
    }

    /// The link is back: let everything that waited on it go. Anything
    /// written while offline is queued and waiting on exactly this, including
    /// ops that failed on the way down and are sitting out a backoff sized
    /// for a server that keeps refusing. Ops Drive refused keep theirs: the
    /// link was not why. Mirror folders get a pass, too.
    fn after_reconnect(&self) {
        self.relist_offline_listings();
        if let Err(e) = self.db.retry_unrefused_ops_now(crate::now_millis()) {
            warn!(error = %e, "moving backed-off ops up after a reconnect failed");
        }
        self.wake_drain();
        // Downloads for pins failed while the link was down, and the events
        // that would have named the files are behind us (`docs/BUGS.md` B282).
        self.recheck_all_pins();
        self.profile().resume_save();
        // A mirror pass the outage failed is not asked for again: the event
        // that named its change was read before the drop. Without this the
        // folder waited for the engine's two-minute poll (`docs/BUGS.md` B321).
        let _ = self.sync.tx.send(crate::sync::SyncMsg::ReconcileAll);
    }
}

/// What the online probe needs from the rest of the daemon.
pub(crate) trait LinkHost: Send + Sync {
    /// Drive answered with the My Files root: store it in the tree and the
    /// database before the mount goes online.
    fn refresh_root(&self, root: &proton_drive_rs::Node);
    /// The mount is online again: relist, retry and refetch what waited.
    fn reconnected(&self);
    /// Proton refused the session.
    fn session_refused(&self, what: &str, error: &ProtonError);
    /// Repair the primary root's share id, which an offline start could not.
    fn repair_share_id(&self);
}

impl LinkHost for Core {
    fn refresh_root(&self, root: &proton_drive_rs::Node) {
        {
            let root_ino = self.root_ino();
            let mut st = self.state();
            if let Some(e) = st.entries.get_mut(&root_ino) {
                e.node = root.clone();
            }
        }
        if let Err(e) = self.db.upsert_node(root) {
            warn!(error = %e, "refresh root after reconnect failed");
        }
    }

    fn reconnected(&self) {
        self.after_reconnect();
    }

    fn session_refused(&self, what: &str, error: &ProtonError) {
        self.mark_session_expired(what, error);
    }

    fn repair_share_id(&self) {
        self.repair_primary_share_id(&self.primary_root_uid);
    }
}

/// Watches the link for the life of the mount and probes it back while it is
/// down. Holds the link, Drive, the runtime and the stop signal; it reaches
/// the tree and the queue through [`LinkHost`].
pub(crate) struct OnlineProbe {
    link: Arc<Link>,
    drive: Arc<dyn DriveApi>,
    rt: tokio::runtime::Handle,
    shutdown: Arc<Shutdown>,
    host: Arc<dyn LinkHost>,
}

impl OnlineProbe {
    /// Watch the link for the life of the mount: sleep while it is up, and
    /// probe it back while it is down.
    ///
    /// A mount that started from the cache is down from the first moment; one
    /// that started online goes down when [`Link::go_offline`] says so.
    pub(crate) fn run(&self) {
        // Only an offline start never had a chance to repair its share id.
        let mut repair_share_id = !self.link.is_online();
        loop {
            if !self.link.wait_offline(&self.shutdown) {
                return;
            }
            if !self.probe_until_online() {
                return;
            }
            if std::mem::take(&mut repair_share_id) {
                self.host.repair_share_id();
            }
        }
    }

    /// Probe until Proton answers, then flip the mount online. Returns `false`
    /// if the daemon is stopping.
    ///
    /// A refused session is not probed: every probe would be refused the same
    /// way, forever (issue #35). The thread waits for the stop instead.
    fn probe_until_online(&self) -> bool {
        let started = self.link.lost_at().unwrap_or_else(Instant::now);
        let mut delay = if started.elapsed() < YOUNG_OUTAGE {
            PROBE_AFTER_DROP
        } else {
            ONLINE_PROBE_MIN
        };
        loop {
            if !self.shutdown.sleep(delay) {
                return false;
            }
            if self.link.session_expired() {
                delay = ONLINE_PROBE_MAX;
                continue;
            }
            let probe = self.rt.block_on(async {
                match tokio::time::timeout(PROBE_TIMEOUT, self.drive.get_my_files_folder()).await {
                    Ok(result) => result,
                    Err(_) => Err(no_answer(PROBE_TIMEOUT)),
                }
            });
            match probe {
                Ok(root) => {
                    self.link.set_root_error(None);
                    self.host.refresh_root(&root);
                    self.link.go_online();
                    self.host.reconnected();
                    return true;
                }
                Err(e) if session_revoked(&e) => self.host.session_refused("online probe", &e),
                // Proton answered: no connection changes that, so say it at the
                // default level, once per error, and show it in the status.
                Err(e) if !answer_can_come_later(&e) => {
                    if self.link.set_root_error(Some(e.to_string())) {
                        warn!(error = %e, "Proton answered, but My Files could not be opened");
                    }
                    delay = next_probe_delay(delay, started.elapsed());
                }
                Err(e) => {
                    // The last answer no longer stands: what fails now is the
                    // link, so the status says offline, not a stale error.
                    self.link.set_root_error(None);
                    debug!(error = %e, ?delay, "online probe failed; still offline");
                    delay = next_probe_delay(delay, started.elapsed());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// B347: the timeline refresh shrinks its chunk only when our own limit
    /// ran out, not when the server itself answered 408.
    #[test]
    fn only_our_own_limit_counts_as_no_answer() {
        assert!(is_no_answer(&no_answer(Duration::from_secs(60))));
        let server = ProtonError::Api(ProtonApiError {
            code: ResponseCode::RequestTimeout,
            http_status: 408,
            message: "Request timeout".into(),
            details: None,
        });
        assert!(!is_no_answer(&server));
        assert!(!is_no_answer(&going_to_sleep()));
    }

    /// An SDK call is large, and a future that awaits it must not be: with a
    /// photos library, a debug build overflowed its stack at start (B431).
    #[test]
    fn a_large_call_does_not_make_what_awaits_it_large() {
        let call = async {
            let held = [0u8; 100_000];
            tokio::task::yield_now().await;
            Ok(held.len())
        };
        assert!(size_of_val(&call) >= 100_000);
        let bounded = bounded(call);
        assert!(size_of_val(&bounded) < 1000, "{}", size_of_val(&bounded));
    }

    fn api(code: ResponseCode) -> ProtonError {
        ProtonError::Api(ProtonApiError {
            code,
            http_status: 422,
            message: String::new(),
            details: None,
        })
    }

    /// B267: the status carries why the root cannot be opened from the start,
    /// a probe logs each new error once, and a root that opens clears it.
    #[test]
    fn a_refused_root_is_reported_until_it_opens() {
        let link = Link::starting(false, false, Some("missing key".into()));
        assert_eq!(link.root_error().as_deref(), Some("missing key"));
        assert!(
            !link.set_root_error(Some("missing key".into())),
            "logged at start"
        );
        assert!(link.set_root_error(Some("another".into())));
        assert!(link.set_root_error(None));
        assert_eq!(link.root_error(), None);
        assert!(!Link::starting(false, false, None).set_root_error(None));
    }

    /// B267 review: a busy or failing server is waited out like a lost
    /// connection, not shown as a root that cannot be opened.
    #[test]
    fn a_busy_or_failing_server_can_answer_later() {
        let status = |http_status| {
            ProtonError::Api(ProtonApiError {
                code: ResponseCode::Unknown,
                http_status,
                message: String::new(),
                details: None,
            })
        };
        assert!(answer_can_come_later(&status(429)));
        assert!(answer_can_come_later(&status(500)));
        assert!(answer_can_come_later(&status(503)));
        assert!(answer_can_come_later(&api(ResponseCode::TooManyRequests)));
        assert!(!answer_can_come_later(&status(422)));
        assert!(!answer_can_come_later(&ProtonError::KeysLocked));
    }

    /// A call parked on a dead link must not outlast the system's announcement
    /// that it is going to sleep (`docs/BUGS.md` B311).
    #[tokio::test]
    async fn a_call_gives_up_when_the_system_goes_to_sleep() {
        let gate = std::sync::Arc::new(crate::sleep::Gate::new());
        let call = tokio::spawn({
            let gate = gate.clone();
            async move {
                bounded_by_gate(
                    &gate,
                    Duration::from_secs(600),
                    std::future::pending::<Result<(), ProtonError>>(),
                )
                .await
            }
        });
        tokio::task::yield_now().await;
        gate.enter();
        let error = tokio::time::timeout(Duration::from_secs(1), call)
            .await
            .expect("the call gives up at once")
            .unwrap()
            .unwrap_err();
        assert!(is_network_error(&error));
    }

    #[tokio::test]
    async fn a_call_started_while_asleep_fails_at_once() {
        let gate = crate::sleep::Gate::new();
        gate.enter();
        let result = tokio::time::timeout(
            Duration::from_millis(100),
            bounded_by_gate(&gate, Duration::from_secs(600), async { Ok(()) }),
        )
        .await
        .expect("no wait");
        // Either branch may win for a call that is already done; neither waits.
        if let Err(error) = result {
            assert!(is_network_error(&error));
        }
    }

    #[test]
    fn only_an_unanswered_call_counts_as_a_lost_link() {
        assert!(is_network_error(&no_answer(INTERACTIVE_CALL_TIMEOUT)));
        assert!(is_network_error(&api(ResponseCode::Timeout)));
        assert!(!is_network_error(&api(ResponseCode::AlreadyExists)));
        assert!(!is_network_error(&api(ResponseCode::InvalidRequirements)));
        assert!(!is_network_error(&ProtonError::invalid_operation("bug")));
    }

    #[test]
    fn an_upload_gets_longer_the_bigger_it_is() {
        assert_eq!(upload_deadline(0, 0), INTERACTIVE_CALL_TIMEOUT);
        assert_eq!(
            upload_deadline(1 << 30, 0),
            INTERACTIVE_CALL_TIMEOUT + Duration::from_secs(32_768)
        );
    }

    #[test]
    fn an_upload_under_a_low_cap_gets_the_time_its_share_of_the_cap_needs() {
        // A generous cap leaves the deadline as it was.
        assert_eq!(
            upload_deadline(1 << 30, 100 << 20),
            upload_deadline(1 << 30, 0)
        );
        // 512 KiB/s shared by every upload slot is below the slowest rate.
        let share = (512 << 10) / UPLOAD_SLOTS;
        assert!(share < SLOWEST_UPLOAD);
        assert_eq!(
            upload_deadline(1 << 30, 512 << 10),
            INTERACTIVE_CALL_TIMEOUT + Duration::from_secs((1 << 30) / share)
        );
        // A cap below one byte per slot still gives a finite deadline.
        assert!(upload_deadline(1 << 20, 1) > upload_deadline(1 << 20, 512 << 10));
    }

    #[test]
    fn a_call_past_its_deadline_reads_as_a_lost_link() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let limit = Duration::from_millis(20);
        let result: Result<(), _> = rt.block_on(bounded_by(limit, std::future::pending()));
        assert!(result.is_err_and(|e| is_network_error(&e)));
    }

    #[test]
    fn a_young_outage_is_probed_often_and_an_old_one_rarely() {
        let young = Duration::from_secs(60);
        let old = YOUNG_OUTAGE + Duration::from_secs(1);
        assert_eq!(
            next_probe_delay(PROBE_AFTER_DROP, young),
            2 * PROBE_AFTER_DROP
        );
        assert_eq!(next_probe_delay(PROBE_YOUNG_MAX, young), PROBE_YOUNG_MAX);
        assert_eq!(next_probe_delay(PROBE_YOUNG_MAX, old), 2 * PROBE_YOUNG_MAX);
        assert_eq!(next_probe_delay(ONLINE_PROBE_MAX, old), ONLINE_PROBE_MAX);
    }
}
