//! Queueing creates, renames and trashes, and taking queued ops back again: the half
//! of the queue a view's requests feed, which the drain then empties.
//!
//! What a view checks first (that the nodes are writable) stays with the
//! view; what is queued here has passed those checks. Every failure is logged
//! here, so a view only maps it to its own error.

use std::path::{Path, PathBuf};

use pdfs_drive::parse_uid;
use pdfs_store::db::{OP_CREATE, OP_MKDIR, OP_RENAME, PARK_UNTIL, PendingOp, RenameMeta};
use proton_drive_rs::Node;
use proton_drive_rs::proton_sdk::ids::NodeUid;
use tracing::{debug, error, warn};

use super::{CREATE_OPEN_GRACE, Drain, DrainHost, now_millis};
use crate::ids::local_node_uid;
use crate::nodes::local_node;

type DrainResult<T> = Result<T, Box<dyn std::error::Error>>;

impl<H: DrainHost> Drain<'_, H> {
    /// Invent a node named `name` under `parent_uid` and queue the op that
    /// will make it real. Returns the node to intern, exactly as the online
    /// path returns the one the server minted. The caller checked that
    /// `parent_uid` is writable.
    ///
    /// The parent may itself be a placeholder — `mkdir -p` offline, or `cp -r` of
    /// a tree. That is fine: the op records the parent it was made under by local
    /// id, and is not sent until the parent's row has the uid it landed as.
    ///
    /// `hold` parks the create: its name is transient, its bytes ride on this
    /// create (via `attach_blob_to_create`), and they must not upload until a
    /// rename to the finished name un-parks it (docs/BUGS.md B70).
    pub fn queue_local_node_authorized(
        &self,
        parent_uid: &NodeUid,
        name: &str,
        is_dir: bool,
        hold: bool,
    ) -> DrainResult<Node> {
        // The row the tree would give it anyway, now: the node goes by its
        // local id until it lands.
        let lid = self
            .db
            .add_local_row(
                &parent_uid.to_string(),
                name,
                is_dir,
                pdfs_core::timestamp::now_secs(),
            )
            .map_err(|e| {
                error!(%parent_uid, name, error = %e, "giving a local node its row failed");
                e
            })?;
        let uid = local_node_uid(lid);
        let node = local_node(uid.clone(), parent_uid.clone(), name.to_string(), is_dir);
        let op = PendingOp {
            id: 0,
            kind: if is_dir { OP_MKDIR } else { OP_CREATE }.to_string(),
            uid: uid.to_string(),
            parent_uid: Some(parent_uid.to_string()),
            name: Some(name.to_string()),
            blob_path: None,
            meta_json: None,
            created_at: now_millis(),
            attempts: 0,
            last_error: None,
            next_attempt_at: match (hold, is_dir) {
                (true, _) => PARK_UNTIL,
                (false, true) => 0,
                (false, false) => now_millis() + CREATE_OPEN_GRACE.as_millis() as i64,
            },
        };
        self.db.enqueue_new_node(&op, &node).map_err(|e| {
            error!(%parent_uid, name, error = %e, "queueing local node failed");
            e
        })?;
        debug!(%uid, %parent_uid, name, is_dir, "created node offline; queued");
        // A folder is due now; without this the workers slept through it to
        // the idle poll (B160). A file is not: its bytes ride on the create, and
        // its release makes the create due and wakes the drain, with bytes or
        // without (B192).
        if is_dir {
            self.wake();
        }
        Ok(node)
    }

    /// Queue giving `uid` (tree inode `ino`) the name `new_name` in
    /// `new_parent_uid` (tree inode `new_parent_ino`), and apply it to the
    /// tree now. Its access was checked by the caller, immediately before
    /// any destructive half of the same request; rechecking here could reject
    /// after that half had already completed.
    pub fn queue_rename_authorized(
        &self,
        ino: u64,
        uid: &NodeUid,
        old_parent_uid: &NodeUid,
        new_parent_ino: u64,
        new_parent_uid: &NodeUid,
        new_name: &str,
    ) -> DrainResult<()> {
        // Through the guard, so the node's row has moved before the rename
        // answers. Through the raw lock it stayed in its old folder until
        // another thread released a guard, and a listing of that folder put
        // the node back under its old name (`docs/BUGS.md` B329).
        //
        // The op is queued under the same guard. A landing that saw the op
        // before the entry moved kept the old name as the user's, and wrote
        // it to the node's row after the rename had written the new one. A
        // listing then took the row's name over Drive's (`docs/BUGS.md` B337).
        {
            let mut st = self.tree();
            let original_name = st.entries.get(&ino).map(|entry| entry.node.name.clone());
            self.enqueue_rename_from(uid, old_parent_uid, new_parent_uid, new_name, original_name)?;
            if self.take_back_deleted(uid)? {
                return Err(format!("{uid} was deleted while it was being renamed").into());
            }
            st.rename_in_place(ino, new_parent_ino, new_parent_uid, new_name);
        }
        self.wake();
        debug!(%uid, %new_parent_uid, new_name, "renamed offline; queued");
        Ok(())
    }

    /// Drop the change just queued for `uid` if the file was deleted here
    /// meanwhile. Returns whether it was.
    ///
    /// A trash that lands drops such a change. It hides the file first, so a
    /// change queued too late for that finds the file hidden here
    /// (`docs/BUGS.md` B398).
    pub fn take_back_deleted(&self, uid: &NodeUid) -> DrainResult<bool> {
        if !self.writes.is_hidden(uid) {
            return Ok(false);
        }
        for blob in self.db.drop_changes(&uid.to_string())? {
            self.cache.discard_staged(Path::new(&blob));
        }
        Ok(true)
    }

    /// Record the queued rename op, and nothing else: the caller moves the node
    /// in the tree, through the kernel or around it.
    ///
    /// The op records the desired end state rather than the step, so it both
    /// supersedes any earlier queued rename and lets the drain skip whichever
    /// half the remote already agrees with. `new_parent_uid` may be a
    /// placeholder, a folder created offline: the op waits for that folder's
    /// drain to rewrite it, exactly as a queued create does.
    pub fn enqueue_rename(
        &self,
        ino: u64,
        uid: &NodeUid,
        old_parent_uid: &NodeUid,
        new_parent_uid: &NodeUid,
        new_name: &str,
    ) -> DrainResult<()> {
        let original_name = self
            .tree
            .lock()
            .entries
            .get(&ino)
            .map(|entry| entry.node.name.clone());
        self.enqueue_rename_from(uid, old_parent_uid, new_parent_uid, new_name, original_name)
    }

    /// [`Self::enqueue_rename`] for a node the tree has under `original_name`.
    pub fn enqueue_rename_from(
        &self,
        uid: &NodeUid,
        old_parent_uid: &NodeUid,
        new_parent_uid: &NodeUid,
        new_name: &str,
        original_name: Option<String>,
    ) -> DrainResult<()> {
        // A rename that replaces a queued one keeps where the node started.
        let meta = match self.db.pending_op_meta(&uid.to_string(), OP_RENAME) {
            Ok(Some(json)) => serde_json::from_str::<RenameMeta>(&json).map_err(|error| {
                error!(%uid, %error, "queued rename authority metadata is invalid");
                error
            })?,
            Ok(None) => RenameMeta {
                original_parent_uid: old_parent_uid.to_string(),
                original_name,
            },
            Err(error) => {
                error!(%uid, %error, "reading queued rename authority failed");
                return Err(error.into());
            }
        };
        let meta_json = serde_json::to_string(&meta).map_err(|error| {
            error!(%uid, %error, "serializing queued rename authority failed");
            error
        })?;
        let op = PendingOp {
            id: 0,
            kind: OP_RENAME.to_string(),
            uid: uid.to_string(),
            parent_uid: Some(new_parent_uid.to_string()),
            name: Some(new_name.to_string()),
            blob_path: None,
            meta_json: Some(meta_json),
            created_at: now_millis(),
            attempts: 0,
            last_error: None,
            next_attempt_at: 0,
        };
        self.db.enqueue_op(&op).map_err(|e| {
            error!(%uid, new_name, error = %e, "queueing rename failed");
            e
        })?;
        Ok(())
    }

    /// Queue trashing a node the server knows about, and drop it from the tree
    /// now. The caller checked that `uid` is writable.
    ///
    /// Anything else queued for this node is discarded first: the user has said
    /// the file should not exist, so uploading bytes to it or renaming it are
    /// both work towards an outcome nobody wants any more. That does throw away
    /// staged bytes that never landed — which is precisely what deleting an
    /// un-uploaded file means, and the alternative (upload it, then trash it) is
    /// worse in every way.
    ///
    /// A file still open keeps the bytes its handle reads, the queued ones and
    /// the cached ones, as when the trash is sent at once: a partial write
    /// fills its gaps from them, offline too (`docs/BUGS.md` B186). The final
    /// close or the trash landing, whichever comes last, lets go of them.
    ///
    /// `open` is whether the caller found the file open. A create that landed
    /// under a delete is trashed by its real uid before the tree has it, so
    /// asking the tree alone took an open file for closed (`docs/BUGS.md`
    /// B257).
    pub fn queue_trash_authorized(&self, uid: &NodeUid, name: &str, open: bool) -> DrainResult<()> {
        // The bytes below are about to be discarded, and a drain worker may be
        // reading them onto the wire right now. Stop it first: with several
        // workers the trash op this queues can be claimed while that upload is
        // still running, and the two would race to decide whether the file
        // exists.
        self.cancel_upload(uid);
        let (_, blobs) = self
            .db
            .replace_ops_with_trash(&uid.to_string(), name, now_millis())
            .map_err(|e| {
                error!(%uid, error = %e, "queueing trash failed");
                e
            })?;
        let open_now = open || self.is_open_anywhere(uid);
        if open_now {
            let read_from = self.pending_blob(uid);
            self.release_dropped_below(
                blobs
                    .into_iter()
                    .filter(|blob| read_from.as_deref() != Some(Path::new(blob)))
                    .collect(),
            );
        } else {
            self.release_dropped_ops(uid, blobs);
        }
        self.writes.hide(uid);
        // Withdrawn from the tree, which every view serves from, so no other
        // view goes on serving a file the user just trashed (`docs/BUGS.md`
        // B74).
        self.with_tree(|st| {
            st.unlink_mem(uid);
        });
        if !open_now {
            self.cache.evict(uid);
            self.reads.evict(uid);
        }
        // Only fewer requests: the trashes left queued are sent one by one.
        match self.db.fold_trashes_into(&uid.to_string()) {
            Ok(folded) => {
                for below in folded.iter().filter_map(|uid| parse_uid(uid)) {
                    self.let_go_of_trashed(&below);
                    // Drive never trashes it by itself, so a restore of the
                    // folder brings it back without naming it. The folder is
                    // hidden until then (`docs/BUGS.md` B488).
                    self.writes.unhide(&below);
                }
            }
            Err(e) => warn!(%uid, error = %e, "folding the trashes in a folder failed"),
        }
        self.wake();
        debug!(%uid, name, "trashed offline; queued");
        Ok(())
    }

    /// Drop every op queued against a node, and the staged bytes they own.
    pub fn discard_queued_ops(&self, uid: &NodeUid) -> DrainResult<()> {
        // Same reason as `queue_trash_authorized`: an upload may be reading
        // the very blobs this is about to unlink.
        self.cancel_upload(uid);
        let blobs = self.db.delete_ops_for_uid(&uid.to_string()).map_err(|e| {
            error!(%uid, error = %e, "dropping queued ops failed");
            e
        })?;
        self.release_dropped_ops(uid, blobs);
        Ok(())
    }

    /// Drop every op queued against a node that just left the namespace while
    /// a handle still has it open, but keep the bytes that handle reads.
    ///
    /// The ops cannot wait for the final close: the node is already trashed, and
    /// a revision the drain sends in the meantime lands on it after the trash —
    /// an editor's save loop then found the name it was renaming onto still
    /// taken (`docs/BUGS.md` B106). The pending entry and its staged blob are
    /// what the open handle reads, so they stay until the final close drops
    /// them.
    pub fn withdraw_queued_ops(&self, uid: &NodeUid) -> DrainResult<()> {
        self.cancel_upload(uid);
        let blobs = self.db.delete_ops_for_uid(&uid.to_string()).map_err(|e| {
            error!(%uid, error = %e, "withdrawing queued ops failed");
            e
        })?;
        self.db.tombstone_withdrawn(uid).map_err(|e| {
            error!(%uid, error = %e, "marking a withdrawn node trashed failed");
            e
        })?;
        // A create that is landing has moved the entry to the uid Drive gave
        // the file, while the tree and the caller still have the stand-in.
        // Asked after the ops are gone: the landing retires its op and moves
        // the entry under one lock, so a row that has the real uid has its
        // entry there by the time this gets the lock (`docs/BUGS.md` B351).
        let landed =
            pdfs_store::db::local_lid(&uid.to_string()).and_then(|lid| self.landed_lid_uid(lid));
        let read_from: Vec<PathBuf> = std::iter::once(uid)
            .chain(landed.as_ref())
            .filter_map(|uid| self.pending_blob(uid))
            .collect();
        let blobs = blobs
            .into_iter()
            .filter(|blob| !read_from.iter().any(|kept| kept == Path::new(blob)))
            .collect();
        self.release_dropped_below(blobs);
        Ok(())
    }

    /// Let go of what the ops just dropped for `uid` held: their pending
    /// entries, any upload still reading their bytes, and the bytes.
    ///
    /// Removing a folder also drops the queued revisions of the files below it
    /// (`docs/BUGS.md` B102), so the entries to forget are found by blob, not
    /// only by `uid`.
    pub fn release_dropped_ops(&self, uid: &NodeUid, blobs: Vec<String>) {
        self.writes.pending.lock().remove(uid);
        self.release_dropped_below(blobs);
    }

    /// [`Drain::release_dropped_ops`] without touching the node's own pending
    /// entry.
    pub fn release_dropped_below(&self, blobs: Vec<String>) {
        let below: Vec<NodeUid> = {
            let mut pending = self.writes.pending.lock();
            let below: Vec<NodeUid> = pending
                .iter()
                .filter(|(_, p)| blobs.iter().any(|b| p.path == Path::new(b)))
                .map(|(k, _)| k.clone())
                .collect();
            for k in &below {
                pending.remove(k);
            }
            below
        };
        for k in &below {
            self.cancel_upload(k);
        }
        for blob in blobs {
            self.cache.discard_staged(Path::new(&blob));
        }
    }
}
