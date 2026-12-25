//! The thread that watches the daemon for the thing the daemon cannot report
//! about itself: that it has stopped making progress.
//!
//! Three jobs, all cheap, all on one timer:
//!
//! 1. **Say so in the journal.** A worker that has held one job for minutes, a
//!    queue that is not draining, a control request that never returned — each
//!    gets a WARN naming it. The 2026-09-18 hang left nothing in the journal at
//!    all; this is what turns the next one into a one-line diagnosis.
//! 2. **Ping the systemd watchdog**, but only after a real round trip over the
//!    control socket. Pinging unconditionally from a thread that does nothing
//!    else would keep the unit "healthy" through exactly the hang it is meant to
//!    catch: the probe is what makes the ping mean "a client can still talk to
//!    this daemon".
//! 3. **Sample memory.** That hang peaked at 5.2 GiB resident, and nobody knew
//!    until it was over.

use std::collections::HashSet;
use std::io::{BufRead, BufReader, Write as _};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use pdfs_core::control::Request as CtlRequest;
use tracing::{info, warn};

use super::Core;
use super::systemd;

/// How often the supervisor looks. Fast enough that a stall is named while the
/// user is still watching it, slow enough to cost nothing.
const TICK: Duration = Duration::from_secs(15);

/// How long one job may hold a worker, or one control request may run, before it
/// is called out. Generous: a large upload chunk or a cold folder listing on a
/// slow link is minutes of legitimate work, and a false WARN every few minutes
/// would train everyone to ignore the real one.
const STALL_AFTER: Duration = Duration::from_secs(120);

/// How long a sync pass may go without reporting progress before it is called
/// out. Much longer than [`STALL_AFTER`]: one large file in a pass reports
/// nothing until its whole transfer is done.
const SYNC_STALL_AFTER: Duration = Duration::from_secs(pdfs_core::control::SYNC_STALL_AFTER_SECS);

/// How often resident size goes into the log.
const RSS_EVERY: Duration = Duration::from_secs(300);

/// How long the liveness probe waits for the daemon to answer its own control
/// socket. Well under the watchdog period, so a probe that times out still
/// leaves time for the manager to hear nothing and act.
const PROBE_TIMEOUT: Duration = Duration::from_secs(10);

/// Run until shutdown. Spawned once per mount, from [`super::mount::mount`].
pub(crate) fn run(core: Core, control_socket: PathBuf) {
    let watchdog = systemd::watchdog_period();
    if let Some(period) = watchdog {
        info!(period_secs = period.as_secs(), "systemd watchdog enabled");
    }

    let mut last_rss = Instant::now();
    // CPU time at the last sample, to report the share used since then.
    let mut last_cpu = super::diagnostics::cpu_time();
    // `None` until the first probe, which runs on the first tick: startup has
    // already used up much of the watchdog's time (`docs/BUGS.md` B279).
    let mut last_ping: Option<Instant> = None;
    let mut restored = false;
    // Per-lane completion counts from the previous tick, to tell a queue that is
    // being worked through from one that is not moving at all.
    let mut last_completed = (0_u64, 0_u64);
    // The services already reported as ended, so each is reported once.
    let mut ended = HashSet::new();

    while core.shutdown.sleep(TICK) {
        let report = pdfs_sched::jobs::JOBS.run("supervisor-check", || core.diagnostics());
        let stalled = report_stalls(&report, last_completed) | report_ended(&report, &mut ended);
        last_completed = (report.meta_completed, report.transfer_completed);

        if last_rss.elapsed() >= RSS_EVERY {
            // The share of one core used since the last sample, so a journal
            // read weeks later says what an idle daemon costs, and when it
            // was not idle.
            let cpu = super::diagnostics::cpu_time();
            let cpu_percent = cpu_share(last_cpu, cpu, last_rss.elapsed());
            last_cpu = cpu;
            let (rss_anon_bytes, rss_file_bytes) = super::diagnostics::rss_split();
            info!(
                rss_bytes = report.rss_bytes,
                rss_anon_bytes,
                rss_file_bytes,
                cpu_secs = cpu.map_or(0, |c| c.as_secs()),
                cpu_percent,
                pending_ops = ?report.pending_ops,
                meta_queued = report.meta_queued,
                transfer_queued = report.transfer_queued,
                stalled,
                "daemon resource sample"
            );
            last_rss = Instant::now();
        }

        // A stalled lane is deliberately *not* a reason to withhold the ping:
        // the mount may still be answering everything else, and a restart would
        // throw away in-flight uploads. The probe decides that; a stall only
        // gets said out loud.
        if let Some(period) = watchdog
            && ping_due(last_ping, period)
        {
            if probe(&control_socket) {
                if !restored {
                    // Startup ran on the longer timeout the daemon asked for.
                    // The socket answers now, so the unit's own one applies.
                    systemd::restore_watchdog();
                    restored = true;
                }
                systemd::watchdog_ping();
            } else {
                warn!(
                    "daemon did not answer its own control socket; withholding the watchdog ping"
                );
            }
            last_ping = Some(Instant::now());
        }
    }
}

