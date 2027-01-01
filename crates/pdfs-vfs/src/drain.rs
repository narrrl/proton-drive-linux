//! The drain's port: what sending queued changes to Drive needs from the
//! daemon it runs in, and the ops that have moved here.
//!
//! The drain is the workers that take `pending_op` rows and make the creates,
//! uploads, renames and trashes they record. What a view writes is queued
//! here ([`commit`], [`enqueue`]); the worker loop ([`queue`]) and
//! every op it runs, trashes ([`trash`]), renames ([`rename`]), creates
//! ([`create`]) and revisions ([`revision`]), are here. Everything it needs that
//! is not the store, the cache, Drive or the tree goes through [`DrainHost`], so
//! a Cloud Files host can run the same drain with its own link state, its own
//! views and no kernel. See `docs/development/windows.md`, gap 6.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use parking_lot::{Condvar, Mutex};
use pdfs_core::control::ActivityKind;
use pdfs_core::lockrank::Ranked;
use pdfs_core::transfers::TransferRegistry;
use pdfs_drive::DriveApi;
use pdfs_store::cache::{Baseline, ContentCache};
use pdfs_store::db::{Db, PendingOp};
use proton_drive_rs::proton_sdk::api::ResponseCode;
use proton_drive_rs::proton_sdk::error::ProtonError;
use proton_drive_rs::proton_sdk::ids::NodeUid;
use proton_drive_rs::{Node, NodeKind, Thumbnail};
use tracing::{error, warn};

use crate::reads::ReadState;
use crate::tree::{State, StateGuard};
use crate::writes::WriteState;

pub use queue::{WriteAuthority, write_authority_of};

pub mod commit;
pub mod create;
pub mod enqueue;
pub mod queue;
pub mod rename;
pub mod revision;
pub mod trash;

/// What the drain needs from the daemon it runs in.
pub trait DrainHost {
    /// Run a remote call the drain waits on, giving up after the host's
    /// interactive limit.
    fn block_on_bounded<T>(
        &self,
        call: impl Future<Output = Result<T, ProtonError>>,
    ) -> Result<T, ProtonError>;

    /// Run a remote call, giving up after `limit`: an upload, whose budget
    /// grows with its size.
    fn block_on_within<T>(
        &self,
        limit: Duration,
        call: impl Future<Output = Result<T, ProtonError>>,
    ) -> Result<T, ProtonError>;

    /// Whether Drive can be reached now.
    fn is_online(&self) -> bool;

    /// Report a failed remote call. Returns whether it failed for want of a
    /// link (or a session), in which case the host is offline now and the op
    /// waits for it to come back.
    fn lost_link(&self, error: &ProtonError, what: &str) -> bool;

    /// Whether the user paused sending: queued ops wait, nothing is lost.
    fn sync_paused(&self) -> bool;

    /// Record what landed, or failed, for the activity the user sees.
    fn log_activity(
        &self,
        kind: ActivityKind,
        target: impl Into<String>,
        detail: impl std::fmt::Display,
        ok: bool,
    );

    /// The drain changed the access of these tree inodes: tell every view
    /// showing them.
    fn access_changed(&self, inos: &[u64]);

    /// The drain took `name` out of the folder `parent` in the tree: tell
    /// every view showing it.
    fn entry_gone(&self, parent: u64, name: &str);

    /// The thumbnails to upload with the file staged at `blob`, named `name`:
    /// none for a file that is no image or video.
    fn thumbnails(&self, blob: &Path, name: &str) -> Vec<Thumbnail>;

    /// The queue is idle: settle what an unclean stop left behind. `online`
    /// says whether work that needs Drive can be done now.
    fn idle_recovery(&self, online: bool);

    /// Rename `uid` on Drive, riding out a stale name hash and dropping any
    /// copy of the node the host's SDK still holds.
    fn rename_remote(&self, uid: &NodeUid, name: &str) -> Result<(), ProtonError>;

    /// Move `uid` into `parent` on Drive, renaming it to `target_name` on the
    /// way when one is given, in one request, like [`DrainHost::rename_remote`].
    fn move_rename_remote(
        &self,
        uid: &NodeUid,
        parent: &NodeUid,
        target_name: Option<&str>,
    ) -> Result<(), ProtonError>;

    /// The name to fall back on when Drive already has `name`, stamped with
    /// `stamp` (seconds) and this machine's label.
    fn conflict_name(&self, name: &str, stamp: i64) -> String;

