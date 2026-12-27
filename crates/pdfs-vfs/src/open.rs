//! A file open for writing, and a released write waiting for its upload.
//!
//! Authored bytes go to a scratch file on disk, not to memory. [`Intervals`]
//! says which bytes of it were written here; the rest of the file still comes
//! from the remote base. On release the handle becomes a [`PendingRevision`]:
//! the staged blob and what its gaps refer to.

use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use parking_lot::Mutex;

use crate::pio::FileExt as _;

use pdfs_drive::{node_revision_id, node_size};
use pdfs_store::cache::StagedWrite;
use proton_drive_rs::Node;
use proton_drive_rs::proton_sdk::ids::NodeUid;

/// A set of non-overlapping `[start, end)` byte ranges, kept sorted and merged.
/// Tracks which bytes of a [`WriteHandle`]'s scratch file were authored locally
/// (vs. still living only in the remote base), so reads and the commit gap-fill
/// know which regions to pull from the network.
#[derive(Clone, Default)]
pub struct Intervals(pub Vec<(u64, u64)>);

impl Intervals {
    /// Mark `[start, end)` as authored, coalescing with any touching ranges.
    pub fn add(&mut self, start: u64, end: u64) {
        if start >= end {
            return;
        }
        // The ranges that touch the new one, found without a look at the rest: a
        // file written in scattered pieces has one range for each.
        let from = self.0.partition_point(|&(_, e)| e < start);
        let to = self.0.partition_point(|&(s, _)| s <= end);
        match self.0.get(from..to) {
            Some(&[(s, _), ..]) => {
                let last = self.0[to - 1].1;
                self.0[from] = (s.min(start), last.max(end));
                self.0.drain(from + 1..to);
            }
            _ => self.0.insert(from, (start, end)),
        }
    }

    /// Drop everything at or beyond `len` (a shrink/truncate).
    pub fn clip(&mut self, len: u64) {
        self.0.retain(|&(s, _)| s < len);
        for iv in &mut self.0 {
            iv.1 = iv.1.min(len);
        }
    }

    /// Split `[start, end)` into contiguous `(s, e, authored)` segments, in
    /// order. `authored == true` means the bytes live in the scratch file;
    /// `false` means they must come from the remote base (or are a hole).
    pub fn segments(&self, start: u64, end: u64) -> Vec<(u64, u64, bool)> {
        let mut out = Vec::new();
        let mut pos = start;
        let from = self.0.partition_point(|&(_, e)| e <= start);
        for &(s, e) in &self.0[from..] {
            if s >= end {
                break;
            }
            let ws = s.max(start);
            let we = e.min(end);
            if pos < ws {
                out.push((pos, ws, false));
            }
            out.push((ws, we, true));
            pos = we;
        }
        if pos < end {
            out.push((pos, end, false));
        }
        out
    }
}

/// State for a file opened for writing. Authored bytes are staged in an on-disk
/// scratch file (positional reads/writes) rather than RAM, so a multi-GiB write
/// never balloons the daemon. On flush/release the scratch file — gap-filled
/// from the remote base where untouched — is streamed up as one new revision,
/// since the SDK seals whole revisions rather than byte ranges.
pub struct WriteHandle {
    pub ino: u64,
    pub uid: NodeUid,
    /// Disk-backed staging buffer. Shared (`Arc`) so reads can use it without
    /// holding the state lock across I/O. Accessed positionally (`read_at`/
    /// `write_at`), so a clone never disturbs another's file offset.
    pub file: Arc<File>,
    /// Scratch file path, removed on release.
    pub path: PathBuf,
    /// Byte ranges authored into `file`. Everything else in `[0, len)` is base.
    pub written: Intervals,
    /// Logical file size (may exceed authored bytes after a truncate-extend).
    pub len: u64,
    /// Size of the remote base at open, for serving untouched ranges.
    pub base_size: u64,
    /// Modification time of the remote base at open, validating its block cache.
    pub base_mtime: i64,
    /// Server revision id of the remote base at open, if it had one. This is the
    /// stable identity the drain conflict-checks against: `base_mtime` alone
    /// drifts when the server re-stamps the *same* revision, which reads as a
    /// spurious conflict (see B16/B25). `None` for a file with no sealed remote
    /// revision, or one read through a surface that does not carry the id.
    pub base_revision_id: Option<String>,
    /// Whether anything diverged from the remote and needs an upload.
    pub dirty: bool,
    /// The modification time a program set through this handle or on the file
    /// while it is open, in epoch seconds. A later write drops it, as it gives
    /// a file on a local disk a new time.
    pub mtime: Option<i64>,
    /// Number of file handles currently sharing this scratch state.
    pub open_count: usize,
    /// Counts the changes to what this handle holds: every write, resize,
    /// recorded `fallocate` and rebase. An fsync records the generation it
    /// made durable.
    pub generation: u64,
    /// Held across an fsync, from reading the handle to writing its sidecar,
    /// and holding the last generation made durable. Two overlapping fsyncs
    /// on the same file then cannot write their sidecars in reverse order and
    /// leave the older one on disk.
    pub barrier: Arc<Mutex<u64>>,
}

impl WriteHandle {
    /// A handle on a file `create` just made: an empty base, so everything
    /// written through it is authored.
    ///
    /// The base is `node` as it actually exists — the empty file the server just
    /// minted, or a queued create's placeholder — never the local clock or a
    /// blank. `queue_revision` turns it into `StagedWrite::based_on` and the
    /// drain compares the remote against that. A `now_secs()` mtime differs from
    /// the server's stamp by the create round-trip. A missing revision id drops
    /// the check to `(mtime, size)`, and moving or renaming the file advances
    /// its mtime on the server. Either way the first write to a brand-new file
    /// lands as a conflict copy of its own empty create (`docs/BUGS.md` B113).
    pub fn created(ino: u64, node: &Node, file: File, path: PathBuf) -> Self {
        Self {
            ino,
            uid: node.uid.clone(),
            file: Arc::new(file),
            path,
            written: Intervals::default(),
            len: 0,
            base_size: 0,
            base_mtime: node.modification_time,
            base_revision_id: node_revision_id(node),
            dirty: false,
            mtime: None,
            open_count: 0,
            generation: 0,
            barrier: Arc::default(),
        }
    }

