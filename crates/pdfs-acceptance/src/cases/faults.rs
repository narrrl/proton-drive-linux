//! Faults injected into the run's own daemon: it is frozen with SIGSTOP past
//! the SDK's 30 s request timeout, so the requests in flight come back as
//! lost answers when it thaws, the way they do on a dropped link.

use std::fs;
use std::time::{Duration, Instant};

use anyhow::Result;

use super::regressions::{conflict_copies, describe_uploads};
use crate::case::{Ctx, skip};
use crate::daemon::Daemon;
use crate::util::{MIB, check_bytes, pattern, read, write_durable};

/// Past the SDK's request timeout (30 s), so every request in flight when the
/// daemon froze times out once it runs again.
const FREEZE: Duration = Duration::from_secs(40);

/// The daemon frozen until this is dropped. A suite that dies with the
/// daemon stopped would leave the mount hanging for everything on it.
struct Frozen<'a>(&'a Daemon);

impl<'a> Frozen<'a> {
    fn new(daemon: &'a Daemon) -> Result<Self> {
        if daemon.pid().is_none() {
            return Err(skip(
                "the daemon is not a child of this run, so it cannot be frozen",
            ));
        }
        daemon.signal(libc::SIGSTOP)?;
        Ok(Self(daemon))
    }
}

impl Drop for Frozen<'_> {
    fn drop(&mut self) {
        let _ = self.0.signal(libc::SIGCONT);
    }
}

fn uploading(daemon: &Daemon, name: &str) -> Result<Vec<serde_json::Value>> {
    let transfers = daemon.json(&["transfers"])?;
    Ok(transfers["items"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|i| i["direction"] == "Upload" && i["name"] == name)
        .collect())
}

/// A write right after an upload whose answer was lost is no conflict copy
/// (B320).
///
/// The daemon is frozen while the first upload is on the wire. When it
/// thaws, the upload's request has timed out though Drive may well have
/// kept the bytes; the file is written again at once, before the retry.
pub fn b320_write_after_lost_answer(ctx: &mut Ctx) -> Result<()> {
    let daemon =
        ctx.require_mount("a mirror folder uploads in its own passes, not through the drain")?;
    let name = "b320 lost answer.bin";
    let path = ctx.path(name);
    let first = pattern(24 * MIB + 320, "b320-first");
    write_durable(&path, &first)?;
    let deadline = Instant::now() + Duration::from_secs(60);
    let seen = loop {
        let items = uploading(&daemon, name)?;
        if items
            .iter()
            .any(|i| i["bytes_completed"].as_u64().unwrap_or(0) > 0)
        {
            break items;
        }
        if Instant::now() >= deadline {
            return Err(skip(
                "the upload was never seen on the wire, so there was no answer to lose",
            ));
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    ctx.info(format!(
        "froze the daemon for {}s during an upload: {}",
        FREEZE.as_secs(),
        describe_uploads(&seen)
    ));
    {
        let _frozen = Frozen::new(&daemon)?;
        std::thread::sleep(FREEZE);
    }
    let second = pattern(MIB + 321, "b320-second");
    write_durable(&path, &second)?;
    daemon.wait_for_queue()?;
    std::thread::sleep(Duration::from_secs(3));
    daemon.wait_for_queue()?;
    check_bytes(
        &read(&path)?,
        &second,
        &format!("{name} after the thaw and the rewrite"),
    )?;
    let conflicts = conflict_copies(&ctx.root);
    check!(
        conflicts.is_empty(),
        "a write after a lost answer made conflict copies: {conflicts:?}"
    );
    Ok(())
}

/// A file written while the daemon is frozen lands once it runs again.
///
/// The write blocks in the kernel until the daemon answers. Nothing about it
/// may be lost to the requests that timed out meanwhile.
pub fn write_while_frozen(ctx: &mut Ctx) -> Result<()> {
    let daemon = ctx.require_mount("a write into a mirror folder does not wait for the daemon")?;
    let path = ctx.path("written while frozen.bin");
    let payload = pattern(3 * MIB + 7, "frozen");
    daemon.wait_for_queue()?;
    let writer = {
        let _frozen = Frozen::new(&daemon)?;
        let (target, data) = (path.clone(), payload.clone());
        let writer = std::thread::spawn(move || write_durable(&target, &data));
        std::thread::sleep(FREEZE);
        writer
    };
    writer
        .join()
        .map_err(|_| anyhow::anyhow!("the writer panicked"))??;
    daemon.wait_for_queue()?;
    daemon.command(&["refresh", &ctx.root.to_string_lossy()])?;
    let size = sys!(fs::symlink_metadata(&path))?.len();
    check!(
        size == payload.len() as u64,
        "the file is {size} bytes after the thaw, expected {}",
        payload.len()
    );
    check_bytes(
        &read(&path)?,
        &payload,
        "the file written while the daemon was frozen",
    )?;
    check!(
        conflict_copies(&ctx.root).is_empty(),
        "a write while frozen made conflict copies"
    );
    Ok(())
}
