//! A host that queues what the services are asked and sends it to Drive, with
//! no daemon around it.
//!
//! [`LocalHost`](crate::headless::LocalHost) keeps a change in the store or in
//! memory and uploads nothing. [`DriveHost`] serves [`Files`](crate::files::Files),
//! [`Namespace`](crate::namespace::Namespace) and the [`Drain`] the way the
//! FUSE daemon does when it works local-first: every create, write, rename and
//! trash is queued in the store, and drain workers ([`DriveHost::start_drain`])
//! send the queue to Drive. The Cloud Files adapter's tests run on it, so what
//! they write lands on the fake Drive (`docs/development/windows.md`, gap 6).
//!
//! What a daemon adds is left out: the link is a flag the caller sets, there
//! are no thumbnails, no recovery after an unclean stop, and the access a node has is what the tree and the store record. The Windows
//! daemon (step 8) brings its own host for those.

use std::fs::File;
use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use futures::StreamExt as _;
use pdfs_core::control::{ActivityEntry, ActivityKind};
use pdfs_core::lifecycle::ServiceBoard;
use pdfs_core::lockrank::Ranked;
use pdfs_core::timestamp::now_secs;
use pdfs_core::transfers::TransferRegistry;
use pdfs_core::{CoreError, CoreResult};
use pdfs_drive::{DriveApi, is_network_error};
use pdfs_store::cache::ContentCache;
use pdfs_store::db::{Db, OP_TRASH};
use proton_drive_rs::proton_sdk::api::ResponseCode;
use proton_drive_rs::proton_sdk::error::{ProtonApiError, ProtonError};
use proton_drive_rs::proton_sdk::ids::{DriveEventId, NodeUid};
use proton_drive_rs::{DriveEvent, Node, NodeMoveItem, Thumbnail};
use tokio::runtime::Handle;
use tracing::{debug, warn};

use crate::drain::commit::QueueError;
use crate::drain::{Drain, DrainHost, DrainState, WriteAuthority, write_authority_of};
use crate::files::FilesHost;
use crate::headless::HostError;
use crate::ids::is_local_uid;
use crate::namespace::NamespaceHost;
use crate::nodes::is_unrevised;
use crate::open::{Intervals, WriteHandle};
use crate::pio::FileExt as _;
use crate::reads::{ReadState, Reads, ReadsHost};
use crate::revisions::{Revisions, RevisionsHost};
use crate::trash::{Trash, TrashHost, TrashState};
use crate::tree::{NodeError, State, StateGuard};
use crate::writes::WriteState;

/// How long a call the drain waits on may go without an answer.
const CALL_TIMEOUT: Duration = Duration::from_secs(20);

/// The slowest upload, in bytes per second, that still counts as a link.
const SLOWEST_UPLOAD: u64 = 64 * 1024;

/// How much of a closing file's gaps may be filled from the cache.
const CACHED_FILL_BUDGET: u64 = 64 * 1024 * 1024;

/// How long to wait before asking again for a node Drive has just made and
/// does not list yet.
const READ_BACK_DELAYS: [Duration; 2] = [Duration::from_millis(250), Duration::from_secs(1)];

/// Whether Drive can be reached, as the caller says, and the limits its reads
/// count toward.
#[derive(Clone)]
struct Link {
    online: Arc<AtomicBool>,
    transfers: Arc<TransferRegistry>,
}

impl ReadsHost for Link {
    fn is_online(&self) -> bool {
        self.online.load(Ordering::Acquire)
    }

    fn wait_online(&self, _budget: Duration) -> bool {
        self.is_online()
    }

    fn lost_link(&self, error: &ProtonError, what: &str) -> bool {
        lost_link(error, what)
    }

    fn no_answer(&self, what: &str, waited: Duration) {
        warn!(what, ?waited, "Drive gave no answer in time");
    }

    fn going_to_sleep(&self) -> bool {
        false
    }

    fn sleep_entered(&self) -> impl Future<Output = ()> + Send {
        std::future::pending()
    }

    fn landed_uid(&self, _uid: &NodeUid) -> Option<NodeUid> {
        None
    }

    fn transfers(&self) -> Option<&TransferRegistry> {
        Some(&self.transfers)
    }
}

/// How long an upload of `len` bytes may take while `sharing` uploads share a
/// cap of `cap` bytes per second (0 for none). Under a low cap, a fixed rate
/// would end every attempt at a large file before its last byte.
fn upload_time(len: u64, cap: u64, sharing: u64) -> Duration {
    let slowest = match cap {
        0 => SLOWEST_UPLOAD,
        cap => SLOWEST_UPLOAD.min((cap / sharing.max(1)).max(1)),
    };
    CALL_TIMEOUT + Duration::from_secs(len / slowest)
}

fn lost_link(error: &ProtonError, what: &str) -> bool {
    let lost = is_network_error(error);
    if lost {
        warn!(%error, what, "Drive could not be reached");
    }
    lost
}

/// The error a call reports when it runs past `limit` without an answer.
fn no_answer(limit: Duration) -> ProtonError {
    ProtonError::Api(ProtonApiError {
        code: ResponseCode::RequestTimeout,
        http_status: 408,
        message: format!("no answer within {}s", limit.as_secs()),
        details: None,
    })
}

async fn within<T>(
    limit: Duration,
    call: impl Future<Output = Result<T, ProtonError>>,
) -> Result<T, ProtonError> {
    tokio::time::timeout(limit, call)
        .await
        .unwrap_or_else(|_| Err(no_answer(limit)))
}

struct Inner {
    drive: Arc<dyn DriveApi>,
    rt: Handle,
    tree: Arc<Ranked<State>>,
    db: Arc<Db>,
    cache: Arc<ContentCache>,
    writes: WriteState,
    read_state: ReadState,
    reads: Reads<Link>,
    drain: DrainState,
    transfers: Arc<TransferRegistry>,
    /// How many drain workers were started.
    workers: AtomicUsize,
    link: Link,
    trash: TrashState,
    jobs: ServiceBoard,
    stopping: AtomicBool,
    root: NodeUid,
}