    /// Record the modification time a program set on the file, for the upload
    /// of what this handle wrote.
    pub fn set_mtime(&mut self, seconds: i64) {
        self.mtime = Some(seconds);
        self.generation += 1;
    }

    /// Write over `node` from now on: a revision this daemon has just put on the
    /// server under the handle, by sealing an upload or by landing the queued
    /// create the handle was opened on. The base the handle opened over is gone,
    /// and keeping it would make the drain read our own revision as another
    /// device's edit.
    pub fn rebase_onto(&mut self, node: &Node) {
        self.base_mtime = node.modification_time;
        self.base_size = node_size(node);
        self.base_revision_id = node_revision_id(node);
        self.generation += 1;
    }

    /// Resize the file to `size`, as `setattr` does through an open handle.
    ///
    /// The scratch file goes first: a resize it refuses (a full disk on a
    /// grow) fails with nothing recorded. Otherwise the length and the
    /// authored ranges would describe bytes the scratch file does not hold,
    /// and the call would have succeeded.
    pub fn resize(&mut self, size: u64) -> std::io::Result<()> {
        self.file.set_len(size)?;
        if size < self.len {
            // Shrink: drop authored ranges past the new end.
            self.written.clip(size);
        } else if size > self.len {
            // Grow: the new tail is defined as zeros, so claim it as authored
            // rather than base content.
            self.written.add(self.len, size);
        }
        self.len = size;
        self.dirty = true;
        self.mtime = None;
        self.generation += 1;
        Ok(())
    }

    /// Record an `fallocate` of `[offset, end)` that the scratch file took.
    /// Zeroed or punched bytes read as zero, so they count as written: left
    /// unwritten, the commit refilled them from the remote base and undid
    /// them. Returns the new length if the file grew.
    pub fn record_fallocate(&mut self, kind: Fallocate, offset: u64, end: u64) -> Option<u64> {
        let (written, grown) = kind.effect(offset, end, self.len);
        if let Some((from, to)) = written {
            self.written.add(from, to);
            self.dirty = true;
        }
        if let Some(end) = grown {
            self.len = end;
            self.dirty = true;
        }
        if written.is_some() || grown.is_some() {
            self.mtime = None;
            self.generation += 1;
        }
        grown
    }

    /// What a read needs of this handle, copied out so no lock is held
    /// across the read.
    pub fn read_view(&self) -> ReadView {
        ReadView {
            file: self.file.clone(),
            len: self.len,
            uid: self.uid.clone(),
            base_mtime: self.base_mtime,
            base_size: self.base_size,
            written: self.written.clone(),
        }
    }

    /// Account for `[offset, end)` having been written through this handle.
    ///
    /// A write past the end leaves a hole that reads as zeros, exactly like a
    /// grow through `setattr`, so the hole is authored too. Left unauthored, a
    /// hole below the base size was refilled from the base at commit: a file
    /// shrunk and then written past its new end got its old bytes back.
    pub fn record_write(&mut self, offset: u64, end: u64) {
        if offset > self.len {
            self.written.add(self.len, offset);
        }
        self.written.add(offset, end);
        self.len = self.len.max(end);
        self.dirty = true;
        self.mtime = None;
        self.generation += 1;
    }
}

/// The files open through one tree: write handles by inode, file handles
/// by `fh`, and the inodes whose last handle is being released.
///
/// One `fh` counter serves file and directory handles, so the two never
/// collide in the kernel's one space of handle numbers.
pub struct OpenFiles {
    /// Write state by inode. Concurrent writers share the scratch file.
    writes: HashMap<u64, WriteHandle>,
    /// Inodes whose last write handle a release has taken out of
    /// [`OpenFiles::writes`] and is still queueing, with a read view of what
    /// they held. `close(2)` returns before the queueing ends, and in between
    /// the edit is in neither the handles nor the queue. A check for changes
    /// not on Drive yet looks here, and so does a read: without the view, a
    /// read on a worker in that window was served Drive's older revision.
    retiring: HashMap<u64, ReadView>,
    /// The inode each write `fh` is open on. Read-only opens use `fh` 0 and
    /// have no entry.
    handles: HashMap<u64, u64>,
    /// One frozen listing per open directory handle, taken at `opendir`.
    ///
    /// `readdir` resumes from an offset into the listing it is walking, so
    /// that listing has to stay the same across the calls of one `getdents`
    /// sequence. Rebuilt live, a create or a trash landing between two pages
    /// shifted every later entry, and the caller silently skipped or repeated
    /// whatever crossed the page boundary (`docs/BUGS.md` B43).
    dirs: HashMap<u64, Arc<DirListing>>,
    next_fh: u64,
}

/// One directory's entries as `readdir` reports them: `(ino, is_dir, name)`
/// per entry, in reply order, starting with `.` and `..`.
pub type DirListing = Vec<(u64, bool, String)>;

/// The entries of `listing` a `readdir` at `offset` replies with, each with
/// the offset that resumes after it.
pub fn dir_page(
    listing: &DirListing,
    offset: u64,
) -> impl Iterator<Item = (u64, &(u64, bool, String))> {
    listing
        .iter()
        .enumerate()
        .skip(offset as usize)
        .map(|(i, entry)| ((i + 1) as u64, entry))
}

impl Default for OpenFiles {
    fn default() -> Self {
        Self {
            writes: HashMap::new(),
            retiring: HashMap::new(),
            handles: HashMap::new(),
            dirs: HashMap::new(),
            next_fh: 1,
        }
    }
}

