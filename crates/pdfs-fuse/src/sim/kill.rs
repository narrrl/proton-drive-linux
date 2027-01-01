//! Runs that kill the daemon (`docs/development/testing.md`, "Kill runs").
//!
//! The daemon of such a run is a process of its own: this test binary, started
//! again for [`tests::the_daemon_of_a_kill_run`]. It ends with `SIGKILL`, either
//! after a time drawn from the seed or right after the nth change Drive made,
//! before the daemon hears that it was made. Its Drive outlives it in a journal
//! ([`FakeDrive::on_disk`]). The next daemon starts on what is left: a dead
//! mount, a database and a cache in the middle of whatever was going on.
//!
//! Every write is synced before its file is closed, and a call that returned is
//! done for good. So after each kill the mount must show exactly what the
//! client's [`Model`] says, with one freedom: the call the kill caught may have
//! happened or not. At the end the queue drains, and the run checks:
//!
//! 1. **No loss.** Drive holds the model, with no conflict copy and no
//!    `recovered-` file.
//! 2. **Convergence.** The mount shows Drive's tree.
//! 3. **Nothing left behind.** No staged or recovered bytes stay in the cache.

use std::fs::{File, OpenOptions};
use std::io::{self, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use pdfs_core::control::{self, Request, Response};

use super::daemon::{Daemon, Turn, scratch, wait_until};
use super::fake_drive::{FakeDrive, Faults};
use super::model::{FsOp, Model, Tree};
use super::rng::Rng;
use super::run::{contents, diff, read_tree, subtree};
use super::watchdog::Watchdog;

pub(crate) struct Profile {
    pub(crate) name: &'static str,
    /// How often the daemon is killed.
    pub(crate) kills: usize,
    /// Chance that a kill comes at a random time, and not on a change Drive
    /// makes.
    pub(crate) at_random: f64,
    pub(crate) faults: &'static str,
    /// How long the queue may take to drain at the end.
    pub(crate) drain_budget: Duration,
}

/// The client's own folder.
const FOLDER: &str = "c0";

/// How long a daemon may live before it is killed, whatever was planned.
const LIFE: Duration = Duration::from_secs(4);

/// How long a daemon may take to come up on what the last one left.
const START: Duration = Duration::from_secs(40);

/// How long a mount may take to show what was there before the kill.
const RECOVER: Duration = Duration::from_secs(20);

/// How long any one call may take before the watchdog takes it for hung.
const HUNG: Duration = Duration::from_secs(60);

/// What the daemon's process reads from its environment.
const DIR: &str = "PDFS_SIM_KILL_DIR";
const SEED: &str = "PDFS_SIM_KILL_SEED";
const FAULTS: &str = "PDFS_SIM_KILL_FAULTS";
/// The change Drive makes last, `0` for none.
const LAST_CHANGE: &str = "PDFS_SIM_KILL_LAST_CHANGE";

/// When a daemon dies.
#[derive(Clone, Copy, Debug)]
enum Death {
    After(Duration),
    /// Once Drive has made this many changes for it.
    OnChange(u64),
    /// Not planned: the last daemon of a run.
    Never,
}

struct Run {
    profile: &'static Profile,
    dir: PathBuf,
    daemon: Option<Arc<Mutex<Child>>>,
    log: Vec<String>,
    started: Instant,
    watchdog: Watchdog,
}

/// Run `profile` on `seed`. It answers a report of what went wrong, if
/// anything did.
pub(crate) fn run(seed: u64, profile: &'static Profile) -> Result<(), String> {
    let dir = scratch(&format!("{}-{seed}", profile.name));
    let mut run = Run {
        profile,
        watchdog: Watchdog::new(&dir),
        dir: dir.clone(),
        daemon: None,
        log: Vec::new(),
        started: Instant::now(),
    };
    let outcome = run.execute(&mut Rng::new(seed));
    run.end();
    run.watchdog.stop();
    let outcome = match run.watchdog.fired() {
        Some(hung) => Err(format!("liveness: {}", hung.what)),
        None => outcome,
    };
    outcome.map_err(|failure| {
        let steps = run.log.join("\n");
        let _ = std::fs::write(dir.join("steps.log"), format!("{steps}\n"));
        format!(
            "{} seed {seed} failed: {failure}\nreplay with PDFS_SIM_SEED={seed}; state kept in {}\n{steps}",
            profile.name,
            dir.display(),
        )
    })?;
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

impl Run {
    fn execute(&mut self, rng: &mut Rng) -> Result<(), String> {
        let mut model = Model::default();
        self.start(rng.next_u64(), Death::Never)?;
        std::fs::create_dir(self.root()).map_err(|e| format!("mkdir {FOLDER}: {e}"))?;
        self.drained(&model)?;
        for _ in 0..self.profile.kills {
            let death = match rng.chance(self.profile.at_random) {
                true => Death::After(Duration::from_millis(rng.between(20, 2500))),
                false => Death::OnChange(rng.between(1, 12)),
            };
            self.start(rng.next_u64(), death)?;
            let allowed = self.work(rng, &mut model, death)?;
            self.end();
            self.start_and_find(rng, &allowed, &mut model)?;
            // The mount can show a call that was cut off only once its op has
            // run, so what it answers is known when the queue is empty.
            if allowed.len() > 1 {
                self.settle(&allowed, &mut model)?;
            }
        }
        self.drained(&model)?;
        self.converged()?;
        self.nothing_left()
    }

    /// Start a daemon with no death planned, check that it shows one of
    /// `allowed`, take that for the model, and stop it for the next life.
    fn start_and_find(
        &mut self,
        rng: &mut Rng,
        allowed: &[Tree],
        model: &mut Model,
    ) -> Result<(), String> {
        self.start(rng.next_u64(), Death::Never)?;
        let mut last = Tree::new();
        let _watching = self
            .watchdog
            .arm(RECOVER + HUNG, "the check after the kill");
        let found = wait_until(RECOVER, || {
            last = subtree(&read_tree(&self.mountpoint()), FOLDER);
            allowed.contains(&last)
        });
        if !found {
            return Err(format!(
                "no loss: the mount does not show what was there before the kill\n{}",
                diff(&allowed[0], &last, "the client", "the mount")
            ));
        }
        *model = Model::holding(last);
        self.note("all there after the kill".into());
        Ok(())
    }

    /// Wait until the queue is empty, Drive holds one of `allowed`, and the mount
    /// shows it. A rename that landed unheard is shown once its event is read.
    fn settle(&mut self, allowed: &[Tree], model: &mut Model) -> Result<(), String> {
        let mut last = Tree::new();
        let _watching = self
            .watchdog
            .arm(self.profile.drain_budget + HUNG, "the drain after the kill");
        let landed = wait_until(self.profile.drain_budget, || {
            last = subtree(&self.drive_tree(), FOLDER);
            self.queue_is_empty()
                && allowed.contains(&last)
                && subtree(&read_tree(&self.mountpoint()), FOLDER) == last
        });
        if !landed {
            let mount = subtree(&read_tree(&self.mountpoint()), FOLDER);
            return Err(format!(
                "no loss: Drive and the mount do not hold what was there before the kill\n{}{}\
                 nothing queued: {}",
                diff(&allowed[0], &last, "the client", "Drive"),
                diff(&last, &mount, "Drive", "the mount"),
                self.queue_is_empty()
            ));
        }
        *model = Model::holding(last);
        Ok(())
    }

    /// Make calls until the daemon is dead. Answers the trees the next daemon
    /// may show, the likeliest first.
    fn work(
        &mut self,
        rng: &mut Rng,
        model: &mut Model,
        death: Death,
    ) -> Result<Vec<Tree>, String> {
        let since = Instant::now();
        let limit = match death {
            Death::After(limit) => limit,
            Death::OnChange(_) | Death::Never => LIFE,
        };
        let (died, ended) = std::sync::mpsc::channel::<()>();
        let killer = {
            let daemon = self.daemon.clone().expect("a daemon");
            let mountpoint = self.mountpoint();
            std::thread::spawn(move || {
                // `kill` does nothing once the daemon has been waited for.
                let hung = ended.recv_timeout(limit).is_err() && {
                    let _ = daemon.lock().kill();
                    ended.recv_timeout(Duration::from_secs(5)).is_err()
                };
                // The call holds the dead daemon up, and it the call. The next
                // start ends both (B393).
                if hung {
                    let _ = crate::mount::prepare_mountpoint(&mountpoint);
                }
                hung
            })
        };
        let allowed = loop {
            if self.dead(Duration::ZERO) {
                break vec![model.tree().clone()];
            }
            std::thread::sleep(Duration::from_millis(rng.below(60)));
            let op = model.next_op(rng);
            let before = model.tree().clone();
            let expected = model.apply(&op);
            let _watching = self.watchdog.arm(HUNG, op.describe());
            let actual = perform(&self.root(), &op)
                .map_err(|error| error.raw_os_error().unwrap_or(libc::EIO));
            self.note(format!("{} = {actual:?}", op.describe()));
            if actual == expected {
                continue;
            }
            if !self.dead(Duration::from_secs(2)) {
                return Err(format!(
                    "posix: {} answered {actual:?}, expected {expected:?}",
                    op.describe()
                ));
            }
            break either_way(model.tree(), before, &op);
        };
        let _ = died.send(());
        if killer.join().unwrap_or(false) {
            self.note("the mount hung until it was cleared".into());
        }
        self.note(format!(
            "killed after {:?} (planned: {death:?})",
            since.elapsed()
        ));
        Ok(allowed)
    }

    fn start(&mut self, seed: u64, death: Death) -> Result<(), String> {
        self.end();
        let ready = self.dir.join("ready");
        let _ = std::fs::remove_file(&ready);
        let log = File::options()
            .create(true)
            .append(true)
            .open(self.dir.join("daemon.log"))
            .map_err(|e| e.to_string())?;
        let last_change = match death {
            Death::OnChange(n) => n,
            _ => 0,
        };
        let child = Command::new(std::env::current_exe().map_err(|e| e.to_string())?)
            .args(["--ignored", "--exact", "--nocapture"])
            .arg("sim::kill::tests::the_daemon_of_a_kill_run")
            .env(DIR, &self.dir)
            .env(SEED, seed.to_string())
            .env(FAULTS, self.profile.faults)
            .env(LAST_CHANGE, last_change.to_string())
            // Its scratch files go with the run's.
            .env("TMPDIR", &self.dir)
            .env("RUST_LOG", "info")
            .env("NO_COLOR", "1")
            .stdin(Stdio::null())
            .stdout(log.try_clone().map_err(|e| e.to_string())?)
            .stderr(log)
            .spawn()
            .map_err(|e| format!("the daemon did not start: {e}"))?;
        self.daemon = Some(Arc::new(Mutex::new(child)));
        let mut dead = false;
        let up = wait_until(START, || {
            dead = self.dead(Duration::ZERO);
            dead || ready.exists()
        });
        // Work left by the last daemon can use up the changes of this one.
        if !up || (dead && !matches!(death, Death::OnChange(_))) {
            return Err("restart: the daemon did not come up on what was left".into());
        }
        self.note(format!("a daemon is up (death: {death:?})"));
        Ok(())
    }

    /// Whether the daemon has ended, or does within `limit`.
    fn dead(&mut self, limit: Duration) -> bool {
        let Some(daemon) = &self.daemon else {
            return true;
        };
        wait_until(limit, || !matches!(daemon.lock().try_wait(), Ok(None)))
    }

    /// Kill the daemon if it still runs. The next one finds its dead mount.
    fn end(&mut self) {
        if let Some(daemon) = self.daemon.take() {
            let mut daemon = daemon.lock();
            let _ = daemon.kill();
            let _ = daemon.wait();
        }
    }

    /// Wait until the queue is empty and Drive holds `model`.
    fn drained(&mut self, model: &Model) -> Result<(), String> {
        let mut last = Tree::new();
        let _watching = self
            .watchdog
            .arm(self.profile.drain_budget + HUNG, "the drain");
        let landed = wait_until(self.profile.drain_budget, || {
            last = subtree(&self.drive_tree(), FOLDER);
            self.queue_is_empty() && last == *model.tree()
        });
        match landed {
            true => Ok(()),
            false => Err(format!(
                "no loss: Drive does not hold what the client wrote\n{}  queue: {:?}",
                diff(model.tree(), &last, "the client", "Drive"),
                control::send(&self.socket(), &Request::ListPendingOps)
            )),
        }
    }

    fn queue_is_empty(&self) -> bool {
        let pending = control::send(&self.socket(), &Request::ListPendingOps);
        matches!(pending, Ok(Response::PendingOps { items }) if items.is_empty())
    }

    fn converged(&mut self) -> Result<(), String> {
        let (mut mount, mut drive) = (Tree::new(), Tree::new());
        let same = wait_until(Duration::from_secs(30), || {
            mount = read_tree(&self.mountpoint());
            drive = self.drive_tree();
            mount == drive
        });
        match same {
            true => Ok(()),
            false => Err(format!(
                "convergence: the mount differs from Drive\n{}",
                diff(&mount, &drive, "mount", "Drive")
            )),
        }
    }

    /// Bytes no upload needs any more must not stay in the cache. A daemon
    /// queues what it finds there again.
    fn nothing_left(&mut self) -> Result<(), String> {
        let mut left = Vec::new();
        let gone = wait_until(Duration::from_secs(10), || {
            left = ["staging", "recovery"]
                .iter()
                .filter_map(|sub| std::fs::read_dir(self.client().join("cache").join(sub)).ok())
                .flat_map(|entries| entries.flatten().map(|entry| entry.path()))
                .filter(|path| !names_a_stand_in(path))
                .collect();
            left.is_empty()
        });
        match gone {
            true => Ok(()),
            false => Err(format!("left behind: {left:?}")),
        }
    }

    fn client(&self) -> PathBuf {
        self.dir.join("client")
    }

    fn mountpoint(&self) -> PathBuf {
        self.client().join("mnt")
    }

    fn root(&self) -> PathBuf {
        self.mountpoint().join(FOLDER)
    }

    fn socket(&self) -> PathBuf {
        self.client().join("control.sock")
    }

    fn drive_tree(&self) -> Tree {
        FakeDrive::tree_on_disk(&self.dir.join("drive.journal"))
            .map(contents)
            .unwrap_or_default()
    }

    fn note(&mut self, line: String) {
        let at = self.started.elapsed().as_secs_f64();
        self.log.push(format!("{at:>8.3}s {line}"));
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        self.end();
        crate::mount::clear_stale_mount(&self.mountpoint());
    }
}

/// Whether the staged file at `path` was written under the uid a new file has
/// until its create lands. Recovery cannot tell whose it is, uploads nothing of
/// it, and retires it after a while.
fn names_a_stand_in(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|name| name.to_string_lossy().starts_with("local~"))
}

/// The trees a kill during `op` may leave. A file made or replaced exists
/// before its bytes do.
fn either_way(after: &Tree, before: Tree, op: &FsOp) -> Vec<Tree> {
    let mut allowed = vec![after.clone()];
    if let FsOp::Create { path, .. } = op
        && after != &before
    {
        let mut empty = before.clone();
        empty.insert(path.clone(), Some(Vec::new()));
        allowed.push(empty);
    }
    allowed.push(before);
    allowed
}

/// Make `op` under `root`, and sync what it wrote before it returns.
pub(super) fn perform(root: &Path, op: &FsOp) -> io::Result<()> {
    let at = |path: &str| root.join(path);
    let open = |path: &str| OpenOptions::new().write(true).open(at(path));
    match op {
        FsOp::Create { path, data } => {
            let mut file = File::create(at(path))?;
            file.write_all(data)?;
            file.sync_all()
        }
        FsOp::Write { path, offset, data } => {
            let mut file = open(path)?;
            file.seek(SeekFrom::Start(*offset))?;
            file.write_all(data)?;
            file.sync_all()
        }
        FsOp::Truncate { path, len } => {
            let file = open(path)?;
            file.set_len(*len)?;
            file.sync_all()
        }
        FsOp::Mkdir { path } => std::fs::create_dir(at(path)),
        FsOp::Rename { from, to } => std::fs::rename(at(from), at(to)),
        FsOp::Unlink { path } | FsOp::UnlinkOpen { path, .. } => std::fs::remove_file(at(path)),
        FsOp::Rmdir { path } => std::fs::remove_dir(at(path)),
    }
}

/// The daemon's process: serve the mount until it is killed.
fn serve(dir: &Path) -> ! {
    // SAFETY: no memory is involved. The daemon must not outlive a run that
    // was itself killed.
    unsafe { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) };
    let number = |name| -> u64 { std::env::var(name).unwrap().parse().unwrap() };
    let last_change = number(LAST_CHANGE);
    let drive = FakeDrive::on_disk(&dir.join("drive.journal"), move |made| {
        if made == last_change {
            // SAFETY: a process may kill itself.
            unsafe { libc::kill(libc::getpid(), libc::SIGKILL) };
        }
    })
    .expect("open the Drive journal");
    let faults = match std::env::var(FAULTS).as_deref() {
        Ok("wifi") => Faults::wifi(),
        Ok("echoes") => Faults::echoes(),
        _ => Faults::lan(),
    };
    let client = drive.client(number(SEED), faults);
    // A first start needs Drive's answer for the root folder, and a slow link
    // may not bring it. The daemon's loop tries again, so this does.
    let _daemon = loop {
        match Daemon::start(&dir.join("client"), client.clone()) {
            Ok(daemon) => break daemon,
            Err(error) => eprintln!("mounting failed, trying again: {error}"),
        }
        std::thread::sleep(Duration::from_millis(200));
    };
    std::fs::write(dir.join("ready"), b"").expect("say that the mount is up");
    loop {
        std::thread::park();
    }
}