/// The CPU used between two readings as a percentage of one core over
/// `elapsed`, rounded to a tenth; `0.0` when either reading is missing.
fn cpu_share(before: Option<Duration>, after: Option<Duration>, elapsed: Duration) -> f64 {
    let (Some(before), Some(after)) = (before, after) else {
        return 0.0;
    };
    if elapsed.is_zero() {
        return 0.0;
    }
    let share = after.saturating_sub(before).as_secs_f64() / elapsed.as_secs_f64() * 100.0;
    (share * 10.0).round() / 10.0
}

/// WARN about anything that has not moved for [`STALL_AFTER`]. Returns whether
/// anything was reported, so the caller can weigh it.
fn report_stalls(report: &pdfs_core::control::Diagnostics, last_completed: (u64, u64)) -> bool {
    let threshold = STALL_AFTER.as_secs();
    let mut stalled = false;

    for worker in &report.workers {
        if worker.busy && worker.age_secs >= threshold {
            stalled = true;
            warn!(
                worker = %worker.name,
                job = %worker.label,
                age_secs = worker.age_secs,
                "a fuse worker has held the same job for a long time"
            );
        }
    }
    if let Some(oldest) = report.inflight.first()
        && oldest.age_secs >= threshold
    {
        stalled = true;
        warn!(
            request = %oldest.kind,
            age_secs = oldest.age_secs,
            in_flight = report.inflight.len(),
            "a control request has been running for a long time"
        );
    }
    // A backed-up lane is normal; a backed-up lane that finished nothing since
    // the last tick is not.
    if report.meta_queued > 0 && report.meta_completed == last_completed.0 {
        stalled = true;
        warn!(
            queued = report.meta_queued,
            "the metadata lane has not completed a job since the last check"
        );
    }
    if report.transfer_queued > 0 && report.transfer_completed == last_completed.1 {
        stalled = true;
        warn!(
            queued = report.transfer_queued,
            "the transfer lane has not completed a job since the last check"
        );
    }
    // The engine is one thread for every synced folder, so a dead or stuck one
    // stops all of them while the worker pool looks idle (B259).
    if let Some(sync) = &report.sync {
        if !sync.running {
            stalled = true;
            warn!(
                "the sync engine is not running; synced folders do not sync until the daemon restarts"
            );
        } else if let Some(folder) = sync.pass_folder
            && sync.pass_idle_secs >= SYNC_STALL_AFTER.as_secs()
        {
            stalled = true;
            warn!(
                folder,
                age_secs = sync.pass_age_secs,
                idle_secs = sync.pass_idle_secs,
                "a sync pass has not reported progress for a long time"
            );
        }
    }
    stalled
}

/// WARN once about each service thread that has ended. Every one of them runs
/// until the mount stops, and the supervisor stops looking once a stop
/// begins, so an ended one died early: a panic, or a loop that gave up.
/// Returns whether any is ended.
fn report_ended(report: &pdfs_core::control::Diagnostics, reported: &mut HashSet<String>) -> bool {
    let mut any = false;
    for service in report.services.iter().filter(|service| !service.running) {
        any = true;
        if reported.insert(service.name.clone()) {
            warn!(
                service = %service.name,
                "a daemon service has ended while the mount runs; it does not restart until the daemon does"
            );
        }
    }
    any
}

/// Whether the watchdog wants its next ping. The first one is due at once.
fn ping_due(last_ping: Option<Instant>, period: Duration) -> bool {
    last_ping.is_none_or(|at| at.elapsed() >= period)
}