/// What a release of one file handle left behind.
pub enum Released {
    /// The handle was not a write handle, or was already gone.
    NotWriting,
    /// Other handles still share the inode's write state.
    StillOpen { ino: u64 },
    /// The last handle: the write state, now the caller's to queue. The inode
    /// stays [releasing](OpenFiles::owed) until
    /// [`OpenFiles::finish_release`].
    Last(Box<WriteHandle>),
}

impl OpenFiles {
    /// A new handle number, for a file or a directory.
    pub fn next_fh(&mut self) -> u64 {
        let fh = self.next_fh;
        self.next_fh += 1;
        fh
    }

    /// Open a directory handle on a snapshot of its listing. Returns the
    /// handle number.
    pub fn open_dir(&mut self, listing: DirListing) -> u64 {
        let fh = self.next_fh();
        self.dirs.insert(fh, Arc::new(listing));
        fh
    }

    /// The listing directory handle `fh` was opened on.
    pub fn dir(&self, fh: u64) -> Option<Arc<DirListing>> {
        self.dirs.get(&fh).cloned()
    }

    /// Close directory handle `fh`.
    pub fn close_dir(&mut self, fh: u64) {
        self.dirs.remove(&fh);
    }

    /// Open a write handle on `ino`: share the inode's write state, or start
    /// it with `start`. Returns the handle number.
    pub fn open_writer(&mut self, ino: u64, start: impl FnOnce() -> WriteHandle) -> u64 {
        let fh = self.next_fh();
        self.writes.entry(ino).or_insert_with(start).open_count += 1;
        self.handles.insert(fh, ino);
        fh
    }

    /// The write state of `ino`, if a handle has it open for writing.
    pub fn writer(&self, ino: u64) -> Option<&WriteHandle> {
        self.writes.get(&ino)
    }

    pub fn writer_mut(&mut self, ino: u64) -> Option<&mut WriteHandle> {
        self.writes.get_mut(&ino)
    }

    /// What a read of `ino` serves from instead of Drive: an open writer's
    /// scratch file, or one a release is still queueing.
    pub fn reader(&self, ino: u64) -> Option<ReadView> {
        match self.writes.get(&ino) {
            Some(writer) => Some(writer.read_view()),
            None => self.retiring.get(&ino).cloned(),
        }
    }

    /// The inode write handle `fh` is open on.
    pub fn ino_of(&self, fh: u64) -> Option<u64> {
        self.handles.get(&fh).copied()
    }

    /// The write state behind file handle `fh`.
    pub fn by_fh(&self, fh: u64) -> Option<&WriteHandle> {
        self.writes.get(&self.ino_of(fh)?)
    }

    pub fn by_fh_mut(&mut self, fh: u64) -> Option<&mut WriteHandle> {
        let ino = self.ino_of(fh)?;
        self.writes.get_mut(&ino)
    }

    /// Whether `ino` is open for writing.
    pub fn is_writing(&self, ino: u64) -> bool {
        self.writes.contains_key(&ino)
    }

    /// Whether `ino` is being written or held by a write handle.
    pub fn is_busy(&self, ino: u64) -> bool {
        self.is_writing(ino) || self.handles.values().any(|&held| held == ino)
    }

    /// Every inode with changes that may not be queued yet: open for writing,
    /// or released and still queueing. `dirty_only` leaves out write handles
    /// that changed nothing.
    pub fn owed(&self, dirty_only: bool) -> impl Iterator<Item = u64> + '_ {
        self.writes
            .iter()
            .filter(move |(_, w)| !dirty_only || w.dirty)
            .map(|(&ino, _)| ino)
            .chain(self.retiring.keys().copied())
    }

    /// Every write state, to rebase or inspect in place.
    pub fn writers_mut(&mut self) -> impl Iterator<Item = &mut WriteHandle> {
        self.writes.values_mut()
    }

    /// Release file handle `fh`. On the last handle of an inode, the write
    /// state is handed back and the inode is marked as releasing.
    pub fn release(&mut self, fh: u64) -> Released {
        let Some(ino) = self.handles.remove(&fh) else {
            return Released::NotWriting;
        };
        let Some(writer) = self.writes.get_mut(&ino) else {
            return Released::NotWriting;
        };
        writer.open_count = writer.open_count.saturating_sub(1);
        if writer.open_count > 0 {
            return Released::StillOpen { ino };
        }
        let writer = self.writes.remove(&ino).expect("looked up above");
        self.retiring.insert(ino, writer.read_view());
        Released::Last(Box::new(writer))
    }

    /// The release of `ino` has queued what it wrote.
    pub fn finish_release(&mut self, ino: u64) {
        self.retiring.remove(&ino);
    }

    /// Take every write state, for a stop that queues what open handles
    /// wrote. Forgets every handle.
    pub fn take_all(&mut self) -> Vec<WriteHandle> {
        self.handles.clear();
        self.writes.drain().map(|(_, writer)| writer).collect()
    }

    /// Put write state in place directly, for tests that build a tree.
    pub fn insert_writer(&mut self, writer: WriteHandle) {
        self.writes.insert(writer.ino, writer);
    }

    /// Drop the write state of `ino` without queueing it, for tests.
    pub fn remove_writer(&mut self, ino: u64) -> Option<WriteHandle> {
        self.writes.remove(&ino)
    }
}

/// The Linux `fallocate(2)` mode bits a handle understands. The numbers are
/// the kernel's ABI; a FUSE adapter passes the mode through unchanged, and no
/// other platform sends one.
pub mod falloc {
    pub const KEEP_SIZE: i32 = 0x01;
    pub const PUNCH_HOLE: i32 = 0x02;
    pub const ZERO_RANGE: i32 = 0x10;

    #[cfg(target_os = "linux")]
    const _: () = assert!(
        KEEP_SIZE == libc::FALLOC_FL_KEEP_SIZE
            && PUNCH_HOLE == libc::FALLOC_FL_PUNCH_HOLE
            && ZERO_RANGE == libc::FALLOC_FL_ZERO_RANGE
    );
}

