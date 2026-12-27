//! Folder listings and exact file sizes, as Drive has them merged with what
//! the queue holds and has not sent yet.
//!
//! A kernel adapter keeps its own index of what it has listed (the FUSE
//! adapter interns the nodes as inodes in [`crate::tree`]); this service only
//! answers "what is in folder F" and "what are the exact sizes of these
//! files". Cloud Files asks the first for `FETCH_PLACEHOLDERS` and needs the
//! second before it creates a placeholder, because a placeholder's size is
//! what Explorer shows and what the OS asks the provider to fill.
//!
//! The host supplies what is daemon-wide: the link state, the admission of
//! cold listings, and the bound on a remote call ([`ListingsHost`]).

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use pdfs_drive::{DriveApi, rename_node_to};
use pdfs_store::db::{Db, LANDED_PLACE_TTL_MS, Place};
use proton_drive_rs::proton_sdk::error::ProtonError;
use proton_drive_rs::proton_sdk::ids::NodeUid;
use proton_drive_rs::{Node, NodeKind};
use tracing::{error, warn};

use crate::drain::now_millis;
use crate::nodes::{node_visible, overlay_queued};
use crate::writes::WriteState;

/// How many files one exact-size fetch asks Drive about at once.
///
/// Matches the SDK's own `MAX_BATCH_COUNT`, so a chunk is exactly one request:
/// smaller would add round trips, larger would be split anyway and delay the
/// callers waiting on one file of it (`docs/BUGS.md` B14).
pub const SIZE_CHUNK: usize = 150;

/// Why a listing could not be had.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListError {
    /// Drive could not be reached, or the session is gone. The caller can
    /// serve what the DB knows instead.
    Offline,
    /// Drive answered with an error.
    Failed,
}

/// What [`Listings`] needs from the daemon around it.
pub trait ListingsHost: Clone + Send + Sync + 'static {
    /// Held while a cold listing asks Drive, so the daemon can count them.
    type Admission: Send;

    /// Whether the daemon believes Drive is reachable.
    fn is_online(&self) -> bool;
    /// Report a failed remote call; returns whether it failed for want of a
    /// network or a session, in which case the daemon is now offline.
    fn lost_link(&self, error: &ProtonError, what: &str) -> bool;
    /// Wait for the daemon's admission of a cold listing.
    fn admit_listing(&self) -> impl Future<Output = Self::Admission> + Send;
    /// Run a remote call, giving up after `limit` or when the system goes to
    /// sleep, with a network error either way.
    fn bounded<T: Send>(
        &self,
        limit: Duration,
        call: impl Future<Output = Result<T, ProtonError>> + Send,
    ) -> impl Future<Output = Result<T, ProtonError>> + Send;
}

/// A folder's listing as Drive answered it.
pub struct Fetched {
    /// Every child Drive listed, visible or not. A shared folder's listing is
    /// published against this, so a child that went is told from one hidden.
    pub listed: Vec<NodeUid>,
    /// The children to show: with the queue laid over for a folder of the
    /// account's own, the optimistic size of a queued write, and without the
    /// trashed, the hidden and the names a local file system cannot hold.
    /// A file's size is provisional (`claimed_size: None`) until
    /// [`Listings::sizes`] fills it in.
    pub nodes: Vec<Node>,
}

/// The listing service. Built per call by its host; holds no state of its own.
pub struct Listings<H> {
    drive: Arc<dyn DriveApi>,
    db: Arc<Db>,
    writes: WriteState,
    rt: tokio::runtime::Handle,
    host: H,
}

impl<H: Clone> Clone for Listings<H> {
    fn clone(&self) -> Self {
        Self {
            drive: self.drive.clone(),
            db: self.db.clone(),
            writes: self.writes.clone(),
            rt: self.rt.clone(),
            host: self.host.clone(),
        }
    }
}

/// Whether a file node carries only the provisional size of a cheap listing.
pub fn size_is_provisional(node: &Node) -> bool {
    matches!(
        &node.kind,
        NodeKind::File {
            claimed_size: None,
            ..
        }
    )
}

