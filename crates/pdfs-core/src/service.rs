//! The background service that runs `pdfs daemon`, under whichever service
//! manager the user's session has.
//!
//! Front-ends never spawn `pdfs mount` directly: logging in enables+starts the
//! service, logging out disables+stops it, and the tray's "Disconnect" just
//! stops it. The manager restarts the daemon when it dies and stops it with
//! SIGTERM, which the daemon turns into a lazy unmount.
//!
//! The manager is detected once per process, in this order ([`MANAGER_ENV`]
//! picks one by name instead):
//!
//! * **systemd**: the user unit `proton-drive.service`. Packages install it;
//!   without one, it is written to `~/.config/systemd/user`.
//! * **dinit**: a user instance (`dinit --user`, as turnstile or the session
//!   starts it). The service is `~/.config/dinit.d/proton-drive`; "start on
//!   login" links it into the `boot` service's `waits-for.d` directory.
//! * **runit**: a `runsvdir` the user runs (`$SVDIR`, or found running). The
//!   service is the directory `<dir>/proton-drive`; a `down` file in it turns
//!   off starting on login.
//! * **s6**: an `s6-svscan` the user runs, with the same directory layout.
//! * **builtin**: everything else, sysvinit included, where nothing
//!   supervises user services. `pdfs supervise` runs the daemon and restarts it
//!   when it exits, and an XDG autostart entry starts it on login.
//!
//! Every definition written here carries [`MARKER`] and is rewritten whenever
//! the command changes, which happens when Gear Lever or Haul move an AppImage.
//! One without the marker (a package's, `install.sh`'s, or the user's own) is
//! left alone.
//!
//! A Flatpak uses the builtin supervisor whatever the host runs, since its
//! sandbox reaches no service manager.
//!
//! dinit, runit, s6 and the builtin supervisor all run the same generated
//! script ([`launch_script`]), which fills in the session environment a
//! supervisor may lack and appends the daemon's output to [`log_path`].
//!
//! Every call is best-effort: a failure is logged but not fatal, since the
//! user can always drive the manager by hand.

use std::ffi::OsString;
use std::io::{Read as _, Seek as _, Write as _};
use std::os::unix::fs::{OpenOptionsExt as _, PermissionsExt as _};
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// The systemd user unit that runs `pdfs daemon`.
pub const SERVICE: &str = "proton-drive.service";

/// The service's name under dinit, runit and s6.
pub const NAME: &str = "proton-drive";

/// Names the service manager to use instead of detecting one: `systemd`,
/// `dinit`, `runit`, `s6` or `builtin`.
pub const MANAGER_ENV: &str = "PDFS_SERVICE_MANAGER";

/// The runit or s6 scan directory to use instead of the running one.
pub const SERVICE_DIR_ENV: &str = "PDFS_SERVICE_DIR";

/// First line of every file this module writes. Files without it are not
/// touched.
const MARKER: &str = "# Written by Proton Drive for Linux; edits are overwritten.";

/// The packaged unit, the template for one written to the user's directory.
const SYSTEMD_UNIT: &str = include_str!("../../../packaging/proton-drive.service");

/// Where packages install the systemd user unit.
const SYSTEMD_UNIT_DIRS: &[&str] = &[
    "/etc/systemd/user",
    "/usr/local/lib/systemd/user",
    "/usr/lib/systemd/user",
    "/lib/systemd/user",
];

/// Where `dinit --user` looks for services after `~/.config/dinit.d`.
const DINIT_SYSTEM_DIRS: &[&str] = &[
    "/etc/dinit.d/user",
    "/usr/lib/dinit.d/user",
    "/usr/local/lib/dinit.d/user",
];

/// Seconds the daemon gets to unmount after SIGTERM, as the unit's
/// `TimeoutStopSec`.
const STOP_TIMEOUT: Duration = Duration::from_secs(15);

/// Pause before the builtin supervisor starts a daemon that exited, as the
/// unit's `RestartSec`.
const RESTART_DELAY: Duration = Duration::from_secs(3);

/// The daemon log is moved to `.old` when a start finds it larger than this.
const LOG_ROTATE_BYTES: u64 = 8 * 1024 * 1024;

/// A service manager that can run the daemon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Manager {
    Systemd,
    Dinit,
    /// runit, with the user's `runsvdir` directory.
    Runit(PathBuf),
    /// s6, with the user's `s6-svscan` scan directory.
    S6(PathBuf),
    /// `pdfs supervise`, for systems without a user service manager.
    Builtin,
}

impl Manager {
    /// The manager's name, as [`MANAGER_ENV`] takes it.
    pub fn name(&self) -> &'static str {
        match self {
            Manager::Systemd => "systemd",
            Manager::Dinit => "dinit",
            Manager::Runit(_) => "runit",
            Manager::S6(_) => "s6",
            Manager::Builtin => "builtin",
        }
    }

    /// The command that restarts the service, for messages that tell the user
    /// to.
    pub fn restart_hint(&self) -> String {
        match self {
            Manager::Systemd => format!("systemctl --user restart {SERVICE}"),
            Manager::Dinit => format!("dinitctl --user restart {NAME}"),
            Manager::Runit(dir) => format!("sv restart {}", dir.join(NAME).display()),
            Manager::S6(dir) => format!("s6-svc -r {}", dir.join(NAME).display()),
            Manager::Builtin => match flatpak_id() {
                Some(id) => format!("flatpak run --command=pdfs {id} service restart"),
                None => "pdfs service restart".to_string(),
            },
        }
    }
}

/// The service manager in use, detected on the first call.
pub fn manager() -> &'static Manager {
    static MANAGER: OnceLock<Manager> = OnceLock::new();
    MANAGER.get_or_init(|| {
        let manager = detect();
        tracing::debug!(manager = manager.name(), "service manager");
        manager
    })
}

fn detect() -> Manager {
    if let Some(name) = std::env::var(MANAGER_ENV).ok().filter(|n| !n.is_empty()) {
        match name.as_str() {
            "systemd" => return Manager::Systemd,
            "dinit" => return Manager::Dinit,
            "runit" => match runit_dir() {
                Some(dir) => return Manager::Runit(dir),
                None => tracing::warn!("{MANAGER_ENV}=runit, but no runsvdir directory found"),
            },
            "s6" => match s6_scandir() {
                Some(dir) => return Manager::S6(dir),
                None => tracing::warn!("{MANAGER_ENV}=s6, but no s6-svscan directory found"),
            },
            "builtin" | "none" | "sysvinit" => return Manager::Builtin,
            other => tracing::warn!("{MANAGER_ENV}={other} is not a service manager this knows"),
        }
    }
    if flatpak_id().is_some() {
        return Manager::Builtin;
    }
    // sd_booted(): systemd is the running init.
    if Path::new("/run/systemd/system").is_dir() {
        return Manager::Systemd;
    }
    if dinit_socket().is_some() {
        return Manager::Dinit;
    }
    if let Some(dir) = runit_dir() {
        return Manager::Runit(dir);
    }
    if let Some(dir) = s6_scandir() {
        return Manager::S6(dir);
    }
    Manager::Builtin
}

