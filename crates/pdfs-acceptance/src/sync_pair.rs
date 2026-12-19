//! Sync folders the run registers itself, switched between on-demand and
//! mirror, with a file in each that has to survive every switch.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Result, bail};
use parking_lot::Mutex;
use serde_json::Value;

use crate::case::Kind;
use crate::daemon::Daemon;
use crate::report::{self, CaseResult, Run, Status};
use crate::util::{check_bytes, hex_id, now_secs, pattern, read, write_durable};

pub const SENTINEL: &str = "pdfs-mode-preservation.bin";
pub const MODE_SWITCH_FILE: &str = "pdfs-mode-switch.bin";

pub struct SyncPair {
    pub daemon: Arc<Daemon>,
    pub paths: Vec<PathBuf>,
    pub timeout: Duration,
    pub ids: Mutex<BTreeMap<PathBuf, i64>>,
    pub sentinels: BTreeMap<PathBuf, Vec<u8>>,
    /// What the mirror engine uploaded right before a switch to on-demand,
    /// by folder (B86).
    switch_payloads: Mutex<BTreeMap<PathBuf, Vec<u8>>>,
    /// One result per mode switch.
    pub switches: Mutex<Run>,
}

impl SyncPair {
    pub fn new(daemon: Arc<Daemon>, paths: Vec<PathBuf>, timeout: Duration) -> Self {
        let paths: Vec<PathBuf> = paths
            .into_iter()
            .map(|p| std::fs::canonicalize(&p).unwrap_or(p))
            .collect();
        let sentinels = paths
            .iter()
            .map(|p| {
                let seed = format!("pdfs-preservation:{}:{}", p.display(), hex_id(32));
                (p.clone(), pattern(32 * 4096, &seed))
            })
            .collect();
        let parent = paths[0].parent().map(Path::to_owned).unwrap_or_default();
        Self {
            daemon,
            paths,
            timeout,
            ids: Mutex::new(BTreeMap::new()),
            sentinels,
            switch_payloads: Mutex::new(BTreeMap::new()),
            switches: Mutex::new(Run::new("mode switches", Kind::Live, parent)),
        }
    }

    fn folders(&self) -> Result<Vec<Value>> {
        self.daemon.sync_folders()
    }

    fn find(&self, path: &Path) -> Result<Option<Value>> {
        Ok(self.folders()?.into_iter().find(|i| {
            let local = PathBuf::from(i["local_path"].as_str().unwrap_or(""));
            std::fs::canonicalize(&local).unwrap_or(local) == path
        }))
    }

    pub fn id(&self, path: &Path) -> String {
        self.ids
            .lock()
            .get(path)
            .map(i64::to_string)
            .unwrap_or_default()
    }

    /// The folder's row once it is idle (and in `mode`, if given).
    pub fn wait_for(&self, path: &Path, mode: Option<&str>) -> Result<Value> {
        let deadline = Instant::now() + self.timeout;
        let mut last = Value::Null;
        while Instant::now() < deadline {
            if let Some(item) = self.find(path)? {
                if item["state"] == "idle"
                    && item["pending_mode"].is_null()
                    && mode.is_none_or(|m| item["mode"] == m)
                {
                    return Ok(item);
                }
                if item["state"] == "error" || item["state"] == "conflict" {
                    bail!(
                        "sync folder {} entered {}: {item}",
                        path.display(),
                        item["state"]
                    );
                }
                last = item;
            }
            std::thread::sleep(Duration::from_secs(2));
        }
        bail!(
            "sync folder {} did not become idle in mode {mode:?}: {last}",
            path.display()
        )
    }

    pub fn create(&self) -> Result<()> {
        let registered: Vec<PathBuf> = self
            .folders()?
            .iter()
            .filter_map(|i| i["local_path"].as_str().map(PathBuf::from))
            .collect();
        for path in &self.paths {
            check!(
                path.is_dir(),
                "managed path is not a directory: {}",
                path.display()
            );
            check!(
                std::fs::read_dir(path)?.next().is_none(),
                "managed path is not empty: {}",
                path.display()
            );
            check!(
                !registered.contains(path),
                "managed path is already registered: {}",
                path.display()
            );
            println!("[setup] registering empty sync folder {}", path.display());
            self.daemon
                .command(&["sync", "add", &path.to_string_lossy()])?;
            let item = self.wait_for(path, Some("mirror"))?;
            self.ids
                .lock()
                .insert(path.clone(), item["id"].as_i64().unwrap_or(-1));
        }
        for path in &self.paths {
            write_durable(&path.join(SENTINEL), &self.sentinels[path])?;
            self.force_sync(path)?;
        }
        Ok(())
    }

