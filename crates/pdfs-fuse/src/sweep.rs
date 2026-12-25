//! Background conflict sweep.
//!
//! A `(sync-conflict <ts>)` copy is only ever a fallback: the drain and the sync
//! engine cut one when they cannot prove a queued write is safe to apply, so the
//! user never loses bytes. Most of those copies turn out to be byte-identical to
//! the live file — a spurious conflict from a re-stamped revision (B16/B25) or a
//! first-sync of an already-identical file. This sweep reconciles them after the
//! fact:
//!
//! - **Identical** to the live sibling (same size *and* same content SHA-1): the
//!   copy is redundant, so it is trashed and logged as a [`ActivityKind::Trash`].
//! - **Divergent** (different bytes) or **orphaned** (no live sibling): left in
//!   place and surfaced once as an [`ActivityKind::Conflict`], because only the
//!   user can decide which version wins.
//!
//! Identity is proved without downloading anything: the SHA-1 comes from the
//! revision's decrypted extended attributes, which enumeration already reads. A
//! copy whose sibling has no recorded SHA-1 is treated as divergent — the sweep
//! never removes a file it cannot prove is a duplicate. A file with a queued
//! write has no digest until the write lands, so neither does it.

use std::collections::HashSet;
use std::sync::Arc;

use parking_lot::Mutex;
use std::time::Duration;

use pdfs_core::batch;
use pdfs_core::config::SweepMode;
use pdfs_core::control::ActivityKind;
use proton_drive_rs::proton_sdk::ProtonError;
use proton_drive_rs::proton_sdk::ids::NodeUid;
use tracing::{debug, info, warn};

use pdfs_core::shutdown::Shutdown;
use pdfs_drive::DriveApi;
use pdfs_store::db::Db;

use super::{Core, node_content_sha1, node_revision_id, node_size};

/// What the conflict sweep may do, and the copies it already checked this
/// run.
#[derive(Clone)]
pub(crate) struct SweepState {
    /// Whether the conflict sweep may actually trash the duplicates it finds, or
    /// only report them. Resolved once at mount from config + environment
    /// ([`AppConfig::resolved_conflict_sweep`]); [`SweepMode::Off`] means the
    /// sweep thread is never spawned at all. See `docs/BUGS.md` B71.
    pub(crate) sweep_mode: SweepMode,
    /// Conflict copies the sweep has already checked against the activity log
    /// this run, so each pass does not ask the database again. The log itself
    /// is what keeps a copy from being flagged again after a restart. See
    /// [`Sweeper::run`] and `docs/BUGS.md` B99.
    pub(crate) conflict_notified: Arc<Mutex<HashSet<NodeUid>>>,
}

impl SweepState {
    pub(crate) fn new(sweep_mode: SweepMode) -> Self {
        Self {
            sweep_mode,
            conflict_notified: Arc::new(Mutex::new(HashSet::new())),
        }
    }
}

/// Time between sweeps. Conflicts are rare and non-urgent; a slow cadence keeps
/// the sweep off the hot path while still cleaning up within a few minutes.
const CONFLICT_SWEEP_INTERVAL: Duration = Duration::from_secs(300);

/// Delay before the first sweep, so it does not compete with the burst of work a
/// fresh mount does at startup (hydrate, recover, initial enumeration).
const CONFLICT_SWEEP_WARMUP: Duration = Duration::from_secs(30);

/// What every conflict copy's name holds. The database is asked for names
/// with it, so only a likely copy is parsed.
pub(crate) const CONFLICT_MARKER: &str = " (sync-conflict ";

/// Strip a ` (sync-conflict <label> <stamp>)` (optionally `-<n>`) marker from
/// `name`, returning the original file name it was a copy of. The label names
/// the computer that made the copy (B251); copies made before it have the bare
/// stamp. `None` when `name` is not a conflict copy. Inverse of the
/// `conflict_name` / `conflict_path_with_suffix` formats, so the two halves of
/// the product agree on what a conflict is.
pub(crate) fn conflict_base_name(name: &str) -> Option<String> {
    let start = name.find(CONFLICT_MARKER)?;
    let after = start + CONFLICT_MARKER.len();
    let close_rel = name[after..].find(')')?;
    let close = after + close_rel;
    let inner = &name[after..close];
    // A label is one token of the characters `conflict_label_of` keeps.
    let inner = match inner.rsplit_once(' ') {
        Some((label, token)) => {
            let label_ok = !label.is_empty()
                && label
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
            if !label_ok {
                return None;
            }
            token
        }
        None => inner,
    };
    // The token is `<digits>` or `<digits>-<digits>`; reject anything else so a
    // file that merely happens to contain the phrase is not mistaken for a copy.
    let mut parts = inner.splitn(2, '-');
    let stamp = parts.next().unwrap_or_default();
    let suffix = parts.next();
    let is_digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !is_digits(stamp) || suffix.is_some_and(|s| !is_digits(s)) {
        return None;
    }
    let mut base = String::with_capacity(start + name.len() - close);
    base.push_str(&name[..start]);
    base.push_str(&name[close + 1..]);
    Some(base)
}