// ------------------------------------------------------------------ public API

/// Enable the service so it starts on future logins, and bring it up now.
/// Called on successful login.
///
/// A restart rather than a plain start: the service may already be running
/// but parked in the daemon's login-wait backoff (`pdfs daemon` sleeps between
/// keyring checks), and restarting makes the new session take effect
/// immediately.
///
/// With a named [`crate::config::instance`] nothing is run and the answer is
/// `false`, as for every call here, so a test account's `pdfs login` never
/// restarts the user's own daemon.
pub fn enable_start() -> bool {
    if skip() {
        return false;
    }
    let enabled = enable();
    restart() && enabled
}

/// Stop the running mount without disabling it. Called by the tray's
/// "Disconnect": the next login (or reboot) brings it back.
pub fn stop() -> bool {
    if skip() {
        return false;
    }
    match manager() {
        Manager::Systemd => systemctl(&["stop"]),
        Manager::Dinit => dinitctl(&["stop", NAME]),
        Manager::Runit(dir) | Manager::S6(dir) if !dir.join(NAME).is_dir() => true,
        Manager::Runit(dir) => run_logged("sv", &["-w", "20", "down"], Some(&dir.join(NAME))),
        Manager::S6(dir) => run_logged(
            "s6-svc",
            &["-wD", "-T", "20000", "-d"],
            Some(&dir.join(NAME)),
        ),
        Manager::Builtin => builtin_stop(),
    }
}

/// Start the service when it is not running; a running daemon is left alone,
/// so its mount and transfers carry on. `pdfs service start`.
pub fn start() -> bool {
    if skip() {
        return false;
    }
    match manager() {
        Manager::Systemd => {
            ensure_definition();
            systemctl(&["start"])
        }
        _ if is_active() => true,
        _ => restart(),
    }
}

/// Restart the service now, or start it when it is not running. Used by a
/// front-end "Retry" action when the mount has failed.
pub fn restart() -> bool {
    if skip() {
        return false;
    }
    ensure_definition();
    match manager() {
        Manager::Systemd => systemctl(&["restart"]),
        Manager::Dinit => {
            dinit_push_environment();
            if is_active() {
                dinitctl(&["restart", NAME])
            } else {
                dinitctl(&["start", NAME])
            }
        }
        Manager::Runit(dir) => {
            let service = dir.join(NAME);
            wait_supervised(manager(), &service);
            // `restart` only signals a service that is down; `up` starts it.
            if is_active() {
                run_logged("sv", &["-w", "20", "restart"], Some(&service))
            } else {
                run_logged("sv", &["-w", "15", "up"], Some(&service))
            }
        }
        Manager::S6(dir) => {
            let service = dir.join(NAME);
            wait_supervised(manager(), &service);
            if is_active() {
                run_logged("s6-svc", &["-r"], Some(&service))
            } else {
                run_logged("s6-svc", &["-u"], Some(&service))
            }
        }
        Manager::Builtin => builtin_stop() && builtin_start(),
    }
}

/// Whether the daemon is running (or starting up), so a front-end can tell
/// "service still coming up" from "service is down".
pub fn is_active() -> bool {
    if skip() {
        return false;
    }
    match manager() {
        Manager::Systemd => systemctl_query(&["is-active"]),
        Manager::Dinit => dinitctl_query(&["is-started", NAME]),
        Manager::Runit(dir) => output("sv", &["status"], Some(&dir.join(NAME)))
            .is_some_and(|out| out.starts_with("run:")),
        Manager::S6(dir) => output("s6-svstat", &["-o", "up"], Some(&dir.join(NAME)))
            .is_some_and(|out| out.trim() == "true"),
        Manager::Builtin => builtin_running(),
    }
}

/// Whether the service has failed, letting a front-end show an actionable error
/// (with Retry) rather than an indefinite "connecting…" spinner. runit, s6 and
/// the builtin supervisor restart the daemon without limit and never call it
/// failed.
pub fn is_failed() -> bool {
    if skip() {
        return false;
    }
    match manager() {
        Manager::Systemd => systemctl_query(&["is-failed"]),
        Manager::Dinit => dinitctl_query(&["is-failed", NAME]),
        Manager::Runit(_) | Manager::S6(_) | Manager::Builtin => false,
    }
}

/// Whether the service starts on login, so the Settings page can render the
/// "Start on login" switch in its true state.
pub fn is_enabled() -> bool {
    if skip() {
        return false;
    }
    match manager() {
        Manager::Systemd => systemctl_query(&["is-enabled"]),
        Manager::Dinit => match dinit_boot_dir() {
            Some(dir) => dir.join(NAME).symlink_metadata().is_ok(),
            None => dinit_boot().is_some_and(|(_, text)| names_dependency(&text)),
        },
        Manager::Runit(dir) | Manager::S6(dir) => {
            let service = dir.join(NAME);
            service.join("run").exists() && !service.join("down").exists()
        }
        Manager::Builtin => {
            std::fs::read_to_string(autostart_path()).is_ok_and(|text| !autostart_turned_off(&text))
        }
    }
}

/// Whether a desktop entry in an autostart directory is switched off, which
/// desktops do with either key.
fn autostart_turned_off(entry: &str) -> bool {
    entry.lines().any(|line| {
        matches!(
            line.trim(),
            "Hidden=true" | "X-GNOME-Autostart-enabled=false"
        )
    })
}

/// Enable the service so it starts on future logins. Used by the Settings
/// "Start on login" switch; pairs with [`disable`].
///
/// systemd: `reenable` rather than `enable`: older installs were enabled
/// into `default.target.wants`, and a plain `enable` would add the new
/// `graphical-session.target.wants` link while leaving the old one to start the
/// unit too early. `reenable` drops every existing link and recreates them from
/// the current `[Install]` section.
pub fn enable() -> bool {
    if skip() {
        return false;
    }
    ensure_definition();
    match manager() {
        Manager::Systemd => systemctl(&["reenable"]),
        Manager::Dinit => match dinit_boot_dir() {
            Some(dir) => {
                let link = dir.join(NAME);
                if link.symlink_metadata().is_ok() {
                    return true;
                }
                let made = std::fs::create_dir_all(&dir)
                    .and_then(|()| std::os::unix::fs::symlink(dinit_service_path(), &link));
                logged(made, "link the dinit service into boot")
            }
            // No boot service with a waits-for.d directory to link into.
            // dinitctl enables the service in the running dinit (and starts
            // it), but cannot make that last past this login, so the answer is
            // whether the boot service already names it.
            None => {
                dinitctl_query(&["enable", NAME]);
                let enabled = is_enabled();
                if !enabled {
                    tracing::warn!(
                        "dinit's boot service has no waits-for.d directory, so {NAME} cannot be \
                         started on login from here; add `waits-for = {NAME}` to the boot service"
                    );
                }
                enabled
            }
        },
        Manager::Runit(dir) | Manager::S6(dir) => remove_if_exists(&dir.join(NAME).join("down")),
        Manager::Builtin => logged(
            write_ours(&autostart_path(), &autostart_text(), 0o644).map(|_| ()),
            "write the autostart entry",
        ),
    }
}

