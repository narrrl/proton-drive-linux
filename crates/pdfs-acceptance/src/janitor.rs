//! What one account run creates, written down before it exists.
//!
//! Every remote root and every sync folder goes into a manifest *before* it
//! is created, and the manifest sits next to a lock this process holds for
//! its whole life. Cleanup never has to guess: on a pass, a failure or a
//! signal it removes exactly what the manifest lists. A run killed outright
//! (SIGKILL, a power cut) leaves a manifest whose lock nobody holds, and the
//! next run finishes that cleanup before it starts its own.
//!
//! Removal goes through the daemon, not `rm -rf`: one server-side trash of
//! the root, then a permanent delete by uid. Deleting a trashed folder for
//! good also takes every entry that was trashed out of it one at a time, so
//! the account's trash ends up as it was.

use std::collections::HashSet;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Result;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

use crate::daemon::Daemon;
use crate::sys;
use crate::util::{hex_id, now_secs};

/// `pdfs-acceptance-` and 32 hex digits: the only names cleanup may touch
/// without a manifest.
pub fn is_suite_root(name: &str) -> bool {
    name.strip_prefix("pdfs-acceptance-").is_some_and(|rest| {
        rest.len() == 32
            && rest
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    })
}

pub fn new_root_name() -> String {
    format!("pdfs-acceptance-{}", hex_id(32))
}

/// Where an instance's runs keep their manifests and local sync folders.
pub fn acceptance_home(instance: &str) -> PathBuf {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cache")
        });
    base.join("pdfs-acceptance").join(instance)
}

#[derive(Default, Serialize, Deserialize)]
struct Manifest {
    pid: u32,
    started: u64,
    roots: Vec<String>,
    sync_folders: Vec<String>,
}

pub struct Janitor {
    daemon: Arc<Daemon>,
    pub directory: PathBuf,
    lock: Mutex<Option<File>>,
    manifest: Mutex<Manifest>,
}

impl Janitor {
    fn with(daemon: Arc<Daemon>, directory: PathBuf, lock: Option<File>) -> Self {
        Self {
            daemon,
            directory,
            lock: Mutex::new(lock),
            manifest: Mutex::new(Manifest {
                pid: std::process::id(),
                started: now_secs(),
                ..Manifest::default()
            }),
        }
    }