/// What the conflict sweep needs from the rest of the daemon: the tree of
/// every mount and the activity feed.
pub(crate) trait SweepHost: Send + Sync {
    /// Whether `uid` is on this account's own volume, or a virtual node.
    fn is_own_or_virtual(&self, uid: &NodeUid) -> bool;
    /// Whether the mount believes Drive is reachable.
    fn is_online(&self) -> bool;
    /// Whether a node is being written or held open in any mount.
    fn is_busy(&self, uid: &NodeUid) -> bool;
    /// Whether `error` means Drive cannot be reached, and note that it cannot.
    fn lost_link(&self, error: &ProtonError, what: &str) -> bool;
    /// For one pass: whether the conflict listing can show a copy.
    fn conflict_locator(&self) -> Box<dyn Fn(&NodeUid) -> bool + '_>;
    /// Unhook a node Drive no longer has from every mount, and drop its
    /// cached content and open readers.
    fn forget(&self, uid: &NodeUid);
    fn log_activity(&self, kind: ActivityKind, target: &str, detail: String, ok: bool);
}

impl SweepHost for Core {
    fn is_own_or_virtual(&self, uid: &NodeUid) -> bool {
        Core::is_own_or_virtual(self, uid)
    }

    fn is_online(&self) -> bool {
        Core::is_online(self)
    }

    fn is_busy(&self, uid: &NodeUid) -> bool {
        Core::is_busy(self, uid)
    }

    fn lost_link(&self, error: &ProtonError, what: &str) -> bool {
        Core::lost_link(self, error, what)
    }

    fn conflict_locator(&self) -> Box<dyn Fn(&NodeUid) -> bool + '_> {
        let roots = Core::search_roots(self);
        Box::new(move |uid| self.conflict_path(&roots, uid).is_some())
    }

    fn forget(&self, uid: &NodeUid) {
        // Leaving a conflict copy hooked up in the tree keeps a node we have
        // just trashed remotely visible and readable in whichever mount shows
        // it (`docs/BUGS.md` B74).
        self.for_each_state(|st| {
            st.forget_or_unlink(uid);
        });
        self.cache.evict(uid);
        self.evict_reader(uid);
    }

    fn log_activity(&self, kind: ActivityKind, target: &str, detail: String, ok: bool) {
        Core::log_activity(self, kind, target, detail, ok);
    }
}

impl Core {
    /// The conflict sweep, with this daemon as its host.
    pub(crate) fn sweeper(&self) -> Sweeper {
        Sweeper {
            drive: self.drive.clone(),
            rt: self.rt.clone(),
            db: self.db.clone(),
            shutdown: self.shutdown.clone(),
            state: self.sweep.clone(),
            host: Arc::new(self.clone()),
        }
    }

    /// Whether a node has a write in flight or a file handle open against it.
    /// Read-only opens use fh 0 and are not tracked, so this is specifically the
    /// writer/holder check.
    /// Asked across **every** mount. The sweep runs on the primary Core but
    /// trashes nodes anywhere in the tree, and a file open inside a sync folder
    /// is tracked in that fork's `State` — so consulting `self.state` alone
    /// answered "idle" for every such file and let the sweep delete one with a
    /// writer attached (`docs/BUGS.md` B74). Busy anywhere means busy.
    pub(crate) fn is_busy(&self, uid: &NodeUid) -> bool {
        let mut busy = false;
        self.for_each_state(|st| {
            let Some(&ino) = st.by_uid.get(uid) else {
                return;
            };
            busy |= st.open.is_busy(ino);
        });
        busy
    }
}