/// Stop starting the service on login, without stopping the running mount.
/// Used by the Settings "Start on login" switch turning off; the current
/// session stays mounted.
pub fn disable() -> bool {
    if skip() {
        return false;
    }
    match manager() {
        Manager::Systemd => systemctl(&["disable"]),
        Manager::Dinit => match dinit_boot_dir() {
            Some(dir) => remove_if_exists(&dir.join(NAME)),
            None => dinitctl(&["disable", NAME]),
        },
        Manager::Runit(dir) | Manager::S6(dir) => {
            let service = dir.join(NAME);
            if !service.is_dir() {
                return true;
            }
            logged(
                std::fs::write(service.join("down"), b""),
                "write the service's down file",
            )
        }
        Manager::Builtin => {
            let path = autostart_path();
            match std::fs::read_to_string(&path) {
                Ok(text) if is_ours(&text) => remove_if_exists(&path),
                // Someone else's entry: hide it the way desktops do.
                Ok(text) => logged(
                    std::fs::write(&path, format!("{}\nHidden=true\n", text.trim_end())),
                    "hide the autostart entry",
                ),
                Err(_) => true,
            }
        }
    }
}

/// Disable the service so it no longer starts on login, and stop it now.
/// Called on logout.
pub fn disable_stop() -> bool {
    if skip() {
        return false;
    }
    match manager() {
        Manager::Systemd => systemctl(&["disable", "--now"]),
        _ => {
            let disabled = disable();
            stop() && disabled
        }
    }
}

/// Rewrite the service definitions written earlier so they run this copy of
/// `pdfs`, without creating any. Gear Lever and Haul move an AppImage when they
/// integrate it, which would leave the service starting a path that is gone;
/// the app and the tray call this when they start. The running daemon keeps
/// going; the new path takes effect on its next start.
pub fn refresh() {
    if skip() {
        return;
    }
    if let Err(e) = ensure_tray_autostart() {
        tracing::warn!("cannot write the tray's autostart entry: {e}");
    }
    let exists = match manager() {
        Manager::Systemd => config_home().join("systemd/user").join(SERVICE).exists(),
        Manager::Dinit => dinit_service_path().exists(),
        Manager::Runit(dir) | Manager::S6(dir) => dir.join(NAME).exists(),
        Manager::Builtin => launch_script_path().exists() || autostart_path().exists(),
    };
    if exists {
        ensure_definition();
    }
}

/// The file the daemon's output goes to under every manager but systemd,
/// which keeps it in the journal.
pub fn log_path() -> PathBuf {
    state_home().join("proton-drive-linux").join("daemon.log")
}

/// The command that runs `pdfs`, without its arguments: inside an AppImage the
/// AppImage itself (the files inside move with every run), otherwise the
/// `pdfs` next to the running program, or `pdfs` from PATH.
pub fn pdfs_command() -> Vec<OsString> {
    program_argv("pdfs")
}

/// The AppImage this program runs from, if it runs from one. `APPIMAGE` alone
/// does not say so: every process an AppImage starts inherits it (a terminal,
/// an editor), so a `pdfs` from a package run in such a terminal would see the
/// other AppImage's. It counts only when this program lies inside `APPDIR`, the
/// AppImage's own mount.
pub fn appimage() -> Option<PathBuf> {
    appimage_of(
        std::env::var_os("APPIMAGE").map(PathBuf::from),
        std::env::var_os("APPDIR").map(PathBuf::from),
        &std::env::current_exe().ok()?,
    )
}

/// [`appimage`], given `APPIMAGE`, `APPDIR` and the running program.
fn appimage_of(appimage: Option<PathBuf>, appdir: Option<PathBuf>, exe: &Path) -> Option<PathBuf> {
    let appimage = appimage.filter(|p| p.is_file())?;
    let appdir = appdir
        .filter(|d| !d.as_os_str().is_empty())?
        .canonicalize()
        .ok()?;
    let exe = exe.canonicalize().ok()?;
    exe.starts_with(&appdir).then_some(appimage)
}

/// The command that runs the bundled program `name` (`pdfs`, `pdfs-app`,
/// `pdfs-tray`), without its arguments: see [`pdfs_command`].
fn program_argv(name: &str) -> Vec<OsString> {
    if let Some(appimage) = appimage() {
        return vec![appimage.into_os_string(), name.into()];
    }
    let sibling = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(name)))
        .filter(|p| p.is_file());
    vec![sibling.map_or_else(|| name.into(), PathBuf::into_os_string)]
}

/// The id of the Flatpak this program runs in, if it runs in one.
pub fn flatpak_id() -> Option<String> {
    if !Path::new("/.flatpak-info").exists() {
        return None;
    }
    std::env::var("FLATPAK_ID").ok().filter(|id| !id.is_empty())
}

/// [`program_argv`] for something outside this program's sandbox to run, such
/// as the desktop on login: it starts a Flatpak's programs through `flatpak`.
fn host_argv(name: &str) -> Vec<OsString> {
    host_argv_of(flatpak_id(), name)
}

fn host_argv_of(flatpak: Option<String>, name: &str) -> Vec<OsString> {
    match flatpak {
        Some(id) => vec![
            "flatpak".into(),
            "run".into(),
            format!("--command={name}").into(),
            id.into(),
        ],
        None => program_argv(name),
    }
}

/// A command that starts the bundled program `name` (`pdfs-app`, `pdfs-tray`)
/// as a process that may outlive this one. Inside an AppImage it goes through
/// the AppImage, which mounts itself afresh, from `/`: the binaries and the
/// working directory in this process's mount go away when the program that
/// made the mount exits. Otherwise the `name` next to the running program, or
/// `name` from PATH.
pub fn program(name: &str) -> Command {
    let argv = program_argv(name);
    let mut command = Command::new(&argv[0]);
    command.args(&argv[1..]);
    if appimage().is_some() {
        command.current_dir("/");
    }
    shed_appimage_fds(&mut command);
    command
}

/// Inside an AppImage, keep the runtime's descriptors out of the process
/// `command` starts. The type 2 runtime hands the program it runs its
/// keep-alive descriptors (the read end of a pipe, and fd 1023 open on its
/// mount) without close-on-exec, so a long-lived child, and the child's own
/// runtime after it, would keep this AppImage mounted, and its runtime alive,
/// long after this process exits. A child that goes through the AppImage mounts
/// it afresh, and nothing else needs them. They are marked close-on-exec rather
/// than closed, which leaves the standard library's own exec-error pipe
/// working. Outside an AppImage, `command` is left as it is.
pub fn shed_appimage_fds(command: &mut Command) -> &mut Command {
    if appimage().is_none() {
        return command;
    }
    // SAFETY: the closure runs between fork and exec, and calls only
    // async-signal-safe functions: close_range, fcntl, and getrlimit by way of
    // sysconf.
    unsafe {
        command.pre_exec(|| {
            #[cfg(target_os = "linux")]
            if libc::syscall(
                libc::SYS_close_range,
                3 as libc::c_uint,
                libc::c_uint::MAX,
                libc::CLOSE_RANGE_CLOEXEC,
            ) == 0
            {
                return Ok(());
            }
            // Before Linux 5.11: each descriptor the runtime could have left.
            let max = libc::sysconf(libc::_SC_OPEN_MAX);
            let max = if max <= 0 { 1024 } else { max.min(65_536) } as libc::c_int;
            for fd in 3..max {
                libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC);
            }
            Ok(())
        });
    }
    command
}