impl<H: ListingsHost> Listings<H> {
    pub fn new(
        drive: Arc<dyn DriveApi>,
        db: Arc<Db>,
        writes: WriteState,
        rt: tokio::runtime::Handle,
        host: H,
    ) -> Self {
        Self {
            drive,
            db,
            writes,
            rt,
            host,
        }
    }

    /// Lay what this mount knows over a listing ([`WriteState::stamp_listed`]).
    pub fn stamp_pending_sizes(&self, nodes: &mut [Node]) {
        self.writes.stamp_listed(nodes);
    }

    /// Ask Drive for `folder`'s children. For a folder of the account's own
    /// (`own`), what the queue made, moved in or moved away is laid over
    /// Drive's answer, which shows none of it until it lands (B132).
    ///
    /// Files come back from the cheap enumeration, which skips unlocking each
    /// file's node key (an S2K derivation per file, ~74% of a cold listing's
    /// cost, B12), so their sizes are provisional.
    pub fn fetch(&self, folder: &NodeUid, own: bool) -> Result<Fetched, ListError> {
        // What is queued before Drive is asked: a create that lands while the
        // listing is on the wire is in neither Drive's answer nor the queue
        // read after it (`docs/BUGS.md` B166). A move away that lands is still
        // in Drive's answer, and no longer in the queue read after it (B339).
        let queued_before = own.then(|| self.db.queued_children(folder).ok()).flatten();
        // The admission covers the two calls to Drive.
        let admitted = self.rt.block_on(self.host.admit_listing());
        let listed = self
            .rt
            .block_on(self.drive.enumerate_folder_children_node_uids(folder))
            .map_err(|e| self.failed(&e, folder, "enumerate folder children failed"))?;
        let mut nodes = self
            .rt
            .block_on(self.drive.enumerate_nodes_light(&listed))
            .map_err(|e| self.failed(&e, folder, "enumerate nodes failed"))?;
        drop(admitted);
        if own {
            self.catch_up(folder, &mut nodes);
            self.drop_withdrawn(folder, &mut nodes);
            match self.db.queued_children(folder) {
                Ok((mut queued, mut gone)) => {
                    if let Some((before, gone_before)) = queued_before {
                        queued.extend(self.landed_meanwhile(folder, before, &queued));
                        gone.extend(self.moved_meanwhile(folder, gone_before, &gone));
                    }
                    overlay_queued(&mut nodes, queued, &gone);
                }
                Err(e) => warn!(%folder, error = %e, "db queued_children failed"),
            }
        }
        self.stamp_pending_sizes(&mut nodes);
        let hidden = self.writes.hidden();
        nodes.retain(|node| node_visible(node, folder, &hidden));
        // A test drive's hook for the moment a listing is taken; a no-op
        // otherwise.
        self.drive.listed(folder);
        Ok(Fetched { listed, nodes })
    }

    /// The children the DB knows under `folder`, with the optimistic size of
    /// a queued write: what a listing falls back on without a link.
    pub fn known(&self, folder: &NodeUid) -> Result<Vec<Node>, ListError> {
        let mut nodes = self.db.known_children(folder).map_err(|e| {
            warn!(%folder, error = %e, "db known_children failed");
            ListError::Failed
        })?;
        self.stamp_pending_sizes(&mut nodes);
        Ok(nodes)
    }

