//! Draining a revision: the upload, the conflict check before it, and
//! placing what landed in the tree and the cache.

use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use pdfs_core::control::{ActivityKind, TransferDirection};
use pdfs_core::timestamp::now_secs;
use pdfs_core::transfers::CountingReader;
use pdfs_drive::{RevisionUpload, media_type_for, node_revision_id, node_size, parse_uid};
use pdfs_store::cache::{Baseline, StagedWrite};
use pdfs_store::db::{OP_RENAME, PendingOp};
use proton_drive_rs::proton_sdk::error::ProtonError;
use proton_drive_rs::proton_sdk::ids::NodeUid;
use proton_drive_rs::{Node, NodeKind};
use tracing::{debug, error, info, warn};

use super::{
    Drain, DrainHost, LandingUpload, keeps_landed_upload, now_millis, placed_in, sent_sha1,
    staged_sha1,
};
use crate::open::Intervals;

type DrainResult<T> = Result<T, Box<dyn std::error::Error>>;

/// Grace period before a queued revision becomes eligible for draining.
///
/// Tools like aria2c preallocate a file (truncate to target size) and then write
/// the real content, sometimes across separate open/close cycles. Without a
/// grace period the first close drains immediately, uploading the preallocated
/// (mostly-zero) content; the second close then finds its baseline stale and
/// creates a conflict copy of itself. Holding the op for a short window gives
/// the follow-up write time to supersede it.
pub const DRAIN_REVISION_DEBOUNCE: Duration = Duration::from_secs(2);
/// Ceiling on the *adaptive* part of that grace period.
///
/// The fixed 2 seconds is enough for a preallocate-then-write tool, and wrong
/// for a file that takes half a minute to upload: an editor saving every ten
/// seconds queues a write, watches it start uploading, and supersedes it — each
/// save uploading bytes that the next one replaces, and never catching up.
/// Widening the debounce toward how long this node's last upload actually took
/// makes the supersede happen in the queue, where it is free, instead of on the
/// wire. Bounded so a file on a slow link still reaches Drive in a minute rather
/// than deferring indefinitely, and so a one-off stall cannot park a node.
pub const DRAIN_REVISION_DEBOUNCE_MAX: Duration = Duration::from_secs(60);
/// How many nodes' measured upload times to remember for that. Bounds a map
/// that would otherwise grow with every file ever written; the debounce falls
/// back to [`DRAIN_REVISION_DEBOUNCE`] for anything evicted, which is the
/// behaviour a node that has never been uploaded gets anyway.
pub const UPLOAD_TIME_MEMORY: usize = 512;

