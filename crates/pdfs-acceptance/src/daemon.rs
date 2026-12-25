//! One test account's instance: its own `pdfs daemon`, driven through the CLI.
//!
//! Every command runs with `PDFS_INSTANCE` set, so the user's own daemon,
//! session, mounts and systemd unit are never touched. The daemon is a child
//! of the suite and logs to the run directory.

use std::collections::HashSet;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use parking_lot::Mutex;
use pdfs_core::control::{Diagnostics, Response};
use serde_json::Value;

use crate::util::plural;

/// The level the daemon logs at: info, plus the SDK's request telemetry,
/// which the run counts requests from.
const DAEMON_LOG: &str = "info,pgp=error,proton_sdk::telemetry=debug";

pub struct Daemon {
    pub pdfs: PathBuf,
    pub instance: String,
    /// The per-case limit; also how long a wait for the daemon may take.
    pub timeout: Duration,
    pub log: PathBuf,
    child: Mutex<Option<Child>>,
    /// Queue ops that were already there when a target started. They belong
    /// to an earlier run that died, or to an earlier target of this run that
    /// timed out, and may never drain. The id alone does not name an op: the
    /// daemon numbers them afresh once its queue has emptied.
    preexisting: Mutex<HashSet<(i64, i64)>>,
}

impl Daemon {
    pub fn new(pdfs: &Path, instance: &str, timeout: Duration, log: PathBuf) -> Self {
        Self {
            pdfs: pdfs.to_owned(),
            instance: instance.to_owned(),
            timeout,
            log,
            child: Mutex::new(None),
            preexisting: Mutex::new(HashSet::new()),
        }
    }

    fn base(&self) -> Command {
        let mut command = Command::new(&self.pdfs);
        command.env(pdfs_core::config::INSTANCE_ENV, &self.instance);
        command
    }

    /// Stop unless the binary honours `PDFS_INSTANCE`. One built before it
    /// existed ignores the variable and would sign in, attach and delete on
    /// the default instance: the user's own account.
    pub fn refuse_without_instances(pdfs: &Path) -> Result<()> {
        let output = Command::new(pdfs)
            .arg("status")
            .env(pdfs_core::config::INSTANCE_ENV, "Not A Valid Name")
            .stdin(Stdio::null())
            .output()
            .with_context(|| format!("running {}", pdfs.display()))?;
        let stderr = String::from_utf8_lossy(&output.stderr);
        if output.status.success() || !stderr.contains(pdfs_core::config::INSTANCE_ENV) {
            bail!(
                "{} does not support {}; refusing to run",
                pdfs.display(),
                pdfs_core::config::INSTANCE_ENV
            );
        }
        Ok(())
    }

    /// Run `pdfs args...`; the output, or an error with what pdfs said.
    pub fn command(&self, args: &[&str]) -> Result<String> {
        self.run(args, false, None).map_err(|e| anyhow!(e))
    }

    /// `pdfs --json args...`, parsed.
    pub fn json(&self, args: &[&str]) -> Result<Value> {
        let text = self.run(args, true, None).map_err(|e| anyhow!(e))?;
        serde_json::from_str(&text)
            .with_context(|| format!("pdfs --json {}: not JSON", args.join(" ")))
    }

    /// Like [`command`](Self::command), but the refusal as text for a case
    /// that expects one.
    pub fn try_command(&self, args: &[&str]) -> std::result::Result<String, String> {
        self.run(args, false, None)
    }

    pub fn command_with_stdin(&self, args: &[&str], stdin: &str) -> Result<String> {
        self.run(args, false, Some(stdin)).map_err(|e| anyhow!(e))
    }

