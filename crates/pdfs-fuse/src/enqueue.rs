//! Turning what the mount was asked into queued ops: revisions, truncates,
//! creates, renames and trashes, and taking queued ops back again.

use super::*;
use pdfs_vfs::drain::commit::QueueError;

impl Core {
    /// Queue what the write handles the kernel never released hold.
    ///
    /// `close(2)` returns before the kernel sends `release`, and the stop
    /// aborts the FUSE connection with the releases still queued: a file a
    /// program had just saved was never queued, and Drive kept it as it was
    /// (`docs/BUGS.md` B190). Runs once every session has ended, so no release
    /// can race it. A handle still open in a program goes the same way, with
    /// what it wrote so far; one on an unlinked file only leaves its scratch.
    pub(crate) fn queue_unreleased_writes(&self) {
        let handles: Vec<(WriteHandle, bool)> = {
            let mut st = self.state();
            let writers = st.open.take_all();
            writers
                .into_iter()
                .map(|h| {
                    let unlinked = st.entries.get(&h.ino).is_some_and(|e| e.unlinked);
                    (h, unlinked)
                })
                .collect()
        };
        for (mut h, unlinked) in handles {
            if unlinked {
                self.cache.clear_scratch_durable(&h.path);
                let _ = std::fs::remove_file(&h.path);
                continue;
            }
            self.follow_landed_create(&mut h);
            match self.queue_revision(&mut h) {
                Ok(()) => info!(uid = %h.uid, "queued a write the kernel never released"),
                Err(error) => {
                    warn!(uid = %h.uid, ?error, "cannot queue a write the kernel never released")
                }
            }
        }
    }

    /// Accept a released write handle's bytes and queue their upload
    /// ([`Drain::queue_revision`]).
    ///
    /// [`Drain::queue_revision`]: pdfs_vfs::drain::Drain::queue_revision
    pub(super) fn queue_revision(&self, h: &mut WriteHandle) -> Result<(), Errno> {
        self.drainer().queue_revision(h).map_err(queue_errno)
    }

    /// Move a file holding a node's intended new content into staging and
    /// queue its upload ([`Drain::enqueue_staged_write`]).
    ///
    /// [`Drain::enqueue_staged_write`]: pdfs_vfs::drain::Drain::enqueue_staged_write
    pub(super) fn enqueue_staged_write(
        &self,
        uid: &NodeUid,
        ino: u64,
        src: &Path,
        meta: StagedWrite,
    ) -> Result<(), Errno> {
        self.drainer()
            .enqueue_staged_write(uid, ino, src, meta)
            .map_err(queue_errno)
    }

    /// Queue the new content of a path-based truncate
    /// ([`Drain::queue_truncate`]).
    ///
    /// [`Drain::queue_truncate`]: pdfs_vfs::drain::Drain::queue_truncate
    pub(super) fn queue_truncate(&self, ino: u64, size: u64) -> Result<(), Errno> {
        self.drainer()
            .queue_truncate(ino, size)
            .map_err(queue_errno)
    }

    /// Invent a node under `parent_uid` and queue the op that will make it
    /// real ([`Drain::queue_local_node_authorized`]), once the parent is
    /// writable.
    ///
    /// [`Drain::queue_local_node_authorized`]: pdfs_vfs::drain::Drain::queue_local_node_authorized
    pub(super) fn queue_local_node(
        &self,
        parent_uid: &NodeUid,
        name: &str,
        is_dir: bool,
        hold: bool,
    ) -> Result<Node, Errno> {
        self.require_uid_writable(parent_uid)?;
        self.drainer()
            .queue_local_node_authorized(parent_uid, name, is_dir, hold)
            .map_err(|_| Errno::EIO)
    }