impl<H: DrainHost> Drain<'_, H> {
    /// How long a freshly queued revision of `uid` should wait before a worker
    /// may pick it up.
    ///
    /// [`DRAIN_REVISION_DEBOUNCE`] exists for a tool that preallocates a file
    /// and then writes it, where two seconds is the right scale. It is the wrong
    /// scale for a large file on a slow link: an editor saving a 200 MB project
    /// every ten seconds queues a write, the drain starts sending it, the next
    /// save supersedes it mid-flight, and the file never finishes uploading
    /// while the user keeps working. Waiting roughly as long as the last upload
    /// of *this* node took moves that supersede into the queue, where replacing
    /// a row costs nothing.
    ///
    /// Never shorter than the fixed debounce and never longer than
    /// [`DRAIN_REVISION_DEBOUNCE_MAX`]: a node whose upload is genuinely slow
    /// still has to reach Drive, and a single pathological stall must not park
    /// it.
    pub fn revision_debounce(&self, uid: &NodeUid) -> Duration {
        let measured = self
            .state
            .upload_times
            .lock()
            .get(&uid.to_string())
            .map(|&(ms, _)| Duration::from_millis(ms));
        adaptive_debounce(measured)
    }

    /// Remember how long an upload of `uid` took, for the next write's
    /// debounce.
    ///
    /// Only a *completed* upload is a measurement. A cancelled or failed one
    /// says how long it ran before it stopped, which is not how long the file
    /// takes to send, and feeding that back would let one network fault widen
    /// the debounce for good.
    pub fn record_upload_time(&self, uid: &NodeUid, took: Duration) {
        let mut times = self.state.upload_times.lock();
        let now = now_millis();
        if times.len() >= UPLOAD_TIME_MEMORY
            && !times.contains_key(&uid.to_string())
            && let Some(oldest) = times
                .iter()
                .min_by_key(|(_, (_, at))| *at)
                .map(|(k, _)| k.clone())
        {
            times.remove(&oldest);
        }
        times.insert(uid.to_string(), (took.as_millis() as u64, now));
    }

    /// Register a cancellation flag for an upload of `uid` that is about to
    /// start, returning a guard that deregisters it.
    ///
    /// Deregistration is by identity rather than by key: a supersede that
    /// arrives just as this upload finishes may already have registered the
    /// *next* upload's flag under the same uid, and removing that one would
    /// leave the newer upload uncancellable.
    pub fn begin_cancellable_upload(&self, uid: &NodeUid) -> UploadCancel {
        let flag = Arc::new(AtomicBool::new(false));
        self.state
            .upload_cancel
            .lock()
            .insert(uid.clone(), flag.clone());
        UploadCancel {
            registry: self.state.upload_cancel.clone(),
            uid: uid.clone(),
            flag,
        }
    }

    /// Tell an upload of `uid` that is on the wire to stop, if there is one.
    ///
    /// Called when a newer revision of the file is queued. The upload does not
    /// stop instantly — it stops when the SDK next asks its reader for bytes,
    /// which for a 4 MiB block is soon enough to matter and late enough to be
    /// safe: the staged blob it is reading stays open until it lets go.
    pub fn cancel_upload(&self, uid: &NodeUid) {
        if let Some(flag) = self.state.upload_cancel.lock().get(uid) {
            flag.store(true, Ordering::Relaxed);
            debug!(%uid, "cancelling a superseded upload");
        }
    }

    /// Whether a queued write can still be applied to its node, and over which
    /// revision.
    ///
    /// A queued write is an edit of a specific revision. Time passes before it
    /// drains — indefinitely, if that is how long the network is gone — and in
    /// that window the node can be rewritten by another device, trashed, or
    /// deleted outright. Sending the blob anyway would silently drop whatever
    /// happened in between, which is exactly the thing the sync engine refuses
    /// to do.
    ///
    /// Only checkable against a recorded baseline: a write staged before
    /// [`StagedWrite::based_on`] existed, or one against a node that has never
    /// existed remotely, has nothing to compare and is applied as before.
    pub fn revision_conflict(
        &self,
        uid: &NodeUid,
        meta: &StagedWrite,
        blob: &Path,
    ) -> DrainResult<Checked> {
        let Some(ref base) = meta.based_on else {
            return Ok(Checked::Clear(None));
        };
        let Some(node) = self.fetch_node_remote(uid)? else {
            return Ok(Checked::Conflict(
                "the file no longer exists remotely".into(),
            ));
        };
        if node.trashed {
            return Ok(Checked::Conflict("the file was trashed remotely".into()));
        }
        let remote_rev = node_revision_id(&node);
        let placeholder = self.state.placeholders.lock().get(uid).cloned();
        let base = &placeholder_base(base, placeholder.as_ref());
        let Some(reason) = revision_changed(base, &node) else {
            return Ok(Checked::Clear(remote_rev));
        };
        // The remote moved on from the baseline — normally a conflict. But if it
        // sits at a revision *this daemon* sealed, no other device changed the
        // file: it is a single-writer stall→resume (a browser that closed and
        // reopened its download fd; B70 layer B). Chain onto it — supersede
        // instead of forking — so the finished bytes win the name rather than
        // being exiled to a `(sync-conflict)` copy.
        // The table, so the answer survives a restart (`own_sealed_rev`).
        let own_rev = self
            .db
            .own_sealed_rev(&uid.to_string(), now_millis())
            .unwrap_or_default();
        if is_own_self_supersede(meta.complete, remote_rev.as_deref(), own_rev.as_deref()) {
            debug!(%uid, ?remote_rev,
                   "queued write chains onto our own sealed revision; not a conflict");
            return Ok(Checked::Clear(remote_rev));
        }
        // An earlier attempt at this write may have landed with its answer
        // lost: the remote then holds these very bytes in a revision we never
        // heard of. Forked, the write was a conflict copy of itself
        // (docs/BUGS.md B155); sent again, it is a revision of the same bytes.
        if meta.complete
            && node_size(&node) == meta.len
            && let NodeKind::File {
                content_sha1: Some(remote),
                ..
            } = &node.kind
            && remote.eq_ignore_ascii_case(&staged_sha1(blob)?)
        {
            debug!(%uid, ?remote_rev, "the remote already holds the queued write; not a conflict");
            return Ok(Checked::Clear(remote_rev));
        }
        // An upload of ours landed and its read-back went unanswered, so its
        // revision id was never recorded as ours. The bytes it sent say the
        // same: the remote holds them, so no other device wrote since
        // (docs/BUGS.md B157).
        let sealed = self.state.sealed_unread.lock().get(uid).cloned();
        if meta.complete
            && let Some(sealed) = sealed
            && let NodeKind::File {
                content_sha1: Some(remote),
                ..
            } = &node.kind
            && sealed.iter().any(|sha| remote.eq_ignore_ascii_case(sha))
        {
            debug!(%uid, ?remote_rev, "queued write chains onto our own unread revision; not a conflict");
            return Ok(Checked::Clear(remote_rev));
        }
        Ok(Checked::Conflict(reason))
    }

    /// Land a queued write that can no longer be applied to its own node as a
    /// *new* file beside it, and retire the op.
    ///
    /// The non-destructive resolution, and the same one the sync engine reaches
    /// for: the remote keeps whatever it has, the user keeps their bytes, and
    /// the name says which is which.
    ///
    /// An incomplete blob is gap-filled from whatever the node holds *now* —
    /// mixing revisions, which is only defensible because the result is
    /// explicitly a conflict copy rather than anyone's file. When even that is
    /// impossible the op is dropped but the staged bytes are deliberately left
    /// on disk: unreachable through the mount, but not destroyed, and the
    /// activity log says where they are.
    pub fn keep_as_conflict_copy(
        &self,
        op: &PendingOp,
        blob: &Path,
        meta: &StagedWrite,
        uid: &NodeUid,
        reason: &str,
    ) -> DrainResult<()> {
        let place = self.node_place(uid);
        let name = place
            .as_ref()
            .map(|(_, n)| n.clone())
            .unwrap_or_else(|| self.node_name(uid));
        // A node the tree has forgotten still has bytes worth keeping, so the
        // copy falls back to the root rather than being abandoned. So does one
        // whose folder went with it: an upload into a folder Drive no longer
        // has fails on every retry (B150).
        let folder = match place.map(|(p, _)| p) {
            Some(p) if self.fetch_node_remote(&p)?.is_some_and(|n| !n.trashed) => Some(p),
            _ => None,
        };
        let Some(parent) = folder.or_else(|| self.host.root_uid()) else {
            return self.abandon_to_staging(op, blob, uid, &name, reason);
        };
        warn!(%uid, name, reason, "queued write conflicts; keeping a conflict copy");

        if !meta.complete {
            let file = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(blob)?;
            let mut written = Intervals::default();
            for &(s, e) in &meta.authored {
                written.add(s, e);
            }
            if let Err(e) = self.host.fill_gaps(
                uid,
                &file,
                meta.len,
                meta.base_mtime,
                meta.base_size,
                &written,
            ) {
                error!(%uid, name, error = ?e, "cannot complete a conflicted partial write");
                return self.abandon_to_staging(op, blob, uid, &name, reason);
            }
        }

        let alt = self.host.conflict_name(&name, now_secs());
        let thumbnails = self.host.thumbnails(blob, &alt);
        let guard =
            self.transfers
                .begin(&alt, meta.uid.clone(), TransferDirection::Upload, meta.len);
        let reader = CountingReader::new(File::open(blob)?, &guard);
        self.host.block_on_within(
            self.host.upload_limit(meta.len),
            self.drive.upload_file_from(
                &parent,
                &alt,
                media_type_for(&alt),
                reader,
                meta.len as i64,
                thumbnails,
                None,
                false,
            ),
        )?;
        drop(guard);

        self.db.delete_op(op.id)?;
        // Dropping the pending entry hands the node back to the remote's truth:
        // reads stop coming from the staged blob, and the event sync stops
        // skipping it as "ahead of the server". Only if it
        // is still *this* write's entry — see [`Drain::release_pending`].
        self.release_pending(uid, blob);
        self.cache.discard_staged(blob);
        self.cache.evict(uid);
        self.reads.evict(uid);
        // The conflict copy is a node the tree has never seen.
        self.with_tree(|st| {
            if let Some(&ino) = st.by_uid.get(&parent) {
                st.invalidate_listing(ino);
            }
        });
        self.host.log_activity(
            ActivityKind::Upload,
            &name,
            format!("{reason}; local changes uploaded as {alt}"),
            false,
        );
        self.host.conflict_copy_kept();
        info!(%uid, name, alt, "queued write landed as a conflict copy");
        Ok(())
    }

    /// Give up on placing a queued write anywhere the mount can see, without
    /// destroying it: the op goes (it could only fail forever) but the staged
    /// blob deliberately stays on disk, and the activity log says where.
    ///
    /// The last resort of the conflict path, and the same bargain
    /// [`Core::stage_orphaned_write`] strikes at the other end: bytes we cannot
    /// place are still bytes we do not get to delete.
    pub fn abandon_to_staging(
        &self,
        op: &PendingOp,
        blob: &Path,
        uid: &NodeUid,
        name: &str,
        reason: &str,
    ) -> DrainResult<()> {
        error!(%uid, name, reason, staged = %blob.display(),
               "cannot place a conflicted write; bytes kept in staging");
        self.db.delete_op(op.id)?;
        self.release_pending(uid, blob);
        self.cache.evict(uid);
        self.reads.evict(uid);
        self.host.log_activity(
            ActivityKind::Upload,
            name,
            format!("{reason}; local changes kept at {}", blob.display()),
            false,
        );
        Ok(())
    }

    /// Upload a staged revision of a file the server already knows about.
    pub fn drain_revision(&self, op: &PendingOp) -> DrainResult<()> {
        let op_started = Instant::now();
        let blob = op
            .blob_path
            .clone()
            .ok_or("pending op has no staged blob")?;
        let blob = PathBuf::from(blob);
        let mut meta: StagedWrite = serde_json::from_str(op.meta_json.as_deref().unwrap_or(""))?;
        let uid = parse_uid(&meta.uid).ok_or("staged write has an unparseable uid")?;

        // Our last upload of the file has landed, but until it is read back
        // its revision is not known to be ours, and this write, based on the
        // one before, would take it for another device's and fork a conflict
        // copy of the user's own file.
        if self.state.reading_back.lock().contains(&uid) {
            return Err(super::read_back_pending());
        }
        let checked = self.revision_conflict(&uid, &meta, &blob)?;
        if let Checked::Conflict(reason) = checked {
            // An unlink sends its trash before it drops the write, and the
            // check may have read the node in between. Asked before the queue
            // below: the unlink lets go of the mark only once the write is
            // gone (`docs/BUGS.md` B134).
            if self.writes.is_trashing(&uid) {
                return Err(super::trash_pending());
            }
            // Trashing the file from the mount drops its queued write, but not
            // from under a worker already holding it. That worker then finds the
            // node trashed — by us — and would upload the withdrawn bytes as a
            // conflict copy (a `recovered-…` file in the root when the tree has
            // already forgotten the node). A write nobody queues any more is
            // not a conflict.
            if !self.db.op_exists(op.id)? {
                debug!(%uid, reason, "queued write withdrawn while it drained; dropping it");
                return Ok(());
            }
            return self.keep_as_conflict_copy(op, &blob, &meta, &uid, &reason);
        }
        let Checked::Clear(over) = checked else {
            unreachable!("a conflict returned above");
        };

        // An incomplete blob is authored bytes over zeros; the untouched ranges
        // have to be filled from the base before it can be sent. This is the case
        // the write could not resolve at release time (it was offline), and the
        // reason it is safe to do now is that we are not.
        if !meta.complete {
            let file = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(&blob)?;
            let mut written = Intervals::default();
            for &(s, e) in &meta.authored {
                written.add(s, e);
            }
            self.host.fill_gaps(
                &uid,
                &file,
                meta.len,
                meta.base_mtime,
                meta.base_size,
                &written,
            )?;
            // The blob is whole now. Recorded, so that a retry after a lost
            // answer can match these bytes against the server's revision
            // (`revision_conflict`) instead of forking a conflict copy of the
            // user's own write.
            meta.complete = true;
            match serde_json::to_string(&meta) {
                Ok(json) => {
                    let path = op.blob_path.as_deref().unwrap_or_default();
                    if let Err(e) = self.db.update_op_meta_for_blob(op.id, path, &json) {
                        warn!(%uid, error = %e,
                              "recording a gap-filled blob as whole failed; \
                               a lost answer may land it as a conflict copy");
                    }
                }
                Err(e) => warn!(%uid, error = %e, "serializing a gap-filled sidecar failed"),
            }
        }

        let name = self.node_name(&uid);
        let thumbnails = self.host.thumbnails(&blob, &name);
        let guard =
            self.transfers
                .begin(&name, meta.uid.clone(), TransferDirection::Upload, meta.len);
        // Registered before the first byte moves, so a write that lands while
        // this is on the wire can stop it rather than paying for a revision the
        // op it queued will immediately replace.
        let cancel = self.begin_cancellable_upload(&uid);
        // An unlink that withdrew this op before the flag above existed had no
        // upload to cancel; the row is the record that it happened.
        if !self.db.op_exists(op.id)? {
            debug!(%uid, "queued write withdrawn before it went out; dropping it");
            return Ok(());
        }
        // What this upload sends, readable after a newer write discards the
        // blob: Drive may still make the revision (`docs/BUGS.md` B322).
        let mut sent_bytes = File::open(&blob)?;
        let reader = CountingReader::new(File::open(&blob)?, &guard).with_cancel(cancel.flag());
        // The revision this one replaces: a listing that still shows it after
        // the upload is a late one (B334). Read before the upload, since the
        // event sync may put the new revision in the tree before the read-back.
        let replaced = self.tree_revision(&uid);
        let started = Instant::now();
        let len = meta.len as i64;
        let sent = self
            .host
            .block_on_within(self.host.upload_limit(meta.len), async {
                match over.as_deref() {
                    // Only over the revision the check saw. Filling the gaps and
                    // rendering a thumbnail can take a while, and another device,
                    // or a mirror of the same folder, may have saved since
                    // (`docs/BUGS.md` B352).
                    Some(seen) => {
                        self.drive
                            .upload_new_revision_over(&uid, seen, reader, len, thumbnails, None)
                            .await
                    }
                    None => self
                        .drive
                        .upload_new_revision_from(&uid, reader, len, thumbnails, None)
                        .await
                        .map(RevisionUpload::Sealed),
                }
            });
        let took = started.elapsed();
        let sealed = match sent {
            Ok(RevisionUpload::Sealed(sealed)) => sealed.revision_id,
            // Nothing was sent. The next attempt checks the file again and
            // keeps the write as a conflict copy.
            Ok(RevisionUpload::Moved | RevisionUpload::Trashed) => {
                return Err(super::changed_since_check());
            }
            Err(e) => {
                // Drive may have made the revision and lost only its answer. A
                // retry of these bytes finds them there (B155), but a newer write
                // that replaces this one before the retry is based on the revision
                // before, and took this one for another device's: noted as ours
                // like a read-back that went unanswered, it chains onto it
                // (`docs/BUGS.md` B320). A refusal is Drive's answer: nothing
                // landed, and the blob need not be read again to say so. Before
                // the cancel below: a newer write that cancels an upload after its
                // last byte was read does not stop it, and the error is then the
                // lost answer, not the cancel (B275).
                if !drive_refused(&e)
                    && let Ok(sha) = sent_sha1(&mut sent_bytes)
                {
                    note_sealed_unread(&self.state.sealed_unread, &uid, sha);
                }
                if cancel.cancelled() {
                    // Not a failure, and not this op's row to retire: the write that
                    // cancelled us deleted it and took ownership of the staged blob
                    // when it superseded this revision. Leaving the blob alone here
                    // is the whole point — it is either already unlinked or it
                    // belongs to the newer op.
                    info!(%uid, "upload abandoned; a newer write superseded it");
                    return Ok(());
                }
                return Err(e.into());
            }
        };
        drop(cancel);
        drop(guard);
        // Only a completed upload times how long this file takes to send, which
        // is what the next write's debounce is scaled from.
        self.record_upload_time(&uid, took);

        // Still pending to whoever asks until the bytes are cached below, and
        // counted before the op goes so the status never reads empty in between.
        // An empty queue is how a script or the app knows a written file reads
        // without the network; retiring the op alone left the read-back's round
        // trip in which it did not (B119). The op itself has to go first: one
        // restored after a crash would re-send a revision this daemon has not
        // yet recorded as its own, and come back as a conflict copy.
        let _landing = LandingUpload::begin(&self.state.landing_uploads);
        // Before the op goes, which makes the next write to the file due.
        let _reading_back = ReadingBack::begin(&self.state.reading_back, &uid);
        // Retire the op before dropping the blob: a crash between the two leaves
        // an orphaned file (harmless), whereas the reverse would leave a queued
        // op pointing at nothing.
        self.db.delete_op(op.id)?;
        self.reads.evict(&uid);
        // The staged blob now matches the sealed revision, so it becomes the
        // file's cached content, stamped like the revision just read back.
        // Reading the file again then needs no network, which an editor or a
        // build does at once and a flaky link cannot always give (`docs/BUGS.md`
        // B119). Adopted by link, not by value: the blob is the whole file, and
        // a video read into a `Vec` here is an OOM. `discard_staged` below drops
        // the staging name only — the cache keeps the inode.
        self.refresh_after_upload(
            &uid,
            &blob,
            &mut sent_bytes,
            replaced,
            &sealed,
            |mtime, size| {
                if size == meta.len
                    && keeps_landed_upload(
                        self.cache.is_pinned(&uid),
                        meta.len,
                        self.cache.budget(),
                    )
                {
                    let _ = self.cache.store_file(&uid, mtime, meta.len, &blob);
                }
            },
        );
        self.cache.discard_staged(&blob);
        self.host
            .log_activity(ActivityKind::Upload, &name, "uploaded", true);
        // Both times, so a slow drain shows whether the upload itself or the
        // checks and gap-fill around it are where the time goes.
        info!(
            %uid,
            len = meta.len,
            upload_ms = took.as_millis() as u64,
            total_ms = op_started.elapsed().as_millis() as u64,
            "pending upload landed"
        );
        Ok(())
    }

    /// Read `uid` back after its upload sealed `sealed`. Drive can answer with
    /// the revision before for a moment after it seals one, so an answer at
    /// another revision is asked again every [`READ_BACK_POLL`], for up to
    /// [`READ_BACK_WAIT`]. Returns the last answer.
    fn read_back(&self, uid: &NodeUid, sealed: &str) -> Result<Option<Node>, ProtonError> {
        let started = Instant::now();
        loop {
            let fetched = self.fetch_node_remote(uid);
            match &fetched {
                Ok(Some(node))
                    if is_late(node, sealed)
                        && started.elapsed() + READ_BACK_POLL < READ_BACK_WAIT =>
                {
                    std::thread::sleep(READ_BACK_POLL);
                }
                _ => return fetched,
            }
        }
    }

    /// The revision the tree has for `uid`.
    fn tree_revision(&self, uid: &NodeUid) -> Option<String> {
        let mut revision = None;
        self.with_tree(|st| {
            if let Some(entry) = st.by_uid.get(uid).and_then(|ino| st.entries.get(ino)) {
                revision = node_revision_id(&entry.node);
            }
        });
        revision
    }

    /// Adopt the server's metadata for a node we have just uploaded a revision
    /// for.
    ///
    /// [`State::record_pending_write`] deliberately stamps the node with the
    /// moment we *accepted* the write, so `ls` reflects it before the upload
    /// lands. The server stamps the sealed revision with its own time, and the
    /// two differ by however long the upload took. That difference is not
    /// cosmetic: [`Core::remote_baseline`] reads this node to build
    /// [`StagedWrite::based_on`], and [`Drain::revision_conflict`] compares that
    /// baseline against the remote — so leaving our optimistic time in place
    /// makes the *next* write to this file look like another device changed it
    /// underneath us, and diverts it into a conflict copy over nothing.
    ///
    /// A write queued while this upload was on the wire is handled instead by
    /// [`Drain::rebaseline_pending`]: its optimistic size/mtime must stay on the
    /// node (the same reason `apply_event` refuses to overwrite a node with a
    /// queued write), but its *baseline* still has to learn about the revision
    /// we just sealed. Skipping both, as this used to, is what produced a file
    /// that conflicted with itself and left a full-size duplicate behind.
    ///
    /// `blob` is the revision that landed, which stays the pending one until
    /// open write handles are rebased off it, and `adopt` gets the mtime and
    /// size of the node read back before that, so the uploaded bytes can be
    /// cached under its revision first. A handle released in between fills its
    /// gaps from one or the other; with the blob let go first and the cache
    /// filled last, it found neither, and the next write open was refused
    /// (docs/BUGS.md B123). When the node cannot be read back, `adopt` gets
    /// the stamp the tree still has, which is the base a write opened next
    /// takes: without it the blob went and nothing replaced it (B157). The
    /// blob's digest then stands in for the revision id the read-back did
    /// not bring, so the next write knows the revision as its own.
    ///
    /// Best effort: a failure here costs a spurious conflict copy on the next
    /// write, not this upload, which has already landed. Returns the node as
    /// the server now has it, or `None` when it could not be read back.
    pub fn refresh_after_upload(
        &self,
        uid: &NodeUid,
        blob: &Path,
        sent: &mut File,
        replaced: Option<String>,
        sealed: &str,
        adopt: impl FnOnce(i64, u64),
    ) -> Option<Node> {
        // Asked before the read-back: the op went before it, so a rename queued
        // behind the upload can land while Drive answers, and the answer may
        // still have the old name (`docs/BUGS.md` B172).
        let placed = self.placement(uid);
        let renaming = self
            .db
            .has_pending_op(&uid.to_string(), OP_RENAME)
            .unwrap_or(false);
        let fetched = self.read_back(uid, sealed);
        let late = matches!(&fetched, Ok(Some(node)) if is_late(node, sealed));
        if fetched.is_ok() && !late {
            self.state.sealed_unread.lock().remove(uid);
        }
        // This upload went after any write based on the create's placeholder.
        self.state.placeholders.lock().remove(uid);
        let node = match fetched {
            Ok(Some(node)) if !late => node,
            // Trashed or deleted under us: the tree will hear it from the event
            // sync, which is better placed to unhook the inode than we are.
            Ok(None) => {
                self.release_pending(uid, blob);
                return None;
            }
            unread => {
                match unread {
                    Err(e) => warn!(%uid, error = %e,
                                    "refreshing metadata after an upload failed; \
                                     the next write to this file may conflict with itself"),
                    // Taken as is, the older revision was noted as the one this
                    // upload sealed, and a listing still at it kept its size
                    // (`docs/BUGS.md` B340).
                    _ => warn!(%uid, revision = sealed,
                               "Drive still answers with the revision before this upload's; \
                                the next write to this file may conflict with itself"),
                }
                // A blob that cannot be hashed leaves the bytes of an earlier
                // upload noted here, which may still be the ones Drive holds
                // (`docs/BUGS.md` B320).
                if let Ok(sha) = sent_sha1(sent) {
                    note_sealed_unread(&self.state.sealed_unread, uid, sha.clone());
                    // A newer write queued while this upload was on the wire
                    // is based on the revision before it. Drive now holds this
                    // upload, known only by its bytes, and the note above
                    // lives only in memory: after a restart the write took
                    // the upload for another device's and forked
                    // (`docs/BUGS.md` B322). Its sidecar says so instead.
                    if self
                        .pending_blob(uid)
                        .is_some_and(|pending| pending.as_path() != blob)
                        && let Ok(sent) = sent.metadata()
                    {
                        self.rebase_pending_onto(
                            uid,
                            Baseline {
                                mtime: 0,
                                size: sent.len(),
                                hash: Some(sha),
                                revision_id: None,
                            },
                        );
                    }
                }
                // No newer write took over, so the tree's stamp is this upload's.
                if self.pending_blob(uid).as_deref() == Some(blob) {
                    let mut stamp = None;
                    self.with_tree(|st| {
                        if let Some(entry) = st.by_uid.get(uid).and_then(|ino| st.entries.get(ino))
                        {
                            stamp = Some((entry.node.modification_time, node_size(&entry.node)));
                        }
                    });
                    if let Some((mtime, size)) = stamp {
                        adopt(mtime, size);
                    }
                }
                self.release_pending(uid, blob);
                return None;
            }
        };
        adopt(node.modification_time, node_size(&node));
        self.writes.note_sealed(&node, replaced);
        // This function's whole job is to bring the tree level with the revision
        // we just sealed, so the feed's report of that revision has nothing left
        // to tell us. Claimed here rather than at the upload call so it is only
        // recorded when the node was actually re-read (`WriteState::note_echo`).
        self.note_self_change(uid);
        // Rebase any *open* write handles targeting this node. A handle opened
        // before this upload carries a stale base — its `base_mtime`/`base_size`
        // name the revision we just replaced. Without this update,
        // `remote_baseline` will build a `based_on` from those stale values, the
        // drain will compare them against the revision we sealed, and the write
        // will be diverted into a conflict copy of itself.
        //
        // This is the open-handle counterpart of `rebaseline_pending`, which
        // covers the same gap for *queued* ops.
        {
            // Remember it as ours, so a queued write that opened over an earlier
            // revision recognises this as a self-supersede rather than a foreign
            // change and does not fork (B70 layer B; consulted in
            // `revision_conflict`).
            if let Some(rev) = node_revision_id(&node) {
                // In the table, not in memory: losing it at shutdown reopened
                // the fork window B70 layer B closed, for the first drain
                // after a restart.
                if let Err(e) = self
                    .db
                    .set_own_sealed_rev(&uid.to_string(), &rev, now_millis())
                {
                    warn!(%uid, error = %e, "persisting our sealed revision failed");
                }
            }
            // A write open from here until the tree has the node takes it as
            // its base: the blob it would have copied is let go of below, and
            // the tree's stamp names the revision this one replaced
            // (docs/BUGS.md B170).
            self.state.landed.lock().insert(uid.clone(), node.clone());
            self.rebase_open_writes(uid, &node);
        }
        self.release_pending(uid, blob);
        // A test drive's hook for the moment an upload lands; a no-op otherwise.
        self.drive.landing(uid);
        self.place_landed(uid, &node, placed, renaming);
        self.state.landed.lock().remove(uid);
        Some(node)
    }

    /// Put a node whose upload just landed into the tree, unless a newer write
    /// is queued for it. `before` is where the tree had the node and
    /// `renaming` whether a rename of it was queued, both from before the
    /// read-back.
    pub fn place_landed(
        &self,
        uid: &NodeUid,
        node: &Node,
        before: Option<(String, Option<NodeUid>)>,
        renaming: bool,
    ) {
        // Ordered so that a write queued *during* the fetch above is still
        // caught: it took its baseline from the node's optimistic stamp, and
        // this overwrites it with the revision the server actually holds.
        if self.rebaseline_pending(uid, node) {
            return;
        }
        // A rename queued behind the upload has not reached Drive yet, or
        // landed after Drive read the node back, and the tree keeps the name
        // and folder the user gave the file, as `adopt_real_uid` does. Taking
        // Drive's put the file back under its old name. A rename queued since
        // the read-back began has already moved the entry when the tree is
        // updated, so a name that changed in between is the user's too
        // (docs/BUGS.md B146, B172).
        let renaming = renaming
            || self
                .db
                .has_pending_op(&uid.to_string(), OP_RENAME)
                .unwrap_or(false);
        // A write queued since the check above has stamped its size on the
        // tree already, and the node read back must not put the landed size
        // back over it. Listings do the same (B308).
        let mut landed = [node.clone()];
        self.stamp_pending_sizes(&mut landed);
        let [node] = landed;
        self.with_tree(|st| {
            let moved = placed_in(st, uid) != before;
            let Some(entry) = st.by_uid.get(uid).and_then(|ino| st.entries.get(ino)) else {
                return;
            };
            let parent = entry.parent;
            let mut node = node.clone();
            if renaming || moved {
                node.name = entry.node.name.clone();
                node.parent_uid = entry.node.parent_uid.clone();
            }
            st.intern(parent, node);
        });
    }

    /// Where the tree has `uid`: its name and parent.
    pub fn placement(&self, uid: &NodeUid) -> Option<(String, Option<NodeUid>)> {
        placed_in(&self.tree(), uid)
    }

    /// A node's parent uid and name, as the tree currently has them.
    pub fn node_place(&self, uid: &NodeUid) -> Option<(NodeUid, String)> {
        {
            let st = self.tree();
            if let Some(entry) = st.by_uid.get(uid).and_then(|ino| st.entries.get(ino))
                && let Some(parent) = entry.node.parent_uid.clone()
            {
                return Some((parent, entry.node.name.clone()));
            }
        }
        // The in-memory tree only holds what has been walked to since the daemon
        // started, and the drain routinely runs before anything has walked to
        // this file — after a restart, or for a write that arrived by path. The
        // DB knows it anyway. Without this fallback a conflict copy was named
        // after the node's *uid* and dumped in the root, which is how a file
        // called `G88km…==~c2do…== (sync-conflict 1784429627)` appears at the
        // top of someone's Drive.
        let node = self.db.node_by_uid(&uid.to_string()).ok().flatten()?;
        Some((node.parent_uid.clone()?, node.name.clone()))
    }

    /// The name to show a user for `uid`, for a transfer entry or an activity
    /// log line.
    ///
    /// Falls back to something short and human rather than to the uid: a uid is
    /// 130 characters of base64 that identifies the file to us and to nobody
    /// else, and it has ended up in both the activity log and on real files in
    /// the Drive root. The link prefix keeps it traceable without pretending to
    /// be a name.
    pub fn node_name(&self, uid: &NodeUid) -> String {
        self.node_place(uid).map(|(_, n)| n).unwrap_or_else(|| {
            let short: String = uid.link_id.to_string().chars().take(8).collect();
            format!("recovered-{short}")
        })
    }
}