/// What an `fallocate` mode does to a write handle, for the modes it can
/// record (`docs/BUGS.md` B224).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fallocate {
    /// Reserve space; past the end it grows the file unless `keep_size`.
    Allocate { keep_size: bool },
    /// Deallocate a range inside the file, which then reads as zero.
    Punch,
    /// Zero a range; past the end it grows the file unless `keep_size`.
    Zero { keep_size: bool },
}

impl Fallocate {
    /// The kind of `mode`, or `None` for a mode a handle cannot record.
    pub fn from_mode(mode: i32) -> Option<Self> {
        const KEEP: i32 = falloc::KEEP_SIZE;
        const PUNCH: i32 = falloc::PUNCH_HOLE;
        const ZERO: i32 = falloc::ZERO_RANGE;
        match mode {
            0 => Some(Fallocate::Allocate { keep_size: false }),
            KEEP => Some(Fallocate::Allocate { keep_size: true }),
            m if m == PUNCH | KEEP => Some(Fallocate::Punch),
            ZERO => Some(Fallocate::Zero { keep_size: false }),
            m if m == ZERO | KEEP => Some(Fallocate::Zero { keep_size: true }),
            _ => None,
        }
    }

    /// For `[offset, end)` on a file `len` bytes long: the range that now
    /// reads as zero and must count as written, and the new length if it grew.
    pub fn effect(self, offset: u64, end: u64, len: u64) -> (Option<(u64, u64)>, Option<u64>) {
        let grow = |keep_size: bool| (!keep_size && end > len).then_some(end);
        let zeroed = |to: u64| (offset < to).then_some((offset, to));
        match self {
            // Space past the old end reads as zero, and nothing before it moved.
            Self::Allocate { keep_size } => {
                (grow(keep_size).map(|end| (len, end)), grow(keep_size))
            }
            Self::Punch => (zeroed(end.min(len)), None),
            Self::Zero { keep_size } => {
                let to = if keep_size { end.min(len) } else { end };
                (zeroed(to), grow(keep_size))
            }
        }
    }
}

/// What a read of a file open for writing, or just released, serves from:
/// the authored ranges of the scratch file, and the remote base for the
/// rest.
#[derive(Clone)]
pub struct ReadView {
    pub file: Arc<File>,
    pub len: u64,
    pub uid: NodeUid,
    pub base_mtime: i64,
    pub base_size: u64,
    pub written: Intervals,
}

/// The bytes `[offset, offset + size)` of a file open for writing: authored
/// ranges from its scratch `file`, the rest from its base through `base`,
/// and zeros past the base. `Ok(None)` when `base` says it cannot answer.
/// `base` gets `(offset, len)` of a range below the base size.
pub fn assemble_open_read<E>(
    file: &File,
    len: u64,
    base_size: u64,
    written: &Intervals,
    offset: u64,
    size: u64,
    mut base: impl FnMut(u64, u64) -> Result<Option<Vec<u8>>, E>,
) -> Result<Option<Vec<u8>>, ReadFailure<E>> {
    if offset >= len || size == 0 {
        return Ok(Some(Vec::new()));
    }
    let end = offset.saturating_add(size).min(len);
    let mut out = Vec::with_capacity((end - offset) as usize);
    for (s, e, authored) in written.segments(offset, end) {
        if authored {
            let mut buf = vec![0u8; (e - s) as usize];
            file.read_exact_at(&mut buf, s)
                .map_err(ReadFailure::Scratch)?;
            out.extend_from_slice(&buf);
        } else {
            let bend = e.min(base_size);
            if s < bend {
                match base(s, bend - s).map_err(ReadFailure::Base)? {
                    Some(bytes) => out.extend_from_slice(&bytes),
                    None => return Ok(None),
                }
            }
            // Anything past the base is a hole: zero-fill.
            let zeros = e.saturating_sub(s.max(base_size));
            out.resize(out.len() + zeros as usize, 0);
        }
    }
    Ok(Some(out))
}

/// Why [`assemble_open_read`] failed.
#[derive(Debug)]
pub enum ReadFailure<E> {
    /// Reading the scratch file failed.
    Scratch(std::io::Error),
    /// Reading the base failed, with the caller's own error.
    Base(E),
}

/// Why staging a write failed.
#[derive(Debug)]
pub enum WriteError {
    /// The disk holding the scratch file is full. Not a broken file: the
    /// caller says so, so the application can take its out-of-space path, and
    /// frees what the cache holds on the same disk.
    NoSpace,
    /// Any other failure to write the scratch file.
    Io(std::io::Error),
}

impl std::fmt::Display for WriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WriteError::NoSpace => f.write_str("no space left for the scratch file"),
            WriteError::Io(error) => write!(f, "scratch write failed: {error}"),
        }
    }
}

impl std::error::Error for WriteError {}

/// Write `data` at `offset` into a handle's scratch file. Positional, so it
/// needs no lock on the handle: the caller records the range with
/// [`WriteHandle::record_write`] afterwards, and only on success.
pub fn stage_write(file: &File, offset: u64, data: &[u8]) -> Result<(), WriteError> {
    file.write_all_at(data, offset).map_err(|error| {
        if error.kind() == std::io::ErrorKind::StorageFull {
            WriteError::NoSpace
        } else {
            WriteError::Io(error)
        }
    })
}

/// A released write whose upload has not happened yet.
///
/// The bytes live in the content cache's staging dir and the intent lives in the
/// `pending_op` table; this pairs them in memory so a read can be served without
/// a database round trip.
#[derive(Clone)]
pub struct PendingRevision {
    /// Staged blob holding the written bytes.
    pub path: PathBuf,
    /// Which of those bytes are real, and what base the gaps refer to.
    pub meta: StagedWrite,
}

