//! The FUSE side of the read path. The path itself, from the caches or from
//! Drive, is [`pdfs_vfs::reads`]; `Core` is its host. What stays here reads
//! through an open write handle or a queued write, and fills a closing file's
//! gaps from its base.

use super::*;
use pdfs_vfs::open::{ReadFailure, assemble_open_read};
use pdfs_vfs::reads::{ReadError, Reads, ReadsHost};

pub(super) use pdfs_vfs::reads::STREAM_BYPASS_MIN;

/// The errno for a failed read. Both kinds are `EIO`: an application cannot
/// tell a lost link from a broken file any better from another errno.
fn read_errno(_: ReadError) -> Errno {
    Errno::EIO
}

impl ReadsHost for Core {
    fn is_online(&self) -> bool {
        Core::is_online(self)
    }

    fn wait_online(&self, budget: Duration) -> bool {
        Core::wait_online(self, budget)
    }

    fn lost_link(&self, error: &ProtonError, what: &str) -> bool {
        Core::lost_link(self, error, what)
    }

    fn no_answer(&self, what: &str, waited: Duration) {
        self.mark_offline(what, &crate::link::no_answer(waited));
    }

    fn going_to_sleep(&self) -> bool {
        crate::sleep::is_sleeping()
    }

    fn sleep_entered(&self) -> impl Future<Output = ()> + Send {
        crate::sleep::GATE.entered()
    }

    fn landed_uid(&self, uid: &NodeUid) -> Option<NodeUid> {
        self.landed_stand_in_uid(uid).or_else(|| {
            // The row is gone once the file is trashed, while a handle still
            // open on it keeps its entry in the tree (`docs/BUGS.md` B351).
            let ino = state::lid_ino(pdfs_store::db::local_lid(&uid.to_string())?);
            let current = self.state().entries.get(&ino)?.uid.clone();
            (!is_local_uid(&current)).then_some(current)
        })
    }

    fn transfers(&self) -> Option<&TransferRegistry> {
        Some(&self.transfers)
    }
}

impl Core {
    /// The read service over this daemon's caches, with this mount as its
    /// host.
    fn reads(&self) -> Reads<Core> {
        Reads::new(
            self.reads.clone(),
            self.drive.clone(),
            self.cache.clone(),
            self.writes.clone(),
            self.rt.clone(),
            self.clone(),
        )
    }

    /// Drop any open reader for `uid`, so the next read reopens against the
    /// current revision. Called wherever cached content is evicted.
    pub(super) fn evict_reader(&self, uid: &NodeUid) {
        self.reads.evict(uid);
    }

    /// Bytes `[offset, offset + len)` of `uid`'s current content. See
    /// [`Reads::read_range`].
    pub(super) fn read_range(
        &self,
        uid: &NodeUid,
        mtime: i64,
        fsize: u64,
        offset: u64,
        len: u64,
        cache_blocks: bool,
    ) -> Result<Vec<u8>, Errno> {
        self.reads()
            .read_range(uid, mtime, fsize, offset, len, cache_blocks)
            .map_err(read_errno)
    }

    /// Bytes of `uid`'s base revision only from this machine. See
    /// [`Reads::cached_range`].
    fn cached_range(
        &self,
        uid: &NodeUid,
        mtime: i64,
        fsize: u64,
        offset: u64,
        len: u64,
    ) -> Option<Vec<u8>> {
        self.reads().cached_range(uid, mtime, fsize, offset, len)
    }