    /// Lay over Drive's answer for `folder` what this mount changed there in
    /// the last minute, where the answer is from before it: a node made or
    /// moved in is missing from it, one renamed has the old name, one moved
    /// out is still there. Drive's listing can be some seconds behind the
    /// change it has already answered, and a folder read then, as after a
    /// refresh or a restart, kept showing it so (`docs/BUGS.md` B427). One
    /// trashed is known to the running daemon ([`WriteState::hidden`]), and
    /// from here after a restart.
    ///
    /// Only what those changes explain is corrected. A node at a place they
    /// did not put it, or whose row is gone or elsewhere by now, was changed
    /// by someone since, and is left as Drive lists it.
    fn catch_up(&self, folder: &NodeUid, nodes: &mut Vec<Node>) {
        let here = folder.to_string();
        let landed = match self
            .db
            .landed_places(&here, now_millis() - LANDED_PLACE_TTL_MS)
        {
            Ok(landed) => landed,
            Err(e) => {
                warn!(%folder, error = %e, "db landed_places failed");
                return;
            }
        };
        if landed.is_empty() {
            return;
        }
        let at: HashMap<String, usize> = nodes
            .iter()
            .enumerate()
            .map(|(i, node)| (node.uid.to_string(), i))
            .collect();
        let mut left = HashSet::new();
        for places in landed {
            let (parent, name) = &places.now;
            let Some(&i) = at.get(&places.uid) else {
                if *parent != here {
                    continue;
                }
                match self.db.node_by_uid(&places.uid) {
                    Ok(Some(node)) if node.parent_uid.as_ref() == Some(folder) => nodes.push(node),
                    Ok(_) => {}
                    Err(e) => warn!(%folder, error = %e, "db node_by_uid failed"),
                }
                continue;
            };
            let listed = (&here, &nodes[i].name);
            let is = |place: &Place| listed == (&place.0, &place.1);
            if is(&places.now) || !places.before.iter().any(is) {
                continue;
            }
            if *parent == here {
                rename_node_to(&mut nodes[i], name);
            } else {
                left.insert(places.uid);
            }
        }
        if !left.is_empty() {
            nodes.retain(|node| !left.contains(&node.uid.to_string()));
        }
    }

    /// Leave out of Drive's answer for `folder` what a queued trash takes
    /// away: a node it names by uid, and a node nothing here knows under a
    /// name a withdrawn create holds.
    ///
    /// A file deleted while its create was on the wire is on Drive before the
    /// create's answer arrives and the drain hides it. A listing taken in
    /// between listed the deleted file again (`docs/BUGS.md` B343). Read
    /// before [`WriteState::hidden`]: the trash holds the name until the
    /// answer lands, the uid until it is retired, and the node is hidden
    /// before then.
    fn drop_withdrawn(&self, folder: &NodeUid, nodes: &mut Vec<Node>) {
        let (names, uids) = match self.db.queued_trashes_in(&folder.to_string()) {
            Ok(found) => found,
            Err(e) => {
                warn!(%folder, error = %e, "db queued_trashes_in failed");
                return;
            }
        };
        if names.is_empty() && uids.is_empty() {
            return;
        }
        nodes.retain(|node| {
            let uid = node.uid.to_string();
            if uids.contains(&uid) {
                return false;
            }
            if !names.contains(&node.name) {
                return true;
            }
            // Known here, it is not the withdrawn create's node.
            matches!(self.db.node_by_uid(&uid), Ok(Some(_)))
        });
    }

    /// The nodes of `before`, queued in `folder` when its listing was asked
    /// of Drive, that are no longer queued in `after`, as the DB has them now.
    ///
    /// Their create landed while the listing was on the wire, after Drive took
    /// it, and so is in neither. One unlinked or moved away meanwhile is not
    /// under the folder by that name any more and stays out.
    fn landed_meanwhile(&self, folder: &NodeUid, before: Vec<Node>, after: &[Node]) -> Vec<Node> {
        let still: HashSet<&str> = after.iter().map(|node| node.name.as_str()).collect();
        let landed: HashSet<String> = before
            .into_iter()
            .map(|node| node.name)
            .filter(|name| !still.contains(name.as_str()))
            .collect();
        if landed.is_empty() {
            return Vec::new();
        }
        match self.db.known_children(folder) {
            Ok(known) => known
                .into_iter()
                .filter(|node| landed.contains(&node.name))
                .collect(),
            Err(e) => {
                warn!(%folder, error = %e, "db known_children failed");
                Vec::new()
            }
        }
    }

    /// The uids of `before`, queued away from `folder` when its listing was
    /// asked of Drive, that are no longer queued in `after` and that the DB
    /// has somewhere else now.
    ///
    /// Their move landed while the listing was on the wire, after Drive took
    /// it, so Drive's answer still has them here and the queue no longer says
    /// they left. One moved back meanwhile is here in the DB, and stays.
    fn moved_meanwhile(
        &self,
        folder: &NodeUid,
        before: HashSet<String>,
        after: &HashSet<String>,
    ) -> Vec<String> {
        before
            .into_iter()
            .filter(|uid| !after.contains(uid))
            .filter(|uid| match self.db.node_by_uid(uid) {
                Ok(row) => row.is_none_or(|node| node.parent_uid.as_ref() != Some(folder)),
                Err(e) => {
                    warn!(%folder, error = %e, "db node_by_uid failed");
                    false
                }
            })
            .collect()
    }