/// Fold the staged blob of an undrained write into the blob at `src` that is
/// about to supersede it, so the newer write inherits the older one's bytes
/// instead of losing them.
///
/// Only the ranges the older write authored and the newer one did not are
/// copied, so a small edit over a small edit moves almost nothing. What neither
/// wrote is untouched remote content, which is why `base_size`, `base_mtime` and
/// the baseline all come from the write being superseded: that is the revision
/// those ranges were last observed against, and the one the drain must gap-fill
/// and conflict-check them against.
pub fn merge_over_pending(
    meta: &mut StagedWrite,
    src: &Path,
    previous: &PendingRevision,
) -> std::io::Result<()> {
    let mut written = Intervals::default();
    for &(s, e) in &meta.authored {
        written.add(s, e);
    }
    let mut earlier = Intervals::default();
    for &(s, e) in &previous.meta.authored {
        earlier.add(s, e);
    }
    let blob = File::open(&previous.path)?;
    let dst = std::fs::OpenOptions::new().write(true).open(src)?;
    for (s, e, authored) in written.clone().segments(0, meta.len) {
        if authored {
            continue;
        }
        for (ps, pe, have) in earlier.segments(s, e.min(previous.meta.len)) {
            if !have {
                continue;
            }
            let mut buf = vec![0u8; (pe - ps) as usize];
            blob.read_exact_at(&mut buf, ps)?;
            dst.write_all_at(&buf, ps)?;
            written.add(ps, pe);
        }
    }
    dst.sync_all()?;
    meta.base_size = previous.meta.base_size;
    meta.base_mtime = previous.meta.base_mtime;
    meta.based_on = previous.meta.based_on.clone();
    meta.authored = written
        .segments(0, meta.len)
        .into_iter()
        .filter(|&(_, _, authored)| authored)
        .map(|(s, e, _)| (s, e))
        .collect();
    meta.complete = StagedWrite::covers(&meta.authored, meta.len);
    Ok(())
}