    pub fn start(daemon: Arc<Daemon>) -> Result<Self> {
        let home = acceptance_home(&daemon.instance);
        sys!(fs::create_dir_all(&home))?;
        // Locked under a hidden name and only then renamed into view, so a
        // concurrent reaper never sees a run directory without a held lock.
        let token = hex_id(32);
        let pending = home.join(format!(".run-{token}"));
        sys!(fs::create_dir(&pending))?;
        let lock = sys!(
            File::options()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true)
                .open(pending.join("lock"))
        )?;
        sys!(sys::flock(&lock, libc::LOCK_EX))?;
        let directory = home.join(format!("run-{token}"));
        sys!(fs::rename(&pending, &directory))?;
        let janitor = Self::with(daemon, directory, Some(lock));
        janitor.save()?;
        Ok(janitor)
    }

    fn manifest_path(&self) -> PathBuf {
        self.directory.join("manifest.json")
    }

    fn save(&self) -> Result<()> {
        let text = serde_json::to_string_pretty(&*self.manifest.lock())?;
        let temporary = self.directory.join("manifest.json.tmp");
        sys!(fs::write(&temporary, text))?;
        sys!(fs::rename(&temporary, self.manifest_path()))?;
        Ok(())
    }

    /// A fresh root in a mount, recorded before the caller creates it.
    pub fn new_root(&self, parent: &Path) -> Result<PathBuf> {
        let root = parent.join(new_root_name());
        self.manifest.lock().roots.push(root.display().to_string());
        self.save()?;
        Ok(root)
    }

    /// A fresh local directory to register as a sync folder. The daemon names
    /// the remote folder after the basename, so it carries the same marker.
    pub fn new_sync_folder(&self) -> Result<PathBuf> {
        let path = self.directory.join(new_root_name());
        self.manifest
            .lock()
            .sync_folders
            .push(path.display().to_string());
        self.save()?;
        sys!(fs::create_dir(&path))?;
        Ok(path)
    }

    /// Remove everything recorded; return what could not be removed.
    pub fn cleanup(&self) -> Vec<String> {
        println!(
            "[cleanup] removing what this run created on {} ({})",
            self.daemon.instance,
            self.directory
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
        );
        let _ = self.daemon.wait_for_queue();
        let (roots, folders) = {
            let manifest = self.manifest.lock();
            (manifest.roots.clone(), manifest.sync_folders.clone())
        };
        let mut leftovers = Vec::new();
        for local in folders.iter().rev() {
            leftovers.extend(self.remove_sync_folder(Path::new(local)));
        }
        for root in roots.iter().rev() {
            leftovers.extend(self.remove_root(Path::new(root)));
        }
        leftovers.extend(self.queued_leftovers(&roots, &folders));
        if leftovers.is_empty() {
            self.forget();
            println!("[cleanup] nothing left behind");
        } else {
            for line in &leftovers {
                println!("[cleanup] LEFT OVER: {line}");
            }
            println!(
                "[cleanup] the manifest stays at {}; the next run retries",
                self.manifest_path().display()
            );
        }
        leftovers
    }

    /// Queued ops still naming something this run created.
    ///
    /// Removing a root has to take its queued uploads along. One that
    /// survives keeps its staged bytes on disk and retries against the trash
    /// forever, or lands later as a conflict copy, so it is a leftover like
    /// any file (B102). The daemon drops them as it trashes, so this only
    /// waits out a drain worker that was mid-attempt.
    fn queued_leftovers(&self, roots: &[String], folders: &[String]) -> Vec<String> {
        let names: HashSet<String> = roots
            .iter()
            .chain(folders)
            .filter_map(|p| {
                Path::new(p)
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
            })
            .collect();
        let deadline = Instant::now() + self.daemon.timeout.min(Duration::from_secs(30));
        loop {
            let queued = match self.daemon.queue() {
                Ok(queue) => queue
                    .into_iter()
                    .filter(|i| {
                        Path::new(i["path"].as_str().unwrap_or(""))
                            .components()
                            .any(|c| names.contains(&*c.as_os_str().to_string_lossy()))
                    })
                    .collect::<Vec<_>>(),
                Err(error) => return vec![format!("could not read the daemon queue: {error:#}")],
            };
            if queued.is_empty() {
                return Vec::new();
            }
            if Instant::now() >= deadline {
                return queued
                    .iter()
                    .map(|i| {
                        let mut line = format!(
                            "queued {} #{} for {}",
                            i["kind"].as_str().unwrap_or("?"),
                            i["id"],
                            i["path"].as_str().unwrap_or("?")
                        );
                        if let Some(error) = i["last_error"].as_str() {
                            line += &format!(" ({error})");
                        }
                        line
                    })
                    .collect();
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    }

    fn forget(&self) {
        self.lock.lock().take();
        let _ = fs::remove_dir_all(&self.directory);
    }

    fn remove_sync_folder(&self, local: &Path) -> Vec<String> {
        let mut leftovers = Vec::new();
        let registered = match self.daemon.sync_folders() {
            Ok(items) => items
                .into_iter()
                .find(|i| Path::new(i["local_path"].as_str().unwrap_or("")) == local),
            Err(error) => {
                return vec![format!(
                    "sync folder {}: could not list sync folders: {error:#}",
                    local.display()
                )];
            }
        };
        let name = local
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        match registered {
            Some(item) => {
                println!("[cleanup] unregistering sync folder {}", local.display());
                let id = item["id"].to_string();
                if let Err(error) = self.daemon.command(&["sync", "rm", &id, "--delete-remote"]) {
                    leftovers.push(format!(
                        "sync folder {}: sync rm failed: {error:#}",
                        local.display()
                    ));
                }
                if let Some(uid) = item["remote_uid"].as_str()
                    && !self.purge(uid, &name, false)
                {
                    leftovers.push(format!(
                        "remote folder {name} ({uid}) is still in the trash"
                    ));
                }
            }
            // Unregistered by an earlier attempt that died before the purge.
            None => leftovers.extend(self.purge_by_name(&name)),
        }
        if sys::is_mount(local) {
            leftovers.push(format!("{} is still mounted", local.display()));
        } else if fs::symlink_metadata(local).is_ok() {
            let _ = fs::remove_dir_all(local);
            if local.exists() {
                leftovers.push(format!(
                    "local directory {} could not be removed",
                    local.display()
                ));
            }
        }
        leftovers
    }

    fn remove_root(&self, root: &Path) -> Vec<String> {
        let parent = root.parent().unwrap_or(Path::new("/"));
        let name = root
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let uid = match self.daemon.child_uid(parent, &name) {
            Ok(uid) => uid,
            Err(error) => {
                return vec![format!(
                    "{}: could not list its parent through the daemon: {error:#}",
                    root.display()
                )];
            }
        };
        let Some(uid) = uid else {
            // Never created, or trashed by an attempt that died before the purge.
            return self.purge_by_name(&name);
        };
        println!("[cleanup] removing {}", root.display());
        if let Err(error) = self.daemon.command(&["rm", &root.to_string_lossy()]) {
            return vec![format!("{}: pdfs rm failed: {error:#}", root.display())];
        }
        if self.purge(&uid, &name, false) {
            Vec::new()
        } else {
            vec![format!("{name} ({uid}) is still in the trash")]
        }
    }

    fn purge_by_name(&self, name: &str) -> Vec<String> {
        let matches = self
            .daemon
            .command(&["refresh", "trash"])
            .and_then(|_| self.daemon.trash())
            .map(|entries| {
                entries
                    .into_iter()
                    .filter(|e| e["name"].as_str() == Some(name))
                    .collect::<Vec<_>>()
            });
        match matches {
            Err(error) => vec![format!("{name}: could not read the trash: {error:#}")],
            Ok(entries) => entries
                .iter()
                .filter_map(|e| e["uid"].as_str())
                .filter(|uid| !self.purge(uid, name, true))
                .map(|uid| format!("{name} ({uid}) is still in the trash"))
                .collect(),
        }
    }

    /// Permanently delete one trashed node the run owns, by uid.
    ///
    /// By uid and never by name: a name can match something else, a uid
    /// cannot. The server's own answer comes first: it only deletes a node
    /// that is in the trash, and it answers per uid. A listing is a
    /// whole-trash enumeration, which on a large trash can time out. `listed`
    /// says the caller just found the node in the trash.
    pub fn purge(&self, uid: &str, name: &str, listed: bool) -> bool {
        let mut last_error = String::new();
        match self
            .daemon
            .command_with_stdin(&["delete-forever", "--", uid], "yes\n")
        {
            Ok(reply) if reply.contains("permanently deleted 1 item") => {
                println!("[cleanup] permanently deleted {name}");
                return true;
            }
            Ok(_) => {}
            Err(error) => last_error = format!(": {error:#}"),
        }
        let deadline = Instant::now() + self.daemon.timeout;
        // A node seen in the trash before a delete and gone after it was
        // deleted by it, whatever the delete answered.
        let mut attempted = listed;
        loop {
            let step = (|| -> Result<bool> {
                if self.daemon.trashed(uid)? {
                    attempted = true;
                    let _ = self
                        .daemon
                        .command_with_stdin(&["delete-forever", "--", uid], "yes\n");
                }
                Ok(attempted && !self.daemon.trashed(uid)?)
            })();
            match step {
                Ok(true) => {
                    println!("[cleanup] permanently deleted {name}");
                    return true;
                }
                Ok(false) => {}
                Err(error) => last_error = format!(": {error:#}"),
            }
            if Instant::now() >= deadline {
                let stage = if attempted {
                    "it is still in the trash"
                } else {
                    "it never reached the trash"
                };
                println!(
                    "WARNING: could not permanently delete {name} ({uid}): {stage}{last_error}"
                );
                return false;
            }
            std::thread::sleep(Duration::from_secs(3));
        }
    }

    /// Finish the cleanup of every earlier run that died before its own.
    ///
    /// A run directory whose lock can be taken belongs to a dead process.
    /// Afterwards, suite roots in My files and in the trash that no live run
    /// claims are removed too: the test account holds nothing else, so no
    /// age cutoff is needed beyond the one that keeps a concurrent run safe.
    pub fn reap(daemon: &Arc<Daemon>, my_files: Option<&Path>) -> Vec<String> {
        let home = acceptance_home(&daemon.instance);
        if fs::create_dir_all(&home).is_err() {
            return vec![format!("could not create {}", home.display())];
        }
        let mut leftovers = Vec::new();
        let mut live_names = HashSet::new();
        let mut directories: Vec<PathBuf> = fs::read_dir(&home)
            .map(|d| {
                d.filter_map(Result::ok)
                    .map(|e| e.path())
                    .filter(|p| p.is_dir())
                    .collect()
            })
            .unwrap_or_default();
        directories.sort();
        for directory in directories {
            let Ok(lock) = File::options()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true)
                .open(directory.join("lock"))
            else {
                continue;
            };
            if sys::flock(&lock, libc::LOCK_EX | libc::LOCK_NB).is_err() {
                live_names.extend(claimed_names(&directory));
                continue;
            }
            println!(
                "[reap] finishing the cleanup of an earlier run: {}",
                directory.file_name().unwrap_or_default().to_string_lossy()
            );
            let janitor = Self::with(daemon.clone(), directory.clone(), Some(lock));
            if let Ok(text) = fs::read_to_string(directory.join("manifest.json"))
                && let Ok(recorded) = serde_json::from_str::<Manifest>(&text)
            {
                let mut manifest = janitor.manifest.lock();
                manifest.roots = recorded.roots;
                manifest.sync_folders = recorded.sync_folders;
            }
            // Folders that were created but not yet recorded still sit here.
            if let Ok(children) = fs::read_dir(&directory) {
                let mut manifest = janitor.manifest.lock();
                for child in children.filter_map(Result::ok) {
                    let path = child.path().display().to_string();
                    if is_suite_root(&child.file_name().to_string_lossy())
                        && !manifest.sync_folders.contains(&path)
                    {
                        manifest.sync_folders.push(path);
                    }
                }
            }
            leftovers.extend(janitor.cleanup());
        }
        leftovers.extend(Self::reap_orphans(daemon, &home, &live_names, my_files));
        leftovers
    }

    fn reap_orphans(
        daemon: &Arc<Daemon>,
        home: &Path,
        live: &HashSet<String>,
        my_files: Option<&Path>,
    ) -> Vec<String> {
        let mut leftovers = Vec::new();
        let orphan = Self::with(daemon.clone(), home.to_owned(), None);
        let age: u64 = std::env::var("PDFS_ACCEPTANCE_REAP_AGE")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(3600);
        let cutoff = now_secs().saturating_sub(age);
        if let Some(my_files) = my_files {
            match daemon.listing(my_files) {
                Err(error) => {
                    leftovers.push(format!("could not list {}: {error:#}", my_files.display()))
                }
                Ok(entries) => {
                    for entry in entries {
                        let name = entry["name"].as_str().unwrap_or("");
                        if is_suite_root(name)
                            && !live.contains(name)
                            && entry["modified"].as_u64().unwrap_or(0) < cutoff
                        {
                            println!(
                                "[reap] removing an abandoned root: {}",
                                my_files.join(name).display()
                            );
                            leftovers.extend(orphan.remove_root(&my_files.join(name)));
                        }
                    }
                }
            }
        }
        match daemon.sync_folders() {
            Err(error) => return vec![format!("could not list sync folders: {error:#}")],
            Ok(folders) => {
                for item in folders {
                    let local = PathBuf::from(item["local_path"].as_str().unwrap_or(""));
                    let name = local
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned();
                    if local.starts_with(home) && !live.contains(&name) {
                        println!("[reap] removing orphaned sync folder {}", local.display());
                        leftovers.extend(orphan.remove_sync_folder(&local));
                    }
                }
            }
        }
        let trashed = daemon
            .command(&["refresh", "trash"])
            .and_then(|_| daemon.trash());
        match trashed {
            Err(error) => leftovers.push(format!("could not read the trash: {error:#}")),
            Ok(entries) => {
                for entry in entries {
                    let name = entry["name"].as_str().unwrap_or("");
                    let uid = entry["uid"].as_str().unwrap_or("");
                    if is_suite_root(name) && !live.contains(name) {
                        println!(
                            "[reap] permanently deleting an abandoned root from the trash: {name}"
                        );
                        if !orphan.purge(uid, name, true) {
                            leftovers.push(format!("{name} ({uid}) is still in the trash"));
                        }
                    }
                }
            }
        }
        leftovers
    }
}

