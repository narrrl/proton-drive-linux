//! Draining a rename or a move.

use std::collections::HashSet;

use pdfs_core::control::ActivityKind;
use pdfs_core::timestamp::now_secs;
use pdfs_drive::parse_uid;
use pdfs_store::db::{OP_TRASH, PendingOp, RenameMeta};
use proton_drive_rs::Node;
use proton_drive_rs::proton_sdk::ids::NodeUid;
use tracing::{info, warn};

use super::{
    Drain, DrainHost, NAME_HOLD_ATTEMPTS, TrashedMove, held_by_queued_change, holds_name,
    is_access_refused, is_already_exists, is_gone, is_local_uid_str, now_millis,
};

type DrainResult<T> = Result<T, Box<dyn std::error::Error>>;

impl<H: DrainHost> Drain<'_, H> {
    /// Apply a queued rename/move to the remote.
    ///
    /// The op is the desired end state, so the remote's current state decides
    /// what actually has to be called: either half may already match (the event
    /// sync saw someone else do it, or an earlier attempt got half way through
    /// before failing). That also makes the whole thing idempotent, which a
    /// retrying queue needs.
    pub fn drain_rename(&self, op: &PendingOp) -> DrainResult<()> {
        let uid = parse_uid(&op.uid).ok_or("rename op has an unparseable uid")?;
        let parent_str = op.parent_uid.as_deref().ok_or("rename op has no parent")?;
        if is_local_uid_str(parent_str) {
            return Err(format!("destination {parent_str} has not been created yet").into());
        }
        let parent = parse_uid(parent_str).ok_or("rename op has an unparseable parent")?;
        let name = op.name.clone().ok_or("rename op has no name")?;

        // A trashed node can be restored. Only retire the operation if the node
        // is gone entirely.
        let node = match self.fetch_settled(&uid)? {
            Some(n) if n.trashed => return Err(TrashedMove(n.name).into()),
            Some(n) => n,
            None => {
                warn!(%uid, name, "renamed node is gone remotely; dropping the rename");
                self.db.delete_op(op.id)?;
                return Ok(());
            }
        };
        let meta: Option<RenameMeta> = op
            .meta_json
            .as_deref()
            .map(serde_json::from_str)
            .transpose()?;
        if let Some(meta) = &meta
            && moved_elsewhere(meta, &node, &parent, &name)
        {
            // Someone moved or renamed it while ours was queued. Ours still
            // wins, as the last change does on Drive.
            info!(%uid, from = %node.name, to = %name,
                  "node moved remotely while its rename was queued");
        }
        // Where the node is once this lands: the destination, unless that is
        // gone and the node stays where it was.
        let mut landed_in = parent.clone();
        let landed = if node.parent_uid.as_ref() == Some(&parent) {
            self.drain_rename_in_place(op, &uid, Some(&parent), &node.name, &name)?
        } else {
            // Move and rename land as one request (`move-multiple` takes a
            // target name), so there is no half-applied state between them and
            // no window for the requirements to go stale between two calls —
            // the race B46 queued this op to get away from.
            let target = (node.name != name).then_some(name.as_str());
            // Should the answer be lost, the node may be there, and the folder
            // must not go to the trash before a newer rename took it out.
            self.db
                .note_send_target(op.id, parent_str, &name, now_millis())?;
            let try_move = |target| {
                self.host.move_rename_remote(&uid, &parent, target).map_err(
                    |error| -> Box<dyn std::error::Error> {
                        if (is_gone(&error) || is_access_refused(&error))
                            && let Some(name) = trashed_move_folder(
                                node.parent_uid.iter().chain(std::iter::once(&parent)),
                                |uid| self.fetch_node_remote(uid).ok().flatten(),
                            )
                        {
                            return TrashedMove(name).into();
                        }
                        error.into()
                    },
                )
            };
            match try_move(target) {
                Ok(()) => name.clone(),
                // The destination holds that name already. Landing under a
                // *different* name is the non-destructive resolution: it neither
                // clobbers their file nor drops ours, and it is visible.
                Err(e) if is_already_exists(e.as_ref()) => {
                    if let Some(from) = &node.parent_uid
                        && self.step_aside(op, &uid, (from, &node.name), (&parent, &name))?
                    {
                        return Err(held_by_queued_change(&name));
                    }
                    if self.free_name(op, &parent, &name)?
                        || self.name_is_held(op, Some(&parent), &name)?
                    {
                        return Err(held_by_queued_change(&name));
                    }
                    // What held it may have let go since Drive answered
                    // (docs/BUGS.md B144).
                    match try_move(target) {
                        Ok(()) => name.clone(),
                        Err(e) if is_already_exists(e.as_ref()) => {
                            let alt = self.host.conflict_name(&name, now_secs());
                            warn!(%uid, name, alt, "destination already holds that name; using a conflict name");
                            try_move(Some(&alt))?;
                            self.adopt_drained_name(&uid, &alt);
                            self.host.log_activity(
                                ActivityKind::Rename,
                                &name,
                                format!("destination already had that name; moved as {alt}"),
                                false,
                            );
                            alt
                        }
                        Err(e) => return Err(e),
                    }
                }
                // The destination folder is gone. Leaving the node in its current
                // parent is the honest outcome: it is not where the user asked for
                // it, but it exists and it is where it has always been. The name
                // the user chose still applies there. Retrying the move could
                // only fail again — the folder is not coming back — and would
                // wedge the queue.
                Err(e) if is_gone(e.as_ref()) => {
                    warn!(%uid, name, %parent, "move destination is gone; leaving the node where it is");
                    if let Some(stayed) = &node.parent_uid {
                        landed_in = stayed.clone();
                    }
                    let landed = match self.drain_rename_in_place(
                        op,
                        &uid,
                        node.parent_uid.as_ref(),
                        &node.name,
                        &name,
                    ) {
                        Ok(landed) => landed,
                        // The node went with it; nothing is left to rename.
                        Err(e) if is_gone(e.as_ref()) => node.name.clone(),
                        Err(e) => return Err(e),
                    };
                    self.host.log_activity(
                        ActivityKind::Rename,
                        &landed,
                        "destination folder no longer exists; the file was left in place"
                            .to_string(),
                        false,
                    );
                    landed
                }
                Err(e) => return Err(e),
            }
        };
        // The names the node had, or may have had from a rename that was not
        // answered.
        let mut names: Vec<String> = (self.db.create_targets(op.id)?.into_iter())
            .map(|(_, name)| name)
            .collect();
        names.extend(meta.and_then(|m| m.original_name));
        self.db
            .finish_rename(op.id, &landed_in.to_string(), &landed)?;
        // An op that wanted a name this node let go of waits no longer.
        names.retain(|name| *name != landed);
        for name in &names {
            self.db.wake_ops_waiting_for(name)?;
        }
        if !names.is_empty() {
            self.wake();
        }
        info!(%uid, name = %landed, "pending rename landed");
        Ok(())
    }

    /// Rename `uid` without moving it, from `current` to `name`, and return the
    /// name it landed under. Someone may have taken the name while we were
    /// offline; the node then lands under a conflict name instead.
    pub fn drain_rename_in_place(
        &self,
        op: &PendingOp,
        uid: &NodeUid,
        parent: Option<&NodeUid>,
        current: &str,
        name: &str,
    ) -> DrainResult<String> {
        if current == name {
            return Ok(current.to_string());
        }
        // Should the answer be lost, the node may have the name, also once a
        // newer rename takes it further (`docs/BUGS.md` B440).
        if let Some(parent) = parent {
            self.db
                .note_send_target(op.id, &parent.to_string(), name, now_millis())?;
        }
        match self.host.rename_remote(uid, name) {
            Ok(()) => Ok(name.to_string()),
            Err(e) if is_already_exists(&e) => {
                if let Some(parent) = parent
                    && (self.step_aside(op, uid, (parent, current), (parent, name))?
                        || self.free_name(op, parent, name)?)
                {
                    return Err(held_by_queued_change(name));
                }
                if self.name_is_held(op, parent, name)? {
                    return Err(held_by_queued_change(name));
                }
                // What held it may have let go since Drive answered
                // (docs/BUGS.md B144).
                match self.host.rename_remote(uid, name) {
                    Ok(()) => return Ok(name.to_string()),
                    Err(e) if is_already_exists(&e) => {}
                    Err(e) => return Err(e.into()),
                }
                let alt = self.host.conflict_name(name, now_secs());
                warn!(%uid, name, alt, "rename target name is taken; using a conflict name");
                self.host.rename_remote(uid, &alt)?;
                self.adopt_drained_name(uid, &alt);
                self.host.log_activity(
                    ActivityKind::Rename,
                    name,
                    format!("name was taken remotely; renamed to {alt}"),
                    false,
                );
                Ok(alt)
            }
            Err(e) => Err(e.into()),
        }
    }

    /// Move the node `uid` of rename `op` out of the way, when it holds up the
    /// very change that is to free the name `op` wants. Returns whether it did,
    /// and `op` then waits for the name as before.
    ///
    /// Two files that swap names each hold the name the other wants, and a
    /// file moved out of a folder and given its name holds up the folder's
    /// trash. Waiting does not help either, and a conflict name used to end
    /// it, or nothing did (`docs/BUGS.md` B404).
    fn step_aside(
        &self,
        op: &PendingOp,
        uid: &NodeUid,
        (from, current): (&NodeUid, &str),
        (parent, name): (&NodeUid, &str),
    ) -> DrainResult<bool> {
        if op.attempts < NAME_HOLD_ATTEMPTS {
            return Ok(false);
        }
        let swaps = self.db.has_pending_move_from(name, op.id)?
            && self.db.has_op_wanting(current, op.id)?;
        let leaves_its_folder = from != parent
            && self
                .db
                .has_pending_trash_named(name, Some(&parent.to_string()))?
            && self.db.has_pending_op(&from.to_string(), OP_TRASH)?;
        if !swaps && !leaves_its_folder {
            return Ok(false);
        }
        let aside = self.host.conflict_name(name, now_secs());
        match from == parent {
            true => self.host.rename_remote(uid, &aside)?,
            false => self.host.move_rename_remote(uid, parent, Some(&aside))?,
        }
        info!(%uid, from = current, aside, to = name, "moved a node aside; its name is wanted first");
        self.db
            .note_stepped_aside(op.id, &parent.to_string(), &aside)?;
        self.db.wake_ops_waiting_for(current)?;
        self.wake();
        Ok(true)
    }

    /// Move the node that has `name` in `parent` on Drive out of the way of
    /// `op`, if its queued rename waits for a folder that is not made yet.
    /// Returns whether it did.
    ///
    /// That folder may be waiting for `op`: a folder moved into a new one that
    /// has its old name held up the new one, which ended with a conflict name
    /// (`docs/BUGS.md` B412).
    pub fn free_name(&self, op: &PendingOp, parent: &NodeUid, name: &str) -> DrainResult<bool> {
        if op.attempts < NAME_HOLD_ATTEMPTS {
            return Ok(false);
        }
        for (id, uid) in self.db.moves_from_waiting_for_folder(name)? {
            let Some(uid) = parse_uid(&uid).filter(|_| id != op.id) else {
                continue;
            };
            let holds = self
                .fetch_node_remote(&uid)?
                .is_some_and(|node| holds_name(&node, parent, name));
            if !holds {
                continue;
            }
            let aside = self.host.conflict_name(name, now_secs());
            self.host.rename_remote(&uid, &aside)?;
            info!(%uid, from = name, aside, "moved a node aside; the folder it goes to is waited for");
            self.db
                .note_stepped_aside(id, &parent.to_string(), &aside)?;
            return Ok(true);
        }
        Ok(false)
    }

    /// Record the name the remote actually gave a node, after a conflict forced
    /// it away from the one the user asked for. Best effort: the event sync
    /// would correct the tree anyway, but not before the user has looked at it.
    pub fn adopt_drained_name(&self, uid: &NodeUid, name: &str) {
        self.with_tree(|st| {
            let Some(&ino) = st.by_uid.get(uid) else {
                return;
            };
            let Some(entry) = st.entries.get_mut(&ino) else {
                return;
            };
            pdfs_drive::rename_node_to(&mut entry.node, name);
            let node = entry.node.clone();
            if let Err(e) = self.db.upsert_node(&node) {
                warn!(%uid, error = %e, "db upsert_node failed after a conflict rename");
            }
        });
    }
}