    fn run(
        &self,
        args: &[&str],
        json: bool,
        stdin: Option<&str>,
    ) -> std::result::Result<String, String> {
        let mut command = self.base();
        if json {
            command.arg("--json");
        }
        command
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .stdin(if stdin.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            });
        let shown = format!(
            "pdfs {}{}",
            if json { "--json " } else { "" },
            args.join(" ")
        );
        let mut child = command.spawn().map_err(|e| format!("{shown}: {e}"))?;
        if let Some(input) = stdin
            && let Some(mut pipe) = child.stdin.take()
        {
            let _ = pipe.write_all(input.as_bytes());
        }
        let output = wait_output(child, self.timeout).map_err(|e| format!("{shown}: {e}"))?;
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let detail = if stderr.trim().is_empty() {
                stdout.trim()
            } else {
                stderr.trim()
            };
            return Err(format!("{shown} failed: {detail}"));
        }
        Ok(stdout)
    }

    pub fn logged_in(&self) -> bool {
        self.run(&["status"], false, None)
            .map(|out| !out.contains("Not logged in"))
            .unwrap_or(false)
    }

    /// Start the instance's daemon as a child of the suite.
    pub fn start(&self) -> Result<()> {
        let log = File::options()
            .create(true)
            .append(true)
            .open(&self.log)
            .with_context(|| format!("opening {}", self.log.display()))?;
        let child = self
            .base()
            .arg("daemon")
            .env("RUST_LOG", DAEMON_LOG)
            .env("NO_COLOR", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::from(log.try_clone()?))
            .stderr(Stdio::from(log))
            .spawn()
            .context("starting pdfs daemon")?;
        *self.child.lock() = Some(child);
        self.wait_for_mount_status()
    }

    /// Stop the daemon with SIGTERM, and kill it if it has not ended in a minute.
    pub fn stop(&self) {
        let Some(mut child) = self.child.lock().take() else {
            return;
        };
        // SAFETY: signals to our own child. A daemon a fault case froze and
        // never thawed would not act on the SIGTERM.
        unsafe {
            libc::kill(child.id() as i32, libc::SIGCONT);
            libc::kill(child.id() as i32, libc::SIGTERM);
        }
        let deadline = Instant::now() + Duration::from_secs(60);
        while Instant::now() < deadline {
            if matches!(child.try_wait(), Ok(Some(_))) {
                return;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        let _ = child.kill();
        let _ = child.wait();
    }

    /// Restart the daemon, as the durability drill needs.
    pub fn restart(&self) -> Result<()> {
        println!(
            "[restart] stopping and starting the {} daemon",
            self.instance
        );
        self.stop();
        self.start()
    }

    /// Kill the daemon as a crash would, and start it on what is left.
    pub fn crash(&self) -> Result<()> {
        let Some(mut child) = self.child.lock().take() else {
            bail!("the {} daemon is not a child of this run", self.instance);
        };
        child.kill().context("killing the daemon")?;
        child.wait().context("waiting for the killed daemon")?;
        self.start()
    }

    /// Pause or resume the daemon process (SIGSTOP / SIGCONT), to make it
    /// miss answers the way a dropped network does.
    pub fn signal(&self, signal: i32) -> Result<()> {
        let child = self.child.lock();
        let Some(child) = child.as_ref() else {
            bail!("the {} daemon is not a child of this run", self.instance);
        };
        // SAFETY: a signal to our own child.
        if unsafe { libc::kill(child.id() as i32, signal) } != 0 {
            return Err(std::io::Error::last_os_error()).context("signalling the daemon");
        }
        Ok(())
    }

    pub fn pid(&self) -> Option<u32> {
        self.child.lock().as_ref().map(Child::id)
    }

    fn wait_for_mount_status(&self) -> Result<()> {
        let deadline = Instant::now() + self.timeout.max(Duration::from_secs(120));
        loop {
            if let Some(mount) = self.status().ok().and_then(|s| s.get("mount").cloned())
                && !mount.is_null()
            {
                return Ok(());
            }
            if let Some(child) = self.child.lock().as_mut()
                && let Ok(Some(status)) = child.try_wait()
            {
                bail!(
                    "pdfs daemon for {} exited ({status}); see {}",
                    self.instance,
                    self.log.display()
                );
            }
            if Instant::now() >= deadline {
                bail!(
                    "the {} daemon did not mount; see {}",
                    self.instance,
                    self.log.display()
                );
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    }

    pub fn status(&self) -> Result<Value> {
        self.json(&["status"])
    }

    pub fn mountpoint(&self) -> Result<PathBuf> {
        let status = self.status()?;
        status["mount"]["mountpoint"]
            .as_str()
            .map(PathBuf::from)
            .ok_or_else(|| anyhow!("pdfs status names no mountpoint"))
    }

    pub fn username(&self) -> String {
        self.status()
            .ok()
            .and_then(|s| s["username"].as_str().map(str::to_owned))
            .unwrap_or_else(|| "not signed in".into())
    }

    pub fn describe(&self) -> String {
        let Ok(status) = self.status() else {
            return format!("{}: status failed", self.instance);
        };
        let mount = &status["mount"];
        let queued = mount["pending_uploads"].as_u64().unwrap_or(0)
            + mount["pending_changes"].as_u64().unwrap_or(0);
        let mut state = if mount["online"].as_bool().unwrap_or(false) {
            "online".to_owned()
        } else {
            "offline".to_owned()
        };
        if mount["paused"].as_bool().unwrap_or(false) {
            state += ", sync paused";
        }
        format!(
            "{}, instance {}, {state}, {}",
            status["username"].as_str().unwrap_or("not signed in"),
            self.instance,
            plural(queued as usize, "queued op")
        )
    }

    /// The daemon's queued uploads and changes, each with its path.
    pub fn queue(&self) -> Result<Vec<Value>> {
        let value = self.json(&["sync", "queue"])?;
        Ok(value["items"].as_array().cloned().unwrap_or_default())
    }

    fn is_preexisting(&self, item: &Value) -> bool {
        let key = (
            item["id"].as_i64().unwrap_or(-1),
            item["queued_at"].as_i64().unwrap_or(-1),
        );
        self.preexisting.lock().contains(&key)
    }

    /// Remember the ops queued now, so waits ignore them, and say so.
    pub fn remember_preexisting_ops(&self) {
        let Ok(queue) = self.queue() else {
            return;
        };
        let new: Vec<&Value> = queue.iter().filter(|i| !self.is_preexisting(i)).collect();
        if new.is_empty() {
            return;
        }
        let mut paths: Vec<String> = new
            .iter()
            .filter_map(|i| i["path"].as_str().map(str::to_owned))
            .collect();
        paths.sort();
        paths.dedup();
        {
            let mut known = self.preexisting.lock();
            for item in &new {
                known.insert((
                    item["id"].as_i64().unwrap_or(-1),
                    item["queued_at"].as_i64().unwrap_or(-1),
                ));
            }
        }
        let mut shown = paths.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
        if paths.len() > 3 {
            shown += &format!(" and {} more", paths.len() - 3);
        }
        println!(
            "NOTE: {} predate this target, for {shown}; queue waits ignore them",
            plural(new.len(), "queued op")
        );
    }

    /// Whether everything this run queued has drained.
    fn queue_settled(&self, mount: &Value) -> Result<bool> {
        if mount.is_null() {
            // Just after a restart, before the new daemon listens: not a
            // drained queue, only an unread one.
            return Ok(false);
        }
        if mount["pending_uploads"].as_u64().unwrap_or(0) == 0
            && mount["pending_changes"].as_u64().unwrap_or(0) == 0
        {
            return Ok(true);
        }
        if self.preexisting.lock().is_empty() {
            return Ok(false);
        }
        Ok(self.queue()?.iter().all(|i| self.is_preexisting(i)))
    }

    /// Wait until the run's queued ops have drained.
    pub fn wait_for_queue(&self) -> Result<()> {
        let deadline = Instant::now() + self.timeout;
        let mut last = Value::Null;
        while Instant::now() < deadline {
            last = self
                .status()
                .map(|s| s["mount"].clone())
                .unwrap_or(Value::Null);
            if self.queue_settled(&last)? {
                return Ok(());
            }
            if last["parked_uploads"].as_u64().unwrap_or(0) > 0 {
                // A transient name's create waits for a rename, not for the
                // drain, so waiting out the timeout would only hide which file.
                let parked: Vec<String> = self
                    .queue()?
                    .iter()
                    .filter(|i| i["parked"].as_bool().unwrap_or(false) && !self.is_preexisting(i))
                    .map(|i| {
                        format!(
                            "{} {}",
                            i["kind"].as_str().unwrap_or("?"),
                            i["path"].as_str().unwrap_or("?")
                        )
                    })
                    .collect();
                check!(
                    parked.is_empty(),
                    "the queue holds parked ops that never drain: {}",
                    parked.join(", ")
                );
            }
            std::thread::sleep(Duration::from_secs(1));
        }
        bail!("the daemon's queue did not drain: {last}")
    }

    /// The queued ops `wanted` picks, once there are `count` of them.
    ///
    /// A write is queued when the kernel releases the file, and `close(2)`
    /// does not wait for the release, so a read right after a close can miss
    /// the last write. Gives up after `seconds` and returns what there is.
    pub fn queued(
        &self,
        wanted: impl Fn(&Value) -> bool,
        count: usize,
        seconds: f64,
    ) -> Result<Vec<Value>> {
        let deadline = Instant::now() + Duration::from_secs_f64(seconds);
        loop {
            let items: Vec<Value> = self.queue()?.into_iter().filter(|i| wanted(i)).collect();
            if items.len() >= count || Instant::now() >= deadline {
                return Ok(items);
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }

    pub fn sync_folders(&self) -> Result<Vec<Value>> {
        Ok(self.json(&["sync", "list"])?["items"]
            .as_array()
            .cloned()
            .unwrap_or_default())
    }

    /// A directory's entries as the daemon knows them, without touching FUSE.
    pub fn listing(&self, directory: &Path) -> Result<Vec<Value>> {
        let value = self.json(&["ls", &directory.to_string_lossy()])?;
        Ok(value["entries"].as_array().cloned().unwrap_or_default())
    }

    pub fn child_uid(&self, directory: &Path, name: &str) -> Result<Option<String>> {
        Ok(self
            .listing(directory)?
            .iter()
            .find(|e| e["name"].as_str() == Some(name))
            .and_then(|e| e["uid"].as_str().map(str::to_owned)))
    }

    pub fn trash(&self) -> Result<Vec<Value>> {
        Ok(self.json(&["trash"])?["entries"]
            .as_array()
            .cloned()
            .unwrap_or_default())
    }

    /// Whether `uid` is in the trash, asking the server rather than the cache.
    pub fn trashed(&self, uid: &str) -> Result<bool> {
        self.command(&["refresh", "trash"])?;
        Ok(self.trash()?.iter().any(|e| e["uid"].as_str() == Some(uid)))
    }

    /// The daemon's diagnostics, typed.
    pub fn diagnostics(&self) -> Result<Diagnostics> {
        let text = self
            .run(&["diagnostics"], true, None)
            .map_err(|e| anyhow!(e))?;
        parse_diagnostics(&text)
    }

    pub fn wait_for_mount(&self, mountpoint: &Path) -> Result<()> {
        let deadline = Instant::now() + self.timeout;
        while Instant::now() < deadline {
            if crate::sys::is_mount(mountpoint) && std::fs::read_dir(mountpoint).is_ok() {
                return Ok(());
            }
            std::thread::sleep(Duration::from_secs(1));
        }
        bail!(
            "{} did not come back within {:?}",
            mountpoint.display(),
            self.timeout
        )
    }

    /// The log lines written since byte `since` of the log, without colour codes.
    pub fn log_since(&self, since: u64) -> Vec<String> {
        let Ok(text) = std::fs::read(&self.log) else {
            return Vec::new();
        };
        let start = (since as usize).min(text.len());
        String::from_utf8_lossy(&text[start..])
            .lines()
            .map(strip_ansi)
            .map(|l| l.trim().to_owned())
            .collect()
    }

    pub fn log_len(&self) -> u64 {
        std::fs::metadata(&self.log).map_or(0, |m| m.len())
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        self.stop();
    }
}

fn strip_ansi(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            for d in chars.by_ref() {
                if d.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// `pdfs --json diagnostics`: the payload without its variant tag
/// (`{"diagnostics": …}`), the tagged response, or the bare struct.
pub fn parse_diagnostics(text: &str) -> Result<Diagnostics> {
    let value: Value = serde_json::from_str(text).context("pdfs --json diagnostics: not JSON")?;
    if let Ok(Response::Diagnostics { diagnostics }) =
        serde_json::from_value::<Response>(value.clone())
    {
        return Ok(*diagnostics);
    }
    let inner = value.get("diagnostics").cloned().unwrap_or(value);
    serde_json::from_value(inner).context("pdfs --json diagnostics: not diagnostics")
}

/// Wait for a child with a limit, so a wedged CLI cannot hang the run.
pub fn wait_output(mut child: Child, timeout: Duration) -> std::io::Result<std::process::Output> {
    use std::io::Read;
    let mut stdout = child.stdout.take();
    let mut stderr = child.stderr.take();
    let out = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(s) = stdout.as_mut() {
            let _ = s.read_to_end(&mut buf);
        }
        buf
    });
    let err = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(s) = stderr.as_mut() {
            let _ = s.read_to_end(&mut buf);
        }
        buf
    });
    let deadline = Instant::now() + timeout;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                format!("no answer within {timeout:?}"),
            ));
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    Ok(std::process::Output {
        status,
        stdout: out.join().unwrap_or_default(),
        stderr: err.join().unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn colour_codes_are_stripped_from_log_lines() {
        assert_eq!(super::strip_ansi("\x1b[2mINFO\x1b[0m x"), "INFO x");
    }

    #[test]
    fn diagnostics_parse_in_every_shape_the_cli_prints() {
        use pdfs_core::control::{Diagnostics, Response};
        let diagnostics = Diagnostics {
            uptime_secs: 7,
            ..Diagnostics::default()
        };
        let tagged = serde_json::to_string(&Response::Diagnostics {
            diagnostics: Box::new(diagnostics.clone()),
        })
        .unwrap();
        let payload = serde_json::json!({ "diagnostics": &diagnostics }).to_string();
        let bare = serde_json::to_string(&diagnostics).unwrap();
        for text in [tagged, payload, bare] {
            assert_eq!(
                super::parse_diagnostics(&text).unwrap().uptime_secs,
                7,
                "{text}"
            );
        }
    }
}
