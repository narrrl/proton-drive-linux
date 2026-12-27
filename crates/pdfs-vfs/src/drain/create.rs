//! Draining a create or a mkdir: sending it, adopting a twin an unanswered
//! attempt left on Drive, and swapping the placeholder for the real node.

use std::fs::File;
use std::path::{Path, PathBuf};

use crate::drain::revision::placeholder_record;
use pdfs_core::control::{ActivityKind, TransferDirection};
use pdfs_core::timestamp::now_secs;
use pdfs_core::transfers::CountingReader;
use pdfs_drive::{SealedUpload, media_type_for, node_revision_id, node_size, parse_uid};
use pdfs_store::cache::{Baseline, StagedWrite};
use pdfs_store::db::{
    CreateLanding, CreateRetired, OP_MKDIR, OP_RENAME, OP_REVISION, OP_TRASH, PendingOp,
};
use proton_drive_rs::proton_sdk::ids::NodeUid;
use proton_drive_rs::{Node, NodeKind};
use tracing::{debug, info, warn};

use super::{
    Drain, DrainHost, EarlierTwin, LandingUpload, NAME_HOLD_ATTEMPTS, adoptable,
    held_by_queued_change, holds_bytes, holds_name, is_already_exists, is_gone, is_local_uid_str,
    is_unanswered, keeps_landed_upload, name_holder, now_millis, placed_in, staged_sha1,
};
use crate::open::PendingRevision;

/// How long after a node was made Drive may answer that it has no such node.
const UNLISTED_NODE_WAIT: std::time::Duration = std::time::Duration::from_secs(20);

type DrainResult<T> = Result<T, Box<dyn std::error::Error>>;

/// The node a create made on Drive, or found there from an earlier attempt.
pub struct CreatedNode {
    uid: NodeUid,
    /// The revision the upload sealed. `None` for a folder, and for a node
    /// found by its name.
    revision: Option<String>,
}

impl CreatedNode {
    fn known_by_uid(uid: NodeUid) -> Self {
        Self {
            uid,
            revision: None,
        }
    }
}

impl From<SealedUpload> for CreatedNode {
    fn from(sealed: SealedUpload) -> Self {
        Self {
            uid: sealed.node_uid,
            revision: Some(sealed.revision_id),
        }
    }
}

