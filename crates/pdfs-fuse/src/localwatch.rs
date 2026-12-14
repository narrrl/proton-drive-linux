//! Keeps the local-file index in step with the home folder between full scans.
//!
//! A full scan walks every folder under `$HOME`: on one machine 267,000
//! entries, 14 to 17 s of CPU, every 15 minutes. Most of those scans found
//! nothing new. Instead each folder a scan indexes gets an inotify watch, and
//! the scanner thread restats only the paths the kernel reports changed. The
//! full scan stays as a daily backstop, and as the fallback when the folders
//! outnumber the watches this daemon allows itself or the kernel's event queue
//! overflows.
//!
//! Only names and sizes matter to the index, so the watch asks for creates,
//! deletes, moves and finished writes, never `IN_MODIFY`: a download in
//! progress would otherwise report every block it writes.
//!
//! fanotify would watch the whole filesystem with one mark, but needs
//! `CAP_SYS_ADMIN`, which a user service does not have.

use std::collections::{BTreeSet, HashMap};
use std::io;
use std::path::{Path, PathBuf};

use inotify::{EventMask, Inotify, WatchDescriptor, WatchMask};
use pdfs_core::localindex::{self, LocalEntry};
use pdfs_store::db::Db;
use tracing::{debug, warn};

/// What each folder's watch reports. `ONLYDIR` and `DONT_FOLLOW` keep a path
/// that turned into a file or a symlink since the scan from being watched;
/// `EXCL_UNLINK` drops events for files already unlinked but still open.
fn mask() -> WatchMask {
    WatchMask::CREATE
        | WatchMask::DELETE
        | WatchMask::MOVED_FROM
        | WatchMask::MOVED_TO
        | WatchMask::CLOSE_WRITE
        | WatchMask::ONLYDIR
        | WatchMask::DONT_FOLLOW
        | WatchMask::EXCL_UNLINK
}

/// The most watches this daemon takes: a quarter of the user's limit, so
/// editors, file managers and the sync mirror keep the rest, and no more than
/// 100,000 (about 100 MiB of kernel memory at worst).
fn watch_budget() -> usize {
    std::fs::read_to_string("/proc/sys/fs/inotify/max_user_watches")
        .ok()
        .and_then(|limit| limit.trim().parse::<usize>().ok())
        .map_or(2_048, |limit| (limit / 4).min(100_000))
}

/// What the kernel reported since the last [`LocalWatch::drain`].
#[derive(Debug, Default, PartialEq)]
pub(super) struct Changes {
    /// Paths to stat again: created, deleted, moved or written.
    pub(super) touched: BTreeSet<PathBuf>,
    /// Folders that arrived, by create or by move. Whatever the index holds
    /// below them is from an earlier folder of that name, if any, and what is
    /// in them now was never reported.
    pub(super) arrived: BTreeSet<PathBuf>,
}

impl Changes {
    pub(super) fn is_empty(&self) -> bool {
        self.touched.is_empty() && self.arrived.is_empty()
    }
}

/// An inotify instance with one watch per indexed folder.
pub(super) struct LocalWatch {
    inotify: Inotify,
    by_wd: HashMap<WatchDescriptor, PathBuf>,
    by_path: HashMap<PathBuf, WatchDescriptor>,
    budget: usize,
    /// A folder went unwatched because the budget or the kernel's limit ran
    /// out, so changes in it are only seen by a full scan.
    incomplete: bool,
    /// The kernel dropped events: anything may have changed.
    overflowed: bool,
    buf: Vec<u8>,
}

impl LocalWatch {
    pub(super) fn new() -> io::Result<Self> {
        Self::with_budget(watch_budget())
    }

    fn with_budget(budget: usize) -> io::Result<Self> {
        Ok(Self {
            inotify: Inotify::init()?,
            by_wd: HashMap::new(),
            by_path: HashMap::new(),
            budget,
            incomplete: false,
            overflowed: false,
            buf: vec![0; 64 * 1024],
        })
    }

    /// Watch `dir`, unless it is watched already or the budget is spent.
    pub(super) fn watch(&mut self, dir: &Path) {
        if self.by_path.contains_key(dir) {
            return;
        }
        if self.by_wd.len() >= self.budget {
            self.give_up_on(dir, "the watch budget is spent");
            return;
        }
        match self.inotify.watches().add(dir, mask()) {
            Ok(wd) => {
                // The same folder under another name: forget the old one.
                if let Some(old) = self.by_wd.insert(wd.clone(), dir.to_path_buf()) {
                    self.by_path.remove(&old);
                }
                self.by_path.insert(dir.to_path_buf(), wd);
            }
            Err(e) if e.raw_os_error() == Some(libc::ENOSPC) => {
                self.give_up_on(dir, "the user's inotify watch limit is reached");
            }
            // Gone since it was listed, or not readable: nothing to watch.
            Err(_) => {}
        }
    }