// ------------------------------------------------------------- definitions

/// Write (or refresh) the service definition for the manager in use.
fn ensure_definition() {
    let result = match manager() {
        Manager::Systemd => ensure_systemd_unit(),
        Manager::Dinit => {
            ensure_launch_script().and_then(|()| {
                match write_ours(&dinit_service_path(), &dinit_service_text(), 0o644)? {
                    // A loaded service keeps its old settings until reloaded.
                    Written::Updated => {
                        dinitctl_query(&["reload", NAME]);
                    }
                    Written::Unchanged | Written::Foreign => {}
                }
                Ok(())
            })
        }
        Manager::Runit(dir) | Manager::S6(dir) => {
            ensure_launch_script().and_then(|()| ensure_service_dir(manager(), dir))
        }
        Manager::Builtin => ensure_launch_script().and_then(|()| {
            // Keep an existing autostart entry pointing at the current path,
            // unless the desktop switched it off.
            let path = autostart_path();
            if std::fs::read_to_string(&path).is_ok_and(|text| !autostart_turned_off(&text)) {
                write_ours(&path, &autostart_text(), 0o644)?;
            }
            Ok(())
        }),
    };
    if let Err(e) = result {
        tracing::warn!(
            manager = manager().name(),
            "cannot write the service definition: {e}"
        );
    }
}

fn ensure_systemd_unit() -> std::io::Result<()> {
    let unit = config_home().join("systemd/user").join(SERVICE);
    let installed = data_home().join("systemd/user").join(SERVICE).exists()
        || SYSTEMD_UNIT_DIRS
            .iter()
            .any(|d| Path::new(d).join(SERVICE).exists());
    let ours = match std::fs::read_to_string(&unit) {
        Ok(text) if !is_ours(&text) => return Ok(()), // the user's own
        Ok(_) => true,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        Err(e) => return Err(e),
    };
    if installed {
        // A package (or install.sh) installed the unit. One written here
        // earlier, say by an AppImage, would keep overriding it: remove it, and
        // move "start on login" over to the installed one.
        if ours {
            let enabled = systemctl_query(&["is-enabled"]);
            std::fs::remove_file(&unit)?;
            run_quiet("systemctl", &["--user", "daemon-reload"], None);
            if enabled {
                systemctl(&["reenable"]);
            }
        }
        return Ok(());
    }
    if write_ours(&unit, &systemd_unit_text(), 0o644)? == Written::Updated {
        run_quiet("systemctl", &["--user", "daemon-reload"], None);
    }
    Ok(())
}

fn systemd_unit_text() -> String {
    let exec = daemon_argv()
        .iter()
        .map(|a| systemd_quote(&a.to_string_lossy()))
        .collect::<Vec<_>>()
        .join(" ");
    let mut text = format!("{MARKER}\n");
    for line in SYSTEMD_UNIT.lines() {
        if line.starts_with("ExecStart=") {
            text.push_str(&format!("ExecStart={exec}\n"));
        } else {
            text.push_str(line);
            text.push('\n');
        }
    }
    text
}

fn daemon_argv() -> Vec<OsString> {
    let mut argv = pdfs_command();
    argv.push("daemon".into());
    argv
}

/// The script dinit, runit, s6 and `pdfs supervise` run.
fn launch_script_path() -> PathBuf {
    data_home().join("proton-drive-linux").join("daemon.sh")
}

fn ensure_launch_script() -> std::io::Result<()> {
    write_ours(&launch_script_path(), &launch_script(), 0o755).map(|_| ())
}

/// The script that runs the daemon. Supervisors start it with a bare
/// environment, so it fills in what the daemon needs from the session (the home
/// directory, and the session bus for the keyring), rotates the log, and
/// replaces itself with `pdfs daemon`.
pub fn launch_script() -> String {
    let log = log_path();
    let exec = daemon_argv()
        .iter()
        .map(|a| shell_words::quote(&a.to_string_lossy()).into_owned())
        .collect::<Vec<_>>()
        .join(" ");
    format!(
        r#"#!/bin/sh
{MARKER}
# Runs the Proton Drive for Linux daemon for dinit, runit, s6 or `pdfs supervise`.
if [ -z "${{HOME:-}}" ]; then
    HOME=$(getent passwd "$(id -u)" | cut -d: -f6)
    export HOME
fi
if [ -z "${{XDG_RUNTIME_DIR:-}}" ] && [ -d "/run/user/$(id -u)" ]; then
    XDG_RUNTIME_DIR="/run/user/$(id -u)"
    export XDG_RUNTIME_DIR
fi
if [ -z "${{DBUS_SESSION_BUS_ADDRESS:-}}" ] && [ -S "${{XDG_RUNTIME_DIR:-/nonexistent}}/bus" ]; then
    DBUS_SESSION_BUS_ADDRESS="unix:path=$XDG_RUNTIME_DIR/bus"
    export DBUS_SESSION_BUS_ADDRESS
fi
log={log}
mkdir -p "$(dirname "$log")"
if [ -f "$log" ] && [ "$(wc -c < "$log")" -gt {LOG_ROTATE_BYTES} ]; then
    mv -f "$log" "$log.old"
fi
exec {exec} >>"$log" 2>&1
"#,
        log = shell_words::quote(&log.to_string_lossy()),
    )
}

fn dinit_service_path() -> PathBuf {
    config_home().join("dinit.d").join(NAME)
}

fn dinit_service_text() -> String {
    format!(
        "{MARKER}
# The Proton Drive for Linux daemon, which mounts ~/ProtonDrive. Its output
# goes to {log}.
type = process
command = /bin/sh {script}
restart = true
restart-delay = {delay}
restart-limit-count = 0
smooth-recovery = true
stop-timeout = {stop}
",
        log = log_path().display(),
        script = dinit_quote(&launch_script_path().to_string_lossy()),
        delay = RESTART_DELAY.as_secs(),
        stop = STOP_TIMEOUT.as_secs(),
    )
}

/// The user's dinit `boot` service: the directory its description is in, and
/// the description.
fn dinit_boot() -> Option<(PathBuf, String)> {
    std::iter::once(config_home().join("dinit.d"))
        .chain(DINIT_SYSTEM_DIRS.iter().map(PathBuf::from))
        .find_map(|dir| {
            let text = std::fs::read_to_string(dir.join("boot")).ok()?;
            Some((dir, text))
        })
}

/// The waits-for.d directory of the user's dinit `boot` service, where a link
/// starts a service on login.
fn dinit_boot_dir() -> Option<PathBuf> {
    let (dir, text) = dinit_boot()?;
    waits_for_dir(&text).map(|d| dir.join(d))
}

