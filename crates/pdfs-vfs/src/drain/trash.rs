//! Draining a trash, and withdrawing a create that was removed before it
//! landed.

use std::path::Path;

use pdfs_core::batch;
use pdfs_core::control::ActivityKind;
use pdfs_drive::{node_size, parse_uid};
use pdfs_store::db::{OP_RENAME, OP_REVISION, OP_TRASH, PendingOp};
use proton_drive_rs::proton_sdk::ids::NodeUid;
use proton_drive_rs::{AvailableNameTarget, NodeKind};
use tracing::{debug, error, info, warn};

use super::{
    DRAIN_BACKOFF_MIN, Drain, DrainHost, MayLandLate, adoptable, holds_name, is_gone,
    is_local_uid_str, now_millis, staged_sha1,
};

type DrainResult<T> = Result<T, Box<dyn std::error::Error>>;

/// How long after a create was sent its node may be missing from Drive's
/// listings while Drive's name check already sees it
/// ([`Drain::withdrawn_create_unlisted`]).
pub const UNLISTED_CREATE_WAIT: std::time::Duration = std::time::Duration::from_secs(60);

impl<H: DrainHost> Drain<'_, H> {
    /// Apply a queued trash to the remote.
    ///
    /// A node that is already gone is a success, not a failure: the outcome
    /// the op asked for holds either way, and retrying forever against a node
    /// the server has forgotten would wedge the queue.
    pub fn drain_trash(&self, op: &PendingOp) -> DrainResult<()> {
        let uid = parse_uid(&op.uid).ok_or("trash op has an unparseable uid")?;
        let name = op.name.clone().unwrap_or_else(|| op.uid.clone());
        // The trash a delete left of a create that was sent, on the wire or
        // before, and failed (`Db::delete_ops_for_uid`). A create that failed
        // may still have made the node and lost only its answer, and the node
        // would keep the deleted file's name and bytes (docs/BUGS.md B151).
        if is_local_uid_str(&op.uid) {
            match self.withdrawn_twin(op)? {
                Some((twin, parent, twin_name)) => {
                    // Before the node is hidden and the request goes out: a
                    // retry trashes this node, rather than look for it again
                    // (docs/BUGS.md B349).
                    self.db.point_trash_at(
                        op.id,
                        &op.uid,
                        &twin.to_string(),
                        &parent.to_string(),
                        &twin_name,
                    )?;
                    self.withdraw_landed(&twin);
                    match self
                        .host
                        .block_on_bounded(self.drive.trash_nodes(std::slice::from_ref(&twin)))
                        .and_then(batch::into_unit)
                    {
                        Ok(()) => {}
                        Err(e) if is_gone(&e) => {}
                        Err(e) => return Err(e.into()),
                    }
                    self.invalidate_trash();
                    info!(%uid, %twin, name, "a withdrawn create had landed unanswered; trashed it");
                }
                None if self.withdrawn_create_unlisted(op)? => {
                    return Err(format!(
                        "the name {name:?} is taken on Drive, but no node under it is listed yet"
                    )
                    .into());
                }
                None => debug!(%uid, name, "withdrawn create never landed; trash op satisfied"),
            }
            self.retire_trash_op(op, &uid)?;
            return Ok(());
        }
        // The file was replaced or deleted while its create landed, and the
        // tree still has it under its stand-in. An open file is not found
        // under this uid until then, so what its handle reads would go below,
        // and with the row goes the way from the stand-in to this uid: the
        // handle read an empty file (`docs/BUGS.md` B351).
        if !self.state.landing_creates.wait_for(&uid) {
            return Err(super::read_back_pending());
        }
        match self
            .host
            .block_on_bounded(self.drive.trash_nodes(std::slice::from_ref(&uid)))
            .and_then(batch::into_unit)
        {
            Ok(()) => {}
            Err(e) if is_gone(&e) => {
                debug!(%uid, name, "node was already gone remotely; trash op satisfied");
            }
            Err(e) => return Err(e.into()),
        }
        self.retire_trash_op(op, &uid)?;
        self.let_go_of_trashed(&uid);
        self.invalidate_trash();
        self.host
            .log_activity(ActivityKind::Trash, &name, "trashed", true);
        info!(%uid, name, "pending trash landed");
        Ok(())
    }

    /// Forget what is kept here for a node whose trash is done.
    pub fn let_go_of_trashed(&self, uid: &NodeUid) {
        // A file trashed while open kept the bytes its handle reads, and a
        // final close while the trash was queued left them to this
        // (`docs/BUGS.md` B186).
        if !self.is_open_anywhere(uid) {
            if let Some(blob) = self.pending_blob(uid) {
                self.release_pending(uid, &blob);
                self.cache.discard_staged(&blob);
            }
            self.cache.evict(uid);
            self.reads.evict(uid);
        }
        if let Err(e) = self.db.clear_own_sealed_rev(&uid.to_string()) {
            debug!(%uid, error = %e, "clearing the sealed-revision record failed");
        }
        if let Err(e) = self.db.clear_sent_uploads(&uid.to_string()) {
            debug!(%uid, error = %e, "clearing the notes of sent uploads failed");
        }
        self.state.placeholders.lock().remove(uid);
    }

    /// Take a node a withdrawn create made on Drive out of every listing.
    ///
    /// Hiding keeps it out of listings from now on, not out of one taken while
    /// Drive listed it and the drain still waited for the answer. A file made
    /// under the name then opened the node being trashed, and every write to
    /// it was refused with EACCES (`docs/BUGS.md` B303).
    pub fn withdraw_landed(&self, uid: &NodeUid) {
        self.writes.hide(uid);
        let gone = self.tree().forget_or_unlink(uid);
        if let Some((parent, name)) = gone {
            self.host.entry_gone(parent, &name);
        }
    }

    /// Remove a trash op that landed, and the blob of a create it withdrew.
    pub fn retire_trash_op(&self, op: &PendingOp, uid: &NodeUid) -> DrainResult<()> {
        // Hidden where it was deleted, but not after a restart. A listing Drive
        // answered before the trash landed still has the node, and finds
        // neither the op nor the row once this returns (`docs/BUGS.md` B397).
        self.writes.hide(uid);
        for blob in self.db.complete_trash_op(op.id, uid)? {
            self.cache.discard_staged(Path::new(&blob));
        }
        Ok(())
    }

    /// The node a create that a trash withdrew made on Drive although its
    /// answer was lost: in the create's folder under its name, or under one
    /// an attempt was sent with before a rename (`docs/BUGS.md` B184). With
    /// the folder and name it was found under.
    pub fn withdrawn_twin(
        &self,
        op: &PendingOp,
    ) -> DrainResult<Option<(NodeUid, NodeUid, String)>> {
        // Only where the create was sent. A rename after that changed the op's
        // own name, and another file made under the new one, empty as a new
        // file is, was taken for this one: it was trashed, and what the create
        // made stayed on Drive (`docs/BUGS.md` B390). A row from before sends
        // were recorded has only its own name.
        let mut targets = self.db.create_targets(op.id)?;
        if targets.is_empty() {
            targets.extend(op.parent_uid.clone().zip(op.name.clone()));
        }
        for (parent, name) in targets {
            if is_local_uid_str(&parent) {
                continue;
            }
            let Some(parent) = parse_uid(&parent) else {
                continue;
            };
            if let Some(twin) = self.withdrawn_twin_in(op, &parent, &name)? {
                return Ok(Some((twin, parent, name)));
            }
        }
        Ok(None)
    }

    /// Whether a withdrawn create may have made a node that Drive does not list
    /// yet. Drive lists a new node a moment after it answers the create, so
    /// a create whose answer was lost, withdrawn soon after, found no twin in
    /// the listing and left the node behind with the deleted file's name and
    /// bytes. Drive's name check sees the node at once: while the name the
    /// create was sent under is taken, and the create went out less than
    /// [`UNLISTED_CREATE_WAIT`] ago, the trash waits for the listing.
    ///
    /// A name held by a listed node this mount knows, such as a file the user
    /// made since, says nothing about the create, and after the wait a taken
    /// name is someone else's: in both cases the trash is satisfied as before.
    ///
    /// Fails with [`MayLandLate`] while the name is free but Drive may still be
    /// at work on the create ([`Drain::may_land_late`]).
    pub fn withdrawn_create_unlisted(&self, op: &PendingOp) -> DrainResult<bool> {
        self.sent_create_unlisted(op, |parent, name| {
            Ok(self.withdrawn_twin_in(op, parent, name)?.is_some())
        })
    }

    /// Whether create `op` may have made a node under a folder and name it was
    /// sent to that Drive does not list yet ([`Drain::withdrawn_create_unlisted`]).
    /// A node listed now that is not one this mount knows counts if `is_twin`
    /// takes it for the create's.
    pub fn sent_create_unlisted(
        &self,
        op: &PendingOp,
        is_twin: impl Fn(&NodeUid, &str) -> DrainResult<bool>,
    ) -> DrainResult<bool> {
        let targets = self.db.create_targets(op.id)?;
        if targets.is_empty() {
            return Ok(false);
        }
        let may_land_late = self.may_land_late(op);
        if !self.sent_lately(op) && !may_land_late {
            return Ok(false);
        }
        for (parent, name) in targets {
            // Where a create goes next, Drive's name check settles which of
            // its attempts made the node.
            let goes_there = op.kind != OP_TRASH
                && (op.parent_uid.as_deref(), op.name.as_deref())
                    == (Some(parent.as_str()), Some(name.as_str()));
            let Some(parent) = parse_uid(&parent) else {
                continue;
            };
            match self.listed_holder(&parent, &name)? {
                // A node this mount knows holds the name, such as a file the
                // user made since: the name check says nothing about ours.
                Some(true) => continue,
                // Listed now, but not when the twin was looked for: the next
                // attempt trashes it. Another device's node that holds the
                // name says the create did not land under it: Drive keeps
                // names unique in a folder, so there is nothing to wait for.
                Some(false) => {
                    if is_twin(&parent, &name)? {
                        return Ok(true);
                    }
                    continue;
                }
                None => {}
            }
            let free = self.host.block_on_bounded(self.drive.get_available_name(
                &parent,
                &name,
                AvailableNameTarget::File,
            ))?;
            if free != name {
                return Ok(true);
            }
            if may_land_late && !goes_there {
                return Err(MayLandLate(name).into());
            }
        }
        Ok(false)
    }

    /// Whether create `op` was first sent less than [`UNLISTED_CREATE_WAIT`]
    /// ago, so that Drive may not show yet what it made.
    pub fn sent_lately(&self, op: &PendingOp) -> bool {
        let since = now_millis().saturating_sub(self.first_sent(op));
        since < UNLISTED_CREATE_WAIT.as_millis() as i64
    }

    /// Whether a live node in `parent` is listed under `name`: `Some(true)`
    /// for one this mount knows, being in its tree or trashed by it,
    /// `Some(false)` for another, `None` for none.
    fn listed_holder(&self, parent: &NodeUid, name: &str) -> DrainResult<Option<bool>> {
        let uids = match self
            .host
            .block_on_bounded(self.drive.enumerate_folder_children_node_uids(parent))
        {
            Ok(uids) => uids,
            Err(e) if is_gone(&e) => return Ok(Some(true)),
            Err(e) => return Err(e.into()),
        };
        let children = self
            .host
            .block_on_bounded(self.drive.enumerate_nodes_light(&uids))?;
        let hidden = self.writes.hidden();
        let tree = self.tree();
        Ok(children
            .into_iter()
            .find(|node| holds_name(node, parent, name))
            .map(|node| hidden.contains(&node.uid) || tree.known_as_other(&node.uid)))
    }

    /// The node in `parent` under `name` a withdrawn create made, if it is one
    /// the create would have adopted had it been retried ([`adoptable`]). A
    /// node with a change of ours queued is one the user is still working on.
    pub fn withdrawn_twin_in(
        &self,
        op: &PendingOp,
        parent: &NodeUid,
        name: &str,
    ) -> DrainResult<Option<NodeUid>> {
        // Which of the two made a node there shows once the other create is
        // answered. Taken for the other's at once, the withdrawn create passed
        // for one that never landed: its node stayed on Drive, and the new
        // file became a conflict copy (`docs/BUGS.md` B421).
        if self.another_create_sent_as(op, parent, name) {
            return Err(super::held_by_queued_change(name));
        }
        let uids = match self
            .host
            .block_on_bounded(self.drive.enumerate_folder_children_node_uids(parent))
        {
            Ok(uids) => uids,
            Err(e) if is_gone(&e) => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        let children = self
            .host
            .block_on_bounded(self.drive.enumerate_nodes_light(&uids))?;
        // As for a create's own twin (`Core::adoptable_twin` in `pdfs-fuse`):
        // a node this mount trashed is not one, nor one the tree knows as
        // another file. A file of the user's renamed to the name the create
        // was sent under was taken for it, and trashed (`docs/BUGS.md` B193).
        let hidden = self.writes.hidden();
        let Some(twin) = children
            .into_iter()
            .find(|node| holds_name(node, parent, name) && !hidden.contains(&node.uid))
        else {
            return Ok(None);
        };
        // Nor is a node another create on the wire was sent to make: a new
        // file under the name, not in the tree until its answer comes. It was
        // taken for the withdrawn create's and trashed (`docs/BUGS.md` B331).
        // Asked before the tree, which has the new file once its create no
        // longer counts as on the wire.
        if self.another_create_sent_as(op, parent, name) {
            return Err(super::held_by_queued_change(name));
        }
        if self.tree().known_as_other(&twin.uid) {
            return Ok(None);
        }
        let queued = twin.uid.to_string();
        for kind in [OP_RENAME, OP_REVISION, OP_TRASH] {
            if self.db.has_pending_op(&queued, kind)? {
                return Ok(None);
            }
        }
        let is_dir = match twin.kind {
            // A folder made by a create that never answered has nothing in
            // it: what was queued inside waited for its uid.
            NodeKind::Folder => {
                let inside = self
                    .host
                    .block_on_bounded(self.drive.enumerate_folder_children_node_uids(&twin.uid))?;
                if !inside.is_empty() {
                    return Ok(None);
                }
                true
            }
            NodeKind::File { .. } => false,
        };
        let twin = match is_dir {
            true => twin,
            false => match self.fetch_node_remote(&twin.uid)? {
                Some(node) => node,
                None => return Ok(None),
            },
        };
        // A blob gone from staging matches nothing, and leaves the node be.
        let current = match op.blob_path.as_deref() {
            Some(blob) if node_size(&twin) > 0 => staged_sha1(Path::new(blob)).ok(),
            _ => None,
        };
        let sent = self.create_sent_digests(op.id, current);
        let ours =
            adoptable(is_dir, &twin, self.first_sent(op), &sent) && self.claim_twin(op, &twin.uid);
        Ok(ours.then_some(twin.uid))
    }

    /// Trash the node a create made after the file was deleted, or replaced by
    /// a rename, while its upload was on the wire (`docs/BUGS.md` B129).
    ///
    /// `Db::finish_create` queued the trash, claimed, in the transaction that
    /// found the create gone. It goes out now rather than behind the queue:
    /// until it lands the node holds its name on Drive, and a file created
    /// there again forks a conflict copy. A failure leaves it queued.
    pub fn trash_withdrawn_create(
        &self,
        op: &PendingOp,
        trash: i64,
        local: &NodeUid,
        real: &NodeUid,
        name: &str,
    ) -> DrainResult<()> {
        self.withdraw_landed(real);
        self.note_self_change(real);
        let trash = PendingOp {
            id: trash,
            kind: OP_TRASH.to_string(),
            uid: real.to_string(),
            parent_uid: None,
            name: Some(name.to_string()),
            blob_path: None,
            meta_json: None,
            created_at: op.created_at,
            attempts: 0,
            last_error: None,
            next_attempt_at: 0,
        };
        info!(%local, %real, name, "a create landed after its file was deleted; trashing it");
        if let Err(e) = self.drain_trash(&trash) {
            warn!(%real, name, error = %e, "trashing a withdrawn create failed; queued");
            if let Err(e) = self.db.record_op_failure(
                trash.id,
                &e.to_string(),
                now_millis() + DRAIN_BACKOFF_MIN.as_millis() as i64,
            ) {
                error!(%real, error = %e, "recording a drain failure failed");
            }
            self.release_claim(&trash);
            self.wake();
        }
        Ok(())
    }
}