/// A registered cancellation flag for one in-flight upload, deregistered when
/// dropped. See [`Drain::begin_cancellable_upload`].
pub struct UploadCancel {
    registry: Arc<Mutex<HashMap<NodeUid, Arc<AtomicBool>>>>,
    uid: NodeUid,
    flag: Arc<AtomicBool>,
}

impl UploadCancel {
    /// Whether this upload was told to stop. Distinguishes an upload we
    /// abandoned on purpose from one the network broke.
    pub fn cancelled(&self) -> bool {
        self.flag.load(Ordering::Relaxed)
    }

    pub fn flag(&self) -> Arc<AtomicBool> {
        self.flag.clone()
    }
}

impl Drop for UploadCancel {
    fn drop(&mut self) {
        let mut registry = self.registry.lock();
        // By identity: a supersede racing this upload's last bytes may already
        // have registered the next one under the same uid.
        if registry
            .get(&self.uid)
            .is_some_and(|current| Arc::ptr_eq(current, &self.flag))
        {
            registry.remove(&self.uid);
        }
    }
}

/// The debounce arithmetic of [`Drain::revision_debounce`], without the map:
/// the last measured upload time for this node, bounded on both sides.
///
/// A node nobody has uploaded yet gets the fixed grace period, which is the
/// same answer the fixed debounce always gave.
pub fn adaptive_debounce(measured: Option<Duration>) -> Duration {
    measured
        .unwrap_or(DRAIN_REVISION_DEBOUNCE)
        .clamp(DRAIN_REVISION_DEBOUNCE, DRAIN_REVISION_DEBOUNCE_MAX)
}