    /// Read back `uid`, a node Drive has just made, asking again for a moment
    /// while Drive does not list it yet.
    fn read_back(&self, uid: &NodeUid) -> Result<Node, Box<dyn std::error::Error>>;

    /// The uid of the root folder the host shows, once known: where a create
    /// whose folder is gone lands instead.
    fn root_uid(&self) -> Option<NodeUid>;

    /// How long an upload of `len` bytes may take before the link counts as
    /// down, under the host's upload cap.
    fn upload_limit(&self, len: u64) -> Duration;

    /// Fill the bytes of the staged `file` that `written` does not cover from
    /// Drive's revision `base_mtime`/`base_size` of `uid`, after sizing it to
    /// `len`: what a partial write needs before it can be sent.
    #[allow(clippy::too_many_arguments)]
    fn fill_gaps(
        &self,
        uid: &NodeUid,
        file: &File,
        len: u64,
        base_mtime: i64,
        base_size: u64,
        written: &crate::open::Intervals,
    ) -> Result<(), Box<dyn std::error::Error>>;

    /// A queued write landed as a conflict copy: tell whoever shows the
    /// files and their conflicts.
    fn conflict_copy_kept(&self);

    /// Fill what [`DrainHost::fill_gaps`] would in the staged `file`, but only
    /// from bytes already on this machine, and within a budget the host
    /// sets; add what got filled to `written`. A write is being released, so
    /// nothing here may wait on the network: the drain fills the rest.
    #[allow(clippy::too_many_arguments)]
    fn fill_gaps_cached(
        &self,
        uid: &NodeUid,
        file: &File,
        len: u64,
        base_mtime: i64,
        base_size: u64,
        written: &mut crate::open::Intervals,
    );

    /// Whether the host is stopping: a worker finishes the op it has and
    /// claims no other.
    fn is_stopping(&self) -> bool;

    /// Whether `uid` may be written, as every authority the host knows of
    /// agrees: the stored tree and the access each view shows.
    fn write_authority(&self, uid: &NodeUid) -> WriteAuthority;
}

/// The drain's own bookkeeping, shared by its workers and by every view of
/// the daemon: the wake-up for idle workers, the creates and uploads on the
/// wire, and what a landed one left behind until the tree catches up.
#[derive(Clone)]
pub struct DrainState {
    /// Nudges the drain workers: set true and notify to have them re-examine
    /// the queue instead of waiting out their backoff.
    pub drain_wake: Arc<(Mutex<bool>, Condvar)>,
    /// The folder and name each create on the wire was sent with, by op id.
    /// Drive holds that name until the create lands and a rename or trash
    /// queued behind it frees it again.
    pub creating: Arc<Mutex<HashMap<i64, (NodeUid, String)>>>,
    /// The creates this run sent, and when one last went unanswered
    /// ([`Drain::may_land_late`]).
    pub unanswered: UnansweredCreates,
    /// Nodes on Drive an op on the wire takes for what an unanswered create of
    /// its own made, with that op's id ([`Drain::claim_twin`]).
    pub claimed_twins: Arc<Mutex<HashMap<NodeUid, i64>>>,
    /// Creates that landed but could not be read back, by the uid Drive gave
    /// them, with the placeholder's. The drain adopts one before it sends
    /// anything else for it.
    pub unadopted: Arc<Mutex<HashMap<NodeUid, NodeUid>>>,
    /// Files whose upload has landed and is being read back: from when the
    /// op is retired until the revision is recorded as ours, or as unread.
    /// The next write to the file waits for it ([`ReadingBack`]).
    pub reading_back: Arc<Mutex<HashSet<NodeUid>>>,
    /// Files whose create has landed, by the uid Drive gave them, until the
    /// tree has that uid. The trash of one waits for it
    /// ([`LandingCreates::wait_for`]).
    pub landing_creates: LandingCreates,
    /// The node an upload has just put on Drive, from when the drain lets go
    /// of its blob until the tree has the node (`docs/BUGS.md` B170).
    pub landed: Arc<Mutex<HashMap<NodeUid, Node>>>,
    /// A landed create's placeholder stamp, by the uid Drive gave it, with the
    /// revision the create sealed. A write released while the create landed
    /// can be based on the placeholder: a local mtime and no revision id. Its
    /// bytes are the ones the create sent, so the drain reads that base as the
    /// sealed revision (`placeholder_base` in `pdfs-fuse`). Dropped once a
    /// later upload of the file lands.
    pub placeholders: Arc<Mutex<HashMap<NodeUid, Baseline>>>,
    /// How long this node's last upload actually took, in milliseconds, with
    /// the time it was measured for eviction. Feeds the revision debounce: a
    /// file that takes 30 seconds to send needs a grace period on that scale,
    /// or every save supersedes an upload that was already on the wire.
    /// Bounded by `UPLOAD_TIME_MEMORY` in `pdfs-fuse`.
    pub upload_times: Arc<Mutex<HashMap<String, (u64, i64)>>>,
    /// Cancellation flags for uploads currently on the wire, keyed by node.
    ///
    /// Set when a newer revision of the same file is queued: the bytes in
    /// flight have just been superseded, and the only thing finishing them
    /// achieves is spending the user's uplink on a revision the next op
    /// replaces. Read by the upload's own reader, which is the one thing the
    /// SDK calls often enough to notice.
    pub upload_cancel: Arc<Mutex<HashMap<NodeUid, Arc<AtomicBool>>>>,
    /// Uploads whose op is retired but whose bytes the content cache has not
    /// adopted yet, because the revision just sealed is still being read back.
    /// The status counts them as pending, so an empty queue means every file
    /// written through the mount reads without the network (`docs/BUGS.md`
    /// B119).
    pub landing_uploads: Arc<AtomicU64>,
}