    /// Serve a read against an open write handle: stitch authored ranges (from
    /// the scratch file) and untouched ranges (from the remote base via the
    /// block cache) in order, zero-filling any region past the base.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn serve_open_read(
        &self,
        file: &Arc<File>,
        len: u64,
        uid: &NodeUid,
        base_mtime: i64,
        base_size: u64,
        written: &Intervals,
        offset: u64,
        size: u64,
    ) -> Result<Vec<u8>, Errno> {
        let read = assemble_open_read(file, len, base_size, written, offset, size, |s, n| {
            self.read_range(uid, base_mtime, base_size, s, n, true)
                .map(Some)
        })
        .map_err(|failure| open_read_errno(uid, failure))?;
        Ok(read.unwrap_or_default())
    }

    /// [`Core::serve_open_read`] from bytes already on this machine only:
    /// `Ok(None)` the moment a range of the base would have to be downloaded.
    ///
    /// The dispatch loop answers a read on a write handle with this, and hands
    /// it to a worker only when it says `None`. Fetching the base there held
    /// every request of the mount for as long as the download took, up to the
    /// read deadline (`docs/BUGS.md` B227).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn serve_open_read_local(
        &self,
        file: &Arc<File>,
        len: u64,
        uid: &NodeUid,
        base_mtime: i64,
        base_size: u64,
        written: &Intervals,
        offset: u64,
        size: u64,
    ) -> Result<Option<Vec<u8>>, Errno> {
        assemble_open_read(file, len, base_size, written, offset, size, |s, n| {
            Ok(self.cached_range(uid, base_mtime, base_size, s, n))
        })
        .map_err(|failure| open_read_errno(uid, failure))
    }

    /// Bytes `[offset, offset + size)` of file `ino` as `read` would serve
    /// them, but only from this machine: an open write handle, a queued write,
    /// or the caches. `Ok(None)` the moment any of it would have to be
    /// downloaded, and for a size still provisional (B100), which only the
    /// network settles. Short or empty past the end of the file.
    ///
    /// `copy_file_range` answers with this and leaves anything else to the
    /// kernel's read/write copy.
    pub(super) fn read_local(
        &self,
        ino: u64,
        offset: u64,
        size: u64,
    ) -> Result<Option<Vec<u8>>, Errno> {
        // A writer still open, or one whose release is still queueing it.
        let handle = self
            .state()
            .open
            .reader(ino)
            .map(|v| (v.file, v.len, v.uid, v.base_mtime, v.base_size, v.written));
        if let Some((file, len, uid, base_mtime, base_size, written)) = handle {
            return self.serve_open_read_local(
                &file, len, &uid, base_mtime, base_size, &written, offset, size,
            );
        }
        let (uid, mtime, fsize, provisional) = {
            let st = self.state();
            match st.entries.get(&ino) {
                Some(e) if e.node.is_file() => (
                    e.uid.clone(),
                    e.node.modification_time,
                    node_size(&e.node),
                    matches!(
                        &e.node.kind,
                        NodeKind::File {
                            claimed_size: None,
                            ..
                        }
                    ),
                ),
                Some(_) => return Err(Errno::EISDIR),
                None => return Err(Errno::ENOENT),
            }
        };
        let uid = match is_local_uid(&uid) {
            true => self.landed_stand_in_uid(&uid).unwrap_or(uid),
            false => uid,
        };
        if let Some(pending) = self.writes.queued(&uid) {
            let m = &pending.meta;
            let file = File::open(&pending.path).map_err(|e| {
                error!(%uid, path = %pending.path.display(), error = %e, "open staged blob failed");
                Errno::EIO
            })?;
            let mut written = Intervals::default();
            for &(s, e) in &m.authored {
                written.add(s, e);
            }
            return self.serve_open_read_local(
                &Arc::new(file),
                m.len,
                &uid,
                m.base_mtime,
                m.base_size,
                &written,
                offset,
                size,
            );
        }
        // Created here and never written: an empty file.
        if is_local_uid(&uid) {
            return Ok(Some(Vec::new()));
        }
        if provisional {
            return Ok(None);
        }
        if offset >= fsize || size == 0 {
            return Ok(Some(Vec::new()));
        }
        Ok(self.cached_range(&uid, mtime, fsize, offset, size.min(fsize - offset)))
    }

    /// The largest amount [`Core::fill_gaps_cached`] will copy out of the local
    /// caches while a `release(2)` is in progress.
    ///
    /// The point of the cached fill is that editing a file the mount already
    /// holds costs nothing extra; it is not to reconstruct arbitrarily large
    /// files on the dispatch loop. Past this budget the blob stays incomplete
    /// and the drain finishes it, which is the same work in a place where it
    /// blocks nobody.
    const CACHED_FILL_BUDGET: u64 = 64 * 1024 * 1024;

    /// Fill what [`Core::fill_gaps`] would, but only from bytes already on this
    /// machine, and only up to [`Core::CACHED_FILL_BUDGET`]. Ranges past the
    /// base are zeros the caller's `set_len` already wrote, so they count as
    /// filled. `written` is extended with everything that ends up resolved.
    ///
    /// This is the release-time half of gap filling. Doing the network half
    /// there as well is what froze the whole mount for the length of a download
    /// (audit F1): the closing file's untouched ranges are allowed to stay
    /// unresolved in the staged blob — `StagedWrite::complete` is false, reads
    /// resolve the gaps against the base, and `drain_revision` fills them on the
    /// drain thread before it uploads. What is left here is the case where
    /// filling is free, which is also the common one: a file that was read
    /// before it was edited.
    pub(super) fn fill_gaps_cached(
        &self,
        uid: &NodeUid,
        file: &File,
        len: u64,
        base_mtime: i64,
        base_size: u64,
        written: &mut Intervals,
    ) {
        let mut budget = Self::CACHED_FILL_BUDGET;
        for (s, e, authored) in written.clone().segments(0, len) {
            if authored {
                continue;
            }
            let bend = e.min(base_size);
            if s < bend {
                let want = bend - s;
                if want > budget {
                    continue;
                }
                let Some(bytes) = self.cached_range(uid, base_mtime, base_size, s, want) else {
                    continue;
                };
                if let Err(error) = file.write_all_at(&bytes, s) {
                    warn!(%uid, %error, "cached gap-fill write failed");
                    continue;
                }
                budget -= want;
                written.add(s, bend);
            }
            // Past the base there is nothing to fetch: the resize zeroed it, so
            // those bytes are already the file's content.
            if e > base_size {
                written.add(s.max(base_size), e);
            }
        }
    }

    /// Fill every unauthored range of a scratch/staged file that overlaps its
    /// base with the base's bytes, so the file becomes the complete new content.
    ///
    /// This is the step a partial overwrite cannot skip: only the authored bytes
    /// were ever written to disk, and a revision upload sends the whole file.
    /// The gaps come from the *remote base* (through the block cache, so a small
    /// edit of a large file does not pull all of it), which is exactly why this
    /// can fail with no network — see `StagedWrite`.
    pub(super) fn fill_gaps(
        &self,
        uid: &NodeUid,
        file: &File,
        len: u64,
        base_mtime: i64,
        base_size: u64,
        written: &Intervals,
    ) -> Result<(), Errno> {
        file.set_len(len).map_err(|e| {
            error!(%uid, error = %e, "resize scratch file failed");
            Errno::EIO
        })?;
        for (s, e, authored) in written.segments(0, len) {
            if authored {
                continue;
            }
            let bend = e.min(base_size);
            if s >= bend {
                continue; // wholly past the base: already zero-filled on disk
            }
            let bytes = self
                .reads()
                .read_range_remote(uid, base_mtime, base_size, s, bend - s, true)
                .map_err(read_errno)?;
            file.write_all_at(&bytes, s).map_err(|err| {
                error!(%uid, error = %err, "scratch gap-fill write failed");
                Errno::EIO
            })?;
        }
        Ok(())
    }
}

/// The errno for a read of an open file that failed: the base's own, or
/// `EIO` for the scratch file.
fn open_read_errno(uid: &NodeUid, failure: ReadFailure<Errno>) -> Errno {
    match failure {
        ReadFailure::Base(errno) => errno,
        ReadFailure::Scratch(error) => {
            warn!(%uid, %error, "scratch read failed");
            Errno::EIO
        }
    }
}