/// What [`Drain::revision_conflict`] found.
#[derive(Debug, PartialEq, Eq)]
pub enum Checked {
    /// The write can be applied, over this revision of the file. `None` when
    /// the write has no recorded base, so Drive was not asked, or when Drive
    /// named no revision.
    Clear(Option<String>),
    /// The write must not be applied, and why.
    Conflict(String),
}

/// Whether the remote `node` moved on from the revision a queued write was
/// `base`d on — the reason string when it did, `None` when the write can still be
/// applied. Pure so it is testable without a live remote (the trashed/gone checks
/// stay in [`Drain::revision_conflict`], which does the fetch).
///
/// The revision id is the authoritative identity: it advances iff a *new* revision
/// was sealed. When both sides carry one, it alone decides — the server re-stamps
/// the *same* revision's mtime, and reading that drift as a change is exactly what
/// diverted a write into a conflict copy of its own base (B16/B25). Only when
/// there is no id to compare (an old sidecar, or a surface that omits it) does it
/// fall back to the observable `(mtime, size)` tuple.
pub fn revision_changed(base: &Baseline, node: &Node) -> Option<String> {
    if let (Some(base_rev), Some(remote_rev)) = (&base.revision_id, node_revision_id(node)) {
        return (*base_rev != remote_rev).then(|| {
            format!(
                "the remote revision changed under the queued write \
                 (based on revision {base_rev}, remote now at {remote_rev})"
            )
        });
    }
    // A base known only by its bytes: an upload of ours that landed and was
    // not read back, whose revision id and stamp Drive alone knows
    // (`docs/BUGS.md` B322).
    if base.revision_id.is_none()
        && let Some(base_sha) = &base.hash
        && let NodeKind::File {
            content_sha1: Some(remote_sha),
            ..
        } = &node.kind
    {
        return (!base_sha.eq_ignore_ascii_case(remote_sha) || node_size(node) != base.size).then(
            || {
                format!(
                    "the remote revision changed under the queued write \
                     (based on the upload with SHA-1 {base_sha}, remote now holds {remote_sha})"
                )
            },
        );
    }
    let (mtime, size) = (node.modification_time, node_size(node));
    (mtime != base.mtime || size != base.size).then(|| {
        format!(
            "the remote revision changed under the queued write \
             (expected {} bytes at mtime {}, found {size} at {mtime})",
            base.size, base.mtime
        )
    })
}