/// The host that queues every change in the store and drains it to Drive.
///
/// Clones share one host. Serve [`Files`](crate::files::Files) and
/// [`Namespace`](crate::namespace::Namespace) with a clone, over the same
/// tree, store, cache and [`WriteState`], and start the drain with
/// [`DriveHost::start_drain`].
#[derive(Clone)]
pub struct DriveHost(Arc<Inner>);

impl DriveHost {
    /// A host over `tree`, whose root is the Drive folder `root`. `rt` runs
    /// the calls to `drive`; nothing may block on it from one of its own
    /// workers.
    pub fn new(
        drive: Arc<dyn DriveApi>,
        rt: Handle,
        tree: Arc<Ranked<State>>,
        db: Arc<Db>,
        cache: Arc<ContentCache>,
        writes: WriteState,
        root: NodeUid,
    ) -> Self {
        let transfers = TransferRegistry::new();
        let link = Link {
            online: Arc::new(AtomicBool::new(true)),
            transfers: transfers.clone(),
        };
        let read_state = ReadState::default();
        let reads = Reads::new(
            read_state.clone(),
            drive.clone(),
            cache.clone(),
            writes.clone(),
            rt.clone(),
            link.clone(),
        );
        DriveHost(Arc::new(Inner {
            drive,
            rt,
            tree,
            db,
            cache,
            writes,
            read_state,
            reads,
            drain: DrainState::default(),
            transfers,
            workers: AtomicUsize::new(1),
            link,
            trash: TrashState::default(),
            jobs: ServiceBoard::default(),
            stopping: AtomicBool::new(false),
            root,
        }))
    }