impl Default for DrainState {
    fn default() -> Self {
        Self {
            drain_wake: Arc::new((Mutex::new(false), Condvar::new())),
            creating: Arc::new(Mutex::new(HashMap::new())),
            unanswered: UnansweredCreates::default(),
            claimed_twins: Arc::new(Mutex::new(HashMap::new())),
            unadopted: Arc::new(Mutex::new(HashMap::new())),
            reading_back: Arc::new(Mutex::new(HashSet::new())),
            landing_creates: LandingCreates::default(),
            landed: Arc::new(Mutex::new(HashMap::new())),
            placeholders: Arc::new(Mutex::new(HashMap::new())),
            upload_times: Arc::new(Mutex::new(HashMap::new())),
            upload_cancel: Arc::new(Mutex::new(HashMap::new())),
            landing_uploads: Arc::new(AtomicU64::new(0)),
        }
    }
}

/// How long Drive may go on with a create nobody waits for any more, because
/// the link dropped or the daemon was killed, and still make the node.
///
/// In the acceptance run that found this a small upload took 5.6 s at most, and
/// one of 3142 made its file a second after the daemon had been killed
/// (`docs/BUGS.md` B426).
pub const LATE_CREATE_WAIT: Duration = Duration::from_secs(10);

/// When creates went unanswered, by op id.
#[derive(Clone)]
pub struct UnansweredCreates {
    /// When this run began. What the run before had on the wire went
    /// unanswered at that time at the latest.
    since: Instant,
    /// `None` for one whose every attempt was answered.
    sent: Arc<Mutex<HashMap<i64, Option<Instant>>>>,
}

impl Default for UnansweredCreates {
    fn default() -> Self {
        Self {
            since: Instant::now(),
            sent: Arc::default(),
        }
    }
}

impl UnansweredCreates {
    /// Create `id` is about to be sent. `before` says that it was sent already,
    /// by this run or the one before.
    ///
    /// Without this, one Drive had refused in the first seconds of a run counted
    /// as sent by the run before, and waited for nothing.
    pub fn sending(&self, id: i64, before: bool) {
        let mut sent = self.sent.lock();
        // One that is over says no more than none does.
        let young = self.since.elapsed() < LATE_CREATE_WAIT;
        sent.retain(|_, at| at.map_or(young, |at| at.elapsed() < LATE_CREATE_WAIT));
        sent.entry(id).or_insert(before.then_some(self.since));
    }

    /// An attempt at create `id` ended without an answer from Drive.
    pub fn note(&self, id: i64) {
        self.sent.lock().insert(id, Some(Instant::now()));
    }

    /// Whether an attempt at create `id` went unanswered less than
    /// [`LATE_CREATE_WAIT`] ago.
    fn lately(&self, id: i64) -> bool {
        let at = self.sent.lock().get(&id).copied();
        at.unwrap_or(Some(self.since))
            .is_some_and(|at| at.elapsed() < LATE_CREATE_WAIT)
    }
}

/// The parts of the daemon the drain works on, and its host, for one call.
pub struct Drain<'a, H> {
    pub host: &'a H,
    pub drive: &'a (dyn DriveApi + 'static),
    pub db: &'a Arc<Db>,
    pub cache: &'a ContentCache,
    pub tree: &'a Ranked<State>,
    pub writes: &'a WriteState,
    pub reads: &'a ReadState,
    pub state: &'a DrainState,
    pub transfers: &'a Arc<TransferRegistry>,
}

