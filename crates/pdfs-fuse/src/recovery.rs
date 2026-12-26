//! Startup: rebuilding the tree and the queue from the database, and
//! recovering writes that were fsynced but not queued when the daemon stopped.

use super::*;
use pdfs_store::cache::staged_after;
use pdfs_vfs::namespace::{ReplaceOutcome, settle_from_drive, settle_from_queue};

impl Core {
    /// Rehydrate the in-memory `State` maps from the DB on mount, so a cold
    /// start serves previously-seen metadata (stable inodes, instant listings)
    /// without re-hitting the API. The root inode is already installed by
    /// [`ProtonFs::new`]; this fills in every other persisted node and rebuilds
    /// the child listings of folders the DB records as fully enumerated.
    pub(super) fn hydrate(&self) {
        let stored = match self.db.load_all() {
            Ok(s) => s,
            Err(e) => {
                warn!(error = %e, "db load_all failed; mounting cold");
                return;
            }
        };
        if stored.is_empty() {
            return;
        }
        // A write queued by a previous run carries the optimistic size the file
        // grew to, which the sealed remote revision does not yet reflect. The DB
        // node still holds the pre-write `claimed_size` (often 0 for a fresh
        // file), so without this a queued 500 MB file `stat`s as 0 bytes until
        // the drain lands — reads still serve from the staged blob, but `ls`
        // lying about the size reads as data loss. `hydrate_pending` ran before
        // us, so the pending map is populated; snapshot it here rather than hold
        // both locks at once.
        let pending_sizes = self.writes.queued_sizes();
        // `hydrate_pending` runs first and restores queued-trash tombstones.
        // Their node rows remain persisted as drain-time access authority, but
        // must not reappear in the mounted namespace after a restart.
        let hidden = self.writes.hidden();
        let mut st = self.state();

        // Pass 1: give every uid its inode from its local id (the root is
        // already mapped).
        for sn in &stored {
            if hidden.contains(&sn.node.uid) || st.by_uid.contains_key(&sn.node.uid) {
                continue;
            }
            st.by_uid
                .insert(sn.node.uid.clone(), state::lid_ino(sn.lid));
        }

        // Pass 2: materialize entries, resolving each parent's inode by uid.
        // Track folders flagged complete so their listings rebuild in pass 3.
        let mut listed_dirs: Vec<u64> = Vec::new();
        let mut restamped: Vec<Node> = Vec::new();
        for sn in stored {
            let StoredNode {
                mut node, listed, ..
            } = sn;
            if hidden.contains(&node.uid) {
                continue;
            }
            let Some(&ino) = st.by_uid.get(&node.uid) else {
                continue;
            };
            // Re-apply a queued write's optimistic size so `stat` matches what
            // reads (served from the staged blob) already return.
            //
            // The row gets it too. A write recovered from its blob never
            // reached the row, and once its upload lands nothing is queued to
            // stamp it from: a stop before Drive's copy was read back left a
            // file with bytes on Drive and size 0 here, and the next append
            // wrote zeros over them (`docs/BUGS.md` B387).
            if let Some(&len) = pending_sizes.get(&node.uid)
                && let NodeKind::File { claimed_size, .. } = &mut node.kind
                && *claimed_size != Some(len as i64)
            {
                *claimed_size = Some(len as i64);
                restamped.push(node.clone());
            }
            if listed && node.is_folder() {
                listed_dirs.push(ino);
            }
            // A root entry is owned by `ProtonFs::new`; don't overwrite it.
            if st.roots.contains(&ino) {
                continue;
            }
            // A node whose parent row never made it to disk must not be adopted
            // by the root: it would surface as a phantom top-level entry.
            let parent = node
                .parent_uid
                .as_ref()
                .and_then(|p| st.by_uid.get(p).copied())
                .unwrap_or(ORPHAN_INO);
            let uid = node.uid.clone();
            st.entries.insert(
                ino,
                Entry {
                    uid,
                    parent,
                    node,
                    access: pdfs_core::Access::Unknown,
                    lookup_count: 1,
                    open_count: 0,
                    unlinked: false,
                },
            );
        }
        st.write_through_all(restamped);
        st.hydrate_access();

        // Pass 3: rebuild child listings for fully-enumerated folders.
        let listings = crate::state::listed_children(&st.entries, listed_dirs);
        st.children.extend(listings);
        info!(nodes = st.entries.len(), "hydrated metadata cache from db");
    }