/// One round trip over the control socket: connect, ask for the cheapest
/// request there is, read the answer.
///
/// This is the liveness the watchdog ping stands for. It covers the accept loop,
/// the handler pool and the reply path — everything a `pdfs` command or the GUI
/// depends on — without touching the network or the database.
fn probe(control_socket: &Path) -> bool {
    let Ok(stream) = UnixStream::connect(control_socket) else {
        return false;
    };
    if stream.set_read_timeout(Some(PROBE_TIMEOUT)).is_err()
        || stream.set_write_timeout(Some(PROBE_TIMEOUT)).is_err()
    {
        return false;
    }
    let Ok(request) = serde_json::to_string(&CtlRequest::Diagnostics) else {
        return false;
    };
    let mut stream = stream;
    if stream.write_all(format!("{request}\n").as_bytes()).is_err() {
        return false;
    }
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line).is_ok() && !line.trim().is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_share_is_a_percentage_of_one_core() {
        let s = Duration::from_secs;
        assert_eq!(cpu_share(Some(s(10)), Some(s(13)), s(60)), 5.0);
        assert_eq!(cpu_share(Some(s(0)), Some(s(120)), s(60)), 200.0);
        assert_eq!(cpu_share(None, Some(s(13)), s(60)), 0.0);
        assert_eq!(cpu_share(Some(s(1)), Some(s(2)), Duration::ZERO), 0.0);
    }
    use pdfs_core::control::{
        Diagnostics, InflightRequest, ServiceState, SyncEngineState, WorkerState,
    };

    /// A service that ended is reported, once, and one still running is not.
    #[test]
    fn an_ended_service_is_reported_once() {
        let service = |name: &str, running| ServiceState {
            name: name.into(),
            running,
            age_secs: 60,
        };
        let report = Diagnostics {
            services: vec![
                service("pdfs-sync", true),
                service("pdfs-pin-keeper", false),
            ],
            ..Default::default()
        };
        let mut reported = HashSet::new();
        assert!(report_ended(&report, &mut reported));
        assert_eq!(reported, HashSet::from(["pdfs-pin-keeper".to_string()]));
        assert!(report_ended(&report, &mut reported));
        assert_eq!(reported.len(), 1);
        let healthy = Diagnostics {
            services: vec![service("pdfs-sync", true)],
            ..Default::default()
        };
        assert!(!report_ended(&healthy, &mut HashSet::new()));
    }

    fn busy_worker(age_secs: u64) -> WorkerState {
        WorkerState {
            name: "pdfs-fuse-3".into(),
            busy: true,
            label: "read".into(),
            age_secs,
        }
    }

    /// The first ping goes out on the first tick, not a full period after the
    /// supervisor starts: startup has already spent most of the watchdog's time
    /// (`docs/BUGS.md` B279).
    #[test]
    fn first_watchdog_ping_is_due_at_once() {
        let period = Duration::from_secs(60);
        assert!(ping_due(None, period));
        assert!(!ping_due(Some(Instant::now()), period));
        let long_ago = Instant::now().checked_sub(period).expect("uptime");
        assert!(ping_due(Some(long_ago), period));
    }

    /// A worker doing normal work must not be reported: a WARN every tick is a
    /// WARN nobody reads.
    #[test]
    fn ordinary_work_is_not_a_stall() {
        let report = Diagnostics {
            workers: vec![busy_worker(5)],
            ..Default::default()
        };
        assert!(!report_stalls(&report, (0, 0)));
    }

    /// A worker on the same job past the threshold is the shape of the hang.
    #[test]
    fn a_long_held_job_is_a_stall() {
        let report = Diagnostics {
            workers: vec![busy_worker(STALL_AFTER.as_secs() + 1)],
            ..Default::default()
        };
        assert!(report_stalls(&report, (0, 0)));
    }

    /// So is a control request that never returned.
    #[test]
    fn a_long_running_request_is_a_stall() {
        let report = Diagnostics {
            inflight: vec![InflightRequest {
                kind: "OpenFile".into(),
                age_secs: STALL_AFTER.as_secs() + 1,
            }],
            ..Default::default()
        };
        assert!(report_stalls(&report, (0, 0)));
    }

    /// A queue that is draining is busy, not stalled — that is what comparing
    /// the completion counts is for.
    #[test]
    fn a_draining_queue_is_not_a_stall() {
        let report = Diagnostics {
            transfer_queued: 12,
            transfer_completed: 40,
            ..Default::default()
        };
        assert!(!report_stalls(&report, (0, 30)));
        assert!(report_stalls(&report, (0, 40)));
    }

    fn with_sync(sync: SyncEngineState) -> Diagnostics {
        Diagnostics {
            sync: Some(sync),
            ..Default::default()
        }
    }

    /// A sync engine that has ended stops every synced folder while the
    /// workers look idle, which is what issue #53 looked like (B259).
    #[test]
    fn a_stopped_sync_engine_is_a_stall() {
        assert!(report_stalls(
            &with_sync(SyncEngineState::default()),
            (0, 0)
        ));
    }

    /// A pass that keeps reporting progress is working, however long it runs;
    /// one that has gone quiet past the threshold is not.
    #[test]
    fn only_a_quiet_sync_pass_is_a_stall() {
        let busy = SyncEngineState {
            running: true,
            pass_folder: Some(3),
            pass_age_secs: SYNC_STALL_AFTER.as_secs() * 4,
            pass_idle_secs: 5,
            panics: 0,
            unwatched: Vec::new(),
            traces: Vec::new(),
        };
        assert!(!report_stalls(&with_sync(busy.clone()), (0, 0)));
        let quiet = SyncEngineState {
            pass_idle_secs: SYNC_STALL_AFTER.as_secs(),
            ..busy
        };
        assert!(report_stalls(&with_sync(quiet), (0, 0)));
        let idle = SyncEngineState {
            running: true,
            ..Default::default()
        };
        assert!(!report_stalls(&with_sync(idle), (0, 0)));
    }
}
