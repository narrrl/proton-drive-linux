//! What the mount accepted and has not yet sent to Drive (`WriteState`).

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use pdfs_drive::node_revision_id;
use proton_drive_rs::proton_sdk::ids::NodeUid;
use proton_drive_rs::{Node, NodeKind};

use pdfs_store::cache::Baseline;

use crate::ids::is_local_uid;
use crate::open::PendingRevision;

/// The write-back's state: writes accepted from the kernel and not yet sent,
/// nodes removed here that a stale listing may still return, and the changes
/// this daemon made that Drive's event feed will echo back.
///
/// The drain, the queue and recovery own it. Everything else, the read path,
/// listings, the pin keeper and the event feed, asks through the methods
/// below instead of taking its locks.
#[derive(Clone, Default)]
pub struct WriteState {
    /// Writes accepted from the kernel but not yet uploaded, keyed by node.
    /// The in-memory face of the `pending_op` table, from
    /// which it is rebuilt on mount.
    ///
    /// Two things read it: [`Core::read_range`], because until the op drains the
    /// staged blob *is* the file's content and the remote still holds the old
    /// revision; and the drain worker, which performs the uploads.
    pub pending: Arc<Mutex<HashMap<NodeUid, PendingRevision>>>,
    /// Nodes removed through this daemon which a briefly stale remote listing
    /// may still return. Uids are not reused; a restore clears one, made here
    /// or reported by the event feed.
    hidden: Arc<Mutex<HashSet<NodeUid>>>,
    /// Those of `hidden` the event feed has reported in the trash. The feed is
    /// in order, so one it reports live after that was restored, while one it
    /// reports live before is an older change of ours.
    seen_trashed: Arc<Mutex<HashSet<NodeUid>>>,
    /// Nodes this daemon changed on the remote itself, and how many echoes of
    /// those changes the event feed still owes us.
    ///
    /// The feed replays our own writes back at us seconds later, and a
    /// `NodeUpdated` carries no revision id — nothing in it distinguishes "another
    /// device changed this file" from "you changed this file". Treating the echo
    /// as foreign is not free: it evicts the content blob we just uploaded, so the
    /// next read re-downloads a revision the API may not be serving yet. That is
    /// how a SQLite database written on the mount came back `malformed`, and how a
    /// mount doing bulk uploads spent its time re-fetching its own bytes.
    ///
    /// So the first event for a node we changed ourselves, within
    /// [`SELF_CHANGE_TTL_MS`], is consumed rather than applied: the tree already
    /// holds what that event describes, because [`Core::refresh_after_upload`] put
    /// it there. Anything beyond that applies normally, which bounds the staleness
    /// a genuine remote change can suffer to one event.
    ///
    /// Shared across forks like `pending`: the drain that records the change and
    /// the event task that consumes the echo are both per-daemon.
    self_changes: Arc<Mutex<HashMap<NodeUid, SelfChange>>>,
    /// How many creates have landed: counted once a create's row has its real
    /// uid, before the tree has it. A listing that read the queue before a
    /// landing may hold the stand-in the landing retired ([`WriteState::landings`]).
    landings: Arc<AtomicU64>,
    /// Revisions this mount sealed in the last [`SEALED_LISTING_WAIT`], with
    /// the revision each replaced. Drive can answer a listing taken moments
    /// after it committed a revision with the one before, and a refresh put
    /// that size in the tree (`docs/BUGS.md` B334).
    sealed: Arc<Mutex<HashMap<NodeUid, Sealed>>>,
}

/// How long a listing that still shows the revision this mount replaced is
/// taken for a late one ([`WriteState::lay_sealed_over`]).
pub const SEALED_LISTING_WAIT: Duration = Duration::from_secs(60);

/// A revision this mount sealed ([`WriteState::note_sealed`]).
struct Sealed {
    node: Node,
    replaced: Option<String>,
    at: Instant,
}