/// The values of `key` in a dinit service description.
fn dinit_setting<'a>(description: &'a str, key: &'a str) -> impl Iterator<Item = &'a str> + 'a {
    description.lines().filter_map(move |line| {
        let line = line.split('#').next().unwrap_or("").trim();
        let value = line.strip_prefix(key)?.trim_start();
        let value = value
            .strip_prefix(':')
            .or_else(|| value.strip_prefix('='))?
            .trim()
            .trim_matches('"');
        (!value.is_empty()).then_some(value)
    })
}

/// The `waits-for.d` setting of a dinit service description.
fn waits_for_dir(description: &str) -> Option<String> {
    dinit_setting(description, "waits-for.d")
        .next()
        .map(str::to_string)
}

/// Whether a dinit service description starts [`NAME`] with it, without a
/// `waits-for.d` directory: a `waits-for`, `depends-on` or `depends-ms` line
/// the user wrote.
fn names_dependency(description: &str) -> bool {
    ["waits-for", "depends-on", "depends-ms"]
        .iter()
        .any(|key| dinit_setting(description, key).any(|v| v == NAME))
}

/// The service directory for runit and s6: a `run` script that starts the
/// launch script. It is built under a dot name the scanners ignore and renamed
/// into place, starting with a `down` file so it only runs when asked to.
fn ensure_service_dir(manager: &Manager, scandir: &Path) -> std::io::Result<()> {
    let service = scandir.join(NAME);
    let run = format!(
        "#!/bin/sh\n{MARKER}\nexec /bin/sh {} 2>&1\n",
        shell_words::quote(&launch_script_path().to_string_lossy())
    );
    if service.is_dir() {
        write_ours(&service.join("run"), &run, 0o755)?;
        return Ok(());
    }
    let staging = scandir.join(format!(".{NAME}.new"));
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging)?;
    std::fs::write(staging.join("down"), b"")?;
    write_ours(&staging.join("run"), &run, 0o755)?;
    std::fs::rename(&staging, &service)?;
    if let Manager::S6(_) = manager {
        // s6-svscan only scans on its timer or when told to.
        run_quiet("s6-svscanctl", &["-a"], Some(scandir));
    }
    Ok(())
}

/// Wait for runit or s6 to pick up a new service directory, so the control
/// commands that follow have a supervisor to talk to. runsvdir scans every
/// five seconds.
fn wait_supervised(manager: &Manager, service: &Path) {
    let ready = || match manager {
        Manager::Runit(_) => service.join("supervise/ok").exists(),
        Manager::S6(_) => run_quiet("s6-svok", &[], Some(service)),
        _ => true,
    };
    let deadline = Instant::now() + Duration::from_secs(8);
    while !ready() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// The user's autostart directory. A Flatpak has its own `XDG_CONFIG_HOME`,
/// which the desktop does not look in.
fn autostart_dir() -> PathBuf {
    let config = match flatpak_id() {
        Some(_) => xdg("HOST_XDG_CONFIG_HOME", ".config"),
        None => config_home(),
    };
    config.join("autostart")
}

fn autostart_path() -> PathBuf {
    autostart_dir().join("io.narl.proton-drive-linux-daemon.desktop")
}

fn autostart_text() -> String {
    let mut argv = host_argv("pdfs");
    argv.push("supervise".into());
    let exec = desktop_exec(&argv);
    format!(
        "{MARKER}
[Desktop Entry]
Type=Application
Name=Proton Drive for Linux (background service)
Comment=Mounts Proton Drive and keeps it in sync (unofficial client)
{exec}
Icon=io.narl.proton-drive-linux
Terminal=false
NoDisplay=true
X-GNOME-Autostart-enabled=true
"
    )
}

/// The tray's autostart entry, by the name packages install it under in
/// `/etc/xdg/autostart`, which one in the user's directory overrides.
const TRAY_AUTOSTART: &str = "io.narl.proton-drive-linux-tray.desktop";

/// Start the tray on login when nothing installed an entry for it. Packages and
/// the tarball install one system-wide; an AppImage or a Flatpak cannot, so
/// inside one an entry that starts the tray through it is written to the user's
/// autostart directory, and refreshed when an AppImage moves. Outside both, an
/// entry written earlier is removed once an installed one exists, which it
/// would otherwise override. The tray reads whether the user hid it from its
/// own settings, so the entry need not.
fn ensure_tray_autostart() -> std::io::Result<()> {
    let path = autostart_dir().join(TRAY_AUTOSTART);
    if appimage().is_none() && flatpak_id().is_none() {
        let installed = config_dirs()
            .iter()
            .any(|d| d.join("autostart").join(TRAY_AUTOSTART).exists());
        if installed && std::fs::read_to_string(&path).is_ok_and(|text| is_ours(&text)) {
            std::fs::remove_file(&path)?;
        }
        return Ok(());
    }
    // An entry the desktop switched off stays off.
    if std::fs::read_to_string(&path).is_ok_and(|text| autostart_turned_off(&text)) {
        return Ok(());
    }
    write_ours(&path, &tray_autostart_text(), 0o644).map(|_| ())
}

fn tray_autostart_text() -> String {
    let exec = desktop_exec(&host_argv("pdfs-tray"));
    format!(
        "{MARKER}
[Desktop Entry]
Type=Application
Name=Proton Drive for Linux (Tray)
Comment=Proton Drive status and quick actions (unofficial client)
{exec}
Icon=io.narl.proton-drive-linux
Terminal=false
NoDisplay=true
X-GNOME-Autostart-enabled=true
"
    )
}

// ---------------------------------------------------------------- detection

/// The control socket of the user's dinit, where `dinitctl --user` looks.
fn dinit_socket() -> Option<PathBuf> {
    let candidates = [
        std::env::var_os("XDG_RUNTIME_DIR")
            .filter(|d| !d.is_empty())
            .map(|d| PathBuf::from(d).join("dinitctl")),
        home().map(|h| h.join(".dinitctl")),
    ];
    candidates.into_iter().flatten().find(|p| {
        use std::os::unix::fs::FileTypeExt as _;
        p.metadata().is_ok_and(|m| m.file_type().is_socket())
    })
}

/// The directory the user's runsvdir supervises.
fn runit_dir() -> Option<PathBuf> {
    let configured = [SERVICE_DIR_ENV, "SVDIR"]
        .iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .find(|d| d.is_dir());
    configured.or_else(|| {
        own_processes("runsvdir")
            .into_iter()
            .find_map(|(pid, args)| {
                // runsvdir [-P] dir [log]
                let dir = args.iter().find(|a| !a.starts_with('-'))?;
                resolve_against_cwd(pid, dir)
            })
    })
}

/// The scan directory of the user's s6-svscan.
fn s6_scandir() -> Option<PathBuf> {
    let configured = std::env::var_os(SERVICE_DIR_ENV)
        .map(PathBuf::from)
        .filter(|d| d.is_dir());
    configured.or_else(|| {
        own_processes("s6-svscan")
            .into_iter()
            .find_map(|(pid, args)| match s6_scandir_arg(&args) {
                Some(dir) => resolve_against_cwd(pid, &dir),
                // Without an argument, s6-svscan scans its working directory.
                None => std::fs::read_link(format!("/proc/{pid}/cwd")).ok(),
            })
    })
}

/// The directory argument of an s6-svscan command line (without argv[0]).
fn s6_scandir_arg(args: &[String]) -> Option<String> {
    let mut dir = None;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            // Options whose value can be the next argument.
            "-c" | "-C" | "-L" | "-t" | "-d" | "-X" => {
                args.next();
            }
            a if a.starts_with('-') => {}
            a => dir = Some(a.to_string()),
        }
    }
    dir
}