/// Whether Drive has `node` neither where its queued rename found it nor where
/// the rename takes it (`parent`, `name`), so someone else moved or renamed it
/// in between. Unknown on a row without the original name.
pub fn moved_elsewhere(meta: &RenameMeta, node: &Node, parent: &NodeUid, name: &str) -> bool {
    let Some(original_name) = meta.original_name.as_deref() else {
        return false;
    };
    let at = |parent: &str, name: &str| {
        node.parent_uid.as_ref().map(ToString::to_string).as_deref() == Some(parent)
            && node.name == name
    };
    !at(&meta.original_parent_uid, original_name) && !at(&parent.to_string(), name)
}

/// A child can have a normal metadata record even when an ancestor is trashed.
/// Check both live parent chains before interpreting a refused move as an
/// access problem. Shared ancestors only need to be fetched once.
pub fn trashed_move_folder<'a>(
    parents: impl IntoIterator<Item = &'a NodeUid>,
    mut fetch: impl FnMut(&NodeUid) -> Option<Node>,
) -> Option<String> {
    let mut seen = HashSet::new();
    for parent in parents {
        let mut next = Some(parent.clone());
        while let Some(uid) = next.take()
            && seen.insert(uid.clone())
            && let Some(node) = fetch(&uid)
        {
            if node.trashed {
                return Some(node.name);
            }
            next = node.parent_uid;
        }
    }
    None
}