/// The `db.state` key holding when the trash listing was last synced.
/// Clearing it has the next listing fetch the trash again.
pub const TRASH_SYNCED_MS: &str = "trash_synced_ms";

impl<H: DrainHost> Drain<'_, H> {
    /// The tree, locked.
    pub fn tree(&self) -> StateGuard<'_> {
        StateGuard::new(self.tree.lock(), self.db)
    }

    /// Run `apply` against the tree, then tell every view about the access
    /// changes it made.
    pub fn with_tree<T>(&self, apply: impl FnOnce(&mut State) -> T) -> T {
        let (out, changed) = {
            let mut st = self.tree();
            let out = apply(&mut st);
            (out, st.take_access_changes())
        };
        self.host.access_changed(&changed);
        out
    }

    /// Have idle workers look at the queue again.
    pub fn wake(&self) {
        let (lock, cv) = &*self.state.drain_wake;
        *lock.lock() = true;
        cv.notify_all();
    }

    /// Let another worker claim `op` again.
    pub fn release_claim(&self, op: &PendingOp) {
        if let Err(error) = self.db.release_op_claim(op.id) {
            error!(uid = %op.uid, %error, "releasing a drain claim failed");
        }
    }

    /// Forget the queued revision of `uid` if it is still the one staged at
    /// `blob`.
    pub fn release_pending(&self, uid: &NodeUid, blob: &Path) {
        let mut pending = self.writes.pending.lock();
        if let Some(current) = pending.get(uid)
            && current.path == blob
        {
            pending.remove(uid);
        }
    }

    /// Where the queued revision of `uid` is staged, if one is queued.
    pub fn pending_blob(&self, uid: &NodeUid) -> Option<PathBuf> {
        self.writes.queued(uid).map(|queued| queued.path)
    }

    /// Whether a handle on any view has `uid` open.
    pub fn is_open_anywhere(&self, uid: &NodeUid) -> bool {
        self.with_tree(|st| {
            st.by_uid
                .get(uid)
                .and_then(|ino| st.entries.get(ino))
                .is_some_and(|entry| entry.open_count > 0)
        })
    }

    /// `uid` as Drive has it now, or `None` when Drive no longer knows it.
    pub fn fetch_node_remote(&self, uid: &NodeUid) -> Result<Option<Node>, ProtonError> {
        match self
            .host
            .block_on_bounded(self.drive.enumerate_nodes(std::slice::from_ref(uid)))
        {
            Ok(nodes) => Ok(nodes.into_iter().next()),
            // An unknown uid is reported either as an empty result or as an
            // outright refusal, depending on the endpoint.
            Err(e) if is_gone(&e) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Remember that the next remote event for `uid` is this daemon's own.
    pub fn note_self_change(&self, uid: &NodeUid) {
        self.writes.note_echo(uid, now_millis());
    }

    /// Have the next trash listing fetched again.
    pub fn invalidate_trash(&self) {
        let _ = self.db.clear_state(TRASH_SYNCED_MS);
    }

    /// The SHA-1 of every body a queued create sent, and of `current`.
    pub fn create_sent_digests(&self, id: i64, current: Option<String>) -> Vec<String> {
        let mut sent = self.db.create_sent(id).unwrap_or_else(|e| {
            warn!(id, error = %e, "reading what a queued create sent failed");
            Vec::new()
        });
        sent.extend(current);
        sent
    }

    /// Whether `name` is held on Drive by a change of ours that is to free it:
    /// a queued trash, a queued rename away from it, or another create on the
    /// wire that was sent with it in `parent`, which a rename or trash follows
    /// (`Db::finish_create`). The op that wants the name waits for it rather
    /// than land under a conflict name.
    ///
    /// A trash is waited for as long as it takes, the rest for
    /// [`NAME_HOLD_PATIENCE`]: on a slow link a rename may be queued behind an
    /// upload that lost an answer, and the create landed as a conflict copy a
    /// moment before the rename freed the name (#298). The change may itself
    /// wait for a name. Such a chain comes to an end: files that wait for each
    /// other step aside, and a create takes over what an earlier attempt made
    /// without waiting (`docs/BUGS.md` B404, B410).
    pub fn name_is_held(
        &self,
        op: &PendingOp,
        parent: Option<&NodeUid>,
        name: &str,
    ) -> Result<bool, Box<dyn std::error::Error>> {
        let parent_uid = parent.map(NodeUid::to_string);
        if self
            .db
            .has_pending_trash_named(name, parent_uid.as_deref())?
        {
            return Ok(true);
        }
        if op.attempts >= NAME_HOLD_PATIENCE {
            return Ok(false);
        }
        let creating = self
            .state
            .creating
            .lock()
            .iter()
            .any(|(id, (p, n))| *id != op.id && Some(p) == parent && n == name);
        // A create sent with the name in an earlier run, and renamed since, is
        // not on the wire, and nothing is queued behind it until its next try
        // finds what it made (`docs/BUGS.md` B403).
        let sent = match &parent_uid {
            Some(parent) => self.db.has_create_sent_as(parent, name, op.id)?,
            None => false,
        };
        Ok(creating || sent || self.db.has_pending_move_from(name, op.id)?)
    }

    /// Whether a create other than `op` is on the wire, sent as `name` in
    /// `parent`. A node under the name may be the one it is making, and not
    /// one an unanswered attempt at `op` left (`docs/BUGS.md` B147, B331).
    pub fn another_create_sent_as(&self, op: &PendingOp, parent: &NodeUid, name: &str) -> bool {
        self.state
            .creating
            .lock()
            .iter()
            .any(|(id, (p, n))| *id != op.id && p == parent && n == name)
    }

    /// Take the node `twin` for what an unanswered create of `op` made, until
    /// this attempt at `op` ends ([`Drain::release_twins`]). `false` when it is
    /// another file's: the tree has it, or another op has taken it.
    ///
    /// The tree has a node taken over only once its create is retired. Two new
    /// files sent under one name one after the other both took the node there
    /// in between. They ended as one file on Drive, under the name of the one
    /// (`docs/BUGS.md` B418).
    pub fn claim_twin(&self, op: &PendingOp, twin: &NodeUid) -> bool {
        let mut claimed = self.state.claimed_twins.lock();
        if *claimed.entry(twin.clone()).or_insert(op.id) != op.id {
            return false;
        }
        // Asked with the claim held: the one before lets go of it after the
        // tree has the node.
        drop(claimed);
        !self.tree().known_as_other(twin)
    }

    /// Let go of what this attempt at `op` took ([`Drain::claim_twin`]).
    pub fn release_twins(&self, op: &PendingOp) {
        self.state.claimed_twins.lock().retain(|_, id| *id != op.id);
    }

    /// Whether Drive may yet make the node of create `op`, although nothing is
    /// there now: an attempt at it went unanswered a moment ago, or was on the
    /// wire when the run before was killed.
    ///
    /// A daemon killed as it sent a file looked for the file a second later,
    /// found nothing and was done with it. Then Drive made it. The user had
    /// deleted the file and made a new one, which landed as a conflict copy
    /// (`docs/BUGS.md` B426).
    pub fn may_land_late(&self, op: &PendingOp) -> bool {
        self.state.unanswered.lately(op.id)
    }

    /// When a queued create was first sent, or when it was queued if never.
    pub fn first_sent(&self, op: &PendingOp) -> i64 {
        match self.db.create_first_sent(op.id) {
            Ok(Some(at)) => at.max(op.created_at),
            Ok(None) => op.created_at,
            Err(e) => {
                warn!(id = op.id, error = %e, "reading when a queued create was sent failed");
                op.created_at
            }
        }
    }
}

/// The error for an op that waits for what a create of its own, sent and not
/// answered, may still make ([`Drain::may_land_late`]).
#[derive(Debug)]
pub struct MayLandLate(pub String);

impl std::fmt::Display for MayLandLate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "an upload of {:?} went unanswered, and Drive may still make the file",
            self.0
        )
    }
}