fn resolve_against_cwd(pid: u32, dir: &str) -> Option<PathBuf> {
    let path = Path::new(dir);
    let path = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::fs::read_link(format!("/proc/{pid}/cwd"))
            .ok()?
            .join(path)
    };
    path.is_dir().then_some(path)
}

/// This user's processes named `name`, with their arguments after argv[0].
fn own_processes(name: &str) -> Vec<(u32, Vec<String>)> {
    use std::os::unix::fs::MetadataExt as _;
    let uid = unsafe { libc::getuid() };
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for entry in entries.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|s| s.parse::<u32>().ok())
        else {
            continue;
        };
        if !entry.metadata().is_ok_and(|m| m.uid() == uid) {
            continue;
        }
        let Ok(cmdline) = std::fs::read(entry.path().join("cmdline")) else {
            continue;
        };
        let mut argv = cmdline
            .split(|b| *b == 0)
            .filter(|a| !a.is_empty())
            .map(|a| String::from_utf8_lossy(a).into_owned());
        let Some(argv0) = argv.next() else { continue };
        if Path::new(&argv0).file_name().is_some_and(|n| n == name) {
            found.push((pid, argv.collect()));
        }
    }
    found.sort();
    found
}

// ------------------------------------------------------- builtin supervisor

/// Lock file of the running `pdfs supervise`; holds its process id.
fn supervisor_lock_path() -> PathBuf {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(cache_home);
    dir.join("proton-drive-linux").join("supervise.lock")
}

/// A file that asks the running `pdfs supervise` to stop, see [`builtin_stop`].
fn supervisor_stop_path() -> PathBuf {
    supervisor_lock_path().with_file_name("supervise.stop")
}

/// Whether `pdfs supervise` runs: it holds an exclusive lock on its lock file
/// for as long as it lives, which a stale process id cannot fake.
fn builtin_running() -> bool {
    let Ok(file) = std::fs::File::open(supervisor_lock_path()) else {
        return false;
    };
    use std::os::fd::AsRawFd as _;
    // Closing the file drops a lock this took.
    (unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_SH | libc::LOCK_NB) }) != 0
}