impl WriteState {
    pub fn new() -> Self {
        Self {
            pending: Arc::new(Mutex::new(HashMap::new())),
            hidden: Arc::new(Mutex::new(HashSet::new())),
            seen_trashed: Arc::new(Mutex::new(HashSet::new())),
            self_changes: Arc::new(Mutex::new(HashMap::new())),
            landings: Arc::new(AtomicU64::new(0)),
            sealed: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Remember `node`, read back after this mount sealed its revision, and
    /// `replaced`, the revision it took the place of.
    pub fn note_sealed(&self, node: &Node, replaced: Option<String>) {
        self.sealed.lock().insert(
            node.uid.clone(),
            Sealed {
                node: node.clone(),
                replaced,
                at: Instant::now(),
            },
        );
    }

    /// Lay what this mount knows and Drive may not list yet over `nodes`: a
    /// revision sealed moments ago ([`WriteState::lay_sealed_over`], B334), then
    /// the size of a queued write. A node from Drive, or from its DB row,
    /// carries the size of the revision Drive holds, which for a file with a
    /// write still queued is the size before it, often 0 for a file created
    /// moments ago. A file that stats as 0 bytes is one the kernel never reads
    /// (`docs/BUGS.md` B11).
    pub fn stamp_listed(&self, nodes: &mut [Node]) {
        self.lay_sealed_over(nodes);
        let sizes = self.queued_sizes();
        if !sizes.is_empty() {
            crate::nodes::apply_pending_sizes(nodes, &sizes);
            let pending = self.pending.lock();
            for node in nodes {
                if let Some(set) = pending.get(&node.uid).and_then(|p| p.meta.mtime) {
                    crate::nodes::set_claimed_time(node, set);
                }
            }
        }
    }

    /// Stop laying the revision this mount sealed over listings of `uid`: its
    /// content was replaced another way, as by a restore.
    pub fn forget_sealed(&self, uid: &NodeUid) {
        self.sealed.lock().remove(uid);
    }

    /// Put the revision this mount sealed over a listed file that still shows
    /// the revision it replaced, or none, within [`SEALED_LISTING_WAIT`] of
    /// sealing it. A file listed at the sealed revision is left as listed,
    /// and the note kept: Drive can answer the next listing with the older
    /// revision again. A file listed at a revision this mount does not know
    /// (another device's) is left as listed, and forgotten here.
    pub fn lay_sealed_over(&self, nodes: &mut [Node]) {
        let mut sealed = self.sealed.lock();
        if sealed.is_empty() {
            return;
        }
        sealed.retain(|_, s| s.at.elapsed() < SEALED_LISTING_WAIT);
        for node in nodes {
            let Some(ours) = sealed.get(&node.uid) else {
                continue;
            };
            if !matches!(node.kind, NodeKind::File { .. }) {
                continue;
            }
            let listed = node_revision_id(node);
            if listed.is_some() && listed == node_revision_id(&ours.node) {
                continue;
            }
            if listed.is_none() || listed == ours.replaced {
                node.kind = ours.node.kind.clone();
                node.modification_time = ours.node.modification_time;
            } else {
                sealed.remove(&node.uid);
            }
        }
    }

    /// Count a create that has landed: its row has its real uid now.
    pub fn note_landing(&self) {
        self.landings.fetch_add(1, Ordering::SeqCst);
    }

    /// How many creates have landed so far. A listing reads it before it
    /// reads the queue: if it has moved by the time the listing is put in the
    /// tree, a stand-in the listing holds may be one a landing retired.
    pub fn landings(&self) -> u64 {
        self.landings.load(Ordering::SeqCst)
    }

    /// The write queued for `uid`, if any: its staged blob is the file's
    /// content until the drain sends it.
    pub fn queued(&self, uid: &NodeUid) -> Option<PendingRevision> {
        self.pending.lock().get(uid).cloned()
    }

    /// The remote revision a write to `uid` was made against, for the
    /// conflict check: the queued write's own base while one is queued, and
    /// otherwise the base the handle started from. `None` for a node that has
    /// never existed remotely: there is no revision to conflict with until its
    /// create drains.
    pub fn baseline(
        &self,
        uid: &NodeUid,
        base_mtime: i64,
        base_size: u64,
        base_revision_id: Option<String>,
    ) -> Option<Baseline> {
        if is_local_uid(uid) {
            return None;
        }
        match self.pending.lock().get(uid) {
            Some(p) => p.meta.based_on.clone(),
            None => Some(Baseline {
                mtime: base_mtime,
                size: base_size,
                hash: None,
                revision_id: base_revision_id,
            }),
        }
    }

    /// Whether a write for `uid` is queued and not yet sent. A remote change
    /// to such a node is not applied over it.
    pub fn is_queued(&self, uid: &NodeUid) -> bool {
        self.pending.lock().contains_key(uid)
    }

    /// Give the write queued for `uid` the modification time a program set on
    /// the file, and have `store` keep it in the queue's row of that blob.
    /// Returns whether a write is queued.
    ///
    /// `store` runs before the lock goes, as every other change to a queued
    /// write's sidecar does: a create that lands in between moves the sidecar
    /// from the row, and would miss the time.
    pub fn set_queued_mtime(&self, uid: &NodeUid, seconds: i64, store: impl FnOnce(&Path)) -> bool {
        let mut pending = self.pending.lock();
        let Some(queued) = pending.get_mut(uid) else {
            return false;
        };
        queued.meta.mtime = Some(seconds);
        store(&queued.path);
        true
    }

    /// The size the queued write for `uid` gives the file, if one is queued.
    pub fn queued_len(&self, uid: &NodeUid) -> Option<u64> {
        self.pending.lock().get(uid).map(|queued| queued.meta.len)
    }

    /// The size each queued write gives its file. Empty when nothing is
    /// queued.
    pub fn queued_sizes(&self) -> HashMap<NodeUid, u64> {
        self.pending
            .lock()
            .iter()
            .map(|(uid, queued)| (uid.clone(), queued.meta.len))
            .collect()
    }

    /// The nodes removed here that a listing must leave out, even if Drive
    /// still returns them.
    pub fn hidden(&self) -> HashSet<NodeUid> {
        self.hidden.lock().clone()
    }

    /// Whether `uid` was removed here.
    pub fn is_hidden(&self, uid: &NodeUid) -> bool {
        self.hidden.lock().contains(uid)
    }

    /// Leave `uid` out of listings from now on: it was removed here.
    pub fn hide(&self, uid: &NodeUid) {
        self.hidden.lock().insert(uid.clone());
    }

    /// List `uid` again: it was restored or put back.
    pub fn unhide(&self, uid: &NodeUid) {
        self.hidden.lock().remove(uid);
        self.seen_trashed.lock().remove(uid);
    }

    /// The event feed reports `uid` in the trash.
    pub fn reported_trashed(&self, uid: &NodeUid) {
        if self.is_hidden(uid) {
            self.seen_trashed.lock().insert(uid.clone());
        }
    }

    /// Whether `uid` was removed here and the event feed has not reported it in
    /// the trash yet.
    pub fn awaits_trash_report(&self, uid: &NodeUid) -> bool {
        self.is_hidden(uid) && !self.seen_trashed.lock().contains(uid)
    }

    /// The event feed reports `uid` live. Lists it again if it was removed here
    /// and reported in the trash before, so that someone restored it. Returns
    /// whether that was so.
    pub fn reported_live(&self, uid: &NodeUid) -> bool {
        let restored = self.seen_trashed.lock().contains(uid);
        if restored {
            self.unhide(uid);
        }
        restored
    }

    /// Record that this daemon just changed `uid` on Drive, so the event
    /// feed's echo of the change is recognised (see [`echoes`]).
    pub fn note_echo(&self, uid: &NodeUid, now_ms: i64) {
        note_self_change(&mut self.self_changes.lock(), uid, now_ms);
    }

    /// Claim one outstanding echo for `uid`: whether the event being applied
    /// is one this daemon caused.
    pub fn take_echo(&self, uid: &NodeUid, now_ms: i64) -> bool {
        take_self_change(&mut self.self_changes.lock(), uid, now_ms)
    }
}

/// How long a change this daemon made stays recognisable as its own. Generous
/// against a feed that can lag, but finite: past it, an event for the node is
/// applied like any other. See [`writes::WriteState`].
pub(crate) const SELF_CHANGE_TTL_MS: i64 = 120_000;

/// A remote change this daemon made, awaiting its echo from the event feed.
pub(crate) struct SelfChange {
    /// When we made it, in the same epoch millis as [`now_millis`].
    at_ms: i64,
    /// Echoes not yet seen. More than one because a single file can be created
    /// and then have a revision uploaded, and the feed reports both.
    echoes: u32,
}

/// Record one remote change this daemon made. Split from [`Core`] so the
/// expiry and echo-counting rules can be tested against a clock the test owns.
pub(crate) fn note_self_change(
    changes: &mut HashMap<NodeUid, SelfChange>,
    uid: &NodeUid,
    now_ms: i64,
) {
    // Echoes that never arrived — a node trashed before its event came round, a
    // feed that skipped it — would otherwise accumulate for the life of the
    // daemon. Pruning on write keeps the map the size of the recent queue.
    changes.retain(|_, c| now_ms - c.at_ms < SELF_CHANGE_TTL_MS);
    let change = changes.entry(uid.clone()).or_insert(SelfChange {
        at_ms: now_ms,
        echoes: 0,
    });
    change.at_ms = now_ms;
    change.echoes += 1;
}

/// Claim one echo, per [`Core::take_self_change`].
pub(crate) fn take_self_change(
    changes: &mut HashMap<NodeUid, SelfChange>,
    uid: &NodeUid,
    now_ms: i64,
) -> bool {
    let Some(change) = changes.get_mut(uid) else {
        return false;
    };
    // Too old to attribute: the feed is far enough behind that this is as likely
    // to be someone else's change as ours, and guessing wrong here costs the user
    // a stale file.
    if now_ms - change.at_ms >= SELF_CHANGE_TTL_MS {
        changes.remove(uid);
        return false;
    }
    change.echoes -= 1;
    if change.echoes == 0 {
        changes.remove(uid);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use proton_drive_rs::proton_sdk::ids::{LinkId, VolumeId};

    fn file_at(link: &str, revision: Option<&str>, size: i64) -> Node {
        Node {
            uid: NodeUid::new(VolumeId::from("vol"), LinkId::from(link)),
            parent_uid: None,
            kind: NodeKind::File {
                media_type: "application/octet-stream".into(),
                total_size_on_storage: 0,
                active_revision_state: None,
                active_revision_id: revision.map(str::to_owned),
                content_sha1: None,
                claimed_size: Some(size),
                claimed_modification_time: None,
            },
            name: link.into(),
            creation_time: 100,
            modification_time: 100,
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

    fn listed_size(node: &Node) -> Option<i64> {
        match &node.kind {
            NodeKind::File { claimed_size, .. } => *claimed_size,
            NodeKind::Folder => None,
        }
    }

    #[test]
    fn a_listing_behind_a_sealed_revision_gets_it() {
        let writes = WriteState::new();
        writes.note_sealed(&file_at("f", Some("r2"), 18), Some("r1".into()));
        let mut nodes = vec![file_at("f", Some("r1"), 5), file_at("g", Some("r1"), 7)];
        writes.lay_sealed_over(&mut nodes);
        assert_eq!(listed_size(&nodes[0]), Some(18));
        assert_eq!(node_revision_id(&nodes[0]).as_deref(), Some("r2"));
        assert_eq!(
            listed_size(&nodes[1]),
            Some(7),
            "another file is left alone"
        );
        // A listing without a revision is as far behind.
        let mut nodes = vec![file_at("f", None, 0)];
        writes.lay_sealed_over(&mut nodes);
        assert_eq!(listed_size(&nodes[0]), Some(18));
    }

    #[test]
    fn another_devices_revision_is_listed_as_drive_has_it() {
        let writes = WriteState::new();
        writes.note_sealed(&file_at("f", Some("r2"), 18), Some("r1".into()));
        let mut nodes = vec![file_at("f", Some("r3"), 30)];
        writes.lay_sealed_over(&mut nodes);
        assert_eq!(listed_size(&nodes[0]), Some(30));
        // And forgotten: a later late listing is no longer covered.
        let mut nodes = vec![file_at("f", Some("r1"), 5)];
        writes.lay_sealed_over(&mut nodes);
        assert_eq!(listed_size(&nodes[0]), Some(5));
    }

    #[test]
    fn a_listing_behind_one_that_caught_up_still_gets_the_sealed_revision() {
        let writes = WriteState::new();
        writes.note_sealed(&file_at("f", Some("r2"), 18), Some("r1".into()));
        let mut caught_up = vec![file_at("f", Some("r2"), 18)];
        writes.lay_sealed_over(&mut caught_up);
        let mut behind = vec![file_at("f", Some("r1"), 5)];
        writes.lay_sealed_over(&mut behind);
        assert_eq!(listed_size(&behind[0]), Some(18));
    }

    #[test]
    fn only_a_node_reported_in_the_trash_is_taken_for_restored() {
        let writes = WriteState::new();
        let uid = NodeUid::new(VolumeId::from("vol"), LinkId::from("f"));
        writes.hide(&uid);
        // The late report of a change from before the removal.
        assert!(!writes.reported_live(&uid));
        assert!(writes.is_hidden(&uid));
        assert!(writes.awaits_trash_report(&uid));
        writes.reported_trashed(&uid);
        assert!(!writes.awaits_trash_report(&uid));
        // The drain hides it again as it retires the trash.
        writes.hide(&uid);
        assert!(writes.reported_live(&uid));
        assert!(!writes.is_hidden(&uid));
        // Removed once more, the report from the first time does not count.
        writes.hide(&uid);
        assert!(!writes.reported_live(&uid));
        assert!(writes.is_hidden(&uid));
    }

    /// An event feed carries no revision id, so the only thing that tells a
    /// remote change apart from the echo of one this daemon just made is this
    /// bookkeeping. Getting it wrong is expensive in both directions: too eager
    /// and we evict the bytes we uploaded and re-download them from an API that
    /// may still be serving the previous revision (a SQLite file on the mount
    /// read back `malformed`); too generous and a real change from another device
    /// is ignored.
    #[test]
    fn a_self_change_is_claimed_once_and_expires() {
        let mut changes = HashMap::new();
        let uid = NodeUid::new(VolumeId::from("vol"), LinkId::from("link"));
        let other = NodeUid::new(VolumeId::from("vol"), LinkId::from("other"));
        let t0 = 1_000_000;

        assert!(
            !take_self_change(&mut changes, &uid, t0),
            "a node we never touched is never ours"
        );

        note_self_change(&mut changes, &uid, t0);
        assert!(
            take_self_change(&mut changes, &uid, t0 + 5_000),
            "the echo of our own change is claimed"
        );
        assert!(
            !take_self_change(&mut changes, &uid, t0 + 6_000),
            "and only once, so a later foreign change still applies"
        );

        // A create followed by a revision upload is two changes to one node, and
        // the feed reports both.
        note_self_change(&mut changes, &uid, t0);
        note_self_change(&mut changes, &uid, t0);
        assert!(take_self_change(&mut changes, &uid, t0 + 1));
        assert!(take_self_change(&mut changes, &uid, t0 + 2));
        assert!(!take_self_change(&mut changes, &uid, t0 + 3));

        // Past the window the attribution is a guess, and a wrong guess leaves
        // the user looking at a stale file.
        note_self_change(&mut changes, &uid, t0);
        assert!(!take_self_change(
            &mut changes,
            &uid,
            t0 + SELF_CHANGE_TTL_MS
        ));
        assert!(
            !changes.contains_key(&uid),
            "an expired change is dropped, not left to be re-tested"
        );

        // An echo that never arrives must not accumulate for the life of the
        // daemon; the next recorded change prunes it.
        note_self_change(&mut changes, &uid, t0);
        note_self_change(&mut changes, &other, t0 + SELF_CHANGE_TTL_MS);
        assert_eq!(
            changes.len(),
            1,
            "recording a change prunes the ones whose echo never came"
        );
    }
}