    /// Startup recovery of the queue, with this daemon as its host.
    pub(crate) fn recovery(&self) -> Recovery {
        Recovery {
            db: self.db.clone(),
            cache: self.cache.clone(),
            writes: self.writes.clone(),
            host: Arc::new(self.clone()),
        }
    }
}

/// A staged write no op refers to, beside one for the same node that is queued.
enum BesideTheQueue {
    NeverQueued,
    Replaced,
}

/// What recovery needs from the rest of the daemon.
pub(crate) trait RecoveryHost: Send + Sync {
    /// Queue a write recovered from a blob fsynced before a stop, as if its
    /// handle had just been released.
    fn queue_recovered(&self, uid: &NodeUid, blob: &Path, meta: StagedWrite) -> Result<(), Errno>;

    /// Drive's node `uid`: `None` when Drive cannot be asked now, and
    /// `Some(None)` when it does not have the node.
    fn remote_node(&self, uid: &NodeUid) -> Option<Option<Node>>;

    /// The uid Drive gave the node made here as `uid`, once its create landed.
    fn landed(&self, uid: &NodeUid) -> Option<NodeUid>;

    /// Queue the rename of `uid` to `name` in `parent`, in the database alone:
    /// the tree is not read from it yet.
    fn finish_rename(
        &self,
        uid: &NodeUid,
        parent: &NodeUid,
        name: &str,
    ) -> Result<(), Box<dyn std::error::Error>>;

    /// Bring a replaced node back out of Drive's trash. Best effort; a failure
    /// is logged and recorded in the activity log.
    fn restore_victim(&self, uid: &NodeUid, parent: &NodeUid, name: &str);
}

impl RecoveryHost for Core {
    fn queue_recovered(&self, uid: &NodeUid, blob: &Path, meta: StagedWrite) -> Result<(), Errno> {
        self.enqueue_staged_write(uid, 0, blob, meta)
    }

    fn remote_node(&self, uid: &NodeUid) -> Option<Option<Node>> {
        if !self.is_online() {
            return None;
        }
        match self.block_on_bounded(self.drive.enumerate_nodes(std::slice::from_ref(uid))) {
            Ok(nodes) => Some(nodes.into_iter().find(|node| node.uid == *uid)),
            Err(error) if is_gone(&error) => Some(None),
            Err(error) => {
                self.lost_link(&error, "settle a replacing rename");
                None
            }
        }
    }

    fn landed(&self, uid: &NodeUid) -> Option<NodeUid> {
        self.landed_stand_in_uid(uid)
    }

    fn finish_rename(
        &self,
        uid: &NodeUid,
        parent: &NodeUid,
        name: &str,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let id = uid.to_string();
        let mut node = self.db.node_by_uid(&id)?.ok_or("the node is not known")?;
        if is_local_uid(uid) {
            if !self.db.rewrite_op_target(&id, &parent.to_string(), name)? {
                return Err("its create is not queued".into());
            }
            if is_transient_name(&node.name) && !is_transient_name(name) {
                self.db.set_create_hold(&id, false)?;
            }
        } else {
            let old_parent = node.parent_uid.clone().ok_or("the node has no folder")?;
            let old_name = Some(node.name.clone());
            self.drainer()
                .enqueue_rename_from(uid, &old_parent, parent, name, old_name)?;
        }
        pdfs_drive::rename_node_to(&mut node, name);
        node.parent_uid = Some(parent.clone());
        self.db.upsert_node(&node)?;
        Ok(())
    }

    fn restore_victim(&self, uid: &NodeUid, parent: &NodeUid, name: &str) {
        self.restore_replaced(Some(&(0, uid.clone())), parent, name);
    }
}

