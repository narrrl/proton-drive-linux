//! What the daemon's periodic background jobs cost, one pass at a time.
//!
//! Each long-lived loop of the daemon (the conflict sweep, the home-folder
//! index, the pin keeper, the event sampler, the shutdown inhibitor, the
//! supervisor) wakes on a timer of its own and does one pass of work. Thread
//! CPU time says which thread was busy, but a thread can run more than one
//! kind of pass (the home-folder index walks and applies watched changes), and
//! a pool's threads share one name. So each pass runs inside [`Jobs::run`],
//! which counts it under the job's name with the CPU time and the wall time it
//! took. `pdfs diagnostics` prints the result.
//!
//! This is the first item of the scheduler's delivery order, as for
//! admission: measure before any policy changes. Moving the timers themselves
//! into one place comes after, with these numbers to judge it by.
//!
//! The CPU time is the calling thread's own (`CLOCK_THREAD_CPUTIME_ID`), so a
//! pass must run on the thread that calls [`Jobs::run`]. Work a pass hands to
//! another thread, such as a future it blocks on, is in its wall time only.

use std::collections::HashMap;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use parking_lot::Mutex;

/// Every periodic job of this process.
pub static JOBS: LazyLock<Jobs> = LazyLock::new(Jobs::default);

/// Passes counted per job name.
#[derive(Default)]
pub struct Jobs {
    stats: Mutex<HashMap<&'static str, Stat>>,
}

#[derive(Default, Clone, Copy)]
struct Stat {
    runs: u64,
    cpu: Duration,
    wall: Duration,
    longest_wall: Duration,
    last: Option<Instant>,
}

/// One job's passes since start, as [`Jobs::report`] gives them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobReport {
    pub name: &'static str,
    pub runs: u64,
    /// CPU time of the calling thread over every pass.
    pub cpu: Duration,
    /// Wall time over every pass.
    pub wall: Duration,
    /// The longest one pass took, in wall time.
    pub longest_wall: Duration,
    /// How long ago the last pass ended.
    pub since_last: Option<Duration>,
}

impl Jobs {
    /// Run one pass of `name` and count it.
    pub fn run<T>(&self, name: &'static str, pass: impl FnOnce() -> T) -> T {
        let cpu_before = thread_cpu();
        let started = Instant::now();
        let out = pass();
        let ended = Instant::now();
        let cpu = thread_cpu().saturating_sub(cpu_before);
        self.record(name, cpu, ended - started, ended);
        out
    }

    fn record(&self, name: &'static str, cpu: Duration, wall: Duration, at: Instant) {
        let mut stats = self.stats.lock();
        let stat = stats.entry(name).or_default();
        stat.runs += 1;
        stat.cpu += cpu;
        stat.wall += wall;
        stat.longest_wall = stat.longest_wall.max(wall);
        stat.last = Some(at);
    }

    /// Every job that ran, the one with the most CPU time first.
    pub fn report(&self) -> Vec<JobReport> {
        let now = Instant::now();
        let mut jobs: Vec<JobReport> = self
            .stats
            .lock()
            .iter()
            .map(|(name, stat)| JobReport {
                name,
                runs: stat.runs,
                cpu: stat.cpu,
                wall: stat.wall,
                longest_wall: stat.longest_wall,
                since_last: stat.last.map(|at| now.saturating_duration_since(at)),
            })
            .collect();
        jobs.sort_by(|a, b| b.cpu.cmp(&a.cpu).then(a.name.cmp(b.name)));
        jobs
    }
}

/// CPU time the calling thread has used so far.
fn thread_cpu() -> Duration {
    let mut now = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `now` is a valid, writable timespec for the call's duration.
    let ok = unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut now) } == 0;
    if !ok {
        return Duration::ZERO;
    }
    Duration::new(
        u64::try_from(now.tv_sec).unwrap_or(0),
        u32::try_from(now.tv_nsec).unwrap_or(0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Keep this thread busy until it has had `cpu` of CPU time and as much
    /// wall time. Counted in CPU time: on a loaded machine the thread shares
    /// a core, and 30 ms of wall time can hold much less than 20 ms of CPU.
    /// And in wall time: the two clocks differ by a few microseconds, and
    /// 30 ms of CPU once read as 29.9996 ms of wall time in CI.
    fn spin(cpu: Duration) {
        let (start, started) = (thread_cpu(), Instant::now());
        let mut x = 0u64;
        while thread_cpu().saturating_sub(start) < cpu || started.elapsed() < cpu {
            x = std::hint::black_box(x.wrapping_add(1));
        }
    }

    #[test]
    fn a_pass_is_counted_with_its_cpu_and_wall_time() {
        let jobs = Jobs::default();
        let out = jobs.run("busy", || {
            spin(Duration::from_millis(30));
            7
        });
        assert_eq!(out, 7);
        jobs.run("busy", || ());
        let report = jobs.report();
        assert_eq!(report.len(), 1);
        let busy = &report[0];
        assert_eq!((busy.name, busy.runs), ("busy", 2));
        assert!(busy.cpu >= Duration::from_millis(30), "{busy:?}");
        assert!(busy.wall >= Duration::from_millis(30), "{busy:?}");
        assert!(busy.longest_wall >= Duration::from_millis(30));
        assert!(busy.since_last.is_some());
    }

    #[test]
    fn waiting_is_wall_time_not_cpu_time() {
        let jobs = Jobs::default();
        jobs.run("sleepy", || std::thread::sleep(Duration::from_millis(40)));
        let sleepy = &jobs.report()[0];
        assert!(sleepy.wall >= Duration::from_millis(40));
        assert!(sleepy.cpu < Duration::from_millis(20), "{sleepy:?}");
    }

    #[test]
    fn the_busiest_job_is_listed_first() {
        let jobs = Jobs::default();
        jobs.run("idle", || ());
        jobs.run("busy", || spin(Duration::from_millis(20)));
        let names: Vec<_> = jobs.report().iter().map(|job| job.name).collect();
        assert_eq!(names, ["busy", "idle"]);
    }
}