/// Seed a truncate scratch file from a queued revision.
///
/// `File` writes use an explicit offset so this is independent of either
/// descriptor's cursor and remains correct when the destination came from the
/// cache's scratch allocator.
pub fn copy_pending_for_truncate(
    pending: &PendingRevision,
    destination: &File,
) -> std::io::Result<()> {
    let source = File::open(&pending.path)?;
    destination.set_len(0)?;
    let mut offset = 0u64;
    let mut buffer = vec![0u8; 1024 * 1024];
    loop {
        let count = source.read_at(&mut buffer, offset)?;
        if count == 0 {
            break;
        }
        destination.write_all_at(&buffer[..count], offset)?;
        offset += count as u64;
    }
    destination.set_len(offset)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every range added in any order gives the bytes a plain map of them says.
    #[test]
    fn ranges_added_in_any_order_cover_the_bytes_written() {
        let mut seed = 7u64;
        let mut next = |below: u64| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) % below
        };
        for _ in 0..500 {
            let mut iv = Intervals::default();
            let mut bytes = [false; 64];
            for _ in 0..next(20) {
                let start = next(64);
                let end = (start + next(12)).min(64);
                iv.add(start, end);
                bytes[start as usize..end as usize].fill(true);
            }
            assert!(iv.0.windows(2).all(|w| w[0].1 < w[1].0), "{:?}", iv.0);
            let (from, to) = (next(32), 32 + next(33));
            let mut at = from;
            for (s, e, authored) in iv.segments(from, to) {
                assert!(s == at && s < e);
                assert!((s..e).all(|i| bytes[i as usize] == authored));
                at = e;
            }
            assert_eq!(at, to);
        }
    }

    use proton_drive_rs::NodeKind;
    use proton_drive_rs::proton_sdk::ids::{LinkId, VolumeId};
    use std::io::Write;

    /// Flatten `segments` into a readable form for assertions.
    fn segs(iv: &Intervals, start: u64, end: u64) -> Vec<(u64, u64, bool)> {
        iv.segments(start, end)
    }

    #[test]
    fn append_merges_into_one_run() {
        // Sequential writes (an append) coalesce into a single authored range.
        let mut iv = Intervals::default();
        iv.add(0, 10);
        iv.add(10, 20);
        iv.add(20, 25);
        assert_eq!(segs(&iv, 0, 25), vec![(0, 25, true)]);
    }

    #[test]
    fn partial_overwrite_leaves_base_gap() {
        // Author [0,4) and [8,12); [4,8) stays base. A read of [0,12) must stitch
        // authored / base / authored in order.
        let mut iv = Intervals::default();
        iv.add(0, 4);
        iv.add(8, 12);
        assert_eq!(
            segs(&iv, 0, 12),
            vec![(0, 4, true), (4, 8, false), (8, 12, true)]
        );
    }

    #[test]
    fn overlapping_writes_coalesce() {
        let mut iv = Intervals::default();
        iv.add(0, 10);
        iv.add(5, 15);
        iv.add(14, 20);
        assert_eq!(segs(&iv, 0, 20), vec![(0, 20, true)]);
    }

    #[test]
    fn segments_clamp_to_request_window() {
        let mut iv = Intervals::default();
        iv.add(0, 100);
        // A sub-window of one big authored range is a single authored segment.
        assert_eq!(segs(&iv, 20, 50), vec![(20, 50, true)]);
        // A window entirely outside any authored range is all base.
        let empty = Intervals::default();
        assert_eq!(segs(&empty, 0, 8), vec![(0, 8, false)]);
    }

    #[test]
    fn truncate_shrink_drops_tail() {
        // Grow-then-shrink: clip removes/truncates authored ranges past the end.
        let mut iv = Intervals::default();
        iv.add(0, 100);
        iv.clip(40);
        assert_eq!(segs(&iv, 0, 40), vec![(0, 40, true)]);
        // Authored ranges wholly past the new end disappear.
        let mut iv2 = Intervals::default();
        iv2.add(0, 10);
        iv2.add(50, 60);
        iv2.clip(40);
        assert_eq!(segs(&iv2, 0, 40), vec![(0, 10, true), (10, 40, false)]);
    }

    #[test]
    fn truncate_extend_authors_zero_tail() {
        // setattr grow claims the new tail as authored (defined zeros), so commit
        // never pulls it from the base.
        let mut iv = Intervals::default();
        iv.add(0, 10); // base content authored over
        let old_len = 10u64;
        let new_len = 30u64;
        iv.add(old_len, new_len);
        assert_eq!(segs(&iv, 0, 30), vec![(0, 30, true)]);
    }

    fn uid(link: &str) -> NodeUid {
        NodeUid::new(VolumeId::from("vol"), LinkId::from(link))
    }

    fn node(link: &str, _parent: &str, name: &str, _is_dir: bool) -> Node {
        Node {
            uid: uid(link),
            parent_uid: Some(uid("root")),
            kind: NodeKind::File {
                media_type: "text/plain".into(),
                total_size_on_storage: 0,
                active_revision_state: None,
                active_revision_id: None,
                content_sha1: None,
                claimed_size: Some(0),
                claimed_modification_time: None,
            },
            name: name.into(),
            creation_time: 100,
            modification_time: 100,
            trashed: false,
            is_shared: false,
            is_shared_publicly: false,
            signature_email: None,
            membership: None,
            photo: None,
            album: None,
            verification: Default::default(),
            direct_role: None,
            share_id: None,
        }
    }

    fn handle(len: u64, base_size: u64) -> WriteHandle {
        // A path of its own per handle: on Windows a removed file that is
        // still open keeps its name until closed, so a second test creating
        // the same name meanwhile is refused with "Access is denied".
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("pdfs-handle-test-{}-{n}", std::process::id()));
        let file = File::create(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        WriteHandle {
            ino: 2,
            uid: uid("file"),
            file: Arc::new(file),
            path,
            written: Intervals::default(),
            len,
            base_size,
            base_mtime: 0,
            base_revision_id: None,
            dirty: false,
            open_count: 1,
            generation: 0,
            barrier: Default::default(),
            mtime: None,
        }
    }

    #[test]
    fn a_resize_the_scratch_file_refuses_changes_nothing() {
        let mut h = handle(4, 4);
        h.written.add(0, 4);
        // A read-only descriptor refuses `ftruncate`, as a full disk does a grow.
        let path = std::env::temp_dir().join(format!("pdfs-resize-test-{}", std::process::id()));
        std::fs::write(&path, b"kept").unwrap();
        h.file = Arc::new(File::open(&path).unwrap());
        let _ = std::fs::remove_file(&path);

        assert!(h.resize(10).is_err());
        assert_eq!((h.len, h.dirty), (4, false));
        assert_eq!(h.written.segments(4, 10), vec![(4, 10, false)]);

        let mut h = handle(4, 4);
        h.resize(10).unwrap();
        assert_eq!((h.len, h.dirty), (10, true));
        assert_eq!(h.written.segments(4, 10), vec![(4, 10, true)]);
    }

    /// A file created offline is written while its queued create lands. The
    /// placeholder had no revision, so the handle takes the empty file the
    /// create made as its base (docs/BUGS.md B113).
    #[test]
    fn a_handle_on_a_placeholder_is_based_on_the_create_that_landed() {
        let mut h = handle(0, 0);
        assert_eq!(h.base_revision_id, None);
        let mut landed = node("real", "root", "f.mkv", false);
        landed.modification_time = 160;
        if let NodeKind::File {
            active_revision_id, ..
        } = &mut landed.kind
        {
            *active_revision_id = Some("empty".into());
        }
        h.rebase_onto(&landed);
        assert_eq!(h.base_mtime, 160);
        assert_eq!(h.base_size, 0);
        assert_eq!(h.base_revision_id.as_deref(), Some("empty"));
    }

    #[test]
    fn a_write_past_the_end_authors_the_hole_it_leaves() {
        // Opened over a 100-byte base, shrunk to 10, then written at 50: bytes
        // 10..50 are zeros now, not the base's bytes 10..50.
        let mut h = handle(100, 100);
        h.written.clip(10);
        h.len = 10;
        h.record_write(50, 60);
        assert_eq!(h.len, 60);
        assert_eq!(
            h.written.segments(0, 60),
            vec![(0, 10, false), (10, 60, true)],
            "only the head still comes from the base"
        );
    }

    #[test]
    fn a_write_inside_the_file_leaves_the_rest_to_the_base() {
        let mut h = handle(100, 100);
        h.record_write(40, 50);
        assert_eq!(h.len, 100);
        assert_eq!(
            h.written.segments(0, 100),
            vec![(0, 40, false), (40, 50, true), (50, 100, false)]
        );
    }

    /// `/dev/full` is Linux's always-full device; Windows has none.
    #[test]
    #[cfg(target_os = "linux")]
    fn a_write_to_a_full_disk_is_no_space() {
        let full = File::options().write(true).open("/dev/full").unwrap();
        assert!(matches!(
            stage_write(&full, 0, b"bytes"),
            Err(WriteError::NoSpace)
        ));
    }

    #[test]
    fn the_last_release_hands_back_the_write_and_marks_it_releasing() {
        let mut open = OpenFiles::default();
        // As a fresh open starts it: no handle shares it yet.
        let fresh = || WriteHandle {
            open_count: 0,
            generation: 0,
            barrier: Default::default(),
            ..handle(0, 0)
        };
        let first = open.open_writer(2, fresh);
        let second = open.open_writer(2, || unreachable!("the state is shared"));
        assert_ne!(first, second);
        assert!(open.is_busy(2));

        assert!(matches!(
            open.release(first),
            Released::StillOpen { ino: 2 }
        ));
        assert!(open.is_writing(2));
        let Released::Last(writer) = open.release(second) else {
            panic!("the second release is the last");
        };
        assert_eq!(writer.ino, 2);
        assert!(!open.is_writing(2));
        assert_eq!(open.owed(false).collect::<Vec<_>>(), [2]);
        // Until the release has queued it, a read still finds what it wrote.
        assert!(open.reader(2).is_some());

        open.finish_release(2);
        assert_eq!(open.owed(false).count(), 0);
        assert!(open.reader(2).is_none());
        assert!(matches!(open.release(second), Released::NotWriting));
    }

    #[test]
    fn a_directory_handle_never_takes_a_file_handle_number() {
        let mut open = OpenFiles::default();
        let dir = open.next_fh();
        let file = open.open_writer(2, || handle(0, 0));
        assert_ne!(dir, file);
        assert_eq!(open.ino_of(file), Some(2));
        assert_eq!(open.ino_of(dir), None);
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn only_the_modes_a_handle_can_record_are_accepted() {
        let keep = libc::FALLOC_FL_KEEP_SIZE;
        assert_eq!(
            Fallocate::from_mode(0),
            Some(Fallocate::Allocate { keep_size: false })
        );
        assert_eq!(
            Fallocate::from_mode(keep),
            Some(Fallocate::Allocate { keep_size: true })
        );
        assert_eq!(
            Fallocate::from_mode(libc::FALLOC_FL_PUNCH_HOLE | keep),
            Some(Fallocate::Punch)
        );
        assert_eq!(
            Fallocate::from_mode(libc::FALLOC_FL_ZERO_RANGE),
            Some(Fallocate::Zero { keep_size: false })
        );
        for mode in [
            libc::FALLOC_FL_PUNCH_HOLE,
            libc::FALLOC_FL_COLLAPSE_RANGE,
            libc::FALLOC_FL_INSERT_RANGE,
            libc::FALLOC_FL_UNSHARE_RANGE,
        ] {
            assert_eq!(Fallocate::from_mode(mode), None, "{mode:#x}");
        }
    }

    /// A zeroed range was left unwritten, so the commit filled it back in
    /// from the remote base (`docs/BUGS.md` B224).
    #[test]
    fn a_zeroed_or_punched_range_counts_as_written() {
        let zero = Fallocate::Zero { keep_size: false };
        assert_eq!(zero.effect(10, 20, 100), (Some((10, 20)), None));
        assert_eq!(zero.effect(90, 120, 100), (Some((90, 120)), Some(120)));
        let zero_keep = Fallocate::Zero { keep_size: true };
        assert_eq!(zero_keep.effect(90, 120, 100), (Some((90, 100)), None));
        assert_eq!(
            Fallocate::Punch.effect(90, 120, 100),
            (Some((90, 100)), None)
        );
        assert_eq!(Fallocate::Punch.effect(120, 130, 100), (None, None));
        let alloc = Fallocate::Allocate { keep_size: false };
        assert_eq!(alloc.effect(0, 50, 100), (None, None));
        assert_eq!(alloc.effect(90, 120, 100), (Some((100, 120)), Some(120)));
        assert_eq!(
            Fallocate::Allocate { keep_size: true }.effect(90, 120, 100),
            (None, None)
        );
    }

    #[test]
    fn a_recorded_fallocate_grows_and_authors_what_it_zeroed() {
        let mut h = handle(100, 100);
        let grown = h.record_fallocate(Fallocate::Zero { keep_size: false }, 90, 120);
        assert_eq!(grown, Some(120));
        assert_eq!((h.len, h.dirty), (120, true));
        assert_eq!(
            h.written.segments(0, 120),
            vec![(0, 90, false), (90, 120, true)]
        );
    }

    #[test]
    fn a_directory_page_resumes_after_the_last_entry_it_gave() {
        let mut open = OpenFiles::default();
        let listing: DirListing = vec![
            (1, true, ".".into()),
            (1, true, "..".into()),
            (5, false, "a".into()),
            (6, false, "b".into()),
        ];
        let fh = open.open_dir(listing);
        let snapshot = open.dir(fh).unwrap();
        let first: Vec<_> = dir_page(&snapshot, 0)
            .take(3)
            .map(|(next, e)| (next, e.0))
            .collect();
        assert_eq!(first, [(1, 1), (2, 1), (3, 5)]);
        let rest: Vec<_> = dir_page(&snapshot, 3)
            .map(|(next, e)| (next, e.0))
            .collect();
        assert_eq!(rest, [(4, 6)]);
        open.close_dir(fh);
        assert!(open.dir(fh).is_none());
    }

    fn scratch(bytes: &[u8]) -> (File, PathBuf) {
        let path = std::env::temp_dir().join(format!(
            "pdfs-open-read-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut file = File::options()
            .create_new(true)
            .read(true)
            .write(true)
            .open(&path)
            .unwrap();
        file.write_all(bytes).unwrap();
        (file, path)
    }

    /// The dispatch loop answers from what is on this machine and says so
    /// when the base would have to be downloaded, for a worker to do it
    /// (`docs/BUGS.md` B227).
    #[test]
    fn a_read_needing_the_base_says_so_instead_of_fetching() {
        let (file, path) = scratch(b"ABCDEFGH");
        let mut written = Intervals::default();
        written.add(0, 4);

        let authored = assemble_open_read::<()>(&file, 8, 8, &written, 0, 4, |_, _| {
            panic!("an authored range never asks the base")
        });
        assert_eq!(authored.unwrap().as_deref(), Some(&b"ABCD"[..]));

        let missing = assemble_open_read::<()>(&file, 8, 8, &written, 2, 6, |_, _| Ok(None));
        assert_eq!(missing.unwrap(), None);

        let base = assemble_open_read::<()>(&file, 10, 8, &written, 2, 8, |s, n| {
            assert_eq!((s, n), (4, 4));
            Ok(Some(b"efgh".to_vec()))
        });
        assert_eq!(base.unwrap().as_deref(), Some(&b"CDefgh\0\0"[..]));
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(test)]
mod merge_over_pending_tests {
    use super::{PendingRevision, merge_over_pending};
    use pdfs_store::cache::{Baseline, StagedWrite};
    use std::io::Write as _;
    use std::path::PathBuf;

    /// A unique temp directory removed on drop; avoids a dev-dependency, as in
    /// `state.rs`.
    struct TempDir(PathBuf);
    impl TempDir {
        fn new() -> Self {
            use std::sync::atomic::{AtomicU64, Ordering};
            static N: AtomicU64 = AtomicU64::new(0);
            let p = std::env::temp_dir().join(format!(
                "pdfs-merge-{}-{}",
                std::process::id(),
                N.fetch_add(1, Ordering::Relaxed)
            ));
            std::fs::create_dir_all(&p).unwrap();
            TempDir(p)
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn staged(len: u64, base_size: u64, authored: &[(u64, u64)]) -> StagedWrite {
        StagedWrite {
            uid: "vol~link".into(),
            len,
            base_size,
            base_mtime: 100,
            complete: StagedWrite::covers(authored, len),
            authored: authored.to_vec(),
            based_on: Some(Baseline {
                mtime: 100,
                size: base_size,
                hash: None,
                revision_id: Some("r1".into()),
            }),
            mtime: None,
        }
    }

    /// Write a file of `len` bytes with `fill` at every offset in `ranges`.
    fn blob(
        dir: &std::path::Path,
        name: &str,
        len: u64,
        ranges: &[(u64, u64)],
        fill: u8,
    ) -> std::path::PathBuf {
        let path = dir.join(name);
        let mut bytes = vec![0u8; len as usize];
        for &(s, e) in ranges {
            bytes[s as usize..e as usize].fill(fill);
        }
        let mut f = std::fs::File::create(&path).unwrap();
        f.write_all(&bytes).unwrap();
        path
    }

    /// The case the merge exists for: two small edits to different parts of a
    /// file, the second closing before the first has drained. The second blob
    /// must come out holding both, or the first edit is silently lost.
    #[test]
    fn the_superseding_write_inherits_the_earlier_ones_bytes() {
        let dir = TempDir::new();
        let previous = PendingRevision {
            path: blob(&dir.0, "old", 64, &[(0, 16)], 0xAA),
            meta: staged(64, 64, &[(0, 16)]),
        };
        let src = blob(&dir.0, "new", 64, &[(32, 48)], 0xBB);
        let mut meta = staged(64, 64, &[(32, 48)]);

        merge_over_pending(&mut meta, &src, &previous).unwrap();

        assert_eq!(meta.authored, vec![(0, 16), (32, 48)]);
        assert!(
            !meta.complete,
            "the untouched middle still comes from the base"
        );
        let merged = std::fs::read(&src).unwrap();
        assert!(
            merged[0..16].iter().all(|&b| b == 0xAA),
            "earlier edit kept"
        );
        assert!(merged[32..48].iter().all(|&b| b == 0xBB), "newer edit kept");
    }

    /// Where they overlap, the newer write wins — it is the later state of the
    /// file, and the older bytes were never visible to anyone after it landed.
    #[test]
    fn the_newer_write_wins_the_ranges_it_authored() {
        let dir = TempDir::new();
        let previous = PendingRevision {
            path: blob(&dir.0, "old", 32, &[(0, 32)], 0xAA),
            meta: staged(32, 32, &[(0, 32)]),
        };
        let src = blob(&dir.0, "new", 32, &[(8, 16)], 0xBB);
        let mut meta = staged(32, 32, &[(8, 16)]);

        merge_over_pending(&mut meta, &src, &previous).unwrap();

        assert_eq!(meta.authored, vec![(0, 32)]);
        assert!(meta.complete, "between them they cover the file");
        let merged = std::fs::read(&src).unwrap();
        assert!(
            merged[8..16].iter().all(|&b| b == 0xBB),
            "newer edit survives"
        );
        assert!(merged[16..32].iter().all(|&b| b == 0xAA));
    }

    /// The baseline has to come from the write being superseded. This one's own
    /// "base" is the earlier *staged blob*, whose size and mtime are ours, not
    /// the server's — filling or conflict-checking against that would compare
    /// the remote to a revision it never had.
    #[test]
    fn the_baseline_is_inherited_from_the_write_being_superseded() {
        let dir = TempDir::new();
        let mut earlier = staged(64, 64, &[(0, 16)]);
        earlier.base_mtime = 42;
        earlier.base_size = 50;
        earlier.based_on = Some(Baseline {
            mtime: 42,
            size: 50,
            hash: None,
            revision_id: Some("original".into()),
        });
        let previous = PendingRevision {
            path: blob(&dir.0, "old", 64, &[(0, 16)], 0xAA),
            meta: earlier,
        };
        let src = blob(&dir.0, "new", 64, &[(32, 48)], 0xBB);
        // Opened over the staged blob, so this write thinks its base is 64/100.
        let mut meta = staged(64, 64, &[(32, 48)]);

        merge_over_pending(&mut meta, &src, &previous).unwrap();

        assert_eq!(meta.base_mtime, 42);
        assert_eq!(meta.base_size, 50);
        assert_eq!(
            meta.based_on.unwrap().revision_id.as_deref(),
            Some("original")
        );
    }

    /// A shrink must not drag the earlier write's tail back in.
    #[test]
    fn a_truncating_write_does_not_inherit_past_its_own_length() {
        let dir = TempDir::new();
        let previous = PendingRevision {
            path: blob(&dir.0, "old", 64, &[(0, 64)], 0xAA),
            meta: staged(64, 64, &[(0, 64)]),
        };
        let src = blob(&dir.0, "new", 16, &[(8, 16)], 0xBB);
        let mut meta = staged(16, 64, &[(8, 16)]);

        merge_over_pending(&mut meta, &src, &previous).unwrap();

        assert_eq!(meta.authored, vec![(0, 16)]);
        assert!(meta.complete);
        assert_eq!(std::fs::metadata(&src).unwrap().len(), 16);
    }
}