/// The base [`placeholder_base`] maps to the create's revision, for a create
/// whose placeholder had the local mtime `placeholder_mtime` and which landed
/// as `landed`. `None` when no write can have been based on the placeholder
/// without the rebase seeing it: Drive kept the stamp, or sealed no revision.
///
/// The size is the one the create sent, not the placeholder's as the tree has
/// it. A write open on the placeholder grows that before it is released, and a
/// size taken from the tree then matched no base: the write landed as a
/// conflict copy of the file's own create (docs/BUGS.md B310).
pub fn placeholder_record(placeholder_mtime: i64, landed: &Node) -> Option<Baseline> {
    if placeholder_mtime == landed.modification_time {
        return None;
    }
    Some(Baseline {
        mtime: placeholder_mtime,
        size: node_size(landed),
        hash: None,
        revision_id: Some(node_revision_id(landed)?),
    })
}

/// `base` as the revision it was made against, for [`revision_changed`].
///
/// A base with no revision id whose stamp is a landed create's placeholder
/// (`placeholder`) was taken from that placeholder by a write released while
/// the create landed: the release had taken its handle out of the tree, so the
/// rebase onto the landed node missed it, and it queued after the queued writes
/// were rebased. The placeholder's bytes are the ones the create sent, so the
/// base is the revision the create sealed. Compared by its local mtime instead,
/// the write was a conflict copy of the file's own create whenever the server
/// stamped the create a second later than the placeholder.
pub fn placeholder_base(base: &Baseline, placeholder: Option<&Baseline>) -> Baseline {
    match placeholder {
        Some(created)
            if base.revision_id.is_none()
                && created.mtime == base.mtime
                && created.size == base.size =>
        {
            created.clone()
        }
        _ => base.clone(),
    }
}