    fn give_up_on(&mut self, dir: &Path, why: &str) {
        if !self.incomplete {
            warn!(
                watched = self.by_wd.len(),
                dir = %dir.display(),
                "local index: {why}; folders past this one are only rescanned on a timer"
            );
        }
        self.incomplete = true;
    }

    /// Stop watching `dir` and every folder below it.
    pub(super) fn unwatch_tree(&mut self, dir: &Path) {
        let gone: Vec<PathBuf> = self
            .by_path
            .keys()
            .filter(|path| path.starts_with(dir))
            .cloned()
            .collect();
        for path in gone {
            if let Some(wd) = self.by_path.remove(&path) {
                self.by_wd.remove(&wd);
                // Already gone if the folder was deleted; then the kernel
                // removed the watch itself.
                let _ = self.inotify.watches().remove(wd);
            }
        }
    }

    #[cfg(test)]
    fn is_watched(&self, dir: &Path) -> bool {
        self.by_path.contains_key(dir)
    }

    pub(super) fn watched(&self) -> usize {
        self.by_wd.len()
    }

    /// Whether every indexed folder is watched, so the timer's full scan can
    /// wait for the daily backstop.
    pub(super) fn complete(&self) -> bool {
        !self.incomplete
    }

    /// Whether events were lost since the last call.
    pub(super) fn take_overflow(&mut self) -> bool {
        std::mem::take(&mut self.overflowed)
    }

    /// Forget that a folder went unwatched: a full scan is about to try them
    /// all again.
    pub(super) fn reset_incomplete(&mut self) {
        self.incomplete = false;
    }

    /// Read every event the kernel holds, without waiting for more.
    pub(super) fn drain(&mut self) -> Changes {
        let mut changes = Changes::default();
        let Self {
            inotify,
            by_wd,
            by_path,
            overflowed,
            buf,
            ..
        } = self;
        loop {
            let events = match inotify.read_events(buf) {
                Ok(events) => events,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) => {
                    warn!(error = %e, "local index: reading folder events failed");
                    break;
                }
            };
            let mut any = false;
            for event in events {
                any = true;
                if event.mask.contains(EventMask::Q_OVERFLOW) {
                    *overflowed = true;
                    continue;
                }
                if event.mask.contains(EventMask::IGNORED) {
                    // The kernel dropped the watch: its folder is gone, or
                    // `unwatch_tree` removed it.
                    if let Some(path) = by_wd.remove(&event.wd)
                        && by_path.get(&path) == Some(&event.wd)
                    {
                        by_path.remove(&path);
                    }
                    continue;
                }
                let (Some(dir), Some(name)) = (by_wd.get(&event.wd), event.name) else {
                    continue;
                };
                let path = dir.join(name);
                if event.mask.contains(EventMask::ISDIR)
                    && event
                        .mask
                        .intersects(EventMask::CREATE | EventMask::MOVED_TO)
                {
                    changes.arrived.insert(path.clone());
                }
                changes.touched.insert(path);
            }
            if !any {
                break;
            }
        }
        changes
    }
}

/// What [`apply`] did, for the log.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Applied {
    pub(super) written: usize,
    pub(super) removed: usize,
}