/// Rebuilds the queue from the database and the staging area after a
/// restart. Holds the database, the content cache and the write-back's state;
/// queueing a recovered write goes through [`RecoveryHost`].
pub(crate) struct Recovery {
    db: Arc<Db>,
    cache: Arc<ContentCache>,
    writes: writes::WriteState,
    host: Arc<dyn RecoveryHost>,
}

impl Recovery {
    /// Settle the replacing renames an earlier run started and did not end
    /// (`docs/BUGS.md` B302): forget the ones that reached their end state,
    /// finish the ones whose victim is gone from here, and put the victim back
    /// where Drive alone has the first half. One that needs Drive while Drive
    /// cannot be asked stays for a later pass.
    ///
    /// Runs at mount, after [`hydrate_pending`](Self::hydrate_pending), and on
    /// the drain's idle passes. The journal holds only this run's own renames
    /// apart from cut-off ones, and those are left alone, so the idle pass
    /// never undoes a rename in progress.
    pub(crate) fn settle_replaces(&self, at_start: bool) {
        let intents = match self.db.open_replaces() {
            Ok(intents) if intents.is_empty() => return,
            Ok(intents) => intents,
            Err(error) => {
                warn!(%error, "reading cut-off replacing renames failed");
                return;
            }
        };
        let ops = match self.db.pending_ops() {
            Ok(ops) => ops,
            Err(error) => {
                warn!(%error, "reading the queue to settle replacing renames failed");
                return;
            }
        };
        for intent in intents {
            let (Some(source), Some(victim), Some(parent)) = (
                parse_node_uid(&intent.source_uid),
                parse_node_uid(&intent.victim_uid),
                parse_node_uid(&intent.new_parent_uid),
            ) else {
                warn!(source = %intent.source_uid, "dropping a replace intent with an unparseable uid");
                let _ = self.db.end_replace(&intent.source_uid);
                continue;
            };
            // Created here, and landed since the entry was written.
            let landed = |uid: NodeUid| match is_local_uid(&uid) {
                true => self.host.landed(&uid).unwrap_or(uid),
                false => uid,
            };
            let (source, victim) = (landed(source), landed(victim));
            let (source_id, victim_id) = (source.to_string(), victim.to_string());
            // The source's end state is queued when one of its ops puts it at
            // the new name: a rename, or the create a queued node's rename
            // rewrote.
            let rename_queued = ops.iter().any(|op| {
                op.uid == source_id
                    && [OP_RENAME, OP_CREATE, OP_MKDIR].contains(&op.kind.as_str())
                    && op.parent_uid.as_deref() == Some(intent.new_parent_uid.as_str())
                    && op.name.as_deref() == Some(intent.new_name.as_str())
            });
            // A create that may have been sent turns into a trash when it is
            // taken back, and one never sent goes.
            let victim_removed = match is_local_uid(&victim) {
                true => !ops
                    .iter()
                    .any(|op| op.uid == victim_id && op.kind != OP_TRASH),
                false => ops
                    .iter()
                    .any(|op| op.uid == victim_id && op.kind == OP_TRASH),
            };
            if victim_removed && !at_start {
                // Someone deleted it since: the user's own last word.
                let _ = self.db.end_replace(&intent.source_uid);
                continue;
            }
            let outcome = settle_from_queue(rename_queued, victim_removed, is_local_uid(&victim))
                .unwrap_or_else(|| {
                    if is_local_uid(&source) {
                        // A queued node whose create landed under the rename;
                        // Drive knows it by a uid this entry does not have.
                        warn!(%source, %victim, name = intent.new_name,
                            "cannot settle a replacing rename of a node created here; leaving the replaced node in the trash");
                        return ReplaceOutcome::Done;
                    }
                    let source_node = self.host.remote_node(&source);
                    let victim_node = match source_node {
                        Some(_) => self.host.remote_node(&victim),
                        None => None,
                    };
                    settle_from_drive(
                        &parent,
                        &intent.new_name,
                        source_node.as_ref().map(Option::as_ref),
                        victim_node.as_ref().map(Option::as_ref),
                    )
                });
            match outcome {
                ReplaceOutcome::Wait => continue,
                ReplaceOutcome::Done => {
                    info!(%source, name = intent.new_name, "a replacing rename cut off by a stop had finished");
                }
                ReplaceOutcome::FinishRename => {
                    if is_local_uid(&victim)
                        && let Err(error) = self.db.delete_node(&victim)
                    {
                        warn!(%victim, %error, "forgetting a replaced node failed");
                    }
                    match self.host.finish_rename(&source, &parent, &intent.new_name) {
                        Ok(()) => info!(%source, %victim, name = intent.new_name,
                            "finished a replacing rename cut off by a stop"),
                        Err(error) => warn!(%source, %victim, name = intent.new_name, %error,
                            "cannot finish a replacing rename cut off by a stop"),
                    }
                }
                ReplaceOutcome::RestoreVictim => {
                    self.host.restore_victim(&victim, &parent, &intent.new_name);
                    info!(%victim, name = intent.new_name, "restored a node a cut-off rename had replaced");
                }
            }
            if let Err(error) = self.db.end_replace(&intent.source_uid) {
                warn!(%source, %error, "ending a settled replace intent failed");
            }
        }
    }