/// Note `sha` as the bytes of a revision of `uid` this daemon uploaded and
/// whose id it does not know ([`DrainState::sealed_unread`](crate::drain::DrainState)).
///
/// At most [`SEALED_UNREAD_KEPT`] per file, the newest: a file written over
/// and over on a link that keeps losing answers would grow the list without
/// end until its next read-back.
pub fn note_sealed_unread(
    sealed: &Mutex<HashMap<NodeUid, Vec<String>>>,
    uid: &NodeUid,
    sha: String,
) {
    let mut sealed = sealed.lock();
    let shas = sealed.entry(uid.clone()).or_default();
    if !shas.contains(&sha) {
        shas.push(sha);
    }
    if shas.len() > SEALED_UNREAD_KEPT {
        let extra = shas.len() - SEALED_UNREAD_KEPT;
        shas.drain(..extra);
    }
}

/// How long the read-back after an upload asks again while Drive answers with
/// another revision than the one the upload sealed ([`Drain::read_back`]).
const READ_BACK_WAIT: Duration = Duration::from_secs(10);
/// How often it asks meanwhile.
const READ_BACK_POLL: Duration = Duration::from_millis(500);

/// Whether `node`, read back after an upload sealed `sealed`, is at another
/// revision. A read that does not carry the revision is taken as it is.
fn is_late(node: &Node, sealed: &str) -> bool {
    node_revision_id(node).is_some_and(|revision| revision != sealed)
}

