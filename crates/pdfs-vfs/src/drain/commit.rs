//! Committing what a view wrote to the queue: the released handle's bytes
//! staged as a revision, a truncate without a handle, and the rescue of a
//! write that cannot be queued.

use std::path::Path;

use pdfs_core::Access;
use pdfs_core::control::ActivityKind;
use pdfs_drive::{node_revision_id, node_size, parse_uid};
use pdfs_store::cache::{Baseline, StagedWrite};
use pdfs_store::db::{OP_REVISION, PendingOp};
use proton_drive_rs::proton_sdk::ids::NodeUid;
use tracing::{debug, error, warn};

use super::{CREATE_CLOSED_GRACE, Drain, DrainHost, WriteAuthority, now_millis};
use crate::ids::is_local_uid;
use crate::open::{PendingRevision, WriteHandle, copy_pending_for_truncate, merge_over_pending};
use crate::tree::ino_lid;

/// When the create of a new file closed now is due.
fn closed_create_due() -> i64 {
    now_millis() + CREATE_CLOSED_GRACE.as_millis() as i64
}

/// Why a write could not be queued. A view maps each to its own error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueError {
    /// The node, or a folder it needs, is not writable.
    NotWritable,
    /// The disk holding the staged bytes is full.
    DiskFull,
    /// A truncate named a folder.
    IsDir,
    /// The node is gone from the tree.
    NotFound,
    /// Anything else; logged where it happened.
    Io,
}

impl std::fmt::Display for QueueError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::NotWritable => "the node is not writable",
            Self::DiskFull => "the disk is full",
            Self::IsDir => "the node is a folder",
            Self::NotFound => "the node is gone",
            Self::Io => "queueing the write failed",
        })
    }
}

impl std::error::Error for QueueError {}

/// Pass `access` through, first keeping the bytes a view already accepted
/// (`preserve`) when it is a refusal: the caller is getting an error, and
/// those bytes are the only copy of what the user wrote.
pub fn preserve_on_access_denied(
    access: Result<(), QueueError>,
    accepted_bytes: bool,
    preserve: impl FnOnce(),
) -> Result<(), QueueError> {
    if let Err(error) = access {
        if error == QueueError::NotWritable && accepted_bytes {
            preserve();
        }
        return Err(error);
    }
    Ok(())
}