    /// Rebuild the in-memory pending map from the `pending_op` table on mount.
    ///
    /// A queued write survives a restart — that is the point of persisting it —
    /// so until the drain worker gets to it, reads of that file must still come
    /// from its staged blob rather than the remote's older revision.
    ///
    /// A row whose blob has gone missing is dropped: there is nothing left to
    /// upload, and keeping it would fail forever.
    pub(crate) fn hydrate_pending(&self) {
        let ops = match self.db.pending_ops() {
            Ok(ops) => ops,
            Err(e) => {
                error!(error = %e, "loading pending uploads failed");
                return;
            }
        };
        let mut map = self.writes.pending.lock();
        let mut restored = 0usize;
        for op in ops {
            let Some(uid) = parse_node_uid(&op.uid) else {
                error!(uid = %op.uid, id = op.id, "pending op has an unparseable uid; dropping");
                let _ = self.db.delete_op(op.id);
                continue;
            };
            if op.kind == OP_TRASH {
                self.writes.hide(&uid);
            }
            restored += 1;
            // Only a revision must have a blob. A create carries none until
            // something is written to it (`touch` offline is a legitimate op
            // with nothing to serve), and a rename never has one. A trash keeps
            // the blob of a create it withdrew only to find the node by, not
            // to serve. All still have to be replayed, so only the blob — if
            // any — is checked.
            if op.kind == OP_TRASH || (op.blob_path.is_none() && op.kind != OP_REVISION) {
                continue;
            }
            let parsed = op
                .meta_json
                .as_deref()
                .and_then(|j| serde_json::from_str::<StagedWrite>(j).ok())
                .zip(op.blob_path.as_deref().map(PathBuf::from));
            let Some((meta, path)) = parsed else {
                error!(uid = %op.uid, id = op.id, "pending op is unreadable; dropping");
                self.drop_unrecoverable_op(&op, &uid);
                restored -= 1;
                continue;
            };
            if !path.exists() {
                error!(%uid, path = %path.display(), "staged blob is gone; dropping pending op");
                self.drop_unrecoverable_op(&op, &uid);
                restored -= 1;
                continue;
            }
            map.insert(uid, PendingRevision { path, meta });
        }
        if restored > 0 {
            info!(count = restored, "restored pending ops");
        }
    }