/// Reconciles leftover conflict copies (the module documentation says how).
/// Holds Drive, the runtime, the database, the stop signal and its own state;
/// it reaches the mounts through [`SweepHost`].
pub(crate) struct Sweeper {
    drive: Arc<dyn DriveApi>,
    rt: tokio::runtime::Handle,
    db: Arc<Db>,
    shutdown: Arc<Shutdown>,
    state: SweepState,
    host: Arc<dyn SweepHost>,
}

impl Sweeper {
    /// Sweep for stale conflict copies forever, on its own thread. See the module
    /// docs for the identical/divergent policy.
    pub(crate) fn run(&self) {
        // Both waits are interruptible, so teardown does not have to sit out a
        // five-minute interval to join this thread (`docs/BUGS.md` B44).
        if !self.shutdown.sleep(CONFLICT_SWEEP_WARMUP) {
            return;
        }
        loop {
            pdfs_sched::jobs::JOBS.run("conflict-sweep", || self.sweep_once());
            if !self.shutdown.sleep(CONFLICT_SWEEP_INTERVAL) {
                return;
            }
        }
    }

    /// One sweep pass over every conflict copy the daemon knows.
    fn sweep_once(&self) {
        let copies = match self.db.live_files_named_with(CONFLICT_MARKER) {
            Ok(copies) => copies,
            Err(e) => {
                warn!(error = ?e, "conflict sweep: load nodes failed");
                return;
            }
        };

        // A copy no longer there needs no note that it was seen.
        self.state
            .conflict_notified
            .lock()
            .retain(|uid| copies.iter().any(|copy| copy.uid == *uid));

        let listed = self.host.conflict_locator();
        for node in &copies {
            if node.trashed || node.is_folder() || !self.host.is_own_or_virtual(&node.uid) {
                continue;
            }
            let Some(base) = conflict_base_name(&node.name) else {
                continue;
            };
            let sibling = match self.original_of(node, &base) {
                Ok(sibling) => sibling,
                Err(e) => {
                    warn!(error = ?e, uid = %node.uid, "conflict sweep: sibling lookup failed");
                    continue;
                }
            };

            match decide(node, sibling.as_ref(), &base, self.state.sweep_mode) {
                SweepAction::Remove => {
                    // Only while online — the remote trash is the point. Offline,
                    // it waits for a later pass. Asked for each copy: the link
                    // can go while the ones before it are trashed.
                    if self.host.is_online() {
                        self.remove_conflict_copy(node, &base);
                    }
                }
                // Only flag what the conflict listing can show. Anything else
                // would sit in the feed as "resolved" with no way to act on
                // it (`docs/BUGS.md` B99).
                SweepAction::Flag(detail) => {
                    if listed(&node.uid) {
                        self.flag_conflict(&node.uid, &node.name, detail);
                    } else {
                        debug!(uid = %node.uid, name = %node.name, "conflict sweep: copy is outside every location; not flagged");
                    }
                }
            }
        }
    }

    /// The live file named `base` beside the conflict copy `node`, if there is
    /// one this daemon shows. Of several, one that differs from the copy, so a
    /// copy counts as a duplicate only when every file of that name has its
    /// content, in whatever order the rows come.
    fn original_of(
        &self,
        node: &proton_drive_rs::Node,
        base: &str,
    ) -> pdfs_core::Result<Option<proton_drive_rs::Node>> {
        let Some(parent) = node.parent_uid.as_ref() else {
            return Ok(None);
        };
        let mut originals = self.db.live_files_named(parent, base)?;
        originals.retain(|o| !o.is_folder() && self.host.is_own_or_virtual(&o.uid));
        let differs = originals.iter().position(|o| !is_identical(node, o));
        Ok(originals.into_iter().nth(differs.unwrap_or(0)))
    }