    /// Queue giving a node a new parent and/or name, and apply it to the tree
    /// now ([`Drain::queue_rename_authorized`]), once the node and both
    /// parents are writable.
    ///
    /// [`Drain::queue_rename_authorized`]: pdfs_vfs::drain::Drain::queue_rename_authorized
    pub(super) fn queue_rename(
        &self,
        ino: u64,
        uid: &NodeUid,
        old_parent_uid: &NodeUid,
        new_parent_ino: u64,
        new_parent_uid: &NodeUid,
        new_name: &str,
    ) -> Result<(), Errno> {
        self.require_uid_writable(uid)?;
        self.require_uid_writable(old_parent_uid)?;
        self.require_uid_writable(new_parent_uid)?;
        self.queue_rename_authorized(
            ino,
            uid,
            old_parent_uid,
            new_parent_ino,
            new_parent_uid,
            new_name,
        )
    }

    /// Enqueue a rename whose access was linearized immediately before a
    /// replacement victim was removed. Rechecking here could reject after that
    /// destructive half had already completed.
    pub(super) fn queue_rename_authorized(
        &self,
        ino: u64,
        uid: &NodeUid,
        old_parent_uid: &NodeUid,
        new_parent_ino: u64,
        new_parent_uid: &NodeUid,
        new_name: &str,
    ) -> Result<(), Errno> {
        self.drainer()
            .queue_rename_authorized(
                ino,
                uid,
                old_parent_uid,
                new_parent_ino,
                new_parent_uid,
                new_name,
            )
            .map_err(|_| Errno::EIO)
    }

    /// Record the queued rename op, and nothing else: the caller moves the node
    /// in the tree, through the kernel or around it.
    pub(super) fn enqueue_rename(
        &self,
        ino: u64,
        uid: &NodeUid,
        old_parent_uid: &NodeUid,
        new_parent_uid: &NodeUid,
        new_name: &str,
    ) -> Result<(), Errno> {
        self.drainer()
            .enqueue_rename(ino, uid, old_parent_uid, new_parent_uid, new_name)
            .map_err(|_| Errno::EIO)
    }

    pub(super) fn has_pending_moves_out_of(&self, uid: &NodeUid) -> Result<bool, Errno> {
        self.db
            .has_pending_moves_out_of(&uid.to_string())
            .map_err(|error| {
                error!(%uid, %error, "checking for moves out of a trash target failed");
                Errno::EIO
            })
    }

    /// Queue trashing a node the server knows about, and drop it from the tree
    /// now ([`Drain::queue_trash_authorized`]), once it is writable.
    ///
    /// [`Drain::queue_trash_authorized`]: pdfs_vfs::drain::Drain::queue_trash_authorized
    pub(super) fn queue_trash(&self, uid: &NodeUid, name: &str, open: bool) -> Result<(), Errno> {
        self.require_uid_writable(uid)?;
        self.drainer()
            .queue_trash_authorized(uid, name, open)
            .map_err(|_| Errno::EIO)
    }

    /// Drop every op queued against a node, and the staged bytes they own.
    pub(super) fn discard_queued_ops(&self, uid: &NodeUid) -> Result<(), Errno> {
        self.drainer()
            .discard_queued_ops(uid)
            .map_err(|_| Errno::EIO)
    }

    /// Drop every op queued against a node that just left the namespace while
    /// a handle still has it open, but keep the bytes that handle reads
    /// ([`Drain::withdraw_queued_ops`]).
    ///
    /// [`Drain::withdraw_queued_ops`]: pdfs_vfs::drain::Drain::withdraw_queued_ops
    pub(super) fn withdraw_queued_ops(&self, uid: &NodeUid) -> Result<(), Errno> {
        self.drainer()
            .withdraw_queued_ops(uid)
            .map_err(|_| Errno::EIO)
    }

    /// Let go of what the ops just dropped for `uid` held: their pending
    /// entries, any upload still reading their bytes, and the bytes.
    pub(super) fn release_dropped_ops(&self, uid: &NodeUid, blobs: Vec<String>) {
        self.drainer().release_dropped_ops(uid, blobs);
    }
}

/// The error a syscall reports for a write the queue refused.
fn queue_errno(error: QueueError) -> Errno {
    match error {
        QueueError::NotWritable => Errno::EACCES,
        QueueError::DiskFull => Errno::ENOSPC,
        QueueError::IsDir => Errno::EISDIR,
        QueueError::NotFound => Errno::ENOENT,
        QueueError::Io => Errno::EIO,
    }
}