#[cfg(test)]
mod tests {
    use super::super::run::run_each_seed;
    use super::*;
    use crate::mount::MountOutcome;

    static GOOD_LINK: Profile = Profile {
        name: "kill-lan",
        kills: 4,
        at_random: 0.5,
        faults: "lan",
        drain_budget: Duration::from_secs(40),
    };

    static SLOW_LINK: Profile = Profile {
        name: "kill-wifi",
        kills: 3,
        at_random: 0.5,
        faults: "wifi",
        drain_budget: Duration::from_secs(120),
    };

    static ONCE_ON_A_CHANGE: Profile = Profile {
        name: "kill-once",
        kills: 1,
        at_random: 0.0,
        faults: "wifi",
        drain_budget: Duration::from_secs(120),
    };

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse --lib sim::kill -- --ignored`"]
    fn a_killed_daemon_loses_nothing_on_a_good_link() {
        let _turn = Turn::take();
        run_each_seed(4, 1, |seed| run(seed, &GOOD_LINK));
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse --lib sim::kill -- --ignored`"]
    fn a_killed_daemon_loses_nothing_on_a_slow_link() {
        let _turn = Turn::take();
        run_each_seed(2, 1, |seed| run(seed, &SLOW_LINK));
    }

    /// Short runs, several at a time: the slower the machine, the more of them
    /// meet a kill with answers outstanding.
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse --lib sim::kill -- --ignored`"]
    fn a_daemon_killed_as_drive_makes_a_change_loses_nothing() {
        let _turn = Turn::take();
        run_each_seed(40, 8, |seed| run(seed, &ONCE_ON_A_CHANGE));
    }

    /// Not a test: what [`Run::start`] starts this binary for.
    #[test]
    #[ignore = "the daemon of the kill runs, which start it themselves"]
    fn the_daemon_of_a_kill_run() {
        if let Some(dir) = std::env::var_os(DIR) {
            serve(Path::new(&dir));
        }
    }

    /// Not a test: the process that
    /// [`a_mount_ended_from_outside_is_no_stop_to_the_service_manager`] starts.
    /// It mounts, is unmounted from outside, mounts again as `pdfs daemon`
    /// does, and is stopped.
    #[test]
    #[ignore = "the daemon of another test, which starts it itself"]
    fn the_daemon_that_mounts_twice() {
        let Some(dir) = std::env::var_os(DIR).map(PathBuf::from) else {
            return;
        };
        let client = FakeDrive::new().client(1, Faults::lan());
        let daemon = Daemon::start(&dir, client.clone()).unwrap();
        let unmounted = Command::new("fusermount3")
            .arg("-u")
            .arg(&daemon.mountpoint)
            .status();
        assert!(unmounted.unwrap().success());
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.request(&Request::Status).is_err()
        }));
        assert_eq!(daemon.stop().unwrap(), MountOutcome::Unmounted);
        let daemon = Daemon::start(&dir, client).unwrap();
        assert_eq!(daemon.stop().unwrap(), MountOutcome::Shutdown);
    }

    /// systemd kills a service that says it stops and then goes on, as a daemon
    /// did that mounted again after an unmount from outside (B438).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse --lib sim::kill -- --ignored`"]
    fn a_mount_ended_from_outside_is_no_stop_to_the_service_manager() {
        let dir = scratch("kill-notify");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("notify");
        let manager = std::os::unix::net::UnixDatagram::bind(&path).unwrap();
        let ran = Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact"])
            .arg("sim::kill::tests::the_daemon_that_mounts_twice")
            .env(DIR, &dir)
            .env("NOTIFY_SOCKET", &path)
            .stdin(Stdio::null())
            .status();
        assert!(ran.unwrap().success());
        manager.set_nonblocking(true).unwrap();
        let mut told = Vec::new();
        let mut message = [0; 512];
        while let Ok(len) = manager.recv(&mut message) {
            told.push(String::from_utf8_lossy(&message[..len]).into_owned());
        }
        let count = |what| told.iter().filter(|told| told.contains(what)).count();
        assert_eq!(count("READY=1"), 2, "{told:?}");
        assert_eq!(count("STOPPING=1"), 1, "only the real stop: {told:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// What a daemon does that is killed while it tells the kernel of a change
    /// in a folder a program deletes from.
    struct NeverAnswers {
        /// Where an unlink says that it is here. Its answer is never sent.
        unlinking: Mutex<Option<std::sync::mpsc::Sender<fuser::ReplyEmpty>>>,
    }

    impl NeverAnswers {
        fn attributes(ino: fuser::INodeNo) -> fuser::FileAttr {
            let is_root = ino == fuser::INodeNo::ROOT;
            let then = std::time::SystemTime::UNIX_EPOCH;
            fuser::FileAttr {
                ino,
                size: 0,
                blocks: 0,
                atime: then,
                mtime: then,
                ctime: then,
                crtime: then,
                kind: match is_root {
                    true => fuser::FileType::Directory,
                    false => fuser::FileType::RegularFile,
                },
                perm: 0o777,
                nlink: 1,
                // SAFETY: neither has arguments or can fail.
                uid: unsafe { libc::getuid() },
                gid: unsafe { libc::getgid() },
                rdev: 0,
                blksize: 4096,
                flags: 0,
            }
        }
    }

    impl fuser::Filesystem for NeverAnswers {
        fn lookup(
            &self,
            _: &fuser::Request,
            _: fuser::INodeNo,
            _: &std::ffi::OsStr,
            reply: fuser::ReplyEntry,
        ) {
            let file = Self::attributes(fuser::INodeNo(2));
            reply.entry(&Duration::ZERO, &file, fuser::Generation(0));
        }

        fn getattr(
            &self,
            _: &fuser::Request,
            ino: fuser::INodeNo,
            _: Option<fuser::FileHandle>,
            reply: fuser::ReplyAttr,
        ) {
            // Kept by the kernel past this process, but asked anew by a call
            // that says so.
            reply.attr(&Duration::from_secs(600), &Self::attributes(ino));
        }

        fn unlink(
            &self,
            _: &fuser::Request,
            _: fuser::INodeNo,
            _: &std::ffi::OsStr,
            reply: fuser::ReplyEmpty,
        ) {
            if let Some(unlinking) = self.unlinking.lock().take() {
                let _ = unlinking.send(reply);
            }
        }
    }

    /// Not a test: the process that
    /// [`a_call_held_up_by_a_killed_daemon_ends_with_the_next_start`] kills.
    #[test]
    #[ignore = "the daemon of another test, which starts it itself"]
    fn the_daemon_that_dies_in_the_kernel() {
        let Some(dir) = std::env::var_os(DIR).map(PathBuf::from) else {
            return;
        };
        // SAFETY: no memory is involved.
        unsafe { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) };
        let (unlinking, unlink) = std::sync::mpsc::channel();
        let mut config = fuser::Config::default();
        config.mount_options = vec![
            fuser::MountOption::FSName("protondrive".into()),
            fuser::MountOption::Subtype("protondrive".into()),
        ];
        let filesystem = NeverAnswers {
            unlinking: Mutex::new(Some(unlinking)),
        };
        let session = fuser::Session::new(filesystem, dir.join("mnt"), &config)
            .and_then(|session| session.spawn())
            .unwrap();
        std::fs::write(dir.join("ready"), b"").unwrap();
        let Ok(_unanswered) = unlink.recv() else {
            return;
        };
        std::fs::write(dir.join("telling"), b"").unwrap();
        // Waits for the folder's lock, which the unlink holds.
        let _ = session
            .notifier()
            .inval_entry(fuser::INodeNo::ROOT, std::ffi::OsStr::new("f"));
    }

    fn start_one_that_dies(dir: &Path) -> Child {
        std::fs::create_dir_all(dir.join("mnt")).unwrap();
        let daemon = Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact"])
            .arg("sim::kill::tests::the_daemon_that_dies_in_the_kernel")
            .env(DIR, dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        assert!(wait_until(Duration::from_secs(20), || {
            dir.join("ready").exists()
        }));
        daemon
    }

    /// The kernel answers for the root of a dead mount from its cache, and the
    /// mount passed for a live one (B395).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse --lib sim::kill -- --ignored`"]
    fn a_dead_mount_the_kernel_still_answers_for_is_stale() {
        let _turn = Turn::take();
        let dir = scratch("kill-cached");
        let mountpoint = dir.join("mnt");
        let mut daemon = start_one_that_dies(&dir);
        std::fs::metadata(&mountpoint).unwrap();
        assert!(!crate::mount::is_stale_mount(&mountpoint));
        daemon.kill().unwrap();
        daemon.wait().unwrap();
        assert!(std::fs::metadata(&mountpoint).is_ok(), "nothing to test");

        assert!(crate::mount::is_stale_mount(&mountpoint));
        crate::mount::prepare_mountpoint(&mountpoint).unwrap();
        assert_eq!(pdfs_core::mountpoint::own_connection(&mountpoint), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse --lib sim::kill -- --ignored`"]
    fn a_call_held_up_by_a_killed_daemon_ends_with_the_next_start() {
        let _turn = Turn::take();
        let dir = scratch("kill-in-kernel");
        let mountpoint = dir.join("mnt");
        let mut daemon = start_one_that_dies(&dir);
        let up = |file: &str| {
            let file = dir.join(file);
            wait_until(Duration::from_secs(20), || file.exists())
        };
        let (returned, call) = std::sync::mpsc::channel();
        let doomed = mountpoint.join("f");
        std::thread::spawn(move || returned.send(std::fs::remove_file(doomed)));
        assert!(up("telling"));
        std::thread::sleep(Duration::from_millis(300));
        daemon.kill().unwrap();
        // What the kernel makes of it. Should a later one end the call by
        // itself, there is nothing left to test.
        let stuck = call.recv_timeout(Duration::from_secs(2)).is_err();
        assert!(!stuck || matches!(daemon.try_wait(), Ok(None)));

        crate::mount::prepare_mountpoint(&mountpoint).unwrap();
        if stuck {
            let ended = call.recv_timeout(Duration::from_secs(5));
            assert!(matches!(ended, Ok(Err(_))), "{ended:?}");
        }
        assert!(wait_until(Duration::from_secs(5), || {
            matches!(daemon.try_wait(), Ok(Some(_)))
        }));
        assert_eq!(pdfs_core::mountpoint::own_connection(&mountpoint), None);
        eprintln!("the kernel held the call: {stuck}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