    /// Trash a conflict copy proven identical to its live sibling, and unhook it
    /// locally — the same sequence the interactive unlink path uses after a trash.
    ///
    /// `snapshot` is the node as the pass saw it, which by now is stale: the pass
    /// enumerated every node up front and has been doing network I/O since. Before
    /// touching anything remote this re-reads the node and refuses to act unless
    /// it is *still* the same revision, still untrashed, still unwritten and still
    /// unopened (`docs/BUGS.md` B71). Nothing on this path discards a queued write
    /// or its staged blob: a write that arrives after that check is left for the
    /// drain to resolve against the now-trashed node.
    fn remove_conflict_copy(&self, snapshot: &proton_drive_rs::Node, base: &str) {
        let uid = &snapshot.uid;
        let name = snapshot.name.as_str();
        if !self.duplicate_still_removable(snapshot) || !self.original_still_holds(snapshot, base) {
            return;
        }
        match self
            .rt
            .block_on(self.drive.trash_nodes(std::slice::from_ref(uid)))
            .and_then(batch::into_unit)
        {
            Ok(()) => {}
            Err(e) if super::is_gone(&e) => {}
            Err(e) if self.host.lost_link(&e, "trash a duplicate conflict copy") => return,
            Err(e) => {
                warn!(%uid, name, error = %e, "conflict sweep: trashing duplicate failed");
                return;
            }
        }
        self.host.forget(uid);
        // Deliberately *not* `discard_queued_ops`: `duplicate_still_removable`
        // proved the queue empty before the trash above, but that proof is stale
        // the moment `trash_nodes` goes to the network. A `close(2)` landing in
        // that window stages bytes, and discarding here would unlink the staged
        // blob holding the only copy of them. Leaving the op queued is the
        // non-destructive outcome: the drain re-reads the node, sees it trashed,
        // and `revision_conflict` routes it to `keep_as_conflict_copy`.
        if let Err(e) = self.db.delete_node(uid) {
            warn!(%uid, error = ?e, "conflict sweep: db delete after trash failed");
        }
        pdfs_vfs::trash::invalidate_trash(&self.db);
        self.state.conflict_notified.lock().remove(uid);
        self.host.log_activity(
            ActivityKind::Trash,
            name,
            format!("auto-removed duplicate of {base}"),
            true,
        );
        info!(%uid, name, base, "conflict sweep: removed identical conflict copy");
    }

    /// Whether the original still has the copy's content, just before the copy
    /// goes. The pass read it before it trashed the copies ahead of this one,
    /// and an edit or a delete of it since makes the copy the only file with
    /// that content.
    fn original_still_holds(&self, copy: &proton_drive_rs::Node, base: &str) -> bool {
        let name = copy.name.as_str();
        match self.original_of(copy, base) {
            Ok(Some(original)) => {
                let uid = original.uid.to_string();
                let settled = matches!(self.db.has_any_op(&uid), Ok(false))
                    && !self.host.is_busy(&original.uid);
                if !settled || !is_identical(copy, &original) {
                    debug!(name, "conflict sweep: the original is changing; skipping");
                    return false;
                }
                true
            }
            Ok(None) => false,
            Err(e) => {
                warn!(name, error = ?e, "conflict sweep: re-reading the original failed; skipping");
                false
            }
        }
    }

    /// Re-check, immediately before the destructive call, everything the pass
    /// decided from its stale snapshot. Any doubt means "leave it alone": a
    /// conflict copy that survives to the next pass costs nothing, a wrongly
    /// removed one costs the user data.
    fn duplicate_still_removable(&self, snapshot: &proton_drive_rs::Node) -> bool {
        let uid = &snapshot.uid;
        let name = snapshot.name.as_str();

        // A queued op means bytes are still owed an upload; trashing the node
        // under them turns an ordinary upload into a conflict fork.
        match self.db.has_any_op(&uid.to_string()) {
            Ok(false) => {}
            Ok(true) => {
                debug!(%uid, name, "conflict sweep: skipping duplicate with queued ops");
                return false;
            }
            // Cannot prove the queue is empty — assume it is not.
            Err(e) => {
                warn!(%uid, name, error = ?e, "conflict sweep: op check failed; skipping");
                return false;
            }
        }

        // Someone is writing to it, or holds it open. Trashing now would pull the
        // node out from under a live handle.
        if self.host.is_busy(uid) {
            debug!(%uid, name, "conflict sweep: skipping duplicate that is open or being written");
            return false;
        }

        // Finally, the node itself must not have moved on since the snapshot.
        match self.db.node_by_uid(&uid.to_string()) {
            Ok(Some(fresh)) => {
                if fresh.trashed {
                    return false;
                }
                if fresh.name != snapshot.name || fresh.parent_uid != snapshot.parent_uid {
                    debug!(%uid, name, "conflict sweep: duplicate was renamed or moved; skipping");
                    return false;
                }
                if node_revision_id(&fresh) != node_revision_id(snapshot)
                    || node_size(&fresh) != node_size(snapshot)
                    || node_content_sha1(&fresh) != node_content_sha1(snapshot)
                {
                    debug!(%uid, name, "conflict sweep: duplicate changed since the pass began");
                    return false;
                }
                true
            }
            // Already gone locally, or unreadable — either way, not ours to remove.
            Ok(None) => false,
            Err(e) => {
                warn!(%uid, name, error = ?e, "conflict sweep: re-read failed; skipping");
                false
            }
        }
    }