    /// The nodes of `uids` with their exact sizes, asked of Drive in one call
    /// bounded by `limit`, with the optimistic size of a queued write laid
    /// over. The caller reports a failure, and decides what a provisional
    /// size means for it.
    pub fn sizes(&self, uids: &[NodeUid], limit: Duration) -> Result<Vec<Node>, ProtonError> {
        let result = self
            .rt
            .block_on(self.host.bounded(limit, self.drive.enumerate_nodes(uids)));
        let mut nodes = result?;
        self.stamp_pending_sizes(&mut nodes);
        Ok(nodes)
    }

    /// `folder`'s listing with every file's exact size: [`Listings::fetch`],
    /// then [`Listings::sizes`] in chunks of [`SIZE_CHUNK`] for each file
    /// the cheap enumeration left provisional. What a placeholder is made
    /// from, where a size cannot be corrected later without a round trip.
    pub fn fetch_exact(
        &self,
        folder: &NodeUid,
        own: bool,
        limit: Duration,
    ) -> Result<Fetched, ListError> {
        let mut fetched = self.fetch(folder, own)?;
        let provisional: Vec<NodeUid> = fetched
            .nodes
            .iter()
            .filter(|node| size_is_provisional(node))
            .map(|node| node.uid.clone())
            .collect();
        for chunk in provisional.chunks(SIZE_CHUNK) {
            let sized = self.sizes(chunk, limit).map_err(|e| {
                if self.host.lost_link(&e, "fetch file sizes") {
                    ListError::Offline
                } else {
                    warn!(%folder, error = %e, "fetching file sizes failed");
                    ListError::Failed
                }
            })?;
            for node in sized {
                if let Some(slot) = fetched.nodes.iter_mut().find(|n| n.uid == node.uid) {
                    *slot = node;
                }
            }
        }
        Ok(fetched)
    }