    /// Re-attach staged blobs that no queued op refers to.
    ///
    /// `staging/` holds the only copy of writes the kernel has already been
    /// told succeeded. Three release-path failures put bytes there and return
    /// `EIO` without leaving a `pending_op` row behind — an access change
    /// mid-release, a write overlapping an undrained incomplete edit, a create
    /// that drained out from under its own handle. Until now nothing ever
    /// walked the directory again: `hydrate_pending` reads the op table and
    /// [`recover_fsynced_writes`](Self::recover_fsynced_writes) reads
    /// `recovery/`, so an orphaned staged blob was invisible to the daemon and
    /// to the user alike, and stayed that way until someone found the file.
    ///
    /// Runs once at mount, after `hydrate_pending`, so `pending` already
    /// describes what the queue owns. An orphan whose sidecar names a real node
    /// is queued as an ordinary revision — the condition that made it fail is
    /// gone by definition, since the op it collided with has since drained.
    /// Anything that cannot be addressed (no sidecar, an unparseable uid, a
    /// `local~` placeholder whose create is gone) is left in place and named in
    /// the log: unexplained bytes are never evidence that user data is
    /// disposable.
    pub(crate) fn reconcile_staging(&self) {
        self.requeue_staging();
        if let Err(error) = self.db.forget_landed_blobs() {
            warn!(%error, "forgetting what the last run's creates landed with failed");
        }
    }

    fn requeue_staging(&self) {
        let mut staged = self.cache.staged_writes();
        if staged.is_empty() {
            return;
        }
        // Oldest first, so of two that were never queued the later one stays.
        staged.sort_by(|(a, _), (b, _)| match staged_after(a, b) {
            Some(true) => std::cmp::Ordering::Greater,
            Some(false) if a != b => std::cmp::Ordering::Less,
            _ => std::cmp::Ordering::Equal,
        });
        let claimed = match self.db.op_blob_paths() {
            Ok(paths) => paths,
            Err(e) => {
                error!(error = %e, "cannot read queued blob paths; skipping staging reconcile");
                return;
            }
        };
        let mut queued = 0usize;
        let mut stranded = 0usize;
        let mut retired = 0usize;
        let mut retired_bytes = 0u64;
        let mut example: Option<PathBuf> = None;
        for (blob, meta) in staged {
            if claimed.contains(&blob.to_string_lossy().into_owned()) {
                continue;
            }
            let addressable = meta.as_ref().and_then(|m| parse_node_uid(&m.uid));
            let (meta, addressable) = match addressable.as_ref().and_then(|u| self.landed(u, &blob))
            {
                Some((_, false)) => {
                    debug!(blob = %blob.display(), "discarding what a create landed with");
                    self.cache.discard_staged(&blob);
                    continue;
                }
                Some((real, true)) => {
                    let uid = real.to_string();
                    (meta.map(|meta| StagedWrite { uid, ..meta }), Some(real))
                }
                None => (meta, addressable),
            };
            let beside = addressable
                .as_ref()
                .and_then(|uid| self.beside_the_queue(uid, &blob));
            if let (Some(meta), Some(uid), Some(beside)) = (&meta, &addressable, beside) {
                match beside {
                    BesideTheQueue::Replaced => {
                        debug!(%uid, blob = %blob.display(), "discarding a staged write a queued one replaced");
                        self.cache.discard_staged(&blob);
                    }
                    BesideTheQueue::NeverQueued => {
                        let outcome = self.host.queue_recovered(uid, &blob, meta.clone());
                        // Queued or not, the bytes may have a new name.
                        if !blob.exists() {
                            self.cache.discard_staged(&blob);
                        }
                        match outcome {
                            Ok(()) => queued += 1,
                            Err(e) => {
                                stranded += 1;
                                error!(%uid, blob = %blob.display(), error = ?e,
                                       "cannot queue a write staged before a crash; bytes kept");
                            }
                        }
                    }
                }
                continue;
            }
            let Some((meta, uid)) = meta.zip(addressable).filter(|(_, uid)| !is_local_uid(uid))
            else {
                if let Some(bytes) = orphan_past_retention(&blob) {
                    retired += 1;
                    retired_bytes += bytes;
                    warn!(blob = %blob.display(), bytes,
                          age_days = STAGING_ORPHAN_RETAIN.as_secs() / 86_400,
                          "retiring staged bytes that name no node and have outlived retention");
                    self.cache.discard_staged(&blob);
                    continue;
                }
                stranded += 1;
                example.get_or_insert_with(|| blob.clone());
                continue;
            };
            if self.writes.is_queued(&uid) {
                // A newer write for the same node is queued and carries its own
                // blob. These bytes are older; keeping them is right, uploading
                // them over the newer ones is not.
                stranded += 1;
                warn!(%uid, blob = %blob.display(),
                      "staged bytes are superseded by a queued write; kept for recovery");
                continue;
            }
            if self
                .db
                .has_pending_op(&uid.to_string(), OP_TRASH)
                .unwrap_or(false)
            {
                // The node was deleted while a handle still read these bytes,
                // and the daemon stopped before its trash went out. Queued again,
                // they lost their blob when the trash landed and retried on it
                // for good (`docs/BUGS.md` B188).
                info!(%uid, blob = %blob.display(),
                      "staged bytes belong to a node whose trash is queued; discarded");
                self.cache.discard_staged(&blob);
                continue;
            }
            let op = PendingOp {
                id: 0,
                kind: OP_REVISION.to_string(),
                uid: uid.to_string(),
                parent_uid: None,
                name: None,
                blob_path: Some(blob.to_string_lossy().into_owned()),
                meta_json: Some(serde_json::to_string(&meta).unwrap_or_default()),
                created_at: now_millis(),
                attempts: 0,
                last_error: None,
                next_attempt_at: now_millis(),
            };
            match self.db.enqueue_op(&op) {
                Ok((_, superseded)) => {
                    if let Some(old) = superseded {
                        self.cache.discard_staged(Path::new(&old));
                    }
                    self.writes.pending.lock().insert(
                        uid.clone(),
                        PendingRevision {
                            path: blob.clone(),
                            meta,
                        },
                    );
                    queued += 1;
                }
                Err(e) => {
                    stranded += 1;
                    error!(%uid, blob = %blob.display(), error = %e,
                           "cannot queue an orphaned staged write; bytes kept");
                }
            }
        }
        if stranded > 0 {
            // One line, not one per blob. A tree of them says exactly as much as
            // a single count and an example does, and said it on every mount:
            // 86 identical warnings for the same 86 files, boot after boot.
            warn!(
                count = stranded,
                example = %example.map(|b| b.display().to_string()).unwrap_or_default(),
                "staged bytes belong to no queued upload and name no node; kept for recovery"
            );
        }
        if queued > 0 || stranded > 0 || retired > 0 {
            info!(
                queued,
                stranded, retired, retired_bytes, "reconciled orphaned staged writes"
            );
        }
    }