    /// Surface a conflict copy that needs the user's attention, once. The
    /// in-memory set spares the database each pass; the activity log itself is
    /// what keeps a restart from logging the same copy again (`docs/BUGS.md`
    /// B99). A copy's name carries its own timestamp, so the name identifies it.
    fn flag_conflict(&self, uid: &NodeUid, name: &str, detail: String) {
        if !self.state.conflict_notified.lock().insert(uid.clone()) {
            return;
        }
        match self.db.activity_has(ActivityKind::Conflict, name) {
            Ok(false) => {}
            Ok(true) => return,
            // Cannot tell: a repeat entry is harmless, a missing one hides a
            // conflict.
            Err(e) => warn!(%uid, name, error = ?e, "conflict sweep: activity check failed"),
        }
        debug!(%uid, name, detail, "conflict sweep: flagged divergent conflict copy");
        self.host
            .log_activity(ActivityKind::Conflict, name, detail, false);
    }
}

/// What the sweep concluded about one `(sync-conflict …)` copy.
#[derive(Debug, Clone, PartialEq, Eq)]
enum SweepAction {
    /// Provably redundant: trash it, subject to the runtime interlocks in
    /// [`Core::duplicate_still_removable`].
    Remove,
    /// Only the user can resolve this one; surface it with this detail.
    Flag(String),
}

/// Decide what to do about conflict copy `node` given its live sibling (if any)
/// and the configured `mode`.
///
/// Pure, so the policy that governs deletion is testable without a mount, a
/// runtime, or an account — the same split used for `revision_changed` and
/// `is_own_self_supersede`. Everything that can fail or race lives in the caller.
fn decide(
    node: &proton_drive_rs::Node,
    sibling: Option<&proton_drive_rs::Node>,
    base: &str,
    mode: SweepMode,
) -> SweepAction {
    match sibling {
        Some(sib) if is_identical(node, sib) => {
            if mode.is_enforcing() {
                SweepAction::Remove
            } else {
                // Report-only: say what would happen, remove nothing. The point is
                // to accumulate field evidence that the identity check is right
                // before it is trusted with deletion (docs/BUGS.md B71).
                SweepAction::Flag(format!(
                    "identical to {base}; would be removed (sweep is report-only)"
                ))
            }
        }
        Some(_) => SweepAction::Flag(format!("differs from {base}")),
        None => SweepAction::Flag(format!("no original {base} to reconcile against")),
    }
}

