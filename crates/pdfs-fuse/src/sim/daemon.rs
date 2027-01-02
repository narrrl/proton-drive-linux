//! One simulated daemon: a real FUSE mount on its own state directory, whose
//! Drive is a [`FakeClient`].
//!
//! Everything the daemon does runs as in production (drain workers, sync
//! engine, event feed, online probe, control socket) except what the host
//! changes (`mount::Host::Simulation`): a channel stops it instead of a signal,
//! and it does not index the developer's home.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::SyncSender;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use pdfs_core::config::AppConfig;
use pdfs_core::control::{self, PendingOpInfo, Request, Response};
use pdfs_store::cache::ContentCache;
use pdfs_store::db::Db;
use proton_drive_rs::ProtonDriveClient;
use proton_drive_rs::proton_sdk::config::ProtonClientConfiguration;
use proton_drive_rs::proton_sdk::session::{PasswordMode, ProtonApiSession, ResumeParameters};

use super::fake_drive::FakeClient;
use crate::mount::{Host, MountOptions, MountOutcome, mount_with};

/// How long a mount may take to come up.
const MOUNT_DEADLINE: Duration = Duration::from_secs(20);

/// How long a restart may wait for the last run to let go of its database.
const LAST_RUN_DEADLINE: Duration = Duration::from_secs(30);

/// How long a stop may wait for the mount to end before it aborts the FUSE
/// connection. A mount that stops answering otherwise hangs the test, and the
/// whole run with it (`docs/BUGS.md` B297).
const STOP_DEADLINE: Duration = Duration::from_secs(60);

/// How long one daemon may live. Past this, its FUSE connection is aborted, so
/// a test blocked on a request the mount never answers fails with `ENOTCONN`
/// instead of hanging the run. The whole suite takes about 15 minutes in CI.
const LIFETIME_LIMIT: Duration = Duration::from_secs(20 * 60);

pub(crate) struct Daemon {
    pub(crate) client: FakeClient,
    pub(crate) mountpoint: PathBuf,
    dir: PathBuf,
    socket: PathBuf,
    stop: SyncSender<()>,
    mount: Option<JoinHandle<io::Result<MountOutcome>>>,
    rt: Option<tokio::runtime::Runtime>,
    /// The mount's FUSE connection, as `/sys/fs/fuse/connections` names it.
    connection: u64,
    /// Dropped with the daemon, which ends the thread enforcing
    /// [`LIFETIME_LIMIT`].
    _alive: std::sync::mpsc::Sender<()>,
    /// Dropped after `shut_down`, so the next simulation waits for this one.
    _turn: Turn,
}

impl Daemon {
    /// [`Self::start`], tried again for a while when the mount fails, as
    /// `pdfs daemon` does. A first mount has no cached root and needs an answer
    /// from Drive, which a bad link can lose.
    pub(crate) fn start_retrying(dir: &Path, client: &FakeClient) -> io::Result<Self> {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            match Self::start(dir, client.clone()) {
                Err(_) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(100));
                }
                started => return started,
            }
        }
    }

    /// Mount a daemon on the state under `dir`, creating it on the first start.
    /// A later start on the same `dir` is a restart: it finds the queue, the
    /// cache and the database the last run left.
    pub(crate) fn start(dir: &Path, client: FakeClient) -> io::Result<Self> {
        let turn = Turn::take();
        log_to_test_output();
        isolate_from_the_developer();
        let mountpoint = dir.join("mnt");
        let socket = dir.join("control.sock");
        crate::mount::prepare_mountpoint(&mountpoint)?;
        // A thread of the last run that is still in a request holds the
        // database, and with it the single-writer lock, until it returns. A
        // real restart waits for the old process to exit in the same way.
        let mut db = Db::open(&dir.join("pdfs.db"));
        let deadline = Instant::now() + LAST_RUN_DEADLINE;
        while db
            .as_ref()
            .is_err_and(|error| error.to_string().contains("already using"))
            && Instant::now() < deadline
        {
            std::thread::sleep(Duration::from_millis(100));
            db = Db::open(&dir.join("pdfs.db"));
        }
        let db = Arc::new(db.map_err(io::Error::other)?);
        let cache = ContentCache::open(dir.join("cache"), dir.join("pins.json"), 0, db.clone())
            .map_err(io::Error::other)?;
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(4)
            .enable_all()
            .build()?;
        let (stop, stopped) = std::sync::mpsc::sync_channel(1);
        let mount = {
            let drive = Arc::new(client.clone());
            let handle = rt.handle().clone();
            let mountpoint = mountpoint.clone();
            let socket = socket.clone();
            std::thread::Builder::new()
                .name("sim-mount".into())
                .spawn(move || {
                    mount_with(
                        offline_client(),
                        drive,
                        handle,
                        &mountpoint,
                        cache,
                        &socket,
                        db,
                        MountOptions {
                            username: "sim".into(),
                            gallery_session: None,
                            gallery_hidden_albums: None,
                            sweep_mode: AppConfig::default().resolved_conflict_sweep(),
                            upload_limit: 0,
                            download_limit: 0,
                        },
                        Host::Simulation(stopped),
                    )
                })?
        };
        let deadline = Instant::now() + MOUNT_DEADLINE;
        while !is_mounted(&mountpoint) {
            if mount.is_finished() {
                return Err(match mount.join() {
                    Ok(Err(error)) => error,
                    _ => io::Error::other("mount ended before it came up"),
                });
            }
            if Instant::now() > deadline {
                return Err(io::Error::other("mount did not come up"));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let connection = {
            use std::os::unix::fs::MetadataExt;
            u64::from(libc::minor(std::fs::metadata(&mountpoint)?.dev()))
        };
        let (alive, dropped) = std::sync::mpsc::channel::<()>();
        {
            let mountpoint = mountpoint.clone();
            std::thread::Builder::new()
                .name("sim-lifetime".into())
                .spawn(move || {
                    if let Err(std::sync::mpsc::RecvTimeoutError::Timeout) =
                        dropped.recv_timeout(LIFETIME_LIMIT)
                    {
                        eprintln!(
                            "{}: the daemon outlived {LIFETIME_LIMIT:?}; aborting its FUSE connection",
                            mountpoint.display()
                        );
                        abort_connection(connection);
                    }
                })?;
        }
        Ok(Self {
            client,
            mountpoint,
            dir: dir.to_path_buf(),
            socket,
            stop,
            mount: Some(mount),
            rt: Some(rt),
            connection,
            _alive: alive,
            _turn: turn,
        })
    }

    /// What the daemon still owes Drive, as `pdfs sync queue` shows it.
    pub(crate) fn pending(&self) -> io::Result<Vec<PendingOpInfo>> {
        match control::send(&self.socket, &Request::ListPendingOps).map_err(io::Error::other)? {
            Response::PendingOps { items } => Ok(items),
            other => Err(io::Error::other(format!("unexpected answer {other:?}"))),
        }
    }

    /// Whether nothing is queued and no upload is still landing, as `pdfs
    /// status` counts it. An empty [`Self::pending`] is not enough before a
    /// read that needs the cache: the op goes before the uploaded bytes are
    /// cached, so a test that went offline at once raced the drain.
    pub(crate) fn drained(&self) -> bool {
        self.pending().is_ok_and(|items| items.is_empty())
            && matches!(
                self.request(&Request::Status),
                Ok(Response::Status {
                    pending_uploads: 0,
                    pending_changes: 0,
                    ..
                })
            )
    }

    /// Whether the mount believes Proton is reachable, as `pdfs status` shows
    /// it.
    pub(crate) fn online(&self) -> io::Result<bool> {
        match self.request(&Request::Status)? {
            Response::Status { online, .. } => Ok(online),
            other => Err(io::Error::other(format!("unexpected answer {other:?}"))),
        }
    }

    /// Send one control request, as the `pdfs` CLI does, and fail on a
    /// refusal.
    pub(crate) fn request(&self, request: &Request) -> io::Result<Response> {
        match control::send(&self.socket, request).map_err(io::Error::other)? {
            Response::Error { message, .. } => Err(io::Error::other(message)),
            response => Ok(response),
        }
    }

    /// Write the new file `path` under the mount, and let the drain send its
    /// create only once the create holds the bytes. Otherwise a drain worker
    /// still busy with the op before can claim the create before the release
    /// attaches them, which the kernel sends after `close` returns. The file
    /// then goes out empty, and the bytes follow as a revision, past a hook on
    /// the next create.
    pub(crate) fn write_new(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        let rel = path
            .strip_prefix(&self.mountpoint)
            .map_err(io::Error::other)?
            .to_string_lossy()
            .into_owned();
        let paused = |paused| Request::SetSyncPaused {
            paused,
            until: None,
        };
        self.request(&paused(true))?;
        std::fs::write(path, bytes)?;
        let attached = wait_until(Duration::from_secs(30), || {
            self.pending().is_ok_and(|items| {
                items
                    .iter()
                    .any(|item| item.kind == "create" && item.path == rel && item.exportable)
            })
        });
        self.request(&paused(false))?;
        match attached {
            true => Ok(()),
            false => Err(io::Error::other(format!(
                "{rel}: create never held the bytes"
            ))),
        }
    }

    /// Stop the daemon and start it again on the same state and link.
    pub(crate) fn restart(mut self) -> io::Result<Self> {
        self.shut_down()?;
        Self::start(&self.dir.clone(), self.client.clone())
    }

    /// Stop the daemon the way `systemctl --user stop` does.
    pub(crate) fn stop(mut self) -> io::Result<MountOutcome> {
        self.shut_down()
    }

    fn shut_down(&mut self) -> io::Result<MountOutcome> {
        let Some(mount) = self.mount.take() else {
            return Ok(MountOutcome::Shutdown);
        };
        let _ = self.stop.try_send(());
        if !wait_until(STOP_DEADLINE, || mount.is_finished()) {
            abort_connection(self.connection);
            let _ = wait_until(STOP_DEADLINE, || mount.is_finished());
            if !mount.is_finished() {
                // Joining would hang the run; leak the thread instead.
                return Err(io::Error::other(format!(
                    "{}: the mount did not end after its FUSE connection was aborted",
                    self.mountpoint.display()
                )));
            }
            return Err(io::Error::other(format!(
                "{}: the mount did not stop within {STOP_DEADLINE:?}, so its FUSE connection was aborted",
                self.mountpoint.display()
            )));
        }
        let outcome = mount
            .join()
            .unwrap_or_else(|_| Err(io::Error::other("mount thread panicked")));
        if let Some(rt) = self.rt.take() {
            rt.shutdown_timeout(Duration::from_secs(5));
        }
        outcome
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.shut_down();
    }
}

/// Abort FUSE connection `connection`: every request waiting on it fails with
/// `ENOTCONN`, and the mount's session ends. The connection belongs to the
/// user who mounted it, so this needs no privileges.
fn abort_connection(connection: u64) {
    let path = format!("/sys/fs/fuse/connections/{connection}/abort");
    if let Err(error) = std::fs::write(&path, "1") {
        eprintln!("could not abort {path}: {error}");
    }
}

/// One simulation's turn to run daemons. The simulations share the process:
/// its environment (see [`isolate_from_the_developer`]), its cores and its
/// mounts. Run side by side, as plain `cargo test` does, they miss their
/// deadlines and can hang (`docs/BUGS.md` B297). So a daemon started on one
/// test thread waits while another test thread still has one.
pub(crate) struct Turn;

/// The test thread whose daemons run now, and how many it has.
static TURN: parking_lot::Mutex<Option<(std::thread::ThreadId, usize)>> =
    parking_lot::Mutex::new(None);
static TURN_FREE: parking_lot::Condvar = parking_lot::Condvar::new();

impl Turn {
    pub(crate) fn take() -> Self {
        let me = std::thread::current().id();
        let mut turn = TURN.lock();
        loop {
            match turn.as_mut() {
                None => {
                    *turn = Some((me, 1));
                    return Turn;
                }
                Some((owner, count)) if *owner == me => {
                    *count += 1;
                    return Turn;
                }
                Some(_) => TURN_FREE.wait(&mut turn),
            }
        }
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        let mut turn = TURN.lock();
        if let Some((_, count)) = turn.as_mut() {
            *count -= 1;
            if *count == 0 {
                *turn = None;
                TURN_FREE.notify_all();
            }
        }
    }
}

/// Whether a file system is mounted at `path`: it sits on another device than
/// its parent.
fn is_mounted(path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let device = |path: &Path| std::fs::metadata(path).map(|meta| meta.dev()).ok();
    let parent = path.parent().and_then(device);
    device(path).is_some_and(|dev| Some(dev) != parent)
}

/// The daemons' logs, filtered by `RUST_LOG` and shown with `--nocapture`.
/// What they log at `INFO` and above is also kept for [`take_logged`],
/// whatever the filter.
fn log_to_test_output() {
    use tracing_subscriber::prelude::*;
    let _ = tracing_subscriber::registry()
        .with(
            tracing_subscriber::fmt::layer()
                .with_test_writer()
                .with_filter(tracing_subscriber::EnvFilter::from_default_env()),
        )
        .with(KeepLogged.with_filter(tracing_subscriber::filter::LevelFilter::INFO))
        .try_init();
}

/// What the daemons logged at `INFO` and above since the last call, each as
/// its message followed by its fields: `message key=value ...`.
pub(crate) fn take_logged() -> Vec<String> {
    std::mem::take(&mut *LOGGED.lock())
}

static LOGGED: parking_lot::Mutex<Vec<String>> = parking_lot::Mutex::new(Vec::new());

struct KeepLogged;

impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for KeepLogged {
    fn on_event(&self, event: &tracing::Event<'_>, _: tracing_subscriber::layer::Context<'_, S>) {
        let mut message = Message(String::new());
        event.record(&mut message);
        LOGGED.lock().push(message.0);
    }
}

struct Message(String);

impl tracing::field::Visit for Message {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            self.0.insert_str(0, &format!("{value:?}"));
        } else {
            self.0.push_str(&format!(" {}={value:?}", field.name()));
        }
    }
}

/// Point the XDG directories of the whole test process at a scratch
/// directory, once, before the first daemon starts.
///
/// The daemon reads `config.json` through `AppDirs` in a few places (the
/// adopted device, the ignore rules, the profile), and those would otherwise
/// be the developer's own: an adopted device of their real account made every
/// sync folder fail to register against the fake Drive.
fn isolate_from_the_developer() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let home = scratch("xdg");
        for (var, sub) in [
            ("XDG_CONFIG_HOME", "config"),
            ("XDG_STATE_HOME", "state"),
            ("XDG_CACHE_HOME", "cache"),
            ("XDG_DATA_HOME", "data"),
        ] {
            let path = home.join(sub);
            std::fs::create_dir_all(&path).expect("create a simulation XDG directory");
            // SAFETY: the simulations run one at a time (`--test-threads=1`,
            // docs/development/testing.md), and this runs before the first of them starts a
            // daemon, so no other thread reads the environment meanwhile.
            unsafe { std::env::set_var(var, &path) };
        }
    });
}

/// A client for what `DriveApi` does not cover (sharing, Photos, devices),
/// pointed at a closed local port so none of it leaves the machine.
fn offline_client() -> ProtonDriveClient {
    let config = ProtonClientConfiguration::new("external-drive-pdfs-sim@0.0.0-dev")
        .with_base_url("http://127.0.0.1:9");
    let session = ProtonApiSession::resume(
        config,
        ResumeParameters {
            session_id: "sim".to_owned().into(),
            username: "sim".into(),
            user_id: "sim".to_owned().into(),
            access_token: String::new(),
            refresh_token: String::new(),
            scopes: Vec::new(),
            is_waiting_for_second_factor_code: false,
            password_mode: PasswordMode::Single,
        },
    )
    .expect("an offline session needs no network");
    ProtonDriveClient::new(&session, Vec::new())
}

/// A fresh directory for one simulation, under the system temp dir.
pub(crate) fn scratch(label: &str) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!(
        "pdfs-sim-{label}-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create a simulation directory");
    dir
}

/// Wait up to `limit` for `done`, polling.
pub(crate) fn wait_until(limit: Duration, mut done: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + limit;
    loop {
        if done() {
            return true;
        }
        if Instant::now() > deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::fake_drive::{Entry, FakeDrive, Faults, LateCreate};
    use pdfs_core::control::{RefreshScope, SyncIssue};
    use pdfs_drive::DriveApi as _;
    use proton_drive_rs::proton_sdk::ids::NodeUid;
    use std::collections::BTreeMap;

    /// Drive answers a listing as it was some seconds ago. What this mount
    /// changed since is laid over it, after a refresh and after a restart
    /// (B427).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_folder_read_behind_our_own_changes_shows_them() {
        listing_behind(false);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_restart_behind_our_own_changes_shows_them() {
        listing_behind(true);
    }

    /// What another device does to a node right after this mount made or
    /// renamed it is shown, not taken for a listing that is behind (B427).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_change_elsewhere_right_after_our_own_is_shown() {
        let drive = FakeDrive::new();
        let dir = scratch("listing-theirs");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mnt = daemon.mountpoint.clone();
        std::fs::create_dir(mnt.join("d")).unwrap();
        for name in ["made", "old", "moved"] {
            daemon.write_new(&mnt.join("d").join(name), b"x").unwrap();
        }
        std::fs::rename(mnt.join("d/old"), mnt.join("d/new")).unwrap();
        assert!(wait_until(Duration::from_secs(30), || daemon.drained()
            && ["d/made", "d/new", "d/moved"]
                .iter()
                .all(|path| drive.lookup(path).is_some())));
        drive.device().trash("d/made");
        drive.device().rename("d/new", "theirs");
        drive.device().rename("d/moved", "old");
        let refreshed = || {
            let path = mnt.join("d").to_string_lossy().into_owned();
            daemon
                .request(&Request::Refresh {
                    scope: RefreshScope::Dir { path },
                })
                .unwrap();
            let mut names: Vec<String> = std::fs::read_dir(mnt.join("d"))
                .unwrap()
                .map(|e| e.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        };
        assert!(
            wait_until(Duration::from_secs(30), || refreshed() == ["old", "theirs"]),
            "{:?}",
            refreshed()
        );
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn listed(daemon: &Daemon, folder: &Path) -> Vec<String> {
        let path = folder.to_string_lossy().into_owned();
        let Ok(Response::Entries { entries }) = daemon.request(&Request::ListDir { path }) else {
            panic!("the daemon did not list {}", folder.display());
        };
        entries.into_iter().map(|entry| entry.name).collect()
    }

    /// `pdfs rm` of a file whose landed create is still being read back: the
    /// answer does not bring the file's row back, for the folder's next
    /// listing to show (B487).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_removed_by_path_as_its_create_is_read_back_stays_removed() {
        let drive = FakeDrive::new();
        let dir = scratch("rm-as-adopted");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mnt = daemon.mountpoint.clone();
        std::fs::create_dir(mnt.join("d")).unwrap();
        assert!(wait_until(Duration::from_secs(30), || daemon.drained()
            && drive.lookup("d").is_some()));

        let landing = daemon.client.hold_next_landing_of_any();
        daemon.write_new(&mnt.join("d/note.txt"), b"note").unwrap();
        assert!(wait_until(Duration::from_secs(30), || landing.reached()));
        let uid = drive.lookup("d/note.txt").unwrap();
        let read_back = daemon.client.hold_answer_to_next_read(&uid);
        drop(landing);
        assert!(wait_until(Duration::from_secs(30), || read_back.reached()));
        // No event may tidy up before the folder is listed.
        let poll = daemon.client.hold_next_event_poll();
        let path = mnt.join("d/note.txt").to_string_lossy().into_owned();
        daemon.request(&Request::Delete { path }).unwrap();
        assert_eq!(drive.lookup("d/note.txt"), None);
        drop(read_back);
        assert!(wait_until(Duration::from_secs(30), || daemon.drained()));
        assert_eq!(listed(&daemon, &mnt.join("d")), Vec::<String>::new());
        drop(poll);

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A file removed here, through the mount or by `pdfs rm`, and restored by
    /// another device is listed again (B488).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_removed_here_and_restored_elsewhere_is_listed_again() {
        let drive = FakeDrive::new();
        let dir = scratch("restored-elsewhere");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mnt = daemon.mountpoint.clone();
        std::fs::create_dir(mnt.join("d")).unwrap();
        let names = ["d/by mount", "d/by path"];
        for name in names {
            daemon.write_new(&mnt.join(name), b"x").unwrap();
        }
        assert!(wait_until(Duration::from_secs(30), || daemon.drained()
            && names.iter().all(|name| drive.lookup(name).is_some())));
        let uids = names.map(|name| drive.lookup(name).unwrap());
        std::fs::remove_file(mnt.join(names[0])).unwrap();
        let path = mnt.join(names[1]).to_string_lossy().into_owned();
        daemon.request(&Request::Delete { path }).unwrap();
        assert!(wait_until(Duration::from_secs(30), || daemon.drained()
            && names.iter().all(|name| drive.lookup(name).is_none())));
        // The feed's reports of the removals come first.
        std::thread::sleep(crate::POLL_INTERVAL + Duration::from_secs(3));
        assert_eq!(listed(&daemon, &mnt.join("d")), Vec::<String>::new());

        for uid in &uids {
            drive.device().restore(uid);
        }
        let mut found = Vec::new();
        assert!(
            wait_until(Duration::from_secs(20), || {
                found = listed(&daemon, &mnt.join("d"));
                found.sort();
                found == ["by mount", "by path"]
            }),
            "{found:?}"
        );
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The same when it all happens between two polls of a feed that then only
    /// reports the file live (B488).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_restored_before_its_removal_is_reported_is_listed_again() {
        let drive = FakeDrive::new();
        let dir = scratch("restored-between-polls");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mnt = daemon.mountpoint.clone();
        for name in ["back", "gone"] {
            daemon.write_new(&mnt.join(name), b"x").unwrap();
        }
        assert!(wait_until(Duration::from_secs(30), || daemon.drained()
            && ["back", "gone"]
                .iter()
                .all(|name| drive.lookup(name).is_some())));
        let [back, gone] = ["back", "gone"].map(|name| drive.lookup(name).unwrap());
        let poll = daemon.client.hold_next_event_poll();
        assert!(wait_until(Duration::from_secs(30), || poll.reached()));
        for name in ["back", "gone"] {
            std::fs::remove_file(mnt.join(name)).unwrap();
        }
        assert!(wait_until(Duration::from_secs(30), || daemon.drained()
            && drive.lookup("back").is_none()
            && drive.lookup("gone").is_none()));
        drive.device().restore(&back);
        drive.device().report_as_live(&back);
        drive.device().report_as_live(&gone);
        drop(poll);
        assert!(wait_until(Duration::from_secs(40), || {
            listed(&daemon, &mnt).contains(&"back".to_owned())
        }));
        assert!(!listed(&daemon, &mnt).contains(&"gone".to_owned()));
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The same for a folder removed with `rm -r`, which is trashed in one go:
    /// what was in it is back with it, though no event names it (B488).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_folder_removed_here_and_restored_elsewhere_has_its_files_again() {
        let drive = FakeDrive::new();
        let dir = scratch("folder-restored-elsewhere");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mnt = daemon.mountpoint.clone();
        std::fs::create_dir(mnt.join("d")).unwrap();
        for name in ["d/a", "d/b"] {
            daemon.write_new(&mnt.join(name), b"x").unwrap();
        }
        assert!(wait_until(Duration::from_secs(30), || daemon.drained()
            && ["d/a", "d/b"]
                .iter()
                .all(|name| drive.lookup(name).is_some())));
        let uid = drive.lookup("d").unwrap();
        // Paused, so the trashes of the files are still queued when the
        // folder's own takes them in.
        daemon
            .request(&Request::SetSyncPaused {
                paused: true,
                until: None,
            })
            .unwrap();
        std::fs::remove_dir_all(mnt.join("d")).unwrap();
        daemon
            .request(&Request::SetSyncPaused {
                paused: false,
                until: None,
            })
            .unwrap();
        assert!(wait_until(Duration::from_secs(60), || daemon.drained()
            && drive.lookup("d").is_none()));
        std::thread::sleep(crate::POLL_INTERVAL + Duration::from_secs(3));

        drive.device().restore(&uid);
        assert!(wait_until(Duration::from_secs(20), || {
            listed(&daemon, &mnt).contains(&"d".to_owned())
        }));
        let mut found = listed(&daemon, &mnt.join("d"));
        found.sort();
        assert_eq!(found, ["a", "b"]);
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The same for a file another device moves to another folder: the folder
    /// it was made in does not take it back from its own row (B427, B434).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_moved_elsewhere_right_after_we_made_it_leaves_its_folder() {
        let drive = FakeDrive::new();
        let dir = scratch("listing-moved-on");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mnt = daemon.mountpoint.clone();
        let made: Vec<String> = (0..4).map(|n| format!("made {n}")).collect();
        for folder in ["d", "e"] {
            std::fs::create_dir(mnt.join(folder)).unwrap();
        }
        for name in &made {
            daemon.write_new(&mnt.join("d").join(name), b"x").unwrap();
        }
        assert!(wait_until(Duration::from_secs(30), || daemon.drained()
            && made
                .iter()
                .all(|name| drive.lookup(&format!("d/{name}")).is_some())));
        let names = |folder: &str| {
            let mut names: Vec<String> = std::fs::read_dir(mnt.join(folder))
                .unwrap()
                .map(|e| e.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        };
        assert_eq!(names("d"), made);
        // Until the feed has reported our own creates. A move reported along
        // with one is taken for ours.
        std::thread::sleep(Duration::from_secs(5));
        // One at a time: which of the two folders is read first differs.
        for (n, name) in made.iter().enumerate() {
            drive.device().move_to(&format!("d/{name}"), "e");
            assert!(
                wait_until(Duration::from_secs(20), || names("d") == made[n + 1..]
                    && names("e") == made[..=n]),
                "{name}: d has {:?}, e has {:?}",
                names("d"),
                names("e")
            );
        }
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn listing_behind(restart: bool) {
        const LAG: Duration = Duration::from_secs(6);
        let faults = || Faults {
            listing_lag: LAG,
            update_lag: LAG,
            ..Faults::lan()
        };
        let drive = FakeDrive::new();
        let dir = scratch("listing-behind");
        let mut daemon = Daemon::start(&dir, drive.client(1, faults())).unwrap();
        let mnt = daemon.mountpoint.clone();
        for folder in ["d", "e"] {
            std::fs::create_dir(mnt.join(folder)).unwrap();
        }
        for name in ["d/old", "d/kept", "d/out", "d/gone", "e/in"] {
            daemon.write_new(&mnt.join(name), b"x").unwrap();
        }
        let landed = |daemon: &Daemon, there: &[&str], gone: &[&str]| {
            assert!(
                wait_until(Duration::from_secs(60), || {
                    let tree = drive.tree();
                    daemon.drained()
                        && there.iter().all(|p| tree.contains_key(*p))
                        && !gone.iter().any(|p| tree.contains_key(*p))
                }),
                "{:?}",
                drive.tree()
            );
        };
        landed(
            &daemon,
            &["d/old", "d/kept", "d/out", "d/gone", "e/in"],
            &[],
        );
        // Drive's listings have all of it.
        std::thread::sleep(LAG + Duration::from_millis(500));

        daemon.write_new(&mnt.join("d/made"), b"made").unwrap();
        std::fs::create_dir(mnt.join("d/folder")).unwrap();
        std::fs::rename(mnt.join("d/old"), mnt.join("d/new")).unwrap();
        std::fs::rename(mnt.join("e/in"), mnt.join("d/in")).unwrap();
        std::fs::rename(mnt.join("d/out"), mnt.join("e/out")).unwrap();
        std::fs::remove_file(mnt.join("d/gone")).unwrap();
        landed(
            &daemon,
            &["d/made", "d/folder", "d/new", "d/in", "e/out"],
            &["d/old", "d/out", "d/gone", "e/in"],
        );
        if restart {
            assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
            daemon = Daemon::start(&dir, drive.client(1, faults())).unwrap();
        }
        let names = |folder: &str| {
            let mut names: Vec<String> = std::fs::read_dir(mnt.join(folder))
                .unwrap()
                .map(|e| e.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        };
        for folder in ["d", "e"] {
            let path = mnt.join(folder).to_string_lossy().into_owned();
            daemon
                .request(&Request::Refresh {
                    scope: RefreshScope::Dir { path },
                })
                .unwrap();
        }
        let expect = |when: &str| {
            assert_eq!(
                names("d"),
                ["folder", "in", "kept", "made", "new"],
                "{when}"
            );
            assert_eq!(names("e"), ["out"], "{when}");
            assert_eq!(std::fs::read(mnt.join("d/made")).unwrap(), b"made");
        };
        expect("at once");
        std::thread::sleep(LAG + Duration::from_secs(1));
        expect("when Drive has caught up");
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_time_set_on_a_file_goes_with_its_upload() {
        use std::io::Write as _;
        use std::time::UNIX_EPOCH;

        // `cp -p` sets the time before it closes the file, `unzip` and file
        // managers after, and `rsync -t` on a hidden copy it then renames. All
        // were ignored: the file showed the time of the upload, and rsync sent
        // every file again on each run.
        const THEN: i64 = 1_600_000_000;
        let drive = FakeDrive::new();
        let dir = scratch("set-times");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mnt = daemon.mountpoint.clone();
        let at = |secs: i64| UNIX_EPOCH + Duration::from_secs(secs as u64);
        let by_path = |path: &Path, secs: i64| {
            let file = std::fs::File::open(path).unwrap();
            file.set_modified(at(secs)).unwrap();
        };
        let shown = |name: &str| {
            std::fs::metadata(mnt.join(name))
                .unwrap()
                .modified()
                .unwrap()
        };
        let landed = |name: &str, bytes: &[u8]| {
            let bytes = Entry::File(Arc::new(bytes.to_vec()));
            wait_until(Duration::from_secs(30), || {
                daemon.drained() && drive.tree().get(name) == Some(&bytes)
            })
        };

        let mut file = std::fs::File::create(mnt.join("open.txt")).unwrap();
        file.write_all(b"open").unwrap();
        file.set_modified(at(THEN)).unwrap();
        drop(file);
        std::fs::write(mnt.join("closed.txt"), b"closed").unwrap();
        by_path(&mnt.join("closed.txt"), THEN + 1);
        let file = std::fs::File::create(mnt.join("empty.txt")).unwrap();
        file.set_modified(at(THEN + 2)).unwrap();
        drop(file);
        std::fs::write(mnt.join(".renamed.txt.x7Yz3Q"), b"renamed").unwrap();
        by_path(&mnt.join(".renamed.txt.x7Yz3Q"), THEN + 3);
        std::fs::rename(mnt.join(".renamed.txt.x7Yz3Q"), mnt.join("renamed.txt")).unwrap();
        let times = [
            ("open.txt", &b"open"[..], THEN),
            ("closed.txt", b"closed", THEN + 1),
            ("empty.txt", b"", THEN + 2),
            ("renamed.txt", b"renamed", THEN + 3),
        ];
        for (name, _, secs) in times {
            assert_eq!(shown(name), at(secs), "{name} before its upload");
        }
        for (name, bytes, secs) in times {
            assert!(landed(name, bytes), "{name}: {:?}", daemon.pending());
            assert_eq!(drive.claimed_time(name), Some(secs), "{name} on Drive");
            assert_eq!(shown(name), at(secs), "{name} after its upload");
        }

        // A new revision takes a new time with it, and one without leaves the
        // file at Drive's.
        std::fs::write(mnt.join("open.txt"), b"again").unwrap();
        by_path(&mnt.join("open.txt"), THEN + 4);
        assert!(landed("open.txt", b"again"), "{:?}", daemon.pending());
        assert_eq!(drive.claimed_time("open.txt"), Some(THEN + 4));
        assert_eq!(shown("open.txt"), at(THEN + 4));
        std::fs::write(mnt.join("open.txt"), b"edited").unwrap();
        assert!(shown("open.txt") > at(THEN + 4));
        assert!(landed("open.txt", b"edited"), "{:?}", daemon.pending());
        assert_eq!(drive.claimed_time("open.txt"), None);
        assert!(shown("open.txt") > at(THEN + 4));

        // Nothing to upload, so nothing to send the time with.
        by_path(&mnt.join("closed.txt"), THEN + 5);
        assert_eq!(shown("closed.txt"), at(THEN + 1));
        assert!(daemon.drained());

        let path = mnt.to_string_lossy().into_owned();
        let refresh = Request::Refresh {
            scope: RefreshScope::Dir { path },
        };
        assert!(matches!(daemon.request(&refresh), Ok(Response::Ok { .. })));
        assert_eq!(shown("closed.txt"), at(THEN + 1), "after a refresh");

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_time_set_offline_survives_a_restart() {
        use std::time::UNIX_EPOCH;

        const THEN: i64 = 1_600_000_000;
        let drive = FakeDrive::new();
        let dir = scratch("set-times-offline");
        let client = drive.client(1, Faults::lan());
        let daemon = Daemon::start(&dir, client.clone()).unwrap();
        let mnt = daemon.mountpoint.clone();
        daemon.write_new(&mnt.join("old.txt"), b"old").unwrap();
        assert!(wait_until(Duration::from_secs(30), || daemon.drained()));

        client.set_online(false);
        let at = |secs: i64| UNIX_EPOCH + Duration::from_secs(secs as u64);
        for (name, secs) in [
            ("old.txt", THEN),
            ("new.txt", THEN + 1),
            ("none.txt", THEN + 2),
        ] {
            let bytes: &[u8] = if name == "none.txt" { b"" } else { b"offline" };
            std::fs::write(mnt.join(name), bytes).unwrap();
            let file = std::fs::File::open(mnt.join(name)).unwrap();
            file.set_modified(at(secs)).unwrap();
        }
        let daemon = daemon.restart().unwrap();
        let shown = |name: &str| {
            std::fs::metadata(mnt.join(name))
                .unwrap()
                .modified()
                .unwrap()
        };
        assert_eq!(shown("old.txt"), at(THEN));
        assert_eq!(shown("new.txt"), at(THEN + 1));
        assert_eq!(shown("none.txt"), at(THEN + 2));

        client.set_online(true);
        assert!(wait_until(Duration::from_secs(60), || {
            daemon.drained() && drive.lookup("none.txt").is_some()
        }));
        assert_eq!(drive.claimed_time("old.txt"), Some(THEN));
        assert_eq!(drive.claimed_time("new.txt"), Some(THEN + 1));
        assert_eq!(drive.claimed_time("none.txt"), Some(THEN + 2));

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_simulation_on_another_thread_waits_for_this_ones_daemons() {
        // Side by side, the simulations missed their deadlines and could hang
        // on a mount (B297).
        let drive = FakeDrive::new();
        let first = Daemon::start(&scratch("turn-first"), drive.client(1, Faults::lan())).unwrap();
        let second_up = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let other = {
            let drive = drive.clone();
            let second_up = second_up.clone();
            std::thread::spawn(move || {
                let second =
                    Daemon::start(&scratch("turn-second"), drive.client(2, Faults::lan())).unwrap();
                second_up.store(true, std::sync::atomic::Ordering::SeqCst);
                second.stop().unwrap();
            })
        };
        std::thread::sleep(Duration::from_secs(2));
        assert!(!second_up.load(std::sync::atomic::Ordering::SeqCst));

        // A second daemon on this thread does not wait for the first.
        let restarted = first.restart().unwrap();
        assert!(!second_up.load(std::sync::atomic::Ordering::SeqCst));
        restarted.stop().unwrap();
        other.join().unwrap();
        assert!(second_up.load(std::sync::atomic::Ordering::SeqCst));
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn diagnostics_count_the_calls_made_to_drive() {
        let drive = FakeDrive::new();
        let daemon =
            Daemon::start(&scratch("drive-calls"), drive.client(1, Faults::lan())).unwrap();
        std::fs::write(daemon.mountpoint.join("a.txt"), b"a").unwrap();
        assert!(wait_until(Duration::from_secs(30), || drive
            .tree()
            .contains_key("a.txt")));
        // Drive has the file before its answer arrives, and the call is counted
        // with the answer.
        assert!(wait_until(Duration::from_secs(30), || daemon.drained()));

        let Ok(Response::Diagnostics { diagnostics }) = daemon.request(&Request::Diagnostics)
        else {
            panic!("no diagnostics");
        };
        let calls: BTreeMap<_, _> = diagnostics
            .drive_calls
            .iter()
            .map(|stat| (stat.call.as_str(), stat))
            .collect();
        assert!(calls.contains_key("get_my_files_folder"), "{calls:?}");
        let uploads = calls
            .get("upload_file_from")
            .or_else(|| calls.get("upload_file_replacing_draft_from"))
            .unwrap_or_else(|| panic!("no upload counted: {calls:?}"));
        assert!(uploads.count >= 1);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn statfs_reports_the_quota_and_asks_drive_once() {
        // `df` and every free-space preflight call statfs, often many times a
        // second; one answer from Drive serves them all, and a full answer
        // of zeroes would read as a full disk.
        use std::os::unix::ffi::OsStrExt as _;
        let drive = FakeDrive::new();
        drive.set_quota(1 << 30);
        let daemon =
            Daemon::start(&scratch("statfs-quota"), drive.client(1, Faults::lan())).unwrap();
        let path = std::ffi::CString::new(daemon.mountpoint.as_os_str().as_bytes()).unwrap();
        for _ in 0..20 {
            let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
            assert_eq!(unsafe { libc::statvfs(path.as_ptr(), &mut st) }, 0);
            let total = st.f_blocks as u64 * st.f_frsize as u64;
            assert_eq!(total, 1 << 30, "the mount reports the account quota");
            assert!(st.f_bavail > 0);
        }
        assert_eq!(drive_calls(&daemon, "quota"), 1);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn an_idle_daemon_only_polls_for_events() {
        // A timer that calls Drive while nothing happens costs every user CPU,
        // battery and requests all day; the gallery's once-a-minute sync did.
        // Once the mount has settled, only the event feeds may be polled, and
        // the events they bring (here the echo of the upload) handled. The
        // quota is left out: the desktop may call statfs on any new mount.
        // The wait is over a minute, so a once-a-minute timer shows up.
        let drive = FakeDrive::new();
        let daemon = Daemon::start(&scratch("idle-calls"), drive.client(1, Faults::lan())).unwrap();
        std::fs::write(daemon.mountpoint.join("a.txt"), b"a").unwrap();
        assert!(wait_until(Duration::from_secs(30), || drive
            .tree()
            .contains_key("a.txt")));
        std::thread::sleep(Duration::from_secs(5));
        let before = all_drive_calls(&daemon);
        std::thread::sleep(Duration::from_secs(65));
        let after = all_drive_calls(&daemon);
        let grew: Vec<_> = after
            .iter()
            .filter(|(call, count)| before.get(*call) != Some(count))
            .map(|(call, count)| format!("{call}: {} -> {count}", before.get(call).unwrap_or(&0)))
            .filter(|line| {
                !["enumerate_events", "invalidate_caches_for_event", "quota:"]
                    .iter()
                    .any(|allowed| line.starts_with(allowed))
            })
            .collect();
        assert!(grew.is_empty(), "an idle daemon called Drive: {grew:?}");
    }

    /// Every call the daemon has made to Drive, with its count.
    fn all_drive_calls(daemon: &Daemon) -> BTreeMap<String, u64> {
        let Ok(Response::Diagnostics { diagnostics }) = daemon.request(&Request::Diagnostics)
        else {
            panic!("no diagnostics");
        };
        diagnostics
            .drive_calls
            .iter()
            .map(|stat| (stat.call.clone(), stat.count))
            .collect()
    }

    /// How often the daemon has made the call `name` to Drive.
    fn drive_calls(daemon: &Daemon, name: &str) -> u64 {
        let Ok(Response::Diagnostics { diagnostics }) = daemon.request(&Request::Diagnostics)
        else {
            panic!("no diagnostics");
        };
        diagnostics
            .drive_calls
            .iter()
            .find(|stat| stat.call == name)
            .map_or(0, |stat| stat.count)
    }

    /// How often the daemon has asked Drive for the children of a folder.
    fn children_listed(daemon: &Daemon) -> u64 {
        let Ok(Response::Diagnostics { diagnostics }) = daemon.request(&Request::Diagnostics)
        else {
            panic!("no diagnostics");
        };
        diagnostics
            .drive_calls
            .iter()
            .find(|stat| stat.call == "enumerate_folder_children_node_uids")
            .map_or(0, |stat| stat.count)
    }

    fn listing_load(daemon: &Daemon) -> control::AdmissionLoad {
        let Ok(Response::Diagnostics { diagnostics }) = daemon.request(&Request::Diagnostics)
        else {
            panic!("no diagnostics");
        };
        diagnostics
            .admission
            .into_iter()
            .find(|load| load.class == "listing")
            .expect("the admission reports cold listings")
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn callers_that_find_a_folder_unlisted_at_once_share_one_listing() {
        // Each caller used to ask Drive for the folder itself, and all but
        // the first threw the answer away. Now the first lists it, through
        // the daemon's admission, and the others wait for that listing.
        let drive = FakeDrive::new();
        let cold = drive.device().mkdir("cold");
        for name in ["a.txt", "b.txt", "c.txt"] {
            drive
                .device()
                .write(&format!("cold/{name}"), name.as_bytes());
        }
        let dir = scratch("cold-listing-flight");
        take_logged();
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let listed = |daemon: &Daemon| match daemon.request(&Request::ListDir {
            path: "cold".into(),
        }) {
            Ok(Response::Entries { entries }) => {
                let mut names: Vec<String> = entries.into_iter().map(|e| e.name).collect();
                names.sort();
                names
            }
            other => panic!("listing cold: {other:?}"),
        };
        // Following the feed drops every listing once, and one on its way is
        // then taken again (B359, B362).
        assert!(wait_until(Duration::from_secs(30), || {
            take_logged()
                .iter()
                .any(|line| line.starts_with("event sync started"))
        }));
        // The mount root is listed first, so the only listing held is cold's.
        let _ = std::fs::read_dir(&daemon.mountpoint).unwrap().count();

        let before = children_listed(&daemon);
        let held = daemon.client.hold_next_children_of(&cold);
        std::thread::scope(|scope| {
            let callers: Vec<_> = (0..4).map(|_| scope.spawn(|| listed(&daemon))).collect();
            assert!(wait_until(Duration::from_secs(10), || held.reached()));
            // Give the others time to find the folder unlisted too.
            std::thread::sleep(Duration::from_millis(500));
            let load = listing_load(&daemon);
            assert_eq!((load.running, load.waiting), (1, 0), "{load:?}");
            drop(held);
            for caller in callers {
                assert_eq!(caller.join().unwrap(), ["a.txt", "b.txt", "c.txt"]);
            }
        });
        assert_eq!(children_listed(&daemon) - before, 1);
        let load = listing_load(&daemon);
        assert_eq!(load.running, 0, "{load:?}");
        assert!(load.admitted >= 1, "{load:?}");
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_daemon_on_the_fake_drive_syncs_both_ways() {
        let drive = FakeDrive::new();
        let dir = scratch("smoke");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();

        std::fs::write(daemon.mountpoint.join("hello.txt"), b"hi").unwrap();
        assert!(
            wait_until(Duration::from_secs(30), || {
                drive.tree().get("hello.txt") == Some(&Entry::File(Arc::new(b"hi".to_vec())))
            }),
            "a local write landed on Drive: {:?}",
            drive.tree()
        );

        drive.device().write("phone.txt", b"from the phone");
        let remote = daemon.mountpoint.join("phone.txt");
        assert!(
            wait_until(Duration::from_secs(30), || {
                std::fs::read(&remote).ok().as_deref() == Some(b"from the phone".as_slice())
            }),
            "a remote write reached the mount"
        );

        daemon.client.set_online(false);
        std::fs::write(daemon.mountpoint.join("offline.txt"), b"queued").unwrap();
        std::thread::sleep(Duration::from_secs(2));
        assert!(!drive.tree().contains_key("offline.txt"));
        daemon.client.set_online(true);
        assert!(
            wait_until(Duration::from_secs(60), || drive
                .tree()
                .contains_key("offline.txt")),
            "a write made offline landed once the link came back"
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The backup of folders and pins was tried once per change. One that failed
    /// offline waited for the next change, and nothing showed it (B68).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_settings_backup_that_failed_offline_is_made_once_online() {
        let backup = |daemon: &Daemon| match daemon.request(&Request::Diagnostics) {
            Ok(Response::Diagnostics { diagnostics }) => {
                diagnostics.profile_backup.unwrap_or_default()
            }
            other => panic!("unexpected answer {other:?}"),
        };
        let drive = FakeDrive::new();
        let dir = scratch("settings-backup");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let file = daemon.mountpoint.join("keep.txt");
        std::fs::write(&file, b"kept").unwrap();
        sync_folder(&daemon, &dir.join("docs"), "mirror");
        assert!(
            wait_until(Duration::from_secs(30), || {
                let state = backup(&daemon);
                state.saved_at.is_some() && state.due_since.is_none()
            }),
            "{:?}",
            backup(&daemon)
        );

        daemon.client.set_online(false);
        let path = file.to_string_lossy().into_owned();
        daemon.request(&Request::Pin { path }).unwrap();
        assert!(
            wait_until(Duration::from_secs(60), || {
                let state = backup(&daemon);
                state.error.is_some() && state.due_since.is_some()
            }),
            "{:?}",
            backup(&daemon)
        );

        daemon.client.set_online(true);
        assert!(
            wait_until(Duration::from_secs(60), || {
                let state = backup(&daemon);
                state.error.is_none() && state.due_since.is_none()
            }),
            "{:?}",
            backup(&daemon)
        );
        daemon.stop().unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The bytes and the sidecar in `staging/`, newest first.
    fn staged(dir: &Path) -> Vec<(PathBuf, PathBuf)> {
        let mut blobs: Vec<PathBuf> = std::fs::read_dir(dir.join("cache/staging"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_none())
            .collect();
        blobs.sort_by_key(|blob| {
            std::cmp::Reverse(std::fs::metadata(blob).unwrap().modified().unwrap())
        });
        blobs
            .into_iter()
            .map(|blob| (blob.clone(), blob.with_extension("json")))
            .collect()
    }

    /// What a daemon killed between staging a write, queueing it and discarding
    /// the one it replaced leaves in `staging/` (B384): the newest bytes without
    /// an op were taken for older ones and not uploaded, and older ones were
    /// queued over newer content by a later start.
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_kill_while_a_write_is_queued_keeps_the_newest_bytes() {
        let drive = FakeDrive::new();
        drive.device().write("edited", b"on Drive");
        let dir = scratch("kill-staging");
        let state = dir.join("client");
        let daemon = Daemon::start(&state, drive.client(1, Faults::lan())).unwrap();
        let paused = |paused| Request::SetSyncPaused {
            paused,
            until: None,
        };
        daemon.request(&paused(true)).unwrap();
        let mount = daemon.mountpoint.clone();
        // One file Drive has, and one whose create is still queued.
        for name in ["edited", "new"] {
            std::fs::write(mount.join(name), b"first").unwrap();
        }
        assert!(wait_until(Duration::from_secs(10), || staged(&state).len() == 2));
        daemon.stop().unwrap();
        let first = staged(&state);
        let named = |blob: &Path, later: i64| {
            let name = blob.file_name().unwrap().to_str().unwrap();
            let mut parts = name.rsplitn(3, '-');
            let (n, millis) = (parts.next().unwrap(), parts.next().unwrap());
            let millis = millis.parse::<i64>().unwrap() + later;
            blob.with_file_name(format!("{}-{millis}-{n}", parts.next().unwrap()))
        };
        for (blob, side) in &first {
            // Staged and never queued, and replaced but not discarded.
            for (later, bytes) in [(5, b"newer"), (-5, b"older")] {
                let at = named(blob, later);
                std::fs::write(&at, bytes).unwrap();
                std::fs::copy(side, at.with_extension("json")).unwrap();
            }
        }

        let daemon = Daemon::start(&state, drive.client(2, Faults::lan())).unwrap();
        for name in ["edited", "new"] {
            assert_eq!(std::fs::read(mount.join(name)).unwrap(), b"newer", "{name}");
        }
        daemon.request(&paused(false)).unwrap();
        assert!(wait_until(Duration::from_secs(30), || daemon.drained()));
        // A later start finds nothing to queue over it.
        let daemon = daemon.restart().unwrap();
        assert!(wait_until(Duration::from_secs(30), || daemon.drained()));
        let file = |content: &[u8]| Entry::File(Arc::new(content.to_vec()));
        assert_eq!(
            drive.tree().into_iter().collect::<Vec<_>>(),
            [
                ("edited".to_owned(), file(b"newer")),
                ("new".to_owned(), file(b"newer"))
            ]
        );
        assert!(staged(&state).is_empty(), "{:?}", staged(&state));
        daemon.stop().unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The ignore patterns were in the backup of a computer's settings, but no
    /// restore put them back, and a change of them alone was not backed up
    /// (B382).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_new_computer_leaves_out_what_the_old_one_left_out() {
        isolate_from_the_developer();
        let settings = pdfs_core::config::AppDirs::new().unwrap();
        let builtin = settings.load_config().resolved_ignore_patterns();
        let drive = FakeDrive::new();
        let dir = scratch("restore-patterns");
        let old = Daemon::start(&dir.join("old"), drive.client(1, Faults::lan())).unwrap();
        sync_folder(&old, &dir.join("docs"), "mirror");
        std::thread::sleep(Duration::from_secs(3));
        // As `pdfs sync ignore add` does it.
        settings
            .change_ignore_patterns(|list| list.push("*.scratch".into()))
            .unwrap();
        old.request(&Request::SyncNow { id: None }).unwrap();
        std::thread::sleep(Duration::from_secs(3));
        // A damaged file reads as the defaults, which must not get to the
        // backup.
        let config = std::fs::read(settings.config_path()).unwrap();
        std::fs::write(settings.config_path(), b"{\"ignore_pat").unwrap();
        old.request(&Request::SyncNow { id: None }).unwrap();
        std::thread::sleep(Duration::from_secs(3));
        std::fs::write(settings.config_path(), config).unwrap();
        old.stop().unwrap();

        // A new computer has none of the old one's settings.
        settings
            .change_ignore_patterns(|list| *list = builtin.clone())
            .unwrap();
        std::fs::remove_file(settings.machine_id_path()).unwrap();
        let new = Daemon::start(&dir.join("new"), drive.client(2, Faults::lan())).unwrap();
        let items = match new.request(&Request::ListRestorableFolders).unwrap() {
            Response::RestorableFolders { items } => items,
            other => panic!("unexpected answer {other:?}"),
        };
        assert_eq!(items.len(), 1);
        let local = dir.join("restored");
        new.request(&Request::RestoreSyncFolders {
            items: vec![control::RestoreItem {
                remote_uid: items[0].remote_uid.clone(),
                local_path: local.to_string_lossy().into_owned(),
                mode: "mirror".into(),
            }],
        })
        .unwrap();
        let restored = settings.load_config().resolved_ignore_patterns();
        new.stop().unwrap();
        settings
            .change_ignore_patterns(|list| *list = builtin.clone())
            .unwrap();
        assert_eq!(restored.last().map(String::as_str), Some("*.scratch"));
        assert_eq!(restored.len(), builtin.len() + 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// What the old computer kept offline is kept on the new one too: a file
    /// deep in My files that nothing there has listed, a whole folder, and a
    /// file in an on-demand folder that now has another local path.
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_new_computer_keeps_offline_what_the_old_one_kept() {
        isolate_from_the_developer();
        let settings = pdfs_core::config::AppDirs::new().unwrap();
        let drive = FakeDrive::new();
        let dir = scratch("restore-pins");
        let old = Daemon::start(&dir.join("old"), drive.client(1, Faults::lan())).unwrap();
        let ondemand = dir.join("ondemand");
        sync_folder(&old, &ondemand, "ondemand");
        let files = [
            (old.mountpoint.join("Work/a/plan.txt"), b"plan".repeat(500)),
            (
                old.mountpoint.join("Album/2026/one.jpg"),
                b"one".repeat(500),
            ),
            (ondemand.join("sub/photo.png"), b"photo".repeat(500)),
        ];
        for (path, content) in &files {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, content).unwrap();
        }
        assert!(wait_until(Duration::from_secs(30), || {
            old.pending().is_ok_and(|items| items.is_empty())
        }));
        let in_folder = files[2].0.canonicalize().unwrap();
        for path in ["Work/a/plan.txt", "Album", in_folder.to_str().unwrap()] {
            old.request(&Request::Pin { path: path.into() }).unwrap();
        }
        // The backup of the last pin is on Drive.
        std::thread::sleep(Duration::from_secs(5));
        old.stop().unwrap();

        std::fs::remove_file(settings.machine_id_path()).unwrap();
        let new = Daemon::start(&dir.join("new"), drive.client(2, Faults::lan())).unwrap();
        let items = match new.request(&Request::ListRestorableFolders).unwrap() {
            Response::RestorableFolders { items } => items,
            other => panic!("unexpected answer {other:?}"),
        };
        assert_eq!(items.len(), 1);
        let restored = dir.join("restored");
        new.request(&Request::RestoreSyncFolders {
            items: vec![control::RestoreItem {
                remote_uid: items[0].remote_uid.clone(),
                local_path: restored.to_string_lossy().into_owned(),
                mode: "ondemand".into(),
            }],
        })
        .unwrap();
        let pins = || match new.request(&Request::ListPins) {
            Ok(Response::Pins { pins }) => pins,
            other => panic!("pins: {other:?}"),
        };
        // Pins alone are asked for: listing a folder would bring it into the
        // tree, which the keeper has to do itself.
        let kept = wait_until(Duration::from_secs(60), || {
            let pins = pins();
            pins.len() == 3
                && pins
                    .iter()
                    .all(|pin| pin.cached || pin.is_dir == Some(true))
        });
        assert!(kept, "{:?}", pins());
        let photo = restored.canonicalize().unwrap().join("sub/photo.png");
        assert!(
            pins().iter().any(|pin| Path::new(&pin.path) == photo),
            "the pin opens by the path the file has here: {:?}",
            pins()
        );
        let cached = |folder: &str, name: &str| match new.request(&Request::ListDir {
            path: folder.into(),
        }) {
            Ok(Response::Entries { entries }) => entries.iter().any(|e| e.name == name && e.cached),
            _ => false,
        };
        assert!(wait_until(Duration::from_secs(30), || {
            cached("Album/2026", "one.jpg")
        }));

        // With the link gone, only a kept copy can answer the read.
        std::fs::metadata(new.mountpoint.join("Work/a/plan.txt")).unwrap();
        std::fs::metadata(&photo).unwrap();
        new.client.set_online(false);
        let read = [
            std::fs::read(new.mountpoint.join("Work/a/plan.txt")).unwrap(),
            std::fs::read(new.mountpoint.join("Album/2026/one.jpg")).unwrap(),
            std::fs::read(&photo).unwrap(),
        ];
        new.client.set_online(true);
        for (read, (path, content)) in read.iter().zip(&files) {
            assert!(read == content, "{} reads the same", path.display());
        }
        new.stop().unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A folder with files in it is not mounted over, and its files stay where
    /// they are; once it is empty, the mount comes up (B277, #67).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_mount_over_local_files_is_refused_and_leaves_them_alone() {
        let drive = FakeDrive::new();
        let dir = scratch("not-empty");
        let mountpoint = dir.join("mnt");
        std::fs::create_dir_all(mountpoint.join("Work")).unwrap();
        std::fs::write(mountpoint.join("notes.txt"), b"local only").unwrap();

        let error = Daemon::start(&dir, drive.client(1, Faults::lan()))
            .err()
            .expect("the mount must be refused");
        let found = error
            .get_ref()
            .and_then(|inner| inner.downcast_ref::<pdfs_core::mountpoint::NotEmpty>())
            .unwrap_or_else(|| panic!("refused for another reason: {error}"));
        assert_eq!(found.entries, ["Work", "notes.txt"]);
        assert!(!is_mounted(&mountpoint));
        assert_eq!(
            std::fs::read(mountpoint.join("notes.txt")).unwrap(),
            b"local only"
        );
        assert!(
            drive.tree().is_empty(),
            "nothing went to Drive: {:?}",
            drive.tree()
        );

        std::fs::remove_file(mountpoint.join("notes.txt")).unwrap();
        std::fs::remove_dir(mountpoint.join("Work")).unwrap();
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Write `bytes` at `offset` into an existing file, without truncating it.
    fn write_at(path: &Path, offset: u64, bytes: &[u8]) -> io::Result<()> {
        use std::os::unix::fs::FileExt;
        std::fs::OpenOptions::new()
            .write(true)
            .open(path)?
            .write_all_at(bytes, offset)
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_closed_empty_takes_a_second_write_at_once() {
        // The empty revision never counted as complete, so the next write
        // open before it drained was refused with EIO (B123).
        let drive = FakeDrive::new();
        let dir = scratch("empty-rewrite");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();

        let path = daemon.mountpoint.join("empty.txt");
        std::fs::write(&path, b"old").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            drive.tree().contains_key("empty.txt")
        }));
        std::fs::write(&path, b"").unwrap();
        write_at(&path, 0, b"filled").unwrap();
        assert!(
            wait_until(Duration::from_secs(30), || {
                drive.tree().get("empty.txt") == Some(&Entry::File(Arc::new(b"filled".to_vec())))
            }),
            "the second write landed: {:?}",
            drive.tree()
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_folder_made_while_the_drain_is_idle_reaches_drive_at_once() {
        // A new folder queued its create without waking the drain, so it sat
        // until the workers' 30 s idle poll (B160).
        let drive = FakeDrive::new();
        let dir = scratch("idle-mkdir");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty())
        }));

        std::fs::create_dir(daemon.mountpoint.join("x")).unwrap();
        assert!(
            wait_until(Duration::from_secs(10), || drive.lookup("x").is_some()),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_made_empty_while_the_drain_is_idle_reaches_drive_at_once() {
        // A new file's create waits for the release that attaches its bytes
        // to wake the drain. A file closed without any attached none, so it
        // sat until the workers' 30 s idle poll (B192).
        let drive = FakeDrive::new();
        let dir = scratch("idle-empty-create");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty())
        }));

        std::fs::write(daemon.mountpoint.join("e.md"), b"").unwrap();
        assert!(
            wait_until(Duration::from_secs(10), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.lookup("e.md").is_some()
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_new_file_still_being_written_is_sent_once() {
        // A worker with other work took a new file's create while the file was
        // still open, sent the file empty and then its bytes as a second
        // revision (B357).
        use std::io::Write;
        let drive = FakeDrive::new();
        let dir = scratch("sent-once");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        assert!(wait_until(Duration::from_secs(30), || daemon.drained()));
        let before = drive.event_count();

        let mut file = std::fs::File::create(daemon.mountpoint.join("slow.txt")).unwrap();
        // A folder is due at once and wakes the workers.
        std::fs::create_dir(daemon.mountpoint.join("other")).unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            drive.lookup("other").is_some()
        }));
        std::thread::sleep(Duration::from_secs(1));
        file.write_all(b"written slowly").unwrap();
        drop(file);
        assert!(wait_until(Duration::from_secs(4), || daemon.drained()));
        assert_eq!(
            drive.tree().get("slow.txt"),
            Some(&Entry::File(Arc::new(b"written slowly".to_vec())))
        );
        // One for the folder and one for the file.
        assert_eq!(drive.event_count() - before, 2);

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_whose_upload_was_not_read_back_takes_two_writes_at_once() {
        // The read-back after an upload went unanswered, and the drain let go of
        // the uploaded bytes without caching them. A partial write had nothing
        // to fill its gaps from, and the next open was refused with EIO (B157).
        let drive = FakeDrive::new();
        let dir = scratch("upload-not-read-back");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let path = daemon.mountpoint.join("f.txt");
        let file = |bytes: &[u8]| Some(Entry::File(Arc::new(bytes.to_vec())));

        std::fs::write(&path, b"first").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty())
                && drive.tree().get("f.txt").cloned() == file(b"first")
        }));
        daemon.client.lose_read_back_of_next_revision();
        std::fs::write(&path, b"0123456789").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty())
                && drive.tree().get("f.txt").cloned() == file(b"0123456789")
        }));
        write_at(&path, 2, b"ab").unwrap();
        write_at(&path, 6, b"cd").unwrap();
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.tree().get("f.txt").cloned() == file(b"01ab45cd89")
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );
        assert_eq!(drive.tree().len(), 1, "{:?}", drive.tree());

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_partial_write_over_bytes_never_read_takes_another_write_at_once() {
        // Nothing here ever read the file, so the release of a partial write
        // had no cached base to fill its gaps from and queued an incomplete
        // revision. The next write open on it failed with EIO (B204).
        let drive = FakeDrive::new();
        drive.device().write("f.txt", b"0123456789");
        let dir = scratch("partial-write-unread-base");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let path = daemon.mountpoint.join("f.txt");
        let file = |bytes: &[u8]| Some(Entry::File(Arc::new(bytes.to_vec())));

        write_at(&path, 2, b"ab").unwrap();
        write_at(&path, 6, b"cd").unwrap();
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.tree().get("f.txt").cloned() == file(b"01ab45cd89")
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );
        assert_eq!(drive.tree().len(), 1, "{:?}", drive.tree());

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The queued edit of a file never read here has gaps only Drive can fill.
    /// Offline, the next write, truncate or replacement of it failed with EIO
    /// (B428).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_partial_write_over_bytes_never_read_takes_more_changes_offline() {
        let drive = FakeDrive::new();
        let names = ["write", "shrink", "grow", "replace", "both"];
        for name in names {
            drive.device().write(name, b"0123456789");
        }
        let dir = scratch("partial-write-offline");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mnt = daemon.mountpoint.clone();
        // Listed, with their sizes, and never read.
        for name in names {
            assert_eq!(std::fs::metadata(mnt.join(name)).unwrap().len(), 10);
        }
        daemon.client.set_online(false);
        for name in names {
            write_at(&mnt.join(name), 2, b"ab").unwrap();
        }
        let resize = |name: &str, len: u64| {
            use std::os::unix::ffi::OsStrExt;
            let path = std::ffi::CString::new(mnt.join(name).as_os_str().as_bytes()).unwrap();
            // SAFETY: a NUL-terminated path that lives through the call.
            match unsafe { libc::truncate(path.as_ptr(), len as i64) } {
                0 => Ok(()),
                _ => Err(io::Error::last_os_error()),
            }
        };
        write_at(&mnt.join("write"), 6, b"cd").unwrap();
        resize("shrink", 3).unwrap();
        resize("grow", 12).unwrap();
        std::fs::write(mnt.join("replace"), b"new").unwrap();
        resize("both", 8).unwrap();
        write_at(&mnt.join("both"), 7, b"zz").unwrap();
        assert_eq!(std::fs::read(mnt.join("replace")).unwrap(), b"new");

        daemon.client.set_online(true);
        let expected: [(&str, &[u8]); 5] = [
            ("write", b"01ab45cd89"),
            ("shrink", b"01a"),
            ("grow", b"01ab456789\0\0"),
            ("replace", b"new"),
            ("both", b"01ab456zz"),
        ];
        let landed = || {
            let tree = drive.tree();
            daemon.drained()
                && tree.len() == expected.len()
                && expected.iter().all(|(name, bytes)| {
                    tree.get(*name) == Some(&Entry::File(Arc::new(bytes.to_vec())))
                })
        };
        assert!(
            wait_until(Duration::from_secs(60), landed),
            "{:?}",
            drive.tree()
        );
        for (name, bytes) in expected {
            assert_eq!(std::fs::read(mnt.join(name)).unwrap(), bytes, "{name}");
        }
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_deleted_offline_while_open_still_reads_and_takes_writes() {
        // Queuing the trash dropped the cached bytes the open handle reads,
        // and a partial write offline failed with EIO (B186).
        use std::io::{Read, Seek, SeekFrom, Write};
        let drive = FakeDrive::new();
        let dir = scratch("unlink-open-offline");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let path = daemon.mountpoint.join("f.txt");

        std::fs::write(&path, b"0123456789").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.drained()
                && drive.tree().get("f.txt") == Some(&Entry::File(Arc::new(b"0123456789".to_vec())))
        }));
        daemon.client.set_online(false);
        let mut file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&path)
            .unwrap();
        std::fs::remove_file(&path).unwrap();
        file.seek(SeekFrom::End(0)).unwrap();
        file.write_all(b"ab").unwrap();
        let mut read = Vec::new();
        file.seek(SeekFrom::Start(0)).unwrap();
        file.read_to_end(&mut read).unwrap();
        assert_eq!(read, b"0123456789ab");
        drop(file);

        daemon.client.set_online(true);
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty()) && drive.tree().is_empty()
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );
        // The bytes kept for the handle went once the trash landed with it
        // closed. The queue empties as the trash's row goes, a moment before
        // the eviction, so this waits too.
        let cached = || -> Vec<_> {
            std::fs::read_dir(dir.join("cache"))
                .unwrap()
                .filter_map(|e| e.ok())
                .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
                .map(|e| e.file_name())
                .collect()
        };
        assert!(
            wait_until(Duration::from_secs(30), || cached().is_empty()),
            "{:?}",
            cached()
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_stop_keeps_what_a_handle_wrote_before_its_release() {
        // close(2) returns before the kernel sends the release, and the stop
        // aborted the connection with the release still queued: the bytes of a
        // file just saved were never queued, and Drive kept it empty (B190).
        // A handle still open at the stop is the same case, held open.
        use std::io::Write;
        let drive = FakeDrive::new();
        let dir = scratch("stop-before-release");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mut file = std::fs::File::create(daemon.mountpoint.join("f.txt")).unwrap();
        file.write_all(b"0123456789").unwrap();

        let daemon = daemon.restart().unwrap();
        drop(file);
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.tree().get("f.txt")
                        == Some(&Entry::File(Arc::new(b"0123456789".to_vec())))
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_write_that_failed_on_a_short_outage_goes_out_soon_after_the_link_returns() {
        // Only the drain met the outage, and it never took the mount offline:
        // no probe saw the link come back, and the write sat out its backoff
        // (B189).
        let drive = FakeDrive::new();
        let dir = scratch("short-outage");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        std::fs::write(daemon.mountpoint.join("g.txt"), b"g").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty()) && drive.tree().len() == 1
        }));

        daemon.client.set_online(false);
        std::fs::write(daemon.mountpoint.join("f.txt"), b"0123456789").unwrap();
        // Usually the drain meets the outage first. Another caller (the event
        // poll, a sync pass) can meet it first and take the mount offline,
        // and then the drain claims nothing and the write has no failed
        // attempt to wait out. Both must end with the write going out soon
        // after the link returns.
        assert!(wait_until(Duration::from_secs(30), || {
            daemon
                .pending()
                .is_ok_and(|items| items.iter().any(|item| item.attempts > 0))
                || daemon.online().is_ok_and(|online| !online)
        }));
        // The drain records the failure just before it takes the mount
        // offline. Left online, only the event poll would, much later.
        assert!(wait_until(Duration::from_secs(2), || daemon
            .online()
            .is_ok_and(|online| !online)));
        daemon.client.set_online(true);
        // The probe that sees the link return runs 2 s after the drop, then
        // 6 s, and a loaded run can reach this line after the first one. So
        // the 3 s below count from the mount being back, not from the link:
        // an op left on its backoff waits 4 s or more after its failure.
        assert!(wait_until(Duration::from_secs(30), || daemon
            .online()
            .unwrap_or(false)));
        assert!(
            wait_until(Duration::from_secs(3), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.tree().get("f.txt")
                        == Some(&Entry::File(Arc::new(b"0123456789".to_vec())))
            }),
            "{:?}",
            daemon.pending()
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_new_file_deleted_while_open_as_its_create_lands_still_reads() {
        // The create's op was retired and the tree still had the placeholder.
        // The queue read empty, and the delete trashed the node by its real
        // uid, which the tree did not have yet: it took the open file for
        // closed and dropped the bytes its handle reads (B257).
        use std::io::{Read, Seek, SeekFrom, Write};
        let drive = FakeDrive::new();
        let dir = scratch("delete-open-as-create-lands");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let path = daemon.mountpoint.join("f.txt");

        let landing = daemon.client.hold_next_landing_of_any();
        std::fs::write(&path, b"0123456789").unwrap();
        assert!(wait_until(Duration::from_secs(30), || landing.reached()));
        assert!(!daemon.drained(), "the landing create is counted");
        let mut file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&path)
            .unwrap();
        drop(landing);
        assert!(wait_until(Duration::from_secs(30), || daemon.drained()));

        daemon.client.set_online(false);
        std::fs::remove_file(&path).unwrap();
        file.seek(SeekFrom::End(0)).unwrap();
        file.write_all(b"ab").unwrap();
        let mut read = Vec::new();
        file.seek(SeekFrom::Start(0)).unwrap();
        file.read_to_end(&mut read).unwrap();
        assert_eq!(read, b"0123456789ab");
        drop(file);

        daemon.client.set_online(true);
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.drained() && drive.tree().is_empty()
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_request_for_a_new_file_as_its_create_lands_finds_it() {
        // The create had landed and the tree still had the placeholder. A
        // request for the file by its path was sent to Drive with the
        // placeholder's uid, and answered that there is no such file.
        let drive = FakeDrive::new();
        let dir = scratch("pin-as-create-lands");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();

        let landing = daemon.client.hold_next_landing_of_any();
        std::fs::write(daemon.mountpoint.join("f.txt"), b"0123456789").unwrap();
        assert!(wait_until(Duration::from_secs(30), || landing.reached()));
        let pinned = std::thread::scope(|scope| {
            let pin = scope.spawn(|| {
                daemon.request(&Request::Pin {
                    path: "f.txt".into(),
                })
            });
            std::thread::sleep(Duration::from_millis(500));
            drop(landing);
            pin.join().unwrap()
        });
        assert!(matches!(pinned, Ok(Response::Ok { .. })), "{pinned:?}");
        assert!(wait_until(Duration::from_secs(30), || daemon.drained()));
        let pins = daemon.request(&Request::ListPins);
        assert!(
            matches!(&pins, Ok(Response::Pins { pins }) if pins.len() == 1 && pins[0].cached),
            "{pins:?}"
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_new_file_deleted_while_it_is_read_back_stays_deleted() {
        // The create landed, and the file was deleted while the drain read the
        // node back. The answer put the row of the deleted file back, and the
        // folder's next listing showed it, next to a new file of its name.
        let drive = FakeDrive::new();
        let dir = scratch("delete-as-create-is-read-back");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let path = daemon.mountpoint.join("f.txt");

        let landing = daemon.client.hold_next_landing_of_any();
        std::fs::write(&path, b"0123456789").unwrap();
        assert!(wait_until(Duration::from_secs(30), || landing.reached()));
        let uid = drive.lookup("f.txt").unwrap();
        let read_back = daemon.client.hold_answer_to_next_read(&uid);
        drop(landing);
        assert!(wait_until(Duration::from_secs(30), || read_back.reached()));
        std::fs::remove_file(&path).unwrap();
        assert!(wait_until(Duration::from_secs(30), || drive
            .tree()
            .is_empty()));
        drop(read_back);
        assert!(wait_until(Duration::from_secs(30), || daemon.drained()));

        assert!(!path.exists());
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let row = reopen(&dir).node_by_uid(&uid.to_string()).unwrap();
        assert!(row.as_ref().is_none_or(|node| node.trashed), "{row:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_restart_does_not_bring_back_the_write_of_a_file_deleted_while_open() {
        // The bytes kept for the open handle outlived a restart, which queued
        // them again as a revision; the trash then landed and removed them, and
        // the revision retried on a missing blob for good (B188).
        use std::io::Write;
        let drive = FakeDrive::new();
        let dir = scratch("unlink-open-restart");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let path = daemon.mountpoint.join("f.txt");

        std::fs::write(&path, b"0123456789").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.drained()
                && drive.tree().get("f.txt") == Some(&Entry::File(Arc::new(b"0123456789".to_vec())))
        }));
        daemon.client.set_online(false);
        std::fs::write(&path, b"abcdef").unwrap();
        let mut file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&path)
            .unwrap();
        std::fs::remove_file(&path).unwrap();
        file.write_all(b"xy").unwrap();
        drop(file);

        let daemon = daemon.restart().unwrap();
        daemon.client.set_online(true);
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty()) && drive.tree().is_empty()
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_write_opened_as_an_upload_lands_takes_the_landed_revision_as_its_base() {
        // An upload landed and the drain let go of its blob before the tree had
        // the node. A partial write opened in between took the revision the
        // upload replaced as its base, found none of its bytes cached, and
        // queued an incomplete revision: the next write open failed with EIO
        // (B170).
        let drive = FakeDrive::new();
        let dir = scratch("write-opened-as-upload-lands");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let path = daemon.mountpoint.join("f.txt");
        let file = |bytes: &[u8]| Some(Entry::File(Arc::new(bytes.to_vec())));

        std::fs::write(&path, b"first").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty())
                && drive.tree().get("f.txt").cloned() == file(b"first")
        }));
        let uid = drive.lookup("f.txt").unwrap();
        let landing = daemon.client.hold_next_landing(&uid);
        std::fs::write(&path, b"0123456789").unwrap();
        assert!(wait_until(Duration::from_secs(30), || landing.reached()));
        write_at(&path, 2, b"ab").unwrap();
        drop(landing);
        write_at(&path, 6, b"cd").unwrap();
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.tree().get("f.txt").cloned() == file(b"01ab45cd89")
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );
        assert_eq!(drive.tree().len(), 1, "{:?}", drive.tree());

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_renamed_while_its_upload_is_read_back_keeps_its_new_name() {
        // The rename landed while the drain read the uploaded file back. The
        // answer still had the old name, and the drain found no rename queued,
        // so the mount showed the file under its old name and the new one
        // answered ENOENT (B172).
        let drive = FakeDrive::new();
        let dir = scratch("renamed-while-read-back");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mnt = daemon.mountpoint.clone();
        let file = |bytes: &[u8]| Some(Entry::File(Arc::new(bytes.to_vec())));

        std::fs::write(mnt.join("a.txt"), b"first").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty())
                && drive.tree().get("a.txt").cloned() == file(b"first")
        }));
        let uid = drive.lookup("a.txt").unwrap();
        let mut held = daemon.client.hold_answer_to_next_read(&uid);
        std::fs::write(mnt.join("a.txt"), b"second").unwrap();
        assert!(wait_until(Duration::from_secs(30), || held.reached()));
        std::fs::rename(mnt.join("a.txt"), mnt.join("f.txt")).unwrap();
        // Each read is answered in turn until the upload's op is retired; the
        // answer to the read-back after it is held until the rename has landed.
        let reading_back = loop {
            if daemon
                .pending()
                .is_ok_and(|items| items.iter().all(|op| op.kind != "revision"))
            {
                break held;
            }
            let next = daemon.client.hold_answer_to_next_read(&uid);
            drop(held);
            assert!(wait_until(Duration::from_secs(30), || next.reached()));
            held = next;
        };
        assert!(
            wait_until(Duration::from_secs(30), || drive.lookup("f.txt").is_some()),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );
        drop(reading_back);
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.tree().get("f.txt").cloned() == file(b"second")
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );
        // Long enough for the drain to have put the read-back into the tree.
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(std::fs::read(mnt.join("f.txt")).unwrap(), b"second");
        assert!(!mnt.join("a.txt").exists());

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_deleted_as_its_create_lands_is_trashed_on_drive() {
        // The drain had retired the create and the tree still had the file
        // under its stand-in. The delete found no op left to drop and took the
        // file for one Drive had never seen, so Drive kept it (B173).
        let drive = FakeDrive::new();
        let dir = scratch("deleted-as-create-lands");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let path = daemon.mountpoint.join("c.bin");

        let create = daemon.client.hold_reply_to_next_create();
        daemon.write_new(&path, b"abc").unwrap();
        assert!(wait_until(Duration::from_secs(30), || create.reached()));
        let uid = drive.lookup("c.bin").unwrap();
        let landing = daemon.client.hold_next_landing(&uid);
        drop(create);
        assert!(wait_until(Duration::from_secs(30), || landing.reached()));
        std::fs::remove_file(&path).unwrap();
        drop(landing);
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.lookup("c.bin").is_none()
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );
        assert!(!path.exists());

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The trash of a file deleted as it was sent is retried like any other. The
    /// node had no row here, so the retry read it from Drive, gave the deleted
    /// file a row and waited five seconds more (B425).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_deleted_as_it_is_sent_gets_no_row_from_its_retried_trash() {
        let drive = FakeDrive::new();
        let dir = scratch("withdrawn-create-retried");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let path = daemon.mountpoint.join("c.bin");

        let create = daemon.client.hold_reply_to_next_create();
        daemon.write_new(&path, b"abc").unwrap();
        assert!(wait_until(Duration::from_secs(30), || create.reached()));
        std::fs::remove_file(&path).unwrap();
        daemon.client.drop_next_trash();
        take_logged();
        drop(create);
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.lookup("c.bin").is_none()
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );
        let logged = take_logged();
        assert!(
            logged.iter().any(|line| line.contains("queued")),
            "the first trash was to fail: {logged:?}"
        );
        assert!(
            !logged.iter().any(|line| line.contains("re-interned")),
            "{logged:?}"
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_renamed_and_listed_as_its_create_lands_is_there_once() {
        // Drive had made the file and its answer was on its way when the file
        // was renamed here and its folder listed again. The listing had the
        // file twice, by the old name from Drive and by the new one from the
        // queue. The landing joined the two and left the first in the folder,
        // where no delete reached it (B380).
        let drive = FakeDrive::new();
        let dir = scratch("listed-as-create-lands");
        drive.device().mkdir("docs");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        std::thread::sleep(Duration::from_secs(2));
        let docs = daemon.mountpoint.join("docs");
        let names = || {
            let mut names: Vec<String> = std::fs::read_dir(&docs)
                .unwrap()
                .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        };
        assert!(names().is_empty());

        let create = daemon.client.hold_reply_to_next_create();
        daemon.write_new(&docs.join("old.txt"), b"abc").unwrap();
        assert!(wait_until(Duration::from_secs(30), || create.reached()));
        std::fs::rename(docs.join("old.txt"), docs.join("new.txt")).unwrap();
        drive.device().write("docs/other.txt", b"elsewhere");
        assert!(wait_until(Duration::from_secs(30), || {
            names().contains(&"other.txt".to_owned())
        }));
        drop(create);
        assert!(wait_until(Duration::from_secs(30), || daemon.drained()));
        assert_eq!(names(), ["new.txt", "other.txt"]);

        std::fs::remove_file(docs.join("new.txt")).unwrap();
        assert!(wait_until(Duration::from_secs(30), || daemon.drained()));
        assert_eq!(names(), ["other.txt"]);
        assert!(drive.lookup("docs/new.txt").is_none());
        assert!(drive.lookup("docs/old.txt").is_none());

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_replaced_as_its_create_lands_is_trashed_on_drive() {
        // The same race as B173, through a rename onto the file: the replace
        // found no op left to drop and took the file for one Drive had never
        // seen. Drive kept it under the name, and the next rename of that name
        // moved it instead of the file that replaced it (B175).
        let drive = FakeDrive::new();
        let dir = scratch("replaced-as-create-lands");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mnt = daemon.mountpoint.clone();
        std::fs::write(mnt.join("b.txt"), b"new").unwrap();
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.lookup("b.txt").is_some()
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );

        let create = daemon.client.hold_reply_to_next_create();
        daemon.write_new(&mnt.join("a.txt"), b"old").unwrap();
        assert!(wait_until(Duration::from_secs(30), || create.reached()));
        let uid = drive.lookup("a.txt").unwrap();
        let landing = daemon.client.hold_next_landing(&uid);
        drop(create);
        assert!(wait_until(Duration::from_secs(30), || landing.reached()));
        std::fs::rename(mnt.join("b.txt"), mnt.join("a.txt")).unwrap();
        drop(landing);
        std::fs::rename(mnt.join("a.txt"), mnt.join("d")).unwrap();
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.lookup("a.txt").is_none()
                    && drive.tree().get("d") == Some(&Entry::File(Arc::new(b"new".to_vec())))
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );
        assert_eq!(std::fs::read(mnt.join("d")).unwrap(), b"new");
        assert!(!mnt.join("a.txt").exists());

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_replaced_as_its_create_lands_still_reads_through_an_open_handle() {
        // The landing moved the queued write to the uid Drive gave the file,
        // and the tree still had the stand-in. The replace looked for the
        // bytes to keep under the stand-in, found none and dropped them: the
        // open handle then read an empty file (B351).
        use std::os::unix::fs::FileExt;
        let drive = FakeDrive::new();
        let dir = scratch("replaced-open-as-create-lands");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mnt = daemon.mountpoint.clone();
        std::fs::write(mnt.join("b.txt"), b"new").unwrap();
        assert!(wait_until(Duration::from_secs(30), || daemon.drained()));

        let create = daemon.client.hold_reply_to_next_create();
        daemon.write_new(&mnt.join("a.txt"), b"old").unwrap();
        assert!(wait_until(Duration::from_secs(30), || create.reached()));
        std::fs::write(mnt.join("a.txt"), b"old contents").unwrap();
        let reader = std::fs::File::open(mnt.join("a.txt")).unwrap();
        let uid = drive.lookup("a.txt").unwrap();
        let landing = daemon.client.hold_next_landing(&uid);
        drop(create);
        assert!(wait_until(Duration::from_secs(30), || landing.reached()));
        std::fs::rename(mnt.join("b.txt"), mnt.join("a.txt")).unwrap();
        let read = || {
            let mut buf = [0; 64];
            let n = reader.read_at(&mut buf, 0).unwrap();
            buf[..n].to_vec()
        };
        // Time enough for the old file's trash, which found it closed under
        // the uid Drive gave it and dropped its bytes and row. Nothing is read
        // before, or the kernel answers from its page cache.
        std::thread::sleep(Duration::from_secs(1));
        assert_eq!(read(), b"old contents");
        drop(landing);
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.drained()
                    && drive.tree().get("a.txt") == Some(&Entry::File(Arc::new(b"new".to_vec())))
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );
        assert_eq!(read(), b"old contents");
        drop(reader);
        assert_eq!(std::fs::read(mnt.join("a.txt")).unwrap(), b"new");
        assert_eq!(drive.tree().len(), 1, "{:?}", drive.tree());

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_read_as_its_create_lands_has_its_bytes() {
        // The landing moved the queued write to the uid Drive gave the file.
        // A read that still knew the file by its stand-in found no write
        // queued under it, took the file for one never written and read it
        // empty (B179).
        let drive = FakeDrive::new();
        let dir = scratch("read-as-create-lands");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mnt = daemon.mountpoint.clone();
        let create = daemon.client.hold_reply_to_next_create();
        daemon.write_new(&mnt.join("a.txt"), b"old").unwrap();
        assert!(wait_until(Duration::from_secs(30), || create.reached()));
        std::fs::write(mnt.join("a.txt"), b"newer").unwrap();
        let uid = drive.lookup("a.txt").unwrap();
        let landing = daemon.client.hold_next_landing(&uid);
        drop(create);
        assert!(wait_until(Duration::from_secs(30), || landing.reached()));
        assert_eq!(std::fs::read(mnt.join("a.txt")).unwrap(), b"newer");
        drop(landing);
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.tree().get("a.txt") == Some(&Entry::File(Arc::new(b"newer".to_vec())))
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_discarded_change_is_undone_here_and_never_sent() {
        let drive = FakeDrive::new();
        for name in ["keep.txt", "edit.txt", "gone.txt"] {
            drive.device().write(name, b"remote");
        }
        let before = drive.tree();
        let dir = scratch("discard");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mnt = daemon.mountpoint.clone();
        let paused = |paused| Request::SetSyncPaused {
            paused,
            until: None,
        };
        daemon.request(&paused(true)).unwrap();
        std::fs::rename(mnt.join("keep.txt"), mnt.join("moved.txt")).unwrap();
        std::fs::write(mnt.join("edit.txt"), b"local").unwrap();
        std::fs::remove_file(mnt.join("gone.txt")).unwrap();
        std::fs::write(mnt.join("new.txt"), b"new").unwrap();
        std::fs::create_dir(mnt.join("dir")).unwrap();
        std::fs::rename(mnt.join("edit.txt"), mnt.join("edited.txt")).unwrap();

        // The queue says which changes share a node, so the app can name
        // every change a discard drops, and which nodes Drive never had.
        let queued = daemon.pending().unwrap();
        let on = |name: &str| -> Vec<&PendingOpInfo> {
            queued.iter().filter(|op| op.path.ends_with(name)).collect()
        };
        // By node, not by path: the path an op shows may still be the old
        // name for a moment after the rename.
        let edit = queued
            .iter()
            .find(|op| op.kind == "revision")
            .expect("the edit is queued");
        let same: Vec<&str> = queued
            .iter()
            .filter(|op| op.node == edit.node)
            .map(|op| op.kind.as_str())
            .collect();
        assert!(!edit.node.is_empty());
        assert_eq!(same, ["revision", "rename"], "{queued:?}");
        assert!(!edit.local_only);
        assert!(on("new.txt").iter().all(|op| op.local_only), "{queued:?}");
        assert!(
            on("moved.txt").iter().all(|op| !op.local_only),
            "{queued:?}"
        );

        // Discarding one change drops the others queued on its node.
        for _ in 0..10 {
            let Some(op) = daemon.pending().unwrap().into_iter().next() else {
                break;
            };
            let reply = daemon.request(&Request::DiscardPendingOp { id: op.id });
            assert!(
                matches!(reply, Ok(Response::Ok { .. })),
                "{op:?}: {reply:?}"
            );
        }
        assert!(daemon.pending().unwrap().is_empty());
        let mut names: Vec<_> = std::fs::read_dir(&mnt)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter(|name| name.ends_with(".txt") || name == "dir")
            .collect();
        names.sort();
        assert_eq!(names, ["edit.txt", "gone.txt", "keep.txt"]);
        for name in &names {
            assert_eq!(std::fs::read(mnt.join(name)).unwrap(), b"remote", "{name}");
        }

        daemon.request(&paused(false)).unwrap();
        std::thread::sleep(Duration::from_secs(2));
        assert_eq!(drive.tree(), before);

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_refused_change_shows_on_its_node_until_it_is_discarded() {
        let drive = FakeDrive::new();
        let dir = scratch("issue-on-node");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mnt = daemon.mountpoint.clone();
        drive.set_quota(10);
        std::fs::write(mnt.join("big.bin"), [0u8; 64]).unwrap();
        std::fs::write(mnt.join("small.txt"), b"ok").unwrap();
        let list = || {
            let path = mnt.to_string_lossy().into_owned();
            match daemon.request(&Request::ListDir { path }) {
                Ok(Response::Entries { entries }) => entries
                    .into_iter()
                    .filter(|entry| entry.name.contains('.'))
                    .map(|entry| (entry.name, entry.issue))
                    .collect::<BTreeMap<_, _>>(),
                other => panic!("the daemon did not list the root: {other:?}"),
            }
        };
        let refused = BTreeMap::from([
            ("big.bin".to_string(), Some(SyncIssue::Quota)),
            ("small.txt".to_string(), None),
        ]);
        assert!(
            wait_until(Duration::from_secs(30), || list() == refused),
            "{:?} {:?}",
            list(),
            daemon.pending()
        );

        let op = daemon.pending().unwrap().remove(0);
        let reply = daemon.request(&Request::DiscardPendingOp { id: op.id });
        assert!(matches!(reply, Ok(Response::Ok { .. })), "{reply:?}");
        assert_eq!(list(), BTreeMap::from([("small.txt".to_string(), None)]));

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_refresh_right_after_an_upload_keeps_the_revision_it_sealed() {
        // Drive answered a listing taken half a second after it committed a
        // revision with the revision before it. The refresh put that size in
        // the tree, and the file read back empty until the folder was listed
        // again (B334, seen in the account run).
        let drive = FakeDrive::new();
        let dir = scratch("refresh-after-own-revision");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mnt = daemon.mountpoint.clone();
        std::fs::create_dir(mnt.join("d")).unwrap();
        daemon.write_new(&mnt.join("d/f.bin"), b"first").unwrap();
        let landed = |bytes: &[u8]| {
            let bytes = bytes.to_vec();
            wait_until(Duration::from_secs(30), || {
                daemon.drained()
                    && drive.tree().get("d/f.bin") == Some(&Entry::File(Arc::new(bytes.clone())))
            })
        };
        assert!(
            landed(b"first"),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );
        std::fs::write(mnt.join("d/f.bin"), b"second, and longer").unwrap();
        assert!(
            landed(b"second, and longer"),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );

        let path = mnt.join("d").to_string_lossy().into_owned();
        // The queue empties before the read-back after the upload is done,
        // and the fault below must not meet the read-back.
        let size_in_tree = || match daemon.request(&Request::ListDir { path: path.clone() }) {
            Ok(Response::Entries { entries }) => entries.first().map(|entry| entry.size),
            _ => None,
        };
        assert!(wait_until(Duration::from_secs(30), || size_in_tree() == Some(18)));
        let uid = drive.lookup("d/f.bin").unwrap();
        daemon.client.answer_reads_one_revision_behind(&uid, 4);
        let refresh = Request::Refresh {
            scope: RefreshScope::Dir { path: path.clone() },
        };
        assert!(matches!(daemon.request(&refresh), Ok(Response::Ok { .. })));
        let Ok(Response::Entries { entries }) = daemon.request(&Request::ListDir { path }) else {
            panic!("the daemon did not list d");
        };
        let sizes: Vec<_> = entries
            .iter()
            .map(|entry| (entry.name.as_str(), entry.size))
            .collect();
        assert_eq!(sizes, [("f.bin", 18)]);
        assert_eq!(
            std::fs::read(mnt.join("d/f.bin")).unwrap(),
            b"second, and longer"
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn an_upload_read_back_before_drive_shows_its_revision_keeps_the_new_size() {
        // Drive answered the read-back right after an upload with the revision
        // before. The drain noted that revision as the one it sealed, and a
        // listing still at it kept the old size (B340).
        let drive = FakeDrive::new();
        let dir = scratch("read-back-behind");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mnt = daemon.mountpoint.clone();
        std::fs::create_dir(mnt.join("d")).unwrap();
        daemon.write_new(&mnt.join("d/f.bin"), b"first").unwrap();
        let landed = |bytes: &[u8]| {
            let bytes = bytes.to_vec();
            wait_until(Duration::from_secs(30), || {
                daemon.drained()
                    && drive.tree().get("d/f.bin") == Some(&Entry::File(Arc::new(bytes.clone())))
            })
        };
        assert!(
            landed(b"first"),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );

        // A file with one revision has none before it, so no read is answered
        // behind until the upload below seals the second.
        let uid = drive.lookup("d/f.bin").unwrap();
        daemon.client.answer_reads_one_revision_behind(&uid, 2);
        std::fs::write(mnt.join("d/f.bin"), b"second, and longer").unwrap();
        assert!(
            landed(b"second, and longer"),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );

        let path = mnt.join("d").to_string_lossy().into_owned();
        let refresh = Request::Refresh {
            scope: RefreshScope::Dir { path: path.clone() },
        };
        assert!(matches!(daemon.request(&refresh), Ok(Response::Ok { .. })));
        let Ok(Response::Entries { entries }) = daemon.request(&Request::ListDir { path }) else {
            panic!("the daemon did not list d");
        };
        let sizes: Vec<_> = entries
            .iter()
            .map(|entry| (entry.name.as_str(), entry.size))
            .collect();
        assert_eq!(sizes, [("f.bin", 18)]);
        assert_eq!(
            std::fs::read(mnt.join("d/f.bin")).unwrap(),
            b"second, and longer"
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_refresh_shows_another_devices_revision_at_once() {
        // A refresh dropped the daemon's listing, but the kernel kept the
        // folder's entries and sizes for up to `TTL`, so a stat of a name it
        // knew never asked: the account run's restore case waited 25 s for
        // its refresh to show the restored version.
        let drive = FakeDrive::new();
        let dir = scratch("refresh-reaches-kernel");
        // No event brings the change: only the refresh can.
        let faults = Faults {
            event_delay: Duration::from_secs(120),
            ..Faults::lan()
        };
        drive.device().mkdir("d");
        drive.device().write("d/f.txt", b"short");
        let daemon = Daemon::start(&dir, drive.client(1, faults)).unwrap();
        let mnt = daemon.mountpoint.clone();
        assert_eq!(std::fs::read(mnt.join("d/f.txt")).unwrap(), b"short");

        drive
            .device()
            .write("d/f.txt", b"a longer version from elsewhere");
        let path = mnt.join("d").to_string_lossy().into_owned();
        let refresh = Request::Refresh {
            scope: RefreshScope::Dir { path },
        };
        assert!(matches!(daemon.request(&refresh), Ok(Response::Ok { .. })));
        assert_eq!(
            std::fs::metadata(mnt.join("d/f.txt")).unwrap().len(),
            31,
            "the kernel still had the size from before the refresh"
        );
        assert_eq!(
            std::fs::read(mnt.join("d/f.txt")).unwrap(),
            b"a longer version from elsewhere"
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_folder_whose_mkdir_is_queued_lists_after_a_refresh() {
        // Once its listing was dropped, the folder was asked of Drive by its
        // stand-in, and every listing and lookup in it failed with EIO until
        // its mkdir landed (B125).
        let drive = FakeDrive::new();
        let dir = scratch("queued-folder-refresh");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mnt = daemon.mountpoint.clone();
        let paused = |paused| Request::SetSyncPaused {
            paused,
            until: None,
        };
        daemon.request(&paused(true)).unwrap();
        std::fs::create_dir(mnt.join("d")).unwrap();
        std::fs::write(mnt.join("d/f.txt"), b"queued").unwrap();
        let path = mnt.join("d").to_string_lossy().into_owned();
        let refresh = Request::Refresh {
            scope: RefreshScope::Dir { path: path.clone() },
        };
        assert!(matches!(daemon.request(&refresh), Ok(Response::Ok { .. })));
        let Ok(Response::Entries { entries }) = daemon.request(&Request::ListDir { path }) else {
            panic!("the daemon did not list d");
        };
        let names: Vec<_> = entries.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(names, ["f.txt"]);
        assert_eq!(std::fs::read(mnt.join("d/f.txt")).unwrap(), b"queued");
        daemon.request(&paused(false)).unwrap();
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.tree().get("d/f.txt")
                        == Some(&Entry::File(Arc::new(b"queued".to_vec())))
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_moved_while_its_create_was_on_the_wire_keeps_its_new_name() {
        // The move queued behind the create landed while the drain read the
        // new node back. The answer still had the old name, and the drain no
        // longer found the move queued, so the mount showed the old name in
        // the new folder (B161).
        let drive = FakeDrive::new();
        let dir = scratch("moved-while-created");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mnt = daemon.mountpoint.clone();
        std::fs::create_dir(mnt.join("x")).unwrap();
        std::fs::create_dir(mnt.join("y")).unwrap();
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty()) && drive.lookup("y").is_some()
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );

        let create = daemon.client.hold_reply_to_next_create();
        daemon.write_new(&mnt.join("x/c.bin"), b"abc").unwrap();
        assert!(wait_until(Duration::from_secs(30), || create.reached()));
        std::fs::rename(mnt.join("x/c.bin"), mnt.join("y/d")).unwrap();
        let uid = drive.lookup("x/c.bin").unwrap();
        // Each read-back is answered in turn until the create is retired; the
        // answer to the next one is held until the move has landed. A new
        // folder wakes the drain for the move.
        let mut held = create;
        let adopting = loop {
            let next = daemon.client.hold_answer_to_next_read(&uid);
            drop(held);
            assert!(wait_until(Duration::from_secs(30), || next.reached()));
            if daemon
                .pending()
                .is_ok_and(|items| items.iter().all(|op| op.kind != "create"))
            {
                break next;
            }
            held = next;
        };
        std::fs::create_dir(mnt.join("z")).unwrap();
        assert!(
            wait_until(Duration::from_secs(10), || drive.lookup("y/d").is_some()),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );
        drop(adopting);

        let file = Some(Entry::File(Arc::new(b"abc".to_vec())));
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.tree().get("y/d").cloned() == file
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );
        let names: Vec<_> = std::fs::read_dir(mnt.join("y"))
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        assert_eq!(names, ["d"]);

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_renamed_while_its_create_is_read_back_keeps_its_new_name() {
        // The create had landed and the drain was reading the node back. The
        // rename came after the drain's first look for a queued rename, and
        // landed before its second, so neither saw it. The answer still had
        // the old name, which the tree took back. A rename over the new name
        // then found nothing to replace and waited on its own name (B309).
        let drive = FakeDrive::new();
        let dir = scratch("renamed-while-read-back");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mnt = daemon.mountpoint.clone().join("x");
        std::fs::create_dir(&mnt).unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty()) && drive.lookup("x").is_some()
        }));

        let create = daemon.client.hold_reply_to_next_create();
        daemon.write_new(&mnt.join("d"), b"abc").unwrap();
        assert!(wait_until(Duration::from_secs(30), || create.reached()));
        let uid = drive.lookup("x/d").unwrap();
        // Answer read-backs in turn until the create is retired; hold the
        // first one after that, which is the adoption's.
        let mut held = create;
        let adopting = loop {
            let next = daemon.client.hold_answer_to_next_read(&uid);
            drop(held);
            assert!(wait_until(Duration::from_secs(30), || next.reached()));
            if daemon
                .pending()
                .is_ok_and(|items| items.iter().all(|op| op.kind != "create"))
            {
                break next;
            }
            held = next;
        };
        std::fs::rename(mnt.join("d"), mnt.join("b.txt")).unwrap();
        assert!(
            wait_until(Duration::from_secs(10), || drive
                .lookup("x/b.txt")
                .is_some()),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );
        drop(adopting);
        // Before any listing or event could put it right.
        std::thread::sleep(Duration::from_millis(100));
        assert!(mnt.join("b.txt").exists() && !mnt.join("d").exists());
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
            }),
            "{:?}",
            daemon.pending()
        );

        let names: Vec<_> = std::fs::read_dir(&mnt)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        assert_eq!(names, ["b.txt"]);
        // And a rename over it replaces it, as it does on any file.
        daemon.write_new(&mnt.join("e.md"), b"new").unwrap();
        std::fs::rename(mnt.join("e.md"), mnt.join("b.txt")).unwrap();
        let file = Some(Entry::File(Arc::new(b"new".to_vec())));
        assert!(
            wait_until(Duration::from_secs(10), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.tree().get("x/b.txt").cloned() == file
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_read_back_before_drive_committed_it_keeps_its_bytes() {
        // Drive listed the new file a moment before its create was committed,
        // with no revision and no size. The drain took that answer for the
        // file, and a read right after the create landed found it empty
        // (B163).
        let drive = FakeDrive::new();
        let dir = scratch("read-back-unrevised");
        // The feed reports the file as it is long after the read.
        let faults = Faults {
            event_delay: Duration::from_secs(60),
            ..Faults::lan()
        };
        let daemon = Daemon::start(&dir, drive.client(1, faults)).unwrap();
        let mnt = daemon.mountpoint.clone();
        // A folder made here is listed from the tree, not from Drive.
        std::fs::create_dir(mnt.join("x")).unwrap();
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty()) && drive.lookup("x").is_some()
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );
        take_logged();

        let create = daemon.client.hold_reply_to_next_create();
        daemon.write_new(&mnt.join("x/c.bin"), b"abc").unwrap();
        assert!(wait_until(Duration::from_secs(30), || create.reached()));
        let uid = drive.lookup("x/c.bin").unwrap();
        // The read-back after the create, the one adopting it, and the size
        // fetch a listing makes.
        daemon.client.answer_reads_unrevised(&uid, 3);
        drop(create);
        let mut logged = Vec::new();
        assert!(
            wait_until(Duration::from_secs(30), || {
                logged.extend(take_logged());
                logged
                    .iter()
                    .any(|line| line.starts_with("pending create landed") && line.contains("c.bin"))
            }),
            "{logged:?}"
        );

        // A listing refreshes the size the kernel holds, as the account run's
        // did before it read the file.
        let sizes: Vec<_> = std::fs::read_dir(mnt.join("x"))
            .unwrap()
            .map(|e| e.unwrap().metadata().unwrap().len())
            .collect();
        assert_eq!(sizes, [3]);
        assert_eq!(std::fs::read(mnt.join("x/c.bin")).unwrap(), b"abc");

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_made_under_the_name_a_deleted_file_still_has_on_drive_is_not_a_conflict() {
        // `a.txt` was renamed to `b.txt` and deleted before the rename went
        // out, so on Drive it was still `a.txt`. The trash was queued under
        // `b.txt`, the name the file had here, and a new `a.txt` found the name
        // taken with no trash of ours to wait for: it landed under a conflict
        // name. Seen in `one-client-wifi` seed 2, where the rename's answer was
        // lost.
        let drive = FakeDrive::new();
        let dir = scratch("made-under-a-trashed-name");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mnt = daemon.mountpoint.clone();
        daemon.write_new(&mnt.join("a.txt"), b"old").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty()) && drive.lookup("a.txt").is_some()
        }));
        let old = drive.lookup("a.txt").unwrap();

        daemon.client.set_online(false);
        std::fs::rename(mnt.join("a.txt"), mnt.join("b.txt")).unwrap();
        std::fs::remove_file(mnt.join("b.txt")).unwrap();
        let trash = daemon.client.hold_next_trash(&old);
        daemon.client.set_online(true);
        assert!(wait_until(Duration::from_secs(60), || trash.reached()));
        daemon.write_new(&mnt.join("a.txt"), b"new").unwrap();
        // Long enough for the create to be sent and find the name taken.
        std::thread::sleep(Duration::from_secs(5));
        drop(trash);

        assert!(
            wait_until(Duration::from_secs(60), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.tree()
                        == BTreeMap::from([(
                            "a.txt".to_string(),
                            Entry::File(Arc::new(b"new".to_vec())),
                        )])
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_renamed_onto_one_whose_own_rename_is_landing_is_not_a_conflict() {
        // `old` was renamed to `c.txt` and replaced there at once by another
        // rename. Its trash took the place of its rename, which was already on
        // the wire, and held only the name it had before. Once the first rename
        // landed after all, the second found `c.txt` taken with no trash of
        // ours to wait for, and landed under a conflict name (B358). Seen in
        // `one-client-lan` seed 5.
        let drive = FakeDrive::new();
        let dir = scratch("replaced-mid-rename");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mnt = daemon.mountpoint.clone();
        daemon.write_new(&mnt.join("a.txt"), b"old").unwrap();
        daemon.write_new(&mnt.join("b.txt"), b"new").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty())
                && drive.lookup("a.txt").is_some()
                && drive.lookup("b.txt").is_some()
        }));
        let old = drive.lookup("a.txt").unwrap();
        let new = drive.lookup("b.txt").unwrap();

        // Each rename reads its file first.
        let first = daemon.client.hold_next_read(&old);
        std::fs::rename(mnt.join("a.txt"), mnt.join("c.txt")).unwrap();
        assert!(wait_until(Duration::from_secs(30), || first.reached()));
        let trash = daemon.client.hold_next_trash(&old);
        let second = daemon.client.hold_next_read(&new);
        std::fs::rename(mnt.join("b.txt"), mnt.join("c.txt")).unwrap();
        assert!(wait_until(Duration::from_secs(30), || second.reached()));
        drop(first);
        assert!(wait_until(Duration::from_secs(30), || {
            drive.lookup("c.txt") == Some(old.clone())
        }));
        drop(second);
        // Long enough for the second rename to find the name taken.
        std::thread::sleep(Duration::from_secs(3));
        drop(trash);

        assert!(
            wait_until(Duration::from_secs(60), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.tree()
                        == BTreeMap::from([(
                            "c.txt".to_string(),
                            Entry::File(Arc::new(b"new".to_vec())),
                        )])
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );
        assert_eq!(std::fs::read(mnt.join("c.txt")).unwrap(), b"new");

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_write_while_the_last_upload_is_read_back_is_not_a_conflict() {
        // The drain retires an upload's op before it reads the node back. The
        // next write to the file went out in between: Drive held a revision
        // the daemon had not yet recorded as its own, and the write landed as
        // a conflict copy of the user's own file. Seen in `one-client-wifi`
        // seed 2, where the read-back waited on a lost answer.
        let drive = FakeDrive::new();
        let dir = scratch("write-during-read-back");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let path = daemon.mountpoint.join("a.txt");
        daemon.write_new(&path, b"one").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty())
                && drive.tree().get("a.txt") == Some(&Entry::File(Arc::new(b"one".to_vec())))
        }));
        let uid = drive.lookup("a.txt").unwrap();

        // The upload's conflict check reads the node first; the read after the
        // upload is the read-back.
        let check = daemon.client.hold_next_read(&uid);
        std::fs::write(&path, b"two").unwrap();
        assert!(wait_until(Duration::from_secs(30), || check.reached()));
        let read_back = daemon.client.hold_next_read(&uid);
        drop(check);
        assert!(wait_until(Duration::from_secs(30), || read_back.reached()));
        std::fs::write(&path, b"three").unwrap();
        // Long enough for the write's debounce and a drain of it.
        std::thread::sleep(Duration::from_secs(5));
        drop(read_back);

        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.tree().len() == 1
                    && drive.tree().get("a.txt") == Some(&Entry::File(Arc::new(b"three".to_vec())))
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );
        assert_eq!(std::fs::read(&path).unwrap(), b"three");

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_deleted_while_the_drain_checks_its_write_leaves_no_copy() {
        // The unlink withdraws the write while a drain worker is checking it.
        // The worker must drop the write, not keep the deleted bytes as a
        // conflict copy (`docs/BUGS.md` B134).
        let drive = FakeDrive::new();
        let dir = scratch("delete-under-drain");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let path = daemon.mountpoint.join("a.txt");
        std::fs::write(&path, b"one").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty())
                && drive.tree().get("a.txt") == Some(&Entry::File(Arc::new(b"one".to_vec())))
        }));
        let uid = drive.lookup("a.txt").unwrap();

        // The write's conflict check reads the node first, after the write's
        // debounce; held from after the write, so the read-back of the upload
        // before is not the read held.
        std::fs::write(&path, b"two").unwrap();
        let check = daemon.client.hold_next_read(&uid);
        assert!(wait_until(Duration::from_secs(30), || check.reached()));
        std::fs::remove_file(&path).unwrap();
        // Long enough for the trash to go out, if it does not wait for the
        // check, and for the check to read the node trashed.
        std::thread::sleep(Duration::from_secs(2));
        drop(check);

        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
            }),
            "{:?}",
            daemon.pending()
        );
        // What a copy would take to land, had the check kept one.
        std::thread::sleep(Duration::from_secs(3));
        assert!(drive.tree().is_empty(), "{:?}", drive.tree());
        assert!(!path.exists());

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_create_drive_lists_before_it_is_read_back_is_listed_once() {
        // The feed reported a new file while the drain still read it back, so
        // the folder was listed from Drive again, and the file came twice: as
        // Drive's node and as the queued create's stand-in. A 128-file folder
        // listed 129 (B164).
        let drive = FakeDrive::new();
        let dir = scratch("listed-before-retired");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mnt = daemon.mountpoint.clone();
        std::fs::create_dir(mnt.join("x")).unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty()) && drive.lookup("x").is_some()
        }));

        let create = daemon.client.hold_reply_to_next_create();
        daemon.write_new(&mnt.join("x/c.bin"), b"abc").unwrap();
        assert!(wait_until(Duration::from_secs(30), || create.reached()));
        let uid = drive.lookup("x/c.bin").unwrap();
        let read_back = daemon.client.hold_next_read(&uid);
        drop(create);
        assert!(wait_until(Duration::from_secs(30), || read_back.reached()));
        // Long enough for the next event poll to bring the file's event.
        std::thread::sleep(crate::POLL_INTERVAL + Duration::from_secs(3));

        let names: Vec<_> = std::fs::read_dir(mnt.join("x"))
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        drop(read_back);
        assert_eq!(names, ["c.bin"]);
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty())
        }));
        assert_eq!(std::fs::read(mnt.join("x/c.bin")).unwrap(), b"abc");

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_listing_taken_before_a_create_commits_keeps_the_landed_file() {
        // Drive listed a new file before its create was committed, with no
        // revision, and the answer came back after the create landed: the
        // queue no longer held the file, so Drive's empty node was taken, and
        // a 17-byte file read back as 0 bytes (B166). The size upgrade's read
        // still finds it so, and the daemon's own listing is checked: the
        // kernel still has the size the write left.
        let drive = FakeDrive::new();
        let dir = scratch("listed-before-commit");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mnt = daemon.mountpoint.clone();
        std::fs::create_dir(mnt.join("x")).unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty()) && drive.lookup("x").is_some()
        }));

        let create = daemon.client.hold_reply_to_next_create();
        daemon.write_new(&mnt.join("x/c.bin"), b"abc").unwrap();
        assert!(wait_until(Duration::from_secs(30), || create.reached()));
        // Long enough for the next event poll to bring the file's event, which
        // drops the folder's listing.
        std::thread::sleep(crate::POLL_INTERVAL + Duration::from_secs(3));
        let folder = drive.lookup("x").unwrap();
        let uid = drive.lookup("x/c.bin").unwrap();
        let listing = daemon.client.hold_answer_to_next_listing(&folder, &uid);
        let lister = {
            let x = mnt.join("x");
            std::thread::spawn(move || std::fs::read_dir(x).unwrap().count())
        };
        assert!(wait_until(Duration::from_secs(30), || listing.reached()));
        drop(create);
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty())
        }));
        daemon.client.answer_reads_unrevised(&uid, 1);
        drop(listing);
        assert_eq!(lister.join().unwrap(), 1);

        let path = mnt.join("x").to_string_lossy().into_owned();
        let Ok(Response::Entries { entries }) = daemon.request(&Request::ListDir { path }) else {
            panic!("the daemon did not list x");
        };
        let sizes: Vec<_> = entries
            .iter()
            .map(|entry| (entry.name.as_str(), entry.size))
            .collect();
        assert_eq!(sizes, [("c.bin", 3)]);
        assert_eq!(std::fs::read(mnt.join("x/c.bin")).unwrap(), b"abc");
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_listing_taken_while_a_create_lands_keeps_the_file_cached() {
        // The folder's listing read the file's row after its create left the
        // queue and before the tree had what Drive answered. The row still had
        // the time the file was made here, and put into the tree after the
        // landing it hid the cached bytes, which have the time Drive gave the
        // file: reading it needed the network (B119).
        let drive = FakeDrive::new();
        let dir = scratch("listed-while-landing");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mnt = daemon.mountpoint.clone();
        std::fs::create_dir(mnt.join("x")).unwrap();
        assert!(wait_until(Duration::from_secs(30), || daemon.drained()));
        let folder = drive.lookup("x").unwrap();

        let create = daemon.client.hold_next_create();
        daemon.write_new(&mnt.join("x/c.bin"), b"abc").unwrap();
        assert!(wait_until(Duration::from_secs(30), || create.reached()));
        // A file made on another device drops the folder's listing with the
        // next event poll. Drive gives the new file a later time than it has
        // here by then.
        drive.device().write("x/other.txt", b"elsewhere");
        std::thread::sleep(crate::POLL_INTERVAL + Duration::from_secs(3));

        let asked = daemon.client.hold_next_children_of(&folder);
        let lister = {
            let x = mnt.join("x");
            std::thread::spawn(move || std::fs::read_dir(x).unwrap().count())
        };
        assert!(wait_until(Duration::from_secs(30), || asked.reached()));
        let landing = daemon.client.hold_next_landing_of_any();
        drop(create);
        assert!(wait_until(Duration::from_secs(30), || landing.reached()));
        let listing = daemon.client.hold_next_listed(&folder);
        drop(asked);
        assert!(wait_until(Duration::from_secs(30), || listing.reached()));
        drop(landing);
        assert!(wait_until(Duration::from_secs(30), || daemon.drained()));
        drop(listing);
        assert_eq!(lister.join().unwrap(), 2);

        let path = mnt.join("x").to_string_lossy().into_owned();
        let Ok(Response::Entries { entries }) = daemon.request(&Request::ListDir { path }) else {
            panic!("the daemon did not list x");
        };
        let landed = entries.iter().find(|entry| entry.name == "c.bin").unwrap();
        assert_eq!(landed.uid, drive.lookup("x/c.bin").unwrap().to_string());
        assert_eq!(landed.size, 3);
        assert!(landed.cached, "{landed:?}");
        daemon.client.set_online(false);
        assert_eq!(std::fs::read(mnt.join("x/c.bin")).unwrap(), b"abc");
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_rename_made_while_its_folder_is_listed_keeps_its_name() {
        // The rename had looked its folder up when an event dropped the
        // listing. The next one read Drive and the queue before the rename was
        // in either, and put the folder back under its old name (B363).
        let drive = FakeDrive::new();
        let dir = scratch("rename-while-listing");
        drive.device().mkdir("docs");
        let moved = drive.device().mkdir("docs/old");
        let victim = drive.device().mkdir("docs/new");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        std::thread::sleep(Duration::from_secs(2));
        let docs = daemon.mountpoint.join("docs");
        assert_eq!(std::fs::read_dir(&docs).unwrap().count(), 2);
        let listed = || match daemon.request(&Request::ListDir {
            path: "docs".into(),
        }) {
            Ok(Response::Entries { entries }) => {
                let mut found: Vec<(String, String)> =
                    entries.into_iter().map(|e| (e.name, e.uid)).collect();
                found.sort();
                found
            }
            other => panic!("listing docs: {other:?}"),
        };
        // A rename over a folder first lists it, to see that it is empty.
        let emptiness = daemon.client.hold_next_children_of(&victim);
        std::thread::scope(|scope| {
            let renamer = scope.spawn(|| std::fs::rename(docs.join("old"), docs.join("new")));
            assert!(wait_until(Duration::from_secs(30), || emptiness.reached()));
            drive.device().write("docs/other.txt", b"elsewhere");
            std::thread::sleep(crate::POLL_INTERVAL + Duration::from_secs(2));
            let listing = daemon
                .client
                .hold_next_listed(&drive.lookup("docs").unwrap());
            let reader = scope.spawn(listed);
            assert!(wait_until(Duration::from_secs(30), || listing.reached()));
            drop(emptiness);
            assert!(
                wait_until(Duration::from_secs(20), || renamer.is_finished()),
                "the rename waited for the listing"
            );
            renamer.join().unwrap().unwrap();
            drop(listing);
            reader.join().unwrap();
        });
        let names: Vec<(String, String)> = listed();
        assert_eq!(names.len(), 2, "{names:?}");
        assert_eq!(names[0], ("new".to_owned(), moved.to_string()));
        assert_eq!(names[1].0, "other.txt");
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_change_made_while_a_folder_is_listed_is_not_missed() {
        // Drive answered the listing of a folder, and another device made a
        // file in it before the tree had the answer. The event found no listing
        // to drop, and the older one was put in after it: the file was missing
        // until something else changed in the folder (B359). Seen in
        // `three-clients` seed 1, where a client's whole folder was missing.
        let drive = FakeDrive::new();
        let dir = scratch("changed-while-listed");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mnt = daemon.mountpoint.clone();
        std::fs::create_dir(mnt.join("x")).unwrap();
        assert!(wait_until(Duration::from_secs(30), || daemon.drained()));
        let folder = drive.lookup("x").unwrap();
        // The next event poll drops the folder's listing.
        drive.device().write("x/first.txt", b"one");
        std::thread::sleep(crate::POLL_INTERVAL + Duration::from_secs(3));

        let listing = daemon.client.hold_next_listed(&folder);
        let lister = {
            let x = mnt.join("x");
            std::thread::spawn(move || std::fs::read_dir(x).unwrap().count())
        };
        assert!(wait_until(Duration::from_secs(30), || listing.reached()));
        drive.device().write("x/second.txt", b"two");
        std::thread::sleep(crate::POLL_INTERVAL + Duration::from_secs(3));
        drop(listing);
        lister.join().unwrap();

        assert!(
            wait_until(Duration::from_secs(20), || {
                std::fs::read(mnt.join("x/second.txt")).is_ok_and(|bytes| bytes == b"two")
            }),
            "{:?}",
            std::fs::read_dir(mnt.join("x"))
                .unwrap()
                .map(|entry| entry.unwrap().file_name())
                .collect::<Vec<_>>()
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_folder_read_as_an_event_drops_its_listing_is_listed_again() {
        // An event drops a listing in the tree first and in the database right
        // after. A folder read in between was still listed in the database, so
        // the dropped listing was put back and a file made on another device
        // stayed missing (B366). Seen in
        // `a_daemon_on_the_fake_drive_syncs_both_ways`.
        let drive = FakeDrive::new();
        let dir = scratch("read-while-dropped");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mnt = daemon.mountpoint.clone();
        std::fs::create_dir(mnt.join("x")).unwrap();
        assert!(wait_until(Duration::from_secs(30), || daemon.drained()));
        drive.device().write("x/first.txt", b"one");
        let has = |name: &str| {
            std::fs::read_dir(mnt.join("x"))
                .unwrap()
                .flatten()
                .any(|e| e.file_name() == name)
        };
        assert!(wait_until(crate::POLL_INTERVAL * 3, || has("first.txt")));

        // Recording that a listing was dropped takes a while, as it does when
        // the database is busy.
        rusqlite::Connection::open(dir.join("pdfs.db"))
            .unwrap()
            .execute_batch(
                "CREATE TABLE slow AS WITH RECURSIVE n(i) AS
                   (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 5000) SELECT i FROM n;
                 CREATE TRIGGER slow_drop AFTER UPDATE OF listed ON nodes
                 WHEN OLD.listed = 1 AND NEW.listed = 0
                 BEGIN SELECT count(*) FROM slow a, slow b WHERE a.i + b.i = 0; END;",
            )
            .unwrap();
        drive.device().write("x/second.txt", b"two");
        assert!(wait_until(crate::POLL_INTERVAL * 3, || has("second.txt")));

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_listing_taken_before_a_new_folder_lands_keeps_what_is_in_it() {
        // The root's listing read the queue while a new folder was still
        // queued, and the folder's create landed before the tree had the
        // listing. The listing put the folder back under its stand-in, as an
        // inode of its own that nothing filled, and the folder made in it was
        // gone (B330).
        let drive = FakeDrive::new();
        let dir = scratch("listed-before-mkdir-landed");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mnt = daemon.mountpoint.clone();
        let mkdir = daemon.client.hold_next_mkdir();
        std::fs::create_dir(mnt.join("z")).unwrap();
        std::fs::create_dir(mnt.join("z/y")).unwrap();
        assert!(wait_until(Duration::from_secs(30), || mkdir.reached()));
        // A file made on another device drops the root's listing with the
        // next event poll.
        drive.device().write("other.txt", b"elsewhere");
        std::thread::sleep(crate::POLL_INTERVAL + Duration::from_secs(3));
        let listing = daemon.client.hold_next_listed(&drive.root());
        let lister = {
            let root = mnt.clone();
            std::thread::spawn(move || std::fs::read_dir(root).unwrap().count())
        };
        assert!(wait_until(Duration::from_secs(30), || listing.reached()));
        drop(mkdir);
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty()) && drive.lookup("z/y").is_some()
        }));
        drop(listing);
        lister.join().unwrap();

        let names: Vec<String> = std::fs::read_dir(mnt.join("z"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["y"], "z lost the folder made in it");
        // The daemon's own listing, past what the kernel still holds.
        let path = mnt.join("z").to_string_lossy().into_owned();
        let Ok(Response::Entries { entries }) = daemon.request(&Request::ListDir { path }) else {
            panic!("the daemon did not list z");
        };
        let names: Vec<&str> = entries.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(names, ["y"], "the daemon lost the folder made in z");
        // A folder made in z by its path goes into z on Drive.
        let made = daemon.request(&Request::CreateFolder {
            parent: mnt.join("z").to_string_lossy().into_owned(),
            name: "w".into(),
        });
        assert!(matches!(made, Ok(Response::Ok { .. })), "{made:?}");
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.lookup("z/w").is_some()
            }),
            "w did not reach z on Drive: {:?}",
            drive.tree().keys().collect::<Vec<_>>()
        );
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));

        // What the next start lists: z once, under the uid Drive gave it,
        // with both folders in it.
        let db = reopen(&dir);
        let z = drive.lookup("z").unwrap();
        let mut in_root: Vec<String> = db
            .known_children(&drive.root())
            .unwrap()
            .into_iter()
            .filter(|node| !pdfs_vfs::ids::is_virtual_uid(&node.uid))
            .map(|node| format!("{}={}", node.name, node.uid))
            .collect();
        in_root.sort();
        assert_eq!(
            in_root,
            [
                format!("other.txt={}", drive.lookup("other.txt").unwrap()),
                format!("z={z}")
            ]
        );
        let mut in_z: Vec<String> = db
            .known_children(&z)
            .unwrap()
            .into_iter()
            .map(|node| node.name)
            .collect();
        in_z.sort();
        assert_eq!(in_z, ["w", "y"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The database of a daemon just stopped, once the threads it left in a
    /// request have let go of it, as [`Daemon::start`] waits for them.
    fn reopen(dir: &Path) -> Db {
        let mut db = None;
        assert!(wait_until(LAST_RUN_DEADLINE, || {
            db = Db::open(&dir.join("pdfs.db")).ok();
            db.is_some()
        }));
        db.unwrap()
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_listing_taken_before_a_move_away_lands_leaves_the_file_moved() {
        // The root's listing read the queue while a move out of the root was
        // still queued, and the move landed before the listing read it again.
        // Drive's answer had the file in the root and the queue no longer said
        // it had left, so the listing put it back there: `z/f.txt` was not
        // found and the root had `f.txt` again (B339).
        let drive = FakeDrive::new();
        let dir = scratch("listed-before-move-landed");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mnt = daemon.mountpoint.clone();
        daemon.write_new(&mnt.join("f.txt"), b"moved").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty()) && drive.lookup("f.txt").is_some()
        }));
        // Into a folder not on Drive yet, so the move waits in the queue.
        let mkdir = daemon.client.hold_next_mkdir();
        std::fs::create_dir(mnt.join("z")).unwrap();
        assert!(wait_until(Duration::from_secs(30), || mkdir.reached()));
        std::fs::rename(mnt.join("f.txt"), mnt.join("z/f.txt")).unwrap();
        // A file made on another device drops the root's listing with the
        // next event poll.
        drive.device().write("other.txt", b"elsewhere");
        std::thread::sleep(crate::POLL_INTERVAL + Duration::from_secs(3));
        // Drive answers with the file still in the root. No node is the
        // root itself, so none is listed unrevised.
        let root = drive.root();
        let listing = daemon.client.hold_answer_to_next_listing(&root, &root);
        let lister = {
            let root = mnt.clone();
            std::thread::spawn(move || std::fs::read_dir(root).unwrap().count())
        };
        assert!(wait_until(Duration::from_secs(30), || listing.reached()));
        drop(mkdir);
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty())
                && drive.lookup("z/f.txt").is_some()
        }));
        drop(listing);
        lister.join().unwrap();

        let path = mnt.to_string_lossy().into_owned();
        let Ok(Response::Entries { entries }) = daemon.request(&Request::ListDir { path }) else {
            panic!("the daemon did not list the root");
        };
        let names: Vec<&str> = entries.iter().map(|entry| entry.name.as_str()).collect();
        assert!(
            !names.contains(&"f.txt"),
            "the listing put f.txt back in the root: {names:?}"
        );
        assert_eq!(std::fs::read(mnt.join("z/f.txt")).unwrap(), b"moved");
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn close_syncs_a_written_file_and_fsync_accepts_a_read_only_one() {
        // `close` is answered by flush, which now syncs the scratch file so a
        // failure reaches the program; `fsync` on a descriptor opened for
        // reading failed with EBADF (B222).
        use std::io::{Read, Write};
        let drive = FakeDrive::new();
        let dir = scratch("flush-fsync");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let path = daemon.mountpoint.join("notes.txt");

        let mut file = std::fs::File::create(&path).unwrap();
        file.write_all(b"written then closed").unwrap();
        drop(file);
        let mut again = std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap();
        again.write_all(b", twice").unwrap();
        again.flush().unwrap();
        drop(again);

        let mut read_only = std::fs::File::open(&path).unwrap();
        read_only.sync_all().unwrap();
        let mut text = String::new();
        read_only.read_to_string(&mut text).unwrap();
        assert_eq!(text, "written then closed, twice");
        drop(read_only);

        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty())
        }));
        assert!(drive.lookup("notes.txt").is_some());
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_stop_ends_a_mirror_pass_after_the_uploads_it_is_sending() {
        // A stop that came while a mirror pass was uploading waited for it,
        // and the pass went on to the next level of folders until the stop
        // gave up on it and ended the runtime under it (B169).
        let drive = FakeDrive::new();
        let dir = scratch("mirror-stop");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        std::fs::create_dir(daemon.mountpoint.join("mirrored")).unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty())
                && drive.lookup("mirrored").is_some()
        }));
        let remote = drive.lookup("mirrored").unwrap();
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));

        let local = dir.join("local");
        std::fs::create_dir_all(local.join("deeper")).unwrap();
        std::fs::write(local.join("first"), b"abc").unwrap();
        std::fs::write(local.join("deeper/second"), b"def").unwrap();
        let folder = reopen(&dir)
            .sync_folder_add(local.to_str().unwrap(), &remote.to_string(), "")
            .unwrap();
        let client = drive.client(1, Faults::lan());
        let upload = client.hold_next_create();
        let daemon = Daemon::start(&dir, client).unwrap();
        assert!(wait_until(Duration::from_secs(30), || upload.reached()));
        let socket = daemon.socket.clone();
        let stopping = std::thread::spawn(move || daemon.stop());
        assert!(wait_until(Duration::from_secs(30), || !socket.exists()));
        drop(upload);
        assert!(matches!(
            stopping.join().unwrap(),
            Ok(MountOutcome::Shutdown)
        ));

        assert!(drive.lookup("mirrored/first").is_some());
        assert!(drive.lookup("mirrored/deeper").is_some());
        assert!(drive.lookup("mirrored/deeper/second").is_none());
        let logged = take_logged();
        assert!(
            logged
                .iter()
                .any(|line| line.contains("pass cut short by the stop"))
        );
        assert!(
            !logged
                .iter()
                .any(|line| line.contains("did not finish in time")),
            "{logged:#?}"
        );
        let db = reopen(&dir);
        assert_ne!(
            db.sync_folder_get(folder).unwrap().unwrap().state,
            "syncing"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A folder `mirrored` on Drive, synced in mirror mode with `dir/local`,
    /// which holds `files` before the first pass. Returns the daemon, the
    /// folder's id and the link it uses.
    fn start_mirror(
        drive: &Arc<FakeDrive>,
        dir: &Path,
        files: &[(&str, &[u8])],
    ) -> (Daemon, i64, FakeClient) {
        let daemon = Daemon::start(dir, drive.client(1, Faults::lan())).unwrap();
        std::fs::create_dir(daemon.mountpoint.join("mirrored")).unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty())
                && drive.lookup("mirrored").is_some()
        }));
        let remote = drive.lookup("mirrored").unwrap();
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let local = dir.join("local");
        std::fs::create_dir_all(&local).unwrap();
        for (name, bytes) in files {
            std::fs::write(local.join(name), bytes).unwrap();
        }
        let folder = reopen(dir)
            .sync_folder_add(local.to_str().unwrap(), &remote.to_string(), "")
            .unwrap();
        let client = drive.client(1, Faults::lan());
        let daemon = Daemon::start(dir, client.clone()).unwrap();
        (daemon, folder, client)
    }

    /// Wait until a pass of the mirror that began after `since` (epoch
    /// seconds) is over without errors.
    fn wait_for_pass(daemon: &Daemon, folder: i64, since: i64) -> bool {
        wait_until(Duration::from_secs(30), || {
            let Ok(Response::SyncFolders { items }) = daemon.request(&Request::ListSyncFolders)
            else {
                return false;
            };
            items.iter().any(|f| {
                f.id == folder && f.state == "idle" && f.progress.is_none() && f.last_sync >= since
            })
        })
    }

    fn conflict_copies(dir: &Path, stem: &str) -> Vec<PathBuf> {
        let prefix = format!("{stem} (sync-conflict ");
        std::fs::read_dir(dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with(&prefix))
            })
            .collect()
    }

    fn on_drive(drive: &FakeDrive, path: &str) -> Option<Vec<u8>> {
        match drive.tree().get(path) {
            Some(Entry::File(content)) => Some(content.to_vec()),
            _ => None,
        }
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_joining_mirror_keeps_a_same_size_different_file_as_a_conflict() {
        // A computer joining a folder another one syncs found a file of the
        // same size at the same path and took it for the same file, so the two
        // went on holding different content (B248). One that is the same is
        // still taken as it is.
        let drive = FakeDrive::new();
        let dir = scratch("join-same-size");
        let theirs: &[u8] = b"from the other computer";
        let ours: &[u8] = b"written on this machine";
        assert_eq!(theirs.len(), ours.len());
        let daemon = {
            let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
            std::fs::create_dir(daemon.mountpoint.join("mirrored")).unwrap();
            assert!(wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.lookup("mirrored").is_some()
            }));
            daemon
        };
        drive.device().write("mirrored/notes.txt", theirs);
        drive.device().write("mirrored/same.txt", b"identical");
        let remote = drive.lookup("mirrored").unwrap();
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let local = dir.join("local");
        std::fs::create_dir_all(&local).unwrap();
        std::fs::write(local.join("notes.txt"), ours).unwrap();
        std::fs::write(local.join("same.txt"), b"identical").unwrap();
        reopen(&dir)
            .sync_folder_add(local.to_str().unwrap(), &remote.to_string(), "")
            .unwrap();
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();

        assert!(wait_until(Duration::from_secs(60), || {
            conflict_copies(&local, "notes").len() == 1
                && std::fs::read(local.join("notes.txt")).is_ok_and(|b| b == theirs)
                && drive
                    .tree()
                    .keys()
                    .any(|k| k.starts_with("mirrored/notes (sync-conflict "))
        }));
        let copy = &conflict_copies(&local, "notes")[0];
        assert_eq!(std::fs::read(copy).unwrap(), ours);
        assert_eq!(on_drive(&drive, "mirrored/notes.txt").unwrap(), theirs);
        assert!(conflict_copies(&local, "same").is_empty());
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The trace of the last finished pass over `folder` that `done` accepts.
    fn traced_pass(
        daemon: &Daemon,
        folder: i64,
        done: impl Fn(&control::SyncPassTrace) -> bool,
    ) -> Option<control::SyncPassTrace> {
        let mut found = None;
        wait_until(Duration::from_secs(30), || {
            let Ok(Response::Diagnostics { diagnostics }) = daemon.request(&Request::Diagnostics)
            else {
                return false;
            };
            found = diagnostics.sync.and_then(|sync| {
                sync.traces
                    .into_iter()
                    .find(|t| t.folder_id == folder && t.ended == "finished" && done(t))
            });
            found.is_some()
        });
        found
    }

    fn calls(trace: &control::SyncPassTrace, name: &str) -> u64 {
        trace
            .calls
            .iter()
            .find(|c| c.name == name)
            .map_or(0, |c| c.count)
    }

    /// Ask for passes over `folder` until one lists nothing on Drive, and
    /// return its trace. The passes right after a change list the folders
    /// it touched once more, for the echo of their own changes.
    fn quiet_pass(daemon: &Daemon, folder: i64) -> Option<control::SyncPassTrace> {
        let mut quiet = None;
        wait_until(Duration::from_secs(90), || {
            // Spaced out: the engine waits for requests to settle before it
            // starts a pass.
            let _ = daemon.request(&Request::SyncNow { id: Some(folder) });
            std::thread::sleep(Duration::from_secs(4));
            let Ok(Response::Diagnostics { diagnostics }) = daemon.request(&Request::Diagnostics)
            else {
                return false;
            };
            quiet = diagnostics.sync.and_then(|sync| {
                sync.traces.into_iter().find(|t| {
                    t.folder_id == folder
                        && t.ended == "finished"
                        && counted(t, "remote folders") == 0
                        && counted(t, "reused") > 0
                })
            });
            quiet.is_some()
        });
        quiet
    }

    fn counted(trace: &control::SyncPassTrace, name: &str) -> u64 {
        trace
            .counts
            .iter()
            .find(|c| c.name == name)
            .map_or(0, |c| c.value)
    }

    /// Once the watch has been live for a pass, a pass reads again only what
    /// the watcher reported, and that is enough to find every change: an
    /// edit, a new folder with a file in it, a deletion, and a folder moved in
    /// from outside with a folder and a file in it (`local_dirty`).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_trusted_local_dirty_set_stands_in_for_the_walk() {
        // The log is shared by every test in the process: drop what earlier
        // tests left in it, so only this daemon's lines are counted.
        take_logged();
        let drive = FakeDrive::new();
        let dir = scratch("local-dirty");
        let (daemon, folder, _client) =
            start_mirror(&drive, &dir, &[("a.txt", b"one"), ("b.txt", b"two")]);
        // From the pass after this one, the watch has been live since the
        // last claim.
        quiet_pass(&daemon, folder).expect("a quiet pass is traced");
        let settled = quiet_pass(&daemon, folder).expect("a quiet pass is traced");
        assert_eq!(counted(&settled, "local dirty untrusted"), 0, "{settled}");
        assert!(counted(&settled, "local reused") > 0, "{settled}");

        let local = dir.join("local");
        let outside = dir.join("outside");
        std::fs::create_dir_all(outside.join("deep")).unwrap();
        std::fs::write(outside.join("deep").join("x.txt"), b"moved in").unwrap();
        std::fs::write(local.join("a.txt"), b"edited").unwrap();
        std::fs::create_dir(local.join("new")).unwrap();
        std::fs::write(local.join("new").join("c.txt"), b"three").unwrap();
        std::fs::remove_file(local.join("b.txt")).unwrap();
        std::fs::rename(&outside, local.join("moved")).unwrap();
        assert!(wait_until(Duration::from_secs(60), || {
            drive.lookup("mirrored/new/c.txt").is_some()
                && drive.lookup("mirrored/moved/deep/x.txt").is_some()
                && drive.lookup("mirrored/b.txt").is_none()
        }));
        let after = quiet_pass(&daemon, folder).expect("a quiet pass is traced");
        assert_eq!(counted(&after, "local dirty untrusted"), 0, "{after}");
        // Still taken from the last pass's walk: none of the passes since
        // changed anything on disk, so each kept its walk for the next.
        assert!(counted(&after, "local reused") > 0, "{after}");
        let logged = take_logged();
        let missed: Vec<&String> = logged
            .iter()
            .filter(|line| line.contains("local dirty set missed"))
            .collect();
        assert!(missed.is_empty(), "{missed:?}");
        // The first pass took the folder from discovery to following, and
        // nothing since put it in doubt (`root`).
        let roots: Vec<&String> = logged
            .iter()
            .filter(|line| line.contains("sync: root state"))
            .collect();
        assert!(
            roots.len() == 1 && roots[0].contains("to=following"),
            "{roots:?}"
        );
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A folder takes the place of a file, or a file that of a folder, here or
    /// on Drive. The mirror planned each path as one kind, so the two sides
    /// stayed different for good, and the folder read as synced (B391).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_mirror_follows_a_path_that_changes_between_file_and_folder() {
        let drive = FakeDrive::new();
        let dir = scratch("mirror-kinds");
        let (daemon, folder, _client) = start_mirror(&drive, &dir, &[("anchor.txt", b"stays")]);
        let local = dir.join("local");
        // Enough that stays for the deletions below to be a small part of it.
        for n in 0..30 {
            std::fs::write(local.join(format!("stays-{n}.txt")), b"stays").unwrap();
        }
        for side in ["here", "there", "both"] {
            std::fs::write(local.join(format!("{side}-file")), b"file").unwrap();
            let folder = local.join(format!("{side}-folder"));
            std::fs::create_dir(&folder).unwrap();
            std::fs::write(folder.join("in.txt"), b"in").unwrap();
        }
        let same = || {
            let on_drive = crate::sim::run::contents(drive.tree());
            crate::sim::run::read_tree(&local) == crate::sim::run::subtree(&on_drive, "mirrored")
        };
        assert!(wait_until(Duration::from_secs(60), same));
        quiet_pass(&daemon, folder).expect("a quiet pass is traced");

        // No pass sees only some of what follows.
        daemon.client.set_online(false);
        let device = drive.device();
        let to_folder_here = |name: &str| {
            std::fs::remove_file(local.join(name)).unwrap();
            std::fs::create_dir(local.join(name)).unwrap();
            std::fs::write(local.join(name).join("new.txt"), b"new here").unwrap();
        };
        let to_file_here = |name: &str| {
            std::fs::remove_dir_all(local.join(name)).unwrap();
            std::fs::write(local.join(name), b"new here").unwrap();
        };
        to_folder_here("here-file");
        to_file_here("here-folder");
        device.trash("mirrored/there-file");
        device.mkdir("mirrored/there-file");
        device.write("mirrored/there-file/new.txt", b"new there");
        device.trash("mirrored/there-folder");
        device.write("mirrored/there-folder", b"new there");
        // Changed here, and replaced on Drive.
        std::fs::write(local.join("both-file"), b"edited here").unwrap();
        device.trash("mirrored/both-file");
        device.mkdir("mirrored/both-file");
        std::fs::write(local.join("both-folder/mine.txt"), b"added here").unwrap();
        device.trash("mirrored/both-folder");
        device.write("mirrored/both-folder", b"new there");

        daemon.client.set_online(true);

        let expected = |tree: &crate::sim::model::Tree| {
            let file = |path: &str| tree.get(path).cloned().flatten();
            file("here-file/new.txt").as_deref() == Some(b"new here")
                && file("here-folder").as_deref() == Some(b"new here")
                && file("there-file/new.txt").as_deref() == Some(b"new there")
                && file("there-folder").as_deref() == Some(b"new there")
                && tree.get("both-file") == Some(&None)
                && file("both-folder").as_deref() == Some(b"new there")
                && ["edited here", "added here"].iter().all(|kept| {
                    let kept = Some(kept.as_bytes().to_vec());
                    tree.values().any(|content| *content == kept)
                })
        };
        let now = || crate::sim::run::read_tree(&local);
        assert!(
            wait_until(Duration::from_secs(90), || same() && expected(&now())),
            "here: {:#?}\non Drive: {:#?}",
            now(),
            drive.tree().keys().collect::<Vec<_>>()
        );
        // The two edits here, and nothing else, are kept under another name.
        let copies = now()
            .keys()
            .filter(|path| path.contains("(sync-conflict"))
            .count();
        assert_eq!(copies, 3, "{:?}", now().keys());
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A mirror pass plans from what it last saw on Drive, and an event says
    /// what changed since. What another device wrote before that event arrives
    /// must survive the deletion of the file, or of the folder it is in, here
    /// (`docs/BUGS.md` B389).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_mirror_does_not_trash_what_another_device_wrote_since_its_walk() {
        let drive = FakeDrive::new();
        let dir = scratch("mirror-late-write");
        let (daemon, folder, client) = start_mirror(
            &drive,
            &dir,
            &[
                ("a.txt", b"one"),
                ("gone.txt", b"two"),
                ("kept.txt", b"three"),
            ],
        );
        let local = dir.join("local");
        for name in ["both", "ours"] {
            std::fs::create_dir(local.join(name)).unwrap();
            std::fs::write(local.join(name).join("old.txt"), b"old").unwrap();
        }
        assert!(wait_until(Duration::from_secs(60), || {
            drive.lookup("mirrored/both/old.txt").is_some()
                && drive.lookup("mirrored/ours/old.txt").is_some()
                && drive.lookup("mirrored/kept.txt").is_some()
        }));
        quiet_pass(&daemon, folder).expect("a quiet pass is traced");

        // The events of the other device's changes come long after the pass
        // that acts on the deletions here.
        client.set_faults(Faults {
            event_delay: Duration::from_secs(15),
            ..Faults::lan()
        });
        drive.device().write("mirrored/a.txt", b"theirs");
        drive.device().write("mirrored/both/new.txt", b"new");
        std::thread::sleep(Duration::from_secs(1));
        std::fs::remove_file(local.join("a.txt")).unwrap();
        std::fs::remove_file(local.join("gone.txt")).unwrap();
        std::fs::remove_dir_all(local.join("both")).unwrap();
        std::fs::remove_dir_all(local.join("ours")).unwrap();

        let read = |name: &str| std::fs::read(local.join(name)).ok();
        assert!(
            wait_until(Duration::from_secs(90), || {
                read("a.txt").as_deref() == Some(b"theirs")
                    && read("both/new.txt").as_deref() == Some(b"new")
                    && drive.lookup("mirrored/gone.txt").is_none()
                    && drive.lookup("mirrored/both/old.txt").is_none()
                    && drive.lookup("mirrored/ours").is_none()
            }),
            "here: {:?}\non Drive: {:?}",
            crate::sim::run::read_tree(&local),
            drive.tree().keys().collect::<Vec<_>>()
        );
        assert_eq!(on_drive(&drive, "mirrored/a.txt").unwrap(), b"theirs");
        assert_eq!(on_drive(&drive, "mirrored/both/new.txt").unwrap(), b"new");
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Another device's edit can land after the check before a deletion and
    /// before the deletion itself, which takes it to the trash. It is taken
    /// out again, on its own and in a folder (B494).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn an_edit_that_lands_as_its_file_is_trashed_comes_back() {
        let drive = FakeDrive::new();
        let dir = scratch("trash-over-write");
        let (daemon, folder, client) =
            start_mirror(&drive, &dir, &[("a.txt", b"one"), ("kept.txt", b"two")]);
        let local = dir.join("local");
        std::fs::create_dir(local.join("sub")).unwrap();
        std::fs::write(local.join("sub/b.txt"), b"three").unwrap();
        std::fs::write(local.join("sub/gone.txt"), b"four").unwrap();
        assert!(wait_until(Duration::from_secs(60), || {
            drive.lookup("mirrored/sub/b.txt").is_some()
                && drive.lookup("mirrored/sub/gone.txt").is_some()
        }));
        quiet_pass(&daemon, folder).expect("a quiet pass is traced");

        for (removed, edited) in [("a.txt", "a.txt"), ("sub", "sub/b.txt")] {
            let uid = drive.lookup(&format!("mirrored/{removed}")).unwrap();
            let trash = client.hold_next_trash(&uid);
            let path = local.join(removed);
            match path.is_dir() {
                true => std::fs::remove_dir_all(&path).unwrap(),
                false => std::fs::remove_file(&path).unwrap(),
            }
            let _ = daemon.request(&Request::SyncNow { id: Some(folder) });
            assert!(wait_until(Duration::from_secs(60), || trash.reached()));
            drive
                .device()
                .write(&format!("mirrored/{edited}"), b"written meanwhile");
            drop(trash);
            assert!(
                wait_until(Duration::from_secs(60), || {
                    std::fs::read(local.join(edited)).is_ok_and(|b| b == b"written meanwhile")
                }),
                "{edited}: {:?}",
                drive.tree().keys().collect::<Vec<_>>()
            );
        }
        assert!(wait_until(Duration::from_secs(60), || {
            drive.lookup("mirrored/sub/gone.txt").is_none()
        }));
        assert_eq!(
            on_drive(&drive, "mirrored/a.txt").unwrap(),
            b"written meanwhile"
        );
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The other side of it: the edit made here goes up over a file another
    /// device trashed meanwhile. It is uploaded again as a new file (B494).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn an_edit_sent_to_a_file_trashed_meanwhile_is_uploaded_again() {
        let drive = FakeDrive::new();
        let dir = scratch("write-over-trash");
        let (daemon, folder, client) =
            start_mirror(&drive, &dir, &[("a.txt", b"one"), ("kept.txt", b"two")]);
        quiet_pass(&daemon, folder).expect("a quiet pass is traced");
        let local = dir.join("local");
        let old = drive.lookup("mirrored/a.txt").unwrap();
        let upload = client.hold_next_revision(&old);
        std::fs::write(local.join("a.txt"), b"edited here").unwrap();
        let _ = daemon.request(&Request::SyncNow { id: Some(folder) });
        assert!(wait_until(Duration::from_secs(60), || upload.reached()));
        drive.device().trash("mirrored/a.txt");
        drop(upload);
        assert!(
            wait_until(Duration::from_secs(60), || {
                on_drive(&drive, "mirrored/a.txt").is_some_and(|b| b == b"edited here")
            }),
            "{:?}",
            drive.tree().keys().collect::<Vec<_>>()
        );
        assert_eq!(std::fs::read(local.join("a.txt")).unwrap(), b"edited here");
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A sync root moved away and made again in its place is a new folder
    /// on disk, which the old watch does not see. The engine watches it again
    /// once it is back, and walks it once more after, so a file written in
    /// it as the watch was set up still reaches Drive without waiting for the
    /// poll (`root`).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_root_made_again_is_watched_again() {
        take_logged();
        let drive = FakeDrive::new();
        let dir = scratch("root-again");
        let (daemon, folder, _client) =
            start_mirror(&drive, &dir, &[("a.txt", b"one"), ("b.txt", b"two")]);
        quiet_pass(&daemon, folder).expect("a quiet pass is traced");
        let local = dir.join("local");
        let away = dir.join("away");
        std::fs::rename(&local, &away).unwrap();
        let _ = daemon.request(&Request::SyncNow { id: Some(folder) });
        assert!(wait_until(Duration::from_secs(30), || {
            take_logged()
                .iter()
                .any(|line| line.contains("to=suspended (RootMissing)"))
        }));
        // A new folder in the old one's place, with the same files.
        std::fs::create_dir(&local).unwrap();
        for name in ["a.txt", "b.txt"] {
            std::fs::copy(away.join(name), local.join(name)).unwrap();
        }
        let _ = daemon.request(&Request::SyncNow { id: Some(folder) });
        // The pass that finds it back walks it in full, and the watches are
        // set up again after it.
        assert!(wait_until(Duration::from_secs(30), || {
            take_logged().iter().any(|line| {
                line.contains("from=suspended (RootMissing)") && line.contains("to=following")
            })
        }));
        // Written as that pass ends, which may be before the watch is set up
        // again: the event is then lost, and only the pass the new watch
        // brings about finds the file. Nothing else asks for one, and the
        // poll is two minutes off.
        std::fs::write(local.join("c.txt"), b"three").unwrap();
        assert!(
            wait_until(Duration::from_secs(60), || drive
                .lookup("mirrored/c.txt")
                .is_some()),
            "a file written in the root made again reaches Drive"
        );
        assert!(drive.lookup("mirrored/a.txt").is_some());
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A sync root replaced between two passes is never seen missing, and
    /// the watch stays on the folder moved away. The pass sees the root is
    /// another folder, and the engine watches the new one (`root`).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_root_replaced_between_passes_is_watched_again() {
        take_logged();
        let drive = FakeDrive::new();
        let dir = scratch("root-replaced");
        let (daemon, folder, _client) =
            start_mirror(&drive, &dir, &[("a.txt", b"one"), ("b.txt", b"two")]);
        quiet_pass(&daemon, folder).expect("a quiet pass is traced");
        let local = dir.join("local");
        let away = dir.join("away");
        std::fs::rename(&local, &away).unwrap();
        std::fs::create_dir(&local).unwrap();
        for name in ["a.txt", "b.txt"] {
            std::fs::copy(away.join(name), local.join(name)).unwrap();
        }
        take_logged();
        let _ = daemon.request(&Request::SyncNow { id: Some(folder) });
        assert!(wait_until(Duration::from_secs(30), || {
            take_logged()
                .iter()
                .any(|line| line.contains("the folder's root was replaced"))
        }));
        quiet_pass(&daemon, folder).expect("a quiet pass is traced");
        std::fs::write(local.join("c.txt"), b"three").unwrap();
        // Only the watch can bring this pass about: the poll is two minutes
        // off.
        assert!(
            wait_until(Duration::from_secs(60), || drive
                .lookup("mirrored/c.txt")
                .is_some()),
            "a file written in the root put in place reaches Drive"
        );
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An effect a daemon sent and never heard back from is `unsure` at the
    /// next start. One the folder still needs is sent again, and settles; one
    /// it no longer needs is settled by the first pass that looks (`effect`).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn an_effect_left_unsure_by_a_stop_is_sent_again_or_settled() {
        take_logged();
        let drive = FakeDrive::new();
        let dir = scratch("unsure-effect");
        let (daemon, folder, client) = start_mirror(&drive, &dir, &[("a.txt", b"one")]);
        quiet_pass(&daemon, folder).expect("a quiet pass is traced");
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        // What a daemon killed while it sent two uploads leaves: one landed
        // (a.txt is on Drive), the other never went out.
        let sent = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64
            - 10;
        let db = reopen(&dir);
        db.sync_intent_issue(folder, "a.txt", "upload", sent)
            .unwrap();
        db.sync_intent_issue(folder, "new.txt", "upload", sent)
            .unwrap();
        drop(db);
        std::fs::write(dir.join("local").join("new.txt"), b"new").unwrap();
        take_logged();
        let daemon = Daemon::start(&dir, client).unwrap();
        assert!(wait_until(Duration::from_secs(60), || drive
            .lookup("mirrored/new.txt")
            .is_some()));
        quiet_pass(&daemon, folder).expect("a quiet pass is traced");
        let logged = take_logged();
        let has = |text: &str| logged.iter().any(|line| line.contains(text));
        assert!(
            has("effects=2") && has("did not hear back from"),
            "{logged:#?}"
        );
        assert!(
            has("sending again an effect a stopped daemon may have made"),
            "{logged:#?}"
        );
        assert!(
            has("an effect a stopped daemon may have made is no longer needed"),
            "{logged:#?}"
        );
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        assert!(
            reopen(&dir).sync_intents(Some(folder)).unwrap().is_empty(),
            "every intent settled"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The mirror effects not settled yet, from `pdfs diagnostics`.
    fn effects(daemon: &Daemon) -> Vec<control::EffectIntent> {
        let Ok(Response::Diagnostics { diagnostics }) = daemon.request(&Request::Diagnostics)
        else {
            panic!("no diagnostics");
        };
        diagnostics.effects.map(|e| e.oldest).unwrap_or_default()
    }

    /// A deletion a mirror pass sends is recorded like any other effect, and
    /// `pdfs diagnostics` lists it until it lands: a trash on Drive while its
    /// answer is outstanding, and a removal from disk.
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_deletion_is_an_effect_until_it_lands() {
        let drive = FakeDrive::new();
        let dir = scratch("deletion-effect");
        let (daemon, folder, _client) = start_mirror(
            &drive,
            &dir,
            &[
                ("a.txt", b"one"),
                ("b.txt", b"two"),
                ("c.txt", b"three"),
                ("d.txt", b"four"),
            ],
        );
        quiet_pass(&daemon, folder).expect("a quiet pass is traced");
        let uid = drive.lookup("mirrored/a.txt").unwrap();
        let held = daemon.client.hold_next_trash(&uid);
        std::fs::remove_file(dir.join("local").join("a.txt")).unwrap();
        assert!(wait_until(Duration::from_secs(60), || held.reached()));
        let listed = effects(&daemon);
        assert!(
            listed.iter().any(|e| e.folder_id == folder
                && e.rel_path == "a.txt"
                && e.kind == "trash"
                && e.state == "issued"),
            "{listed:#?}"
        );
        drop(held);
        assert!(wait_until(Duration::from_secs(60), || {
            drive.lookup("mirrored/a.txt").is_none() && effects(&daemon).is_empty()
        }));

        drive.device().trash("mirrored/b.txt");
        assert!(wait_until(Duration::from_secs(60), || {
            !dir.join("local").join("b.txt").exists()
        }));
        assert!(
            wait_until(Duration::from_secs(30), || effects(&daemon).is_empty()),
            "{:#?}",
            effects(&daemon)
        );
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A folder `sub` with two files and a folder in a mirror, next to a file
    /// and a folder that stay, all on Drive.
    fn start_mirror_with_folders(drive: &Arc<FakeDrive>, dir: &Path) -> (Daemon, i64) {
        let (daemon, folder, _client) = start_mirror(drive, dir, &[("stays.txt", b"stays")]);
        let local = dir.join("local");
        std::fs::create_dir_all(local.join("sub/deep")).unwrap();
        std::fs::create_dir(local.join("other")).unwrap();
        for name in ["sub/a.txt", "sub/b.txt", "sub/deep/c.txt", "other/d.txt"] {
            std::fs::write(local.join(name), name).unwrap();
        }
        assert!(wait_until(Duration::from_secs(60), || {
            drive.lookup("mirrored/sub/deep/c.txt").is_some()
                && drive.lookup("mirrored/other/d.txt").is_some()
        }));
        quiet_pass(&daemon, folder).expect("a quiet pass is traced");
        (daemon, folder)
    }

    fn drive_trash(daemon: &Daemon) -> Vec<NodeUid> {
        tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(daemon.client.enumerate_trash_node_uids())
            .unwrap()
    }

    /// Every file of a folder deleted here used to be trashed on its own, and
    /// the folder last, empty: restoring it brought nothing back (B416).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_mirror_folder_deleted_here_is_one_item_in_the_trash() {
        let drive = FakeDrive::new();
        let dir = scratch("trash-whole");
        let (daemon, folder) = start_mirror_with_folders(&drive, &dir);
        let sub = drive.lookup("mirrored/sub").unwrap();
        std::fs::remove_dir_all(dir.join("local/sub")).unwrap();
        assert!(wait_until(Duration::from_secs(60), || {
            drive.lookup("mirrored/sub").is_none()
        }));
        quiet_pass(&daemon, folder).expect("a quiet pass is traced");
        assert_eq!(drive_trash(&daemon), std::slice::from_ref(&sub));
        // Restored, it comes back here with its files.
        tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(daemon.client.restore_nodes(&[sub]))
            .unwrap();
        assert!(
            wait_until(Duration::from_secs(60), || {
                std::fs::read(dir.join("local/sub/deep/c.txt"))
                    .is_ok_and(|b| b == b"sub/deep/c.txt")
                    && dir.join("local/sub/a.txt").exists()
            }),
            "{:?}",
            drive.tree()
        );
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A folder moved out and back while the pass walked Drive was trashed, and
    /// uploaded as new by the next pass (B416).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_mirror_folder_back_before_its_trash_stays_on_drive() {
        let drive = FakeDrive::new();
        let dir = scratch("trash-back");
        let (daemon, folder) = start_mirror_with_folders(&drive, &dir);
        let sub = drive.lookup("mirrored/sub").unwrap();
        let other = drive.lookup("mirrored/other").unwrap();
        daemon
            .request(&Request::SetSyncPaused {
                paused: true,
                until: None,
            })
            .unwrap();
        std::fs::rename(dir.join("local/sub"), dir.join("aside")).unwrap();
        let db = rusqlite::Connection::open(dir.join("pdfs.db")).unwrap();
        db.busy_timeout(Duration::from_secs(10)).unwrap();
        let newest_change = || -> i64 {
            db.query_row(
                "SELECT COALESCE(MAX(seq), 0) FROM sync_remote_dirty WHERE dir = 'other'",
                [],
                |row| row.get(0),
            )
            .unwrap()
        };
        let before = newest_change();
        drive.device().write("mirrored/other/new.txt", b"new");
        let walk = daemon.client.hold_next_children_of(&other);
        // Before the client has heard of the new file, the pass has nothing to
        // list on Drive, and trashes the folder while it is still away.
        assert!(wait_until(Duration::from_secs(60), || newest_change() > before));
        daemon
            .request(&Request::SetSyncPaused {
                paused: false,
                until: None,
            })
            .unwrap();
        assert!(wait_until(Duration::from_secs(60), || walk.reached()));
        std::fs::rename(dir.join("aside"), dir.join("local/sub")).unwrap();
        drop(walk);
        assert!(wait_until(Duration::from_secs(60), || {
            dir.join("local/other/new.txt").exists()
        }));
        quiet_pass(&daemon, folder).expect("a quiet pass is traced");
        assert_eq!(drive_trash(&daemon), []);
        assert_eq!(drive.lookup("mirrored/sub"), Some(sub));
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A restart owes the disk a walk in full, since nothing watched it
    /// meanwhile, and owes Drive nothing: its event stream resumes from the
    /// cursor (`root`).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_restart_walks_the_disk_in_full_and_not_drive() {
        take_logged();
        let drive = FakeDrive::new();
        let dir = scratch("restart-owes");
        let (daemon, folder, _client) =
            start_mirror(&drive, &dir, &[("a.txt", b"one"), ("b.txt", b"two")]);
        quiet_pass(&daemon, folder).expect("a quiet pass is traced");
        take_logged();
        let daemon = daemon.restart().unwrap();
        let quiet = quiet_pass(&daemon, folder).expect("a quiet pass is traced");
        let logged = take_logged();
        let roots: Vec<&String> = logged
            .iter()
            .filter(|line| line.contains("sync: root state"))
            .collect();
        assert!(
            roots.len() == 1
                && roots[0].contains("from=auditing (local: Restart)")
                && roots[0].contains("to=following")
                && roots[0].contains("Covered { local: true, remote: false }"),
            "{roots:?}"
        );
        assert!(
            !logged
                .iter()
                .any(|line| line.contains("the root state asks for a walk of all of Drive")),
            "a restart owes Drive nothing"
        );
        assert!(counted(&quiet, "reused") > 0, "{quiet}");
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_mirror_pass_reports_where_its_time_went() {
        // A pass over a large folder said only that it started and, hours
        // later, that a stop cut it short (B294). Its trace says what each
        // stage did, in `pdfs diagnostics` and in the journal.
        let drive = FakeDrive::new();
        let dir = scratch("mirror-pass-trace");
        let (daemon, folder, _client) = start_mirror(
            &drive,
            &dir,
            &[("a.txt", b"one"), ("b.txt", b"two"), ("c.txt", b"three")],
        );
        let first = traced_pass(&daemon, folder, |t| calls(t, "upload") > 0)
            .expect("the first pass is traced");
        assert_eq!(calls(&first, "upload"), 3);
        // Each upload waited for the daemon's admission first, and the time
        // in line is its own entry, apart from the time on the network.
        assert_eq!(calls(&first, "admission wait"), 3, "{first}");
        assert_eq!(counted(&first, "local entries"), 3);
        assert!(counted(&first, "remote folders") >= 1);
        for phase in ["baseline", "local walk", "remote walk", "apply"] {
            assert!(
                first.phases.iter().any(|p| p.name == phase),
                "no {phase} in {first}"
            );
        }
        assert!(
            take_logged()
                .iter()
                .any(|line| line.contains("sync: pass trace"))
        );
        let Ok(Response::Diagnostics { diagnostics }) = daemon.request(&Request::Diagnostics)
        else {
            panic!("no diagnostics");
        };
        let mirror = diagnostics
            .admission
            .iter()
            .find(|load| load.class == "mirror")
            .expect("the admission reports mirror steps");
        assert!(mirror.admitted >= 3, "{mirror:?}");
        assert_eq!((mirror.running, mirror.waiting), (0, 0), "{mirror:?}");

        // Drive does not list a node it has just made at once. The upload
        // knows the revision it sealed all the same, so the pass that lists
        // the folder again has no file to read in full, one key unlock each.
        daemon
            .request(&Request::SyncNow { id: Some(folder) })
            .unwrap();
        let next = traced_pass(&daemon, folder, |t| {
            calls(t, "upload") == 0 && counted(t, "remote folders") > 0
        })
        .expect("the pass after the uploads is traced");
        assert_eq!(counted(&next, "nodes full"), 0, "{next}");
        assert_eq!(counted(&next, "revisions recorded"), 0, "{next}");

        // Once nothing changes, a pass lists nothing on Drive: it starts from
        // the last walk, which Drive's event stream keeps up to date.
        let quiet = quiet_pass(&daemon, folder).expect("a quiet pass is traced");
        assert_eq!(counted(&quiet, "reused"), 3, "{quiet}");
        assert_eq!(calls(&quiet, "upload"), 0, "{quiet}");
        assert_eq!(counted(&quiet, "queued"), 0, "{quiet}");
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_saved_walk_dropped_while_a_pass_waits_for_the_events_is_not_used() {
        use std::os::unix::fs::MetadataExt;

        // The first pass of a start waits until the event feed was read. It
        // had the saved walk of Drive in memory by then, so when the feed
        // turned out to have no place to go on from, and the walk was dropped
        // with its dirty marks, the pass took it for up to date: what was
        // just uploaded read as deleted on Drive (B436).
        let drive = FakeDrive::new();
        let dir = scratch("mirror-walk-dropped");
        let local = dir.join("local");
        let old: &[(&str, &[u8])] = &[("old.txt", b"old"), ("older.txt", b"older")];
        let (daemon, folder, client) = start_mirror(&drive, &dir, old);
        quiet_pass(&daemon, folder).expect("a quiet pass is traced");
        // No news of the upload, so no pass lists it before the stop.
        let news = client.hold_next_event_poll();
        std::fs::create_dir_all(local.join("sent/empty")).unwrap();
        std::fs::write(local.join("sent/a.txt"), b"sent").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            drive.lookup("mirrored/sent/a.txt").is_some()
                && drive.lookup("mirrored/sent/empty").is_some()
        }));
        assert!(wait_for_pass(&daemon, folder, 0));
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        drop(news);
        let db = reopen(&dir);
        let walk = db.sync_walk_load(folder).unwrap().unwrap();
        assert!(walk.complete);
        let mut seen: Vec<&str> = walk.items.iter().map(|i| i.rel_path.as_str()).collect();
        seen.sort_unstable();
        assert_eq!(seen, ["old.txt", "older.txt"]);
        // A file deleted here comes back with the next pass, as a new one.
        let inode = |path: &str| std::fs::metadata(local.join(path)).map(|m| m.ino()).ok();
        let sent = (inode("sent/a.txt"), inode("sent/empty"));
        assert!(sent.0.is_some() && sent.1.is_some());
        db.clear_state("event_cursor").unwrap();
        drop(db);
        drive.device().write("mirrored/theirs.txt", b"theirs");

        let client = drive.client(1, Faults::lan());
        let head = client.hold_next_event_poll();
        let daemon = Daemon::start(&dir, client).unwrap();
        assert!(wait_until(Duration::from_secs(30), || head.reached()));
        // Let the pass get to where it waits.
        std::thread::sleep(Duration::from_secs(3));
        drop(head);
        let arrived = wait_until(Duration::from_secs(40), || {
            local.join("theirs.txt").exists()
        });
        assert_eq!(
            (inode("sent/a.txt"), inode("sent/empty")),
            sent,
            "what was uploaded before the start was deleted here"
        );
        assert!(arrived, "what another device made before is missing");
        assert!(drive.lookup("mirrored/sent/a.txt").is_some());
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_walk_of_drive_cut_short_resumes_where_it_stopped() {
        // A pass over a large folder lists Drive folder by folder before it
        // applies anything. A stop threw all of that away, and a folder too
        // large to walk between two restarts never synced (B294). Now each
        // listing is saved, and the next pass lists only what is left.
        let drive = FakeDrive::new();
        let dir = scratch("mirror-walk-resume");
        let local = dir.join("local");
        std::fs::create_dir_all(&local).unwrap();
        for sub in ["a", "b", "c"] {
            std::fs::create_dir(local.join(sub)).unwrap();
            std::fs::write(local.join(sub).join("f.txt"), sub.as_bytes()).unwrap();
        }
        let (daemon, folder, _client) = start_mirror(&drive, &dir, &[]);
        assert!(wait_until(Duration::from_secs(30), || {
            ["a", "b", "c"]
                .iter()
                .all(|sub| drive.lookup(&format!("mirrored/{sub}/f.txt")).is_some())
        }));
        assert!(wait_for_pass(&daemon, folder, 0));
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        // As after a gap in the event stream: the next pass walks all of
        // Drive again.
        reopen(&dir).sync_walks_clear_all().unwrap();

        // The next start's pass is stopped while it lists the second folder.
        let client = drive.client(1, Faults::lan());
        let b = drive.lookup("mirrored/b").unwrap();
        let listing = client.hold_next_children_of(&b);
        let daemon = Daemon::start(&dir, client).unwrap();
        assert!(wait_until(Duration::from_secs(30), || listing.reached()));
        let socket = daemon.socket.clone();
        let stopping = std::thread::spawn(move || daemon.stop());
        assert!(wait_until(Duration::from_secs(30), || !socket.exists()));
        drop(listing);
        assert!(matches!(
            stopping.join().unwrap(),
            Ok(MountOutcome::Shutdown)
        ));
        let saved = reopen(&dir).sync_walk_load(folder).unwrap();
        let saved = saved.expect("the walk was saved");
        // Which folders were listed depends on the order Drive lists them
        // in; what matters is that the walk did not end.
        assert!(saved.dirs.iter().any(|d| d.rel_path.is_empty() && d.listed));
        assert!(!saved.complete, "{:?}", saved.dirs);

        // The start after that picks the walk up instead of starting over.
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let resumed = traced_pass(&daemon, folder, |t| counted(t, "resumed") > 0)
            .expect("the resumed pass finishes");
        assert!(
            counted(&resumed, "remote folders") < 4,
            "listed everything again: {resumed}"
        );
        assert!(wait_for_pass(&daemon, folder, 0));
        // Nothing moved: the walk read every path, and the complete walk is
        // kept as the next pass's picture of Drive.
        assert_eq!(counted(&resumed, "queued"), 0, "{resumed}");
        for sub in ["a", "b", "c"] {
            assert_eq!(
                std::fs::read(local.join(sub).join("f.txt")).unwrap(),
                sub.as_bytes()
            );
        }
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let kept = reopen(&dir).sync_walk_load(folder).unwrap();
        assert!(kept.is_some_and(|walk| walk.complete));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A walk of Drive listed one folder at a time, and spent nearly all its
    /// time waiting on the link.
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_walk_of_drive_lists_several_folders_at_once() {
        let drive = FakeDrive::new();
        let dir = scratch("mirror-walk-wide");
        let (daemon, folder, _client) = start_mirror(&drive, &dir, &[]);
        for sub in ["a", "b"] {
            drive.device().mkdir(&format!("mirrored/{sub}"));
            drive
                .device()
                .write(&format!("mirrored/{sub}/f.txt"), sub.as_bytes());
        }
        let local = dir.join("local");
        assert!(wait_until(Duration::from_secs(60), || {
            local.join("a/f.txt").exists() && local.join("b/f.txt").exists()
        }));
        assert!(wait_for_pass(&daemon, folder, 0));
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        // The next pass walks all of Drive again.
        reopen(&dir).sync_walks_clear_all().unwrap();

        let client = drive.client(1, Faults::lan());
        let a = client.hold_next_children_of(&drive.lookup("mirrored/a").unwrap());
        let b = client.hold_next_children_of(&drive.lookup("mirrored/b").unwrap());
        let daemon = Daemon::start(&dir, client).unwrap();
        assert!(
            wait_until(Duration::from_secs(30), || a.reached() && b.reached()),
            "one folder waited for the other"
        );
        drop((a, b));
        assert!(wait_for_pass(&daemon, folder, 0));
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_pass_lists_only_the_folders_changed_on_drive() {
        // Every pass listed every folder on Drive to find a few changes, so
        // its cost grew with the size of the folder, not of the change. On a
        // folder of 500k files that was hours per pass (#53). Now a pass
        // starts from the last walk and lists only the folders Drive's event
        // stream reported a change in.
        let drive = FakeDrive::new();
        let dir = scratch("mirror-dirty-folders");
        let local = dir.join("local");
        std::fs::create_dir_all(&local).unwrap();
        for sub in ["a", "b", "c"] {
            std::fs::create_dir(local.join(sub)).unwrap();
            std::fs::write(local.join(sub).join("f.txt"), sub.as_bytes()).unwrap();
        }
        let (daemon, folder, client) = start_mirror(&drive, &dir, &[]);
        assert!(wait_until(Duration::from_secs(30), || {
            ["a", "b", "c"]
                .iter()
                .all(|sub| drive.lookup(&format!("mirrored/{sub}/f.txt")).is_some())
        }));
        quiet_pass(&daemon, folder).expect("the folder settles");
        // A listing of the folder nothing changes in would wait here.
        let untouched = client.hold_next_children_of(&drive.lookup("mirrored/a").unwrap());

        // Another computer edits a file, adds a folder with a folder in it,
        // and deletes a folder.
        drive
            .device()
            .write("mirrored/b/f.txt", b"edited elsewhere");
        drive.device().mkdir("mirrored/new");
        drive.device().mkdir("mirrored/new/deep");
        drive.device().write("mirrored/new/deep/g.txt", b"new");
        drive.device().trash("mirrored/c");
        assert!(wait_until(Duration::from_secs(60), || {
            std::fs::read(local.join("b/f.txt")).is_ok_and(|b| b == b"edited elsewhere")
                && std::fs::read(local.join("new/deep/g.txt")).is_ok_and(|b| b == b"new")
                && !local.join("c").exists()
        }));
        assert_eq!(std::fs::read(local.join("a/f.txt")).unwrap(), b"a");

        // The passes that brought them listed the changed folders, and the
        // new ones whole, but not the folder nothing changed in.
        let quiet = quiet_pass(&daemon, folder).expect("the folder settles again");
        assert!(counted(&quiet, "reused") > 0, "{quiet}");
        assert!(!untouched.reached(), "listed a folder nothing changed in");
        drop(untouched);
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_mirror_edit_does_not_replace_a_revision_another_computer_made_since() {
        // A local edit went up as a new revision of whatever Drive held at the
        // time of the upload, from a plan made before another computer saved
        // its own edit. Its edit was left only in the version history (B249).
        let drive = FakeDrive::new();
        let dir = scratch("mirror-revision-race");
        let (daemon, folder, client) =
            start_mirror(&drive, &dir, &[("a.txt", b"one"), ("b.txt", b"two")]);
        let local = dir.join("local");
        assert!(wait_until(Duration::from_secs(30), || {
            drive.lookup("mirrored/a.txt").is_some() && drive.lookup("mirrored/b.txt").is_some()
        }));
        assert!(wait_for_pass(&daemon, folder, 0));
        // The echoes of the first uploads read the files too.
        std::thread::sleep(Duration::from_secs(2));

        let a = drive.lookup("mirrored/a.txt").unwrap();
        let check = client.hold_next_read(&a);
        std::fs::write(local.join("a.txt"), b"edited here").unwrap();
        assert!(wait_until(Duration::from_secs(30), || check.reached()));
        drive
            .device()
            .write("mirrored/a.txt", b"edited on the other computer");
        drop(check);
        assert!(wait_until(Duration::from_secs(30), || {
            take_logged()
                .iter()
                .any(|line| line.contains("changed on Drive since this pass looked"))
        }));
        daemon
            .request(&Request::SyncNow { id: Some(folder) })
            .unwrap();

        assert!(wait_until(Duration::from_secs(60), || {
            std::fs::read(local.join("a.txt")).is_ok_and(|b| b == b"edited on the other computer")
                && conflict_copies(&local, "a").len() == 1
                && drive
                    .tree()
                    .keys()
                    .any(|k| k.starts_with("mirrored/a (sync-conflict "))
        }));
        assert_eq!(
            std::fs::read(&conflict_copies(&local, "a")[0]).unwrap(),
            b"edited here"
        );
        assert_eq!(
            on_drive(&drive, "mirrored/a.txt").unwrap(),
            b"edited on the other computer"
        );
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_mirror_edit_of_a_proton_document_is_kept_as_a_conflict_copy() {
        // A document takes no revision of file bytes, so an edit of its link
        // in a mirror folder was refused on every pass, for good (#305).
        use crate::drive::DriveApi;
        let drive = FakeDrive::new();
        let dir = scratch("mirror-document-edit");
        let (daemon, folder, _client) = start_mirror(&drive, &dir, &[]);
        let local = dir.join("local");
        let mirrored = drive.lookup("mirrored").unwrap();
        tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(drive.client(2, Faults::none()).upload_file(
                &mirrored,
                "notes",
                "application/vnd.proton.doc",
                b"",
            ))
            .unwrap();
        daemon
            .request(&Request::SyncNow { id: Some(folder) })
            .unwrap();
        let doc = local.join("notes.protondoc");
        assert!(wait_until(Duration::from_secs(30), || doc.exists()));
        let link = std::fs::read(&doc).unwrap();
        assert!(wait_for_pass(&daemon, folder, 0));

        std::fs::write(&doc, b"typed over the link").unwrap();
        daemon
            .request(&Request::SyncNow { id: Some(folder) })
            .unwrap();

        assert!(
            wait_until(Duration::from_secs(60), || {
                std::fs::read(&doc).is_ok_and(|b| b == link)
                    && conflict_copies(&local, "notes").len() == 1
                    && drive
                        .tree()
                        .keys()
                        .any(|k| k.starts_with("mirrored/notes (sync-conflict "))
            }),
            "{:?} {:?}",
            std::fs::read_dir(&local)
                .map(|d| d.flatten().map(|e| e.file_name()).collect::<Vec<_>>()),
            drive.tree().keys().collect::<Vec<_>>()
        );
        assert_eq!(
            std::fs::read(&conflict_copies(&local, "notes")[0]).unwrap(),
            b"typed over the link"
        );
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_mirror_edit_whose_reply_was_lost_is_not_kept_as_a_conflict() {
        // Drive made the revision, but the answer never came back. The next
        // pass saw both sides changed since the baseline and kept a conflict
        // copy of this computer's own edit.
        let drive = FakeDrive::new();
        let dir = scratch("mirror-lost-revision-reply");
        let (daemon, folder, client) = start_mirror(&drive, &dir, &[("a.txt", b"one")]);
        let local = dir.join("local");
        assert!(wait_until(Duration::from_secs(30), || drive
            .lookup("mirrored/a.txt")
            .is_some()));
        assert!(wait_for_pass(&daemon, folder, 0));

        client.lose_reply_to_next_revision();
        std::fs::write(local.join("a.txt"), b"two").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            on_drive(&drive, "mirrored/a.txt").is_some_and(|bytes| bytes == b"two")
        }));
        daemon
            .request(&Request::SyncNow { id: Some(folder) })
            .unwrap();
        assert!(wait_for_pass(&daemon, folder, 0));
        daemon
            .request(&Request::SyncNow { id: Some(folder) })
            .unwrap();
        assert!(wait_for_pass(&daemon, folder, 0));

        assert!(conflict_copies(&local, "a").is_empty());
        assert!(
            !drive.tree().keys().any(|k| k.contains("sync-conflict")),
            "{:?}",
            drive.tree()
        );
        assert_eq!(std::fs::read(local.join("a.txt")).unwrap(), b"two");
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_mirror_edit_read_back_one_revision_behind_is_not_kept_as_a_conflict() {
        // Drive answered the read after the upload with the revision before.
        // The pass took that for another computer's edit and recorded nothing,
        // and the next edit was then in conflict with this computer's own.
        let drive = FakeDrive::new();
        let dir = scratch("mirror-read-back-behind");
        let (daemon, folder, client) = start_mirror(&drive, &dir, &[("a.txt", b"one")]);
        let local = dir.join("local");
        assert!(wait_until(Duration::from_secs(30), || drive
            .lookup("mirrored/a.txt")
            .is_some()));
        assert!(wait_for_pass(&daemon, folder, 0));
        // The echo of the first upload reads the file too.
        std::thread::sleep(Duration::from_secs(2));

        let a = drive.lookup("mirrored/a.txt").unwrap();
        let revision = client.hold_next_revision(&a);
        std::fs::write(local.join("a.txt"), b"edited once").unwrap();
        assert!(wait_until(Duration::from_secs(30), || revision.reached()));
        client.answer_reads_one_revision_behind(&a, 1);
        let read_back = client.hold_answer_to_next_read(&a);
        drop(revision);
        assert!(wait_until(Duration::from_secs(30), || read_back.reached()));
        std::fs::write(local.join("a.txt"), b"edited a second time").unwrap();
        drop(read_back);

        assert!(wait_until(Duration::from_secs(60), || {
            daemon
                .request(&Request::SyncNow { id: Some(folder) })
                .unwrap();
            std::thread::sleep(Duration::from_millis(500));
            on_drive(&drive, "mirrored/a.txt").is_some_and(|b| b == b"edited a second time")
        }));
        assert!(wait_for_pass(&daemon, folder, 0));
        assert!(conflict_copies(&local, "a").is_empty());
        assert!(
            !drive.tree().keys().any(|k| k.contains("sync-conflict")),
            "{:?}",
            drive.tree()
        );
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_mirror_create_whose_reply_was_lost_is_adopted_after_a_restart_and_its_edit_lands() {
        // Drive made the file, but the answer never came back, and the daemon
        // stopped before it tried again. While it was stopped the file was
        // written again. A one-request small upload makes this the common way
        // a create goes unanswered: it leaves a whole file, never a draft. The
        // start must find that file, take it as this one, and put the newer
        // bytes on it: one file, no conflict copy.
        take_logged();
        let drive = FakeDrive::new();
        let dir = scratch("mirror-lost-create-restart");
        let (daemon, folder, client) = start_mirror(&drive, &dir, &[("a.txt", b"one")]);
        let local = dir.join("local");
        quiet_pass(&daemon, folder).expect("a quiet pass is traced");

        client.lose_reply_to_next_create();
        std::fs::write(local.join("new.txt"), b"first").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            on_drive(&drive, "mirrored/new.txt").is_some_and(|bytes| bytes == b"first")
        }));
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));

        std::fs::write(local.join("new.txt"), b"second, written while stopped").unwrap();
        let daemon = Daemon::start(&dir, client).unwrap();
        let landed = wait_until(Duration::from_secs(60), || {
            on_drive(&drive, "mirrored/new.txt")
                .is_some_and(|bytes| bytes == b"second, written while stopped")
        });
        let logged = take_logged();
        assert!(
            landed,
            "{:#?}\n{:#?}",
            drive.tree(),
            logged
                .iter()
                .filter(|l| l.contains("sync") || l.contains("new"))
                .collect::<Vec<_>>()
        );
        quiet_pass(&daemon, folder).expect("a quiet pass is traced");

        assert!(conflict_copies(&local, "new").is_empty());
        let tree = drive.tree();
        assert!(
            !tree.keys().any(|k| k.contains("sync-conflict")),
            "{tree:?}"
        );
        assert_eq!(
            tree.keys().filter(|k| k.contains("new")).count(),
            1,
            "{tree:?}"
        );
        assert_eq!(
            std::fs::read(local.join("new.txt")).unwrap(),
            b"second, written while stopped"
        );
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        assert!(
            reopen(&dir).sync_intents(Some(folder)).unwrap().is_empty(),
            "every intent settled"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_revision_made_during_a_mirror_download_still_arrives() {
        // The baseline after a download read the node again, and recorded a
        // revision another computer made while the download ran as synced.
        // The disk held the older one, and the newer never arrived (B250).
        let drive = FakeDrive::new();
        let dir = scratch("mirror-download-race");
        let (daemon, folder, client) =
            start_mirror(&drive, &dir, &[("a.txt", b"one"), ("b.txt", b"two")]);
        let local = dir.join("local");
        assert!(wait_until(Duration::from_secs(30), || {
            drive.lookup("mirrored/a.txt").is_some() && drive.lookup("mirrored/b.txt").is_some()
        }));
        assert!(wait_for_pass(&daemon, folder, 0));

        let a = drive.lookup("mirrored/a.txt").unwrap();
        drive.device().write("mirrored/a.txt", b"second");
        let download = client.hold_next_download(&a);
        daemon
            .request(&Request::SyncNow { id: Some(folder) })
            .unwrap();
        assert!(wait_until(Duration::from_secs(30), || download.reached()));
        drive.device().write("mirrored/a.txt", b"thirdd");
        drop(download);
        assert!(wait_until(Duration::from_secs(30), || {
            std::fs::read(local.join("a.txt")).is_ok_and(|b| b == b"second")
        }));
        assert!(wait_for_pass(&daemon, folder, 0));

        daemon
            .request(&Request::SyncNow { id: Some(folder) })
            .unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            std::fs::read(local.join("a.txt")).is_ok_and(|b| b == b"thirdd")
        }));
        assert!(conflict_copies(&local, "a").is_empty());
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_removed_with_its_folder_while_uploading_stays_removed() {
        // A folder removed while a file in it was on its way to Drive: the
        // folder's trash landed first, Drive refused the file's create, and
        // the drain took the folder for trashed elsewhere and made the deleted
        // file again in the root, failing only because its bytes were gone.
        // Its queued trash then re-read the folder it had been sent to (B168).
        let drive = FakeDrive::new();
        let dir = scratch("removed-while-uploading");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mnt = daemon.mountpoint.clone();
        std::fs::create_dir(mnt.join("x")).unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty()) && drive.lookup("x").is_some()
        }));
        let folder = drive.lookup("x").unwrap();

        let create = daemon.client.hold_next_create();
        daemon
            .write_new(&mnt.join("x/removed-while-uploading"), b"abc")
            .unwrap();
        assert!(wait_until(Duration::from_secs(30), || create.reached()));
        std::fs::remove_file(mnt.join("x/removed-while-uploading")).unwrap();
        std::fs::remove_dir(mnt.join("x")).unwrap();
        assert!(wait_until(Duration::from_secs(30), || drive
            .lookup("x")
            .is_none()));
        drop(create);
        assert!(wait_until(Duration::from_secs(60), || {
            daemon.pending().is_ok_and(|items| items.is_empty())
        }));

        assert_eq!(drive.names_ever_in_root(), ["x"]);
        assert!(drive.tree().is_empty());
        let rehomed = take_logged().into_iter().find(|line| {
            line.contains("creating in the root") && line.contains("removed-while-uploading")
        });
        assert_eq!(rehomed, None);
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let db = Db::open(&dir.join("pdfs.db")).unwrap();
        assert!(db.node_by_uid(&folder.to_string()).unwrap().is_none());
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_folder_made_again_while_the_old_one_is_trashed_is_a_new_folder() {
        // A folder removed and made again at once: the new one's create met
        // the old folder, its trash still on the wire, and took it for the
        // node an unanswered create of its own had made. What went into the
        // new folder went into the old one, and the trash took it all along
        // (B162).
        let drive = FakeDrive::new();
        let dir = scratch("remade-while-trashed");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mnt = daemon.mountpoint.clone();
        std::fs::create_dir(mnt.join("z")).unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty()) && drive.lookup("z").is_some()
        }));
        let old = drive.lookup("z").unwrap();

        let trash = daemon.client.hold_next_trash(&old);
        std::fs::remove_dir(mnt.join("z")).unwrap();
        assert!(wait_until(Duration::from_secs(30), || trash.reached()));
        std::fs::create_dir(mnt.join("z")).unwrap();
        std::fs::write(mnt.join("z/f"), b"abc").unwrap();
        // Sent, and either waiting for the name or landed.
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| {
                !items
                    .iter()
                    .any(|op| op.kind == "mkdir" && op.attempts == 0)
            })
        }));
        drop(trash);

        let file = Some(Entry::File(Arc::new(b"abc".to_vec())));
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.tree().get("z/f").cloned() == file
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );
        assert_ne!(drive.lookup("z"), Some(old));
        assert_eq!(std::fs::read(mnt.join("z/f")).unwrap(), b"abc");

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn the_echo_of_our_own_rename_keeps_the_cached_bytes() {
        // The echo read as someone else's change and evicted the bytes, so a
        // partial write could not gap-fill, and the next write open on the
        // file was refused with EIO (B123).
        let drive = FakeDrive::new();
        let dir = scratch("rename-echo");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();

        let before = daemon.mountpoint.join("a.txt");
        std::fs::write(&before, b"0123456789").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            drive.tree().contains_key("a.txt")
        }));
        assert_eq!(std::fs::read(&before).unwrap(), b"0123456789");
        let after = daemon.mountpoint.join("b.txt");
        std::fs::rename(&before, &after).unwrap();
        // Long enough for the next event poll to bring the echo.
        std::thread::sleep(crate::POLL_INTERVAL + Duration::from_secs(3));

        write_at(&after, 3, b"x").unwrap();
        write_at(&after, 5, b"y").unwrap();
        assert!(
            wait_until(Duration::from_secs(30), || {
                drive.tree().get("b.txt") == Some(&Entry::File(Arc::new(b"012x4y6789".to_vec())))
            }),
            "both writes landed: {:?}",
            drive.tree()
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_rename_across_folders_ignores_the_new_name_in_the_old_folder() {
        // The rename went to Drive as a rename in the old folder and then a
        // move, so a sibling there with the new name failed it with EIO
        // (B122).
        let drive = FakeDrive::new();
        let dir = scratch("rename-across");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();

        let mount = &daemon.mountpoint;
        std::fs::create_dir(mount.join("x")).unwrap();
        std::fs::create_dir(mount.join("z")).unwrap();
        std::fs::write(mount.join("x/f.txt"), b"moved").unwrap();
        std::fs::write(mount.join("x/d"), b"sibling").unwrap();
        std::fs::write(mount.join("z/d"), b"replaced").unwrap();
        let file = |bytes: &[u8]| Some(Entry::File(Arc::new(bytes.to_vec())));
        assert!(wait_until(Duration::from_secs(30), || {
            let tree = drive.tree();
            [
                ("x/f.txt", b"moved".as_slice()),
                ("x/d", b"sibling"),
                ("z/d", b"replaced"),
            ]
            .iter()
            .all(|(path, bytes)| tree.get(*path).cloned() == file(bytes))
        }));

        std::fs::rename(mount.join("x/f.txt"), mount.join("z/d")).unwrap();
        assert_eq!(std::fs::read(mount.join("z/d")).unwrap(), b"moved");
        // The rename is recorded locally and sent from the queue.
        assert!(
            wait_until(Duration::from_secs(30), || {
                let tree = drive.tree();
                tree.get("z/d").cloned() == file(b"moved")
                    && tree.get("x/d").cloned() == file(b"sibling")
                    && !tree.contains_key("x/f.txt")
            }),
            "{:?}",
            drive.tree().keys().collect::<Vec<_>>()
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn the_trash_lists_by_folder_and_empties() {
        let drive = FakeDrive::new();
        let dir = scratch("trash-by-folder");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::none())).unwrap();
        let mount = &daemon.mountpoint;
        std::fs::create_dir_all(mount.join("album/inner")).unwrap();
        std::fs::write(mount.join("album/inner/a.jpg"), b"a").unwrap();
        std::fs::write(mount.join("album/b.jpg"), b"b").unwrap();
        std::fs::write(mount.join("loose.txt"), b"c").unwrap();
        assert!(wait_until(Duration::from_secs(30), || daemon.drained()
            && drive.lookup("album/inner/a.jpg").is_some()
            && drive.lookup("loose.txt").is_some()));
        let album = drive.lookup("album").unwrap();
        let inner = drive.lookup("album/inner").unwrap();

        // A file trashed on its own, then the folder that held it.
        drive.device().trash("album/b.jpg");
        drive.device().trash("album");
        std::fs::remove_file(mount.join("loose.txt")).unwrap();
        assert!(wait_until(Duration::from_secs(30), || daemon.drained()));

        let list = |request: &Request| match daemon.request(request) {
            Ok(Response::Entries { entries }) => entries,
            other => panic!("unexpected reply: {other:?}"),
        };
        daemon
            .request(&Request::Refresh {
                scope: RefreshScope::Trash,
            })
            .unwrap();
        let mut trash = Vec::new();
        assert!(wait_until(Duration::from_secs(30), || {
            trash = list(&Request::ListTrash);
            trash.len() == 3
        }));
        let b = trash.iter().find(|e| e.name == "b.jpg").unwrap();
        assert_eq!(
            b.trashed_parent.as_deref(),
            Some(album.to_string().as_str())
        );
        let top: Vec<&str> = trash
            .iter()
            .filter(|e| e.trashed_parent.is_none())
            .map(|e| e.name.as_str())
            .collect();
        assert_eq!(top.len(), 2);
        assert!(top.contains(&"album") && top.contains(&"loose.txt"));

        let inside = list(&Request::ListTrashedFolder {
            uid: album.to_string(),
        });
        let names: Vec<&str> = inside.iter().map(|e| e.name.as_str()).collect();
        assert!(names.contains(&"inner"), "{names:?}");
        assert!(names.contains(&"b.jpg"), "{names:?}");
        assert!(inside.iter().any(|e| e.uid == inner.to_string()));

        assert!(matches!(
            daemon.request(&Request::EmptyTrash),
            Ok(Response::Ok { .. })
        ));
        assert!(list(&Request::ListTrash).is_empty());
        daemon
            .request(&Request::Refresh {
                scope: RefreshScope::Trash,
            })
            .unwrap();
        assert!(list(&Request::ListTrash).is_empty());
        assert!(drive.lookup("album").is_none());

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_move_blocked_by_trash_can_be_retried_after_restore() {
        use pdfs_core::control::SyncIssue;

        let drive = FakeDrive::new();
        let dir = scratch("move-out-of-trash");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::none())).unwrap();
        let mount = &daemon.mountpoint;
        std::fs::create_dir_all(mount.join("source/nested")).unwrap();
        std::fs::create_dir(mount.join("destination")).unwrap();
        std::fs::write(mount.join("source/nested/wallpaper.jpg"), b"image").unwrap();
        assert!(wait_until(Duration::from_secs(30), || daemon.drained()
            && drive.lookup("source/nested/wallpaper.jpg").is_some()));
        let source = drive.lookup("source").unwrap();

        let pause = |paused| Request::SetSyncPaused {
            paused,
            until: None,
        };
        daemon.request(&pause(true)).unwrap();
        std::fs::rename(
            mount.join("source/nested/wallpaper.jpg"),
            mount.join("destination/wallpaper.jpg"),
        )
        .unwrap();
        drive.device().trash("source");
        daemon.request(&pause(false)).unwrap();
        assert!(wait_until(Duration::from_secs(30), || daemon
            .pending()
            .is_ok_and(|ops| ops.iter().any(|op| op.issue
                == Some(SyncIssue::Trashed)
                && op
                    .last_error
                    .as_deref()
                    .is_some_and(|message| message.contains("‘source’"))))));

        daemon
            .request(&Request::RetryPendingOp { id: None })
            .unwrap();
        assert!(wait_until(Duration::from_secs(30), || daemon
            .pending()
            .is_ok_and(|ops| ops.iter().any(|op| op.attempts >= 2))));
        daemon
            .request(&Request::Restore {
                uids: vec![source.to_string()],
            })
            .unwrap();
        daemon
            .request(&Request::RetryPendingOp { id: None })
            .unwrap();
        assert!(wait_until(Duration::from_secs(30), || daemon.drained()
            && drive.lookup("destination/wallpaper.jpg").is_some()));
        assert_eq!(
            std::fs::read(mount.join("destination/wallpaper.jpg")).unwrap(),
            b"image"
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_write_over_a_create_whose_read_back_failed_is_not_a_conflict() {
        // The create landed and the link went down before it was read back.
        // The next write was based on the file as it was made locally, and
        // landed as a conflict copy of it (B143).
        let drive = FakeDrive::new();
        let dir = scratch("unadopted");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let file = |bytes: &[u8]| Some(Entry::File(Arc::new(bytes.to_vec())));
        let path = daemon.mountpoint.join("f.txt");

        // Drive stamps a create with the second it arrives, so it has to land
        // a second after the file was made here for the two to differ.
        daemon.client.set_online(false);
        std::fs::write(&path, b"first").unwrap();
        std::thread::sleep(Duration::from_millis(1100));
        daemon.client.drop_link_after_next_create();
        daemon.client.set_online(true);
        // The create is on Drive a moment before the link goes down. Turning
        // the link on in between left it down for good, and the write never
        // landed.
        assert!(wait_until(Duration::from_secs(30), || {
            drive.tree().get("f.txt").cloned() == file(b"first") && !daemon.client.is_online()
        }));
        write_at(&path, 5, b" and second").unwrap();
        daemon.client.set_online(true);
        assert!(
            wait_until(Duration::from_secs(30), || {
                drive.tree().get("f.txt").cloned() == file(b"first and second")
            }),
            "{:?}",
            drive.tree()
        );
        assert_eq!(drive.tree().len(), 1, "{:?}", drive.tree());

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_partial_write_over_a_create_whose_read_back_failed_is_not_a_conflict() {
        // As above, but the write does not cover the file and its bytes are
        // not cached, so it is queued incomplete. Finishing the adoption
        // rebased the queued write onto the create's revision in the
        // database, but the drain went on with the op as it had read it
        // before, still based on the file as it was made here. An incomplete
        // write cannot be taken for a chain onto our own revision, so it
        // landed as a conflict copy (B319). Seen in `one-client-wifi` seed 2.
        let drive = FakeDrive::new();
        let dir = scratch("unadopted-partial");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let file = |bytes: &[u8]| Some(Entry::File(Arc::new(bytes.to_vec())));
        let path = daemon.mountpoint.join("f.txt");

        daemon.client.set_online(false);
        std::fs::write(&path, b"first").unwrap();
        std::thread::sleep(Duration::from_millis(1100));
        daemon.client.drop_link_after_next_create();
        daemon.client.set_online(true);
        assert!(wait_until(Duration::from_secs(30), || {
            drive.tree().get("f.txt").cloned() == file(b"first") && !daemon.client.is_online()
        }));
        daemon.request(&Request::PurgeCache).unwrap();
        write_at(&path, 1, b"I").unwrap();
        daemon.client.set_online(true);
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.tree().get("f.txt").cloned() == file(b"fIrst")
            }),
            "{:?}",
            drive.tree()
        );
        assert_eq!(drive.tree().len(), 1, "{:?}", drive.tree());

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_write_after_a_restart_over_a_create_never_read_back_is_not_a_conflict() {
        // The create landed and the link went down before it was read back,
        // then the daemon restarted. What was to read it back did not outlive
        // the restart, so the next write was based on the file as it was made
        // here and landed as a conflict copy of it (B182).
        let drive = FakeDrive::new();
        let dir = scratch("unadopted-restart");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let file = |bytes: &[u8]| Some(Entry::File(Arc::new(bytes.to_vec())));
        let path = daemon.mountpoint.join("f.txt");

        // Drive stamps a create with the second it arrives, so it has to land
        // a second after the file was made here for the two to differ.
        daemon.client.set_online(false);
        std::fs::write(&path, b"first").unwrap();
        std::thread::sleep(Duration::from_millis(1100));
        daemon.client.drop_link_after_next_create();
        daemon.client.set_online(true);
        assert!(wait_until(Duration::from_secs(30), || {
            drive.tree().get("f.txt").cloned() == file(b"first")
                && daemon.pending().is_ok_and(|items| items.is_empty())
        }));
        let daemon = daemon.restart().unwrap();
        let path = daemon.mountpoint.join("f.txt");
        write_at(&path, 5, b" and second").unwrap();
        daemon.client.set_online(true);
        assert!(
            wait_until(Duration::from_secs(30), || {
                drive.tree().get("f.txt").cloned() == file(b"first and second")
            }),
            "{:?}",
            drive.tree()
        );
        assert_eq!(drive.tree().len(), 1, "{:?}", drive.tree());

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A daemon whose `f.txt`, holding `bytes`, landed on Drive with the link
    /// going down before it was read back.
    fn landed_unread(drive: &Arc<FakeDrive>, dir: &Path, bytes: &[u8]) -> Daemon {
        let daemon = Daemon::start(dir, drive.client(1, Faults::lan())).unwrap();
        daemon.client.set_online(false);
        std::fs::write(daemon.mountpoint.join("f.txt"), bytes).unwrap();
        std::thread::sleep(Duration::from_millis(1100));
        daemon.client.drop_link_after_next_create();
        daemon.client.set_online(true);
        assert!(wait_until(Duration::from_secs(30), || {
            drive.lookup("f.txt").is_some() && !daemon.client.is_online() && daemon.drained()
        }));
        daemon
    }

    /// List the mountpoint's folder again, once the daemon knows it is online.
    fn list_again(daemon: &Daemon) {
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.online().is_ok_and(|online| online)
        }));
        let path = daemon.mountpoint.to_string_lossy().into_owned();
        let scope = RefreshScope::Dir { path };
        daemon.request(&Request::Refresh { scope }).unwrap();
        let mut names = std::fs::read_dir(&daemon.mountpoint).unwrap().flatten();
        assert!(names.any(|entry| entry.file_name() == "f.txt"));
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_created_file_listed_before_it_is_read_back_opens_for_writing_offline() {
        // The create landed and the link went down before it was read back, so
        // the file had no revision here. The next listing gave it one, without
        // a size, and nothing said that it was the one just uploaded: the size
        // was dropped. With the link down again the file showed its ciphertext
        // size and could not be opened for writing (B367). Seen in
        // `one-client-wifi` seed 7.
        for (name, sent) in [("written", &b"first"[..]), ("touched", b"")] {
            let drive = FakeDrive::new();
            let dir = scratch(&format!("unread-listed-{name}"));
            let daemon = landed_unread(&drive, &dir, sent);
            let path = daemon.mountpoint.join("f.txt");

            // The link goes down again before the file's size is read.
            let size_read = daemon
                .client
                .hold_next_read(&drive.lookup("f.txt").unwrap());
            daemon.client.set_online(true);
            list_again(&daemon);
            assert!(wait_until(Duration::from_secs(30), || size_read.reached()));
            daemon.client.set_online(false);
            drop(size_read);

            let len = sent.len() as u64;
            let size = std::fs::metadata(&path).unwrap().len();
            let written = write_at(&path, len, b" and second").map_err(|e| e.to_string());
            assert_eq!((size, written), (len, Ok(())), "{name}");
            daemon.client.set_online(true);
            let whole = Entry::File(Arc::new([sent, b" and second"].concat()));
            assert!(
                wait_until(Duration::from_secs(30), || {
                    daemon.drained() && drive.tree().get("f.txt") == Some(&whole)
                }),
                "{name}: {:?}",
                drive.tree()
            );
            assert_eq!(drive.tree().len(), 1, "{name}: {:?}", drive.tree());

            assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    /// A daemon whose `f.txt` got the revision `bytes`, over an older one, with
    /// the link going down before it was read back.
    fn revised_unread(drive: &Arc<FakeDrive>, dir: &Path, bytes: &[u8]) -> Daemon {
        let daemon = Daemon::start(dir, drive.client(1, Faults::lan())).unwrap();
        let path = daemon.mountpoint.join("f.txt");
        daemon.write_new(&path, b"older and longer").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.drained() && drive.lookup("f.txt").is_some()
        }));
        daemon.client.drop_link_after_next_revision();
        std::fs::write(&path, bytes).unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            !daemon.client.is_online() && daemon.drained()
        }));
        daemon
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_revision_listed_before_it_is_read_back_opens_for_writing_offline() {
        // The upload landed and the link went down before it was read back, so
        // the file still had the revision before here. The next listing had the
        // new one, without a size, and nothing said that it was the one just
        // uploaded: the size was dropped, and with the link down again the file
        // could not be opened for writing (B422). Seen in
        // `one_client_on_a_slow_link` seed 354.
        let drive = FakeDrive::new();
        let dir = scratch("unread-revision");
        let daemon = revised_unread(&drive, &dir, b"second");
        let path = daemon.mountpoint.join("f.txt");

        // The link goes down again before the file's size is read.
        let size_read = daemon
            .client
            .hold_next_read(&drive.lookup("f.txt").unwrap());
        daemon.client.set_online(true);
        list_again(&daemon);
        // Nothing has to read the size when it is known.
        wait_until(Duration::from_secs(3), || size_read.reached());
        daemon.client.set_online(false);
        drop(size_read);

        let size = std::fs::metadata(&path).unwrap().len();
        let written = write_at(&path, 6, b" and third").map_err(|e| e.to_string());
        assert_eq!((size, written), (6, Ok(())));
        daemon.client.set_online(true);
        let whole = Entry::File(Arc::new(b"second and third".to_vec()));
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.drained() && drive.tree().get("f.txt") == Some(&whole)
            }),
            "{:?}",
            drive.tree()
        );
        assert_eq!(drive.tree().len(), 1, "{:?}", drive.tree());

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_revision_never_read_back_gives_way_to_another_devices() {
        // The size and bytes sent are the file's only while Drive still has the
        // revision the upload sealed (B422).
        let drive = FakeDrive::new();
        let dir = scratch("unread-revision-rewritten");
        let daemon = revised_unread(&drive, &dir, b"second");
        let path = daemon.mountpoint.join("f.txt");

        drive.device().write("f.txt", b"written on another device");
        daemon.client.set_online(true);
        list_again(&daemon);
        assert!(wait_until(Duration::from_secs(30), || {
            std::fs::read(&path).is_ok_and(|read| read == b"written on another device")
        }));

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_created_file_never_read_back_takes_another_devices_revision() {
        // The size and bytes sent with a create are the file's only while Drive
        // still has the revision the create sealed (B367).
        let drive = FakeDrive::new();
        let dir = scratch("unread-rewritten");
        let daemon = landed_unread(&drive, &dir, b"first");
        let path = daemon.mountpoint.join("f.txt");

        drive.device().write("f.txt", b"written on another device");
        daemon.client.set_online(true);
        list_again(&daemon);
        assert!(wait_until(Duration::from_secs(30), || {
            std::fs::read(&path).is_ok_and(|read| read == b"written on another device")
        }));

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_name_a_rename_on_the_wire_lands_under_waits_for_the_rename_behind_it() {
        // A file renamed to `e.md`, and moved away while that rename was on
        // the wire. Once the first landed, a new `e.md` made where it had
        // landed found the name taken and became a conflict copy, a moment
        // before the second rename let go of it. Seen in `wifi` seed 14.
        let drive = FakeDrive::new();
        let dir = scratch("rename-behind-rename");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mnt = daemon.mountpoint.clone();
        std::fs::create_dir(mnt.join("docs")).unwrap();
        daemon.write_new(&mnt.join("c.bin"), b"moved").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty())
                && drive.tree().get("c.bin") == Some(&Entry::File(Arc::new(b"moved".to_vec())))
        }));
        let uid = drive.lookup("c.bin").unwrap();

        // The echo of the create reads the node too.
        std::thread::sleep(Duration::from_secs(2));
        // The rename reads the node before it sends anything.
        let first = daemon.client.hold_next_read(&uid);
        std::fs::rename(mnt.join("c.bin"), mnt.join("e.md")).unwrap();
        assert!(wait_until(Duration::from_secs(30), || first.reached()));
        std::fs::rename(mnt.join("e.md"), mnt.join("docs/e.md")).unwrap();
        let second = daemon.client.hold_next_read(&uid);
        drop(first);
        assert!(wait_until(Duration::from_secs(30), || second.reached()));
        assert!(drive.tree().contains_key("e.md"), "{:?}", drive.tree());

        daemon.write_new(&mnt.join("e.md"), b"new").unwrap();
        std::thread::sleep(Duration::from_secs(3));
        drop(second);
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.tree().get("e.md") == Some(&Entry::File(Arc::new(b"new".to_vec())))
                    && drive.tree().get("docs/e.md")
                        == Some(&Entry::File(Arc::new(b"moved".to_vec())))
            }),
            "{:?}",
            drive.tree()
        );
        assert_eq!(drive.tree().len(), 3, "{:?}", drive.tree());
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_write_queued_over_an_upload_not_read_back_survives_a_restart() {
        // An upload landed and could not be read back while a newer write of
        // the file was already queued. The newer write was based on the
        // revision before, and only memory said that Drive's new revision was
        // ours (B157). The daemon restarted, the note was gone, and the write
        // was kept as a conflict copy of the user's own file (B322). Seen in
        // `one-client-flaky` seed 6.
        let drive = FakeDrive::new();
        let dir = scratch("unread-upload-restart");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let file = |bytes: &[u8]| Some(Entry::File(Arc::new(bytes.to_vec())));
        let path = daemon.mountpoint.join("f.txt");

        std::fs::write(&path, b"first").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty())
                && drive.tree().get("f.txt").cloned() == file(b"first")
        }));
        // The echo of the create reads the node too.
        std::thread::sleep(Duration::from_secs(2));
        let uid = drive.lookup("f.txt").unwrap();
        // The upload's conflict check reads the node first, and the upload reads
        // it again for its keys; the read after the upload is the read-back,
        // which is held and then lost.
        let check = daemon.client.hold_next_read(&uid);
        daemon.client.lose_read_back_of_next_revision();
        std::fs::write(&path, b"second").unwrap();
        assert!(wait_until(Duration::from_secs(30), || check.reached()));
        let keys = daemon.client.hold_next_read(&uid);
        drop(check);
        assert!(wait_until(Duration::from_secs(30), || keys.reached()));
        let read_back = daemon.client.hold_next_read(&uid);
        drop(keys);
        assert!(wait_until(Duration::from_secs(30), || read_back.reached()));
        std::fs::write(&path, b"third").unwrap();
        // The upload's op went before its read-back, so a queued revision is
        // the newer write.
        assert!(wait_until(Duration::from_secs(30), || {
            daemon
                .pending()
                .is_ok_and(|items| items.iter().any(|item| item.kind == "revision"))
        }));
        daemon.client.set_online(false);
        drop(read_back);
        assert!(wait_until(Duration::from_secs(30), || {
            drive.tree().get("f.txt").cloned() == file(b"second")
                && daemon
                    .pending()
                    .is_ok_and(|items| items.len() == 1 && items[0].kind == "revision")
        }));

        let daemon = daemon.restart().unwrap();
        daemon.client.set_online(true);
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.tree().get("f.txt").cloned() == file(b"third")
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );
        assert_eq!(drive.tree().len(), 1, "{:?}", drive.tree());

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_write_that_replaced_an_upload_landing_unread_is_not_a_conflict() {
        // As above, with the newer write made while the upload was still on
        // the wire. It replaced the upload's op and discarded its staged
        // bytes, but the upload had read them all and landed. Its read-back
        // was lost, and with the bytes gone nothing could say the revision
        // was ours, in memory or in the sidecar: the newer write became a
        // conflict copy. Seen in `one-client-flaky` seed 6 with B322 applied.
        let drive = FakeDrive::new();
        let dir = scratch("replaced-upload-unread");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let file = |bytes: &[u8]| Some(Entry::File(Arc::new(bytes.to_vec())));
        let path = daemon.mountpoint.join("f.txt");

        std::fs::write(&path, b"first").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty())
                && drive.tree().get("f.txt").cloned() == file(b"first")
        }));
        let uid = drive.lookup("f.txt").unwrap();
        daemon.client.lose_read_back_of_next_revision();
        let upload = daemon.client.hold_next_revision(&uid);
        std::fs::write(&path, b"second").unwrap();
        assert!(wait_until(Duration::from_secs(30), || upload.reached()));
        let sent = daemon.pending().unwrap();
        assert_eq!(sent.len(), 1, "{sent:?}");
        std::fs::write(&path, b"third").unwrap();
        // The newer write replaces the op on the wire with one of its own.
        assert!(wait_until(Duration::from_secs(30), || {
            daemon
                .pending()
                .is_ok_and(|items| items.len() == 1 && items[0].id != sent[0].id)
        }));
        drop(upload);

        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.tree().get("f.txt").cloned() == file(b"third")
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );
        assert_eq!(drive.tree().len(), 1, "{:?}", drive.tree());

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_new_file_deleted_while_open_stays_out_of_its_folder() {
        // A file made offline, deleted while a handle has it open, and made
        // again under its name. A listing of the folder read from the
        // database put the deleted one back, and the next rename of the name
        // found it and answered EBUSY. Seen in `wifi` seed 14.
        let drive = FakeDrive::new();
        let dir = scratch("unlinked-placeholder");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mnt = daemon.mountpoint.clone();
        std::fs::create_dir(mnt.join("y")).unwrap();
        assert!(wait_until(Duration::from_secs(30), || daemon.drained()));

        daemon.client.set_online(false);
        daemon.write_new(&mnt.join("y/d"), b"deleted").unwrap();
        let held = std::fs::File::open(mnt.join("y/d")).unwrap();
        std::fs::remove_file(mnt.join("y/d")).unwrap();
        daemon.write_new(&mnt.join("y/d"), b"made again").unwrap();
        daemon
            .request(&Request::Refresh {
                scope: RefreshScope::Dir {
                    path: "y".to_string(),
                },
            })
            .unwrap();

        let names: Vec<String> = std::fs::read_dir(mnt.join("y"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["d"]);
        assert_eq!(std::fs::read(mnt.join("y/d")).unwrap(), b"made again");
        std::fs::rename(mnt.join("y/d"), mnt.join("y/c.bin")).unwrap();
        drop(held);

        daemon.client.set_online(true);
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.drained()
                && drive.tree().get("y/c.bin")
                    == Some(&Entry::File(Arc::new(b"made again".to_vec())))
        }));
        assert_eq!(drive.tree().len(), 2, "{:?}", drive.tree());
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_create_whose_answer_was_lost_lands_once() {
        // Drive made the file, but its answer was lost. The retry found the
        // name taken by a node holding the file's bytes, which was not empty
        // and so not adopted, and uploaded the file again as a conflict copy
        // (B127).
        let drive = FakeDrive::new();
        let dir = scratch("lost-create-reply");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let file = |bytes: &[u8]| Some(Entry::File(Arc::new(bytes.to_vec())));

        daemon.client.lose_reply_to_next_create();
        daemon
            .write_new(&daemon.mountpoint.join("f.txt"), b"once")
            .unwrap();
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.tree().get("f.txt").cloned() == file(b"once")
            }),
            "{:?}",
            drive.tree()
        );
        assert_eq!(drive.tree().len(), 1, "{:?}", drive.tree());

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_written_again_after_its_create_lost_its_answer_lands_once() {
        // Drive made the file, but its answer was lost, and the file was
        // written again before the retry. The retry found the name taken by a
        // node holding the bytes the first attempt sent, not the ones the op
        // held now, and uploaded the file as a conflict copy (B156).
        let drive = FakeDrive::new();
        let dir = scratch("lost-create-reply-rewritten");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let path = daemon.mountpoint.join("f.txt");
        let file = |bytes: &[u8]| Some(Entry::File(Arc::new(bytes.to_vec())));

        let held = daemon.client.hold_reply_to_next_create();
        daemon.client.lose_reply_to_next_create();
        daemon.write_new(&path, b"first").unwrap();
        assert!(wait_until(Duration::from_secs(30), || held.reached()));
        std::fs::write(&path, b"second").unwrap();
        drop(held);
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.tree().get("f.txt").cloned() == file(b"second")
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );
        assert_eq!(drive.tree().len(), 1, "{:?}", drive.tree());
        assert_eq!(std::fs::read(&path).unwrap(), b"second");

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_deleted_after_its_create_lost_its_answer_leaves_drive() {
        // Drive made the file, but its answer was lost, and the file was
        // deleted before the retry. The delete dropped the queued create and
        // left the node Drive had made in place (B151).
        let drive = FakeDrive::new();
        let dir = scratch("lost-create-reply-deleted");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let path = daemon.mountpoint.join("f.txt");

        daemon.client.lose_reply_to_next_create();
        daemon.write_new(&path, b"gone").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            drive.tree().contains_key("f.txt")
        }));
        std::fs::remove_file(&path).unwrap();
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty()) && drive.tree().is_empty()
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );
        assert!(!path.exists());

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Drive made two files whose answers were lost, and they were renamed
    /// here. A listing then brought them under the names they were sent with.
    /// Taken for another device's, one was made a second time and the other
    /// stayed on Drive after it was deleted here (B388).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_listing_ahead_of_a_lost_answer_does_not_make_the_file_another_s() {
        let drive = FakeDrive::new();
        let dir = scratch("lost-create-reply-listed");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let path = |name: &str| daemon.mountpoint.join(name);
        for name in ["kept.txt", "deleted.txt"] {
            daemon.client.lose_reply_to_next_create();
            daemon.write_new(&path(name), name.as_bytes()).unwrap();
            assert!(wait_until(Duration::from_secs(30), || {
                drive.tree().contains_key(name)
                    && daemon
                        .pending()
                        .is_ok_and(|items| items.iter().any(|item| item.attempts > 0))
            }));
            let retry = daemon.client.hold_next_create();
            assert!(wait_until(Duration::from_secs(30), || retry.reached()));
            let renamed = path(&format!("renamed-{name}"));
            std::fs::rename(path(name), &renamed).unwrap();
            let folder = daemon.mountpoint.to_string_lossy().into_owned();
            let refresh = Request::Refresh {
                scope: RefreshScope::Dir {
                    path: folder.clone(),
                },
            };
            assert!(matches!(daemon.request(&refresh), Ok(Response::Ok { .. })));
            daemon.request(&Request::ListDir { path: folder }).unwrap();
            if name == "deleted.txt" {
                std::fs::remove_file(&renamed).unwrap();
            }
            drop(retry);
            assert!(
                wait_until(Duration::from_secs(60), || {
                    daemon.pending().is_ok_and(|items| items.is_empty())
                }),
                "{:?}",
                daemon.pending()
            );
        }
        assert_eq!(
            drive.tree().keys().collect::<Vec<_>>(),
            ["renamed-kept.txt"],
            "no second file, and nothing left behind"
        );
        assert_eq!(
            std::fs::read(path("renamed-kept.txt")).unwrap(),
            b"kept.txt"
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Drive made two files whose answers were lost, a listing told of them,
    /// and the daemon was started again. The new one took both for another
    /// device's: one landed a second time, and the other stayed on Drive after it
    /// was deleted here (B403).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_listing_ahead_of_a_lost_answer_is_remembered_over_a_restart() {
        let drive = FakeDrive::new();
        let dir = scratch("lost-create-reply-listed-restart");
        let mut daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        for name in ["kept.txt", "deleted.txt"] {
            let path = |daemon: &Daemon| daemon.mountpoint.join(name);
            daemon.client.lose_reply_to_next_create();
            daemon.write_new(&path(&daemon), name.as_bytes()).unwrap();
            assert!(wait_until(Duration::from_secs(30), || {
                drive.tree().contains_key(name)
                    && daemon
                        .pending()
                        .is_ok_and(|items| items.iter().any(|item| item.attempts > 0))
            }));
            let retry = daemon.client.hold_next_create();
            assert!(wait_until(Duration::from_secs(30), || retry.reached()));
            let renamed = |daemon: &Daemon| daemon.mountpoint.join(format!("renamed-{name}"));
            std::fs::rename(path(&daemon), renamed(&daemon)).unwrap();
            let folder = daemon.mountpoint.to_string_lossy().into_owned();
            let refresh = Request::Refresh {
                scope: RefreshScope::Dir {
                    path: folder.clone(),
                },
            };
            assert!(matches!(daemon.request(&refresh), Ok(Response::Ok { .. })));
            daemon.request(&Request::ListDir { path: folder }).unwrap();
            daemon.client.set_online(false);
            drop(retry);
            daemon = daemon.restart().unwrap();
            if name == "deleted.txt" {
                std::fs::remove_file(renamed(&daemon)).unwrap();
            }
            daemon.client.set_online(true);
            assert!(
                wait_until(Duration::from_secs(60), || {
                    daemon.pending().is_ok_and(|items| items.is_empty())
                }),
                "{:?}",
                daemon.pending()
            );
        }
        assert_eq!(
            drive.tree().keys().collect::<Vec<_>>(),
            ["renamed-kept.txt"],
            "no second file, and nothing left behind"
        );
        assert_eq!(
            std::fs::read(daemon.mountpoint.join("renamed-kept.txt")).unwrap(),
            b"kept.txt"
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Drive has a file under the name it was sent with, but its answer was
    /// lost, and it was renamed here. Another file given that name landed
    /// under a conflict name before the next try made up for it (B403).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_rename_waits_for_a_file_sent_under_the_name() {
        let drive = FakeDrive::new();
        drive.device().write("other.txt", b"other");
        let dir = scratch("lost-create-reply-name-taken");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let path = |name: &str| daemon.mountpoint.join(name);
        assert_eq!(std::fs::read(path("other.txt")).unwrap(), b"other");
        daemon.client.lose_reply_to_next_create();
        daemon.write_new(&path("a.txt"), b"first").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            drive.tree().contains_key("a.txt")
                && daemon
                    .pending()
                    .is_ok_and(|items| items.iter().any(|item| item.attempts > 0))
        }));
        std::fs::rename(path("a.txt"), path("b.txt")).unwrap();
        std::fs::rename(path("other.txt"), path("a.txt")).unwrap();
        assert!(
            wait_until(Duration::from_secs(60), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
            }),
            "{:?}",
            daemon.pending()
        );
        let on_drive = crate::sim::run::contents(drive.tree());
        assert_eq!(
            on_drive,
            [
                ("a.txt".to_string(), Some(b"other".to_vec())),
                ("b.txt".to_string(), Some(b"first".to_vec())),
            ]
            .into(),
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Three new files each took the name the one before was sent with, and no
    /// answer had arrived. Each waited for the next one before it looked for
    /// what it had made itself. The last one waited for the trash of a fourth,
    /// and the first ones gave up under a conflict name (B410).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_chain_of_files_sent_under_each_other_s_names_lands() {
        let drive = FakeDrive::new();
        let dir = scratch("lost-create-replies-in-a-chain");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let path = |name: &str| daemon.mountpoint.join(name);
        daemon.client.set_faults(Faults {
            drop_reply: 1.0,
            ..Faults::lan()
        });
        for name in ["a", "b", "c", "d"] {
            daemon.write_new(&path(name), name.as_bytes()).unwrap();
        }
        assert!(wait_until(Duration::from_secs(30), || {
            drive.tree().len() == 4
                && daemon.pending().is_ok_and(|items| {
                    items.len() == 4 && items.iter().all(|item| item.attempts > 0)
                })
        }));
        daemon.client.set_online(false);
        daemon.client.set_faults(Faults::lan());
        std::fs::remove_file(path("d")).unwrap();
        for (from, to) in [("c", "d"), ("b", "c"), ("a", "b")] {
            std::fs::rename(path(from), path(to)).unwrap();
        }
        daemon.write_new(&path("a"), b"new").unwrap();
        let trash = daemon.client.hold_next_trash(&drive.lookup("d").unwrap());
        daemon.client.set_online(true);
        assert!(wait_until(Duration::from_secs(60), || trash.reached()));
        std::thread::sleep(Duration::from_secs(15));
        drop(trash);
        assert!(
            wait_until(Duration::from_secs(90), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
            }),
            "{:?}",
            daemon.pending()
        );
        let expected = [("a", "new"), ("b", "a"), ("c", "b"), ("d", "c")]
            .map(|(name, bytes)| (name.to_string(), Some(bytes.as_bytes().to_vec())))
            .into();
        assert_eq!(crate::sim::run::contents(drive.tree()), expected);

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A new file was moved into a new folder before Drive's answer came, and
    /// another one took its name. Both found the empty file the first had made
    /// at about the same time, and both took it over: they were one file on
    /// Drive, and one of the two was missing there (B418).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn two_new_files_do_not_take_over_the_same_node() {
        let drive = FakeDrive::new();
        let dir = scratch("two-files-one-node");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let path = |name: &str| daemon.mountpoint.join(name);
        daemon.client.set_faults(Faults {
            drop_reply: 1.0,
            ..Faults::lan()
        });
        std::fs::File::create(path("b.txt")).unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            drive.lookup("b.txt").is_some()
                && daemon
                    .pending()
                    .is_ok_and(|items| items.iter().any(|item| item.attempts > 0))
        }));
        daemon.client.set_online(false);
        daemon.client.set_faults(Faults::lan());
        std::fs::create_dir(path("z")).unwrap();
        std::fs::rename(path("b.txt"), path("z/d")).unwrap();
        daemon.write_new(&path("b.txt"), b"new").unwrap();
        let folder = daemon.client.hold_next_mkdir();
        daemon.client.set_online(true);
        assert!(wait_until(Duration::from_secs(60), || folder.reached()));
        // The first file looks for what it made, and the second one takes it
        // over before Drive answers.
        std::thread::sleep(Duration::from_secs(3));
        let listing = daemon.client.hold_next_children_of(&drive.root());
        let taken = daemon
            .client
            .hold_next_landing(&drive.lookup("b.txt").unwrap());
        drop(folder);
        assert!(wait_until(Duration::from_secs(30), || listing.reached()));
        assert!(wait_until(Duration::from_secs(15), || taken.reached()));
        drop(listing);
        std::thread::sleep(Duration::from_secs(2));
        drop(taken);
        assert!(
            wait_until(Duration::from_secs(90), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
            }),
            "{:?}",
            daemon.pending()
        );
        let expected = [
            ("b.txt".to_string(), Some(b"new".to_vec())),
            ("z".to_string(), None),
            ("z/d".to_string(), Some(Vec::new())),
        ]
        .into();
        assert_eq!(crate::sim::run::contents(drive.tree()), expected);

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A file was renamed and deleted while its create was landing, so on Drive
    /// it kept its first name until the trash went out. The trash did not know
    /// that name, and a new file of it became a conflict copy (B419).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_renamed_and_deleted_as_it_lands_holds_its_name_on_drive() {
        let drive = FakeDrive::new();
        let dir = scratch("deleted-as-it-lands");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let path = |name: &str| daemon.mountpoint.join(name);
        let landing = daemon.client.hold_next_landing_of_any();
        daemon.write_new(&path("a.txt"), b"old").unwrap();
        assert!(wait_until(Duration::from_secs(30), || landing.reached()));
        daemon.client.set_online(false);
        std::thread::scope(|threads| {
            let gone = threads.spawn(|| {
                std::fs::rename(path("a.txt"), path("b.txt")).unwrap();
                std::fs::remove_file(path("b.txt")).unwrap();
            });
            // The delete waits for the landing.
            std::thread::sleep(Duration::from_secs(1));
            drop(landing);
            gone.join().unwrap();
        });
        let trash = daemon
            .client
            .hold_next_trash(&drive.lookup("a.txt").unwrap());
        daemon.client.set_online(true);
        assert!(wait_until(Duration::from_secs(60), || trash.reached()));
        daemon.write_new(&path("a.txt"), b"new").unwrap();
        // Long enough for the create to be sent and find the name taken.
        std::thread::sleep(Duration::from_secs(5));
        drop(trash);
        assert!(
            wait_until(Duration::from_secs(60), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
            }),
            "{:?}",
            daemon.pending()
        );
        let expected = [("a.txt".to_string(), Some(b"new".to_vec()))].into();
        assert_eq!(crate::sim::run::contents(drive.tree()), expected);

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Two files swapped names without a link, and a file took the name of the
    /// folder it was in. Each change held up the one it waited for: the swap
    /// ended with a conflict name, and the other never ended (B404).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn changes_that_wait_for_each_other_s_names_all_land() {
        let drive = FakeDrive::new();
        let device = drive.device();
        device.write("a.txt", b"was a");
        device.write("b.txt", b"was b");
        device.mkdir("y");
        device.write("y/inner.txt", b"inner");
        let dir = scratch("names-in-a-cycle");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let path = |name: &str| daemon.mountpoint.join(name);
        for name in ["a.txt", "b.txt", "y/inner.txt"] {
            std::fs::read(path(name)).unwrap();
        }
        daemon.client.set_online(false);
        for (from, to) in [("a.txt", "tmp"), ("b.txt", "a.txt"), ("tmp", "b.txt")] {
            std::fs::rename(path(from), path(to)).unwrap();
        }
        std::fs::rename(path("y/inner.txt"), path("tmp")).unwrap();
        std::fs::remove_dir(path("y")).unwrap();
        std::fs::rename(path("tmp"), path("y")).unwrap();
        daemon.client.set_online(true);
        assert!(
            wait_until(Duration::from_secs(90), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
            }),
            "{:?}",
            daemon.pending()
        );
        let expected = [
            ("a.txt".to_string(), Some(b"was b".to_vec())),
            ("b.txt".to_string(), Some(b"was a".to_vec())),
            ("y".to_string(), Some(b"inner".to_vec())),
        ]
        .into();
        assert_eq!(crate::sim::run::contents(drive.tree()), expected);
        assert_eq!(std::fs::read(path("y")).unwrap(), b"inner");
        let shown: std::collections::BTreeSet<String> = std::fs::read_dir(&daemon.mountpoint)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter(|name| name != "Shared with me")
            .collect();
        assert_eq!(shown, expected.keys().cloned().collect());

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A folder was moved into a new one that has its old name, without a link.
    /// The new one waited for the name, and the move for the new one, which
    /// ended up under a conflict name (B412).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_folder_moves_into_a_new_one_of_its_name() {
        let drive = FakeDrive::new();
        let device = drive.device();
        device.mkdir("y");
        device.write("y/inner.txt", b"inner");
        let dir = scratch("folder-into-its-namesake");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let path = |name: &str| daemon.mountpoint.join(name);
        assert_eq!(std::fs::read(path("y/inner.txt")).unwrap(), b"inner");
        daemon.client.set_online(false);
        std::fs::rename(path("y"), path("tmp")).unwrap();
        std::fs::create_dir(path("y")).unwrap();
        std::fs::create_dir(path("y/new")).unwrap();
        std::fs::rename(path("tmp"), path("y/new/old")).unwrap();
        daemon.client.set_online(true);
        assert!(
            wait_until(Duration::from_secs(60), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
            }),
            "{:?}",
            daemon.pending()
        );
        let expected = [
            ("y".to_string(), None),
            ("y/new".to_string(), None),
            ("y/new/old".to_string(), None),
            ("y/new/old/inner.txt".to_string(), Some(b"inner".to_vec())),
        ]
        .into();
        assert_eq!(crate::sim::run::contents(drive.tree()), expected);

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Drive made a file in a folder, its answer was lost, the file was moved
    /// out and the folder deleted. The folder was trashed with the file in it,
    /// and the file could not be moved out of the trash any more (B405).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_folder_is_not_trashed_while_a_file_sent_into_it_is_unanswered() {
        let drive = FakeDrive::new();
        drive.device().mkdir("y");
        let dir = scratch("lost-create-reply-folder-trashed");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let path = |name: &str| daemon.mountpoint.join(name);
        assert!(path("y").is_dir());
        daemon.client.lose_reply_to_next_create();
        daemon.write_new(&path("y/f.txt"), b"kept").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            drive.tree().contains_key("y/f.txt")
                && daemon
                    .pending()
                    .is_ok_and(|items| items.iter().any(|item| item.attempts > 0))
        }));
        std::fs::rename(path("y/f.txt"), path("f.txt")).unwrap();
        std::fs::remove_dir(path("y")).unwrap();
        assert!(
            wait_until(Duration::from_secs(60), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
            }),
            "{:?}",
            daemon.pending()
        );
        assert_eq!(
            crate::sim::run::contents(drive.tree()),
            [("f.txt".to_string(), Some(b"kept".to_vec()))].into(),
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A file is moved into a folder and back out, and the folder deleted,
    /// before the first move is answered. What was queued for the file went
    /// with the folder: the file ended up in the trash, without its last edit
    /// (B424).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_moved_back_out_of_a_folder_is_not_deleted_with_it() {
        for lost in [false, true] {
            let drive = FakeDrive::new();
            drive.device().mkdir("y");
            drive.device().write("f.txt", b"first");
            let dir = scratch(&format!("moved-back-out-{lost}"));
            let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
            let path = |name: &str| daemon.mountpoint.join(name);
            assert_eq!(std::fs::read(path("f.txt")).unwrap(), b"first");
            assert!(path("y").is_dir());

            let mut held = None;
            match lost {
                true => daemon.client.lose_reply_to_next_move(),
                false => held = Some(daemon.client.hold_reply_to_next_move()),
            }
            std::fs::rename(path("f.txt"), path("y/f.txt")).unwrap();
            assert!(wait_until(Duration::from_secs(30), || {
                drive.tree().contains_key("y/f.txt")
                    && (!lost
                        || daemon
                            .pending()
                            .is_ok_and(|items| items.iter().any(|item| item.attempts > 0)))
            }));
            std::fs::write(path("y/f.txt"), b"second").unwrap();
            std::fs::rename(path("y/f.txt"), path("f.txt")).unwrap();
            std::fs::remove_dir(path("y")).unwrap();
            // Time for the folder's trash to be sent, if nothing holds it back.
            std::thread::sleep(Duration::from_millis(500));
            drop(held);
            assert!(
                wait_until(Duration::from_secs(60), || {
                    daemon.pending().is_ok_and(|items| items.is_empty())
                }),
                "{:?}",
                daemon.pending()
            );
            assert_eq!(
                crate::sim::run::contents(drive.tree()),
                [("f.txt".to_string(), Some(b"second".to_vec()))].into(),
                "the first move's answer was lost: {lost}",
            );

            assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    /// Copy to `to` what a daemon in `from` leaves if it is killed now. The
    /// daemon still runs and may write meanwhile, and a copy of two moments is
    /// what no kill leaves, so one that saw a change is made again.
    fn copy_state(from: &Path, to: &Path) {
        type Seen = std::collections::BTreeMap<PathBuf, (bool, u64, std::time::SystemTime)>;
        fn list(path: &Path, seen: &mut Seen) -> io::Result<()> {
            let meta = std::fs::metadata(path)?;
            seen.insert(
                path.to_owned(),
                (meta.is_dir(), meta.len(), meta.modified()?),
            );
            if meta.is_dir() {
                for entry in std::fs::read_dir(path)? {
                    list(&entry?.path(), seen)?;
                }
            }
            Ok(())
        }
        let state = || -> io::Result<Seen> {
            let mut seen = Seen::new();
            for part in ["pdfs.db", "pdfs.db-wal", "cache"] {
                list(&from.join(part), &mut seen)?;
            }
            Ok(seen)
        };
        let copy = || -> io::Result<bool> {
            let before = state()?;
            let _ = std::fs::remove_dir_all(to);
            std::fs::create_dir_all(to)?;
            // Sorted, so a folder comes before what is in it.
            for (path, (is_dir, ..)) in &before {
                let copy = to.join(path.strip_prefix(from).unwrap());
                match is_dir {
                    true => std::fs::create_dir(copy)?,
                    false => drop(std::fs::copy(path, copy)?),
                }
            }
            Ok(state()? == before)
        };
        let mut last = None;
        let still = wait_until(Duration::from_secs(20), || {
            last = Some(copy());
            matches!(last, Some(Ok(true)))
        });
        assert!(still, "the state never held still: {last:?}");
    }

    /// A daemon was killed after two files had landed, and after it had staged
    /// a second save of one for the stand-in the file had until then. The save
    /// stayed in staging, and what the other landed with is not sent again
    /// (B406).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_save_staged_as_its_file_landed_is_uploaded_after_a_kill() {
        let drive = FakeDrive::new();
        let (first, second) = (scratch("staged-landed"), scratch("after-staged-landed"));
        let daemon = Daemon::start(&first, drive.client(1, Faults::lan())).unwrap();
        for name in ["a.txt", "b.txt"] {
            daemon
                .write_new(&daemon.mountpoint.join(name), b"first")
                .unwrap();
        }
        assert!(wait_until(Duration::from_secs(30), || {
            drive.tree().len() == 2 && daemon.pending().is_ok_and(|items| items.is_empty())
        }));
        copy_state(&first, &second);
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));

        let staging = second.join("cache").join("staging");
        let stand_in = |name: &str| {
            let db = rusqlite::Connection::open(second.join("pdfs.db")).unwrap();
            let lid: i64 = db
                .query_row("SELECT lid FROM nodes WHERE name = ?1", [name], |r| {
                    r.get(0)
                })
                .unwrap();
            format!("local~{lid}")
        };
        let stage = |uid: &str, at_ms: i64, bytes: &[u8]| {
            let blob = staging.join(format!("{uid}-{at_ms}-0"));
            let meta = pdfs_store::cache::StagedWrite {
                uid: uid.into(),
                len: bytes.len() as u64,
                complete: true,
                base_size: 0,
                base_mtime: 0,
                authored: vec![(0, bytes.len() as u64)],
                based_on: None,
                mtime: None,
            };
            std::fs::write(
                blob.with_extension("json"),
                serde_json::to_vec(&meta).unwrap(),
            )
            .unwrap();
            std::fs::write(blob, bytes).unwrap();
        };
        let now = pdfs_core::timestamp::now_secs() * 1000;
        stage(&stand_in("a.txt"), now + 1000, b"second save");
        stage(&stand_in("b.txt"), now - 60_000, b"an older one");

        let daemon = Daemon::start(&second, drive.client(2, Faults::lan())).unwrap();
        let on_drive = || crate::sim::run::contents(drive.tree());
        let expected = [
            ("a.txt".to_string(), Some(b"second save".to_vec())),
            ("b.txt".to_string(), Some(b"first".to_vec())),
        ]
        .into();
        assert!(
            wait_until(Duration::from_secs(30), || on_drive() == expected),
            "{:?}",
            on_drive()
        );
        // Drive has the bytes a moment before the daemon has its answer and
        // lets go of its copy.
        assert!(
            wait_until(Duration::from_secs(30), || {
                std::fs::read_dir(&staging).unwrap().count() == 0
            }),
            "{:?}",
            std::fs::read_dir(&staging).unwrap().collect::<Vec<_>>()
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        for dir in [first, second] {
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    /// A daemon was killed as its new files landed, and the next one asked for
    /// them before Drive listed them. It took them for deleted: a rename was
    /// dropped, and a save became a conflict copy (B408).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_drive_does_not_list_yet_is_not_taken_for_deleted() {
        let drive = FakeDrive::new();
        let (first, second) = (scratch("unlisted"), scratch("after-unlisted"));
        let daemon = Daemon::start(&first, drive.client(1, Faults::lan())).unwrap();
        for name in ["a.txt", "b.txt"] {
            daemon
                .write_new(&daemon.mountpoint.join(name), b"first")
                .unwrap();
        }
        assert!(wait_until(Duration::from_secs(30), || {
            drive.tree().len() == 2 && daemon.pending().is_ok_and(|items| items.is_empty())
        }));
        copy_state(&first, &second);
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));

        let late = Faults {
            listing_lag: Duration::from_secs(8),
            ..Faults::lan()
        };
        let daemon = Daemon::start(&second, drive.client(2, late)).unwrap();
        let path = |name: &str| daemon.mountpoint.join(name);
        std::fs::rename(path("a.txt"), path("c.txt")).unwrap();
        std::fs::write(path("b.txt"), b"second").unwrap();
        let on_drive = || crate::sim::run::contents(drive.tree());
        let expected = [
            ("b.txt".to_string(), Some(b"second".to_vec())),
            ("c.txt".to_string(), Some(b"first".to_vec())),
        ]
        .into();
        assert!(
            wait_until(Duration::from_secs(40), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
            }),
            "{:?}",
            daemon.pending()
        );
        assert_eq!(on_drive(), expected);

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        for dir in [first, second] {
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    /// A new file was written and synced while it was open, and landed empty
    /// before it was closed. The bytes were noted under the file's stand-in, so
    /// after a kill they were not uploaded (B406).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_synced_write_to_a_file_that_landed_is_uploaded_after_a_kill() {
        let drive = FakeDrive::new();
        let (first, second) = (scratch("synced-landed"), scratch("after-synced-landed"));
        let daemon = Daemon::start(&first, drive.client(1, Faults::lan())).unwrap();
        let mut file = std::fs::File::create(daemon.mountpoint.join("f.txt")).unwrap();
        std::io::Write::write_all(&mut file, b"synced").unwrap();
        file.sync_all().unwrap();
        // The queue looks at a file that stays open every half a minute.
        assert!(
            wait_until(Duration::from_secs(90), || {
                drive.tree().contains_key("f.txt")
                    && daemon.pending().is_ok_and(|items| items.is_empty())
            }),
            "{:?} {:?}",
            drive.tree(),
            daemon.pending()
        );
        copy_state(&first, &second);
        drop(file);
        daemon.client.set_online(false);
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));

        let daemon = Daemon::start(&second, drive.client(2, Faults::lan())).unwrap();
        let on_drive = || crate::sim::run::contents(drive.tree());
        let expected = [("f.txt".to_string(), Some(b"synced".to_vec()))].into();
        assert!(
            wait_until(Duration::from_secs(30), || on_drive() == expected),
            "{:?}",
            on_drive()
        );
        assert_eq!(
            std::fs::read(daemon.mountpoint.join("f.txt")).unwrap(),
            b"synced"
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        for dir in [first, second] {
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    /// A file was sent under one name, renamed, and deleted before the lost
    /// answer was made up for. Its trash looked under the new name first, where
    /// it was never sent, and took another device's new and empty file there
    /// for its own (B390).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_renamed_and_deleted_does_not_take_another_s_empty_file_along() {
        let drive = FakeDrive::new();
        let dir = scratch("lost-create-reply-other-empty");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let path = |name: &str| daemon.mountpoint.join(name);
        daemon.client.lose_reply_to_next_create();
        daemon.write_new(&path("sent.txt"), b"ours").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            drive.tree().contains_key("sent.txt")
                && daemon
                    .pending()
                    .is_ok_and(|items| items.iter().any(|item| item.attempts > 0))
        }));
        daemon.client.set_online(false);
        std::fs::rename(path("sent.txt"), path("new.txt")).unwrap();
        std::fs::remove_file(path("new.txt")).unwrap();
        drive.device().write("new.txt", b"");
        std::thread::sleep(Duration::from_secs(1));
        daemon.client.set_online(true);
        assert!(
            wait_until(Duration::from_secs(60), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
            }),
            "{:?}",
            daemon.pending()
        );
        assert_eq!(drive.tree().keys().collect::<Vec<_>>(), ["new.txt"]);

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The size of a write recovered at start is in the database too, so it
    /// is still known once the upload has landed and nothing is queued to say
    /// it (B387).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_start_stores_the_size_of_a_queued_write() {
        let drive = FakeDrive::new();
        let dir = scratch("queued-size-stored");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        daemon.client.set_online(false);
        daemon
            .write_new(&daemon.mountpoint.join("f.txt"), b"bytes")
            .unwrap();
        let queued = || daemon.pending().unwrap();
        assert!(wait_until(Duration::from_secs(30), || !queued().is_empty()));
        let client = daemon.client.clone();
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));

        // A stop between the two leaves the queued bytes and not the row.
        let stored = |db: &Db| {
            let uid = db.pending_ops().unwrap().remove(0).uid;
            db.node_by_uid(&uid).unwrap().unwrap()
        };
        let db = reopen(&dir);
        let mut node = stored(&db);
        assert_eq!(pdfs_drive::node_size(&node), 5);
        pdfs_vfs::nodes::set_unsealed_size(&mut node, 0);
        db.upsert_node(&node).unwrap();
        drop(db);

        let daemon = Daemon::start(&dir, client).unwrap();
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        assert_eq!(pdfs_drive::node_size(&stored(&reopen(&dir))), 5);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A daemon was killed after a new file landed and before it read the file
    /// back. The next one knew the file by its stand-in's time alone. Its own
    /// rename moved the time on Drive, and a write queued before that landed as
    /// a conflict copy (B394).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_write_after_a_kill_during_a_landing_is_not_a_conflict() {
        let drive = FakeDrive::new();
        let (first, second) = (scratch("killed-landing"), scratch("after-killed-landing"));
        let daemon = Daemon::start(&first, drive.client(1, Faults::lan())).unwrap();
        let landing = daemon.client.hold_next_landing_of_any();
        daemon
            .write_new(&daemon.mountpoint.join("f.txt"), b"first")
            .unwrap();
        assert!(wait_until(Duration::from_secs(30), || landing.reached()));
        // What a kill at this moment leaves.
        for file in ["pdfs.db", "pdfs.db-wal"] {
            std::fs::copy(first.join(file), second.join(file)).unwrap();
        }
        drop(landing);
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));

        // Drive stamps in whole seconds.
        std::thread::sleep(Duration::from_millis(1200));
        let daemon = Daemon::start(&second, drive.client(2, Faults::lan())).unwrap();
        let path = |name: &str| daemon.mountpoint.join(name);
        std::fs::write(path("f.txt"), b"second one").unwrap();
        std::fs::rename(path("f.txt"), path("g.txt")).unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            drive.tree().contains_key("g.txt")
        }));
        // A listing brings the revision before the write is sent, so the write
        // no longer looks like one to a file never read back.
        let folder = daemon.mountpoint.to_string_lossy().into_owned();
        let refresh = Request::Refresh {
            scope: RefreshScope::Dir {
                path: folder.clone(),
            },
        };
        assert!(matches!(daemon.request(&refresh), Ok(Response::Ok { .. })));
        daemon.request(&Request::ListDir { path: folder }).unwrap();
        assert!(!daemon.pending().unwrap().is_empty(), "sent too early");
        assert!(
            wait_until(Duration::from_secs(60), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
            }),
            "{:?}",
            daemon.pending()
        );
        let on_drive = crate::sim::run::contents(drive.tree());
        assert_eq!(
            on_drive,
            [("g.txt".to_string(), Some(b"second one".to_vec()))].into(),
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        for dir in [first, second] {
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_deleted_after_a_restart_leaves_drive_with_what_its_create_sent() {
        // Drive made the file with the bytes its create sent, but the answer
        // was lost, and the file was written again. After a restart the file
        // was deleted. The trash knew only the bytes the file held last, which
        // were not the ones Drive had, so it left that file on Drive (B183).
        let drive = FakeDrive::new();
        let dir = scratch("lost-create-reply-restart-deleted");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let path = daemon.mountpoint.join("f.txt");

        let held = daemon.client.hold_reply_to_next_create();
        daemon.client.lose_reply_to_next_create();
        daemon.write_new(&path, b"first").unwrap();
        assert!(wait_until(Duration::from_secs(30), || held.reached()));
        std::fs::write(&path, b"second").unwrap();
        // The kernel sends the release after `close` returns. Attaching the
        // bytes resets the create's attempts, so a release that came after the
        // lost reply had it retried at once, and the retry landed before
        // anything here saw it fail. The bytes it replaced go only once they
        // are attached.
        let staged = dir.join("cache").join("staging");
        assert!(wait_until(Duration::from_secs(30), || {
            let blobs: Vec<Vec<u8>> = std::fs::read_dir(&staged)
                .into_iter()
                .flatten()
                .filter_map(|e| e.ok())
                .filter_map(|e| std::fs::read(e.path()).ok())
                .collect();
            blobs.iter().any(|b| b == b"second") && !blobs.iter().any(|b| b == b"first")
        }));
        drop(held);
        assert!(wait_until(Duration::from_secs(30), || {
            daemon
                .pending()
                .is_ok_and(|items| items.iter().any(|item| item.attempts > 0))
        }));
        daemon.client.set_online(false);
        let daemon = daemon.restart().unwrap();
        let path = daemon.mountpoint.join("f.txt");
        std::fs::remove_file(&path).unwrap();
        daemon.client.set_online(true);
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty()) && drive.tree().is_empty()
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );
        assert!(!path.exists());

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_renamed_after_its_create_lost_its_answer_lands_once() {
        // Drive made the file, but the answer was lost, and the file was
        // renamed before the retry. The retry looked for the file Drive made
        // under the new name only, and made a second one there (B184).
        let drive = FakeDrive::new();
        let dir = scratch("lost-create-reply-renamed");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let file = |bytes: &[u8]| Some(Entry::File(Arc::new(bytes.to_vec())));

        daemon.client.lose_reply_to_next_create();
        daemon
            .write_new(&daemon.mountpoint.join("f.txt"), b"first")
            .unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon
                .pending()
                .is_ok_and(|items| items.iter().any(|item| item.attempts > 0))
        }));
        daemon.client.set_online(false);
        std::fs::rename(
            daemon.mountpoint.join("f.txt"),
            daemon.mountpoint.join("g.txt"),
        )
        .unwrap();
        daemon.client.set_online(true);
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.tree().get("g.txt").cloned() == file(b"first")
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );
        assert_eq!(drive.tree().len(), 1, "{:?}", drive.tree());

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_new_file_under_the_name_a_lost_create_was_sent_as_keeps_it() {
        // As above, and a new file took the first name. The node the lost
        // answer left holds the name until the retry adopts it and renames it
        // away. The new file's create took the name as someone else's and
        // landed as a conflict copy (B332).
        let drive = FakeDrive::new();
        let dir = scratch("lost-create-reply-name-reused");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let file = |bytes: &[u8]| Some(Entry::File(Arc::new(bytes.to_vec())));

        daemon.client.lose_reply_to_next_create();
        daemon
            .write_new(&daemon.mountpoint.join("f.txt"), b"first")
            .unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon
                .pending()
                .is_ok_and(|items| items.iter().any(|item| item.attempts > 0))
        }));
        daemon.client.set_online(false);
        std::fs::rename(
            daemon.mountpoint.join("f.txt"),
            daemon.mountpoint.join("g.txt"),
        )
        .unwrap();
        daemon
            .write_new(&daemon.mountpoint.join("f.txt"), b"second")
            .unwrap();
        daemon.client.set_online(true);
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.tree().get("g.txt").cloned() == file(b"first")
                    && drive.tree().get("f.txt").cloned() == file(b"second")
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );
        assert_eq!(drive.tree().len(), 2, "{:?}", drive.tree());

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_renamed_after_its_create_lost_its_answer_lands_once_before_it_is_listed() {
        // As above, on a Drive that lists a new node only seconds after it
        // answers. The retry found no node in the listing, made a second
        // file under the new name, and left the first on Drive (B333).
        let drive = FakeDrive::new();
        let dir = scratch("lost-create-reply-renamed-unlisted");
        let faults = Faults {
            listing_lag: Duration::from_secs(5),
            ..Faults::lan()
        };
        let daemon = Daemon::start(&dir, drive.client(1, faults)).unwrap();
        let file = |bytes: &[u8]| Some(Entry::File(Arc::new(bytes.to_vec())));

        daemon.client.lose_reply_to_next_create();
        daemon
            .write_new(&daemon.mountpoint.join("f.txt"), b"first")
            .unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon
                .pending()
                .is_ok_and(|items| items.iter().any(|item| item.attempts > 0))
        }));
        std::fs::rename(
            daemon.mountpoint.join("f.txt"),
            daemon.mountpoint.join("g.txt"),
        )
        .unwrap();
        assert!(
            wait_until(Duration::from_secs(60), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.tree().get("g.txt").cloned() == file(b"first")
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );
        assert_eq!(drive.tree().len(), 1, "{:?}", drive.tree());

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_create_retried_before_its_node_is_listed_is_not_a_conflict() {
        // A create reached Drive and lost its answer, on a Drive that lists a
        // new node only seconds after it answers. The retry found the name
        // taken and no node in the listing, took its own node for someone
        // else's, and landed as a conflict copy (B333).
        let drive = FakeDrive::new();
        let dir = scratch("lost-create-reply-unlisted");
        let faults = Faults {
            listing_lag: Duration::from_secs(5),
            ..Faults::lan()
        };
        let daemon = Daemon::start(&dir, drive.client(1, faults)).unwrap();
        let file = |bytes: &[u8]| Some(Entry::File(Arc::new(bytes.to_vec())));

        daemon.client.lose_reply_to_next_create();
        daemon
            .write_new(&daemon.mountpoint.join("f.txt"), b"first")
            .unwrap();
        assert!(
            wait_until(Duration::from_secs(60), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.tree().get("f.txt").cloned() == file(b"first")
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );
        assert_eq!(drive.tree().len(), 1, "{:?}", drive.tree());

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A file was deleted and made again, the answer to the new one's create
    /// was lost, and the daemon was started again. The retry found the name
    /// taken and the deleted file still listed under it, took that one for
    /// someone else's, and landed as a conflict copy (B423).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_create_retried_while_the_file_before_it_is_still_listed_is_not_a_conflict() {
        let drive = FakeDrive::new();
        let dir = scratch("lost-create-reply-old-listed");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let path = daemon.mountpoint.join("f.txt");
        let drained = |daemon: &Daemon| daemon.pending().is_ok_and(|items| items.is_empty());

        daemon.write_new(&path, b"first").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            drained(&daemon) && drive.tree().contains_key("f.txt")
        }));
        daemon.client.set_faults(Faults {
            listing_lag: Duration::from_secs(12),
            ..Faults::lan()
        });
        std::fs::remove_file(&path).unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            drained(&daemon) && drive.tree().is_empty()
        }));
        daemon.client.lose_reply_to_next_create();
        daemon.write_new(&path, b"second").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            drive.tree().contains_key("f.txt")
        }));
        daemon.client.set_online(false);
        let daemon = daemon.restart().unwrap();
        daemon.client.set_online(true);
        assert!(
            wait_until(Duration::from_secs(60), || drained(&daemon)),
            "{:?}",
            daemon.pending()
        );
        assert_eq!(
            crate::sim::run::contents(drive.tree()),
            [("f.txt".to_string(), Some(b"second".to_vec()))].into(),
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_renamed_and_deleted_after_its_create_lost_its_answer_leaves_nothing() {
        // As above, and the file was deleted after the rename. The trash
        // looked for the file Drive made under the last name only, and left
        // it on Drive under the first (B184).
        let drive = FakeDrive::new();
        let dir = scratch("lost-create-reply-renamed-deleted");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();

        daemon.client.lose_reply_to_next_create();
        daemon
            .write_new(&daemon.mountpoint.join("f.txt"), b"first")
            .unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon
                .pending()
                .is_ok_and(|items| items.iter().any(|item| item.attempts > 0))
        }));
        daemon.client.set_online(false);
        std::fs::rename(
            daemon.mountpoint.join("f.txt"),
            daemon.mountpoint.join("g.txt"),
        )
        .unwrap();
        std::fs::remove_file(daemon.mountpoint.join("g.txt")).unwrap();
        daemon.client.set_online(true);
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty()) && drive.tree().is_empty()
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_withdrawn_create_leaves_the_file_renamed_to_the_name_it_was_sent_under() {
        // A create was sent as d and refused, the file renamed to q, and an
        // empty file of the user's renamed to d. Deleting q left a trash that
        // looked for what the create may have made under d, took the user's
        // empty file for it and trashed it (B193).
        let drive = FakeDrive::new();
        let dir = scratch("withdrawn-create-renamed-over");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mnt = daemon.mountpoint.clone();
        let empty = Some(Entry::File(Arc::new(Vec::new())));

        std::fs::write(mnt.join("e.md"), b"").unwrap();
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.tree().get("e.md").cloned() == empty
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );
        drive.set_quota(0);
        std::fs::write(mnt.join("d"), b"refused").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon
                .pending()
                .is_ok_and(|items| items.iter().any(|item| item.attempts > 0))
        }));
        std::fs::rename(mnt.join("d"), mnt.join("q")).unwrap();
        std::fs::rename(mnt.join("e.md"), mnt.join("d")).unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            drive.tree().get("d").cloned() == empty
        }));
        std::fs::remove_file(mnt.join("q")).unwrap();
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
            }),
            "{:?}",
            daemon.pending()
        );
        let tree = drive.tree();
        assert_eq!(tree.get("d").cloned(), empty, "{tree:?}");
        assert_eq!(tree.len(), 1, "{tree:?}");
        assert_eq!(std::fs::read(mnt.join("d")).unwrap(), b"");

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A file was sent as d without an answer, renamed to e.md and deleted, and
    /// a new d made. The new one was tried again and again while it waited for
    /// the trash, counted as on the wire each time, and the trash took the node
    /// under d for the one it was making. The deleted file stayed on Drive as d,
    /// and the new one landed as a conflict copy (B421). Seen in
    /// `a_daemon_killed_as_drive_makes_a_change_loses_nothing` seed 10.
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_new_file_waits_for_the_deleted_one_an_unanswered_create_left_under_its_name() {
        let drive = FakeDrive::new();
        let dir = scratch("withdrawn-create-new-file");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let path = |name: &str| daemon.mountpoint.join(name);
        daemon.client.lose_reply_to_next_create();
        daemon.write_new(&path("d"), b"deleted").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            drive.tree().contains_key("d")
                && daemon
                    .pending()
                    .is_ok_and(|items| items.iter().any(|item| item.attempts > 0))
        }));
        daemon.client.set_online(false);
        std::fs::rename(path("d"), path("e.md")).unwrap();
        daemon.write_new(&path("d"), b"new").unwrap();
        std::fs::remove_file(path("e.md")).unwrap();
        // The trash looks for what the create made while the new file waits.
        let listing = daemon.client.hold_next_children_of(&drive.root());
        daemon.client.set_online(true);
        assert!(wait_until(Duration::from_secs(30), || listing.reached()));
        std::thread::sleep(Duration::from_secs(1));
        let pending = daemon.pending().unwrap();
        assert!(pending.iter().all(|item| item.attempts < 10), "{pending:?}");
        drop(listing);
        assert!(
            wait_until(Duration::from_secs(60), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
            }),
            "{:?}",
            daemon.pending()
        );
        assert_eq!(
            crate::sim::run::contents(drive.tree()),
            [("d".to_string(), Some(b"new".to_vec()))].into()
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A file was renamed on Drive and the answer got lost. It was moved on from
    /// there, and a new file made under the name. The new one met the first on
    /// Drive, took it for another device's, and landed as a conflict copy (B440).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_new_file_waits_for_the_name_an_unanswered_rename_gave_away() {
        let drive = FakeDrive::new();
        let dir = scratch("unanswered-rename-new-file");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let path = |name: &str| daemon.mountpoint.join(name);
        let idle = || daemon.pending().is_ok_and(|items| items.is_empty());
        std::fs::create_dir(path("x")).unwrap();
        daemon.write_new(&path("d"), b"first").unwrap();
        assert!(wait_until(Duration::from_secs(30), idle));
        let uid = drive.lookup("d").unwrap();

        daemon.client.lose_reply_to_next_rename();
        std::fs::rename(path("d"), path("b.txt")).unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            drive.tree().contains_key("b.txt")
                && daemon
                    .pending()
                    .is_ok_and(|items| items.iter().any(|item| item.attempts > 0))
        }));
        daemon.client.set_online(false);
        std::fs::rename(path("b.txt"), path("x/d")).unwrap();
        daemon.write_new(&path("b.txt"), b"new").unwrap();
        // The new file is sent while the first one still has the name.
        let read = daemon.client.hold_next_read(&uid);
        daemon.client.set_online(true);
        assert!(wait_until(Duration::from_secs(30), || read.reached()));
        std::thread::sleep(Duration::from_secs(1));
        drop(read);
        assert!(
            wait_until(Duration::from_secs(60), idle),
            "{:?}",
            daemon.pending()
        );
        assert_eq!(
            crate::sim::run::contents(drive.tree()),
            [
                ("b.txt".to_string(), Some(b"new".to_vec())),
                ("x".to_string(), None),
                ("x/d".to_string(), Some(b"first".to_vec())),
            ]
            .into()
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// As above, with the answer to the rename still on its way. The move on from
    /// the name was queued on its own behind the rename, and did not know the
    /// name until that was done (B493).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_new_file_waits_for_the_name_a_rename_on_the_wire_gave_away() {
        let drive = FakeDrive::new();
        let dir = scratch("rename-on-the-wire-new-file");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let path = |name: &str| daemon.mountpoint.join(name);
        let idle = || daemon.pending().is_ok_and(|items| items.is_empty());
        std::fs::create_dir(path("x")).unwrap();
        daemon.write_new(&path("d"), b"first").unwrap();
        assert!(wait_until(Duration::from_secs(30), idle));

        let rename = daemon.client.hold_reply_to_next_rename();
        std::fs::rename(path("d"), path("b.txt")).unwrap();
        assert!(wait_until(Duration::from_secs(30), || rename.reached()));
        std::fs::rename(path("b.txt"), path("x/d")).unwrap();
        daemon.write_new(&path("b.txt"), b"new").unwrap();
        // The new file is sent while the first one still has the name.
        std::thread::sleep(Duration::from_secs(3));
        drop(rename);
        assert!(
            wait_until(Duration::from_secs(60), idle),
            "{:?}",
            daemon.pending()
        );
        assert_eq!(
            crate::sim::run::contents(drive.tree()),
            [
                ("b.txt".to_string(), Some(b"new".to_vec())),
                ("x".to_string(), None),
                ("x/d".to_string(), Some(b"first".to_vec())),
            ]
            .into()
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Wait until Drive has got the create `late` is for and the daemon knows
    /// that its answer is lost.
    fn goes_unanswered(daemon: &Daemon, late: &LateCreate) -> bool {
        wait_until(Duration::from_secs(30), || {
            late.reached()
                && daemon
                    .pending()
                    .is_ok_and(|items| items.iter().any(|item| item.attempts > 0))
        })
    }

    /// Wait until the queue of `daemon` is empty, and check that Drive holds
    /// the file `name` with `bytes` and nothing else.
    fn ends_with(daemon: &Daemon, drive: &FakeDrive, name: &str, bytes: &[u8]) {
        assert!(
            wait_until(Duration::from_secs(60), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
            }),
            "{:?}",
            daemon.pending()
        );
        assert_eq!(
            crate::sim::run::contents(drive.tree()),
            [(name.to_string(), Some(bytes.to_vec()))].into()
        );
    }

    /// A file was deleted after the answer to its create was lost, and a new one
    /// made under its name. Drive was still at work on the lost create: the
    /// trash found nothing under the name and was done, and then the deleted
    /// file came, took the name, and the new one landed as a conflict copy
    /// (B426).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_deleted_file_whose_create_lands_late_does_not_come_back() {
        let drive = FakeDrive::new();
        let dir = scratch("withdrawn-create-lands-late");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let path = daemon.mountpoint.join("f.txt");
        let late = daemon.client.land_next_create_late();
        daemon.write_new(&path, b"deleted").unwrap();
        assert!(goes_unanswered(&daemon, &late));

        let sending = daemon.client.hold_next_create();
        std::fs::remove_file(&path).unwrap();
        daemon.write_new(&path, b"new").unwrap();
        // The new file goes out only once the trash is done looking.
        wait_until(Duration::from_secs(4), || sending.reached());
        late.land().unwrap();
        drop(sending);
        ends_with(&daemon, &drive, "f.txt", b"new");

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The same with the daemon started again in between, which knows of the
    /// lost create only from the queue (B426). Seen in the acceptance case that
    /// kills the daemon.
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_deleted_file_whose_create_lands_after_a_restart_does_not_come_back() {
        let drive = FakeDrive::new();
        let dir = scratch("withdrawn-create-lands-after-restart");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let path = daemon.mountpoint.join("f.txt");
        let late = daemon.client.land_next_create_late();
        daemon.write_new(&path, b"deleted").unwrap();
        assert!(goes_unanswered(&daemon, &late));

        daemon.client.set_online(false);
        std::fs::remove_file(&path).unwrap();
        daemon.write_new(&path, b"new").unwrap();
        let daemon = daemon.restart().unwrap();
        let sending = daemon.client.hold_next_create();
        daemon.client.set_online(true);
        wait_until(Duration::from_secs(4), || sending.reached());
        late.land().unwrap();
        drop(sending);
        ends_with(&daemon, &drive, "f.txt", b"new");

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A file was renamed after the answer to its create was lost. The retry
    /// found nothing under the old name and made the file under the new one.
    /// Then the lost create landed, and the file was there twice (B426).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_renamed_file_whose_create_lands_late_is_there_once() {
        let drive = FakeDrive::new();
        let dir = scratch("renamed-create-lands-late");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let path = |name: &str| daemon.mountpoint.join(name);
        let late = daemon.client.land_next_create_late();
        daemon.write_new(&path("old.txt"), b"bytes").unwrap();
        assert!(goes_unanswered(&daemon, &late));

        std::fs::rename(path("old.txt"), path("new.txt")).unwrap();
        wait_until(Duration::from_secs(4), || {
            drive.tree().contains_key("new.txt")
        });
        late.land().unwrap();
        ends_with(&daemon, &drive, "new.txt", b"bytes");

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Drive refused a new file in the first seconds after a start, and the file
    /// was renamed. Its retry waited ten seconds for the refused create to
    /// land. Seen in `one-client-echoes` seed 2 (B426).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_renamed_file_does_not_wait_for_a_create_drive_refused() {
        let drive = FakeDrive::new();
        let dir = scratch("renamed-create-refused");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let path = |name: &str| daemon.mountpoint.join(name);
        drive.set_quota(3);
        take_logged();
        daemon.write_new(&path("old.txt"), b"bytes").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon
                .pending()
                .is_ok_and(|items| items.iter().any(|item| item.attempts > 0))
        }));
        std::fs::rename(path("old.txt"), path("new.txt")).unwrap();
        drive.set_quota(i64::MAX);
        ends_with(&daemon, &drive, "new.txt", b"bytes");
        let logged = take_logged();
        assert!(
            !logged.iter().any(|line| line.contains("went unanswered")),
            "{logged:?}"
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_withdrawn_create_leaves_a_new_file_whose_create_is_on_the_wire() {
        // A create was sent as f.txt and refused, and the file renamed to q.
        // A new f.txt was then sent, and while its answer was on the way, q
        // was deleted. Its trash looked for what the create may have made
        // under f.txt, took the new file's node for it and trashed it, and the
        // new file's next write was kept as a conflict copy (B331). Seen in
        // `one-client-wifi` seed 7.
        let drive = FakeDrive::new();
        let dir = scratch("withdrawn-create-racing");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mnt = daemon.mountpoint.clone();
        let file = |bytes: &[u8]| Some(Entry::File(Arc::new(bytes.to_vec())));

        // Room for an empty file, not for the first one.
        drive.set_quota(3);
        daemon.write_new(&mnt.join("f.txt"), b"deleted").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon
                .pending()
                .is_ok_and(|items| items.iter().any(|item| item.attempts > 0))
        }));
        std::fs::rename(mnt.join("f.txt"), mnt.join("q")).unwrap();

        let reply = daemon.client.hold_reply_to_next_create();
        std::fs::File::create(mnt.join("f.txt")).unwrap();
        assert!(wait_until(Duration::from_secs(30), || reply.reached()));
        // Past the lag with which the fake lists a new node.
        std::thread::sleep(Duration::from_millis(500));
        std::fs::remove_file(mnt.join("q")).unwrap();
        // The trash goes once the create's backoff is over, looks for what the
        // create made while the new file's answer is still held, and waits.
        assert!(
            wait_until(Duration::from_secs(60), || {
                daemon.pending().is_ok_and(|items| {
                    items
                        .iter()
                        .any(|item| item.kind == "trash" && item.attempts > 0)
                })
            }),
            "{:?}",
            daemon.pending()
        );
        drop(reply);
        drive.set_quota(i64::MAX);
        std::fs::write(mnt.join("f.txt"), b"kept").unwrap();

        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.tree().get("f.txt").cloned() == file(b"kept")
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );
        assert_eq!(drive.tree().len(), 1, "{:?}", drive.tree());
        assert_eq!(std::fs::read(mnt.join("f.txt")).unwrap(), b"kept");

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_withdrawn_create_whose_trash_was_lost_is_trashed_again() {
        // Drive made the file, its answer was lost, and the file was deleted.
        // The trash found the node and hid it, but its request never reached
        // Drive. The next attempt looked for the node again, passed over it as
        // hidden, and took the create for one that never landed (B349). Seen
        // in `one-client-wifi` seed 7.
        let drive = FakeDrive::new();
        let dir = scratch("withdrawn-create-lost-trash");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mnt = daemon.mountpoint.clone();
        let file = |bytes: &[u8]| Some(Entry::File(Arc::new(bytes.to_vec())));

        daemon.client.lose_reply_to_next_create();
        daemon.client.drop_next_trash();
        daemon.write_new(&mnt.join("d"), b"deleted").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon
                .pending()
                .is_ok_and(|items| items.iter().any(|item| item.attempts > 0))
        }));
        assert_eq!(drive.tree().get("d").cloned(), file(b"deleted"));
        std::fs::remove_file(mnt.join("d")).unwrap();
        assert!(
            wait_until(Duration::from_secs(60), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
            }),
            "{:?}",
            daemon.pending()
        );
        assert!(drive.tree().is_empty(), "{:?}", drive.tree());

        // The name is free again.
        std::fs::write(mnt.join("d"), b"second").unwrap();
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.tree().get("d").cloned() == file(b"second")
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );
        assert_eq!(drive.tree().len(), 1, "{:?}", drive.tree());

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_listing_taken_while_a_withdrawn_create_lands_does_not_keep_it() {
        // A file deleted while its create was on the wire. Drive made the node
        // and listed it before the drain had its answer, and a refresh then put
        // it in the tree. The drain hid it and trashed it, but the entry stayed:
        // a new file made under the name opened the trashed node, and every
        // write and rename of it was refused with EACCES (B303).
        let drive = FakeDrive::new();
        let dir = scratch("withdrawn-create-listed");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mnt = daemon.mountpoint.clone();
        let file = |bytes: &[u8]| Some(Entry::File(Arc::new(bytes.to_vec())));

        let held = daemon.client.hold_reply_to_next_create();
        daemon.write_new(&mnt.join("d"), b"first").unwrap();
        assert!(wait_until(Duration::from_secs(30), || held.reached()));
        std::fs::remove_file(mnt.join("d")).unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            drive.tree().get("d").cloned() == file(b"first")
        }));
        // Past the listing lag, so the refresh finds the node Drive made.
        std::thread::sleep(Duration::from_millis(300));
        let refresh = Request::Refresh {
            scope: RefreshScope::Dir {
                path: mnt.to_string_lossy().into_owned(),
            },
        };
        assert!(matches!(daemon.request(&refresh), Ok(Response::Ok { .. })));
        let _ = std::fs::read_dir(&mnt).unwrap().count();
        drop(held);
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && !drive.tree().contains_key("d")
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );
        assert!(
            !mnt.join("d").exists(),
            "the trashed create is still listed"
        );

        std::fs::write(mnt.join("d"), b"second").unwrap();
        std::fs::rename(mnt.join("d"), mnt.join("c.bin")).unwrap();
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.tree().get("c.bin").cloned() == file(b"second")
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_made_under_the_name_of_a_create_on_the_wire_waits_for_it() {
        // A file renamed while its create was on the wire, and a new one made
        // under its old name. The new file's create found the name held by the
        // first and woke itself again after every try: it spent its waits in
        // milliseconds and landed under a conflict name, which the mount then
        // showed instead of the user's (B154).
        let drive = FakeDrive::new();
        let dir = scratch("create-waits-for-create");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mount = &daemon.mountpoint;
        let file = |bytes: &[u8]| Some(Entry::File(Arc::new(bytes.to_vec())));

        let held = daemon.client.hold_reply_to_next_create();
        daemon.write_new(&mount.join("c.bin"), b"first").unwrap();
        assert!(wait_until(Duration::from_secs(30), || held.reached()));
        std::fs::rename(mount.join("c.bin"), mount.join("d")).unwrap();
        std::fs::write(mount.join("c.bin"), b"second").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon
                .pending()
                .is_ok_and(|items| items.iter().any(|op| op.attempts > 0))
        }));
        // Long enough for the waits to run out, were they not waits.
        std::thread::sleep(Duration::from_millis(300));
        drop(held);
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.tree().get("d").cloned() == file(b"first")
                    && drive.tree().get("c.bin").cloned() == file(b"second")
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );
        assert_eq!(drive.tree().len(), 2, "{:?}", drive.tree());
        assert_eq!(std::fs::read(mount.join("c.bin")).unwrap(), b"second");

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_write_whose_answer_was_lost_lands_once() {
        // Drive made the revision, but its answer was lost. The retry found
        // the file at a revision it did not know and kept the write as a
        // conflict copy of itself (B155).
        let drive = FakeDrive::new();
        let dir = scratch("lost-revision-reply");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let path = daemon.mountpoint.join("f.txt");
        let file = |bytes: &[u8]| Some(Entry::File(Arc::new(bytes.to_vec())));

        std::fs::write(&path, b"first").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty())
                && drive.tree().get("f.txt").cloned() == file(b"first")
        }));
        daemon.client.lose_reply_to_next_revision();
        std::fs::write(&path, b"second").unwrap();
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.tree().get("f.txt").cloned() == file(b"second")
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );
        assert_eq!(drive.tree().len(), 1, "{:?}", drive.tree());

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_write_after_one_whose_answer_was_lost_is_not_a_conflict() {
        // As above, but the file was written again before the retry. The
        // newer write was based on the revision before the lost one, found
        // the file at a revision it did not know, and its bytes were not the
        // ones Drive held: it was kept as a conflict copy of the user's own
        // file (B320). Seen in `one-client-flaky` seed 4.
        let drive = FakeDrive::new();
        let dir = scratch("lost-revision-reply-then-write");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let path = daemon.mountpoint.join("f.txt");
        let file = |bytes: &[u8]| Some(Entry::File(Arc::new(bytes.to_vec())));

        std::fs::write(&path, b"first").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty())
                && drive.tree().get("f.txt").cloned() == file(b"first")
        }));
        daemon.client.lose_reply_to_next_revision();
        std::fs::write(&path, b"second").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon
                .pending()
                .is_ok_and(|items| items.iter().any(|item| item.attempts > 0))
        }));
        assert_eq!(drive.tree().get("f.txt").cloned(), file(b"second"));
        std::fs::write(&path, b"third").unwrap();
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.tree().get("f.txt").cloned() == file(b"third")
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );
        assert_eq!(drive.tree().len(), 1, "{:?}", drive.tree());

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_write_over_a_superseded_upload_whose_answer_was_lost_is_not_a_conflict() {
        // As above, but the newer write came while the upload was on the
        // wire, so it was cancelled. Drive made the revision and the answer
        // was lost; the drain took that for the cancel and did not note the
        // bytes as possibly ours. The newer write, based on the revision
        // before, was kept as a conflict copy of the user's own file (B275).
        // Seen in `one-client-wifi` seed 7.
        let drive = FakeDrive::new();
        let dir = scratch("superseded-upload-lost-reply");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let path = daemon.mountpoint.join("f.txt");
        let file = |bytes: &[u8]| Some(Entry::File(Arc::new(bytes.to_vec())));

        std::fs::write(&path, b"first").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty())
                && drive.tree().get("f.txt").cloned() == file(b"first")
        }));
        let uid = drive.lookup("f.txt").unwrap();
        let upload = daemon.client.hold_next_revision(&uid);
        daemon.client.lose_reply_to_next_revision();
        std::fs::write(&path, b"second").unwrap();
        assert!(wait_until(Duration::from_secs(30), || upload.reached()));
        // Queued while the upload is on the wire, which cancels it.
        std::fs::write(&path, b"third").unwrap();
        std::thread::sleep(Duration::from_secs(1));
        drop(upload);
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
                    && drive.tree().get("f.txt").cloned() == file(b"third")
            }),
            "{:?} {:?}",
            daemon.pending(),
            drive.tree()
        );
        assert_eq!(drive.tree().len(), 1, "{:?}", drive.tree());

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_pdfs_copy_copies_on_drive_and_waits_for_unsynced_changes() {
        let drive = FakeDrive::new();
        let dir = scratch("pdfs-copy");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();

        let mount = &daemon.mountpoint;
        std::fs::create_dir_all(mount.join("src/inner")).unwrap();
        std::fs::create_dir_all(mount.join("dest")).unwrap();
        std::fs::write(mount.join("src/a.txt"), b"alpha").unwrap();
        std::fs::write(mount.join("src/inner/b.txt"), b"beta").unwrap();
        let file = |bytes: &[u8]| Some(Entry::File(Arc::new(bytes.to_vec())));
        assert!(wait_until(Duration::from_secs(30), || {
            drive.tree().get("src/inner/b.txt").cloned() == file(b"beta")
                && daemon.pending().is_ok_and(|ops| ops.is_empty())
        }));

        let path = |rel: &str| mount.join(rel).to_string_lossy().into_owned();
        let copy = |from: &str, to: &str| {
            daemon.request(&Request::Copy {
                path: path(from),
                new_parent: path(to),
            })
        };
        let uploads = drive.tree().len();
        copy("src/a.txt", "dest").unwrap();
        // A name already taken gets a suffix rather than an error.
        copy("src/a.txt", "dest").unwrap();
        copy("src", "dest").unwrap();
        assert_eq!(std::fs::read(mount.join("dest/a.txt")).unwrap(), b"alpha");
        assert_eq!(
            std::fs::read(mount.join("dest/a (1).txt")).unwrap(),
            b"alpha"
        );
        assert_eq!(
            std::fs::read(mount.join("dest/src/inner/b.txt")).unwrap(),
            b"beta"
        );
        let tree = drive.tree();
        assert_eq!(tree.get("dest/src/a.txt").cloned(), file(b"alpha"));
        assert_eq!(
            tree.len(),
            uploads + 6,
            "{:?}",
            tree.keys().collect::<Vec<_>>()
        );

        // Drive would copy what it has, not the bytes still queued.
        let paused = |paused| Request::SetSyncPaused {
            paused,
            until: None,
        };
        daemon.request(&paused(true)).unwrap();
        std::fs::write(mount.join("src/a.txt"), b"alpha, edited").unwrap();
        match copy("src/a.txt", "dest") {
            Err(e) => assert!(e.to_string().contains("not reached Proton Drive"), "{e}"),
            Ok(answer) => panic!("the copy went ahead: {answer:?}"),
        }
        match copy("src", "dest") {
            Err(e) => assert!(e.to_string().contains("not reached Proton Drive"), "{e}"),
            Ok(answer) => panic!("the folder copy went ahead: {answer:?}"),
        }
        daemon.request(&paused(false)).unwrap();

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_pdfs_rename_after_a_queued_rename_is_not_undone() {
        // `pdfs rename` and `pdfs move` went straight to Drive, and the
        // mount's own rename, still queued, landed after them and put the old
        // name back (B149, the account run's B121 case).
        let drive = FakeDrive::new();
        let dir = scratch("pdfs-rename-after-queued");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();

        let mount = &daemon.mountpoint;
        std::fs::create_dir_all(mount.join("b/inner")).unwrap();
        std::fs::write(mount.join("b/first.txt"), b"moved").unwrap();
        let file = |bytes: &[u8]| Some(Entry::File(Arc::new(bytes.to_vec())));
        assert!(wait_until(Duration::from_secs(30), || {
            drive.tree().get("b/first.txt").cloned() == file(b"moved")
        }));

        let paused = |paused| Request::SetSyncPaused {
            paused,
            until: None,
        };
        daemon.request(&paused(true)).unwrap();
        std::fs::rename(mount.join("b/first.txt"), mount.join("b/back.txt")).unwrap();
        let path = |rel: &str| mount.join(rel).to_string_lossy().into_owned();
        daemon
            .request(&Request::Rename {
                path: path("b/back.txt"),
                new_name: "first.txt".into(),
            })
            .unwrap();
        daemon
            .request(&Request::Move {
                path: path("b/first.txt"),
                new_parent: path("b/inner"),
            })
            .unwrap();
        assert_eq!(
            std::fs::read(mount.join("b/inner/first.txt")).unwrap(),
            b"moved"
        );
        daemon.request(&paused(false)).unwrap();

        assert!(
            wait_until(Duration::from_secs(30), || {
                let tree = drive.tree();
                tree.get("b/inner/first.txt").cloned() == file(b"moved")
                    && daemon.pending().is_ok_and(|ops| ops.is_empty())
            }),
            "{:?}",
            drive.tree().keys().collect::<Vec<_>>()
        );
        let tree = drive.tree();
        assert!(!tree.contains_key("b/back.txt") && !tree.contains_key("b/inner/back.txt"));

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_queued_write_whose_folder_was_trashed_lands_in_the_root() {
        // The conflict copy of a write to a file trashed elsewhere went into
        // the file's folder. With that folder gone too, the upload failed on
        // every retry, every two minutes (B150).
        let drive = FakeDrive::new();
        let dir = scratch("conflict-copy-folder-gone");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();

        let mount = &daemon.mountpoint;
        std::fs::create_dir(mount.join("d")).unwrap();
        std::fs::write(mount.join("d/f.txt"), b"first").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            drive.tree().contains_key("d/f.txt") && daemon.pending().is_ok_and(|ops| ops.is_empty())
        }));

        let paused = |paused| Request::SetSyncPaused {
            paused,
            until: None,
        };
        daemon.request(&paused(true)).unwrap();
        std::fs::write(mount.join("d/f.txt"), b"second").unwrap();
        drive.device().trash("d/f.txt");
        drive.device().trash("d");
        daemon.request(&paused(false)).unwrap();

        let copy = |tree: &BTreeMap<String, Entry>| {
            tree.iter()
                .find(|(path, _)| path.starts_with("f (sync-conflict "))
                .map(|(_, entry)| entry.clone())
        };
        assert!(
            wait_until(Duration::from_secs(30), || {
                copy(&drive.tree()) == Some(Entry::File(Arc::new(b"second".to_vec())))
                    && daemon.pending().is_ok_and(|ops| ops.is_empty())
            }),
            "{:?} {:?}",
            drive.tree().keys().collect::<Vec<_>>(),
            daemon.pending()
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Make 100 folders of 10 empty files each through a mount on `faults`, and
    /// time the syscalls and then the drain until Drive holds all of it.
    fn time_a_thousand_files(faults: Faults) -> (Duration, Duration) {
        let drive = FakeDrive::new();
        let dir = scratch("thousand");
        let daemon = Daemon::start(&dir, drive.client(1, faults)).unwrap();
        let start = Instant::now();
        for folder in 0..100 {
            let folder = daemon.mountpoint.join(format!("d{folder:03}"));
            std::fs::create_dir(&folder).unwrap();
            for file in 0..10 {
                std::fs::File::create(folder.join(format!("f{file}"))).unwrap();
            }
        }
        let syscalls = start.elapsed();
        let start = Instant::now();
        assert!(
            wait_until(Duration::from_secs(1800), || {
                drive.tree().len() == 1100 && daemon.pending().is_ok_and(|ops| ops.is_empty())
            }),
            "the drain did not finish: {} of 1100 on Drive",
            drive.tree().len()
        );
        let drain = start.elapsed();
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
        (syscalls, drain)
    }

    /// The milestone's speed target: a thousand files reach Drive as fast on
    /// Wi-Fi as on a LAN. It only measures for now, and takes minutes, so it
    /// runs when `PDFS_SIM_MEASURE` is set.
    #[test]
    #[ignore = "mounts FUSE: run with `PDFS_SIM_MEASURE=1 cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_thousand_files_drain_as_fast_on_wifi_as_on_lan() {
        if std::env::var_os("PDFS_SIM_MEASURE").is_none() {
            eprintln!("skipped: set PDFS_SIM_MEASURE to measure the drain");
            return;
        }
        let (lan_syscalls, lan_drain) = time_a_thousand_files(Faults::lan());
        let (wifi_syscalls, wifi_drain) = time_a_thousand_files(Faults::wifi());
        eprintln!("lan:  syscalls {lan_syscalls:?}, drain {lan_drain:?}");
        eprintln!("wifi: syscalls {wifi_syscalls:?}, drain {wifi_drain:?}");
    }

    /// Every file of a folder removed while sync was paused was sent to the trash on
    /// its own, and the folder last, empty.
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_folder_removed_while_paused_is_trashed_with_what_is_in_it() {
        let drive = FakeDrive::new();
        let device = drive.device();
        for folder in ["big", "big/deep"] {
            device.mkdir(folder);
        }
        for file in ["big/a", "big/b", "big/deep/c", "stays"] {
            device.write(file, file.as_bytes());
        }
        let big = drive.lookup("big").unwrap();
        let dir = scratch("remove-folder-paused");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let path = daemon.mountpoint.join("big");
        assert!(path.join("deep/c").is_file() && path.join("a").is_file());
        let paused = |paused| Request::SetSyncPaused {
            paused,
            until: None,
        };
        daemon.request(&paused(true)).unwrap();
        std::fs::remove_dir_all(&path).unwrap();
        daemon.request(&paused(false)).unwrap();
        assert!(wait_until(Duration::from_secs(60), || {
            daemon.pending().is_ok_and(|ops| ops.is_empty())
        }));
        assert_eq!(drive.tree().keys().collect::<Vec<_>>(), ["stays"]);
        let trash = tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(daemon.client.enumerate_trash_node_uids())
            .unwrap();
        assert_eq!(trash, [big]);
        assert!(!path.exists());
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `rm -r` of a folder of a thousand files, until the queue is empty: the
    /// number of requests, not the link, decides how long it takes. Measures,
    /// so it runs when `PDFS_SIM_MEASURE` is set.
    #[test]
    #[ignore = "mounts FUSE: run with `PDFS_SIM_MEASURE=1 cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn removing_a_folder_of_a_thousand_files() {
        if std::env::var_os("PDFS_SIM_MEASURE").is_none() {
            eprintln!("skipped: set PDFS_SIM_MEASURE to measure the drain");
            return;
        }
        for (link, faults) in [("lan", Faults::lan()), ("wifi", Faults::wifi())] {
            let drive = FakeDrive::new();
            let dir = scratch("remove-thousand");
            drive.device().mkdir("big");
            for file in 0..1000 {
                drive.device().write(&format!("big/f{file:04}"), b"x");
            }
            let daemon = Daemon::start(&dir, drive.client(1, faults)).unwrap();
            let big = daemon.mountpoint.join("big");
            assert!(wait_until(Duration::from_secs(120), || {
                std::fs::read_dir(&big).is_ok_and(|entries| entries.count() == 1000)
            }));
            let start = Instant::now();
            std::fs::remove_dir_all(&big).unwrap();
            let syscalls = start.elapsed();
            let start = Instant::now();
            assert!(wait_until(Duration::from_secs(1800), || {
                drive.tree().is_empty() && daemon.pending().is_ok_and(|ops| ops.is_empty())
            }));
            eprintln!("{link}: syscalls {syscalls:?}, drain {:?}", start.elapsed());
            assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    /// `copy_file_range` inside the mount is answered from the bytes the daemon
    /// holds, and left to the kernel for bytes it would have to download. Every
    /// source kind has to come out byte for byte: cached, queued, open with
    /// unsaved writes, and on Drive only.
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_copy_inside_the_mount_has_the_source_bytes() {
        use std::os::fd::AsRawFd as _;
        use std::os::unix::fs::FileExt as _;

        fn copy_range(from: &std::fs::File, at: u64, to: &std::fs::File, to_at: u64, len: usize) {
            let (mut at, mut to_at) = (at as i64, to_at as i64);
            let mut left = len;
            while left > 0 {
                // SAFETY: both descriptors are open; the offsets are ours.
                let n = unsafe {
                    libc::copy_file_range(
                        from.as_raw_fd(),
                        &mut at,
                        to.as_raw_fd(),
                        &mut to_at,
                        left,
                        0,
                    )
                };
                assert!(n > 0, "copy_file_range: {}", io::Error::last_os_error());
                left -= n as usize;
            }
        }

        let pattern = |len: usize, seed: u8| -> Vec<u8> {
            (0..len).map(|i| (i % 253) as u8 ^ seed).collect()
        };
        let drive = FakeDrive::new();
        // On Drive before the mount knows it, so nothing of it is cached.
        let remote = pattern(9 << 20, 1);
        drive.device().write("remote.bin", &remote);
        let dir = scratch("copy-range");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mount = &daemon.mountpoint;

        // Downloaded through the kernel's own copy, then served from the cache.
        std::fs::copy(mount.join("remote.bin"), mount.join("remote-1.bin")).unwrap();
        assert!(std::fs::read(mount.join("remote-1.bin")).unwrap() == remote);
        std::fs::copy(mount.join("remote.bin"), mount.join("remote-2.bin")).unwrap();
        assert!(std::fs::read(mount.join("remote-2.bin")).unwrap() == remote);

        // Queued and not on Drive yet: the staged blob is the content.
        let paused = |paused| Request::SetSyncPaused {
            paused,
            until: None,
        };
        daemon.request(&paused(true)).unwrap();
        let queued = pattern(20 << 20, 2);
        std::fs::write(mount.join("queued.bin"), &queued).unwrap();
        std::fs::copy(mount.join("queued.bin"), mount.join("queued-copy.bin")).unwrap();
        assert!(std::fs::read(mount.join("queued-copy.bin")).unwrap() == queued);

        // Open with writes not saved yet: the copy sees them, as a read would.
        let open = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(mount.join("queued.bin"))
            .unwrap();
        open.write_all_at(b"UNSAVED", 100).unwrap();
        let target = std::fs::File::create(mount.join("unsaved-copy.bin")).unwrap();
        copy_range(&open, 96, &target, 0, 16);
        drop(target);
        drop(open);
        let mut expected = queued[96..112].to_vec();
        expected[4..11].copy_from_slice(b"UNSAVED");
        assert_eq!(
            std::fs::read(mount.join("unsaved-copy.bin")).unwrap(),
            expected
        );

        // A range into the middle of a file keeps the bytes around it.
        std::fs::write(mount.join("middle.bin"), b"0123456789").unwrap();
        let source = std::fs::File::open(mount.join("remote.bin")).unwrap();
        let target = std::fs::OpenOptions::new()
            .write(true)
            .open(mount.join("middle.bin"))
            .unwrap();
        copy_range(&source, 5, &target, 3, 4);
        drop(target);
        let mut expected = b"0123456789".to_vec();
        expected[3..7].copy_from_slice(&remote[5..9]);
        assert_eq!(std::fs::read(mount.join("middle.bin")).unwrap(), expected);

        daemon.request(&paused(false)).unwrap();
        let mut edited = queued.clone();
        edited[100..107].copy_from_slice(b"UNSAVED");
        let file = |bytes: &[u8]| Some(Entry::File(Arc::new(bytes.to_vec())));
        assert!(wait_until(Duration::from_secs(120), || {
            let tree = drive.tree();
            daemon.pending().is_ok_and(|ops| ops.is_empty())
                && tree.get("queued.bin").cloned() == file(&edited)
                && tree.get("queued-copy.bin").cloned() == file(&queued)
                && tree.get("remote-2.bin").cloned() == file(&remote)
                && tree.get("middle.bin").cloned() == file(&expected)
        }));
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// How long `cp` inside the mount takes for a file the daemon already
    /// holds, cold and from the page cache. It decides whether the daemon
    /// should answer `copy_file_range` itself rather than leave the kernel to
    /// copy through read and write. Runs when `PDFS_SIM_MEASURE` is set.
    #[test]
    #[ignore = "mounts FUSE: run with `PDFS_SIM_MEASURE=1 cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_copy_inside_the_mount_measures_its_speed() {
        if std::env::var_os("PDFS_SIM_MEASURE").is_none() {
            eprintln!("skipped: set PDFS_SIM_MEASURE to measure the copy");
            return;
        }
        const SIZE: usize = 256 << 20;
        let drive = FakeDrive::new();
        let dir = scratch("copy-speed");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mount = &daemon.mountpoint;
        let bytes: Vec<u8> = (0..SIZE).map(|i| (i % 251) as u8).collect();
        std::fs::write(mount.join("big.bin"), &bytes).unwrap();
        assert!(wait_until(Duration::from_secs(120), || {
            daemon.pending().is_ok_and(|ops| ops.is_empty())
        }));
        for (round, name) in ["copy-1.bin", "copy-2.bin", "copy-3.bin"]
            .into_iter()
            .enumerate()
        {
            let start = Instant::now();
            let status = std::process::Command::new("cp")
                .arg(mount.join("big.bin"))
                .arg(mount.join(name))
                .status()
                .unwrap();
            let took = start.elapsed();
            assert!(status.success());
            let mib_per_s = (SIZE >> 20) as f64 / took.as_secs_f64();
            eprintln!("cp round {round}: {took:?}, {mib_per_s:.0} MiB/s");
            assert!(std::fs::read(mount.join(name)).unwrap() == bytes);
        }
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn half_of_a_wide_folder_unlinked_at_once_leaves_the_other_half() {
        // The acceptance suite's wide directory on Wi-Fi. A create that landed
        // while the folder's listing was on the wire was in neither Drive's
        // answer nor the queue read after it, and a file that was never
        // unlinked dropped out of the listing until the next one (B166).
        let drive = FakeDrive::new();
        let dir = scratch("wide-unlink");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::wifi())).unwrap();
        let root = daemon.mountpoint.join("wide");
        std::fs::create_dir(&root).unwrap();
        let names: Vec<String> = (0..128).map(|i| format!("entry-{i:04}.txt")).collect();
        let in_parallel = |op: &(dyn Fn(&str) + Sync), names: &[String]| {
            std::thread::scope(|scope| {
                for chunk in names.chunks(names.len().div_ceil(8)) {
                    scope.spawn(move || chunk.iter().for_each(|name| op(name)));
                }
            });
        };
        in_parallel(
            &|name| {
                let mut file = std::fs::File::create(root.join(name)).unwrap();
                std::io::Write::write_all(&mut file, name.as_bytes()).unwrap();
                file.sync_all().unwrap();
            },
            &names,
        );
        let listed = |root: &std::path::Path| {
            let mut names: Vec<String> = std::fs::read_dir(root)
                .unwrap()
                .map(|e| e.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        };
        assert_eq!(listed(&root), names);
        in_parallel(
            &|name| std::fs::remove_file(root.join(name)).unwrap(),
            &names[..64],
        );
        assert_eq!(listed(&root), names[64..]);
        let mut settled = None;
        while settled.is_none_or(|at: Instant| at.elapsed() < crate::POLL_INTERVAL * 2) {
            assert_eq!(listed(&root), names[64..]);
            if settled.is_none() && daemon.pending().is_ok_and(|ops| ops.is_empty()) {
                settled = Some(Instant::now());
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_pinned_folder_keeps_every_file_under_it_until_it_is_unpinned() {
        let drive = FakeDrive::new();
        let dir = scratch("pin-folder");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        std::fs::create_dir_all(daemon.mountpoint.join("Docs/sub")).unwrap();
        std::fs::write(daemon.mountpoint.join("Docs/a.txt"), b"alpha").unwrap();
        std::fs::write(daemon.mountpoint.join("Docs/sub/b.txt"), b"beta").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty())
                && drive.lookup("Docs/sub/b.txt").is_some()
        }));
        daemon.request(&Request::PurgeCache).unwrap();
        let entry = |folder: &str, name: &str| match daemon.request(&Request::ListDir {
            path: folder.into(),
        }) {
            Ok(Response::Entries { entries }) => entries.into_iter().find(|e| e.name == name),
            _ => None,
        };
        assert!(entry("Docs", "a.txt").is_some_and(|e| !e.cached && !e.pinned));

        daemon
            .request(&Request::Pin {
                path: "Docs".into(),
            })
            .unwrap();
        assert!(
            wait_until(Duration::from_secs(30), || {
                entry("Docs", "a.txt").is_some_and(|e| e.cached)
                    && entry("Docs/sub", "b.txt").is_some_and(|e| e.cached)
            }),
            "the folder's files were downloaded in the background"
        );
        let a = entry("Docs", "a.txt").unwrap();
        assert!(a.pinned && a.pinned_by_folder);
        assert!(entry("", "Docs").is_some_and(|e| e.pinned && !e.pinned_by_folder));
        // A search says the same of its hits (B472).
        let hit = |name: &str| match daemon.request(&Request::Search {
            query: name.into(),
            limit: 10,
            scope: None,
        }) {
            Ok(Response::SearchResults { hits }) => hits.into_iter().find(|h| h.name == name),
            _ => None,
        };
        assert!(hit("Docs").is_some_and(|h| h.pinned && !h.pinned_by_folder));
        assert!(hit("a.txt").is_some_and(|h| h.pinned && h.pinned_by_folder));
        assert!(hit("b.txt").is_some_and(|h| h.pinned && h.pinned_by_folder));
        assert!(
            daemon
                .request(&Request::Unpin {
                    path: "Docs/a.txt".into(),
                })
                .is_err(),
            "a file kept through its folder cannot be unpinned on its own"
        );

        daemon
            .request(&Request::Unpin {
                path: "Docs".into(),
            })
            .unwrap();
        let a = entry("Docs", "a.txt").unwrap();
        assert!(!a.pinned && !a.pinned_by_folder && !a.cached);

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_folder_pinned_while_a_create_in_it_lands_keeps_that_file() {
        // The pin's download of a file started before the file's landing set
        // its modification time from Drive, and ended after it: the blob was
        // stored under the old time, and the file never read as cached (B208).
        let drive = FakeDrive::new();
        let dir = scratch("pin-folder-landing");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        std::fs::create_dir(daemon.mountpoint.join("Docs")).unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty())
        }));
        let entry = || match daemon.request(&Request::ListDir {
            path: "Docs".into(),
        }) {
            Ok(Response::Entries { entries }) => entries.into_iter().find(|e| e.name == "a.txt"),
            _ => None,
        };

        // Drive stamps the file with the time it landed, a second after it
        // was written, so the landing moves its modification time.
        let paused = |paused| Request::SetSyncPaused {
            paused,
            until: None,
        };
        daemon.request(&paused(true)).unwrap();
        std::fs::write(daemon.mountpoint.join("Docs/a.txt"), b"alpha").unwrap();
        // The file gets its time when its bytes are queued, which can be well
        // after the write returned.
        assert!(wait_until(Duration::from_secs(30), || {
            daemon
                .pending()
                .is_ok_and(|items| items.iter().any(|item| item.exportable))
        }));
        std::thread::sleep(Duration::from_millis(1100));
        let landing = daemon.client.hold_next_landing_of_any();
        daemon.request(&paused(false)).unwrap();
        assert!(wait_until(Duration::from_secs(30), || landing.reached()));
        let real = drive.lookup("Docs/a.txt").unwrap();
        let read_back = daemon.client.hold_next_read(&real);
        drop(landing);
        assert!(wait_until(Duration::from_secs(30), || read_back.reached()));
        let written = entry().unwrap().modified;

        // Without the blob the landing kept, the pin downloads the file.
        daemon.request(&Request::PurgeCache).unwrap();

        let download = daemon.client.hold_next_download(&real);
        take_logged();
        daemon
            .request(&Request::Pin {
                path: "Docs".into(),
            })
            .unwrap();
        assert!(wait_until(Duration::from_secs(30), || download.reached()));
        drop(read_back);
        assert!(wait_until(Duration::from_secs(30), || {
            entry().is_some_and(|e| e.modified != written)
        }));
        drop(download);
        let mut logged = Vec::new();
        assert!(
            wait_until(Duration::from_secs(30), || {
                logged.extend(take_logged());
                logged
                    .iter()
                    .any(|line| line.starts_with("pin folder: done"))
            }),
            "{logged:?}"
        );

        assert!(
            entry().is_some_and(|e| e.cached),
            "the file kept through its folder is available offline: {:?}",
            entry()
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Make `name` available offline while its upload waits, then let the
    /// upload go. The file stays readable and is kept once it lands (B360).
    fn pin_with_an_upload_queued(name: &str, before: Option<&[u8]>, written: &[u8]) {
        let drive = FakeDrive::new();
        let dir = scratch("pin-queued");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let file = daemon.mountpoint.join(name);
        let settled = || {
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
            })
        };
        if let Some(before) = before {
            std::fs::write(&file, before).unwrap();
            assert!(settled());
        }
        let paused = |paused| Request::SetSyncPaused {
            paused,
            until: None,
        };
        daemon.request(&paused(true)).unwrap();
        std::fs::write(&file, written).unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| !items.is_empty())
        }));

        // Nothing but the queued bytes holds the file now.
        daemon.request(&Request::PurgeCache).unwrap();
        // The pin asks Drive for nothing: it has not got these bytes.
        let download = drive
            .lookup(name)
            .map(|uid| daemon.client.hold_next_download(&uid));
        let reply = daemon.request(&Request::Pin { path: name.into() }).unwrap();
        assert!(matches!(reply, Response::Ok { .. }), "{reply:?}");
        assert!(download.is_none_or(|held| !held.reached()));
        assert_eq!(std::fs::read(&file).unwrap(), written, "read while queued");

        daemon.request(&paused(false)).unwrap();
        assert!(settled());
        let entry = || match daemon.request(&Request::ListDir {
            path: String::new(),
        }) {
            Ok(Response::Entries { entries }) => entries.into_iter().find(|e| e.name == name),
            _ => None,
        };
        assert!(
            wait_until(Duration::from_secs(10), || {
                entry().is_some_and(|e| e.pinned && e.cached)
            }),
            "kept offline once the upload landed: {:?}",
            entry()
        );
        assert_eq!(std::fs::read(&file).unwrap(), written, "read once landed");
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_new_file_pinned_before_its_upload_is_kept_offline() {
        pin_with_an_upload_queued("new.txt", None, b"written here");
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn an_edited_file_pinned_before_its_upload_keeps_the_edit() {
        pin_with_an_upload_queued("edited.txt", Some(b"old bytes"), b"new bytes");
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_change_made_before_the_feed_was_first_read_is_seen() {
        // The first cursor is where the feed stands when it is asked. A folder
        // listed before that kept its listing, and no event named what changed
        // in between (B362).
        let drive = FakeDrive::new();
        let dir = scratch("feed-first-read");
        drive.device().mkdir("docs");
        let client = drive.client(1, Faults::lan());
        let seed = client.hold_next_event_poll();
        let daemon = Daemon::start(&dir, client).unwrap();
        assert!(wait_until(Duration::from_secs(30), || seed.reached()));
        let docs = daemon.mountpoint.join("docs");
        assert_eq!(std::fs::read_dir(&docs).unwrap().count(), 0);
        drive.device().write("docs/new.txt", b"new");
        std::thread::sleep(Duration::from_millis(500));
        drop(seed);
        assert!(
            wait_until(Duration::from_secs(20), || {
                std::fs::read_dir(&docs).unwrap().count() == 1
            }),
            "the folder still lists as it did before the feed was read"
        );
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_change_from_another_device_survives_a_stop_while_a_later_one_is_applied() {
        // Each event was stored as applied at once, but the listings a batch
        // changes are dropped at its end. A stop in between left the first
        // folder listed as before, and no later event named it (B361).
        let drive = FakeDrive::new();
        let dir = scratch("event-batch-cut");
        drive.device().mkdir("first");
        drive.device().mkdir("second");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let names = |daemon: &Daemon, folder: &str| -> Vec<String> {
            std::fs::read_dir(daemon.mountpoint.join(folder))
                .map(|items| {
                    items
                        .map(|item| item.unwrap().file_name().into_string().unwrap())
                        .collect()
                })
                .unwrap_or_default()
        };
        // The feed is followed and both folders are listed before the change.
        for folder in ["first", "second"] {
            assert!(names(&daemon, folder).is_empty());
            drive
                .device()
                .write(&format!("{folder}/before.txt"), b"before");
        }
        for folder in ["first", "second"] {
            assert!(wait_until(Duration::from_secs(30), || {
                names(&daemon, folder) == ["before.txt"]
            }));
        }
        std::thread::sleep(Duration::from_secs(2));

        daemon.client.set_online(false);
        drive.device().write("first/new.txt", b"first");
        let second = drive.device().write("second/new.txt", b"second");
        let held = daemon.client.hold_next_event_of(&second);
        daemon.client.set_online(true);
        assert!(wait_until(Duration::from_secs(60), || held.reached()));
        let daemon = daemon.restart().unwrap();
        drop(held);

        for folder in ["second", "first"] {
            assert!(
                wait_until(Duration::from_secs(20), || {
                    names(&daemon, folder).iter().any(|name| name == "new.txt")
                }),
                "{folder} shows the file made on another device: {:?}",
                names(&daemon, folder)
            );
        }
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_change_whose_listing_could_not_be_dropped_on_disk_is_seen_after_a_restart() {
        // A failed write was only logged, and the cursor stored all the same:
        // the folder was still listed in the database, and no event named it
        // again (B57).
        let drive = FakeDrive::new();
        let dir = scratch("event-write-fails");
        drive.device().mkdir("docs");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let names = |daemon: &Daemon| -> Vec<String> {
            std::fs::read_dir(daemon.mountpoint.join("docs"))
                .map(|items| {
                    items
                        .map(|item| item.unwrap().file_name().into_string().unwrap())
                        .collect()
                })
                .unwrap_or_default()
        };
        assert!(names(&daemon).is_empty());
        drive.device().write("docs/before.txt", b"before");
        assert!(wait_until(Duration::from_secs(30), || {
            names(&daemon) == ["before.txt"]
        }));
        std::thread::sleep(Duration::from_secs(2));

        let db = rusqlite::Connection::open(dir.join("pdfs.db")).unwrap();
        db.busy_timeout(Duration::from_secs(10)).unwrap();
        let cursor = || -> String {
            db.query_row(
                "SELECT value FROM sync_state WHERE key = 'event_cursor'",
                [],
                |row| row.get(0),
            )
            .unwrap()
        };
        let before = cursor();
        db.execute_batch(
            "CREATE TRIGGER listings_fail BEFORE UPDATE OF listed ON nodes WHEN NEW.listed = 0
             BEGIN SELECT RAISE(ABORT, 'simulated full disk'); END;",
        )
        .unwrap();
        // Nothing here lists the folder again, so only the event tells of it.
        // The feed is read as soon as the link is back.
        daemon.client.set_online(false);
        std::thread::sleep(Duration::from_secs(1));
        drive.device().write("docs/new.txt", b"new");
        daemon.client.set_online(true);
        std::thread::sleep(Duration::from_secs(15));
        assert_eq!(cursor(), before, "the change is offered again");

        // The disk has room again, and the next change moves the cursor.
        db.execute_batch("DROP TRIGGER listings_fail").unwrap();
        drive.device().write("other.txt", b"other");
        assert!(wait_until(Duration::from_secs(30), || cursor() != before));
        drop(db);
        let daemon = daemon.restart().unwrap();
        assert!(
            wait_until(Duration::from_secs(20), || names(&daemon)
                .iter()
                .any(|name| name == "new.txt")),
            "{:?}",
            names(&daemon)
        );
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run explicitly on an isolated fake Drive"]
    fn attaching_my_files_preserves_local_files_and_syncs_both_ways() {
        use std::os::unix::fs::MetadataExt;
        let drive = FakeDrive::new();
        let dir = scratch("attach-my-files");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        std::fs::create_dir(daemon.mountpoint.join("Work")).unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty()) && drive.lookup("Work").is_some()
        }));
        drive.device().write("Work/cloud.txt", b"from cloud");
        drive.device().write("Work/common.txt", b"remote version");
        drive.device().write("Work/identical.txt", b"same bytes");
        let local = dir.join("local");
        std::fs::create_dir(&local).unwrap();
        std::fs::write(local.join("local.txt"), b"only on this computer").unwrap();
        std::fs::write(local.join("common.txt"), b"local  version").unwrap();
        std::fs::write(local.join("identical.txt"), b"same bytes").unwrap();
        daemon
            .request(&Request::AttachSyncFolder {
                local_path: local.to_str().unwrap().into(),
                remote_path: "Work".into(),
            })
            .unwrap();
        let folder = match daemon.request(&Request::ListSyncFolders).unwrap() {
            Response::SyncFolders { items } => {
                items
                    .into_iter()
                    .find(|f| f.local_path == local.to_str().unwrap())
                    .unwrap()
                    .id
            }
            other => panic!("unexpected reply: {other:?}"),
        };
        assert!(wait_until(Duration::from_secs(30), || {
            drive.lookup("Work/local.txt").is_some()
                && std::fs::read(local.join("cloud.txt")).is_ok_and(|b| b == b"from cloud")
                && std::fs::read(local.join("common.txt")).is_ok_and(|b| b == b"remote version")
                && !conflict_copies(&local, "common").is_empty()
        }));
        assert_ne!(
            std::fs::metadata(&local).unwrap().dev(),
            std::fs::metadata(&daemon.mountpoint).unwrap().dev()
        );
        assert!(
            conflict_copies(&local, "common")
                .iter()
                .any(|p| std::fs::read(p).is_ok_and(|b| b == b"local  version"))
        );
        assert!(
            daemon
                .request(&Request::AttachSyncFolder {
                    local_path: local.to_str().unwrap().into(),
                    remote_path: "Work".into()
                })
                .is_err()
        );
        let duplicate = dir.join("duplicate");
        std::fs::create_dir(&duplicate).unwrap();
        assert!(
            daemon
                .request(&Request::AttachSyncFolder {
                    local_path: duplicate.to_str().unwrap().into(),
                    remote_path: "Work".into()
                })
                .is_err()
        );
        assert!(
            daemon
                .request(&Request::AttachSyncFolder {
                    local_path: duplicate.to_str().unwrap().into(),
                    remote_path: "../Work".into()
                })
                .is_err()
        );
        // Parent/child mappings, the account root and files cannot be attached.
        std::fs::create_dir(daemon.mountpoint.join("Work/Sub")).unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty())
                && drive.lookup("Work/Sub").is_some()
        }));
        for remote in ["Work/Sub", ".", "Work/cloud.txt"] {
            assert!(
                daemon
                    .request(&Request::AttachSyncFolder {
                        local_path: duplicate.to_str().unwrap().into(),
                        remote_path: remote.into(),
                    })
                    .is_err()
            );
        }
        // Local overlap and symlink aliases into the actual cloud mount are refused.
        let alias = dir.join("cloud-alias");
        std::os::unix::fs::symlink(daemon.mountpoint.join("Work"), &alias).unwrap();
        std::fs::create_dir_all(local.join("Sub")).unwrap();
        for path in [
            local.join("Sub"),
            dir.clone(),
            daemon.mountpoint.join("Work"),
            alias,
        ] {
            let error = daemon
                .request(&Request::AttachSyncFolder {
                    local_path: path.to_string_lossy().into_owned(),
                    remote_path: "Work/Sub".into(),
                })
                .unwrap_err()
                .to_string();
            assert!(error.contains("overlaps"), "{error}");
        }
        assert!(conflict_copies(&local, "identical").is_empty());
        assert_eq!(
            std::fs::read(local.join("identical.txt")).unwrap(),
            b"same bytes"
        );
        // Simultaneous requests cannot register two local trees for one cloud root.
        std::fs::create_dir(daemon.mountpoint.join("Other")).unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty()) && drive.lookup("Other").is_some()
        }));
        let candidate_a = dir.join("candidate-a");
        let candidate_b = dir.join("candidate-b");
        std::fs::create_dir(&candidate_a).unwrap();
        std::fs::create_dir(&candidate_b).unwrap();
        let outcomes = std::thread::scope(|scope| {
            let a = scope.spawn(|| {
                daemon
                    .request(&Request::AttachSyncFolder {
                        local_path: candidate_a.to_str().unwrap().into(),
                        remote_path: "Other".into(),
                    })
                    .map_err(|e| e.to_string())
            });
            let b = scope.spawn(|| {
                daemon
                    .request(&Request::AttachSyncFolder {
                        local_path: candidate_b.to_str().unwrap().into(),
                        remote_path: "Other".into(),
                    })
                    .map_err(|e| e.to_string())
            });
            [a.join().unwrap(), b.join().unwrap()]
        });
        assert_eq!(
            outcomes.iter().filter(|result| result.is_ok()).count(),
            1,
            "exactly one mapping may own a remote root: {outcomes:?}"
        );
        drive
            .device()
            .write("Work/cloud.txt", b"new cloud revision");
        daemon
            .request(&Request::SyncNow { id: Some(folder) })
            .unwrap();
        assert!(wait_until(Duration::from_secs(30), || std::fs::read(
            local.join("cloud.txt")
        )
        .is_ok_and(|b| b == b"new cloud revision")));
        std::fs::write(local.join("local.txt"), b"new local revision").unwrap();
        daemon
            .request(&Request::SyncNow { id: Some(folder) })
            .unwrap();
        assert!(wait_until(Duration::from_secs(30), || drive
            .tree()
            .get("Work/local.txt")
            == Some(&Entry::File(Arc::new(b"new local revision".to_vec())))));
        assert!(wait_until(Duration::from_secs(30), || listed_folder(
            &daemon, folder
        )
        .is_some_and(|f| f.state == "idle")));
        daemon
            .request(&Request::SetSyncFolderPaused {
                id: folder,
                paused: true,
            })
            .unwrap();
        let before = drive.tree();
        for entry in std::fs::read_dir(&local).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                std::fs::remove_dir_all(path).unwrap();
            } else {
                std::fs::remove_file(path).unwrap();
            }
        }
        daemon
            .request(&Request::SetSyncFolderPaused {
                id: folder,
                paused: false,
            })
            .unwrap();
        daemon
            .request(&Request::SyncNow { id: Some(folder) })
            .unwrap();
        assert!(wait_until(Duration::from_secs(30), || listed_folder(
            &daemon, folder
        )
        .is_some_and(|f| f.state == "error")));
        assert_eq!(
            drive.tree(),
            before,
            "the wipe guard must preserve the remote tree"
        );
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let db = Db::open(&dir.join("pdfs.db")).unwrap();
        assert_eq!(
            db.sync_folder_get(folder).unwrap().unwrap().remote_share_id,
            "my-files-share"
        );
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// B270: a disk that is half there does not empty half of Drive. A folder
    /// with most of the files that is renamed, here or on Drive, is no loss.
    #[test]
    #[ignore = "mounts FUSE: run explicitly on an isolated fake Drive"]
    fn half_a_folder_gone_waits_for_the_user_and_a_renamed_one_does_not() {
        let drive = FakeDrive::new();
        let dir = scratch("half-delete");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let local = dir.join("mirror");
        let folder = attached_my_files(&daemon, &drive, &local);
        for (sub, files) in [("big", 24), ("small", 10)] {
            std::fs::create_dir(local.join(sub)).unwrap();
            for i in 0..files {
                std::fs::write(local.join(format!("{sub}/{i}.txt")), format!("text {i}")).unwrap();
            }
        }
        let on_drive = |sub: &str| {
            (0..24)
                .filter(|i| drive.lookup(&format!("Work/{sub}/{i}.txt")).is_some())
                .count()
        };
        let here = |sub: &str| std::fs::read_dir(local.join(sub)).map_or(0, |d| d.count());
        let held = || listed_folder(&daemon, folder).and_then(|f| f.held_deletions);
        let sync = || {
            daemon
                .request(&Request::SyncNow { id: Some(folder) })
                .unwrap();
        };
        let idle = || listed_folder(&daemon, folder).is_some_and(|f| f.state == "idle");
        let wait = Duration::from_secs(30);
        assert!(wait_until(wait, || on_drive("big") == 24
            && on_drive("small") == 10
            && idle()));

        std::fs::rename(local.join("big"), local.join("renamed")).unwrap();
        sync();
        let moved = || on_drive("renamed") == 24 && on_drive("big") == 0;
        assert!(wait_until(wait, moved), "held: {:?}", held());
        assert!(wait_until(wait, idle));

        // More than half goes at once, and not with a rename: 25 of 36 paths,
        // less than nine in ten.
        std::fs::remove_dir_all(local.join("renamed")).unwrap();
        sync();
        assert!(wait_until(wait, || held().is_some()));
        assert_eq!(on_drive("renamed"), 24);
        let shown = held().unwrap();
        assert_eq!((shown.on_drive, shown.here), (25, 0));
        daemon
            .request(&Request::ConfirmSyncDeletions { id: folder, shown })
            .unwrap();
        assert!(wait_until(wait, || on_drive("renamed") == 0));
        assert_eq!((on_drive("small"), here("small")), (10, 10));
    }

    /// A folder emptied on purpose stops at the wipe guard, and the user's
    /// word makes the deletion, on either side. Only for what was shown.
    #[test]
    #[ignore = "mounts FUSE: run explicitly on an isolated fake Drive"]
    fn a_large_deletion_waits_for_the_user_and_then_goes_through() {
        let drive = FakeDrive::new();
        let dir = scratch("confirm-delete");
        let mut daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let local = dir.join("mirror");
        let folder = attached_my_files(&daemon, &drive, &local);
        let fill = |from: usize| {
            for i in from..from + 30 {
                std::fs::write(local.join(format!("{i}.txt")), format!("text {i}")).unwrap();
            }
        };
        fill(0);
        let on_drive = || {
            (0..60)
                .filter(|i| drive.lookup(&format!("Work/{i}.txt")).is_some())
                .count()
        };
        let files_here = || std::fs::read_dir(&local).unwrap().count();
        let held = |daemon: &Daemon| listed_folder(daemon, folder).and_then(|f| f.held_deletions);
        let sync = |daemon: &Daemon| {
            daemon
                .request(&Request::SyncNow { id: Some(folder) })
                .unwrap();
        };
        let wait = Duration::from_secs(30);
        assert!(wait_until(wait, || on_drive() == 30));
        assert!(wait_until(wait, || listed_folder(&daemon, folder)
            .is_some_and(|f| f.state == "idle")));

        // All but one gone here: stopped, and told apart from other errors.
        for i in 1..30 {
            std::fs::remove_file(local.join(format!("{i}.txt"))).unwrap();
        }
        sync(&daemon);
        assert!(wait_until(wait, || held(&daemon).is_some()));
        let shown = held(&daemon).unwrap();
        assert_eq!((shown.on_drive, shown.here), (29, 0));
        assert_eq!(on_drive(), 30);

        // The word is for what was shown, and is asked for again after a
        // restart.
        let wrong = control::HeldDeletions {
            on_drive: 28,
            here: 0,
        };
        assert!(
            daemon
                .request(&Request::ConfirmSyncDeletions {
                    id: folder,
                    shown: wrong,
                })
                .is_err()
        );
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        sync(&daemon);
        assert!(wait_until(wait, || held(&daemon) == Some(shown)));
        assert_eq!(on_drive(), 30);

        daemon
            .request(&Request::ConfirmSyncDeletions { id: folder, shown })
            .unwrap();
        assert!(wait_until(wait, || on_drive() == 1), "{}", on_drive());
        assert!(wait_until(wait, || listed_folder(&daemon, folder)
            .is_some_and(|f| f.state == "idle")));
        assert_eq!(held(&daemon), None);

        // The same from the other side, within the same day.
        fill(30);
        sync(&daemon);
        assert!(wait_until(wait, || on_drive() == 31));
        assert!(wait_until(wait, || listed_folder(&daemon, folder)
            .is_some_and(|f| f.state == "idle")));
        for i in 30..60 {
            drive.device().trash(&format!("Work/{i}.txt"));
        }
        sync(&daemon);
        assert!(wait_until(wait, || held(&daemon).is_some_and(|h| (
            h.on_drive, h.here
        ) == (
            0, 30
        ))));
        assert_eq!(files_here(), 31);
        let shown = held(&daemon).unwrap();
        daemon
            .request(&Request::ConfirmSyncDeletions { id: folder, shown })
            .unwrap();
        assert!(wait_until(wait, || files_here() == 1), "{}", files_here());
        assert!(wait_until(wait, || listed_folder(&daemon, folder)
            .is_some_and(|f| f.state == "idle")));

        // What was confirmed counts for no later pass: one more file deleted
        // the same day goes through.
        std::fs::write(local.join("30.txt"), "again").unwrap();
        sync(&daemon);
        assert!(wait_until(wait, || on_drive() == 2));
        std::fs::remove_file(local.join("30.txt")).unwrap();
        sync(&daemon);
        assert!(wait_until(wait, || on_drive() == 1));
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run explicitly on an isolated fake Drive"]
    fn a_synced_folder_trashed_on_drive_does_not_block_attaching_another() {
        let drive = FakeDrive::new();
        let dir = scratch("attach-past-trash");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        for folder in ["Gone", "Next", "Parent", "Parent/Old"] {
            std::fs::create_dir(daemon.mountpoint.join(folder)).unwrap();
        }
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty())
                && drive.lookup("Parent/Old").is_some()
                && drive.lookup("Next").is_some()
        }));
        let attach = |local: &str, remote: &str| {
            let path = dir.join(local);
            std::fs::create_dir_all(&path).unwrap();
            daemon.request(&Request::AttachSyncFolder {
                local_path: path.to_str().unwrap().into(),
                remote_path: remote.into(),
            })
        };
        attach("gone", "Gone").unwrap();
        attach("old", "Parent/Old").unwrap();
        drive.device().trash("Gone");
        drive.device().trash("Parent/Old");
        // Reads lag the server: wait until this client sees both in the trash.
        assert!(wait_until(Duration::from_secs(60), || {
            !daemon.mountpoint.join("Gone").exists()
                && !daemon.mountpoint.join("Parent/Old").exists()
        }));

        // B299: the first synced folder in the trash failed every later attach
        // with "remote sync folder is in the trash".
        attach("next", "Next").expect("a trashed synced folder blocked an unrelated attach");
        // Its place on Drive still counts: the folder above it overlaps it.
        assert!(
            attach("parent", "Parent").is_err(),
            "attached a folder above a synced folder in the trash"
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn attached_my_files(daemon: &Daemon, drive: &FakeDrive, local: &Path) -> i64 {
        std::fs::create_dir(daemon.mountpoint.join("Work")).unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.drained() && drive.lookup("Work").is_some()
        }));
        std::fs::create_dir(local).unwrap();
        daemon
            .request(&Request::AttachSyncFolder {
                local_path: local.to_string_lossy().into_owned(),
                remote_path: "Work".into(),
            })
            .unwrap();
        match daemon.request(&Request::ListSyncFolders).unwrap() {
            Response::SyncFolders { items } => {
                items
                    .into_iter()
                    .find(|f| f.local_path == local.to_string_lossy())
                    .unwrap()
                    .id
            }
            other => panic!("unexpected reply: {other:?}"),
        }
    }

    /// The activity feed speaks of names Windows cannot hold only when the
    /// account has a Windows computer, and once for the same names.
    #[test]
    #[ignore = "mounts FUSE: run explicitly on an isolated fake Drive"]
    fn names_windows_cannot_hold_are_listed_and_reported_for_a_windows_computer() {
        use crate::drive::DriveApi;
        use control::WindowsNameProblem::{Character, SameButForCase};
        let drive = FakeDrive::new();
        let dir = scratch("windows-names");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let local = dir.join("local");
        let id = attached_my_files(&daemon, &drive, &local);
        std::fs::create_dir(local.join("sub")).unwrap();
        for name in ["fine.txt", "a: b.txt", "sub/Notes", "sub/notes"] {
            std::fs::write(local.join(name), name).unwrap();
        }
        daemon.request(&Request::SyncNow { id: Some(id) }).unwrap();
        let listed = || match daemon.request(&Request::ListWindowsNames { id: Some(id) }) {
            Ok(Response::WindowsNames { items, total }) => {
                assert_eq!(items.len() as u64, total);
                items
            }
            other => panic!("unexpected answer {other:?}"),
        };
        assert!(wait_until(Duration::from_secs(30), || listed().len() == 3));
        let named = |name: &str, problem| control::WindowsName {
            path: local.join(name).to_string_lossy().into_owned(),
            problem,
        };
        assert_eq!(
            listed(),
            [
                named("a: b.txt", Character),
                named("sub/Notes", SameButForCase),
                named("sub/notes", SameButForCase),
            ]
        );

        let reports = || match daemon.request(&Request::ListActivity { limit: 100 }) {
            Ok(Response::Activity { items }) => items
                .iter()
                .filter(|entry| entry.target.contains("Windows"))
                .count(),
            other => panic!("unexpected answer {other:?}"),
        };
        computers(&daemon);
        assert_eq!(reports(), 0);
        daemon
            .rt
            .as_ref()
            .unwrap()
            .block_on(
                daemon
                    .client
                    .create_device("office", proton_drive_rs::DeviceType::Windows),
            )
            .unwrap();
        computers(&daemon);
        computers(&daemon);
        assert_eq!(reports(), 1);
    }

    #[test]
    #[ignore = "mounts FUSE: run explicitly on an isolated fake Drive"]
    fn attached_my_files_views_preserve_concurrent_edits() {
        let drive = FakeDrive::new();
        let dir = scratch("attach-views");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let local = dir.join("local");
        let id = attached_my_files(&daemon, &drive, &local);
        let mounted = daemon.mountpoint.join("Work");
        // Prime the mount listing before a mirror upload, to catch stale listings.
        assert_eq!(std::fs::read_dir(&mounted).unwrap().count(), 0);
        std::fs::write(local.join("mirror.txt"), b"mirror bytes").unwrap();
        daemon.request(&Request::SyncNow { id: Some(id) }).unwrap();
        assert!(
            wait_until(Duration::from_secs(30), || {
                std::fs::read_dir(&mounted)
                    .unwrap()
                    .any(|e| e.unwrap().file_name() == "mirror.txt")
                    && std::fs::read(mounted.join("mirror.txt")).is_ok_and(|b| b == b"mirror bytes")
            }),
            "mirror upload must reach the mounted view without a restart"
        );
        std::fs::write(mounted.join("mount.txt"), b"mounted bytes").unwrap();
        assert!(wait_until(Duration::from_secs(30), || daemon.drained()));
        daemon.request(&Request::SyncNow { id: Some(id) }).unwrap();
        assert!(
            wait_until(Duration::from_secs(30), || {
                std::fs::read(local.join("mount.txt")).is_ok_and(|b| b == b"mounted bytes")
                    && listed_folder(&daemon, id).is_some_and(|f| f.state == "idle")
            }),
            "mounted writes must reach the mirror"
        );

        daemon
            .request(&Request::SetSyncFolderPaused { id, paused: true })
            .unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            listed_folder(&daemon, id).is_some_and(|f| f.state != "syncing")
        }));
        std::fs::write(mounted.join("mount.txt"), b"mount changed").unwrap();
        // On Drive, not only out of the queue: the close queues the write a
        // moment after `write` returns, and an empty queue is seen before that.
        assert!(wait_until(Duration::from_secs(30), || {
            drive.tree().get("Work/mount.txt")
                == Some(&Entry::File(Arc::new(b"mount changed".to_vec())))
                && daemon.drained()
        }));
        std::fs::write(local.join("mount.txt"), b"local changed").unwrap();
        daemon
            .request(&Request::SetSyncFolderPaused { id, paused: false })
            .unwrap();
        daemon.request(&Request::SyncNow { id: Some(id) }).unwrap();
        assert!(
            wait_until(Duration::from_secs(30), || {
                std::fs::read(local.join("mount.txt")).is_ok_and(|b| b == b"mount changed")
                    && conflict_copies(&local, "mount")
                        .iter()
                        .any(|p| std::fs::read(p).is_ok_and(|b| b == b"local changed"))
                    && drive.tree().iter().any(|(path, entry)| {
                        path.starts_with("Work/mount (sync-conflict")
                            && entry == &Entry::File(Arc::new(b"local changed".to_vec()))
                    })
            }),
            "both edits must survive the next pass"
        );

        let error = daemon
            .request(&Request::SetSyncFolderMode {
                id,
                mode: "ondemand".into(),
            })
            .unwrap_err()
            .to_string();
        assert!(error.contains("only support mirror"), "{error}");
        let error = daemon
            .request(&Request::RemoveSyncFolder {
                id,
                delete_remote: true,
            })
            .unwrap_err()
            .to_string();
        assert!(error.contains("cannot be deleted"), "{error}");
        let folder = listed_folder(&daemon, id).unwrap();
        assert_eq!(folder.kind, "attached");
        assert_eq!(folder.mode, "mirror");
        assert!(folder.pending_mode.is_none());
        // Restore must not reclassify a My files root as a device backup,
        // which would make the device-only destructive operations available.
        // Registered first: a computer without a backup is refused before its
        // folders are compared.
        daemon.request(&Request::RegisterDevice).unwrap();
        let restore_path = dir.join("forged-device-restore");
        let error = daemon
            .request(&Request::RestoreSyncFolders {
                items: vec![control::RestoreItem {
                    remote_uid: folder.remote_uid.clone(),
                    local_path: restore_path.to_string_lossy().into_owned(),
                    mode: "ondemand".into(),
                }],
            })
            .unwrap_err()
            .to_string();
        assert!(error.contains("not a folder under this device"), "{error}");
        assert!(!restore_path.exists());
        match daemon.request(&Request::ListLocations).unwrap() {
            Response::Locations { items } => assert!(items.iter().any(|m| {
                matches!(m.kind, pdfs_core::mounts::MountKind::Attached { sync_folder_id } if sync_folder_id == id)
            })),
            other => panic!("unexpected reply: {other:?}"),
        }
        daemon
            .request(&Request::RemoveSyncFolder {
                id,
                delete_remote: false,
            })
            .unwrap();
        assert!(listed_folder(&daemon, id).is_none());
        assert!(drive.lookup("Work/mount.txt").is_some());
        assert_eq!(
            std::fs::read(local.join("mount.txt")).unwrap(),
            b"mount changed"
        );
        daemon.stop().unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run explicitly on an isolated fake Drive"]
    fn attached_my_files_trashed_root_keeps_local_files() {
        attached_root_loss_keeps_local_files(false);
    }

    /// Register `name` as a computer of the account, from elsewhere.
    fn other_computer(daemon: &Daemon, name: &str) -> String {
        use crate::drive::DriveApi;
        let linux = proton_drive_rs::DeviceType::Linux;
        let rt = daemon.rt.as_ref().unwrap();
        let device = rt
            .block_on(daemon.client.create_device(name, linux))
            .unwrap();
        device.uid.to_string()
    }

    fn computers(daemon: &Daemon) -> Vec<control::DeviceInfo> {
        match daemon.request(&Request::ListDevices) {
            Ok(Response::Devices { items }) => items,
            other => panic!("unexpected answer {other:?}"),
        }
    }

    /// What the daemon says when it cannot tell which computer this is.
    fn asked_which_computer(daemon: &Daemon, request: &Request) -> String {
        match control::send(&daemon.socket, request).unwrap() {
            Response::Error {
                message,
                kind: control::ErrorKind::ChooseDevice,
            } => message,
            other => panic!("unexpected answer {other:?}"),
        }
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_restore_that_left_a_folder_out_says_so() {
        // The answer was "restoring folders" before any work was done, so one
        // that attached nothing looked like one still downloading (B269).
        let drive = FakeDrive::new();
        let dir = scratch("restore-says-what-it-did");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let id = sync_folder(&daemon, &dir.join("docs"), "mirror");
        let folder = listed_folder(&daemon, id).unwrap();
        let again = dir.join("docs again");
        let restore = Request::RestoreSyncFolders {
            items: vec![control::RestoreItem {
                remote_uid: folder.remote_uid,
                local_path: again.to_string_lossy().into_owned(),
                mode: "mirror".into(),
            }],
        };
        let error = daemon.request(&restore).unwrap_err().to_string();
        assert!(
            error.contains("restored no folders") && error.contains("already synced"),
            "{error}"
        );
        assert!(!again.exists());

        daemon
            .request(&Request::RemoveSyncFolder {
                id,
                delete_remote: false,
            })
            .unwrap();
        match daemon.request(&restore) {
            Ok(Response::Ok { message }) => assert_eq!(message, "restored 1 folder(s)"),
            other => panic!("unexpected answer {other:?}"),
        }
        assert!(again.exists());
        daemon.stop().unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn asking_what_can_be_restored_registers_no_computer() {
        let drive = FakeDrive::new();
        let dir = scratch("restore-registers-nothing");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();

        let listed = daemon.request(&Request::ListRestorableFolders).unwrap();
        assert!(
            matches!(&listed, Response::RestorableFolders { items } if items.is_empty()),
            "{listed:?}"
        );
        assert!(computers(&daemon).is_empty());

        let old = other_computer(&daemon, "the old name");
        let asked = asked_which_computer(&daemon, &Request::ListRestorableFolders);
        assert!(
            asked.contains("the old name") && asked.contains(&old),
            "{asked}"
        );
        assert_eq!(computers(&daemon).len(), 1);

        // Backing up a folder is what makes this a computer of the account.
        sync_folder(&daemon, &dir.join("docs"), "mirror");
        assert_eq!(computers(&daemon).len(), 2);
        daemon.stop().unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn two_computers_with_this_hostname_are_not_guessed_between() {
        let drive = FakeDrive::new();
        let dir = scratch("same-hostname-twice");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let hostname = crate::this_hostname();
        let both = [
            other_computer(&daemon, &hostname),
            other_computer(&daemon, &hostname),
        ];
        let local = dir.join("docs");
        std::fs::create_dir(&local).unwrap();
        let add = Request::AddSyncFolder {
            local_path: local.canonicalize().unwrap().display().to_string(),
        };

        for request in [&Request::ListRestorableFolders, &add] {
            let asked = asked_which_computer(&daemon, request);
            assert!(both.iter().all(|uid| asked.contains(uid)), "{asked}");
        }
        assert!(computers(&daemon).iter().all(|d| !d.this_device));

        // Neither of them: this is a third one, and nothing is asked again.
        daemon.request(&Request::RegisterDevice).unwrap();
        daemon.request(&add).unwrap();
        daemon.request(&Request::ListRestorableFolders).unwrap();
        let computers = computers(&daemon);
        assert_eq!(computers.len(), 3);
        let this = computers.iter().find(|d| d.this_device).unwrap();
        assert!(!both.contains(&this.uid));
        daemon.stop().unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run explicitly on an isolated fake Drive"]
    fn attached_my_files_root_moved_outside_my_files_keeps_local_files() {
        attached_root_loss_keeps_local_files(true);
    }

    fn attached_root_loss_keeps_local_files(move_outside: bool) {
        let drive = FakeDrive::new();
        let dir = scratch("attach-root-gone");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let local = dir.join("local");
        let id = attached_my_files(&daemon, &drive, &local);
        std::fs::write(local.join("keep.txt"), b"keep my bytes").unwrap();
        daemon.request(&Request::SyncNow { id: Some(id) }).unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            drive.lookup("Work/keep.txt").is_some()
                && listed_folder(&daemon, id).is_some_and(|f| f.state == "idle")
        }));
        daemon
            .request(&Request::SetSyncFolderPaused { id, paused: true })
            .unwrap();
        if move_outside {
            use crate::drive::DriveApi;
            let rt = daemon.rt.as_ref().unwrap();
            let device = rt
                .block_on(
                    daemon
                        .client
                        .create_device("other computer", proton_drive_rs::DeviceType::Linux),
                )
                .unwrap();
            let root = drive.lookup("Work").unwrap();
            rt.block_on(daemon.client.move_node(&root, &device.root_folder_uid))
                .unwrap();
        } else {
            drive.device().trash("Work");
        }
        daemon
            .request(&Request::SetSyncFolderPaused { id, paused: false })
            .unwrap();
        daemon.request(&Request::SyncNow { id: Some(id) }).unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            listed_folder(&daemon, id).is_some_and(|f| f.state == "error")
        }));
        assert_eq!(
            std::fs::read(local.join("keep.txt")).unwrap(),
            b"keep my bytes"
        );
        assert_eq!(std::fs::read_dir(&local).unwrap().count(), 1);
        let daemon = daemon.restart().unwrap();
        daemon.request(&Request::SyncNow { id: Some(id) }).unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            listed_folder(&daemon, id).is_some_and(|f| f.state == "error")
        }));
        assert_eq!(
            std::fs::read(local.join("keep.txt")).unwrap(),
            b"keep my bytes"
        );
        daemon.stop().unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Register `local` as a synced folder in `mode` and wait until the daemon
    /// lists it that way, returning its id.
    fn sync_folder(daemon: &Daemon, local: &Path, mode: &str) -> i64 {
        std::fs::create_dir_all(local).unwrap();
        let path = local.canonicalize().unwrap().to_string_lossy().into_owned();
        daemon
            .request(&Request::AddSyncFolder {
                local_path: path.clone(),
            })
            .unwrap();
        let listed = |mode: &str| match daemon.request(&Request::ListSyncFolders) {
            Ok(Response::SyncFolders { items }) => items
                .into_iter()
                .find(|f| {
                    f.local_path == path
                        && f.mode == mode
                        && f.pending_mode.is_none()
                        && f.last_sync > 0
                })
                .map(|f| f.id),
            _ => None,
        };
        assert!(
            wait_until(Duration::from_secs(30), || listed("mirror").is_some()),
            "{} was registered: {:?}",
            local.display(),
            daemon.request(&Request::ListSyncFolders)
        );
        let id = listed("mirror").unwrap();
        // Reads lag behind creates, so the remote folder the first pass made
        // is not readable at once; switching modes reads it.
        std::thread::sleep(Duration::from_millis(200));
        if mode != "mirror" {
            daemon
                .request(&Request::SetSyncFolderMode {
                    id,
                    mode: mode.into(),
                })
                .unwrap();
            assert!(
                wait_until(Duration::from_secs(30), || listed(mode).is_some()
                    && is_mounted(local)),
                "{} switched to {mode}: {:?}",
                local.display(),
                daemon.request(&Request::ListSyncFolders)
            );
        }
        id
    }

    /// Stop syncing with "Also delete from Proton Drive" on, while Drive cannot
    /// be reached. The folder stops syncing, but its copy in Proton Drive
    /// stays. The reply was a plain success, so the app said "Stopped syncing
    /// folder" and nothing told the user the cloud copy was still there.
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn stopping_sync_says_so_when_its_drive_folder_could_not_be_deleted() {
        let drive = FakeDrive::new();
        let dir = scratch("stop-sync-delete-offline");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let local = dir.join("docs");
        let id = sync_folder(&daemon, &local, "mirror");
        std::fs::write(local.join("keep.txt"), b"keep").unwrap();
        daemon.request(&Request::SyncNow { id: Some(id) }).unwrap();
        let on_drive = || {
            drive.tree().iter().any(|(path, entry)| {
                path.ends_with("docs/keep.txt") && *entry == Entry::File(Arc::new(b"keep".to_vec()))
            })
        };
        assert!(
            wait_until(Duration::from_secs(30), || on_drive()
                && listed_folder(&daemon, id).is_some_and(|f| f.state == "idle")),
            "the folder synced: {:?}",
            listed_folder(&daemon, id)
        );

        daemon.client.set_online(false);
        let error = daemon
            .request(&Request::RemoveSyncFolder {
                id,
                delete_remote: true,
            })
            .unwrap_err()
            .to_string();
        daemon.client.set_online(true);

        assert!(
            error.contains("stopped syncing the folder")
                && error.contains("was not moved to the trash"),
            "{error}"
        );
        assert!(
            listed_folder(&daemon, id).is_none(),
            "the folder still syncs"
        );
        assert!(on_drive(), "the copy in Proton Drive is gone after all");
        assert_eq!(std::fs::read(local.join("keep.txt")).unwrap(), b"keep");
        daemon.stop().unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_move_out_of_an_on_demand_folder_refuses_a_file_still_open_for_writing() {
        // The account run's "move refuses a file still being written" case let
        // a move from an on-demand synced folder into a mirror folder go ahead
        // while the file was open, so the write landed after the move.
        let drive = FakeDrive::new();
        let dir = scratch("move-open-out-of-ondemand");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let ondemand = dir.join("ondemand");
        let mirror = dir.join("mirror");
        sync_folder(&daemon, &ondemand, "ondemand");
        sync_folder(&daemon, &mirror, "mirror");

        let source = ondemand.join("open");
        std::fs::create_dir(&source).unwrap();
        daemon.request(&Request::SyncNow { id: None }).unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty())
        }));
        // The account run opened the file a moment after its create landed:
        // the queue was already empty, and the tree still had the
        // placeholder uid it gave the file.
        let landing = daemon.client.hold_next_landing_of_any();
        {
            let mut file = std::fs::File::create(source.join("open.txt")).unwrap();
            std::io::Write::write_all(&mut file, b"before").unwrap();
            file.sync_all().unwrap();
        }
        assert!(wait_until(Duration::from_secs(30), || landing.reached()));

        let mut file = std::fs::OpenOptions::new()
            .append(true)
            .open(source.join("open.txt"))
            .unwrap();
        std::io::Write::write_all(&mut file, b" and after").unwrap();
        let moved = daemon.request(&Request::Move {
            path: source.to_string_lossy().into_owned(),
            new_parent: mirror
                .canonicalize()
                .unwrap()
                .to_string_lossy()
                .into_owned(),
        });
        drop(file);
        drop(landing);
        match moved {
            Err(e) => assert!(
                e.to_string().contains("not uploaded yet"),
                "refused for another reason: {e}"
            ),
            Ok(answer) => panic!("the move went ahead: {answer:?}"),
        }

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_in_an_on_demand_folder_answers_reads_by_its_path() {
        // A folder's size, a file's versions, its shares and opening a file
        // took only paths under the primary mount, so each answered "is not under the
        // mountpoint" for a file in an on-demand synced folder (B88).
        let drive = FakeDrive::new();
        let dir = scratch("reads-in-ondemand");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let ondemand = dir.join("ondemand");
        sync_folder(&daemon, &ondemand, "ondemand");

        let content = b"read by its path in an on-demand folder";
        std::fs::create_dir(ondemand.join("docs")).unwrap();
        let file = ondemand.join("docs/notes.txt");
        std::fs::write(&file, content).unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty())
        }));
        let folder = ondemand
            .join("docs")
            .canonicalize()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let path = file.canonicalize().unwrap().to_string_lossy().into_owned();

        // A folder's size, versions and shares are calls the fake Drive does
        // not serve, so for those only the routing is checked: the node was
        // found in its own mount, and the call went out for it.
        let routed = |what: &str, answer: std::io::Result<Response>| match answer {
            Ok(
                Response::FolderSize { .. } | Response::Revisions { .. } | Response::Share { .. },
            ) => {}
            Err(e) => {
                let e = e.to_string();
                assert!(
                    !e.contains("not under the mountpoint") && !e.contains("not a folder"),
                    "{what}: {e}"
                );
                assert!(e.contains("HTTP transport error"), "{what}: {e}");
            }
            other => panic!("{what}: {other:?}"),
        };
        routed(
            "folder size",
            daemon.request(&Request::FolderSize { path: folder }),
        );
        routed(
            "versions",
            daemon.request(&Request::ListRevisions { path: path.clone() }),
        );
        routed(
            "shares",
            daemon.request(&Request::ListShare { path: path.clone() }),
        );
        match daemon.request(&Request::OpenFile {
            path: path.clone(),
            uid: None,
        }) {
            Ok(Response::FilePath { path: opened }) => {
                assert_eq!(std::fs::read(&opened).unwrap(), content);
            }
            other => panic!("open: {other:?}"),
        }
        // A path under no mount still says so.
        let outside = dir.join("elsewhere.txt").to_string_lossy().into_owned();
        assert!(
            daemon
                .request(&Request::FolderSize { path: outside })
                .is_err()
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn drive_is_not_asked_about_a_file_that_is_not_uploaded_yet() {
        // Its versions, its shares and its content were asked for, and it was
        // trashed, by the uid it has only on this machine. Drive answered
        // "Invalid ID" (B477).
        let drive = FakeDrive::new();
        let dir = scratch("not-uploaded-yet");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let landing = daemon.client.hold_next_create();
        let file = daemon.mountpoint.join("new.txt");
        std::fs::write(&file, b"on its way").unwrap();
        assert!(wait_until(Duration::from_secs(30), || landing.reached()));

        let path = file.to_string_lossy().into_owned();
        let requests = [
            Request::ListRevisions { path: path.clone() },
            Request::ListShare { path: path.clone() },
            Request::Delete { path: path.clone() },
            Request::OpenFile { path, uid: None },
        ];
        let answers = requests.map(|request| {
            let answer = daemon.request(&request);
            format!("{request:?}: {answer:?}")
        });
        drop(landing);
        for answer in answers {
            assert!(answer.contains("not uploaded yet"), "{answer}");
        }
        assert_eq!(std::fs::read(&file).unwrap(), b"on its way");

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_opens_whatever_size_it_claims() {
        // Opening a file shared with the account made a buffer of the size the
        // file claims, and held the whole content in it (B432).
        use crate::drive::DriveApi;
        let drive = FakeDrive::new();
        let dir = scratch("claimed-size");
        let content = b"a few bytes".as_slice();
        let uid = tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(drive.client(2, Faults::none()).upload_file(
                &drive.root(),
                "claims.bin",
                "application/octet-stream",
                content,
            ))
            .unwrap();
        drive.claim_size(&uid, 1 << 50);
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();

        let shared = Request::OpenSharedFile {
            uid: uid.to_string(),
        };
        match daemon.request(&shared) {
            Ok(Response::FilePath { path }) => assert_eq!(std::fs::read(path).unwrap(), content),
            other => panic!("open: {other:?}"),
        }

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn uploads_copies_and_moves_take_a_path_in_an_on_demand_folder() {
        // An upload, a copy, a move given one relative path and the thumbnail
        // build took only paths under the primary mount, so each answered "is
        // not under the mountpoint" for an on-demand synced folder (B88).
        let drive = FakeDrive::new();
        let dir = scratch("changes-in-ondemand");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let ondemand = dir.join("ondemand");
        sync_folder(&daemon, &ondemand, "ondemand");

        std::fs::create_dir(ondemand.join("docs")).unwrap();
        std::fs::write(ondemand.join("docs/notes.txt"), b"copied and moved").unwrap();
        let settled = || {
            wait_until(Duration::from_secs(30), || {
                daemon.pending().is_ok_and(|items| items.is_empty())
            })
        };
        assert!(settled());
        // The synced folder's own folder on Drive is under the device's.
        let synced = |rel: &str| {
            drive
                .tree()
                .into_iter()
                .find(|(path, _)| path.ends_with(&format!("ondemand/{rel}")))
                .map(|(_, entry)| entry)
        };
        let root = ondemand.canonicalize().unwrap();
        let abs = |rel: &str| root.join(rel).to_string_lossy().into_owned();

        // Into another folder of the same mount, and into My files. A copy
        // waits until Drive has the file's last revision read back, which
        // can trail the queue by a moment.
        assert!(wait_until(Duration::from_secs(20), || {
            daemon
                .request(&Request::Copy {
                    path: abs("docs/notes.txt"),
                    new_parent: abs(""),
                })
                .is_ok()
        }));
        daemon
            .request(&Request::Copy {
                path: abs("docs/notes.txt"),
                new_parent: String::new(),
            })
            .unwrap();
        assert_eq!(
            synced("notes.txt"),
            Some(Entry::File(Arc::new(b"copied and moved".to_vec())))
        );
        assert_eq!(
            drive.tree().get("notes.txt").cloned(),
            Some(Entry::File(Arc::new(b"copied and moved".to_vec())))
        );

        let source = dir.join("upload.txt");
        std::fs::write(&source, b"uploaded by its path").unwrap();
        daemon
            .request(&Request::UploadPaths {
                parent: abs("docs"),
                sources: vec![source.to_string_lossy().into_owned()],
            })
            .unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            synced("docs/upload.txt").is_some() && root.join("docs/upload.txt").exists()
        }));

        // A relative destination is in My files, as it always was, and an
        // empty one is My files itself.
        daemon
            .request(&Request::Move {
                path: abs("docs/upload.txt"),
                new_parent: String::new(),
            })
            .unwrap();
        assert!(settled());
        assert!(drive.lookup("upload.txt").is_some());
        assert!(synced("docs/upload.txt").is_none());

        // Two relative paths are a move within My files.
        std::fs::create_dir(daemon.mountpoint.join("moved")).unwrap();
        assert!(settled());
        daemon
            .request(&Request::Move {
                path: "upload.txt".into(),
                new_parent: "moved".into(),
            })
            .unwrap();
        assert!(settled());
        assert!(drive.lookup("moved/upload.txt").is_some());
        assert!(drive.lookup("upload.txt").is_none());

        assert!(matches!(
            daemon.request(&Request::StartThumbnailBuild { path: abs("docs") }),
            Ok(Response::ThumbnailBuild { .. })
        ));
        // A path under no mount still says so.
        let outside = dir.join("elsewhere").to_string_lossy().into_owned();
        assert!(
            daemon
                .request(&Request::Copy {
                    path: abs("docs/notes.txt"),
                    new_parent: outside,
                })
                .is_err()
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn pinning_a_file_in_an_on_demand_folder_keeps_that_folders_copy() {
        // Keeping a file offline took only paths under the primary mount, so
        // the copy in an on-demand synced folder could not be kept, and a
        // program reading it there downloaded it every time (B281).
        let drive = FakeDrive::new();
        let dir = scratch("pin-in-ondemand");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let ondemand = dir.join("ondemand");
        sync_folder(&daemon, &ondemand, "ondemand");

        let content = b"not a real png, but kept all the same".repeat(64);
        let file = ondemand.join("photo.png");
        std::fs::write(&file, &content).unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty())
        }));
        daemon.request(&Request::PurgeCache).unwrap();

        let path = file.canonicalize().unwrap().to_string_lossy().into_owned();
        let pinned = daemon
            .request(&Request::Pin { path: path.clone() })
            .unwrap();
        assert!(matches!(pinned, Response::Ok { .. }), "{pinned:?}");
        let pins = || match daemon.request(&Request::ListPins) {
            Ok(Response::Pins { pins }) => pins,
            other => panic!("pins: {other:?}"),
        };
        // The queue is empty a moment before a landing is over, and a file
        // downloaded in that moment is kept under the time it had before. The
        // pin keeper then downloads it again.
        assert!(
            wait_until(Duration::from_secs(30), || pins()
                .iter()
                .any(|pin| pin.path == path && pin.cached)),
            "the pin opens by the path it was made through: {:?}",
            pins()
        );

        // With the link gone, only a kept copy can answer the read.
        daemon.client.set_online(false);
        assert_eq!(std::fs::read(&file).unwrap(), content);
        daemon.client.set_online(true);

        let unpinned = daemon
            .request(&Request::Unpin { path: path.clone() })
            .unwrap();
        assert!(matches!(unpinned, Response::Ok { .. }), "{unpinned:?}");
        assert!(pins().is_empty());

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_kept_offline_stays_on_disk_through_changes_made_elsewhere() {
        // A change from another device deleted a pinned file's copy and
        // nothing downloaded it again, and a file added to a pinned folder
        // elsewhere was never downloaded: both were listed as kept offline
        // and read only with a network (B282).
        let drive = FakeDrive::new();
        let dir = scratch("pin-keeper");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        std::fs::create_dir(daemon.mountpoint.join("Docs")).unwrap();
        std::fs::write(daemon.mountpoint.join("Docs/a.txt"), b"first").unwrap();
        std::fs::write(daemon.mountpoint.join("solo.txt"), b"alone").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            daemon.pending().is_ok_and(|items| items.is_empty())
                && drive.lookup("Docs/a.txt").is_some()
                && drive.lookup("solo.txt").is_some()
        }));
        daemon.request(&Request::PurgeCache).unwrap();
        let entry = |folder: &str, name: &str| match daemon.request(&Request::ListDir {
            path: folder.into(),
        }) {
            Ok(Response::Entries { entries }) => entries.into_iter().find(|e| e.name == name),
            _ => None,
        };
        for path in ["Docs", "solo.txt"] {
            let pinned = daemon.request(&Request::Pin { path: path.into() }).unwrap();
            assert!(matches!(pinned, Response::Ok { .. }), "{pinned:?}");
        }
        assert!(wait_until(Duration::from_secs(30), || {
            entry("Docs", "a.txt").is_some_and(|e| e.cached)
                && entry("", "solo.txt").is_some_and(|e| e.cached)
        }));

        // Another device edits both files and adds one to the kept folder.
        drive.device().write("Docs/a.txt", b"second, and longer");
        drive.device().write("solo.txt", b"alone, edited");
        drive.device().write("Docs/new.txt", b"made elsewhere");
        assert!(
            wait_until(Duration::from_secs(60), || {
                entry("Docs", "a.txt").is_some_and(|e| e.cached && e.size == 18)
                    && entry("", "solo.txt").is_some_and(|e| e.cached && e.size == 13)
                    && entry("Docs", "new.txt").is_some_and(|e| e.cached)
            }),
            "the keeper downloaded the new content: {:?} {:?} {:?}",
            entry("Docs", "a.txt"),
            entry("", "solo.txt"),
            entry("Docs", "new.txt"),
        );

        // With the link gone, only the kept copies can answer.
        daemon.client.set_online(false);
        let read = |rel: &str| std::fs::read(daemon.mountpoint.join(rel)).unwrap();
        assert_eq!(read("Docs/a.txt"), b"second, and longer");
        assert_eq!(read("solo.txt"), b"alone, edited");
        assert_eq!(read("Docs/new.txt"), b"made elsewhere");
        daemon.client.set_online(true);

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Another device saves a file just as it is made available offline here.
    /// The file was listed as kept offline, and read only with a network
    /// (B439).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_changed_while_it_is_made_available_offline_reads_offline() {
        let drive = FakeDrive::new();
        let dir = scratch("pin-changed");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let file = daemon.mountpoint.join("solo.txt");
        std::fs::write(&file, b"alone").unwrap();
        assert!(wait_until(Duration::from_secs(30), || daemon.drained()));
        daemon.request(&Request::PurgeCache).unwrap();
        let entry = || match daemon.request(&Request::ListDir { path: "".into() }) {
            Ok(Response::Entries { entries }) => entries.into_iter().find(|e| e.name == "solo.txt"),
            _ => None,
        };

        let uid = drive.lookup("solo.txt").unwrap();
        let download = daemon.client.hold_next_download(&uid);
        std::thread::scope(|scope| {
            let pin = scope.spawn(|| {
                daemon.request(&Request::Pin {
                    path: "solo.txt".into(),
                })
            });
            assert!(wait_until(Duration::from_secs(10), || download.reached()));
            drive.device().write("solo.txt", b"alone, edited");
            assert!(wait_until(Duration::from_secs(30), || {
                entry().is_some_and(|e| e.size == 13)
            }));
            drop(download);
            let pinned = pin.join().unwrap();
            assert!(matches!(pinned, Ok(Response::Ok { .. })), "{pinned:?}");
        });
        assert!(
            wait_until(Duration::from_secs(15), || entry()
                .is_some_and(|e| e.cached)),
            "{:?}",
            entry()
        );
        daemon.client.set_online(false);
        assert_eq!(std::fs::read(&file).unwrap(), b"alone, edited");
        daemon.client.set_online(true);

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The synced folder `id` as the daemon lists it.
    fn listed_folder(daemon: &Daemon, id: i64) -> Option<control::SyncFolderInfo> {
        match daemon.request(&Request::ListSyncFolders) {
            Ok(Response::SyncFolders { items }) => items.into_iter().find(|f| f.id == id),
            _ => None,
        }
    }

    /// A mirror folder holding `a.txt` and `sub/b.txt`, synced to Drive, whose
    /// local copy is then deleted in full while the folder is paused, so no
    /// pass sees half of it. Waits for the pass that refuses to run (#46).
    fn folder_whose_local_copy_is_gone(daemon: &Daemon, drive: &FakeDrive, local: &Path) -> i64 {
        let id = sync_folder(daemon, local, "mirror");
        std::fs::write(local.join("a.txt"), b"alpha").unwrap();
        std::fs::create_dir(local.join("sub")).unwrap();
        std::fs::write(local.join("sub/b.txt"), b"beta").unwrap();
        daemon.request(&Request::SyncNow { id: Some(id) }).unwrap();
        let on_drive = |name: &str, content: &[u8]| {
            drive.tree().iter().any(|(path, entry)| {
                path.ends_with(name) && *entry == Entry::File(Arc::new(content.to_vec()))
            })
        };
        assert!(
            wait_until(Duration::from_secs(30), || on_drive("a.txt", b"alpha")
                && on_drive("sub/b.txt", b"beta")
                && listed_folder(daemon, id).is_some_and(|f| f.state == "idle")),
            "the folder synced: {:?} {:?}",
            listed_folder(daemon, id),
            drive.tree().keys().collect::<Vec<_>>()
        );

        daemon
            .request(&Request::SetSyncFolderPaused { id, paused: true })
            .unwrap();
        std::fs::remove_file(local.join("a.txt")).unwrap();
        std::fs::remove_dir_all(local.join("sub")).unwrap();
        daemon
            .request(&Request::SetSyncFolderPaused { id, paused: false })
            .unwrap();
        daemon.request(&Request::SyncNow { id: Some(id) }).unwrap();
        assert!(
            wait_until(Duration::from_secs(30), || listed_folder(daemon, id)
                .is_some_and(|f| f.state == "error")),
            "the pass refused to trash everything: {:?}",
            listed_folder(daemon, id)
        );
        assert!(
            on_drive("a.txt", b"alpha") && on_drive("sub/b.txt", b"beta"),
            "nothing was trashed on Drive: {:?}",
            drive.tree().keys().collect::<Vec<_>>()
        );
        id
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_folder_whose_local_copy_is_gone_downloads_again_after_a_reset() {
        let drive = FakeDrive::new();
        let dir = scratch("reset-gone-local-copy");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let local = dir.join("docs");
        let id = folder_whose_local_copy_is_gone(&daemon, &drive, &local);

        daemon.request(&Request::ResetSyncFolder { id }).unwrap();
        let has = |rel: &str, content: &[u8]| {
            std::fs::read(local.join(rel)).is_ok_and(|bytes| bytes == content)
        };
        assert!(
            wait_until(Duration::from_secs(30), || has("a.txt", b"alpha")
                && has("sub/b.txt", b"beta")
                && listed_folder(&daemon, id).is_some_and(|f| f.state == "idle")),
            "the reset downloaded the folder again: {:?}",
            listed_folder(&daemon, id)
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_folder_whose_local_copy_is_gone_still_goes_on_demand() {
        let drive = FakeDrive::new();
        let dir = scratch("ondemand-gone-local-copy");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let local = dir.join("docs");
        let id = folder_whose_local_copy_is_gone(&daemon, &drive, &local);

        daemon
            .request(&Request::SetSyncFolderMode {
                id,
                mode: "ondemand".into(),
            })
            .unwrap();
        assert!(
            wait_until(Duration::from_secs(30), || listed_folder(&daemon, id)
                .is_some_and(|f| f.mode == "ondemand" && f.pending_mode.is_none())
                && is_mounted(&local)),
            "the queued switch landed: {:?}",
            listed_folder(&daemon, id)
        );
        assert_eq!(std::fs::read(local.join("a.txt")).unwrap(), b"alpha");
        assert_eq!(std::fs::read(local.join("sub/b.txt")).unwrap(), b"beta");

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Emptied before any pass saw it, the folder is still `idle`, and the
    /// switch was refused for good: every path read as "deleted here but not on
    /// Proton Drive yet" (B255, found by the account run).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_folder_emptied_before_any_pass_still_goes_on_demand() {
        let drive = FakeDrive::new();
        let dir = scratch("ondemand-emptied-idle");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let local = dir.join("docs");
        let id = sync_folder(&daemon, &local, "mirror");
        std::fs::create_dir(local.join("sub")).unwrap();
        std::fs::write(local.join("sub/a.txt"), b"alpha").unwrap();
        std::fs::write(local.join("sub/b.txt"), b"beta").unwrap();
        daemon.request(&Request::SyncNow { id: Some(id) }).unwrap();
        let on_drive = |name: &str, content: &[u8]| {
            drive.tree().iter().any(|(path, entry)| {
                path.ends_with(name) && *entry == Entry::File(Arc::new(content.to_vec()))
            })
        };
        assert!(
            wait_until(Duration::from_secs(30), || on_drive("sub/a.txt", b"alpha")
                && on_drive("sub/b.txt", b"beta")
                && listed_folder(&daemon, id).is_some_and(|f| f.state == "idle")),
            "the folder synced: {:?}",
            listed_folder(&daemon, id)
        );

        // In one rename, so no pass sees half of it, and asked at once, well
        // inside the watcher's debounce, so no pass sees it empty either.
        std::fs::rename(local.join("sub"), dir.join("moved-away")).unwrap();
        let asked = daemon.request(&Request::SetSyncFolderMode {
            id,
            mode: "ondemand".into(),
        });
        assert!(
            matches!(asked, Ok(Response::Ok { .. })),
            "the switch was refused: {asked:?}"
        );
        assert!(
            listed_folder(&daemon, id)
                .is_some_and(|f| f.pending_mode.as_deref() == Some("ondemand")),
            "the switch waits for a pass: {:?}",
            listed_folder(&daemon, id)
        );

        assert!(
            wait_until(Duration::from_secs(30), || listed_folder(&daemon, id)
                .is_some_and(|f| f.mode == "ondemand" && f.pending_mode.is_none())
                && is_mounted(&local)),
            "the queued switch landed: {:?}",
            listed_folder(&daemon, id)
        );
        assert_eq!(std::fs::read(local.join("sub/a.txt")).unwrap(), b"alpha");
        assert_eq!(std::fs::read(local.join("sub/b.txt")).unwrap(), b"beta");
        assert!(
            on_drive("sub/a.txt", b"alpha") && on_drive("sub/b.txt", b"beta"),
            "nothing was trashed on Drive: {:?}",
            drive.tree().keys().collect::<Vec<_>>()
        );

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The switch checked the folder, waited on Drive and then deleted all of
    /// it, a file saved during the wait too (B415).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_file_saved_during_the_switch_to_on_demand_is_kept() {
        let drive = FakeDrive::new();
        let dir = scratch("ondemand-late-save");
        let client = drive.client(1, Faults::lan());
        let daemon = Daemon::start(&dir, client.clone()).unwrap();
        let local = dir.join("docs");
        let id = sync_folder(&daemon, &local, "mirror");
        std::fs::write(local.join("a.txt"), b"alpha").unwrap();
        daemon.request(&Request::SyncNow { id: Some(id) }).unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            drive.tree().keys().any(|path| path.ends_with("a.txt"))
                && listed_folder(&daemon, id).is_some_and(|f| f.state == "idle")
        }));
        assert!(wait_for_pass(&daemon, id, 0));

        let root = pdfs_drive::parse_uid(&listed_folder(&daemon, id).unwrap().remote_uid).unwrap();
        let asking = client.hold_next_read(&root);
        std::thread::scope(|scope| {
            let switch = scope.spawn(|| {
                daemon.request(&Request::SetSyncFolderMode {
                    id,
                    mode: "ondemand".into(),
                })
            });
            assert!(wait_until(Duration::from_secs(30), || asking.reached()));
            std::fs::write(local.join("late.txt"), b"saved meanwhile").unwrap();
            drop(asking);
            let _ = switch.join().unwrap();
        });
        // It is still here, or went up and shows in the mount.
        assert!(
            wait_until(Duration::from_secs(30), || {
                std::fs::read(local.join("late.txt")).is_ok_and(|b| b == b"saved meanwhile")
            }),
            "the file is gone: {:?}",
            listed_folder(&daemon, id)
        );
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A song with no picture in its tags shows the cover image in its folder,
    /// and the daemon tells a following front-end that a thumbnail landed, so
    /// a folder on screen fills in without being opened again.
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_song_without_a_cover_shows_its_folders_and_says_so() {
        let dir = scratch("song-cover");
        std::fs::create_dir_all(&dir).unwrap();
        // Silent MPEG-1 Layer III frames, without any tag.
        let mut frame = vec![0u8; 417];
        frame[..4].copy_from_slice(&[0xFF, 0xFB, 0x90, 0x64]);
        let song = frame.repeat(64);
        let mut cover = Vec::new();
        image::codecs::jpeg::JpegEncoder::new(&mut cover)
            .encode_image(&image::RgbImage::new(300, 300))
            .unwrap();

        let drive = FakeDrive::new();
        drive.device().write("track one.mp3", &song);
        drive.device().write("Cover.jpg", &cover);
        let client = drive.client(1, Faults::lan());
        let daemon = Daemon::start(&dir.join("daemon"), client).unwrap();

        let landed = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let mut subscription = control::subscribe(&daemon.socket).unwrap();
        let flag = landed.clone();
        std::thread::spawn(move || {
            // The first change names every topic: a new subscription catches up.
            let mut caught_up = false;
            while let Ok(Some(event)) = subscription.next_event() {
                if let control::Event::Changed { topics } = event {
                    if caught_up && topics.contains(&control::Topic::Thumbnails) {
                        flag.store(true, std::sync::atomic::Ordering::SeqCst);
                        return;
                    }
                    caught_up = true;
                }
            }
        });

        let Ok(Response::Entries { entries }) = daemon.request(&Request::ListDir {
            path: String::new(),
        }) else {
            panic!("listing");
        };
        let song = entries
            .iter()
            .find(|entry| entry.name == "track one.mp3")
            .expect("the song is listed");
        let items = vec![control::FileThumbRequest {
            uid: song.uid.clone(),
            modified: song.modified,
            name: song.name.clone(),
        }];
        let Ok(Response::FileThumbGeneration { generation }) =
            daemon.request(&Request::ReserveFileThumbGeneration)
        else {
            panic!("generation");
        };
        let mut path = None;
        let settled = wait_until(Duration::from_secs(60), || {
            let Ok(Response::Thumbs { items: replies }) = daemon.request(&Request::FileThumbs {
                items: items.clone(),
                generation,
            }) else {
                return false;
            };
            path = replies.first().and_then(|reply| reply.path.clone());
            path.is_some()
        });
        assert!(settled, "the song got no thumbnail");
        let thumb = image::load_from_memory(&std::fs::read(path.unwrap()).unwrap()).unwrap();
        assert_eq!(thumb.width(), thumb.height(), "the square cover");
        assert!(
            wait_until(Duration::from_secs(15), || landed
                .load(std::sync::atomic::Ordering::SeqCst)),
            "no thumbnails change was published"
        );
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A video in My files gets a thumbnail from a frame of its own, but a
    /// recording can be gigabytes: only its start, and an MP4's index, are
    /// downloaded for it. A video with a thumbnail from its uploader is not
    /// downloaded at all, and a `.ts` that is TypeScript gets no thumbnail.
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_video_thumbnail_downloads_a_small_part_of_the_video() {
        if std::process::Command::new("ffmpeg")
            .arg("-version")
            .output()
            .is_err()
        {
            eprintln!("skipped: needs ffmpeg");
            return;
        }
        let dir = scratch("video-thumbs");
        std::fs::create_dir_all(&dir).unwrap();
        // Twenty seconds at 30 Mbit/s: larger than a thumbnail downloads whole.
        // An MP4 written this way has its index at the end.
        let encode = |name: &str| {
            let path = dir.join(name);
            let status = std::process::Command::new("ffmpeg")
                .args(["-nostdin", "-loglevel", "error", "-y", "-f", "lavfi"])
                .args(["-i", "testsrc2=size=1280x720:rate=30", "-t", "20"])
                .args(["-c:v", "libx264", "-preset", "ultrafast"])
                .args(["-b:v", "30M", "-maxrate", "30M", "-bufsize", "30M"])
                .arg(&path)
                .status()
                .unwrap();
            assert!(status.success());
            let bytes = std::fs::read(&path).unwrap();
            std::fs::remove_file(&path).unwrap();
            assert!(bytes.len() > 30 << 20, "{name} is {} bytes", bytes.len());
            bytes
        };
        let (recording, clip) = (encode("recording.ts"), encode("clip.mp4"));
        let source = b"export const answer = 42;\n".repeat(64 * 1024);

        let drive = FakeDrive::new();
        drive.device().write("recording.ts", &recording);
        drive.device().write("clip.mp4", &clip);
        drive.device().write("app.ts", &source);
        let phone = drive.device().write("phone.mp4", &clip);
        let mut frame = Vec::new();
        image::codecs::jpeg::JpegEncoder::new(&mut frame)
            .encode_image(&image::RgbImage::new(320, 180))
            .unwrap();
        let client = drive.client(1, Faults::lan());
        client.set_thumbnail(&phone, frame);
        let daemon = Daemon::start(&dir.join("daemon"), client.clone()).unwrap();
        let Ok(Response::Entries { entries }) = daemon.request(&Request::ListDir {
            path: String::new(),
        }) else {
            panic!("listing");
        };
        let items: Vec<control::FileThumbRequest> = entries
            .iter()
            .filter(|entry| !entry.is_dir)
            .map(|entry| control::FileThumbRequest {
                uid: entry.uid.clone(),
                modified: entry.modified,
                name: entry.name.clone(),
            })
            .collect();
        let Ok(Response::FileThumbGeneration { generation }) =
            daemon.request(&Request::ReserveFileThumbGeneration)
        else {
            panic!("generation");
        };
        let read_before = client.content_read();

        let mut paths = std::collections::HashMap::new();
        let settled = wait_until(Duration::from_secs(120), || {
            let Ok(Response::Thumbs { items: replies }) = daemon.request(&Request::FileThumbs {
                items: items.clone(),
                generation,
            }) else {
                return false;
            };
            paths = replies
                .iter()
                .filter_map(|reply| {
                    let name = &items.iter().find(|item| item.uid == reply.uid)?.name;
                    Some((name.clone(), (reply.path.clone(), reply.pending)))
                })
                .collect();
            paths.values().all(|(_, pending)| !pending) && paths.len() == 4
        });
        assert!(settled, "{paths:?}");
        let read = client.content_read() - read_before;

        for name in ["recording.ts", "clip.mp4", "phone.mp4"] {
            assert!(paths[name].0.is_some(), "{name} has a thumbnail: {paths:?}");
        }
        assert_eq!(paths["app.ts"].0, None, "TypeScript is no video");
        // Two 16 MiB heads, one MP4 index and the TypeScript file, and nothing
        // of the video that came with a thumbnail.
        assert!(
            read < 34 << 20,
            "downloaded {} MiB for three thumbnails",
            read >> 20
        );
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The state a stop leaves between the two steps of a replacing rename
    /// sent to Drive inline: the replaced file in the trash, the source under
    /// its old name, and the journal entry. The next start puts the replaced
    /// file back (B302).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_replace_cut_off_after_its_trash_brings_the_replaced_file_back() {
        let drive = FakeDrive::new();
        let dir = scratch("replace-cut-trash");
        // Only this test's daemons in the log a failure prints.
        take_logged();
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        std::fs::write(daemon.mountpoint.join("report.odt"), b"old").unwrap();
        std::fs::write(daemon.mountpoint.join("report.odt.tmp"), b"new").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            let tree = drive.tree();
            tree.contains_key("report.odt") && tree.contains_key("report.odt.tmp")
        }));
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));

        let victim = drive.lookup("report.odt").unwrap();
        let source = drive.lookup("report.odt.tmp").unwrap();
        cut_off_replace(&dir, &source, &victim, &drive.root(), "report.odt");
        drive.device().trash("report.odt");

        // Without the listing lag: a lagging read shows the trash made just
        // above as not done yet, and a restart quicker than the lag then left
        // the file in the trash as never removed. A real stop comes long
        // after its own trash.
        let daemon = Daemon::start(&dir, drive.client(1, Faults::none())).unwrap();
        assert!(
            wait_until(Duration::from_secs(30), || {
                drive.tree().get("report.odt") == Some(&Entry::File(Arc::new(b"old".to_vec())))
            }),
            "the replaced file came back: {:?}\n{}",
            drive.tree(),
            take_logged().join("\n")
        );
        assert!(drive.tree().contains_key("report.odt.tmp"));
        assert!(wait_until(Duration::from_secs(30), || {
            std::fs::read(daemon.mountpoint.join("report.odt")).is_ok_and(|b| b == b"old")
        }));
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let db = Db::open(&dir.join("pdfs.db")).unwrap();
        assert!(db.open_replaces().unwrap().is_empty());
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The state a stop leaves between the two steps of a queued replacing
    /// rename: the replaced file's trash queued, the rename not. The next
    /// start queues the rename, whether or not the trash reached Drive (B302, B386).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_replace_cut_off_after_queueing_its_trash_is_finished() {
        let drive = FakeDrive::new();
        let dir = scratch("replace-cut-queue");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        std::fs::write(daemon.mountpoint.join("report.odt"), b"old").unwrap();
        std::fs::write(daemon.mountpoint.join("report.odt.tmp"), b"new").unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            let tree = drive.tree();
            tree.contains_key("report.odt") && tree.contains_key("report.odt.tmp")
        }));
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));

        let victim = drive.lookup("report.odt").unwrap();
        let source = drive.lookup("report.odt.tmp").unwrap();
        cut_off_replace(&dir, &source, &victim, &drive.root(), "report.odt");
        let db = Db::open(&dir.join("pdfs.db")).unwrap();
        db.replace_ops_with_trash(&victim.to_string(), "report.odt", 1)
            .unwrap();
        drop(db);
        drive.device().trash("report.odt");

        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let read = |name: &str| std::fs::read(daemon.mountpoint.join(name));
        assert!(wait_until(Duration::from_secs(30), || {
            read("report.odt").is_ok_and(|bytes| bytes == b"new") && read("report.odt.tmp").is_err()
        }));
        let new = std::collections::BTreeMap::from([(
            "report.odt".to_owned(),
            Entry::File(Arc::new(b"new".to_vec())),
        )]);
        assert!(
            wait_until(Duration::from_secs(30), || drive.tree() == new),
            "the rename reached Drive: {:?}",
            drive.tree()
        );
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let db = Db::open(&dir.join("pdfs.db")).unwrap();
        assert!(db.open_replaces().unwrap().is_empty());
        assert!(!db.has_pending_op(&victim.to_string(), "trash").unwrap());
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The same stop when the replaced file's create had been sent and not
    /// answered. Taking it back leaves a trash for the file it may have made,
    /// under the uid it has here, and that trash was read as a file still in
    /// place: the rename was forgotten (B386).
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_replace_cut_off_over_a_file_whose_create_was_sent_is_finished() {
        let drive = FakeDrive::new();
        let dir = scratch("replace-cut-sent");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        daemon.client.lose_reply_to_next_create();
        daemon
            .write_new(&daemon.mountpoint.join("report.odt"), b"old")
            .unwrap();
        assert!(wait_until(Duration::from_secs(30), || {
            drive.tree().contains_key("report.odt")
                && daemon
                    .pending()
                    .is_ok_and(|items| items.iter().any(|item| item.attempts > 0))
        }));
        daemon.client.set_online(false);
        daemon
            .write_new(&daemon.mountpoint.join("report.odt.tmp"), b"new")
            .unwrap();
        let queued = || daemon.pending().unwrap().len();
        assert!(wait_until(Duration::from_secs(30), || queued() == 2));
        let client = daemon.client.clone();
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));

        let db = reopen(&dir);
        let uid_of = |name: &str| {
            let ops = db.pending_ops().unwrap();
            let op = ops.iter().find(|op| op.name.as_deref() == Some(name));
            crate::parse_node_uid(&op.unwrap().uid).unwrap()
        };
        let (victim, source) = (uid_of("report.odt"), uid_of("report.odt.tmp"));
        db.delete_ops_for_uid(&victim.to_string()).unwrap();
        drop(db);
        cut_off_replace(&dir, &source, &victim, &drive.root(), "report.odt");

        client.set_online(true);
        let daemon = Daemon::start(&dir, client).unwrap();
        let new = BTreeMap::from([(
            "report.odt".to_owned(),
            Entry::File(Arc::new(b"new".to_vec())),
        )]);
        assert!(
            wait_until(Duration::from_secs(60), || drive.tree() == new),
            "{:?}",
            drive.tree()
        );
        let read = |name: &str| std::fs::read(daemon.mountpoint.join(name));
        assert_eq!(read("report.odt").unwrap(), b"new");
        assert!(read("report.odt.tmp").is_err());
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Write the journal entry of a replacing rename, as an earlier run would
    /// have before it removed the victim.
    fn cut_off_replace(
        dir: &Path,
        source: &NodeUid,
        victim: &NodeUid,
        parent: &NodeUid,
        name: &str,
    ) {
        let db = Db::open(&dir.join("pdfs.db")).unwrap();
        db.begin_replace(&pdfs_store::db::ReplaceIntent {
            source_uid: source.to_string(),
            victim_uid: victim.to_string(),
            new_parent_uid: parent.to_string(),
            new_name: name.to_owned(),
            started_ms: 1,
            run: 0,
        })
        .unwrap();
    }

    /// A Proton Docs document has no file content, so a read of one was `EIO`,
    /// and no extension, so no program could be found for it.
    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_proton_document_opens_as_a_link_and_refuses_writes() {
        use crate::drive::DriveApi;

        let drive = FakeDrive::new();
        let uid = tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(drive.client(2, Faults::none()).upload_file(
                &drive.root(),
                "notes",
                "application/vnd.proton.doc",
                b"",
            ))
            .unwrap();
        let dir = scratch("proton-document");
        // Twice, so the second run reads the node from the database.
        for _ in 0..2 {
            let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
            let path = daemon.mountpoint.join("notes.protondoc");
            assert!(wait_until(Duration::from_secs(30), || path.exists()));
            assert!(!daemon.mountpoint.join("notes").exists());
            let link = std::fs::read_to_string(&path).unwrap();
            assert!(pdfs_drive::documents::address(&link).is_some());
            assert!(link.contains(&format!("linkId={}", uid.link_id.as_str())));
            let meta = std::fs::metadata(&path).unwrap();
            assert_eq!(meta.len(), link.len() as u64);
            assert!(meta.permissions().readonly());
            assert!(std::fs::write(&path, b"x").is_err());
            assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        }
        // As a client without this stored it, which the next one must repair.
        {
            let db = Db::open(&dir.join("pdfs.db")).unwrap();
            let mut node = db.node_by_uid(&uid.to_string()).unwrap().unwrap();
            node.name = "notes".into();
            db.upsert_node(&node).unwrap();
            db.represent_files(pdfs_drive::documents::MEDIA_TYPES, "older", |node| node)
                .unwrap();
        }
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let at = |name: &str| daemon.mountpoint.join(name);
        assert!(!at("notes").exists());
        std::fs::rename(at("notes.protondoc"), at("plan.protondoc")).unwrap();
        assert!(wait_until(Duration::from_secs(30), || drive.lookup("plan")
            == Some(uid.clone())));
        std::fs::create_dir(at("sub")).unwrap();
        std::fs::rename(at("plan.protondoc"), at("sub/moved.protondoc")).unwrap();
        assert!(wait_until(Duration::from_secs(30), || drive
            .lookup("sub/moved")
            == Some(uid.clone())));
        assert!(at("sub/moved.protondoc").exists());
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_folder_whose_listing_is_dropped_under_a_request_keeps_its_files() {
        // A request lists the folder and then reads the listing. An event that
        // dropped the listing in between left nothing to read, and the request
        // took the folder for empty: an open with `O_CREAT` made a second
        // `kept.txt`, and a folder renamed over `full` could replace it with
        // the file in it (B350). Seen in `one-client-wifi` seed 7.
        use std::sync::atomic::{AtomicBool, Ordering};
        let drive = FakeDrive::new();
        drive.device().mkdir("full");
        drive.device().mkdir("empty");
        drive.device().write("full/inside.txt", b"inside");
        drive.device().write("kept.txt", b"kept");
        let dir = scratch("listing-dropped-under-a-request");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::none())).unwrap();
        let at = |name: &str| daemon.mountpoint.join(name);
        assert!(at("kept.txt").exists());

        // Runs `step` for `time` while `folder` keeps losing its listing.
        let dropping = |folder: PathBuf, time: Duration, step: &mut dyn FnMut()| {
            let refresh = Request::Refresh {
                scope: RefreshScope::Dir {
                    path: folder.to_string_lossy().into_owned(),
                },
            };
            let done = AtomicBool::new(false);
            std::thread::scope(|threads| {
                threads.spawn(|| {
                    while !done.load(Ordering::SeqCst) {
                        let _ = daemon.request(&refresh);
                    }
                });
                let until = Instant::now() + time;
                while Instant::now() < until {
                    step();
                }
                done.store(true, Ordering::SeqCst);
            });
        };
        // A listing dropped again on every attempt answers "try again", which a
        // busy machine gets to now and then here. Only a wrong answer counts.
        use std::io::ErrorKind::NotFound;
        let mut wrong = std::collections::BTreeMap::<&str, usize>::new();
        let time = Duration::from_secs(5);
        dropping(daemon.mountpoint.clone(), time, &mut || {
            if std::fs::metadata(at("kept.txt")).is_err_and(|e| e.kind() == NotFound) {
                *wrong.entry("lookup").or_default() += 1;
            }
        });
        dropping(at("full"), time, &mut || {
            if std::fs::read_dir(at("full")).is_ok_and(|entries| entries.count() != 1) {
                *wrong.entry("readdir").or_default() += 1;
            }
            let listed = daemon.request(&Request::ListDir {
                path: at("full").to_string_lossy().into_owned(),
            });
            if matches!(&listed, Ok(Response::Entries { entries }) if entries.len() != 1) {
                *wrong.entry("pdfs ls").or_default() += 1;
            }
        });
        // Last, as `full` is gone once this goes wrong.
        dropping(at("full"), time, &mut || {
            if std::fs::rename(at("empty"), at("full")).is_ok() {
                *wrong.entry("replaced a full folder").or_default() += 1;
            }
        });
        assert!(wrong.is_empty(), "{wrong:?}");
        assert!(drive.tree().contains_key("full/inside.txt"));

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn a_renamed_file_gets_the_media_type_of_its_new_name() {
        // A file saved under one name and renamed to another kept the media
        // type of the first on Drive, where Proton's web and mobile apps go by
        // it to open the file (B353).
        let drive = FakeDrive::new();
        let dir = scratch("rename-media-type");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let mnt = daemon.mountpoint.clone();
        let is = |path: &str, media_type: &str| {
            assert!(
                wait_until(Duration::from_secs(30), || {
                    daemon.drained() && drive.lookup(path).is_some()
                }),
                "{path}: {:?}",
                drive.tree()
            );
            assert_eq!(
                drive.media_type(path).as_deref(),
                Some(media_type),
                "{path}"
            );
        };
        std::fs::create_dir(mnt.join("docs")).unwrap();
        daemon.write_new(&mnt.join("report.new"), b"bytes").unwrap();
        is("report.new", "application/octet-stream");

        std::fs::rename(mnt.join("report.new"), mnt.join("report.pdf")).unwrap();
        is("report.pdf", "application/pdf");
        // An extension that says nothing keeps what is known.
        std::fs::rename(mnt.join("report.pdf"), mnt.join("report.old")).unwrap();
        is("report.old", "application/pdf");
        // A move that renames is one request of its own.
        std::fs::rename(mnt.join("report.old"), mnt.join("docs/clip.mp4")).unwrap();
        is("docs/clip.mp4", "video/mp4");
        std::fs::rename(mnt.join("docs/clip.mp4"), mnt.join("clip.mp4")).unwrap();
        is("clip.mp4", "video/mp4");

        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A file another device moves into a folder never opened here leaves the
    /// folder it was in, and one moved out of a folder never opened arrives.
    #[test]
    #[ignore = "mounts FUSE: run explicitly on an isolated fake Drive"]
    fn a_file_moved_on_another_device_leaves_the_folder_it_was_in() {
        let drive = FakeDrive::new();
        let device = drive.device();
        for folder in ["open", "never opened"] {
            device.mkdir(folder);
        }
        device.write("open/goes.txt", b"goes");
        device.write("open/stays.txt", b"stays");
        device.write("never opened/comes.txt", b"comes");
        let dir = scratch("moved-elsewhere");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let open = daemon.mountpoint.join("open");
        let names = || {
            let mut names: Vec<_> = std::fs::read_dir(&open)
                .unwrap()
                .map(|e| e.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        };
        assert_eq!(names(), ["goes.txt", "stays.txt"]);
        // Past the start, so that only the event can tell.
        std::thread::sleep(Duration::from_secs(2));
        device.move_to("open/goes.txt", "never opened");
        assert!(
            wait_until(Duration::from_secs(45), || names() == ["stays.txt"]),
            "{:?}",
            names()
        );
        device.move_to("never opened/comes.txt", "open");
        assert!(
            wait_until(Duration::from_secs(45), || names()
                == ["comes.txt", "stays.txt"]),
            "{:?}",
            names()
        );
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse sim:: -- --ignored`"]
    fn an_upload_does_not_replace_a_revision_made_after_its_check() {
        // A queued write reads the file on Drive to see that no other device
        // changed it, and then went up as a revision of whatever was there by
        // then. An edit saved in between was left only in the version history
        // (B352).
        let drive = FakeDrive::new();
        drive.device().write("f.txt", b"one");
        let dir = scratch("revision-after-check");
        let daemon = Daemon::start(&dir, drive.client(1, Faults::lan())).unwrap();
        let path = daemon.mountpoint.join("f.txt");
        assert_eq!(std::fs::read(&path).unwrap(), b"one");
        let uid = drive.lookup("f.txt").unwrap();

        let upload = daemon.client.hold_next_revision(&uid);
        std::fs::write(&path, b"edited here").unwrap();
        assert!(wait_until(Duration::from_secs(30), || upload.reached()));
        drive.device().write("f.txt", b"edited elsewhere");
        drop(upload);

        let copy = |tree: &std::collections::BTreeMap<String, Entry>| {
            tree.iter().any(|(path, entry)| {
                path.starts_with("f (sync-conflict ")
                    && entry == &Entry::File(Arc::new(b"edited here".to_vec()))
            })
        };
        assert!(
            wait_until(Duration::from_secs(30), || {
                daemon.drained() && copy(&drive.tree())
            }),
            "{:?}",
            drive.tree()
        );
        assert_eq!(
            drive.tree().get("f.txt"),
            Some(&Entry::File(Arc::new(b"edited elsewhere".to_vec())))
        );
        assert_eq!(drive.tree().len(), 2, "{:?}", drive.tree());
        assert!(matches!(daemon.stop(), Ok(MountOutcome::Shutdown)));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