    /// Map a failed listing call: [`ListError::Offline`] when it failed for
    /// want of a link, which the caller answers from the DB.
    fn failed(&self, e: &ProtonError, folder: &NodeUid, what: &str) -> ListError {
        if self.host.lost_link(e, "list folder") {
            return ListError::Offline;
        }
        error!(%folder, error = %e, "{what}");
        ListError::Failed
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    use pdfs_drive::sim::fake_drive::{FakeClient, FakeDrive, Faults};
    use pdfs_store::db::{OP_CREATE, OP_TRASH, PendingOp};
    use proton_drive_rs::proton_sdk::ids::{LinkId, VolumeId};

    use super::*;
    use crate::open::PendingRevision;
    use pdfs_store::cache::StagedWrite;

    struct TempDir(PathBuf);
    impl TempDir {
        fn new() -> Self {
            static N: AtomicU64 = AtomicU64::new(0);
            let p = std::env::temp_dir().join(format!(
                "pdfs-listings-{}-{}",
                std::process::id(),
                N.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = std::fs::remove_dir_all(&p);
            std::fs::create_dir_all(&p).unwrap();
            TempDir(p)
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Online until the fake Drive drops the link; a lost link is any
    /// network error.
    #[derive(Clone)]
    struct Host;

    impl ListingsHost for Host {
        type Admission = ();
        fn is_online(&self) -> bool {
            true
        }
        fn lost_link(&self, error: &ProtonError, _what: &str) -> bool {
            pdfs_drive::is_network_error(error)
        }
        async fn admit_listing(&self) {}
        async fn bounded<T: Send>(
            &self,
            limit: Duration,
            call: impl Future<Output = Result<T, ProtonError>> + Send,
        ) -> Result<T, ProtonError> {
            tokio::time::timeout(limit, call)
                .await
                .expect("the fake Drive answers in time")
        }
    }

    struct Fixture {
        _dir: TempDir,
        _rt: tokio::runtime::Runtime,
        drive: Arc<FakeDrive>,
        client: FakeClient,
        db: Arc<Db>,
        writes: WriteState,
        listings: Listings<Host>,
        folder: NodeUid,
    }

    /// A folder `docs` on Drive with two files, and its row in the DB.
    fn fixture() -> Fixture {
        let dir = TempDir::new();
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let drive = FakeDrive::new();
        let folder = drive.device().mkdir("docs");
        drive.device().write("docs/a.txt", b"alpha");
        drive.device().write("docs/b.txt", &[7u8; 3000]);
        let client = drive.client(11, Faults::none());
        let db = Arc::new(Db::open(&dir.0.join("cache.db")).unwrap());
        let node = rt
            .block_on(DriveApi::get_node(&client, &folder))
            .unwrap()
            .expect("the folder exists");
        db.upsert_node(&node).unwrap();
        let writes = WriteState::default();
        let listings = Listings::new(
            Arc::new(client.clone()),
            db.clone(),
            writes.clone(),
            rt.handle().clone(),
            Host,
        );
        Fixture {
            _dir: dir,
            _rt: rt,
            drive,
            client,
            db,
            writes,
            listings,
            folder,
        }
    }

    fn names(nodes: &[Node]) -> Vec<&str> {
        let mut names: Vec<&str> = nodes.iter().map(|n| n.name.as_str()).collect();
        names.sort();
        names
    }

    fn size(node: &Node) -> Option<i64> {
        match &node.kind {
            NodeKind::File { claimed_size, .. } => *claimed_size,
            _ => None,
        }
    }

    impl Fixture {
        /// Queue the create of `name` in the folder, as the mount does: a row
        /// under a stand-in uid and a pending op. Drive knows nothing of it.
        fn queue_create(&self, name: &str) -> NodeUid {
            let template = self
                ._rt
                .block_on(DriveApi::get_node(
                    &self.client,
                    &self.drive.lookup("docs/a.txt").unwrap(),
                ))
                .unwrap()
                .unwrap();
            let stand_in = NodeUid::new(VolumeId::from("local"), LinkId::from(name));
            let mut node = template;
            node.uid = stand_in.clone();
            node.name = name.to_string();
            self.db.upsert_node(&node).unwrap();
            self.db
                .enqueue_op(&PendingOp {
                    id: 0,
                    kind: OP_CREATE.to_string(),
                    uid: stand_in.to_string(),
                    parent_uid: Some(self.folder.to_string()),
                    name: Some(name.to_string()),
                    blob_path: None,
                    meta_json: None,
                    created_at: 1,
                    attempts: 0,
                    last_error: None,
                    next_attempt_at: 0,
                })
                .unwrap();
            stand_in
        }
    }

    #[test]
    fn a_folder_lists_what_drive_holds_with_provisional_sizes() {
        let f = fixture();
        let fetched = f.listings.fetch(&f.folder, true).unwrap();
        assert_eq!(names(&fetched.nodes), ["a.txt", "b.txt"]);
        assert_eq!(fetched.listed.len(), 2);
        assert!(fetched.nodes.iter().all(size_is_provisional));
    }

    /// Another device moved a file on after this mount renamed it. The listing
    /// has it at a place this mount did not put it, and is right (B427).
    #[test]
    fn a_node_changed_elsewhere_since_is_left_as_drive_lists_it() {
        let f = fixture();
        let uid = f.drive.lookup("docs/a.txt").unwrap();
        let rename = |to: &str| {
            let meta = pdfs_store::db::RenameMeta {
                original_parent_uid: f.folder.to_string(),
                original_name: Some("before.txt".into()),
            };
            let id =
                f.db.enqueue_op(&PendingOp {
                    id: 0,
                    kind: pdfs_store::db::OP_RENAME.to_string(),
                    uid: uid.to_string(),
                    parent_uid: Some(f.folder.to_string()),
                    name: Some(to.to_string()),
                    blob_path: None,
                    meta_json: Some(serde_json::to_string(&meta).unwrap()),
                    created_at: 1,
                    attempts: 0,
                    last_error: None,
                    next_attempt_at: 0,
                })
                .unwrap();
            f.db.finish_rename(id.0, &f.folder.to_string(), to).unwrap();
        };
        let listed = || {
            let fetched = f.listings.fetch(&f.folder, true).unwrap();
            names(&fetched.nodes).join(" ")
        };
        rename("ours.txt");
        assert_eq!(listed(), "a.txt b.txt", "a.txt is theirs");
        // Drive still has the name from before the rename.
        f.drive.device().rename("docs/a.txt", "before.txt");
        assert_eq!(listed(), "b.txt ours.txt");
    }

    #[test]
    fn a_pending_create_is_listed_before_drive_has_it() {
        let f = fixture();
        let stand_in = f.queue_create("draft.txt");
        let fetched = f.listings.fetch(&f.folder, true).unwrap();
        assert_eq!(names(&fetched.nodes), ["a.txt", "b.txt", "draft.txt"]);
        assert_eq!(fetched.listed.len(), 2, "Drive does not have it yet");
        assert!(fetched.nodes.iter().any(|n| n.uid == stand_in));
    }

    /// A file deleted while its create was on the wire: Drive made it, and
    /// its answer has not landed yet. A listing taken then leaves it out
    /// (`docs/BUGS.md` B343).
    #[test]
    fn a_withdrawn_create_drive_already_made_is_not_listed() {
        let f = fixture();
        let stand_in = f.queue_create("gone.txt");
        let op = f.db.pending_ops().unwrap()[0].id;
        f.db.record_op_failure(op, "on the wire", 0).unwrap();
        f.drive.device().write("docs/gone.txt", b"made");
        f.db.delete_ops_for_uid(&stand_in.to_string()).unwrap();

        let fetched = f.listings.fetch(&f.folder, true).unwrap();
        assert_eq!(names(&fetched.nodes), ["a.txt", "b.txt"]);
        assert_eq!(fetched.listed.len(), 3, "Drive has it");
    }

    /// Once the answer lands the trash names the node by its real uid, until
    /// it is retired (B343).
    #[test]
    fn a_node_a_queued_trash_takes_is_not_listed() {
        let f = fixture();
        let made = f.drive.device().write("docs/gone.txt", b"made");
        f.db.enqueue_op(&PendingOp {
            id: 0,
            kind: OP_TRASH.to_string(),
            uid: made.to_string(),
            parent_uid: None,
            name: Some("gone.txt".to_string()),
            blob_path: None,
            meta_json: None,
            created_at: 1,
            attempts: 0,
            last_error: None,
            next_attempt_at: 0,
        })
        .unwrap();

        let fetched = f.listings.fetch(&f.folder, true).unwrap();
        assert_eq!(names(&fetched.nodes), ["a.txt", "b.txt"]);
    }

    #[test]
    fn a_shared_folder_is_listed_as_drive_has_it() {
        let f = fixture();
        f.queue_create("draft.txt");
        let fetched = f.listings.fetch(&f.folder, false).unwrap();
        assert_eq!(names(&fetched.nodes), ["a.txt", "b.txt"]);
    }

    #[test]
    fn an_exact_listing_has_every_plaintext_size() {
        let f = fixture();
        let stand_in = f.queue_create("draft.txt");
        f.writes.pending.lock().insert(
            stand_in.clone(),
            PendingRevision {
                path: f._dir.0.join("queued"),
                meta: StagedWrite {
                    uid: stand_in.to_string(),
                    len: 42,
                    base_size: 0,
                    base_mtime: 1,
                    authored: vec![(0, 42)],
                    complete: true,
                    based_on: None,
                    mtime: None,
                },
            },
        );
        let fetched = f
            .listings
            .fetch_exact(&f.folder, true, Duration::from_secs(30))
            .unwrap();
        let by_name = |name: &str| fetched.nodes.iter().find(|n| n.name == name).and_then(size);
        assert_eq!(by_name("a.txt"), Some(5));
        assert_eq!(by_name("b.txt"), Some(3000));
        assert_eq!(by_name("draft.txt"), Some(42), "the queued write's size");
    }

    #[test]
    fn a_lost_link_is_an_offline_listing() {
        let f = fixture();
        f.client.set_online(false);
        assert_eq!(
            f.listings.fetch(&f.folder, true).err(),
            Some(ListError::Offline)
        );
        let known = f.listings.known(&f.folder).unwrap();
        assert!(known.is_empty(), "the DB never saw the folder listed");
    }
}