/// How many unread revisions [`note_sealed_unread`] keeps per file.
pub const SEALED_UNREAD_KEPT: usize = 8;

/// Whether Drive itself refused the request (HTTP 4xx): it answered, so the
/// request made nothing there. A lost answer, a timeout (408 included, which
/// is how a request that never got an answer reports) or a 5xx from a gateway
/// may have come after Drive made the revision.
fn drive_refused(e: &ProtonError) -> bool {
    !pdfs_drive::is_network_error(e)
        && matches!(e, ProtonError::Api(api)
            if (400..500).contains(&api.http_status) && api.http_status != 408)
}

/// Whether a queued write that found the remote moved on ([`revision_changed`]
/// fired) is nonetheless a single-writer self-supersede rather than a foreign
/// conflict — the remote sits at a revision this daemon sealed itself, so
/// chaining onto it is safe and forking would be wrong (B70 layer B).
///
/// `remote_rev` is the id the remote currently holds, `own_rev` this node's
/// latest own-sealed id. Requires a `complete` blob: an incomplete one's gaps
/// still refer to the stale base, so it must take the non-destructive
/// conflict-copy path instead of overwriting. A `None` remote id never matches
/// (there is nothing to prove it was ours), so absence falls through to a fork.
pub fn is_own_self_supersede(
    complete: bool,
    remote_rev: Option<&str>,
    own_rev: Option<&str>,
) -> bool {
    complete && remote_rev.is_some() && remote_rev == own_rev
}