    /// The uid Drive gave the file `uid` stands in for, and whether `blob` was
    /// staged after what its create landed with. `None` for a create that has
    /// not landed, or not just before the last run ended.
    ///
    /// A write closed as the create lands is staged under the stand-in and then
    /// queued for the real file. Killed in between, the daemon left it in
    /// staging for good (`docs/BUGS.md` B406).
    fn landed(&self, uid: &NodeUid, blob: &Path) -> Option<(NodeUid, bool)> {
        if !is_local_uid(uid) {
            return None;
        }
        let sent = self.db.landed_blob(&uid.to_string()).ok().flatten()?;
        let real = self.host.landed(uid)?;
        let later = sent.is_empty() || staged_after(blob, Path::new(&sent))?;
        Some((real, later))
    }

    /// What `blob` is to the write queued for the same node, if one is. The
    /// daemon stages a write, queues it, and then discards the one it replaced.
    /// Killed before the second step it leaves the newest bytes without an op,
    /// and before the third the older ones (`docs/BUGS.md` B384).
    fn beside_the_queue(&self, uid: &NodeUid, blob: &Path) -> Option<BesideTheQueue> {
        if self
            .db
            .has_pending_op(&uid.to_string(), OP_TRASH)
            .unwrap_or(true)
        {
            return None;
        }
        match self.writes.queued(uid) {
            Some(queued) => staged_after(blob, &queued.path).map(|later| match later {
                true => BesideTheQueue::NeverQueued,
                false => BesideTheQueue::Replaced,
            }),
            // The create of a new file waits for its first bytes.
            None => (is_local_uid(uid) && self.db.has_create_op(&uid.to_string()).unwrap_or(false))
                .then_some(BesideTheQueue::NeverQueued),
        }
    }