    /// The drain over this host.
    pub fn drain(&self) -> Drain<'_, DriveHost> {
        Drain {
            host: self,
            drive: &*self.0.drive,
            db: &self.0.db,
            cache: &self.0.cache,
            tree: &self.0.tree,
            writes: &self.0.writes,
            reads: &self.0.read_state,
            state: &self.0.drain,
            transfers: &self.0.transfers,
        }
    }

    /// What is being uploaded and downloaded, and the bandwidth limits. Give it
    /// to whatever else moves bytes, so the limits hold for all of it.
    pub fn transfers(&self) -> &Arc<TransferRegistry> {
        &self.0.transfers
    }

    /// Drive's trash, over this host.
    pub fn trash(&self) -> Trash {
        Trash::new(
            self.0.drive.clone(),
            self.0.rt.clone(),
            self.0.db.clone(),
            self.0.jobs.clone(),
            self.0.writes.clone(),
            self.0.trash.clone(),
            Arc::new(self.clone()),
        )
    }

    /// The versions of a file, over this host.
    pub fn revisions(&self) -> Revisions {
        Revisions::new(
            self.0.drive.clone(),
            self.0.rt.clone(),
            self.0.transfers.clone(),
            Arc::new(self.clone()),
        )
    }

    /// Say whether Drive can be reached. Offline, the drain claims nothing and
    /// every change waits in the queue; back online, it goes on at once.
    pub fn set_online(&self, online: bool) {
        self.0.link.online.store(online, Ordering::Release);
        if online {
            self.drain().wake();
        }
    }

    /// Start `workers` drain workers (at least one). They run until the
    /// returned handle is dropped, which lets each finish the op it has.
    pub fn start_drain(&self, workers: usize) -> DrainWorkers {
        self.0.stopping.store(false, Ordering::Release);
        let workers = workers.max(1);
        self.0.workers.store(workers, Ordering::Relaxed);
        let threads = (0..workers)
            .map(|n| {
                let host = self.clone();
                std::thread::Builder::new()
                    .name(format!("drain-{n}"))
                    .spawn(move || host.drain().run_pending_drain(n == 0))
                    .expect("spawn a drain worker")
            })
            .collect();
        DrainWorkers {
            host: self.clone(),
            threads,
        }
    }

    /// Wait until no op is left in the queue, for at most `limit`. Returns
    /// whether the queue is empty. An op parked behind an open handle counts.
    pub fn wait_drained(&self, limit: Duration) -> bool {
        let deadline = Instant::now() + limit;
        loop {
            match self.0.db.pending_ops() {
                Ok(ops) if ops.is_empty() => return true,
                Ok(_) => {}
                Err(error) => warn!(%error, "reading the queue failed"),
            }
            if Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Drop the SDK's copy of `uid` after a change to it, so the next call
    /// does not send its old name hash.
    fn forget_sdk_node(&self, uid: &NodeUid) {
        let changed = DriveEvent::NodeUpdated {
            id: DriveEventId::from("pdfs-local-change"),
            node_uid: uid.clone(),
            parent_node_uid: None,
            is_trashed: false,
            is_shared: false,
        };
        if let Err(error) =
            self.block_on_bounded(self.0.drive.invalidate_caches_for_event(&changed))
        {
            debug!(%uid, %error, "could not drop the SDK's cached node");
        }
    }

    fn require_uid(&self, uid: &NodeUid) -> Result<(), HostError> {
        self.drain()
            .require_uid_writable(uid)
            .map_err(queue_failure)
    }
}

/// The drain workers of a [`DriveHost`]. Dropping the handle stops them.
pub struct DrainWorkers {
    host: DriveHost,
    threads: Vec<JoinHandle<()>>,
}

impl Drop for DrainWorkers {
    fn drop(&mut self) {
        self.host.0.stopping.store(true, Ordering::Release);
        self.host.drain().wake();
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}

/// What a refused or failed queue change is for the services.
fn queue_failure(error: QueueError) -> HostError {
    match error {
        QueueError::NotWritable => HostError::Denied,
        QueueError::NotFound => HostError::NotFound,
        QueueError::DiskFull | QueueError::IsDir | QueueError::Io => HostError::Io,
    }
}

fn node_failure(error: NodeError) -> HostError {
    match error {
        NodeError::NotFound => HostError::NotFound,
        NodeError::NotWritable => HostError::Denied,
    }
}

impl TrashHost for DriveHost {
    fn invalidate_listings_of(&self, parents: &[NodeUid]) {
        let mut st = StateGuard::new(self.0.tree.lock(), &self.0.db);
        for parent in parents {
            if let Some(&ino) = st.by_uid.get(parent) {
                st.invalidate_listing(ino);
            }
        }
    }

    fn drop_local(&self, uids: &[NodeUid]) {
        {
            let mut st = StateGuard::new(self.0.tree.lock(), &self.0.db);
            for uid in uids {
                st.forget(uid);
            }
        }
        for uid in uids {
            self.0.cache.evict(uid);
            self.0.read_state.evict(uid);
        }
    }

    fn changed(&self) {}
}

impl RevisionsHost for DriveHost {
    fn require_writable(&self, uid: &NodeUid, what: &str) -> CoreResult<()> {
        self.require_uid(uid)
            .map_err(|_| CoreError::denied(format!("{what}: not allowed")))
    }

    fn content_replaced(&self, uid: &NodeUid) {
        // A restore may bring back the very revision an upload of ours
        // replaced, which a listing would otherwise take for a late one
        // (`docs/BUGS.md` B334).
        self.0.writes.forget_sealed(uid);
        self.0.cache.evict(uid);
        self.0.read_state.evict(uid);
        let mut st = StateGuard::new(self.0.tree.lock(), &self.0.db);
        let parent = st
            .by_uid
            .get(uid)
            .and_then(|ino| st.entries.get(ino))
            .map(|entry| entry.parent);
        if let Some(parent) = parent {
            st.invalidate_listing(parent);
        }
    }

    fn log_activity(&self, kind: ActivityKind, target: String, detail: String, ok: bool) {
        DrainHost::log_activity(self, kind, target, detail, ok);
    }
}

impl DrainHost for DriveHost {
    fn block_on_bounded<T>(
        &self,
        call: impl Future<Output = Result<T, ProtonError>>,
    ) -> Result<T, ProtonError> {
        self.0.rt.block_on(within(CALL_TIMEOUT, call))
    }

    fn block_on_within<T>(
        &self,
        limit: Duration,
        call: impl Future<Output = Result<T, ProtonError>>,
    ) -> Result<T, ProtonError> {
        self.0.rt.block_on(within(limit, call))
    }

    fn is_online(&self) -> bool {
        self.0.link.is_online()
    }

    fn lost_link(&self, error: &ProtonError, what: &str) -> bool {
        lost_link(error, what)
    }

    fn sync_paused(&self) -> bool {
        false
    }

    fn log_activity(
        &self,
        kind: ActivityKind,
        target: impl Into<String>,
        detail: impl std::fmt::Display,
        ok: bool,
    ) {
        let target = target.into();
        debug!(?kind, target, %detail, ok, "activity");
        let entry = ActivityEntry {
            time: now_secs(),
            kind,
            target,
            detail: detail.to_string(),
            ok,
        };
        if let Err(error) = self.0.db.activity_add(&entry) {
            warn!(%error, "could not record activity");
        }
    }

    fn access_changed(&self, _inos: &[u64]) {}

    fn entry_gone(&self, _parent: u64, _name: &str) {}

    fn thumbnails(&self, _blob: &std::path::Path, _name: &str) -> Vec<Thumbnail> {
        Vec::new()
    }

    fn idle_recovery(&self, _online: bool) {}

    fn rename_remote(&self, uid: &NodeUid, name: &str) -> Result<(), ProtonError> {
        let media_type = self.0.tree.lock().media_type_renamed(uid, name);
        let rename = self.0.drive.rename_node(uid, name, media_type.as_deref());
        let renamed = self.block_on_bounded(rename);
        self.forget_sdk_node(uid);
        renamed
    }

    fn move_rename_remote(
        &self,
        uid: &NodeUid,
        parent: &NodeUid,
        target_name: Option<&str>,
    ) -> Result<(), ProtonError> {
        let item = NodeMoveItem {
            uid: uid.clone(),
            target_name: target_name.map(str::to_string),
            new_media_type: target_name
                .and_then(|name| self.0.tree.lock().media_type_renamed(uid, name)),
        };
        let moved = self.block_on_bounded(async {
            let moves = self
                .0
                .drive
                .move_nodes_streaming(vec![item], parent.clone());
            match std::pin::pin!(moves).next().await {
                Some(Ok((_, outcome))) => outcome,
                Some(Err(error)) => Err(error),
                None => Err(ProtonError::invalid_operation(format!(
                    "move of {uid} reported no outcome"
                ))),
            }
        });
        self.forget_sdk_node(uid);
        moved
    }

    fn conflict_name(&self, name: &str, stamp: i64) -> String {
        let path = std::path::Path::new(name);
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or(name);
        match path.extension().and_then(|s| s.to_str()) {
            Some(ext) => format!("{stem} (sync-conflict {stamp}).{ext}"),
            None => format!("{stem} (sync-conflict {stamp})"),
        }
    }

    fn read_back(&self, uid: &NodeUid) -> Result<Node, Box<dyn std::error::Error>> {
        let mut delays = READ_BACK_DELAYS.iter();
        loop {
            match self.drain().fetch_node_remote(uid)? {
                Some(node) if !is_unrevised(&node) => return Ok(node),
                _ => match delays.next() {
                    Some(delay) => std::thread::sleep(*delay),
                    None => return Err(format!("Drive does not list {uid}").into()),
                },
            }
        }
    }

    fn root_uid(&self) -> Option<NodeUid> {
        Some(self.0.root.clone())
    }

    fn upload_limit(&self, len: u64) -> Duration {
        let workers = self.0.workers.load(Ordering::Relaxed) as u64;
        upload_time(len, self.0.transfers.upload_cap(), workers)
    }

    fn fill_gaps(
        &self,
        uid: &NodeUid,
        file: &File,
        len: u64,
        base_mtime: i64,
        base_size: u64,
        written: &Intervals,
    ) -> Result<(), Box<dyn std::error::Error>> {
        file.set_len(len)?;
        for (start, end, authored) in written.segments(0, len) {
            let end = end.min(base_size);
            if authored || start >= end {
                continue;
            }
            let bytes = self
                .0
                .reads
                .read_range_remote(uid, base_mtime, base_size, start, end - start, true)
                .map_err(|error| format!("reading the base of {uid} failed: {error:?}"))?;
            file.write_all_at(&bytes, start)?;
        }
        Ok(())
    }

    fn conflict_copy_kept(&self) {}

    fn fill_gaps_cached(
        &self,
        uid: &NodeUid,
        file: &File,
        len: u64,
        base_mtime: i64,
        base_size: u64,
        written: &mut Intervals,
    ) {
        let mut budget = CACHED_FILL_BUDGET;
        for (start, end, authored) in written.clone().segments(0, len) {
            if authored {
                continue;
            }
            let base_end = end.min(base_size);
            if start < base_end {
                let want = base_end - start;
                if want > budget {
                    continue;
                }
                let Some(bytes) = self
                    .0
                    .reads
                    .cached_range(uid, base_mtime, base_size, start, want)
                else {
                    continue;
                };
                if let Err(error) = file.write_all_at(&bytes, start) {
                    warn!(%uid, %error, "cached gap-fill write failed");
                    continue;
                }
                budget -= want;
                written.add(start, base_end);
            }
            // Past the base the resize zeroed the file: those bytes are its
            // content already.
            if end > base_size {
                written.add(start.max(base_size), end);
            }
        }
    }

    fn is_stopping(&self) -> bool {
        self.0.stopping.load(Ordering::Acquire)
    }

    fn write_authority(&self, uid: &NodeUid) -> WriteAuthority {
        let live: Vec<_> = self.drain().tree().access_by_uid(uid).into_iter().collect();
        write_authority_of(&self.0.db, uid, &live)
    }
}

impl FilesHost for DriveHost {
    type Error = HostError;

    fn settle_size(&self, _ino: u64, _uid: &NodeUid) -> Option<u64> {
        None
    }

    fn landed(&self, uid: &NodeUid) -> Option<Node> {
        self.0.drain.landed.lock().get(uid).cloned()
    }

    fn commit(&self, handle: &mut WriteHandle) -> Result<(), HostError> {
        let drain = self.drain();
        drain.follow_landed_create(handle);
        drain.queue_revision(handle).map_err(queue_failure)
    }

    fn discard_unlinked(&self, uid: &NodeUid) {
        // A queued trash still needs the node's row.
        match self.0.db.has_pending_op(&uid.to_string(), OP_TRASH) {
            Ok(false) => {}
            Ok(true) => return,
            Err(error) => {
                warn!(%uid, %error, "queued-trash lookup failed; keeping the unlinked node");
                return;
            }
        }
        let drain = self.drain();
        let withdrawn = drain.pending_blob(uid);
        if drain.discard_queued_ops(uid).is_err() {
            return;
        }
        if let Err(error) = self.0.db.delete_node(uid) {
            warn!(%uid, %error, "deleting an unlinked node failed");
        }
        if let Some(blob) = withdrawn {
            self.0.cache.discard_staged(&blob);
        }
        self.0.cache.evict(uid);
    }
}

impl NamespaceHost for DriveHost {
    type Error = HostError;

    fn require_writable(&self, ino: u64) -> Result<(), HostError> {
        self.0
            .tree
            .lock()
            .require_writable(ino)
            .map_err(node_failure)
    }

    fn require_uid_writable(&self, uid: &NodeUid) -> Result<(), HostError> {
        self.require_uid(uid)
    }

    fn ensure_children(&self, _ino: u64) -> Result<(), HostError> {
        // The adapter lists folders into the tree itself.
        Ok(())
    }

    fn lookup_child(&self, parent: u64, name: &str) -> Result<Option<(u64, NodeUid)>, HostError> {
        let st = self.0.tree.lock();
        Ok(st
            .child(parent, name)
            .map(|(ino, entry)| (ino, entry.uid.clone())))
    }

    fn queue_create(
        &self,
        parent_uid: &NodeUid,
        name: &str,
        folder: bool,
        parked: bool,
    ) -> Result<Node, HostError> {
        self.require_uid(parent_uid)?;
        self.drain()
            .queue_local_node_authorized(parent_uid, name, folder, parked)
            .map_err(|_| HostError::Io)
    }

    fn access_changed(&self) {}

    fn drop_queued(&self, uid: &NodeUid, keep_staged: bool) -> Result<(), HostError> {
        let drain = self.drain();
        let dropped = if keep_staged {
            drain.withdraw_queued_ops(uid)
        } else {
            drain.discard_queued_ops(uid)
        };
        dropped.map_err(|_| HostError::Io)
    }

    fn landed_uid(&self, ino: u64) -> Option<NodeUid> {
        self.drain().landed_row_uid(ino)
    }

    fn queue_trash(&self, uid: &NodeUid, name: &str, open: bool) -> Result<(), HostError> {
        self.require_uid(uid)?;
        self.drain()
            .queue_trash_authorized(uid, name, open)
            .map_err(|_| HostError::Io)
    }

    fn remove_replaced(&self, ino: u64, uid: &NodeUid, name: &str) -> Result<(), HostError> {
        let drain = self.drain();
        let open = drain.is_open_anywhere(uid);
        if !is_local_uid(uid) {
            return self.queue_trash(uid, name, open);
        }
        // A create still queued is dropped with its ops; one that landed
        // meanwhile is on Drive, and trashed there like any other.
        let dropped = if open {
            drain.withdraw_queued_ops(uid)
        } else {
            drain.discard_queued_ops(uid)
        };
        dropped.map_err(|_| HostError::Io)?;
        // Asked before the tree lets go: from then on the last close of the
        // file removes the row that says so.
        let landed = drain.landed_row_uid(ino);
        drain.with_tree(|st| {
            st.forget_or_unlink(uid);
        });
        match landed {
            Some(real) => self.queue_trash(&real, name, open),
            None => Ok(()),
        }
    }

    fn restore_replaced(&self, victim: Option<&(u64, NodeUid)>, _parent: &NodeUid, name: &str) {
        // A replaced node is only ever queued for the trash, after the rename
        // that replaces it; nothing went to Drive yet.
        if let Some((_, uid)) = victim
            && is_local_uid(uid)
        {
            warn!(%uid, name, "a rename failed after discarding a queued node it replaced");
        }
    }

    fn queue_rename(
        &self,
        ino: u64,
        uid: &NodeUid,
        old_parent_uid: &NodeUid,
        new_parent_ino: u64,
        new_parent_uid: &NodeUid,
        new_name: &str,
        authorized: bool,
    ) -> Result<(), HostError> {
        if !authorized {
            self.require_uid(uid)?;
            self.require_uid(old_parent_uid)?;
            self.require_uid(new_parent_uid)?;
        }
        self.drain()
            .queue_rename_authorized(
                ino,
                uid,
                old_parent_uid,
                new_parent_ino,
                new_parent_uid,
                new_name,
            )
            .map_err(|_| HostError::Io)
    }

    fn wake_drain(&self) {
        self.drain().wake();
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use pdfs_core::lockrank::Rank;
    use pdfs_drive::sim::fake_drive::{Entry, FakeClient, FakeDrive, Faults};

    use super::*;
    use crate::files::Files;
    use crate::namespace::{Namespace, RenameFlags};
    use pdfs_store::db::{OP_RENAME, PendingOp};

    struct Scratch(std::path::PathBuf);

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// The services over a [`DriveHost`] on a fake Drive, with the drain
    /// not started.
    struct Fixture {
        drive: Arc<FakeDrive>,
        client: FakeClient,
        host: DriveHost,
        files: Files<DriveHost>,
        namespace: Namespace<DriveHost>,
        tree: Arc<Ranked<State>>,
        db: Arc<Db>,
        root: u64,
        _rt: tokio::runtime::Runtime,
        _dir: Scratch,
    }

    const LANDS: Duration = Duration::from_secs(20);

    fn fixture(name: &str, drive: Arc<FakeDrive>) -> Fixture {
        let dir =
            std::env::temp_dir().join(format!("pdfs-standalone-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let dir = Scratch(dir);
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let client = drive.client(3, Faults::none());
        let root_node = rt
            .block_on(DriveApi::get_node(&client, &drive.root()))
            .unwrap()
            .expect("the root exists");
        let db = Arc::new(Db::open(&dir.0.join("cache.db")).unwrap());
        let cache = Arc::new(
            ContentCache::open(dir.0.join("content"), dir.0.join("pins"), 0, db.clone()).unwrap(),
        );
        let tree = Arc::new(Ranked::new(
            Rank::State,
            State::new(db.clone(), HashMap::new()),
        ));
        let root = {
            let mut st = StateGuard::new(tree.lock(), &db);
            let ino = st.install_root(root_node);
            st.children.insert(ino, Vec::new().into());
            ino
        };
        let writes = WriteState::default();
        let host = DriveHost::new(
            Arc::new(client.clone()),
            rt.handle().clone(),
            tree.clone(),
            db.clone(),
            cache.clone(),
            writes.clone(),
            drive.root(),
        );
        Fixture {
            files: Files::new(
                tree.clone(),
                db.clone(),
                cache.clone(),
                writes,
                host.clone(),
            ),
            namespace: Namespace::new(tree.clone(), db.clone(), cache, host.clone()),
            drive,
            client,
            host,
            tree,
            db,
            root,
            _rt: rt,
            _dir: dir,
        }
    }

    impl Fixture {
        fn child(&self, parent: u64, name: &str) -> u64 {
            self.host
                .lookup_child(parent, name)
                .unwrap()
                .expect("the child exists")
                .0
        }

        /// Make the file `name` in `parent` holding `content`, and close it.
        fn write_new(&self, parent: u64, name: &str, content: &[u8]) {
            let made = self.namespace.create(parent, name).unwrap();
            self.files.write(made.ino, made.fh, 0, content).unwrap();
            self.files.release(made.ino, made.fh).unwrap();
        }

        fn on_drive(&self, path: &str) -> Option<Entry> {
            self.drive.tree().remove(path)
        }
    }

    fn file(content: &[u8]) -> Option<Entry> {
        Some(Entry::File(Arc::new(content.to_vec())))
    }

    #[test]
    fn an_upload_under_a_low_cap_gets_the_time_it_needs() {
        let gib = 1 << 30;
        assert_eq!(upload_time(0, 0, 4), CALL_TIMEOUT);
        // A cap above the slowest rate changes nothing.
        assert_eq!(upload_time(gib, 100 << 20, 4), upload_time(gib, 0, 4));
        // Four uploads share 64 KiB/s: each may get as little as 16.
        let shared = upload_time(gib, 64 << 10, 4);
        assert_eq!(shared, CALL_TIMEOUT + Duration::from_secs(gib / (16 << 10)));
        assert!(upload_time(gib, 1, 4) > shared);
    }

    #[test]
    fn what_reaches_drive_is_in_the_activity_log() {
        let f = fixture("activity", FakeDrive::new());
        f.write_new(f.root, "a.txt", b"bytes");
        let _drain = f.host.start_drain(1);
        assert!(f.host.wait_drained(LANDS));
        // The upload leaves the queue before its line is written.
        let deadline = std::time::Instant::now() + LANDS;
        loop {
            let items = f.db.activity_list(10).unwrap();
            if items
                .iter()
                .any(|item| item.ok && item.kind == ActivityKind::Upload && item.target == "a.txt")
            {
                break;
            }
            assert!(std::time::Instant::now() < deadline, "{items:?}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// A file made and written through the services is queued, and the drain
    /// uploads it.
    #[test]
    fn a_new_file_lands_on_drive() {
        let f = fixture("new", FakeDrive::new());
        f.write_new(f.root, "a.txt", b"hello drive");
        assert_eq!(f.on_drive("a.txt"), None, "nothing is sent inline");

        let _workers = f.host.start_drain(2);
        assert!(f.host.wait_drained(LANDS));
        assert_eq!(f.on_drive("a.txt"), file(b"hello drive"));
    }

    /// A trash an earlier run queued lands. A listing that Drive answered
    /// before that still has the file, and must not show it again (B397).
    #[test]
    fn a_trash_an_earlier_run_queued_hides_the_file() {
        let drive = FakeDrive::new();
        let uid = drive
            .device()
            .write("gone.txt", b"deleted before the restart");
        let f = fixture("trash-restart", drive);
        f.db.replace_ops_with_trash(&uid.to_string(), "gone.txt", 1)
            .unwrap();
        let _workers = f.host.start_drain(1);
        assert!(f.host.wait_drained(LANDS));
        assert_eq!(f.on_drive("gone.txt"), None);
        assert!(f.host.0.writes.hidden().contains(&uid));
    }

    /// A folder, a file in it, a rename and a trash all go through the queue
    /// and reach Drive in order.
    #[test]
    fn folders_renames_and_trashes_land_in_order() {
        let f = fixture("namespace", FakeDrive::new());
        let folder = f.namespace.mkdir(f.root, "d").unwrap().ino;
        f.write_new(folder, "f.txt", b"one");
        f.write_new(f.root, "gone.txt", b"two");
        f.namespace
            .rename(folder, "f.txt", folder, "g.txt", RenameFlags::default())
            .unwrap();
        f.namespace.unlink(f.root, "gone.txt").unwrap();

        let _workers = f.host.start_drain(2);
        assert!(f.host.wait_drained(LANDS));
        let tree = f.drive.tree();
        assert_eq!(tree.get("d"), Some(&Entry::Folder));
        assert_eq!(tree.get("d/g.txt").cloned(), file(b"one"));
        assert!(!tree.contains_key("d/f.txt"));
        assert!(!tree.contains_key("gone.txt"));
    }

    /// A rename sends the media type of the new name, in its folder or into
    /// another.
    #[test]
    fn a_renamed_file_gets_the_media_type_of_its_new_name() {
        let f = fixture("media-type", FakeDrive::new());
        let folder = f.namespace.mkdir(f.root, "d").unwrap().ino;
        f.write_new(f.root, "a.new", b"one");
        let _workers = f.host.start_drain(2);
        assert!(f.host.wait_drained(LANDS));
        let is = |path: &str| f.drive.media_type(path);
        assert_eq!(is("a.new").as_deref(), Some("application/octet-stream"));

        let none = RenameFlags::default();
        f.namespace
            .rename(f.root, "a.new", f.root, "a.pdf", none)
            .unwrap();
        assert!(f.host.wait_drained(LANDS));
        assert_eq!(is("a.pdf").as_deref(), Some("application/pdf"));
        f.namespace
            .rename(f.root, "a.pdf", folder, "b.mp4", none)
            .unwrap();
        assert!(f.host.wait_drained(LANDS));
        assert_eq!(is("d/b.mp4").as_deref(), Some("video/mp4"));
    }

    /// A move under a new name is one request: the old name is taken where the
    /// file goes, and the new one where it was (B396).
    #[test]
    fn a_move_under_a_new_name_meets_neither_name_on_the_way() {
        let f = fixture("move-rename", FakeDrive::new());
        let folder = f.namespace.mkdir(f.root, "d").unwrap().ino;
        f.write_new(f.root, "a.txt", b"moved");
        f.write_new(f.root, "b.txt", b"beside it");
        f.write_new(folder, "a.txt", b"in the way");
        let _workers = f.host.start_drain(2);
        assert!(f.host.wait_drained(LANDS));

        let none = RenameFlags::default();
        f.namespace
            .rename(f.root, "a.txt", folder, "b.txt", none)
            .unwrap();
        assert!(f.host.wait_drained(LANDS));
        let tree = f.drive.tree();
        assert_eq!(
            tree.keys().collect::<Vec<_>>(),
            ["b.txt", "d", "d/a.txt", "d/b.txt"]
        );
        assert_eq!(tree.get("d/b.txt").cloned(), file(b"moved"));
    }

    /// A write into part of a file Drive already has uploads the whole file:
    /// the bytes it did not write come from the base revision on Drive.
    #[test]
    fn a_partial_write_fills_the_rest_from_drive() {
        let drive = FakeDrive::new();
        let content: Vec<u8> = (0..64 * 1024u32).map(|i| (i % 251) as u8).collect();
        let uid = drive.device().write("doc.bin", &content);
        let f = fixture("partial", drive);
        let client = f.drive.client(4, Faults::none());
        let node = f
            ._rt
            .block_on(DriveApi::get_node(&client, &uid))
            .unwrap()
            .expect("the file exists");
        // As a listing of the root would put it in the tree.
        let ino = {
            let mut st = StateGuard::new(f.tree.lock(), &f.db);
            let ino = st.intern(f.root, node);
            st.children.entry(f.root).or_default().push(ino);
            ino
        };
        assert_eq!(f.child(f.root, "doc.bin"), ino);

        let fh = f.files.open(ino, true).unwrap();
        f.files.write(ino, fh, 1000, b"PATCH").unwrap();
        f.files.release(ino, fh).unwrap();

        let _workers = f.host.start_drain(1);
        assert!(f.host.wait_drained(LANDS));
        let mut expected = content;
        expected[1000..1005].copy_from_slice(b"PATCH");
        assert_eq!(f.on_drive("doc.bin"), file(&expected));
    }

    /// Offline, changes wait in the queue; once the link is back they land.
    #[test]
    fn changes_made_offline_land_when_the_link_returns() {
        let f = fixture("offline", FakeDrive::new());
        f.host.set_online(false);
        let _workers = f.host.start_drain(1);
        f.write_new(f.root, "later.txt", b"queued");
        assert!(!f.host.wait_drained(Duration::from_millis(300)));
        assert_eq!(f.on_drive("later.txt"), None);

        f.host.set_online(true);
        assert!(f.host.wait_drained(LANDS));
        assert_eq!(f.on_drive("later.txt"), file(b"queued"));
    }

    /// Stopping the workers returns, and a host started again drains what
    /// was queued meanwhile.
    #[test]
    fn the_drain_stops_and_starts_again() {
        let f = fixture("restart", FakeDrive::new());
        drop(f.host.start_drain(2));
        f.write_new(f.root, "b.txt", b"after a stop");
        assert!(!f.host.wait_drained(Duration::from_millis(200)));
        let _workers = f.host.start_drain(1);
        assert!(f.host.wait_drained(LANDS));
        assert_eq!(f.on_drive("b.txt"), file(b"after a stop"));
    }

    /// A queued move is in the database when the rename returns. Before, the
    /// node's row stayed in its old folder until another thread released a
    /// guard, and a listing of that folder read the node back under its old
    /// name and laid it over the move (B329).
    #[test]
    fn a_queued_move_is_in_the_database_when_the_rename_returns() {
        let drive = FakeDrive::new();
        let uid = drive.device().write("c.bin", b"moved");
        let f = fixture("queued-move", drive);
        let client = f.drive.client(4, Faults::none());
        let node = f
            ._rt
            .block_on(DriveApi::get_node(&client, &uid))
            .unwrap()
            .expect("the file exists");
        {
            let mut st = StateGuard::new(f.tree.lock(), &f.db);
            let ino = st.intern(f.root, node);
            st.children.entry(f.root).or_default().push(ino);
        }
        // Not on Drive yet, so a move into it is queued.
        let z = f.namespace.mkdir(f.root, "z").unwrap().ino;
        f.namespace
            .rename(f.root, "c.bin", z, "b.txt", RenameFlags::default())
            .unwrap();

        let (here, gone) = f.db.queued_children(&f.drive.root()).unwrap();
        let names: Vec<&str> = here.iter().map(|node| node.name.as_str()).collect();
        assert!(!names.contains(&"c.bin"), "the root still lists {names:?}");
        assert!(gone.contains(&uid.to_string()));
    }

    /// A queued rename is in the queue and in the tree at once, for whoever
    /// holds the tree's lock. The op used to go in first: a landing that held
    /// the lock in between saw the rename queued, kept the name the tree still
    /// had as the user's, and wrote it to the node's row over the new one.
    /// A listing then laid that row over Drive's answer, and the next write
    /// to the new name made a conflict copy (B337). A rename queued over a
    /// queued one shows it without a race: it reads no name from the tree
    /// before it queues.
    #[test]
    fn a_queued_rename_is_queued_and_in_the_tree_at_once() {
        let drive = FakeDrive::new();
        let uid = drive.device().write("d", b"renamed");
        let f = fixture("rename-at-once", drive);
        let client = f.drive.client(4, Faults::none());
        let node = f
            ._rt
            .block_on(DriveApi::get_node(&client, &uid))
            .unwrap()
            .expect("the file exists");
        let ino = {
            let mut st = StateGuard::new(f.tree.lock(), &f.db);
            let ino = st.intern(f.root, node);
            st.children.entry(f.root).or_default().push(ino);
            ino
        };
        let root = f.drive.root();
        f.host
            .queue_rename(ino, &uid, &root, f.root, &root, "c", true)
            .unwrap();

        let queued_name = || {
            f.db.pending_ops()
                .unwrap()
                .into_iter()
                .find(|op| op.kind == OP_RENAME && op.uid == uid.to_string())
                .and_then(|op| op.name)
        };
        std::thread::scope(|scope| {
            let st = StateGuard::new(f.tree.lock(), &f.db);
            let renaming = scope.spawn(|| {
                f.host
                    .queue_rename(ino, &uid, &root, f.root, &root, "b.txt", true)
            });
            std::thread::sleep(Duration::from_millis(300));
            assert_eq!(
                queued_name().as_deref(),
                Some(st.entries[&ino].node.name.as_str()),
                "the queue and the tree disagree on the name"
            );
            drop(st);
            renaming.join().unwrap().unwrap();
        });
        assert_eq!(queued_name().as_deref(), Some("b.txt"));
        assert_eq!(f.child(f.root, "b.txt"), ino);
    }

    /// Deleted files are listed, come back where they were, and go for good.
    #[test]
    fn the_trash_is_listed_restored_and_emptied() {
        let f = fixture("trash", FakeDrive::new());
        f.write_new(f.root, "a.txt", b"one");
        f.write_new(f.root, "b.txt", b"two");
        let _workers = f.host.start_drain(2);
        assert!(f.host.wait_drained(LANDS));
        f.namespace.unlink(f.root, "a.txt").unwrap();
        f.namespace.unlink(f.root, "b.txt").unwrap();
        assert!(f.host.wait_drained(LANDS));

        let trash = f.host.trash();
        let mut listed = trash.list_trash().unwrap();
        listed.sort_by(|a, b| a.name.cmp(&b.name));
        let names: Vec<&str> = listed.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(names, ["a.txt", "b.txt"]);

        assert_eq!(trash.restore(&[listed[0].uid.clone()]).unwrap(), 1);
        assert_eq!(f.on_drive("a.txt"), file(b"one"));
        assert_eq!(f.on_drive("b.txt"), None);
        let left = trash.list_trash().unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!(trash.empty_trash().unwrap(), 1);
        assert!(trash.list_trash().unwrap().is_empty());
        assert!(matches!(
            trash.restore(&[]),
            Err(error) if error.to_string().contains("no nodes given")
        ));
    }

    /// An earlier version is saved beside the file, made current again and
    /// deleted; the current one cannot be deleted.
    #[test]
    fn versions_are_listed_saved_restored_and_deleted() {
        let drive = FakeDrive::new();
        let uid = drive.device().write("a.txt", b"first");
        drive.device().write("a.txt", b"second");
        let f = fixture("versions", drive);
        let node = f
            ._rt
            .block_on(DriveApi::enumerate_nodes(
                &*f.host.0.drive,
                std::slice::from_ref(&uid),
            ))
            .unwrap()
            .remove(0);
        StateGuard::new(f.tree.lock(), &f.db).intern(f.root, node);

        let versions = f.host.revisions();
        let listed = versions.list(&uid).unwrap();
        assert_eq!(listed.len(), 2);
        let (now, old) = match listed[0].is_active {
            true => (&listed[0], &listed[1]),
            false => (&listed[1], &listed[0]),
        };
        assert!(versions.delete(&uid, &now.id, "a.txt").is_err());

        let copy = f._dir.0.join("old.txt");
        assert_eq!(versions.save_as(&uid, &old.id, "a.txt", &copy).unwrap(), 5);
        assert_eq!(std::fs::read(&copy).unwrap(), b"first");
        assert!(versions.save_as(&uid, &old.id, "a.txt", &copy).is_err());
        // Saving one is a download, and keeps to the limit on those (B478).
        let transfers = &f.host.0.transfers;
        transfers.set_limits(0, 2);
        let started = std::time::Instant::now();
        let copy = f._dir.0.join("old-again.txt");
        assert_eq!(versions.save_as(&uid, &old.id, "a.txt", &copy).unwrap(), 5);
        assert!(started.elapsed() > Duration::from_secs(1));
        transfers.set_limits(0, 0);

        versions.restore(&uid, &old.id, "a.txt").unwrap();
        assert_eq!(f.on_drive("a.txt"), file(b"first"));
        assert_eq!(versions.list(&uid).unwrap().len(), 3);
        versions.delete(&uid, &now.id, "a.txt").unwrap();
        assert_eq!(versions.list(&uid).unwrap().len(), 2);
    }

    /// A create landed and is being adopted while its file is renamed. The
    /// adoption asked for a queued rename before there was one, and then for
    /// the name in the tree, which waited for the rename and was the new one.
    /// The rename landed while Drive answered with the old name, so nothing
    /// showed that it had been made, and the old name was put back (B364).
    #[test]
    fn a_rename_made_as_a_create_is_adopted_keeps_its_name() {
        let drive = FakeDrive::new();
        let uid = drive.device().write("d", b"made");
        let f = fixture("rename-as-adopted", drive);
        let node = f
            ._rt
            .block_on(DriveApi::get_node(&f.client, &uid))
            .unwrap()
            .expect("the file exists");
        let root = f.drive.root();
        let answer = f.client.hold_answer_to_next_read(&uid);
        std::thread::scope(|scope| {
            let mut st = StateGuard::new(f.tree.lock(), &f.db);
            let ino = st.intern(f.root, node);
            st.children.entry(f.root).or_default().push(ino);
            let adopting = scope.spawn(|| {
                f.host
                    .drain()
                    .adopt_real_uid(&uid, &uid, |_| {})
                    .map_err(|e| e.to_string())
            });
            // What it asks before it needs the tree, it has asked by now.
            std::thread::sleep(Duration::from_millis(300));
            // `Drain::queue_rename_authorized`, which queues the rename and
            // moves the node under one guard.
            let op = PendingOp {
                id: 0,
                kind: OP_RENAME.to_string(),
                uid: uid.to_string(),
                parent_uid: Some(root.to_string()),
                name: Some("b.txt".to_string()),
                blob_path: None,
                meta_json: None,
                created_at: 1,
                attempts: 0,
                last_error: None,
                next_attempt_at: 0,
            };
            f.db.enqueue_op(&op).unwrap();
            st.rename_in_place(ino, f.root, &root, "b.txt");
            drop(st);
            let deadline = std::time::Instant::now() + LANDS;
            while !answer.reached() {
                assert!(std::time::Instant::now() < deadline, "no read-back");
                std::thread::sleep(Duration::from_millis(5));
            }
            // The rename lands before the answer does.
            f.drive.device().rename("d", "b.txt");
            for op in f.db.pending_ops().unwrap() {
                f.db.delete_op(op.id).unwrap();
            }
            drop(answer);
            adopting.join().unwrap().unwrap();
            assert_eq!(f.child(f.root, "b.txt"), ino);
        });
        let row = f.db.node_by_uid(&uid.to_string()).unwrap().unwrap();
        assert_eq!(row.name, "b.txt", "the name a listing would find");
    }
}