impl<H: DrainHost> Drain<'_, H> {
    /// Whether `uid` may be written now. A uid nobody can speak for is refused
    /// just as a denied one is: a view's request is a live request against a
    /// live tree, and a stale handle must not be admitted because the tree
    /// forgot the node. The drain, which replays intent recorded long ago, is
    /// the one caller that has to tell the two apart.
    pub fn require_uid_writable(&self, uid: &NodeUid) -> Result<(), QueueError> {
        match self.host.write_authority(uid) {
            WriteAuthority::Writable => Ok(()),
            refused @ (WriteAuthority::Denied | WriteAuthority::Unknown) => {
                // Which authority refused, so a refusal nobody expected
                // leaves evidence: the persisted row, or a resident view.
                let persisted = self.db.effective_node_access(uid);
                let live: Vec<Access> = self.tree().access_by_uid(uid).into_iter().collect();
                warn!(%uid, ?refused, ?persisted, ?live, "refused a change: the node is not writable");
                Err(QueueError::NotWritable)
            }
        }
    }

    /// Point a handle closed while its file's create landed at the uid Drive
    /// gave the node.
    ///
    /// `Drain::retire_create` moves the row to that uid before it repoints the
    /// open handles. A handle closed in between still named the placeholder,
    /// which no row has any more, and its write was refused as if access had
    /// changed. The inode is the row's local id, which finds it either way.
    pub fn follow_landed_create(&self, h: &mut WriteHandle) {
        if !is_local_uid(&h.uid) {
            return;
        }
        if let Some(real) = self.landed_row_uid(h.ino) {
            debug!(local = %h.uid, %real, "write handle closed as its create landed");
            h.uid = real;
        }
    }

    /// The uid Drive gave the node at `ino`, once its create has landed, or
    /// `None` while it is still queued. Read from the row, which has it before
    /// the tree does.
    pub fn landed_row_uid(&self, ino: u64) -> Option<NodeUid> {
        ino_lid(ino).and_then(|lid| self.landed_lid_uid(lid))
    }

    /// [`Drain::landed_row_uid`] for the row with local id `lid`.
    pub fn landed_lid_uid(&self, lid: i64) -> Option<NodeUid> {
        self.db
            .uid_of_lid(lid)
            .ok()
            .flatten()
            .and_then(|uid| parse_uid(&uid))
            .filter(|uid| !is_local_uid(uid))
    }

    /// Accept a released write handle's bytes and queue their upload.
    ///
    /// This is what makes a copy into the mount run at disk speed: the caller's
    /// `close` returns once the bytes are staged on local disk and the intent is
    /// in `pending_op`, instead of waiting out a full upload inside the FUSE
    /// handler. It is also what makes an offline write succeed rather than EIO —
    /// the queued op simply waits for the network.
    ///
    /// The scratch file is *moved* into staging, never copied: it is the only
    /// copy of what the user wrote.
    pub fn queue_revision(&self, h: &mut WriteHandle) -> Result<(), QueueError> {
        // Closing an untouched writable handle is not a mutation. It remains
        // valid after a downgrade and only owes cleanup of its empty scratch.
        if !h.dirty {
            self.cache.clear_scratch_durable(&h.path);
            let _ = std::fs::remove_file(&h.path);
            // A new file's create waits for this release to wake the drain
            // (`Drain::queue_local_node_authorized`). Closed empty, it attached nothing
            // that would, and sat until the idle poll (`docs/BUGS.md` B192).
            if is_local_uid(&h.uid) {
                if let Err(error) = self
                    .db
                    .create_due_at(&h.uid.to_string(), closed_create_due())
                {
                    warn!(uid = %h.uid, %error, "making the create of a closed file due failed");
                }
                self.wake();
            }
            return Ok(());
        }
        preserve_on_access_denied(self.require_uid_writable(&h.uid), h.dirty, || {
            let meta = self.recovery_meta(h);
            self.stage_orphaned_write(
                &h.uid,
                h.ino,
                &h.path,
                &meta,
                "access changed before the write could be queued",
            );
        })?;
        if is_local_uid(&h.uid) && !self.db.has_create_op(&h.uid.to_string()).unwrap_or(true) {
            // A create that landed since the handle last looked left no op
            // either. It moved the row to its uid in the same transaction, so
            // the row says which it was (`docs/BUGS.md` B176).
            self.follow_landed_create(h);
            if is_local_uid(&h.uid) {
                debug!(uid = %h.uid, "local node was unlinked before creation; dropping revision");
                let _ = std::fs::remove_file(&h.path);
                self.cache.clear_scratch_durable(&h.path);
                return Ok(());
            }
        }
        // Materialize as much of the full content as is free to materialize. A
        // complete blob is uploadable without the network and lets a later write
        // to the same file supersede this one without any reconstruction at all.
        //
        // What is deliberately *not* done here is fetching the untouched ranges
        // from the remote: that is a download of everything the edit did not
        // touch, and this runs on the FUSE dispatch loop, so closing a large
        // file after a small edit stopped every other request on the mount for
        // the length of it (audit F1). An incomplete blob is first-class —
        // `read_pending` resolves its gaps against the base, and `drain_revision`
        // fills them on the drain thread — so the network half of the fill
        // belongs there, and only there.
        //
        // A node that exists only locally has no remote base to fill from: its
        // untouched ranges live in the blob queued by an earlier write, which
        // `merge_over_pending` folds in below.
        if let Err(e) = h.file.set_len(h.len) {
            error!(uid = %h.uid, error = %e, "resize scratch file failed");
            return Err(QueueError::Io);
        }
        let mut written = h.written.clone();
        if !(is_local_uid(&h.uid) && h.base_size > 0) {
            // A local node has no remote base, so nothing of it can be fetched
            // or cached: passing zero says so, and leaves the fill doing only
            // the part that still applies — claiming the zeroed tail.
            let base_size = if is_local_uid(&h.uid) { 0 } else { h.base_size };
            self.host.fill_gaps_cached(
                &h.uid,
                &h.file,
                h.len,
                h.base_mtime,
                base_size,
                &mut written,
            );
        }
        let authored: Vec<(u64, u64)> = written
            .segments(0, h.len)
            .into_iter()
            .filter(|&(_, _, authored)| authored)
            .map(|(s, e, _)| (s, e))
            .collect();
        let meta = StagedWrite {
            uid: h.uid.to_string(),
            len: h.len,
            base_size: h.base_size,
            base_mtime: h.base_mtime,
            complete: StagedWrite::covers(&authored, h.len),
            authored,
            based_on: self.remote_baseline(
                &h.uid,
                h.base_mtime,
                h.base_size,
                h.base_revision_id.clone(),
            ),
            mtime: h.mtime,
        };
        let complete = meta.complete;
        let queued = self.enqueue_staged_write(&h.uid, h.ino, &h.path, meta);
        // The marker an `fsync` left goes once the bytes have, and not before:
        // until they are in staging it is all that keeps them through a crash
        // (`docs/BUGS.md` B384).
        if !h.path.exists() {
            self.cache.clear_scratch_durable(&h.path);
        }
        queued?;
        debug!(uid = %h.uid, len = h.len, complete, "queued revision upload");
        Ok(())
    }

    /// Describe the locally authored ranges without gap-filling them.
    ///
    /// Used when a write was accepted by the kernel but a queue-time access
    /// check now denies it. Building this metadata is side-effect free, so the
    /// permission guard still precedes cache, database, and tree mutation.
    pub fn recovery_meta(&self, h: &WriteHandle) -> StagedWrite {
        let authored: Vec<(u64, u64)> = h
            .written
            .segments(0, h.len)
            .into_iter()
            .filter(|&(_, _, authored)| authored)
            .map(|(start, end, _)| (start, end))
            .collect();
        StagedWrite {
            uid: h.uid.to_string(),
            len: h.len,
            base_size: h.base_size,
            base_mtime: h.base_mtime,
            complete: StagedWrite::covers(&authored, h.len),
            authored,
            based_on: self.remote_baseline(
                &h.uid,
                h.base_mtime,
                h.base_size,
                h.base_revision_id.clone(),
            ),
            mtime: h.mtime,
        }
    }

    /// The remote revision a change to `uid` is being made against, for
    /// [`StagedWrite::based_on`].
    ///
    /// Normally that is simply the base the handle opened over. The exception is
    /// a write that supersedes a still-queued one: its "base" is the previous
    /// *staged blob*, whose size and mtime are ours, not the server's — so the
    /// baseline is inherited from the op being superseded, which is the last one
    /// that actually observed the remote. Without that, chaining two writes
    /// before the queue drains would leave the drain comparing the remote
    /// against a revision it never had, and cutting a conflict copy over
    /// nothing.
    ///
    /// `None` for a node that has never existed remotely: there is no revision
    /// to conflict with until its create drains.
    pub fn remote_baseline(
        &self,
        uid: &NodeUid,
        base_mtime: i64,
        base_size: u64,
        base_revision_id: Option<String>,
    ) -> Option<Baseline> {
        self.writes
            .baseline(uid, base_mtime, base_size, base_revision_id)
    }

    /// Move a file holding a node's intended new content into staging and queue
    /// the upload that will make it the remote's content. Shared by the release
    /// of a write handle and by a path-based truncate.
    ///
    /// `src` is consumed either way: on success it is *moved* into staging, and
    /// on the refusal below it is moved there too, just without an op to upload
    /// it. It is the only copy of what the user wrote, so nothing here may
    /// simply delete it.
    pub fn enqueue_staged_write(
        &self,
        uid: &NodeUid,
        ino: u64,
        src: &Path,
        mut meta: StagedWrite,
    ) -> Result<(), QueueError> {
        preserve_on_access_denied(self.require_uid_writable(uid), true, || {
            self.stage_orphaned_write(
                uid,
                ino,
                src,
                &meta,
                "access changed before the staged write could be queued",
            );
        })?;
        // An incomplete blob's gaps refer to the *remote* base. If an earlier
        // write to this file is still queued, the remote no longer holds that
        // base — the previous staged blob does — so taking those gaps at face
        // value would fill them from the wrong revision. Fold the blob being
        // superseded into this one instead: its authored bytes are a local copy
        // of exactly the ranges this write did not touch, and what neither wrote
        // is still the remote content that the earlier write was based on, which
        // is why the baseline is inherited along with them.
        let previous = self.writes.queued(uid);
        if !meta.complete
            && let Some(previous) = previous
            && let Err(error) = merge_over_pending(&mut meta, src, &previous)
        {
            // Without the earlier bytes the gaps cannot be resolved against
            // anything, so this is where the write stops being uploadable.
            // Keep it recoverable rather than corrupting the file.
            warn!(%uid, %error, "folding in the undrained edit failed");
            self.stage_orphaned_write(
                uid,
                ino,
                src,
                &meta,
                "write overlaps an undrained incomplete edit",
            );
            return Err(QueueError::Io);
        }
        let path = self.cache.stage_write(&meta, src).map_err(|e| {
            error!(%uid, error = %e, "staging write failed");
            // The scratch file is still the only copy of these bytes, and the
            // caller is releasing the handle it belongs to — without a
            // durability sidecar `discard_unmarked_scratch` deletes it at the
            // next mount, the one place the "never delete on a failure path"
            // invariant would break. Mark it first, whatever went wrong.
            if let Err(mark) = self.cache.mark_scratch_durable(src, &meta) {
                error!(%uid, error = %mark,
                       "could not mark an unstageable write durable; bytes at risk");
            }
            if e.is_disk_full() {
                // Free cached blobs so the retry has somewhere to land, and tell
                // the caller what is actually wrong.
                self.cache.emergency_evict();
                QueueError::DiskFull
            } else {
                QueueError::Io
            }
        })?;
        // Whatever this write supersedes, it supersedes now — including an
        // upload already on the wire, whose bytes describe a revision the row
        // written just below replaces. Signalled before the enqueue so the
        // in-flight reader stops at its next block rather than after however
        // much of the file is left.
        self.cancel_upload(uid);
        let mut uid = uid.clone();
        let len = meta.len;
        let set = meta.mtime;
        let superseded = 'queued: {
            if is_local_uid(&uid) {
                // The node has no server-side identity to hang a revision on, so
                // the bytes ride on the create that will mint it. Attached and
                // recorded under one hold of `pending`, which is what the drain
                // takes to retire a landed create: it either sees this blob and
                // carries it over, or has already finished and this write
                // queues against the real uid below (`Drain::retire_create`).
                let meta_json = serde_json::to_string(&meta).unwrap_or_default();
                let mut pending = self.writes.pending.lock();
                let attached = self
                    .db
                    .attach_blob_to_create(
                        &uid.to_string(),
                        &path.to_string_lossy(),
                        &meta_json,
                        closed_create_due(),
                    )
                    .map_err(|e| {
                        error!(%uid, error = %e, "attaching write to queued create failed");
                        QueueError::Io
                    })?;
                if let Some(attached) = attached {
                    pending.insert(uid.clone(), PendingRevision { path, meta });
                    break 'queued attached.superseded;
                }
                drop(pending);
                // The create landed while this handle was open, and its row
                // already has the uid Drive gave it.
                let Some(real) = self.landed_row_uid(ino) else {
                    error!(%uid, staged = %path.display(),
                           "queued create vanished under a write; bytes kept in staging");
                    return Err(QueueError::Io);
                };
                debug!(local = %uid, %real, "create landed under an open write; queueing a revision");
                uid = real;
                meta.uid = uid.to_string();
                let previous = self.writes.queued(&uid);
                meta.based_on = previous.as_ref().and_then(|p| p.meta.based_on.clone());
                if !meta.complete
                    && let Some(previous) = previous
                    && let Err(error) = merge_over_pending(&mut meta, &path, &previous)
                {
                    error!(%uid, %error, staged = %path.display(),
                           "folding in the write the create carried failed; bytes kept in staging");
                    return Err(QueueError::Io);
                }
            }
            let op = PendingOp {
                id: 0,
                kind: OP_REVISION.to_string(),
                uid: uid.to_string(),
                parent_uid: None,
                name: None,
                blob_path: Some(path.to_string_lossy().into_owned()),
                meta_json: Some(serde_json::to_string(&meta).unwrap_or_default()),
                created_at: now_millis(),
                attempts: 0,
                last_error: None,
                next_attempt_at: now_millis() + self.revision_debounce(&uid).as_millis() as i64,
            };
            let (_id, superseded) = self.db.enqueue_op(&op).map_err(|e| {
                error!(%uid, error = %e, "queueing upload failed");
                QueueError::Io
            })?;
            if self.take_back_deleted(&uid).map_err(|_| QueueError::Io)? {
                debug!(%uid, "file was deleted while a write was being queued; dropped it");
                if let Some(old) = superseded {
                    self.cache.discard_staged(Path::new(&old));
                }
                return Ok(());
            }
            self.writes
                .pending
                .lock()
                .insert(uid.clone(), PendingRevision { path, meta });
            superseded
        };
        if let Some(old) = superseded {
            self.cache.discard_staged(Path::new(&old));
        }
        let uid = &uid;
        // Reflect the write in the tree straight away: `ls` must show the new
        // size and mtime even though the remote still holds the old revision.
        let now = pdfs_core::timestamp::now_secs();
        // The only record that the file is as long as the caller was told. If it
        // cannot be written the write did not fully take, and saying so beats
        // acknowledging a `close(2)` and then serving the old size — the bytes
        // themselves are already staged and queued either way. Written after
        // the lock goes, but in turn with the tree's other writes, so it cannot
        // land after a rename's and take the name back (#320).
        let mut st = self.tree();
        let recorded = match st.record_pending_write(ino, len, now, set) {
            Some(node) => st.finish_with(&node),
            None => {
                drop(st);
                Ok(())
            }
        };
        // Cached blobs and open readers describe the superseded revision. Reads
        // come from the staged blob until the op drains, so just drop them.
        // Done even when the row above failed: the staged blob is the file's
        // content now either way, and leaving a stale one cached would serve it.
        self.cache.evict(uid);
        self.reads.evict(uid);
        self.wake();
        if let Err(e) = recorded {
            error!(%uid, error = %e, "recording a queued write's size failed");
            return Err(if e.is_disk_full() {
                QueueError::DiskFull
            } else {
                QueueError::Io
            });
        }
        Ok(())
    }

    /// Queue the new content of a path-based truncate — `> file`, or any
    /// `setattr(size=…)` arriving without a write handle.
    ///
    /// No bytes have been authored at truncate time, which is why this path was
    /// never staged and instead resized the remote content inline. That is also
    /// why a shell redirect failed offline *before* the write that follows it:
    /// the truncate itself needed the network. Staging a blob describing the
    /// result puts it on the same queue as every other write.
    ///
    /// The blob is a hole of the new length; what is real about it is `authored`:
    ///
    /// - `> file` (size 0) is the whole point and needs nothing at all — an
    ///   empty file is complete content, so it queues and drains offline.
    /// - Extending past the end authors the new tail (zeros, by definition) and
    ///   leaves the head to be gap-filled from the base.
    /// - Shrinking authors nothing: every remaining byte still comes from the
    ///   base, so it is the drain that has to fetch it.
    pub fn queue_truncate(&self, ino: u64, size: u64) -> Result<(), QueueError> {
        let (uid, base_mtime, base_size, base_revision_id) = {
            let st = self.tree();
            match st.entries.get(&ino) {
                Some(e) if e.node.is_file() => (
                    e.uid.clone(),
                    e.node.modification_time,
                    node_size(&e.node),
                    node_revision_id(&e.node),
                ),
                Some(_) => return Err(QueueError::IsDir),
                None => return Err(QueueError::NotFound),
            }
        };
        self.require_uid_writable(&uid)?;
        if size == base_size {
            return Ok(());
        }
        // A close immediately followed by truncate is common (`write`, close,
        // `truncate(2)`) and usually beats the write-back debounce. In that
        // case the remote is *not* our base: the complete staged revision is.
        // Compose from those local bytes so the truncate can supersede the
        // queued upload without fetching stale remote content or returning EIO.
        let pending_base = self.writes.queued(&uid);
        if pending_base
            .as_ref()
            .is_some_and(|pending| !pending.meta.complete)
        {
            // An incomplete pending blob still has holes referring to the
            // remote revision. Stacking another incomplete transform on it is
            // not representable safely; preserve the existing refusal.
            return Err(QueueError::Io);
        }
        let (authored, complete) = if size == 0 {
            // An empty file has no content to be missing.
            (Vec::new(), true)
        } else if base_size == 0 {
            // Nothing to gap-fill from: every byte is a zero this truncate
            // defines.
            (vec![(0, size)], true)
        } else if size > base_size {
            (vec![(base_size, size)], false)
        } else {
            (Vec::new(), false)
        };
        let (file, path) = self.cache.create_scratch().map_err(|e| {
            error!(%uid, error = %e, "create scratch file for truncate failed");
            QueueError::Io
        })?;
        if let Some(pending) = &pending_base
            && let Err(e) = copy_pending_for_truncate(pending, &file)
        {
            error!(%uid, source = %pending.path.display(), error = %e,
                "copy pending revision for truncate failed");
            let _ = std::fs::remove_file(&path);
            return Err(QueueError::Io);
        }
        file.set_len(size).map_err(|e| {
            error!(%uid, error = %e, "resize scratch file for truncate failed");
            let _ = std::fs::remove_file(&path);
            QueueError::Io
        })?;
        let meta = match pending_base {
            Some(pending) => StagedWrite {
                uid: uid.to_string(),
                len: size,
                base_size: pending.meta.len,
                base_mtime: pending.meta.base_mtime,
                authored: if size == 0 {
                    Vec::new()
                } else {
                    vec![(0, size)]
                },
                complete: true,
                // Both local revisions descend from the same last-observed
                // remote revision. Never replace this with the optimistic
                // mtime/size currently published by State.
                based_on: pending.meta.based_on,
                mtime: None,
            },
            None => StagedWrite {
                uid: uid.to_string(),
                len: size,
                base_size,
                base_mtime,
                authored,
                complete,
                based_on: self.remote_baseline(&uid, base_mtime, base_size, base_revision_id),
                mtime: None,
            },
        };
        self.enqueue_staged_write(&uid, ino, &path, meta)?;
        debug!(%uid, size, complete, "queued truncate");
        Ok(())
    }

    /// Keep a write we cannot safely queue, so the bytes are recoverable even
    /// though the caller is getting an error. See [`Drain::queue_revision`].
    pub fn stage_orphaned_write(
        &self,
        uid: &NodeUid,
        ino: u64,
        src: &Path,
        meta: &StagedWrite,
        reason: &str,
    ) {
        match self.cache.preserve_write(meta, src) {
            Ok(staged) => {
                self.cache.clear_scratch_durable(src);
                error!(
                    %uid,
                    staged = %staged.display(),
                    %reason,
                    "cannot queue write; bytes kept in staging"
                );
                let name = {
                    let st = self.tree();
                    st.entries
                        .get(&ino)
                        .map(|e| e.node.name.clone())
                        .unwrap_or_default()
                };
                self.host.log_activity(
                    ActivityKind::Upload,
                    &name,
                    format!(
                        "write not queued ({reason}); changes kept at {}",
                        staged.display()
                    ),
                    false,
                );
            }
            Err(e) => {
                let surviving = e.surviving_path.clone();
                let marker = e.marker_path.clone();
                error!(
                    %uid,
                    error = %e,
                    surviving = %surviving.display(),
                    marker = ?marker,
                    %reason,
                    "write rescue was only partially published; bytes retained"
                );
                let name = {
                    let st = self.tree();
                    st.entries
                        .get(&ino)
                        .map(|entry| entry.node.name.clone())
                        .unwrap_or_default()
                };
                self.host.log_activity(
                    ActivityKind::Upload,
                    &name,
                    format!(
                        "write not queued ({reason}); changes retained at {}",
                        surviving.display()
                    ),
                    false,
                );
            }
        }
    }
}