impl<H: DrainHost> Drain<'_, H> {
    /// Finish adopting the node `op` is for, if its create landed but could
    /// not be read back.
    ///
    /// Until it is, the tree has the node as it was made locally, and a write
    /// queued over it is based on that rather than on what Drive holds. Sent
    /// so, the write found our own create's revision in its way and landed as
    /// a conflict copy (`docs/BUGS.md` B143).
    ///
    /// Returns whether it adopted the node, which can rebase `op` itself onto
    /// what Drive holds (`rebaseline_pending`): the caller reads it again.
    pub fn finish_adoption(&self, op: &PendingOp) -> DrainResult<bool> {
        let Some(real) = parse_uid(&op.uid) else {
            return Ok(false);
        };
        let local = match self.state.unadopted.lock().get(&real).cloned() {
            Some(local) => local,
            // The map does not outlive a restart, which also forgets the
            // stand-in: the row is under the real uid by then. A file as it was
            // made here has no revision of Drive's (`docs/BUGS.md` B182).
            None if op.kind == OP_REVISION && self.never_read_back(&real) => real.clone(),
            None => return Ok(false),
        };
        // A node gone since is the op's to deal with.
        let adopted = self.fetch_node_remote(&real)?.is_some();
        if adopted {
            self.adopt_real_uid(&local, &real, |_| {})?;
        }
        self.state.unadopted.lock().remove(&real);
        debug!(%local, %real, "adopted a landed create");
        Ok(adopted)
    }

    /// Whether the tree has the file `real` as it was made here: its create
    /// landed, but Drive's answer was never read back.
    pub fn never_read_back(&self, real: &NodeUid) -> bool {
        let st = self.tree();
        st.by_uid
            .get(real)
            .and_then(|ino| st.entries.get(ino))
            .is_some_and(|entry| !entry.node.is_folder() && node_revision_id(&entry.node).is_none())
    }

    /// Make a node that so far exists only on this machine real, and adopt the
    /// uid the server gives it.
    pub fn drain_local_node(&self, op: &PendingOp) -> DrainResult<()> {
        // Drive holds the name the create is sent with once it lands, whatever
        // became of the file meanwhile, until the rename or trash queued
        // behind it frees it (`Drain::name_is_held`).
        if let (Some(parent_str), Some(name)) = (op.parent_uid.as_deref(), op.name.as_deref())
            && let Some(parent) = parse_uid(parent_str)
        {
            // What an earlier attempt made is taken over at once, under the name
            // it has: the wanted name is for the rename behind it to wait for.
            // Waiting here for it held up in turn whoever wants the name the
            // node has, and that one gave up first (docs/BUGS.md B410).
            if let Some(twin) = self.earlier_twin(op, parent_str, name)? {
                let place = (twin.parent.clone(), twin.name.clone());
                self.state.creating.lock().insert(op.id, place);
                let adopted = self.create_local_node(op, Some(twin));
                self.state.creating.lock().remove(&op.id);
                return adopted;
            }
            // Another create sent with the name and renamed since may have left
            // its node under it, which its retry adopts and renames away. Sent
            // first, this create took that node for someone else's and landed
            // as a conflict copy. Waiting only after that refusal was not
            // enough: while it was on the wire, the retry left the node to it
            // and made a second file (docs/BUGS.md B332).
            if op.attempts < NAME_HOLD_ATTEMPTS
                && self.db.has_create_sent_as(parent_str, name, op.id)?
            {
                return Err(held_by_queued_change(name));
            }
            // Before it counts as on the wire: the trash this waits for looks
            // for the withdrawn create's node, and leaves one alone that a
            // create on the wire may be making (docs/BUGS.md B421).
            if self.db.has_withdrawn_create(parent_str, name)? {
                return Err(held_by_queued_change(name));
            }
            self.state
                .creating
                .lock()
                .insert(op.id, (parent, name.to_string()));
        }
        let created = self.create_local_node(op, None);
        self.state.creating.lock().remove(&op.id);
        created
    }

    /// Make the node of create `op`, or take over `earlier`, the one an earlier
    /// attempt made.
    fn create_local_node(&self, op: &PendingOp, earlier: Option<EarlierTwin>) -> DrainResult<()> {
        let local = parse_uid(&op.uid).ok_or("pending op has an unparseable uid")?;
        let parent_str = op.parent_uid.as_deref().ok_or("create op has no parent")?;
        // `run_pending_drain` will not offer an op whose parent is still a
        // placeholder, so reaching here with one is a bug, not a wait.
        if is_local_uid_str(parent_str) {
            return Err(format!("parent {parent_str} has not been created yet").into());
        }
        let parent = parse_uid(parent_str).ok_or("create op has an unparseable parent")?;
        let wanted = op.name.clone().ok_or("create op has no name")?;

        // Someone else may have taken the name while this sat in the queue —
        // reachable only because the op waited, which is the whole point of the
        // queue. Never overwrite theirs and never drop ours: land under a
        // conflict name, exactly as the sync engine does.
        //
        // Two things can hold the name that are not someone else's file. The
        // node a create made before the network dropped its answer is ours: the
        // create was queued because nobody heard back, so adopt it. And a node
        // whose trash is still queued is about to let go of it.
        let mut name = wanted.clone();
        let mut home = parent.clone();
        let mut sent = (parent_str.to_string(), wanted.clone());
        let mut blob_landed = true;
        // An earlier attempt, sent before the file was renamed or moved, may
        // have made it and lost the answer. That node is ours where it was
        // sent, and the rename follows it (`docs/BUGS.md` B184).
        let mut real = match earlier {
            Some(EarlierTwin {
                parent: was_in,
                name: was_named,
                twin,
                holds_blob,
            }) => {
                info!(%local, %twin, was_named, wanted, "an earlier attempt landed unanswered under another name; adopting it");
                sent = (was_in.to_string(), was_named.clone());
                home = was_in;
                name = was_named;
                blob_landed = holds_blob;
                Ok(CreatedNode::known_by_uid(twin))
            }
            // Drive lists a new node a moment after it answers the create. A
            // retry soon after a lost answer found no node in the listing and
            // made a second file under the new name, or, under the same name,
            // took its own node for someone else's and landed as a conflict
            // copy. Drive's name check sees the node at once, so the retry
            // waits for the listing, as the trash of a withdrawn create does
            // (docs/BUGS.md B315, B333).
            None if self.sent_create_unlisted(op, |was_in, was_named| {
                Ok(
                    (was_in.to_string().as_str(), was_named) != (parent_str, wanted.as_str())
                        && self.adoptable_twin(op, was_in, was_named)?.is_some(),
                )
            })? =>
            {
                return Err(format!(
                    "{wanted:?} may have landed under a name that is taken on Drive, but no node \
                     under it is listed yet"
                )
                .into());
            }
            None => self.create_drained_node(op, &parent, &name),
        };
        let taken = real
            .as_ref()
            .err()
            .filter(|e| is_already_exists(e.as_ref()));
        // Drive says which node has the name. A listing can still show the one
        // that had it before (docs/BUGS.md B423).
        let ours = match taken.map(|e| name_holder(e.as_ref(), &parent)) {
            Some(Some(holder)) => self.adoptable_holder(op, &parent, &wanted, &holder)?,
            Some(None) => self.adoptable_twin(op, &parent, &wanted)?,
            None => None,
        };
        if let Some((twin, holds_blob)) = ours {
            info!(%local, %twin, wanted, "the name is held by our own unanswered create; adopting it");
            real = Ok(CreatedNode::known_by_uid(twin));
            blob_landed = holds_blob;
        }
        if real.as_ref().is_err_and(|e| is_already_exists(e.as_ref()))
            && (self.free_name(op, &parent, &wanted)?
                || self.name_is_held(op, Some(&parent), &wanted)?)
        {
            return Err(held_by_queued_change(&wanted));
        }
        // What held it may have let go since Drive answered (docs/BUGS.md
        // B144).
        if real.as_ref().is_err_and(|e| is_already_exists(e.as_ref())) {
            real = self.create_drained_node(op, &parent, &wanted);
        }
        if real.as_ref().is_err_and(|e| is_already_exists(e.as_ref())) {
            name = self.host.conflict_name(&wanted, now_secs());
            warn!(%local, wanted, name, "name is taken remotely; creating under a conflict name");
            real = self.create_drained_node(op, &parent, &name);
            if real.is_ok() {
                self.host.log_activity(
                    ActivityKind::Upload,
                    &wanted,
                    format!("name was taken remotely; created as {name}"),
                    false,
                );
            }
        }
        // The folder this node was created in may have been trashed remotely
        // while the op waited, in which case nothing will ever make the op
        // succeed as written and retrying it forever wedges the queue behind a
        // file that has bytes to save. Re-home it to the root: not where the
        // user put it, but it exists, it is visible, and the bytes are intact.
        //
        // Not for a create a delete withdrew while it was on the wire: the
        // folder is most often gone because the user removed it, with this
        // file, and the file would come back in the root (`docs/BUGS.md` B168).
        if let Some(root) = self.host.root_uid()
            && real.is_err()
            && !self.db.has_pending_op(&op.uid, OP_TRASH)?
            && self.parent_is_gone(&parent)
        {
            warn!(%local, name, "parent folder is gone remotely; creating in the root instead");
            real = self.create_drained_node(op, &root, &name);
            if real.as_ref().is_err_and(|e| is_already_exists(e.as_ref())) {
                name = self.host.conflict_name(&wanted, now_secs());
                real = self.create_drained_node(op, &root, &name);
            }
            home = root;
            if real.is_ok() {
                self.host.log_activity(
                    ActivityKind::Upload,
                    &wanted,
                    format!("its folder was trashed remotely; created in the root as {name}"),
                    false,
                );
            }
        }
        let CreatedNode {
            uid: real,
            revision,
        } = real?;
        // Retiring the op makes the ops behind it due: a child created in a new
        // folder, a rename made while the create was on the wire. Drive answers
        // a create before it lists the node, and those ops sent before then
        // found no folder or dropped the rename as gone. Best effort:
        // `adopt_real_uid` reads it back again and reports the failure.
        let listed = self.host.read_back(&real);
        // An adopted node is of the revision Drive lists as long as that holds
        // what this op sent.
        let revision = match (revision, listed) {
            (None, Ok(node)) if blob_landed && self.holds_what_was_sent(op, &node)? => {
                node_revision_id(&node)
            }
            (revision, _) => revision,
        };

        // Retire the op before touching anything else: if we crash here the node
        // exists remotely and the local placeholder is reconciled by the event
        // sync, whereas a surviving op would create the file a second time.
        // An adopted node made empty has not had a blob this op carries
        // uploaded: it goes on as a revision of the node instead.
        let uploaded = blob_landed.then_some(op.blob_path.as_deref()).flatten();
        let landing = CreateLanding {
            local: &local.to_string(),
            real: &real.to_string(),
            sent: (&sent.0, &sent.1),
            landed: (&home.to_string(), &name),
            revision: revision.as_deref(),
        };
        // Counted from the op's retirement until the bytes are cached and the
        // tree has the real uid, as an upload is. Uncounted, the queue read
        // empty while that still ran: a delete in between took an open file
        // for closed and dropped what its handle reads, and a script that
        // waited for an empty queue read the file before it was cached
        // (`docs/BUGS.md` B257).
        let _landing = LandingUpload::begin(&self.state.landing_uploads);
        let newer = match self.retire_create(op, uploaded, &landing, &local, &real)? {
            CreateRetired::Withdrawn { trash } => {
                return self.trash_withdrawn_create(op, trash, &local, &real, &name);
            }
            retired => matches!(retired, CreateRetired::Newer { .. }),
        };
        // The uploaded blob is the new file's content, so it becomes the cached
        // content, as for a revision. A partial write fills its gaps from it;
        // without it the next write open was refused (`docs/BUGS.md` B123).
        let landed: Option<StagedWrite> = uploaded
            .filter(|_| !newer)
            .and(op.meta_json.as_deref())
            .and_then(|json| serde_json::from_str(json).ok());
        // The op is gone, so the create has landed whatever the read-back
        // says. One that fails is finished before anything else is sent for
        // the node (`docs/BUGS.md` B143).
        if let Err(e) = self.adopt_real_uid(&local, &real, |node| {
            self.cache_landed(op, &real, node, landed.as_ref());
        }) {
            warn!(%local, %real, error = %e, "reading back a landed create failed; adopting it later");
            self.state
                .unadopted
                .lock()
                .insert(real.clone(), local.clone());
            if let Some(revision) = revision
                && let Err(e) = self.adopt_as_sent(&local, &real, op, revision, landed.as_ref())
            {
                warn!(%real, error = %e, "keeping what a landed create sent failed");
            }
        }
        // The feed will report this create back to us; the tree already has it
        // under its real uid, so that event is ours to ignore (`WriteState::note_echo`).
        self.note_self_change(&real);
        // The uploaded blob is done with either way: a write that replaced it
        // while it was on the wire already discarded it when it attached.
        if let Some(blob) = uploaded {
            self.cache.discard_staged(Path::new(blob));
        }
        if newer {
            info!(%local, %real, name, "a write landed during the create; queued it as a revision");
            self.wake();
        }
        self.host
            .log_activity(ActivityKind::Upload, &name, "created", true);
        info!(%local, %real, name, kind = %op.kind, "pending create landed");
        Ok(())
    }

    /// Whether `node` holds the bytes create `op` has staged.
    fn holds_what_was_sent(&self, op: &PendingOp, node: &Node) -> DrainResult<bool> {
        Ok(match op.blob_path.as_deref() {
            Some(blob) => holds_bytes(node, &staged_sha1(Path::new(blob))?),
            None => node.is_file() && node_size(node) == 0,
        })
    }

    /// Whether a create other than `op` is on the wire under `name`, in any
    /// folder.
    pub fn creating_named(&self, op: &PendingOp, name: &str) -> bool {
        self.state
            .creating
            .lock()
            .iter()
            .any(|(id, (_, n))| *id != op.id && n == name)
    }

    /// The node an earlier attempt at create `op` made under a parent or name
    /// the op has been moved from since ([`Drain::adoptable_twin`]).
    pub fn earlier_twin(
        &self,
        op: &PendingOp,
        parent: &str,
        name: &str,
    ) -> DrainResult<Option<EarlierTwin>> {
        for (was_in, was_named) in self.db.create_targets(op.id)? {
            if (was_in.as_str(), was_named.as_str()) == (parent, name) {
                continue;
            }
            let Some(was_in) = parse_uid(&was_in) else {
                continue;
            };
            // Which of the two made a node there shows once that one is
            // answered. Taken for neither, it stayed as a second copy (B410).
            if self.another_create_sent_as(op, &was_in, &was_named) {
                return Err(held_by_queued_change(&was_named));
            }
            match self.adoptable_twin(op, &was_in, &was_named) {
                Ok(Some((twin, holds_blob))) => {
                    return Ok(Some(EarlierTwin {
                        parent: was_in,
                        name: was_named,
                        twin,
                        holds_blob,
                    }));
                }
                Ok(None) => {}
                Err(e) if is_gone(e.as_ref()) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(None)
    }

    /// The node already holding `name` under `parent`, if it is the one an
    /// earlier attempt at this op made before its answer was lost, and whether
    /// it holds the op's blob already.
    ///
    /// A create that timed out may still have landed; the op was queued because
    /// the caller never heard back. Without this, its replay forked a
    /// `(sync-conflict)` copy of a file nobody else had touched.
    pub fn adoptable_twin(
        &self,
        op: &PendingOp,
        parent: &NodeUid,
        name: &str,
    ) -> DrainResult<Option<(NodeUid, bool)>> {
        // A second file queued under the same name, after the first was
        // renamed away, finds the first one's node fresh and empty while its
        // create is on the wire. Taking it put both files on one node, and the
        // first one's rename took the second one's bytes along
        // (docs/BUGS.md B147).
        if self.another_create_sent_as(op, parent, name) {
            return Ok(None);
        }
        let uids = self
            .host
            .block_on_bounded(self.drive.enumerate_folder_children_node_uids(parent))?;
        let children = self
            .host
            .block_on_bounded(self.drive.enumerate_nodes_light(&uids))?;
        // A node this mount trashed is not one an unanswered create made, even
        // while its trash is on the wire or a listing still shows it. Taking a
        // folder removed and made again put the new one's contents into the
        // old one, and its trash took them along (docs/BUGS.md B162).
        let hidden = self.writes.hidden();
        let Some(twin) = children
            .into_iter()
            .find(|node| holds_name(node, parent, name) && !hidden.contains(&node.uid))
        else {
            return Ok(None);
        };
        // The tree may know it as another file: the same race after the first
        // create landed. Without the adoption, an unanswered twin forks a
        // conflict copy, which loses nothing.
        if self.tree().known_as_other(&twin.uid) {
            return Ok(None);
        }
        // The light listing carries no file size or digest.
        let twin = match twin.kind {
            NodeKind::Folder => twin,
            NodeKind::File { .. } => match self.fetch_node_remote(&twin.uid)? {
                Some(node) => node,
                None => return Ok(None),
            },
        };
        self.adopt_if_ours(op, twin)
    }

    /// [`Drain::adoptable_twin`] for `holder`, the node Drive named as the one
    /// that has `name` when it refused the create.
    fn adoptable_holder(
        &self,
        op: &PendingOp,
        parent: &NodeUid,
        name: &str,
        holder: &NodeUid,
    ) -> DrainResult<Option<(NodeUid, bool)>> {
        if self.another_create_sent_as(op, parent, name)
            || self.writes.is_hidden(holder)
            || self.tree().known_as_other(holder)
        {
            return Ok(None);
        }
        match self.fetch_node_remote(holder)? {
            Some(node) if holds_name(&node, parent, name) => self.adopt_if_ours(op, node),
            Some(_) => Ok(None),
            // Made so lately that Drive cannot show it yet. The next attempt
            // sees whose it is.
            None if self.sent_lately(op) => {
                Err(format!("{name:?} is taken on Drive by a node that cannot be read yet").into())
            }
            None => Ok(None),
        }
    }

    /// Take `twin`, which has the name create `op` wants, if an earlier attempt
    /// at `op` made it, and say whether it holds the op's blob already.
    fn adopt_if_ours(&self, op: &PendingOp, twin: Node) -> DrainResult<Option<(NodeUid, bool)>> {
        // A create uploads its bytes in the same call, so the node a lost
        // answer leaves holds them (docs/BUGS.md B127): the ones the op holds
        // now, or ones a write has replaced since (B156), which still go up.
        let current = match op.blob_path.as_deref() {
            Some(blob) if node_size(&twin) > 0 => Some(staged_sha1(Path::new(blob))?),
            _ => None,
        };
        let holds_blob = current
            .as_deref()
            .is_some_and(|sha| holds_bytes(&twin, sha));
        let sent = self.create_sent_digests(op.id, current);
        let ours = adoptable(op.kind == OP_MKDIR, &twin, self.first_sent(op), &sent)
            && self.claim_twin(op, &twin.uid);
        Ok(ours.then_some((twin.uid, holds_blob)))
    }

    /// Make one queued `create`/`mkdir` real under a given name, and hand back
    /// the API's own error so the caller can tell a name clash from a failure.
    ///
    /// Split out because the conflict path has to run it twice: the second time
    /// under a different name.
    pub fn create_drained_node(
        &self,
        op: &PendingOp,
        parent: &NodeUid,
        name: &str,
    ) -> DrainResult<CreatedNode> {
        let before = !self.db.create_targets(op.id)?.is_empty();
        self.state.unanswered.sending(op.id, before);
        self.db
            .note_send_target(op.id, &parent.to_string(), name, now_millis())?;
        let made = match op.kind == OP_MKDIR {
            true => self
                .host
                .block_on_bounded(self.drive.create_folder(parent, name, Some(now_secs())))
                .map(CreatedNode::known_by_uid)
                .map_err(Into::into),
            false => self.upload_created_file(op, parent, name).map(Into::into),
        };
        if made.as_ref().is_err_and(|e| is_unanswered(e.as_ref())) {
            self.state.unanswered.note(op.id);
        }
        made
    }

    /// Upload the bytes a queued create accumulated, if any. A file that was
    /// created but never written (`touch`) has no blob and uploads as empty.
    pub fn upload_created_file(
        &self,
        op: &PendingOp,
        parent: &NodeUid,
        name: &str,
    ) -> DrainResult<SealedUpload> {
        let Some(blob) = op.blob_path.as_deref() else {
            return Ok(self.host.block_on_bounded(self.drive.upload_file_from(
                parent,
                name,
                media_type_for(name),
                std::io::empty(),
                0,
                Vec::new(),
                self.time_set_on_empty(op),
                false,
            ))?);
        };
        let meta: StagedWrite = serde_json::from_str(op.meta_json.as_deref().unwrap_or(""))?;
        // An incomplete blob would be authored bytes over zeros, and there is no
        // base to repair it from — the file has never existed remotely. Refusing
        // to queue that is `queue_revision`'s job, so reaching here means the blob
        // is whole.
        if !meta.complete {
            return Err("queued create holds an incomplete blob".into());
        }
        // The call may make the file and lose its answer, and the op may hold
        // a newer blob by the time it is retried (`Drain::adoptable_twin`).
        let sha = staged_sha1(Path::new(blob))?;
        self.db.note_create_sent(op.id, &sha)?;
        let thumbnails = self.host.thumbnails(Path::new(blob), name);
        let guard = self
            .transfers
            .begin(name, op.uid.clone(), TransferDirection::Upload, meta.len);
        let reader = CountingReader::new(File::open(blob)?, &guard);
        let mtime = parse_uid(&op.uid).and_then(|uid| self.time_set(&uid, Path::new(blob), &meta));
        let sealed = self.host.block_on_within(
            self.host.upload_limit(meta.len),
            self.drive.upload_file_from(
                parent,
                name,
                media_type_for(name),
                reader,
                meta.len as i64,
                thumbnails,
                mtime,
                false,
            ),
        )?;
        Ok(sealed)
    }

    /// The modification time to send with `blob`, queued for `uid` with `meta`.
    ///
    /// Asked just before the bytes go out: a program that copies a file often
    /// sets its time after closing it, and by then the drain may have picked up
    /// the op.
    pub fn time_set(&self, uid: &NodeUid, blob: &Path, meta: &StagedWrite) -> Option<i64> {
        match self.writes.queued(uid) {
            Some(queued) if queued.path == blob => queued.meta.mtime,
            _ => meta.mtime,
        }
    }

    /// The modification time set on a new file nothing was written to. It has
    /// no sidecar, so its row says.
    fn time_set_on_empty(&self, op: &PendingOp) -> Option<i64> {
        let row = self.db.node_by_uid(&op.uid).ok().flatten()?;
        crate::nodes::node_claimed_secs(&row)
    }

    /// Retire a landed create's op and move its queued state to the real uid,
    /// unless the create was withdrawn while it was on the wire.
    ///
    /// Runs under the `pending` lock, which `Core::enqueue_staged_write` also
    /// holds from attaching a blob to a create until it records the pending
    /// entry. So a write either attached before this ran and is carried over,
    /// or finds the create gone and queues against the real uid itself. The
    /// open write handles are repointed right after, for the same reason:
    /// a handle released later must not queue against the placeholder.
    pub fn retire_create(
        &self,
        op: &PendingOp,
        uploaded: Option<&str>,
        landing: &CreateLanding<'_>,
        local: &NodeUid,
        real: &NodeUid,
    ) -> DrainResult<CreateRetired> {
        // From before the row has the real uid until the tree does, so a trash
        // queued under it in between finds the mark (`docs/BUGS.md` B351).
        let _landing = self.state.landing_creates.begin(real);
        let retired = {
            let mut pending = self.writes.pending.lock();
            let retired = self.db.finish_create(op.id, uploaded, landing, |json| {
                let mut meta: StagedWrite = serde_json::from_str(json).ok()?;
                meta.uid = landing.real.to_string();
                serde_json::to_string(&meta).ok()
            })?;
            // A withdrawn create's placeholder is the delete's to clean up, and
            // an open handle may still read its pending entry.
            if let CreateRetired::Withdrawn { .. } = retired {
                return Ok(retired);
            }
            // The row has the real uid now, and the stand-in is gone: a
            // listing that read it from the queue before must not put it in
            // the tree (`docs/BUGS.md` B330).
            self.writes.note_landing();
            pending.remove(local);
            if let CreateRetired::Newer { blob, meta } = &retired {
                let meta: StagedWrite = serde_json::from_str(meta)?;
                pending.insert(
                    real.clone(),
                    PendingRevision {
                        path: PathBuf::from(blob),
                        meta,
                    },
                );
            }
            retired
        };
        // A test drive's hook for the moment a create lands; a no-op otherwise.
        self.drive.landing(real);
        if retired == CreateRetired::Landed
            && let Some(blob) = uploaded
        {
            self.cache_created(op, local, real, blob);
        }
        let listed = self.with_tree(|st| {
            let listed = st.land(local, real);
            for aw in st.open.writers_mut() {
                if aw.uid == *local {
                    aw.uid = real.clone();
                }
            }
            listed
        });
        if let Some((parent, name)) = listed {
            self.host.entry_gone(parent, &name);
        }
        Ok(retired)
    }

    /// Cache what a landed create uploaded under `real`, keyed as `node` has it.
    /// `landed` is the upload, unless a newer write took its place.
    fn cache_landed(
        &self,
        op: &PendingOp,
        real: &NodeUid,
        node: &Node,
        landed: Option<&StagedWrite>,
    ) {
        if let (Some(blob), Some(meta)) = (op.blob_path.as_deref(), landed)
            && node_size(node) == meta.len
            && keeps_landed_upload(self.cache.is_pinned(real), meta.len, self.cache.budget())
        {
            let _ = self
                .cache
                .store_file(real, node.modification_time, meta.len, Path::new(blob));
        }
    }

    /// Cache a landed create's uploaded `blob` under `real`, keyed as the tree
    /// has the file.
    ///
    /// A write handle open on the file is repointed at `real` right after this,
    /// and a release fills its gaps from the cache by the size and mtime it
    /// opened over. Drive lists the new node a moment after the create, so
    /// `adopt_real_uid` caches the bytes only once it can read the node back.
    /// A release in between found nothing to fill from, and the next write open
    /// was refused (docs/BUGS.md B131).
    pub fn cache_created(&self, op: &PendingOp, local: &NodeUid, real: &NodeUid, blob: &str) {
        let Some(meta) = op
            .meta_json
            .as_deref()
            .and_then(|json| serde_json::from_str::<StagedWrite>(json).ok())
        else {
            return;
        };
        let mut mtime = None;
        self.with_tree(|st| {
            if let Some(entry) = st.by_uid.get(local).and_then(|ino| st.entries.get(ino)) {
                mtime = Some(entry.node.modification_time);
            }
        });
        if let Some(mtime) = mtime
            && keeps_landed_upload(self.cache.is_pinned(real), meta.len, self.cache.budget())
        {
            let _ = self
                .cache
                .store_file(real, mtime, meta.len, Path::new(blob));
        }
    }

    /// Swap a placeholder uid for the real one across everything that keyed off
    /// it: queued children, the DB, the in-memory tree, and the caches.
    ///
    /// The inode is deliberately kept, so anything already holding the file open
    /// keeps working across the drain.
    ///
    /// Applied to the tree every mount shares. A node created inside an
    /// on-demand sync folder once lived in that fork's own state, where the
    /// primary mount's drain never looked, and stayed on its `local~` uid —
    /// an empty file for as long as the daemon ran (`docs/BUGS.md` B74).
    ///
    /// `adopt` sees the node as Drive made it, before anything is rebased onto
    /// it.
    pub fn adopt_real_uid(
        &self,
        local: &NodeUid,
        real: &NodeUid,
        adopt: impl FnOnce(&Node),
    ) -> DrainResult<()> {
        // Where the tree has the node before the read-back. A rename queued
        // after the check below and landed before the one under the lock
        // further down leaves no op for either to see, while the read-back can
        // still have the old name. The tree moves the entry when the rename is
        // queued, so a placement that changed meanwhile is the user's
        // (docs/BUGS.md B309).
        //
        // Read before the check: a rename queues its op and moves the entry
        // under one lock. Read after it, a rename between the two was in
        // neither, and the placement was already the new one (docs/BUGS.md
        // B364).
        let before = {
            let st = self.tree();
            placed_in(&st, real).or_else(|| placed_in(&st, local))
        };
        // A rename made while the create was on the wire is queued against the
        // real uid (`Db::finish_create`). Until it lands, the tree keeps the
        // name and folder the user gave it. Asked before the read-back: a
        // rename that lands while Drive answers leaves no op behind, and the
        // answer may still have the old name (`docs/BUGS.md` B161).
        let real_key = real.to_string();
        let renaming = self.db.has_pending_op(&real_key, OP_RENAME)?;
        // Drive answers a create before it lists the new node.
        let node = self.host.read_back(real)?;
        self.adopt_landed_node(local, real, node, renaming, before, adopt)
    }

    /// Adopt a file whose create landed and could not be read back, as the
    /// tree has it, at the `revision` the create sealed and the size it sent.
    ///
    /// Without its revision the file is one nobody uploaded. The next listing
    /// gives it one, without a size ([`State::keep_revision_mtime`]), and
    /// nothing said it was the content already here: the size was dropped, and
    /// the file showed its ciphertext size and could not be opened for writing
    /// until Drive was asked (`docs/BUGS.md` B367).
    ///
    /// Drive's own stamp is still to be read ([`Drain::finish_adoption`]).
    fn adopt_as_sent(
        &self,
        local: &NodeUid,
        real: &NodeUid,
        op: &PendingOp,
        revision: String,
        landed: Option<&StagedWrite>,
    ) -> DrainResult<()> {
        let sent = match op.meta_json.as_deref() {
            Some(json) if op.blob_path.is_some() => serde_json::from_str::<StagedWrite>(json)?.len,
            _ => 0,
        };
        let (node, before) = {
            let st = self.tree();
            let entry = st.by_uid.get(real).and_then(|ino| st.entries.get(ino));
            (entry.map(|e| e.node.clone()), placed_in(&st, real))
        };
        // Asked after the place is noted: a rename queues its op and moves the
        // node under one lock, so one made in between shows in one of the two.
        let renaming = self.db.has_pending_op(&real.to_string(), OP_RENAME)?;
        let Some(mut node) = node else {
            return Ok(());
        };
        let NodeKind::File {
            active_revision_id,
            claimed_size,
            ..
        } = &mut node.kind
        else {
            return Ok(());
        };
        // A listing taken meanwhile may have found another device's revision.
        if active_revision_id
            .as_ref()
            .is_some_and(|id| *id != revision)
        {
            return Ok(());
        }
        *active_revision_id = Some(revision.clone());
        *claimed_size = Some(sent as i64);
        // A write released over the placeholder names its stamp and no
        // revision. Its base is what the create sent ([`placeholder_base`]).
        self.state.placeholders.lock().insert(
            real.clone(),
            Baseline {
                mtime: node.modification_time,
                size: sent,
                hash: None,
                revision_id: Some(revision),
            },
        );
        self.adopt_landed_node(local, real, node, renaming, before, |node| {
            self.cache_landed(op, real, node, landed);
        })
    }

    /// [`Drain::adopt_real_uid`] with the landed `node` in hand.
    fn adopt_landed_node(
        &self,
        local: &NodeUid,
        real: &NodeUid,
        mut node: Node,
        renaming: bool,
        before: Option<(String, Option<NodeUid>)>,
        adopt: impl FnOnce(&Node),
    ) -> DrainResult<()> {
        let real_key = real.to_string();
        // Before open handles are rebased onto the node, so one released in
        // between finds what `adopt` keeps (`docs/BUGS.md` B123).
        adopt(&node);
        // What Drive holds is the base open handles and queued writes are
        // rebased onto below. The tree shows a write queued over it, as a
        // listing does: a write open sized from the landed node over a shorter
        // queued blob left a gap that refused the next open (`docs/BUGS.md`
        // B123).
        let remote = node.clone();
        self.stamp_pending_sizes(std::slice::from_mut(&mut node));
        // The placeholder as the tree has it, before the landed node replaces
        // it: the base of a write that opened over it (`placeholder_base`).
        let mut placeholder = None;
        // The rows and queued ops already follow the node: `retire_create`
        // moved its row to the real uid, and ops find it by local id.

        self.with_tree(|st| {
            st.land(local, real);
            // Deleted while Drive answered. A delete marks the node before it
            // takes the entry out under this lock, so the mark is seen here.
            // Written now, the row brought the deleted file back into the
            // folder's next listing (`docs/BUGS.md` B355).
            let deleted = self.writes.hidden().contains(real);
            let Some(&ino) = st.by_uid.get(real) else {
                if !deleted {
                    st.write_through(node.clone());
                }
                return;
            };
            // Asked again under the lock: `Core::queue_rename` queues its op
            // before it renames the entry under this lock. Asked only before,
            // a rename made since was overwritten with the name the create was
            // sent with, here and in the node row (`docs/BUGS.md` B152).
            let renaming = renaming
                || placed_in(st, real) != before
                || matches!(self.db.has_pending_op(&real_key, OP_RENAME), Ok(true));
            if renaming && let Some(e) = st.entries.get(&ino) {
                node.name = e.node.name.clone();
                node.parent_uid = e.node.parent_uid.clone();
            }
            // A deleted file that is still open keeps its entry, not its row.
            if !deleted {
                st.write_through(node.clone());
            }
            if let Some(e) = st.entries.get(&ino)
                && node_revision_id(&e.node).is_none()
            {
                placeholder.get_or_insert(e.node.modification_time);
            }
            let mut landed = node.clone();
            st.keep_open_write_size(ino, &mut landed);
            if let Some(e) = st.entries.get_mut(&ino) {
                e.uid = real.clone();
                e.node = landed;
            }
            // Where the op said the node goes and where it actually landed can
            // differ — a conflict re-homes it — so the tree follows the parent
            // the server reports rather than the one we asked for.
            if let Some(parent) = node.parent_uid.clone()
                && let Some(&pino) = st.by_uid.get(&parent)
                && st.entries.get(&ino).is_some_and(|e| e.parent != pino)
            {
                let old = st.entries.get(&ino).map(|e| e.parent);
                if let Some(old) = old
                    && let Some(kids) = st.children.get_mut(&old)
                {
                    kids.retain(|&k| k != ino);
                }
                if let Some(e) = st.entries.get_mut(&ino) {
                    e.parent = pino;
                }
                if let Some(kids) = st.children.get_mut(&pino)
                    && !kids.contains(&ino)
                {
                    kids.push(ino);
                }
            }
        });
        // A handle still open on the placeholder was based on no revision at
        // all: a local-clock mtime and no revision id. Released as it is, its
        // write would land as a conflict copy of the empty file this create just
        // made (`docs/BUGS.md` B113). Rebased before the restamp below, so a
        // release that races this is caught there.
        //
        // A release that took its base before the rebase and queues after the
        // restamp is caught by neither. The revision this create sealed is
        // ours, as one a revision upload sealed is, so the drain chains that
        // write onto it instead of forking a conflict copy (B70 layer B).
        if let Some(rev) = node_revision_id(&remote)
            && let Err(e) = self
                .db
                .set_own_sealed_rev(&real.to_string(), &rev, now_millis())
        {
            warn!(%real, error = %e, "persisting our sealed revision failed");
        }
        // A release that took its handle out of the tree before the rebase
        // below and queues after `rebaseline_pending` is caught by neither,
        // and an incomplete write does not chain onto our own revision. Its
        // base is the placeholder, whose bytes the create sent.
        if let Some(created) = placeholder.and_then(|mtime| placeholder_record(mtime, &remote)) {
            self.state.placeholders.lock().insert(real.clone(), created);
        }
        self.rebase_open_writes(real, &remote);
        // A write carried over from the create was made against no revision at
        // all; the one just created is what it now replaces.
        self.rebaseline_pending(real, &remote);
        if node.is_folder() {
            // It was recorded as listed while local (it was empty and had nothing
            // to enumerate). That still holds: its queued children re-intern under
            // the real uid as they drain.
            if let Err(e) = self.db.set_listed(real, true) {
                warn!(%real, error = %e, "db set_listed(true) failed after remap");
            }
        }
        Ok(())
    }

    /// Rebase every write handle open on `uid` onto `node`, a revision this
    /// daemon has just put there itself (`WriteHandle::rebase_onto`).
    pub fn rebase_open_writes(&self, uid: &NodeUid, node: &Node) {
        self.with_tree(|st| {
            for aw in st.open.writers_mut() {
                if aw.uid == *uid {
                    aw.rebase_onto(node);
                    debug!(%uid, mtime = aw.base_mtime, size = aw.base_size,
                           "rebased open write handle onto the revision just landed");
                }
            }
        });
    }

    /// Point a still-queued write at the revision this upload just sealed, and
    /// report whether there was one.
    ///
    /// The revision we sent *is* the base the queued write will be applied over,
    /// but nothing else says so. [`Core::remote_baseline`] carries a baseline
    /// across a supersede because the op it inherits from "is the last one that
    /// actually observed the remote" — true only until that op drains. Once it
    /// has, the inherited baseline names a revision we replaced ourselves, and
    /// [`Core::revision_conflict`] reads that as another device having moved the
    /// file. It is a self-conflict, and it is expensive: the whole staged blob
    /// is re-uploaded as a second file.
    ///
    /// Both copies of the sidecar are updated — the in-memory one the next
    /// `release` inherits from, and the persisted one the drain reloads after a
    /// restart. Best effort on the DB half; the in-memory half is what the
    /// immediate next write reads.
    pub fn rebaseline_pending(&self, uid: &NodeUid, sealed: &Node) -> bool {
        self.rebase_pending_onto(
            uid,
            Baseline {
                mtime: sealed.modification_time,
                size: node_size(sealed),
                hash: None,
                revision_id: node_revision_id(sealed),
            },
        )
    }

    /// Point a still-queued write of `uid` at `base`, in memory and in its
    /// persisted sidecar ([`Self::rebaseline_pending`]), and report whether
    /// there was one.
    pub fn rebase_pending_onto(&self, uid: &NodeUid, base: Baseline) -> bool {
        let mut pending = self.writes.pending.lock();
        let Some(p) = pending.get_mut(uid) else {
            return false;
        };
        p.meta.based_on = Some(base.clone());
        match serde_json::to_string(&p.meta) {
            Ok(json) => {
                if let Err(e) = self.db.update_op_meta(&uid.to_string(), OP_REVISION, &json) {
                    warn!(%uid, error = %e,
                          "restamping a queued write's baseline failed; \
                           it may land as a conflict copy of itself");
                }
            }
            Err(e) => warn!(%uid, error = %e, "serializing a restamped sidecar failed"),
        }
        debug!(%uid, mtime = base.mtime, size = base.size,
               "queued write rebaselined onto the revision just uploaded");
        true
    }

    /// Drive's node `uid`, or `None` for one that is gone.
    ///
    /// Drive answers a create before it lists the node, and a daemon killed in
    /// between has nothing to say that it waited for that. Asked by the next
    /// one, Drive did not have the node yet: a queued rename was dropped, and a
    /// queued write became a conflict copy (`docs/BUGS.md` B408). So a node
    /// that was made moments ago is asked for again.
    pub fn fetch_settled(&self, uid: &NodeUid) -> DrainResult<Option<Node>> {
        match self.fetch_node_remote(uid)? {
            None if self.made_lately(uid) => Err(super::read_back_pending()),
            fetched => Ok(fetched),
        }
    }

    /// Whether the node `uid` was made less than [`UNLISTED_NODE_WAIT`] ago.
    fn made_lately(&self, uid: &NodeUid) -> bool {
        let known = {
            let st = self.tree();
            let entry = st.by_uid.get(uid).and_then(|ino| st.entries.get(ino));
            entry.map(|entry| entry.node.creation_time)
        };
        let made = known.or_else(|| {
            let row = self.db.node_by_uid(&uid.to_string()).ok().flatten();
            row.map(|node| node.creation_time)
        });
        made.is_some_and(|at| now_secs().abs_diff(at) < UNLISTED_NODE_WAIT.as_secs())
    }

    /// Whether a folder a queued op targets has stopped being a place a node can
    /// go. A failure to ask is not an answer: only a definite "trashed" or "not
    /// there" counts, so a network fault leaves the op to retry normally.
    pub fn parent_is_gone(&self, parent: &NodeUid) -> bool {
        match self.fetch_settled(parent) {
            Ok(Some(node)) => node.trashed,
            Ok(None) => true,
            Err(_) => false,
        }
    }

    /// Lay what this mount knows over `nodes` ([`WriteState::stamp_listed`]).
    pub fn stamp_pending_sizes(&self, nodes: &mut [Node]) {
        self.writes.stamp_listed(nodes);
    }
}