/// Whether two file nodes provably hold the same bytes: equal size and equal,
/// present content SHA-1. A missing digest on either side is not proof, so the
/// sweep treats it as divergent rather than risk removing a real difference.
pub(crate) fn is_identical(a: &proton_drive_rs::Node, b: &proton_drive_rs::Node) -> bool {
    if node_size(a) != node_size(b) {
        return false;
    }
    match (node_content_sha1(a), node_content_sha1(b)) {
        (Some(x), Some(y)) => x == y,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pdfs_drive::sim::fake_drive::{FakeClient, FakeDrive, Faults};
    use pdfs_store::db::{OP_REVISION, PendingOp};
    use proton_drive_rs::NodeKind;
    use proton_drive_rs::proton_sdk::ids::{LinkId, VolumeId};

    /// A file node with the two fields the sweep's identity check reads.
    fn file(name: &str, size: i64, sha1: Option<&str>) -> proton_drive_rs::Node {
        proton_drive_rs::Node {
            uid: NodeUid::new(VolumeId::from("v"), LinkId::from(name)),
            parent_uid: None,
            kind: NodeKind::File {
                media_type: "text/plain".into(),
                total_size_on_storage: size,
                active_revision_state: None,
                active_revision_id: Some("rev".into()),
                claimed_size: Some(size),
                claimed_modification_time: None,
                content_sha1: sha1.map(String::from),
            },
            name: name.into(),
            creation_time: 0,
            modification_time: 0,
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

    /// The only input shape that may ever produce a removal: same size, same
    /// present digest, live sibling, enforcing mode.
    #[test]
    fn removes_only_a_provably_identical_copy_when_enforcing() {
        let copy = file("f (sync-conflict 1).txt", 100, Some("aaa"));
        let live = file("f.txt", 100, Some("aaa"));
        assert_eq!(
            decide(&copy, Some(&live), "f.txt", SweepMode::Enforce),
            SweepAction::Remove
        );
    }

    #[test]
    fn report_only_never_removes_but_still_says_what_it_would_do() {
        let copy = file("f (sync-conflict 1).txt", 100, Some("aaa"));
        let live = file("f.txt", 100, Some("aaa"));
        // Same inputs as the removal case above; only the mode differs.
        let SweepAction::Flag(detail) = decide(&copy, Some(&live), "f.txt", SweepMode::Report)
        else {
            panic!("report mode must never remove");
        };
        assert!(detail.contains("would be removed"), "{detail}");
        assert!(detail.contains("report-only"), "{detail}");
    }

    #[test]
    fn a_differing_size_is_a_real_conflict() {
        let copy = file("f (sync-conflict 1).txt", 101, Some("aaa"));
        let live = file("f.txt", 100, Some("aaa"));
        assert_eq!(
            decide(&copy, Some(&live), "f.txt", SweepMode::Enforce),
            SweepAction::Flag("differs from f.txt".into())
        );
    }

    #[test]
    fn a_missing_digest_is_never_proof_of_identity() {
        // Equal sizes are not enough: two different 100-byte files are common.
        // A copy the sweep cannot fingerprint must survive, in either direction.
        for (a, b) in [(None, Some("aaa")), (Some("aaa"), None), (None, None)] {
            let copy = file("f (sync-conflict 1).txt", 100, a);
            let live = file("f.txt", 100, b);
            assert_eq!(
                decide(&copy, Some(&live), "f.txt", SweepMode::Enforce),
                SweepAction::Flag("differs from f.txt".into()),
                "{a:?} vs {b:?}"
            );
        }
    }

    #[test]
    fn a_differing_digest_at_equal_size_is_a_real_conflict() {
        let copy = file("f (sync-conflict 1).txt", 100, Some("aaa"));
        let live = file("f.txt", 100, Some("bbb"));
        assert_eq!(
            decide(&copy, Some(&live), "f.txt", SweepMode::Enforce),
            SweepAction::Flag("differs from f.txt".into())
        );
    }

    #[test]
    fn an_orphaned_copy_is_surfaced_not_removed() {
        // No live original left to reconcile against — the copy may be the only
        // surviving version of the file, so it is never the sweep's to remove.
        let copy = file("f (sync-conflict 1).txt", 100, Some("aaa"));
        assert_eq!(
            decide(&copy, None, "f.txt", SweepMode::Enforce),
            SweepAction::Flag("no original f.txt to reconcile against".into())
        );
    }

    #[test]
    fn identity_needs_both_size_and_digest_to_match() {
        let a = file("a", 100, Some("aaa"));
        assert!(is_identical(&a, &file("b", 100, Some("aaa"))));
        assert!(!is_identical(&a, &file("b", 101, Some("aaa"))));
        assert!(!is_identical(&a, &file("b", 100, Some("bbb"))));
        assert!(!is_identical(&a, &file("b", 100, None)));
    }

    #[test]
    fn parses_conflict_names_and_leaves_others_alone() {
        assert_eq!(
            conflict_base_name("test_export (sync-conflict 1784898786).xml").as_deref(),
            Some("test_export.xml")
        );
        assert_eq!(
            conflict_base_name("README (sync-conflict 42)").as_deref(),
            Some("README")
        );
        // The sync engine's de-duplicated suffix form.
        assert_eq!(
            conflict_base_name("notes (sync-conflict 1700-3).txt").as_deref(),
            Some("notes.txt")
        );
        // Named after the computer that made it (B251).
        assert_eq!(
            conflict_base_name("notes (sync-conflict laptop 1700).txt").as_deref(),
            Some("notes.txt")
        );
        assert_eq!(
            conflict_base_name("notes (sync-conflict my-pc.local 1700-2).txt").as_deref(),
            Some("notes.txt")
        );
        assert_eq!(
            conflict_base_name(&crate::conflict_name("notes.txt", 1700)).as_deref(),
            Some("notes.txt")
        );
        assert_eq!(
            conflict_base_name("x (sync-conflict two words 1).txt"),
            None
        );
        assert_eq!(conflict_base_name("x (sync-conflict  1).txt"), None);
        // Not a conflict copy.
        assert_eq!(conflict_base_name("report.xml"), None);
        // Looks close but the token is not a stamp.
        assert_eq!(conflict_base_name("x (sync-conflict abc).txt"), None);
    }

    #[test]
    fn a_dotted_stem_keeps_its_inner_dots() {
        assert_eq!(
            conflict_base_name("archive.tar (sync-conflict 7).gz").as_deref(),
            Some("archive.tar.gz")
        );
    }

    /// Stands in for the daemon: what is open, and what the feed was told.
    #[derive(Default)]
    struct Host {
        offline: std::sync::atomic::AtomicBool,
        busy: Mutex<HashSet<NodeUid>>,
        lost: Mutex<usize>,
        log: Mutex<Vec<(ActivityKind, String)>>,
    }

    impl SweepHost for Host {
        fn is_own_or_virtual(&self, _uid: &NodeUid) -> bool {
            true
        }
        fn is_online(&self) -> bool {
            !self.offline.load(std::sync::atomic::Ordering::SeqCst)
        }
        fn is_busy(&self, uid: &NodeUid) -> bool {
            self.busy.lock().contains(uid)
        }
        fn lost_link(&self, error: &ProtonError, _what: &str) -> bool {
            let lost = pdfs_drive::is_network_error(error);
            if lost {
                *self.lost.lock() += 1;
                self.offline
                    .store(true, std::sync::atomic::Ordering::SeqCst);
            }
            lost
        }
        fn conflict_locator(&self) -> Box<dyn Fn(&NodeUid) -> bool + '_> {
            Box::new(|_| true)
        }
        fn forget(&self, _uid: &NodeUid) {}
        fn log_activity(&self, kind: ActivityKind, target: &str, _detail: String, _ok: bool) {
            self.log.lock().push((kind, target.to_string()));
        }
    }

    const COPY: &str = "f (sync-conflict 1).txt";

    /// An enforcing sweep over a Drive with `f.txt` and one or two copies of it.
    struct Sweep {
        _rt: tokio::runtime::Runtime,
        dir: std::path::PathBuf,
        drive: Arc<FakeDrive>,
        client: FakeClient,
        host: Arc<Host>,
        sweeper: Sweeper,
    }

    impl Sweep {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("pdfs-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let rt = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(1)
                .enable_all()
                .build()
                .unwrap();
            let drive = FakeDrive::new();
            let client = drive.client(1, Faults::none());
            let host = Arc::new(Host::default());
            let sweeper = Sweeper {
                drive: Arc::new(client.clone()),
                rt: rt.handle().clone(),
                db: Arc::new(Db::open(&dir.join("cache.db")).unwrap()),
                shutdown: Arc::default(),
                state: SweepState::new(SweepMode::Enforce),
                host: host.clone(),
            };
            let sweep = Sweep {
                _rt: rt,
                dir,
                drive,
                client,
                host,
                sweeper,
            };
            sweep.add("f.txt", "aaa");
            sweep.add(COPY, "aaa");
            sweep
        }

        /// Put a file on Drive and in the database.
        fn add(&self, name: &str, sha1: &str) -> NodeUid {
            let uid = self.drive.device().write(name, b"abc");
            let node = proton_drive_rs::Node {
                uid: uid.clone(),
                parent_uid: Some(self.drive.root()),
                ..file(name, 3, Some(sha1))
            };
            self.sweeper.db.upsert_node(&node).unwrap();
            uid
        }

        fn uid(&self, name: &str) -> NodeUid {
            self.drive.lookup(name).unwrap()
        }

        fn queue_write(&self, name: &str) {
            let op = PendingOp {
                id: 0,
                kind: OP_REVISION.to_string(),
                uid: self.uid(name).to_string(),
                parent_uid: None,
                name: None,
                blob_path: None,
                meta_json: None,
                created_at: 1,
                attempts: 0,
                last_error: None,
                next_attempt_at: 0,
            };
            self.sweeper.db.enqueue_op(&op).unwrap();
        }

        /// Whether the copy is still on Drive after a pass.
        fn keeps_copy(&self) -> bool {
            self.sweeper.sweep_once();
            self.drive.lookup(COPY).is_some()
        }
    }

    impl Drop for Sweep {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    #[test]
    fn a_duplicate_with_nothing_in_its_way_is_trashed() {
        let sweep = Sweep::new("sweep-removes");
        assert!(!sweep.keeps_copy());
        assert!(sweep.drive.lookup("f.txt").is_some());
        assert_eq!(
            *sweep.host.log.lock(),
            [(ActivityKind::Trash, COPY.to_string())]
        );
    }

    /// An edit of either file that Drive does not have yet: the one says the
    /// copy is about to change, the other that the original is (B71).
    #[test]
    fn a_queued_write_of_the_copy_or_the_original_keeps_the_copy() {
        for (name, dir) in [(COPY, "sweep-queued-copy"), ("f.txt", "sweep-queued-orig")] {
            let sweep = Sweep::new(dir);
            sweep.queue_write(name);
            assert!(sweep.keeps_copy(), "a write of {name} was queued");
        }
    }

    #[test]
    fn an_open_copy_or_original_keeps_the_copy() {
        for (name, dir) in [(COPY, "sweep-open-copy"), ("f.txt", "sweep-open-orig")] {
            let sweep = Sweep::new(dir);
            sweep.host.busy.lock().insert(sweep.uid(name));
            assert!(sweep.keeps_copy(), "{name} was open");
        }
    }

    /// The pass reads every copy first and then trashes one at a time. What
    /// changed since is read again before each.
    #[test]
    fn a_copy_or_original_changed_since_the_pass_read_it_is_kept() {
        let sweep = Sweep::new("sweep-stale");
        let db = &sweep.sweeper.db;
        let copy = db.live_files_named_with(CONFLICT_MARKER).unwrap().remove(0);
        let original = db.node_by_uid(&sweep.uid("f.txt").to_string());
        let original = original.unwrap().unwrap();

        let mut edited = original.clone();
        pdfs_vfs::nodes::set_unsealed_size(&mut edited, 3);
        db.upsert_node(&edited).unwrap();
        sweep.sweeper.remove_conflict_copy(&copy, "f.txt");
        assert!(sweep.drive.lookup(COPY).is_some(), "the original changed");

        db.delete_node(&original.uid).unwrap();
        sweep.sweeper.remove_conflict_copy(&copy, "f.txt");
        assert!(sweep.drive.lookup(COPY).is_some(), "the original is gone");

        db.upsert_node(&original).unwrap();
        let mut newer = copy.clone();
        if let NodeKind::File {
            active_revision_id, ..
        } = &mut newer.kind
        {
            *active_revision_id = Some("newer".into());
        }
        db.upsert_node(&newer).unwrap();
        sweep.sweeper.remove_conflict_copy(&copy, "f.txt");
        assert!(sweep.drive.lookup(COPY).is_some(), "the copy changed");
    }

    /// Two files can have one name on Drive. The copy goes only when both have
    /// its content, whichever row the database gives first.
    #[test]
    fn a_copy_that_differs_from_one_of_two_originals_is_kept() {
        for shas in [["aaa", "bbb"], ["bbb", "aaa"]] {
            let sweep = Sweep::new(&format!("sweep-two-{}", shas[0]));
            let db = &sweep.sweeper.db;
            db.delete_node(&sweep.uid("f.txt")).unwrap();
            for (link, sha) in ["one", "two"].into_iter().zip(shas) {
                let mut node = file(link, 3, Some(sha));
                node.name = "f.txt".into();
                node.parent_uid = Some(sweep.drive.root());
                db.upsert_node(&node).unwrap();
            }
            assert!(sweep.keeps_copy(), "{shas:?}");
        }
    }

    /// The link goes with the first call; the second copy is not tried.
    #[test]
    fn a_pass_stops_trashing_when_the_link_goes() {
        let sweep = Sweep::new("sweep-offline");
        sweep.add("f (sync-conflict 2).txt", "aaa");
        sweep.client.set_online(false);
        assert!(sweep.keeps_copy());
        assert_eq!(*sweep.host.lost.lock(), 1);
        assert!(sweep.drive.lookup("f (sync-conflict 2).txt").is_some());
    }

    #[test]
    fn a_copy_that_is_gone_is_not_remembered() {
        let sweep = Sweep::new("sweep-forgets");
        let uid = sweep.add("g (sync-conflict 3).txt", "ccc");
        sweep.sweeper.sweep_once();
        assert!(sweep.sweeper.state.conflict_notified.lock().contains(&uid));
        sweep.sweeper.db.delete_node(&uid).unwrap();
        sweep.sweeper.sweep_once();
        assert!(sweep.sweeper.state.conflict_notified.lock().is_empty());
    }
}