/// Bring the index in line with `changes`: stat each touched path again,
/// write what is there and drop what is not, and scan each folder that
/// arrived, watching the folders inside it.
pub(super) fn apply(
    db: &Db,
    watch: &mut LocalWatch,
    changes: Changes,
    excludes: &[PathBuf],
) -> pdfs_core::Result<Applied> {
    let mut applied = Applied::default();
    let mut entries: Vec<LocalEntry> = Vec::new();
    // Folders scanned whole this round: the paths below them were seen by the
    // scan, so restatting them again would only repeat its work.
    let mut scanned: Vec<PathBuf> = Vec::new();

    for dir in &changes.arrived {
        if scanned.iter().any(|done| dir.starts_with(done)) {
            continue;
        }
        let Some(key) = dir.to_str() else { continue };
        applied.removed += db.local_remove_tree(key)?;
        watch.unwatch_tree(dir);
        if !localindex::is_indexable(dir, excludes) {
            continue;
        }
        let Some(entry) = localindex::entry_at(dir).filter(|e| e.is_dir) else {
            continue;
        };
        // Watched before it is listed, so a file created while the scan runs
        // is either listed or reported.
        watch.watch(dir);
        entries.push(entry);
        let mut failed = None;
        localindex::scan(std::slice::from_ref(dir), excludes, |batch| {
            for found in batch.iter().filter(|e| e.is_dir) {
                watch.watch(Path::new(&found.path));
            }
            applied.written += batch.len();
            if let Err(e) = db.local_apply(&batch) {
                failed = Some(e);
            }
        });
        if let Some(e) = failed {
            return Err(e);
        }
        scanned.push(dir.clone());
    }

    for path in &changes.touched {
        if scanned.iter().any(|done| path.starts_with(done)) {
            continue;
        }
        if !localindex::is_indexable(path, excludes) {
            continue;
        }
        match localindex::entry_at(path) {
            Some(entry) => entries.push(entry),
            None => {
                let Some(key) = path.to_str() else { continue };
                applied.removed += db.local_remove_tree(key)?;
                watch.unwatch_tree(path);
            }
        }
    }

    applied.written += entries.len();
    db.local_apply(&entries)?;
    if applied != Applied::default() {
        debug!(
            written = applied.written,
            removed = applied.removed,
            "local index: applied folder events"
        );
    }
    Ok(applied)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    struct Home {
        root: PathBuf,
        db: Db,
        watch: LocalWatch,
    }

    impl Home {
        fn new(tag: &str) -> Self {
            let root =
                std::env::temp_dir().join(format!("pdfs-localwatch-{tag}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(&root).unwrap();
            let mut watch = LocalWatch::with_budget(1_000).unwrap();
            watch.watch(&root);
            Self {
                root,
                db: Db::open(Path::new(":memory:")).unwrap(),
                watch,
            }
        }

        fn sync(&mut self) -> Applied {
            let changes = self.watch.drain();
            apply(&self.db, &mut self.watch, changes, &[]).unwrap()
        }

        fn found(&self, name: &str) -> Vec<String> {
            self.db
                .search_local(name, 10)
                .unwrap()
                .into_iter()
                .map(|hit| hit.path)
                .collect()
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn a_new_file_is_indexed_and_a_deleted_one_dropped() {
        let mut home = Home::new("file");
        let file = home.root.join("report-q4.pdf");
        fs::write(&file, b"x").unwrap();
        home.sync();
        assert_eq!(home.found("report-q4"), [file.to_str().unwrap()]);

        fs::remove_file(&file).unwrap();
        assert_eq!(home.sync().removed, 1);
        assert!(home.found("report-q4").is_empty());
    }

    #[test]
    fn a_folder_moved_in_is_scanned_and_watched() {
        let mut home = Home::new("movein");
        // Built outside the watched tree, then moved in whole: the kernel
        // reports one move, never the files inside.
        let outside = home.root.with_extension("staging");
        let _ = fs::remove_dir_all(&outside);
        fs::create_dir_all(outside.join("inner")).unwrap();
        fs::write(outside.join("inner/deep-note.txt"), b"x").unwrap();
        let inside = home.root.join("project");
        fs::rename(&outside, &inside).unwrap();
        home.sync();
        assert_eq!(home.found("deep-note").len(), 1);

        // Its folders are watched now, so a file made deep inside is seen.
        fs::write(inside.join("inner/later-note.txt"), b"x").unwrap();
        home.sync();
        assert_eq!(home.found("later-note").len(), 1);
        assert!(home.watch.is_watched(&inside.join("inner")));
    }

    #[test]
    fn a_renamed_folder_moves_its_files_in_the_index() {
        let mut home = Home::new("rename");
        fs::create_dir_all(home.root.join("old/sub")).unwrap();
        home.sync();
        fs::write(home.root.join("old/sub/plan.txt"), b"x").unwrap();
        home.sync();
        assert!(home.found("plan.txt")[0].contains("/old/sub/"));

        fs::rename(home.root.join("old"), home.root.join("new")).unwrap();
        home.sync();
        let found = home.found("plan.txt");
        assert_eq!(found.len(), 1);
        assert!(found[0].contains("/new/sub/"), "{found:?}");
        assert!(!home.watch.is_watched(&home.root.join("old/sub")));
        assert!(home.watch.is_watched(&home.root.join("new/sub")));
    }

    #[test]
    fn hidden_and_skipped_paths_stay_out() {
        let mut home = Home::new("skip");
        fs::create_dir_all(home.root.join(".secret")).unwrap();
        fs::create_dir_all(home.root.join("node_modules/pkg")).unwrap();
        fs::write(home.root.join(".hidden-note"), b"x").unwrap();
        home.sync();
        assert!(home.found("secret").is_empty());
        assert!(home.found("hidden-note").is_empty());
        assert!(home.found("node_modules").is_empty());
        assert!(!home.watch.is_watched(&home.root.join(".secret")));
    }

    #[test]
    fn a_spent_budget_marks_the_watch_incomplete() {
        let mut home = Home::new("budget");
        home.watch.budget = 1;
        fs::create_dir_all(home.root.join("a")).unwrap();
        home.sync();
        // The folder is indexed all the same; only its changes go unseen.
        assert_eq!(home.found("a").len(), 1);
        assert!(!home.watch.complete());
    }
}
