//! The changes of a [`FakeDrive`](super::fake_drive::FakeDrive) in a file, one
//! JSON line each, so that the Drive outlives a process that is killed.
//!
//! A line is written with one `write` and is never synced: what a killed
//! process wrote is in the page cache, and the kernel is not what dies here. A
//! last line without its newline is a change that was never made.

use std::fs::File;
use std::io::{Seek as _, SeekFrom, Write as _};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use proton_drive_rs::proton_sdk::ids::NodeUid;
use serde::{Deserialize, Serialize};

use super::fake_drive::{FileData, Remote, uid};

/// One line: a node as it was after a change, `None` once deleted for good.
#[derive(Serialize, Deserialize)]
struct Line {
    link: String,
    at_ms: u64,
    node: Option<NodeLine>,
}

#[derive(Serialize, Deserialize)]
struct NodeLine {
    parent: Option<String>,
    name: String,
    trashed: bool,
    created: i64,
    modified: i64,
    file: Option<FileLine>,
}

#[derive(Serialize, Deserialize)]
struct FileLine {
    media_type: String,
    block_sizes: Vec<u64>,
    #[serde(default)]
    claimed_time: Option<i64>,
    /// Oldest first, the active one last.
    revisions: Vec<(String, Vec<u8>)>,
}

/// A change read back.
pub(super) struct Change {
    pub(super) uid: NodeUid,
    pub(super) at: Instant,
    pub(super) remote: Option<Remote>,
}

pub(super) struct Journal {
    file: File,
    made: u64,
    changed: Box<dyn Fn(u64) + Send>,
}

impl Journal {
    /// Every change in the journal at `path`, oldest first. None when there is
    /// no journal yet.
    pub(super) fn read(path: &Path) -> std::io::Result<Vec<Change>> {
        let text = match std::fs::read(path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e),
        };
        let (now, now_ms) = (Instant::now(), now_ms());
        text.split_inclusive(|&byte| byte == b'\n')
            .filter(|line| line.ends_with(b"\n"))
            .map(|line| {
                let line: Line = serde_json::from_slice(line)?;
                let ago = Duration::from_millis(now_ms.saturating_sub(line.at_ms));
                Ok(Change {
                    uid: uid(&line.link),
                    at: now.checked_sub(ago).unwrap_or(now),
                    remote: line.node.map(Remote::from),
                })
            })
            .collect()
    }

    pub(super) fn open(path: &Path, changed: Box<dyn Fn(u64) + Send>) -> std::io::Result<Self> {
        // A torn last line would run into the next one.
        let whole = match std::fs::read(path) {
            Ok(text) => text
                .iter()
                .rposition(|&b| b == b'\n')
                .map_or(0, |at| at + 1),
            Err(_) => 0,
        };
        // Not opened to append: Windows cuts no file through such a handle.
        let mut file = File::options()
            .create(true)
            .write(true)
            .truncate(false)
            .open(path)?;
        file.set_len(whole as u64)?;
        file.seek(SeekFrom::End(0))?;
        Ok(Self {
            file,
            made: 0,
            changed,
        })
    }

    pub(super) fn append(&mut self, uid: &NodeUid, remote: Option<&Remote>) {
        let line = Line {
            link: uid.link_id.to_string(),
            at_ms: now_ms(),
            node: remote.map(NodeLine::from),
        };
        let mut line = serde_json::to_vec(&line).expect("a change is plain data");
        line.push(b'\n');
        self.file.write_all(&line).expect("write the Drive journal");
        self.made += 1;
        (self.changed)(self.made);
    }
}

impl From<&Remote> for NodeLine {
    fn from(remote: &Remote) -> Self {
        Self {
            parent: remote.parent.as_ref().map(|uid| uid.link_id.to_string()),
            name: remote.name.clone(),
            trashed: remote.trashed,
            created: remote.created,
            modified: remote.modified,
            file: remote.file.as_ref().map(|file| FileLine {
                media_type: file.media_type.clone(),
                block_sizes: file.block_sizes.clone(),
                claimed_time: file.claimed_time,
                revisions: file
                    .revisions
                    .iter()
                    .map(|(id, content)| (id.clone(), content.to_vec()))
                    .collect(),
            }),
        }
    }
}

impl From<NodeLine> for Remote {
    fn from(line: NodeLine) -> Self {
        Self {
            parent: line.parent.as_deref().map(uid),
            name: line.name,
            trashed: line.trashed,
            created: line.created,
            modified: line.modified,
            file: line.file.map(|file| {
                let revisions: Vec<(String, Arc<Vec<u8>>)> = file
                    .revisions
                    .into_iter()
                    .map(|(id, content)| (id, Arc::new(content)))
                    .collect();
                let (revision, content) = revisions.last().cloned().expect("a file has a revision");
                FileData {
                    claimed_size: None,
                    media_type: file.media_type,
                    revision,
                    content,
                    block_sizes: file.block_sizes,
                    claimed_time: file.claimed_time,
                    revisions,
                }
            }),
        }
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::super::fake_drive::{Entry, FakeDrive};
    use super::*;

    #[test]
    fn a_drive_on_disk_comes_back_as_it_was() {
        let path = std::env::temp_dir().join(format!("pdfs-sim-journal-{}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let made = Arc::new(AtomicU64::new(0));
        let drive = {
            let made = made.clone();
            FakeDrive::on_disk(&path, move |n| made.store(n, Ordering::SeqCst)).unwrap()
        };
        drive.device().mkdir("x");
        let file = drive.device().write("x/a", b"one");
        drive.device().write("x/a", b"two");
        drive.device().write("b", b"b");
        drive.device().rename("b", "c");
        drive.device().write("gone", b"");
        drive.device().trash("gone");
        assert_eq!(made.load(Ordering::SeqCst), 7);
        let (tree, events) = (drive.tree(), drive.event_count());
        drop(drive);

        // The process died in the middle of a write.
        let whole = std::fs::read(&path).unwrap();
        std::fs::write(&path, [whole.as_slice(), b"{\"link\":\"L9"].concat()).unwrap();
        assert_eq!(FakeDrive::tree_on_disk(&path).unwrap(), tree);
        let drive = FakeDrive::on_disk(&path, |_| {}).unwrap();
        assert_eq!(drive.tree(), tree);
        assert_eq!(drive.event_count(), events);
        assert_eq!(drive.lookup("x/a"), Some(file));
        let new = drive.device().write("d", b"d");
        assert_eq!(new, uid("L5"), "no uid is given twice");

        // And the change after the torn line is read back too.
        let tree = FakeDrive::tree_on_disk(&path).unwrap();
        assert_eq!(tree["d"], Entry::File(Arc::new(b"d".to_vec())));
        let _ = std::fs::remove_file(&path);
    }
}