    /// Ask for a pass and wait until one that started after the ask is done.
    pub fn force_sync(&self, path: &Path) -> Result<()> {
        let before = self.wait_for(path, None)?["last_sync"]
            .as_u64()
            .unwrap_or(0);
        // last_sync has one-second resolution: a pass in the same second
        // would look like no pass.
        while now_secs() <= before {
            std::thread::sleep(Duration::from_millis(100));
        }
        self.daemon.command(&["sync", "now", &self.id(path)])?;
        let deadline = Instant::now() + self.timeout;
        let mut last = Value::Null;
        while Instant::now() < deadline {
            if let Some(item) = self.find(path)? {
                if item["state"] == "idle" && item["last_sync"].as_u64().unwrap_or(0) > before {
                    return Ok(());
                }
                if item["state"] == "error" || item["state"] == "conflict" {
                    bail!(
                        "forced sync for {} entered {}: {item}",
                        path.display(),
                        item["state"]
                    );
                }
                last = item;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
        bail!(
            "forced sync for {} did not complete: {last}",
            path.display()
        )
    }

    pub fn set_modes(&self, modes: [&str; 2]) -> Result<()> {
        let mut switched = Vec::new();
        for (path, mode) in self.paths.iter().zip(modes) {
            let current = self.wait_for(path, None)?;
            if current["mode"] == mode {
                continue;
            }
            if mode == "ondemand" && current["mode"] == "mirror" {
                remove_local_only(path)?;
            }
            if mode == "ondemand" {
                // Uploaded after the mount's last listing of the folder, if an
                // earlier pairing had it on-demand: that listing is stale.
                let payload = pattern(4096 + 86, &format!("b86-{}-{}", path.display(), hex_id(16)));
                write_durable(&path.join(MODE_SWITCH_FILE), &payload)?;
                self.switch_payloads.lock().insert(path.clone(), payload);
                self.force_sync(path)?;
            }
            println!("[setup] switching {} to {mode}", path.display());
            self.daemon
                .command(&["sync", "mode", &self.id(path), mode])?;
            switched.push(path.clone());
        }
        for (index, (path, mode)) in self.paths.iter().zip(modes).enumerate() {
            self.wait_for(path, Some(mode))?;
            let was_switched = switched.contains(path);
            // The mode row flips before the restore pass starts; demand a
            // completed pass before reading restored bytes.
            if was_switched && mode == "mirror" {
                self.force_sync(path)?;
            }
            let mounted = crate::sys::is_mount(path);
            check!(
                mounted == (mode == "ondemand"),
                "{}: mode is {mode}, mounted={mounted}",
                path.display()
            );
            self.check_sentinel(index, path, mode, was_switched);
            if mode == "ondemand" && self.switch_payloads.lock().contains_key(path) {
                self.check_switch_file(index, path);
            }
        }
        Ok(())
    }

    fn online(&self) -> bool {
        self.daemon
            .status()
            .is_ok_and(|s| s["mount"]["online"].as_bool().unwrap_or(false))
    }

    /// `action()`, and once more if it failed with EIO.
    ///
    /// The switch to on-demand frees the mirror's local copy, so the folder
    /// is read from Drive. When the link drops meanwhile, the daemon fails the
    /// read with EIO once its read budget runs out. That is right and says
    /// nothing about the switch, so wait for the daemon to be back online and
    /// let the second try decide.
    pub fn through_outage<T>(
        &self,
        what: &str,
        infos: &mut Vec<String>,
        action: impl Fn() -> Result<T>,
    ) -> Result<T> {
        let first = match action() {
            Ok(value) => return Ok(value),
            Err(error) if crate::util::errno_of(&error) == Some(libc::EIO) => error,
            Err(error) => return Err(error),
        };
        let deadline = Instant::now() + self.timeout;
        let mut waited = false;
        while !self.online() {
            if Instant::now() >= deadline {
                bail!(
                    "{what}: {first:#}; the daemon stayed offline for {:?}",
                    self.timeout
                );
            }
            waited = true;
            std::thread::sleep(Duration::from_secs(2));
        }
        infos.push(if waited {
            format!(
                "{what} failed with EIO while the daemon was offline; tried again once it was back"
            )
        } else {
            format!("{what} failed with EIO; tried once more")
        });
        action()
    }

    fn record_switch(
        &self,
        name: String,
        started: Instant,
        outcome: Result<()>,
        infos: Vec<String>,
    ) {
        let mut run = self.switches.lock();
        let result = CaseResult {
            name,
            target: run.label.clone(),
            status: if outcome.is_ok() {
                Status::Pass
            } else {
                Status::Fail
            },
            seconds: started.elapsed().as_secs_f64(),
            message: outcome.err().map(|e| format!("{e:#}")).unwrap_or_default(),
            info: infos,
            metrics: BTreeMap::new(),
        };
        report::print_result(&format!("  {} ", result.name), 4, &result);
        run.push(result);
    }

    fn check_sentinel(&self, index: usize, path: &Path, mode: &str, switched: bool) {
        let started = Instant::now();
        let mut infos = Vec::new();
        let sentinel = path.join(SENTINEL);
        let outcome = self
            .through_outage(&format!("reading {SENTINEL}"), &mut infos, || {
                read(&sentinel)
            })
            .and_then(|data| {
                check_bytes(
                    &data,
                    &self.sentinels[path],
                    &format!("{SENTINEL} in {mode}"),
                )
            });
        let which = ["first", "second"][index];
        let shown = if mode == "ondemand" {
            "on-demand"
        } else {
            mode
        };
        let name = if switched {
            format!("the {which} folder keeps its file across the switch to {shown}")
        } else {
            format!("the {which} folder keeps its file while it stays {shown}")
        };
        self.record_switch(name, started, outcome, infos);
    }

    /// Whether the mount lists what the mirror uploaded just before (B86).
    fn check_switch_file(&self, index: usize, path: &Path) {
        let started = Instant::now();
        let mut infos = Vec::new();
        let file = path.join(MODE_SWITCH_FILE);
        let expected = self
            .switch_payloads
            .lock()
            .get(path)
            .cloned()
            .unwrap_or_default();
        let outcome = (|| -> Result<()> {
            let listed = self.through_outage("listing the folder", &mut infos, || {
                crate::cases::contract::list(path)
            })?;
            check!(
                listed.iter().any(|n| n == MODE_SWITCH_FILE),
                "{MODE_SWITCH_FILE} is not listed after the switch: {listed:?}"
            );
            let data =
                self.through_outage(&format!("reading {MODE_SWITCH_FILE}"), &mut infos, || {
                    read(&file)
                })?;
            check_bytes(
                &data,
                &expected,
                &format!("{MODE_SWITCH_FILE} after the switch"),
            )
        })();
        let which = ["first", "second"][index];
        self.record_switch(
            format!(
                "regression B86: the {which} folder lists the mirror's last upload once on-demand"
            ),
            started,
            outcome,
            infos,
        );
        if std::fs::remove_file(&file).is_ok() {
            self.switch_payloads.lock().remove(path);
        }
    }

    /// Remove a test tree, retrying while a queued namespace op lands
    /// between the walk and the rmdir.
    pub fn remove_tree(&self, root: &Path) -> Result<()> {
        let deadline = Instant::now() + self.timeout;
        loop {
            match std::fs::remove_dir_all(root) {
                Ok(()) => return Ok(()),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
                Err(error)
                    if error.raw_os_error() == Some(libc::ENOTEMPTY)
                        && Instant::now() < deadline =>
                {
                    std::thread::sleep(Duration::from_millis(250));
                }
                Err(error) => bail!("removing {}: {error}", root.display()),
            }
        }
    }
}

/// Remove what an earlier pairing left in mirror folder `path` that a sync
/// folder never sends: a workload's `.git`, excluded from sync by default,
/// and anything that is not a regular file or folder, such as a symlink.
///
/// A switch to on-demand rightly refuses to delete what is only on this disk
/// (B196), and those leftovers stopped the account run. Only they go: taking
/// the synced contract roots away as well trips the mirror's wipe guard.
fn remove_local_only(path: &Path) -> Result<()> {
    for entry in sys!(std::fs::read_dir(path))? {
        let entry = sys!(entry)?;
        let kind = sys!(entry.file_type())?;
        if kind.is_dir() && entry.file_name() == ".git" {
            sys!(std::fs::remove_dir_all(entry.path()))?;
        } else if kind.is_dir() {
            remove_local_only(&entry.path())?;
        } else if !kind.is_file() {
            sys!(std::fs::remove_file(entry.path()))?;
        }
    }
    Ok(())
}