impl std::error::Error for MayLandLate {}

/// The API's response code for a failed call, when it failed at the API.
fn api_code(e: &(dyn std::error::Error + 'static)) -> Option<ResponseCode> {
    match e.downcast_ref::<ProtonError>() {
        Some(ProtonError::Api(api)) => Some(api.code),
        _ => None,
    }
}

/// Whether a failed call can have left Drive at work on it: it was sent, and
/// neither done nor refused as far as this machine heard. A gateway's own
/// error (5xx) says nothing about what is behind it.
pub fn is_unanswered(e: &(dyn std::error::Error + 'static)) -> bool {
    match e.downcast_ref::<ProtonError>() {
        Some(ProtonError::Api(api)) => api.http_status >= 500 || api.http_status == 408,
        Some(ProtonError::Transport(link)) => !link.is_connect(),
        Some(_) => true,
        None => false,
    }
}

/// Whether a call failed because Drive does not know the node.
pub fn is_gone(e: &(dyn std::error::Error + 'static)) -> bool {
    api_code(e) == Some(ResponseCode::DoesNotExist)
}

/// Whether a call failed because the name it asked for is already in use.
///
/// The queue makes this reachable in a way the synchronous path never was: a
/// mutation queued while offline is applied against a server that may have
/// gained a file of that name in the meantime.
pub fn is_already_exists(e: &(dyn std::error::Error + 'static)) -> bool {
    api_code(e) == Some(ResponseCode::AlreadyExists)
}

/// The node that has the name a create in `parent` asked for, as Drive names it
/// in its refusal.
pub fn name_holder(e: &(dyn std::error::Error + 'static), parent: &NodeUid) -> Option<NodeUid> {
    proton_drive_rs::existing_node(e.downcast_ref::<ProtonError>()?, &parent.volume_id)
}

/// Whether Drive refused a call for want of access to the node or a folder.
pub fn is_access_refused(e: &(dyn std::error::Error + 'static)) -> bool {
    matches!(
        api_code(e),
        Some(ResponseCode::Forbidden | ResponseCode::NotEnoughPermissions)
    )
}

/// How many attempts an op waits for a name before it does something about it:
/// a rename steps aside, for the other of two files that swap names, and a
/// create is sent though another one may have made a file under the name.
pub const NAME_HOLD_ATTEMPTS: i64 = 4;

/// How many attempts an op waits for a queued change to free the name it wants
/// ([`Drain::name_is_held`]), before it takes a conflict name. A held name
/// retries every [`DRAIN_BACKOFF_MIN`], so this is about a minute, and the
/// change's landing wakes the op at once.
pub const NAME_HOLD_PATIENCE: i64 = 30;

/// The retryable error for an op whose name a change of ours has yet to free
/// ([`Drain::name_is_held`]).
pub fn held_by_queued_change(name: &str) -> Box<dyn std::error::Error> {
    Box::new(NameHeld(name.to_string()))
}

/// An op waits for a queued change of ours to free the name it wants.
#[derive(Debug)]
pub struct NameHeld(pub String);

impl std::fmt::Display for NameHeld {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {}", self.0, pdfs_store::db::NAME_HELD_ERROR)
    }
}

impl std::error::Error for NameHeld {}

/// The error for a write to a file whose last upload is still being read
/// back ([`ReadBackPending`]).
pub fn read_back_pending() -> Box<dyn std::error::Error> {
    Box::new(ReadBackPending)
}

/// A write waits for the read-back of the file's last upload, which ends in
/// moments: retried soon, as a held name is, not after a doubling backoff
/// (`docs/BUGS.md` B317).
#[derive(Debug)]
pub struct ReadBackPending;

impl std::fmt::Display for ReadBackPending {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the last upload of this file is still being read back")
    }
}

impl std::error::Error for ReadBackPending {}

/// The error for a write whose file changed on Drive between its check and
/// its upload ([`ChangedSinceCheck`]).
pub fn changed_since_check() -> Box<dyn std::error::Error> {
    Box::new(ChangedSinceCheck)
}

/// A write whose file got another revision, or was trashed, after the check
/// that nothing changed: Drive made nothing of it, and the check is made again
/// soon, as for a held name (`docs/BUGS.md` B352).
#[derive(Debug)]
pub struct ChangedSinceCheck;

impl std::fmt::Display for ChangedSinceCheck {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the file changed on Drive just before the upload")
    }
}

impl std::error::Error for ChangedSinceCheck {}

/// A move refused because the node, or a folder on either side of it, is in
/// the trash: the user has to restore it first.
#[derive(Debug)]
pub struct TrashedMove(pub String);

impl std::fmt::Display for TrashedMove {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "‘{}’ is in Proton Drive Trash. Restore it before retrying this move.",
            self.0
        )
    }
}

impl std::error::Error for TrashedMove {}

/// The creates that have landed in the database and not yet in the tree
/// ([`DrainState::landing_creates`]).
#[derive(Clone, Default)]
pub struct LandingCreates(Arc<(Mutex<HashSet<NodeUid>>, Condvar)>);

impl LandingCreates {
    /// How long [`LandingCreates::wait_for`] waits. The step is local and
    /// takes milliseconds.
    const PATIENCE: Duration = Duration::from_secs(5);

    /// Mark `real` as landing until the guard drops.
    pub fn begin(&self, real: &NodeUid) -> LandingCreate {
        self.0.0.lock().insert(real.clone());
        LandingCreate {
            creates: self.clone(),
            uid: real.clone(),
        }
    }

    /// Wait until the tree has `uid`, if its create is landing right now, and
    /// report whether it has. Waited out here and not left to a retry: a file
    /// deleted as soon as it is made is common, and a retry is seconds away.
    pub fn wait_for(&self, uid: &NodeUid) -> bool {
        let (creates, landed) = &*self.0;
        let mut creates = creates.lock();
        !landed
            .wait_while_for(&mut creates, |c| c.contains(uid), Self::PATIENCE)
            .timed_out()
    }
}

/// One create in [`LandingCreates`], taken out when dropped, early return or
/// not.
pub struct LandingCreate {
    creates: LandingCreates,
    uid: NodeUid,
}

impl Drop for LandingCreate {
    fn drop(&mut self) {
        let (creates, landed) = &*self.creates.0;
        creates.lock().remove(&self.uid);
        landed.notify_all();
    }
}

/// One upload counted in [`DrainState::landing_uploads`] from its op's retirement
/// until its bytes are cached, and uncounted when dropped, early return or not.
pub struct LandingUpload(Arc<AtomicU64>);

impl LandingUpload {
    pub fn begin(count: &Arc<AtomicU64>) -> Self {
        count.fetch_add(1, Ordering::SeqCst);
        Self(count.clone())
    }
}

impl Drop for LandingUpload {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// The node an earlier attempt at a create made before a rename moved the op
/// (`docs/BUGS.md` B184).
pub struct EarlierTwin {
    /// The folder the attempt was sent to.
    pub parent: NodeUid,
    /// The name it was sent under.
    pub name: String,
    /// The node it made.
    pub twin: NodeUid,
    /// Whether the node holds the op's blob already.
    pub holds_blob: bool,
}

/// What share of the cache budget an unpinned upload may take and still be kept
/// as cached content once it lands: a sixteenth, 320 MiB of the default 5 GiB.
/// A larger file would push out much of what the user read lately, for bytes
/// they may never read back.
pub const LANDED_KEEP_SHARE: u64 = 16;

/// Whether an upload of `len` bytes that just landed stays as the file's cached
/// content. A pinned file always does, and so does any file when the budget is
/// unlimited (`0`).
pub fn keeps_landed_upload(pinned: bool, len: u64, budget: u64) -> bool {
    pinned || budget == 0 || len <= budget / LANDED_KEEP_SHARE
}

/// Where `st` has `uid`: its name and parent.
pub fn placed_in(st: &State, uid: &NodeUid) -> Option<(String, Option<NodeUid>)> {
    let entry = st.by_uid.get(uid).and_then(|ino| st.entries.get(ino))?;
    Some((entry.node.name.clone(), entry.node.parent_uid.clone()))
}

/// How much older than its op's first send a remote node may be and still be
/// the one an unanswered call made. The node is made during that call, so it
/// is at most one call's deadline older; the rest is clock skew between this
/// machine and Proton.
pub const ADOPT_WINDOW_MS: i64 = 2 * 60 * 1000;

/// Whether `twin`, found holding the name a queued create wants, is the node
/// an earlier, unanswered attempt at that create made: the same kind,
/// created no earlier than around when the op was first sent
/// (`first_sent_ms`), and for a file still empty, as the mount's create
/// leaves it, or holding exactly bytes the op uploaded, whose SHA-1 is one of
/// `sent`.
pub fn adoptable(is_dir: bool, twin: &Node, first_sent_ms: i64, sent: &[String]) -> bool {
    if twin.creation_time.saturating_mul(1000) < first_sent_ms - ADOPT_WINDOW_MS {
        return false;
    }
    match &twin.kind {
        NodeKind::Folder => is_dir,
        NodeKind::File { claimed_size, .. } => {
            !is_dir && (*claimed_size == Some(0) || sent.iter().any(|sha| holds_bytes(twin, sha)))
        }
    }
}

/// Whether `node`, read after `parent` was listed, is live in it under `name`.
///
/// The listing and the read are two calls. A node moved away in between was
/// still listed, and read with the name it has in its new folder. A file
/// moved out and given the name of a new one hid the new one's own node, which
/// then landed again as a conflict copy (`docs/BUGS.md` B392).
pub fn holds_name(node: &Node, parent: &NodeUid, name: &str) -> bool {
    node.name == name && !node.trashed && node.parent_uid.as_ref().is_none_or(|at| at == parent)
}

/// Whether `node` is a file whose content has SHA-1 `sha`.
pub fn holds_bytes(node: &Node, sha: &str) -> bool {
    matches!(&node.kind, NodeKind::File { content_sha1: Some(have), .. }
        if have.eq_ignore_ascii_case(sha))
}

/// The lowercase-hex SHA-1 of a staged blob, as Drive reports a file's.
pub fn staged_sha1(blob: &Path) -> Result<String, Box<dyn std::error::Error>> {
    Ok(pdfs_drive::digest::sha1_of(&mut File::open(blob)?)?)
}

/// How long the create of a new file waits for the file to be closed.
///
/// The bytes ride on the create, and closing the file makes it due. A
/// worker that was busy used to take it as soon as it was queued, so a file
/// written slowly was sent empty first and again with its bytes: two uploads
/// for one (`docs/BUGS.md` B357). A file open for longer is still made on
/// Drive before it is closed.
pub const CREATE_OPEN_GRACE: Duration = Duration::from_secs(5);

/// How long a new file waits to be sent once it is closed. `rsync`, `unzip` and
/// file managers set a file's modification time just after they close it, and
/// it can only go with the upload. A revision waits longer than this anyway
/// ([`DRAIN_REVISION_DEBOUNCE`](revision::DRAIN_REVISION_DEBOUNCE)).
pub const CREATE_CLOSED_GRACE: Duration = Duration::from_millis(500);

/// Retry backoff for a queued op, doubling per attempt between these. The
/// floor is short because the common failure is a brief network blip; the
/// ceiling keeps a persistently failing op from spinning.
pub const DRAIN_BACKOFF_MIN: Duration = Duration::from_secs(2);
pub const DRAIN_BACKOFF_MAX: Duration = Duration::from_secs(300);

/// Whether a uid in its persisted `Display` form is one only this machine
/// knows ([`crate::ids::is_local_uid`]).
pub fn is_local_uid_str(s: &str) -> bool {
    s.split_once('~')
        .is_some_and(|(vol, _)| vol == pdfs_store::db::LOCAL_VOLUME)
}

/// Current wall-clock time as epoch milliseconds, the resolution `pending_op`
/// timestamps and backoff deadlines are kept in.
pub fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proton_drive_rs::proton_sdk::error::ProtonApiError;
    use proton_drive_rs::proton_sdk::ids::{LinkId, VolumeId};

    /// A create Drive refused made nothing, so nothing waits for it. One with
    /// no answer, or only a gateway's, may still be worked on (B426).
    #[test]
    fn only_a_create_without_an_answer_may_land_late() {
        let answered = |http_status| {
            is_unanswered(&ProtonError::Api(ProtonApiError {
                code: ResponseCode::Unknown,
                http_status,
                message: String::new(),
                details: None,
            }))
        };
        assert!(answered(408) && answered(502) && answered(504));
        assert!(!answered(409) && !answered(422) && !answered(429));

        let creates = UnansweredCreates {
            since: Instant::now() - 2 * LATE_CREATE_WAIT,
            sent: Arc::default(),
        };
        assert!(!creates.lately(1), "nothing went unanswered in this run");
        creates.note(1);
        assert!(creates.lately(1) && !creates.lately(2));

        let creates = UnansweredCreates::default();
        assert!(
            creates.lately(1),
            "the run before may have been killed as it sent one"
        );
        creates.sending(1, true);
        assert!(creates.lately(1), "sent again, and refused");
        creates.sending(2, false);
        assert!(!creates.lately(2), "refused, and never sent before");
        creates.note(2);
        creates.sending(2, true);
        assert!(creates.lately(2), "unanswered once, then refused");
    }

    #[test]
    fn a_node_read_in_another_folder_does_not_hold_the_name() {
        let uid = |link: &str| NodeUid::new(VolumeId::from("v"), LinkId::from(link));
        let (here, there) = (uid("here"), uid("there"));
        let mut node = crate::nodes::local_node(uid("n"), here.clone(), "a.txt".into(), false);
        assert!(holds_name(&node, &here, "a.txt"));
        assert!(!holds_name(&node, &here, "b.txt"));
        // Listed in `here`, moved, and read after that.
        node.parent_uid = Some(there);
        assert!(!holds_name(&node, &here, "a.txt"));
        node.parent_uid = Some(here.clone());
        node.trashed = true;
        assert!(!holds_name(&node, &here, "a.txt"));
    }
}