/// A file in [`DrainState::reading_back`](crate::drain::DrainState) while this
/// lives: from before its upload's op is retired until the read-back has
/// recorded the revision, on every path out of the drain (`docs/BUGS.md` B317).
struct ReadingBack<'a> {
    files: &'a parking_lot::Mutex<std::collections::HashSet<NodeUid>>,
    uid: NodeUid,
}

impl<'a> ReadingBack<'a> {
    fn begin(
        files: &'a parking_lot::Mutex<std::collections::HashSet<NodeUid>>,
        uid: &NodeUid,
    ) -> Self {
        files.lock().insert(uid.clone());
        Self {
            files,
            uid: uid.clone(),
        }
    }
}

impl Drop for ReadingBack<'_> {
    fn drop(&mut self) {
        self.files.lock().remove(&self.uid);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proton_drive_rs::proton_sdk::api::ResponseCode;
    use proton_drive_rs::proton_sdk::error::ProtonApiError;

    fn api(http_status: u16) -> ProtonError {
        ProtonError::Api(ProtonApiError {
            code: ResponseCode::Unknown,
            http_status,
            message: String::new(),
            details: None,
        })
    }

    /// B320: only Drive's own refusal says an upload made nothing there.
    #[test]
    fn only_a_refusal_says_an_upload_did_not_land() {
        assert!(drive_refused(&api(400)));
        assert!(drive_refused(&api(422)));
        assert!(!drive_refused(&api(408)));
        assert!(!drive_refused(&ProtonError::Api(ProtonApiError {
            code: ResponseCode::RequestTimeout,
            http_status: 400,
            message: String::new(),
            details: None,
        })));
        assert!(!drive_refused(&api(500)));
        assert!(!drive_refused(&api(504)));
    }

    /// B320: each upload's bytes are noted once, and a file keeps only the
    /// newest few until its next read-back.
    #[test]
    fn unread_revisions_are_noted_once_and_kept_to_the_newest() {
        let sealed = Mutex::new(HashMap::new());
        let uid = parse_uid("vol~file").unwrap();
        note_sealed_unread(&sealed, &uid, "a".to_string());
        note_sealed_unread(&sealed, &uid, "a".to_string());
        assert_eq!(sealed.lock()[&uid], vec!["a".to_string()]);

        for n in 0..SEALED_UNREAD_KEPT + 3 {
            note_sealed_unread(&sealed, &uid, format!("sha{n}"));
        }
        let kept = sealed.lock()[&uid].clone();
        assert_eq!(kept.len(), SEALED_UNREAD_KEPT);
        assert_eq!(kept.first().unwrap(), "sha3");
        assert_eq!(
            kept.last().unwrap(),
            &format!("sha{}", SEALED_UNREAD_KEPT + 2)
        );
    }
}