fn claimed_names(directory: &Path) -> HashSet<String> {
    let Ok(text) = fs::read_to_string(directory.join("manifest.json")) else {
        return HashSet::new();
    };
    let Ok(recorded) = serde_json::from_str::<Manifest>(&text) else {
        return HashSet::new();
    };
    recorded
        .roots
        .iter()
        .chain(&recorded.sync_folders)
        .filter_map(|p| {
            Path::new(p)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_exact_suite_names_are_cleanup_candidates() {
        assert!(is_suite_root(&new_root_name()));
        assert!(!is_suite_root("pdfs-acceptance-0123"));
        assert!(!is_suite_root(
            "pdfs-acceptance-0123456789ABCDEF0123456789abcdef"
        ));
        assert!(!is_suite_root("Documents"));
        assert!(!is_suite_root(
            "pdfs-acceptance-0123456789abcdef0123456789abcdef.txt"
        ));
    }

    #[test]
    fn a_manifest_round_trips() {
        let manifest = Manifest {
            pid: 1,
            started: 2,
            roots: vec!["/a/pdfs-acceptance-x".into()],
            sync_folders: vec![],
        };
        let back: Manifest =
            serde_json::from_str(&serde_json::to_string(&manifest).unwrap()).unwrap();
        assert_eq!(back.roots, manifest.roots);
    }
}