    /// Queue the writes that an unclean shutdown caught between `fsync(2)` and
    /// `close(2)`.
    ///
    /// `fsync` promises the bytes survive a crash, but the queueing that makes a
    /// write outlive the daemon happens at `release`. A crash in between used to
    /// lose the data outright, because the scratch directory is cleared at open.
    /// Now `fsync` leaves a sidecar, `ContentCache::open` moves those blobs to
    /// `recovery/`, and this walks them into the same staging + queued-op path a
    /// normal release takes.
    ///
    /// Runs after [`hydrate_pending`](Self::hydrate_pending), which is what makes
    /// the incomplete-blob check in [`enqueue_staged_write`](Self::enqueue_staged_write)
    /// meaningful: a recovered partial write whose earlier write is still queued
    /// must not gap-fill from a remote revision that no longer describes the
    /// file. With `pending` already loaded, that case is detected and the bytes
    /// are parked rather than mis-filled.
    ///
    /// Failure is per-write and never fatal: a node that no longer exists, or an
    /// op that cannot be queued, leaves its blob in `recovery/` for the next run
    /// (and for a human) instead of taking the mount down.
    pub(crate) fn recover_fsynced_writes(&self) {
        let recovered = self.cache.recovered_writes();
        if recovered.is_empty() {
            return;
        }
        let mut queued = 0usize;
        for (blob, meta) in recovered {
            let Some(uid) = parse_node_uid(&meta.uid) else {
                error!(uid = %meta.uid, "recovered write has an unparseable uid; keeping bytes");
                continue;
            };
            // Written to a file made here whose create landed before the stop.
            // Asked for under the stand-in the file had when it was opened, it
            // was not found, and the write was not uploaded (`docs/BUGS.md`
            // B406).
            let (uid, meta) = match self.host.landed(&uid) {
                Some(real) => {
                    let uid = real.to_string();
                    (real, StagedWrite { uid, ..meta })
                }
                None => (uid, meta),
            };

            // If the write is incomplete and an earlier edit is still queued, merging it
            // now would use the wrong remote base. enqueue_staged_write would abandon it
            // to staging; keep it in recovery instead so the drain loop can queue it
            // once the queue clears.
            if !meta.complete && self.writes.is_queued(&uid) {
                continue;
            }

            // The inode is only used to stamp the in-memory tree with the new
            // size, and nothing is interned this early — `hydrate` reads the
            // size back off `pending` when the node is first looked up, so 0
            // (no such inode) is correct rather than merely tolerable.
            match self.host.queue_recovered(&uid, &blob, meta) {
                Ok(()) => {
                    self.cache.discard_recovered(&blob);
                    queued += 1;
                }
                Err(e) => {
                    error!(%uid, blob = %blob.display(), error = ?e,
                           "cannot queue a recovered write; bytes kept for the next run");
                    // Some failures (a partial write parked by
                    // `stage_orphaned_write`) still consume the blob. Its sidecar
                    // would then describe nothing, so retire it — the bytes are
                    // in staging, which is where a human looks for them.
                    if !blob.exists() {
                        self.cache.discard_recovered(&blob);
                    }
                }
            }
        }
        if queued > 0 {
            info!(
                count = queued,
                "recovered fsynced writes from an unclean shutdown"
            );
        }
    }

    /// Discard an op that can never be performed, because the bytes it was to
    /// upload are gone from staging (something outside the daemon deleted them).
    ///
    /// For a node that only ever existed locally, the placeholder goes too. Its
    /// content is unrecoverable and nothing will ever mint it a real uid, so
    /// leaving the row would strand a file in the tree that can be listed but
    /// never read and never uploaded.
    fn drop_unrecoverable_op(&self, op: &PendingOp, uid: &NodeUid) {
        let _ = self.db.delete_op(op.id);
        if is_local_uid(uid) {
            error!(%uid, name = op.name.as_deref().unwrap_or("?"),
                   "discarding a node whose only copy was lost");
            if let Err(e) = self.db.delete_node(uid) {
                warn!(%uid, error = %e, "db delete_node failed for lost local node");
            }
        }
    }
}
