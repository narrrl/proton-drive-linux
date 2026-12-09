//! Talking to a running `pdfs-tray`.
//!
//! The tray binds [`AppDirs::tray_socket`] to keep a single instance. The same
//! socket takes two commands: [`QUIT`], so the desktop app can take the icon
//! away when the user hides it or stops Proton Drive, and [`RELOAD`], so a
//! change to the tray's settings shows without a restart.

#[cfg(unix)]
use std::io::Write;
#[cfg(unix)]
use std::os::unix::net::UnixStream;

#[cfg(unix)]
use crate::config::AppDirs;

/// The line that asks the tray to exit.
pub const QUIT: &str = "quit";

/// The line that asks the tray to read its settings from the config again.
pub const RELOAD: &str = "reload";

/// Ask a running tray to exit. False when no tray answers.
#[cfg(unix)]
pub fn quit(dirs: &AppDirs) -> bool {
    send(dirs, QUIT)
}

/// Ask a running tray to read its settings again. False when no tray answers.
#[cfg(unix)]
pub fn reload(dirs: &AppDirs) -> bool {
    send(dirs, RELOAD)
}

#[cfg(unix)]
fn send(dirs: &AppDirs, command: &str) -> bool {
    UnixStream::connect(dirs.tray_socket())
        .and_then(|mut stream| stream.write_all(format!("{command}\n").as_bytes()))
        .is_ok()
}