fn builtin_start() -> bool {
    if builtin_running() {
        return true;
    }
    if let Err(e) = ensure_launch_script() {
        tracing::warn!("cannot write the daemon's launch script: {e}");
        return false;
    }
    let argv = pdfs_command();
    let mut command = Command::new(&argv[0]);
    command
        .args(&argv[1..])
        .arg("supervise")
        // Not the caller's directory: inside an AppImage the app runs from its
        // own mount, which the supervisor would hold busy, or lose when the app
        // exits.
        .current_dir("/")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // Its own session, so closing the terminal or the app that started it
    // does not take it down.
    unsafe {
        command.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    // Or the supervisor, and the daemon's runtime after it, would keep this
    // process's AppImage mounted, and its runtime alive, until `service stop`.
    shed_appimage_fds(&mut command);
    match command.spawn() {
        Ok(mut child) => {
            // Reap it if it exits while this process still runs.
            std::thread::spawn(move || child.wait());
        }
        Err(e) => {
            tracing::warn!("cannot start pdfs supervise: {e}");
            return false;
        }
    }
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        if builtin_running() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    tracing::warn!("pdfs supervise did not start");
    false
}

fn builtin_stop() -> bool {
    if !builtin_running() {
        return true;
    }
    // Every run of a Flatpak has process ids of its own, so the one in the
    // lock file may be another process here, or this one. Its runs share the
    // lock file's directory.
    if flatpak_id().is_some() {
        if !logged(
            std::fs::write(supervisor_stop_path(), b""),
            "ask pdfs supervise to stop",
        ) {
            return false;
        }
        return builtin_stopped();
    }
    let pid = std::fs::read_to_string(supervisor_lock_path())
        .ok()
        .and_then(|s| s.trim().parse::<libc::pid_t>().ok());
    let Some(pid) = pid.filter(|p| *p > 0) else {
        tracing::warn!("pdfs supervise runs, but its lock file names no process");
        return false;
    };
    unsafe { libc::kill(pid, libc::SIGTERM) };
    builtin_stopped()
}

/// Wait for `pdfs supervise` to end after it was asked to.
fn builtin_stopped() -> bool {
    let deadline = Instant::now() + STOP_TIMEOUT + Duration::from_secs(5);
    while Instant::now() < deadline {
        if !builtin_running() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    tracing::warn!("pdfs supervise did not stop");
    false
}

static STOP_REQUESTED: AtomicBool = AtomicBool::new(false);

/// Whether a signal or the file of [`supervisor_stop_path`] asked the
/// supervisor to stop.
fn stop_requested() -> bool {
    STOP_REQUESTED.load(Ordering::SeqCst) || supervisor_stop_path().exists()
}

extern "C" fn request_stop(_: libc::c_int) {
    STOP_REQUESTED.store(true, Ordering::SeqCst);
}

/// Run the daemon and start it again whenever it exits, until SIGTERM, SIGINT
/// or SIGHUP, which are passed on to it. This is `pdfs supervise`, the service
/// manager for systems without one for user services (sysvinit, or none
/// running for the user). Returns at once when another one runs.
pub fn supervise() -> std::io::Result<()> {
    use std::os::fd::AsRawFd as _;
    let lock_path = supervisor_lock_path();
    if let Some(dir) = lock_path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut lock = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(&lock_path)?;
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        let mut pid = String::new();
        let _ = lock.read_to_string(&mut pid);
        eprintln!("pdfs supervise already runs (process {})", pid.trim());
        return Ok(());
    }
    // Left by a supervisor that was killed before it saw the request.
    remove_if_exists(&supervisor_stop_path());
    lock.set_len(0)?;
    lock.rewind()?;
    writeln!(lock, "{}", std::process::id())?;

    for signal in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
        unsafe {
            libc::signal(
                signal,
                request_stop as extern "C" fn(libc::c_int) as libc::sighandler_t,
            )
        };
    }
    ensure_launch_script()?;
    let script = launch_script_path();
    while !stop_requested() {
        let mut child = match Command::new("/bin/sh")
            .arg(&script)
            .stdin(Stdio::null())
            .spawn()
        {
            Ok(child) => child,
            Err(e) => {
                tracing::warn!("cannot start the daemon: {e}");
                pause(RESTART_DELAY);
                continue;
            }
        };
        let status = loop {
            if stop_requested() {
                unsafe { libc::kill(child.id() as libc::pid_t, libc::SIGTERM) };
                let deadline = Instant::now() + STOP_TIMEOUT;
                while Instant::now() < deadline {
                    if child.try_wait()?.is_some() {
                        return Ok(());
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                tracing::warn!("the daemon did not stop in time; killing it");
                let _ = child.kill();
                let _ = child.wait();
                return Ok(());
            }
            if let Some(status) = child.try_wait()? {
                break status;
            }
            std::thread::sleep(Duration::from_millis(200));
        };
        tracing::warn!(%status, "the daemon exited; starting it again in {}s", RESTART_DELAY.as_secs());
        pause(RESTART_DELAY);
    }
    Ok(())
}

/// Sleep, returning early when a stop is requested.
fn pause(duration: Duration) {
    let deadline = Instant::now() + duration;
    while Instant::now() < deadline && !stop_requested() {
        std::thread::sleep(Duration::from_millis(100));
    }
}

// ----------------------------------------------------------------- helpers

/// Calls for a named [`crate::config::instance`] do nothing, so a test
/// account never touches the user's own daemon.
fn skip() -> bool {
    if crate::config::instance().is_some() {
        tracing::debug!("not controlling the service for a named instance");
        return true;
    }
    false
}

/// Run one `systemctl --user <args> proton-drive.service`, returning whether it
/// succeeded. Failures are logged.
fn systemctl(args: &[&str]) -> bool {
    let mut full = vec!["--user"];
    full.extend_from_slice(args);
    full.push(SERVICE);
    run_logged("systemctl", &full, None)
}

/// Like [`systemctl`] but treats a non-zero exit as a plain `false` answer
/// rather than a failure to log. For query verbs (`is-active`, `is-failed`)
/// where "no" is the normal, expected result.
fn systemctl_query(args: &[&str]) -> bool {
    let mut full = vec!["--user"];
    full.extend_from_slice(args);
    full.push(SERVICE);
    run_quiet("systemctl", &full, None)
}

fn dinitctl(args: &[&str]) -> bool {
    let mut full = vec!["--user", "--quiet"];
    full.extend_from_slice(args);
    run_logged("dinitctl", &full, None)
}

fn dinitctl_query(args: &[&str]) -> bool {
    let mut full = vec!["--user", "--quiet"];
    full.extend_from_slice(args);
    run_quiet("dinitctl", &full, None)
}

/// Hand the session's display and bus to the user's dinit, which services
/// started from then on inherit; a dinit started before the desktop has none
/// of them. The keyring may need them to show its unlock prompt.
fn dinit_push_environment() {
    let vars: Vec<String> = [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "XAUTHORITY",
        "DBUS_SESSION_BUS_ADDRESS",
        "XDG_CURRENT_DESKTOP",
        "XDG_SESSION_TYPE",
    ]
    .iter()
    .filter_map(|name| {
        std::env::var(name)
            .ok()
            .filter(|v| !v.is_empty())
            .map(|v| format!("{name}={v}"))
    })
    .collect();
    if !vars.is_empty() {
        let mut args = vec!["setenv"];
        args.extend(vars.iter().map(String::as_str));
        dinitctl_query(&args);
    }
}

fn run_logged(program: &str, args: &[&str], path: Option<&Path>) -> bool {
    let ok = command(program, args, path)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if !ok {
        tracing::warn!(program, args = ?args, path = ?path, "service command failed");
    }
    ok
}

fn run_quiet(program: &str, args: &[&str], path: Option<&Path>) -> bool {
    command(program, args, path)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn output(program: &str, args: &[&str], path: Option<&Path>) -> Option<String> {
    let out = command(program, args, path)
        .stderr(Stdio::null())
        .output()
        .ok()?;
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn command(program: &str, args: &[&str], path: Option<&Path>) -> Command {
    let mut command = Command::new(program);
    command.args(args);
    if let Some(path) = path {
        command.arg(path);
    }
    command.stdin(Stdio::null());
    command
}

fn logged(result: std::io::Result<()>, what: &str) -> bool {
    match result {
        Ok(()) => true,
        Err(e) => {
            tracing::warn!("cannot {what}: {e}");
            false
        }
    }
}

fn remove_if_exists(path: &Path) -> bool {
    match std::fs::remove_file(path) {
        Ok(()) => true,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => true,
        Err(e) => {
            tracing::warn!(path = %path.display(), "cannot remove: {e}");
            false
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Written {
    Unchanged,
    Updated,
    /// The file exists without [`MARKER`]; it was left alone.
    Foreign,
}

fn is_ours(text: &str) -> bool {
    text.lines().any(|line| line == MARKER)
}

/// Write `text` to `path` (atomically, with `mode`) unless the file is there
/// already with that text, or is someone else's.
fn write_ours(path: &Path, text: &str, mode: u32) -> std::io::Result<Written> {
    match std::fs::read(path) {
        Ok(old) if old == text.as_bytes() => return Ok(Written::Unchanged),
        Ok(old) if !is_ours(&String::from_utf8_lossy(&old)) => return Ok(Written::Foreign),
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    let dir = path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join(format!(
        ".{}.tmp{}",
        path.file_name()
            .map(|n| n.to_string_lossy())
            .unwrap_or_default(),
        std::process::id()
    ));
    std::fs::write(&tmp, text)?;
    std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(mode))?;
    std::fs::rename(&tmp, path)?;
    Ok(Written::Updated)
}

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
}

fn xdg(var: &str, fallback: &str) -> PathBuf {
    std::env::var_os(var)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home().unwrap_or_else(|| PathBuf::from("/")).join(fallback))
}

/// `$XDG_CONFIG_DIRS`, where packages install autostart entries.
fn config_dirs() -> Vec<PathBuf> {
    let dirs: Vec<PathBuf> = std::env::var_os("XDG_CONFIG_DIRS")
        .map(|v| {
            std::env::split_paths(&v)
                .filter(|p| p.is_absolute())
                .collect()
        })
        .unwrap_or_default();
    if dirs.is_empty() {
        vec![PathBuf::from("/etc/xdg")]
    } else {
        dirs
    }
}

fn config_home() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config")
}

fn data_home() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share")
}

fn state_home() -> PathBuf {
    xdg("XDG_STATE_HOME", ".local/state")
}

fn cache_home() -> PathBuf {
    xdg("XDG_CACHE_HOME", ".cache")
}

/// One `ExecStart=` argument: quoted, with systemd's specifiers and variables
/// escaped.
fn systemd_quote(arg: &str) -> String {
    let escaped = arg
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('%', "%%")
        .replace('$', "$$");
    format!("\"{escaped}\"")
}

/// One argument of a dinit `command`: quoted, with variable substitution
/// escaped.
fn dinit_quote(arg: &str) -> String {
    let escaped = arg
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('$', "$$");
    format!("\"{escaped}\"")
}

/// The `TryExec=` and `Exec=` lines of an autostart entry that runs `argv`.
/// `TryExec` names the program, so the desktop skips an entry whose program is
/// gone, such as an AppImage deleted without installing a package, instead of
/// failing to start it on every login.
fn desktop_exec(argv: &[OsString]) -> String {
    let try_exec = argv
        .first()
        .map(|a| a.to_string_lossy().replace('\\', "\\\\"))
        .unwrap_or_default();
    let exec = argv
        .iter()
        .map(|a| desktop_quote(&a.to_string_lossy()))
        .collect::<Vec<_>>()
        .join(" ");
    format!("TryExec={try_exec}\nExec={exec}")
}

/// One argument of a desktop entry's `Exec`: quoted per the Desktop Entry
/// specification, then escaped as a string value, with field codes escaped.
fn desktop_quote(arg: &str) -> String {
    let mut quoted = String::from("\"");
    for c in arg.chars() {
        if matches!(c, '"' | '`' | '$' | '\\') {
            quoted.push('\\');
        }
        quoted.push(c);
    }
    quoted.push('"');
    quoted.replace('\\', "\\\\").replace('%', "%%")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flatpaks_autostart_entry_runs_it_through_flatpak() {
        let argv = host_argv_of(Some("org.example.App".to_string()), "pdfs-tray");
        assert_eq!(
            desktop_exec(&argv),
            "TryExec=flatpak\nExec=\"flatpak\" \"run\" \"--command=pdfs-tray\" \"org.example.App\""
        );
        assert_eq!(host_argv_of(None, "pdfs-tray"), program_argv("pdfs-tray"));
    }

    #[test]
    fn systemd_quoting_escapes_specifiers_and_variables() {
        assert_eq!(
            systemd_quote("/home/a b/x%y$z\"q"),
            r#""/home/a b/x%%y$$z\"q""#
        );
    }

    #[test]
    fn dinit_quoting_escapes_variables() {
        assert_eq!(dinit_quote("/a b/$HOME\\x"), r#""/a b/$$HOME\\x""#);
    }

    #[test]
    fn desktop_quoting_follows_the_spec() {
        assert_eq!(desktop_quote("/a b/c"), r#""/a b/c""#);
        assert_eq!(desktop_quote("/x$y"), r#""/x\\$y""#);
        assert_eq!(desktop_quote("100%"), r#""100%%""#);
    }

    #[test]
    fn waits_for_dir_reads_both_separators() {
        assert_eq!(
            waits_for_dir("type = internal\nwaits-for.d: ./boot.d/\n").as_deref(),
            Some("./boot.d/")
        );
        assert_eq!(
            waits_for_dir("waits-for.d = \"boot.d\" # links\n").as_deref(),
            Some("boot.d")
        );
        assert_eq!(waits_for_dir("type = internal\n"), None);
    }

    #[test]
    fn s6_scandir_skips_option_values() {
        let args = |s: &str| s.split_whitespace().map(String::from).collect::<Vec<_>>();
        assert_eq!(
            s6_scandir_arg(&args("-c 500 -t5000 /home/u/service")).as_deref(),
            Some("/home/u/service")
        );
        assert_eq!(s6_scandir_arg(&args("-c 500")), None);
    }

    #[test]
    fn appimage_counts_only_for_a_program_inside_its_mount() {
        let dir = std::env::temp_dir().join(format!("pdfs-appimage-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mount = dir.join("mount");
        let other = dir.join("usr/bin");
        std::fs::create_dir_all(mount.join("usr/bin")).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        let image = dir.join("Proton.AppImage");
        for f in [&image, &mount.join("usr/bin/pdfs"), &other.join("pdfs")] {
            std::fs::write(f, b"").unwrap();
        }
        let inside = mount.join("usr/bin/pdfs");
        assert_eq!(
            appimage_of(Some(image.clone()), Some(mount.clone()), &inside),
            Some(image.clone())
        );
        // A packaged pdfs run from a terminal some other AppImage started.
        assert_eq!(
            appimage_of(
                Some(image.clone()),
                Some(mount.clone()),
                &other.join("pdfs")
            ),
            None
        );
        assert_eq!(appimage_of(Some(image.clone()), None, &inside), None);
        assert_eq!(
            appimage_of(Some(dir.join("gone.AppImage")), Some(mount), &inside),
            None
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dinit_dependencies_are_read_from_the_boot_service() {
        assert!(names_dependency(&format!(
            "type = internal\nwaits-for = {NAME}\n"
        )));
        assert!(names_dependency(&format!(
            "depends-ms: \"{NAME}\" # mount\n"
        )));
        assert!(!names_dependency(&format!("waits-for = {NAME}-other\n")));
        assert!(!names_dependency(&format!("# waits-for = {NAME}\n")));
        assert!(!names_dependency(&format!("waits-for.d = {NAME}\n")));
    }

    #[test]
    fn autostart_is_off_by_either_key() {
        assert!(!autostart_turned_off(
            "[Desktop Entry]\nX-GNOME-Autostart-enabled=true\n"
        ));
        assert!(autostart_turned_off("[Desktop Entry]\nHidden=true\n"));
        assert!(autostart_turned_off(
            "[Desktop Entry]\nX-GNOME-Autostart-enabled=false\n"
        ));
    }

    #[test]
    fn tray_autostart_runs_the_tray() {
        let text = tray_autostart_text();
        assert!(text.starts_with(MARKER));
        assert!(
            text.lines()
                .any(|l| l.starts_with("Exec=") && l.contains("pdfs-tray"))
        );
        assert!(!autostart_turned_off(&text));
    }

    #[test]
    fn autostart_entries_try_their_program() {
        let argv: Vec<OsString> =
            vec!["/home/a b/Proton Drive.AppImage".into(), "pdfs-tray".into()];
        assert_eq!(
            desktop_exec(&argv),
            "TryExec=/home/a b/Proton Drive.AppImage\n\
             Exec=\"/home/a b/Proton Drive.AppImage\" \"pdfs-tray\""
        );
        for text in [autostart_text(), tray_autostart_text()] {
            assert_eq!(
                text.lines().filter(|l| l.starts_with("TryExec=")).count(),
                1
            );
        }
    }

    #[test]
    fn systemd_unit_runs_the_command() {
        let text = systemd_unit_text();
        assert!(text.starts_with(MARKER));
        assert!(text.lines().any(|l| l == "SyslogIdentifier=pdfs"));
        assert_eq!(
            text.lines().filter(|l| l.starts_with("ExecStart=")).count(),
            1
        );
        assert!(
            text.lines()
                .any(|l| l.starts_with("ExecStart=") && l.ends_with(" \"daemon\""))
        );
    }

    #[test]
    fn write_ours_leaves_foreign_files_alone() {
        let dir = std::env::temp_dir().join(format!("pdfs-service-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("unit");
        assert_eq!(
            write_ours(&path, &format!("{MARKER}\na\n"), 0o644).unwrap(),
            Written::Updated
        );
        assert_eq!(
            write_ours(&path, &format!("{MARKER}\na\n"), 0o644).unwrap(),
            Written::Unchanged
        );
        assert_eq!(
            write_ours(&path, &format!("{MARKER}\nb\n"), 0o644).unwrap(),
            Written::Updated
        );
        std::fs::write(&path, "mine\n").unwrap();
        assert_eq!(
            write_ours(&path, &format!("{MARKER}\nc\n"), 0o644).unwrap(),
            Written::Foreign
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "mine\n");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
