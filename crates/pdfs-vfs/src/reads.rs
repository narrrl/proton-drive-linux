//! The read path: bytes `[a, b)` of one revision of a file, from the local
//! caches or from Drive.
//!
//! A kernel adapter asks for a range of a file it knows by uid and by the
//! `(mtime, size)` pair it listed. FUSE asks on every `read`, Cloud Files only
//! for ranges the OS has not hydrated yet. Either way the answer comes through
//! [`Reads::read_range`]: a queued write first, then the whole-file blob of a
//! pinned file, the in-memory block ring, the on-disk block cache, and the
//! network last, fetching only the blocks the range overlaps.
//!
//! What it needs from the rest of the daemon (whether Drive answers, whether
//! the system is going to sleep, where a created file landed) goes through
//! [`ReadsHost`]. What it keeps between reads lives in [`ReadState`], which
//! the host owns and shares across every mount.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::File;
use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use pdfs_core::transfers::TransferRegistry;
use pdfs_drive::{DriveApi, RevisionRead, parse_uid};
use pdfs_store::cache::{BlockGeometry, BlockSpan, ContentCache};
use proton_drive_rs::proton_sdk::error::ProtonError;
use proton_drive_rs::proton_sdk::ids::NodeUid;
use tracing::{debug, error, info, warn};

use crate::ids::is_local_uid;
use crate::open::{Intervals, PendingRevision};
use crate::pio::FileExt as _;
use crate::writes::WriteState;

/// A read of an unpinned video at least this large streams *without* persisting
/// its blocks to the on-disk cache. Playing a 2 GB film would otherwise pour it
/// through the block LRU and evict everything else the user actually wants kept —
/// and it re-streams cheaply enough on a rewatch that keeping it was never worth
/// that. Pinned videos (kept offline on purpose) and anything smaller cache as
/// usual.
pub const STREAM_BYPASS_MIN: u64 = 256 * 1024 * 1024;

/// How many bytes of decrypted blocks the in-memory ring keeps.
///
/// The kernel asks for a file in reads far smaller than [`BLOCK_SIZE`], so
/// without a ring every 128 KiB it consumes costs a whole 4 MiB block again —
/// downloaded and decrypted for a streaming file, or re-read off disk and
/// re-allocated for a cached one (audit T3: 128 MiB of I/O to deliver 4 MiB).
/// Sized for a handful of blocks per concurrently-read file. Bounded and only
/// ever filled by active reads.
const RING_BYTES: u64 = 128 * 1024 * 1024;

/// Deepest read-ahead window, in blocks, for a read that has proved sequential.
const PREFETCH_MAX: u64 = 8;

/// Window a sequential read starts at, and returns to after a seek.
const PREFETCH_MIN: u64 = 2;

/// How many blocks behind the cursor a read may start and still belong to the
/// sequential reader: the block it is in, and the one before, because workers
/// serve the kernel's read-ahead of one file out of order.
const PREFETCH_REORDER: u64 = 2;

/// Largest file `Reads::repair_block` will pull down whole to work around a
/// revision whose block table understates it. Past this a single read would cost
/// gigabytes of download, so the read fails instead and says to pin the file.
pub const REPAIR_MAX: u64 = 512 * 1024 * 1024;

/// Blocks that may be prefetching at once, across every file. Prefetch takes a
/// permit and gives up rather than queueing, so it can never sit in front of a
/// demand read in the SDK's flat block semaphore.
pub const PREFETCH_BUDGET: usize = 8;

/// How long one read may wait on the network before it fails with `EIO`.
///
/// The SDK bounds each request, not a read: a block that times out is retried,
/// and a read can need several blocks, a block table and a repair. On a link
/// that stalled without dropping, one `read` held a FUSE worker for 34 minutes
/// and the application behind it with it (`docs/BUGS.md` B107). An error the
/// caller can retry beats a process stuck in `D` state.
pub const READ_FETCH_TIMEOUT: Duration = Duration::from_secs(120);

/// How long a read of blocks nothing has cached waits for a lost link to come
/// back before failing. Long enough to ride out a Wi-Fi blip, short enough
/// that a program reading while the laptop is really offline gets its `EIO`
/// before the user gives up on it.
const READ_OFFLINE_WAIT: Duration = Duration::from_secs(30);

/// The longest a read waits for its turn under the download limit. Windows
/// fails a read after 60 seconds without a byte, and a program that waits
/// minutes for one block looks frozen, so a limit below about 140 KB/s is not
/// held exactly by reads of open files.
const LIMIT_WAIT_MAX: Duration = Duration::from_secs(30);

/// Cap on tracked sequential streams. Only reads in progress matter, so the map
/// is cleared wholesale rather than aged — losing the ramp costs one read.
const MAX_PREFETCH_STREAMS: usize = 256;

/// Readers followed in one file. Two programs that read a file at different
/// places each keep their window; more than this many look like random access.
const MAX_READERS_PER_FILE: usize = 4;

/// How many `RevisionReader`s stay open at once.
///
/// A reader holds its revision's content key and block table — a few KB even for
/// a large file, so this is bounded for tidiness and staleness rather than
/// memory. Evicted least-recently-used; a dropped reader costs one re-open
/// (two API calls and a node-key unlock) the next time that file is read.
const MAX_OPEN_READERS: usize = 64;

/// Why a read failed. A kernel adapter maps both to its I/O error; the
/// difference is for one, such as Cloud Files, that tells the OS the network
/// is unavailable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadError {
    /// Drive could not be reached: the link is down, it gave no answer in
    /// time, or the system is going to sleep.
    Offline,
    /// Anything else, already logged.
    Failed,
}

/// What the read path needs from the rest of the daemon.
pub trait ReadsHost: Clone + Send + Sync + 'static {
    /// Whether Drive answers right now.
    fn is_online(&self) -> bool;

    /// Wait up to `budget` for the link to come back. Returns whether it is
    /// up. Blocks the calling thread.
    fn wait_online(&self, budget: Duration) -> bool;

    /// Report a failed call to Drive. Returns whether it failed for want of a
    /// network or a session, so the mount is now offline.
    fn lost_link(&self, error: &ProtonError, what: &str) -> bool;

    /// A read waited `waited` with no answer: take the link down.
    fn no_answer(&self, what: &str, waited: Duration);

    /// Whether the system is going to sleep, so no read may wait on Drive.
    fn going_to_sleep(&self) -> bool;

    /// Resolves once the system is going to sleep (at once if it already
    /// is). A fetch races it and gives up when it fires (`docs/BUGS.md` B311).
    fn sleep_entered(&self) -> impl Future<Output = ()> + Send;

    /// The uid Drive gave a file created here as `uid`, once its create has
    /// landed.
    fn landed_uid(&self, uid: &NodeUid) -> Option<NodeUid>;

    /// Where the download limit is kept that the blocks read here count
    /// toward. `None` for a host without one.
    fn transfers(&self) -> Option<&TransferRegistry> {
        None
    }
}

/// An open reader plus the node metadata it was opened against.
///
/// The SDK pins a reader to the revision that was active at `open_revision`, so
/// a reader is only reusable while the node still reports the same
/// `(mtime, size)` — the same validity pair the content cache uses (a new
/// revision bumps mtime). On a mismatch the reader is dropped and reopened.
struct CachedReader {
    reader: Arc<dyn RevisionRead>,
    mtime: i64,
    size: u64,
    /// For LRU eviction.
    last_used: Instant,
}

/// What the `readers` map holds for a node: an open reader, or the fact that
/// someone is already opening one.
///
/// The `Pending` arm is what makes the map single-flight rather than merely a
/// cache. Opening resolves link details, ancestor keys, an S2K node-key unlock
/// and the block table — five round-trips — and read-ahead on a cold file puts
/// several workers into the open at the same moment, so without this each
/// racer would redo all of it and discard every result but one.
enum ReaderSlot {
    Ready(CachedReader),
    Pending(PendingOpen),
}

/// An `open_revision` in flight. Racers clone `rx` and await the leader's result
/// instead of opening their own.
struct PendingOpen {
    /// Identifies this attempt so the leader can tell "my slot is still there"
    /// from "someone evicted or replaced it while I was on the network", and
    /// only publish its reader in the first case.
    id: u64,
    /// What the leader is opening against. A racer wanting a different revision
    /// must not join this open — it would get a reader for the wrong bytes.
    mtime: i64,
    size: u64,
    rx: tokio::sync::watch::Receiver<Option<Result<Arc<dyn RevisionRead>, ReadError>>>,
}

/// Distinguishes `PendingOpen`s. Only uniqueness matters, so a plain counter
/// does; ids are never compared for order.
static NEXT_OPEN_ID: AtomicU64 = AtomicU64::new(0);

/// A ring entry's identity: the node, and the plaintext range the block covers.
///
/// The range, rather than the block index, because the index alone stopped
/// naming one range when the geometry started coming from the revision — a
/// block cached under the [`BlockGeometry::uniform`] fallback and the block at
/// the same index under the real geometry are different bytes
/// (`docs/BUGS.md` B85). A range is the same identity under either plan, so a
/// re-planned read misses rather than being served the wrong bytes.
type RingKey = (NodeUid, BlockSpan);

/// What the read path keeps between reads, shared by every mount of the
/// daemon: open revision readers, decrypted blocks, block fetches in flight,
/// whole-file repairs, and the prefetch detector with its permits.
#[derive(Clone)]
pub struct ReadState {
    /// Open `RevisionReader`s keyed by node, so the block fetches of a file
    /// resolve its keys and block table once instead of once per block.
    /// Validated by `(mtime, size)` exactly like the content cache, and bounded
    /// by [`MAX_OPEN_READERS`].
    readers: Arc<Mutex<HashMap<NodeUid, ReaderSlot>>>,
    /// Decrypted blocks held in memory, so the ~32 kernel reads a 4 MiB block is
    /// delivered in cost the block once — a download for a streaming file, a
    /// disk read for a cached one. See [`BlockRing`].
    block_ring: Arc<Mutex<BlockRing>>,
    /// Block fetches in flight, so concurrent readers of one block (demand read,
    /// kernel read-ahead, our own prefetch) share a single download and decrypt.
    /// See [`BlockFlight`].
    block_flight: Arc<BlockFlight>,
    /// One lock per file being repaired by [`Core::repair_block`], so the
    /// concurrent block reads that all discover the same untrustworthy block
    /// table share a single whole-file download instead of one each.
    content_repairs: Arc<tokio::sync::Mutex<HashMap<NodeUid, Arc<tokio::sync::Mutex<()>>>>>,
    /// Per-file sequential-read detection driving `Reads::prefetch_ahead`.
    prefetch: Arc<Prefetch>,
    /// Permits bounding speculative block fetches, so prefetch cannot queue in
    /// front of a read someone is waiting on.
    prefetch_budget: Arc<tokio::sync::Semaphore>,
    /// Blocks being prefetched. The window moves on one block at a time, so most
    /// of it is already on its way whenever it does.
    prefetching: Arc<Mutex<HashSet<BlockKey>>>,
}

/// The right to prefetch one block, given back when dropped.
struct PrefetchClaim {
    key: BlockKey,
    prefetching: Arc<Mutex<HashSet<BlockKey>>>,
    _permit: tokio::sync::OwnedSemaphorePermit,
}

impl Drop for PrefetchClaim {
    fn drop(&mut self) {
        self.prefetching.lock().remove(&self.key);
    }
}

impl ReadState {
    /// Claim a block for prefetching. `None` when it is on its way already, or
    /// when the budget is spent and the demand path can have the line.
    ///
    /// A block on its way must not take a second permit to wait for the first:
    /// with a window as large as the budget, the block at its far end would
    /// never get one.
    fn claim_prefetch(&self, key: BlockKey) -> Option<PrefetchClaim> {
        let mut prefetching = self.prefetching.lock();
        if prefetching.contains(&key) {
            return None;
        }
        let permit = self.prefetch_budget.clone().try_acquire_owned().ok()?;
        prefetching.insert(key.clone());
        Some(PrefetchClaim {
            key,
            prefetching: self.prefetching.clone(),
            _permit: permit,
        })
    }

    /// Drop what is kept for `uid`: its open reader, an open in flight, its
    /// decrypted blocks and its read-ahead cursor. See [`Reads::evict_reader`].
    pub fn evict(&self, uid: &NodeUid) {
        self.readers.lock().remove(uid);
        // The ring holds decrypted bytes of the same revision, and an eviction is
        // exactly the statement that those are no longer the file's content.
        self.block_ring.lock().drop_node(uid);
        self.prefetch.streams.lock().remove(uid);
    }
}

impl Default for ReadState {
    fn default() -> Self {
        Self {
            readers: Arc::new(Mutex::new(HashMap::new())),
            block_ring: Arc::new(Mutex::new(BlockRing::default())),
            block_flight: Arc::new(BlockFlight::default()),
            content_repairs: Arc::new(tokio::sync::Mutex::new(HashMap::new())),
            prefetch: Arc::new(Prefetch::default()),
            prefetch_budget: Arc::new(tokio::sync::Semaphore::new(PREFETCH_BUDGET)),
            prefetching: Arc::new(Mutex::new(HashSet::new())),
        }
    }
}

/// In-memory LRU of decrypted 4 MiB blocks, in front of both block paths: the
/// on-disk block cache, and the disk-bypassing stream of a large unpinned video
/// (see [`STREAM_BYPASS_MIN`], which stops one film evicting the whole disk
/// LRU). Either way the point is the same — the kernel reads a block out in ~32
/// pieces, and none of them should cost the block again.
///
/// Validated by the same `(mtime, size)` pair the on-disk caches use: a node
/// whose tag no longer matches has its blocks dropped rather than served, so a
/// new revision can never be stitched together from the old one.
#[derive(Default)]
struct BlockRing {
    nodes: HashMap<NodeUid, RingNode>,
    /// Every block, by when it was last used, the longest ago first.
    order: BTreeMap<u64, RingKey>,
    /// Numbers the uses in `order`.
    uses: u64,
    bytes: u64,
}

/// The blocks the ring holds of one node.
///
/// Kept per node: a small file is a block of its own, so the ring can hold tens
/// of thousands of files, and what is done for one of them must not look at the
/// others.
struct RingNode {
    /// The validity tag, `(mtime, size)`.
    tag: (i64, u64),
    /// Each block with its place in [`BlockRing::order`].
    blocks: HashMap<BlockSpan, (u64, Arc<Vec<u8>>)>,
}

impl BlockRing {
    fn get(
        &mut self,
        uid: &NodeUid,
        mtime: i64,
        size: u64,
        span: BlockSpan,
    ) -> Option<Arc<Vec<u8>>> {
        let node = self.nodes.get_mut(uid)?;
        if node.tag != (mtime, size) {
            return None;
        }
        let (used, bytes) = node.blocks.get_mut(&span)?;
        // Move to the young end: a block being read repeatedly (the whole reason
        // this exists) must not age out under a sequential read passing through.
        if let Some(key) = self.order.remove(used) {
            self.uses += 1;
            *used = self.uses;
            self.order.insert(self.uses, key);
        }
        Some(bytes.clone())
    }

    fn insert(
        &mut self,
        uid: &NodeUid,
        mtime: i64,
        size: u64,
        span: BlockSpan,
        bytes: Arc<Vec<u8>>,
    ) {
        let tag = (mtime, size);
        if self.nodes.get(uid).is_some_and(|node| node.tag != tag) {
            // Revision changed under us: anything held for this node describes
            // the old one.
            self.drop_node(uid);
        }
        let node = self.nodes.entry(uid.clone()).or_insert_with(|| RingNode {
            tag,
            blocks: HashMap::new(),
        });
        if node.blocks.contains_key(&span) {
            return;
        }
        self.uses += 1;
        self.bytes += bytes.len() as u64;
        node.blocks.insert(span, (self.uses, bytes));
        self.order.insert(self.uses, (uid.clone(), span));
        while self.bytes > RING_BYTES {
            let Some((_, (uid, span))) = self.order.pop_first() else {
                break;
            };
            let Some(node) = self.nodes.get_mut(&uid) else {
                continue;
            };
            let dropped = node.blocks.remove(&span);
            // A node whose last block just aged out goes too: otherwise the map
            // is the one thing here that grows with every file ever read.
            if node.blocks.is_empty() {
                self.nodes.remove(&uid);
            }
            if let Some((_, dropped)) = dropped {
                self.release(dropped.len() as u64);
            }
        }
    }

    fn drop_node(&mut self, uid: &NodeUid) {
        let Some(node) = self.nodes.remove(uid) else {
            return;
        };
        for (used, bytes) in node.blocks.into_values() {
            self.order.remove(&used);
            self.release(bytes.len() as u64);
        }
    }

    /// Take `freed` bytes off the ring's count. Saturating: a drift in the
    /// accounting would otherwise wrap in a release build, and a ring that
    /// believes it holds 2^64 bytes evicts every block the moment it gets one.
    fn release(&mut self, freed: u64) {
        debug_assert!(freed <= self.bytes, "stream ring accounting drifted");
        self.bytes = self.bytes.saturating_sub(freed);
    }
}

/// The result of fetching one block, shared between everyone who wanted it.
type BlockResult = Result<Arc<Vec<u8>>, ReadError>;

/// Identifies a block *of a revision*: node, validity tag, and the plaintext
/// range the block covers — see [`RingKey`] for why it is the range and not the
/// index.
type BlockKey = (NodeUid, i64, u64, BlockSpan);

/// Block fetches in flight, so a block is downloaded and decrypted once however
/// many readers want it at that moment (audit T1).
///
/// With `FUSE_ASYNC_READ` the demand read and the kernel's read-ahead land in
/// the same 4 MiB block for 31 of every 32 reads, and read-ahead of our own
/// (see `Reads::prefetch_ahead`) aims at blocks a demand read may be about to ask
/// for. Without this each of them pays the full round-trip and decrypt and all
/// but one result is discarded — roughly double the bandwidth and CPU in steady
/// state. Same shape as [`ReaderSlot::Pending`] one level up.
type BlockFlight = proton_media_rs::SingleFlight<BlockKey, BlockResult>;

/// Where each file's reader is expected to read next, so sequential reads can be
/// told from random ones and only the former prefetched (audit T2).
#[derive(Default)]
struct Prefetch {
    /// Per node, the readers seen last, the latest at the end: the block index
    /// each should ask for next, and the window depth it has earned.
    streams: Mutex<HashMap<NodeUid, Vec<(u64, u64)>>>,
}

impl Prefetch {
    /// How far past `last` to read ahead for a read of blocks `[first, last]`,
    /// and record where that read leaves the file's cursor.
    ///
    /// A read that goes on from where the last one stopped doubles the window
    /// (from [`PREFETCH_MIN`], up to [`PREFETCH_MAX`]); anything else is a seek and
    /// earns nothing, so random access — a database file, a linker — never pays
    /// for speculative blocks it will not read. The first read of a file counts
    /// as sequential: `(0, 0)` is both the initial cursor and block zero.
    ///
    /// The kernel asks for far less than a block at a time, so most reads of a
    /// sequential reader stay inside blocks it has reached already. Those keep
    /// the window and ask for nothing: the read that entered the block did. Seen
    /// as seeks, they threw the window away 31 times in every block, and it never
    /// grew past [`PREFETCH_MIN`].
    fn window(&self, uid: &NodeUid, first: u64, last: u64) -> u64 {
        let mut streams = self.streams.lock();
        if streams.len() > MAX_PREFETCH_STREAMS {
            streams.clear();
        }
        let readers = streams.entry(uid.clone()).or_insert_with(|| vec![(0, 0)]);
        // The latest first: of two readers close to each other, this read most
        // likely belongs to the one that is moving.
        let reader = readers
            .iter()
            .rposition(|&(next, _)| first <= next && first + PREFETCH_REORDER >= next);
        let Some(reader) = reader else {
            if readers.len() >= MAX_READERS_PER_FILE {
                readers.remove(0);
            }
            readers.push((last + 1, 0));
            return 0;
        };
        let (next, depth) = readers.remove(reader);
        if last < next {
            readers.push((next, depth));
            return 0;
        }
        let depth = (depth * 2).clamp(PREFETCH_MIN, PREFETCH_MAX);
        readers.push((last + 1, depth));
        depth
    }
}

/// The read service: [`ReadState`] plus what a read reaches through, for one
/// host. Cheap to build and to clone: every part is shared.
pub struct Reads<H> {
    state: ReadState,
    drive: Arc<dyn DriveApi>,
    cache: Arc<ContentCache>,
    writes: WriteState,
    rt: tokio::runtime::Handle,
    host: H,
}

impl<H: Clone> Clone for Reads<H> {
    fn clone(&self) -> Self {
        Self {
            state: self.state.clone(),
            drive: self.drive.clone(),
            cache: self.cache.clone(),
            writes: self.writes.clone(),
            rt: self.rt.clone(),
            host: self.host.clone(),
        }
    }
}

impl<H: ReadsHost> Reads<H> {
    /// `rt` runs the fetches. The read methods block the calling thread on
    /// it, so they must not be called from one of its own workers.
    pub fn new(
        state: ReadState,
        drive: Arc<dyn DriveApi>,
        cache: Arc<ContentCache>,
        writes: WriteState,
        rt: tokio::runtime::Handle,
        host: H,
    ) -> Self {
        Self {
            state,
            drive,
            cache,
            writes,
            rt,
            host,
        }
    }

    /// An open [`RevisionReader`] for `uid`, reusing the cached one when it is
    /// still valid for `(mtime, fsize)` and opening a fresh one otherwise.
    ///
    /// Opening resolves the file's link details, ancestor keys, node key (an S2K
    /// unlock) and block table. Doing that once per file rather than once per
    /// block is the whole point: a cold 100 MB read is 25 block misses, which
    /// used to mean 25 full resolutions (50 API calls, 25 unlocks) and now means
    /// one.
    ///
    /// Racing reads of one cold file open it **once**: the first caller claims
    /// the slot and the rest await its result. That matters now that `read` is
    /// served off the dispatch loop, because read-ahead on a first touch issues
    /// several parallel reads of the same file as a matter of course.
    async fn revision_reader(
        &self,
        uid: &NodeUid,
        mtime: i64,
        fsize: u64,
    ) -> Result<Arc<dyn RevisionRead>, ReadError> {
        loop {
            // Decide under the lock, act outside it — network I/O must never run
            // under a std `Mutex`, and an await must never hold one.
            enum Act {
                Hit(Arc<dyn RevisionRead>),
                Join(
                    tokio::sync::watch::Receiver<Option<Result<Arc<dyn RevisionRead>, ReadError>>>,
                ),
                Lead(
                    u64,
                    tokio::sync::watch::Sender<Option<Result<Arc<dyn RevisionRead>, ReadError>>>,
                ),
            }
            let act = {
                let mut readers = self.state.readers.lock();
                match readers.get_mut(uid) {
                    Some(ReaderSlot::Ready(entry))
                        if entry.mtime == mtime && entry.size == fsize =>
                    {
                        entry.last_used = Instant::now();
                        Act::Hit(entry.reader.clone())
                    }
                    Some(ReaderSlot::Pending(p)) if p.mtime == mtime && p.size == fsize => {
                        Act::Join(p.rx.clone())
                    }
                    // Either nothing here, or something for a revision we no
                    // longer want (a stale reader, or an open for one). Ours
                    // replaces it: the newer `(mtime, size)` is the truth.
                    _ => {
                        let id = NEXT_OPEN_ID.fetch_add(1, Ordering::Relaxed);
                        let (tx, rx) = tokio::sync::watch::channel(None);
                        readers.insert(
                            uid.clone(),
                            ReaderSlot::Pending(PendingOpen {
                                id,
                                mtime,
                                size: fsize,
                                rx,
                            }),
                        );
                        Act::Lead(id, tx)
                    }
                }
            };

            match act {
                Act::Hit(reader) => return Ok(reader),
                Act::Join(mut rx) => {
                    // `changed()` errors only if the leader dropped its sender
                    // without publishing — it panicked. Retry from the top
                    // rather than fail: the slot it left is gone, so this pass
                    // leads its own open.
                    loop {
                        if let Some(result) = rx.borrow_and_update().clone() {
                            return result;
                        }
                        if rx.changed().await.is_err() {
                            break;
                        }
                    }
                    continue;
                }
                Act::Lead(id, tx) => {
                    debug!(%uid, mtime, fsize, "opening revision");
                    let result = match self.drive.open_revision(uid).await {
                        Ok(reader) => Ok(reader),
                        Err(e) => {
                            let offline = self.host.lost_link(&e, "open a revision");
                            warn!(%uid, error = %e, "open_revision failed");
                            Err(lost(offline))
                        }
                    };
                    {
                        let mut readers = self.state.readers.lock();
                        // Publish only into the slot we claimed. If it is gone
                        // or belongs to a later attempt, an eviction or a newer
                        // revision overtook us: our reader still answers the
                        // callers waiting on it, but it must not be cached.
                        let ours = matches!(
                            readers.get(uid),
                            Some(ReaderSlot::Pending(p)) if p.id == id
                        );
                        if ours {
                            match &result {
                                Ok(reader) => {
                                    readers.insert(
                                        uid.clone(),
                                        ReaderSlot::Ready(CachedReader {
                                            reader: reader.clone(),
                                            mtime,
                                            size: fsize,
                                            last_used: Instant::now(),
                                        }),
                                    );
                                }
                                // Never cache a failure: the next read retries.
                                Err(_) => {
                                    readers.remove(uid);
                                }
                            }
                        }
                        Self::trim_readers(&mut readers);
                    }
                    // After the map is updated, so a racer that wakes and
                    // re-enters finds the finished slot rather than racing us.
                    let _ = tx.send(Some(result.clone()));
                    return result;
                }
            }
        }
    }

    /// Bound the reader map: drop least-recently-used entries until it is back
    /// at [`MAX_OPEN_READERS`]. Only `Ready` slots are eviction candidates — a
    /// `Pending` has callers waiting on it and no reader to drop yet.
    fn trim_readers(readers: &mut HashMap<NodeUid, ReaderSlot>) {
        while readers.len() > MAX_OPEN_READERS {
            let victim = readers
                .iter()
                .filter_map(|(uid, slot)| match slot {
                    ReaderSlot::Ready(entry) => Some((uid, entry.last_used)),
                    ReaderSlot::Pending(_) => None,
                })
                .min_by_key(|(_, last_used)| *last_used)
                .map(|(uid, _)| uid.clone());
            let Some(victim) = victim else {
                break; // every slot is an open in flight; nothing to drop
            };
            readers.remove(&victim);
        }
    }

    /// Drop any open reader for `uid`, so the next read reopens against the
    /// current revision. Called wherever cached content is evicted.
    ///
    /// Drops an in-flight open too: its leader finds the slot gone and declines
    /// to cache what it opened, which is what we want — the eviction says that
    /// revision is no longer the truth.
    pub fn evict_reader(&self, uid: &NodeUid) {
        self.state.evict(uid);
    }

    /// How this revision's plaintext is divided into content blocks.
    ///
    /// The revision's own geometry when a previous read has learned and recorded
    /// it, and the [`BLOCK_SIZE`] assumption when it has not — which is every
    /// first read, because learning it means opening a `RevisionReader`, and
    /// opening one per read is precisely the per-file key derivation the block
    /// cache exists to avoid (`docs/BUGS.md` B12, B85).
    ///
    /// Being wrong here is not a correctness problem: `read_at` plans over the
    /// real sizes and clamps to what was asked for either way. It costs a
    /// straddling fetch and a cached block the next read will not ask for, and
    /// both settle once the geometry is known.
    fn block_geometry(&self, uid: &NodeUid, mtime: i64, fsize: u64) -> Arc<BlockGeometry> {
        self.cache
            .block_geometry(uid, mtime, fsize)
            .unwrap_or_else(|| Arc::new(BlockGeometry::uniform(fsize)))
    }

    /// Serve bytes `[offset, offset + len)` of `uid`'s active revision, hitting
    /// the on-disk caches before the network: a whole-file blob (pinned files)
    /// first, then the block cache — fetching only the blocks that overlap the
    /// request, on the revision's own boundaries ([`Reads::block_geometry`]), and
    /// caching each. `mtime`/`fsize` validate both caches. Network I/O runs
    /// without any lock held.
    pub fn read_range(
        &self,
        uid: &NodeUid,
        mtime: i64,
        fsize: u64,
        offset: u64,
        len: u64,
        cache_blocks: bool,
    ) -> Result<Vec<u8>, ReadError> {
        // A queued write has not reached the remote yet, so the remote's current
        // revision is stale and the staged blob is the truth. Serve from it until
        // the drain worker lands the upload.
        if let Some(pending) = self.writes.queued(uid) {
            return self.read_pending(&pending, offset, len);
        }
        // A node created offline and never written has no blob and no remote: it
        // is an empty file, and asking the API about a `local~` uid would only
        // earn a 404. Unless its create landed since the
        // read looked: the landing moved the queued write to the uid Drive
        // gave it, and the row says which (`docs/BUGS.md` B179).
        if is_local_uid(uid) {
            return match self.host.landed_uid(uid) {
                Some(real) => self.read_range(&real, mtime, fsize, offset, len, cache_blocks),
                None => Ok(Vec::new()),
            };
        }
        self.read_range_remote(uid, mtime, fsize, offset, len, cache_blocks)
    }

    /// Serve a read from a staged blob, falling back to the remote base for any
    /// range the write did not author (an incomplete [`StagedWrite`] holds zeros
    /// there, which must never be handed out as content).
    fn read_pending(
        &self,
        pending: &PendingRevision,
        offset: u64,
        len: u64,
    ) -> Result<Vec<u8>, ReadError> {
        let m = &pending.meta;
        if offset >= m.len || len == 0 {
            return Ok(Vec::new());
        }
        let uid = parse_uid(&m.uid).ok_or(ReadError::Failed)?;
        let file = File::open(&pending.path).map_err(|e| {
            error!(%uid, path = %pending.path.display(), error = %e, "open staged blob failed");
            ReadError::Failed
        })?;
        let mut written = Intervals::default();
        for &(s, e) in &m.authored {
            written.add(s, e);
        }
        // Same merge as `serve_open_read`, but resolving gaps against the remote
        // rather than through `read_range` — going through `read_range` would find
        // this very pending op and recurse.
        let end = offset.saturating_add(len).min(m.len);
        let mut out = Vec::with_capacity((end - offset) as usize);
        for (s, e, authored) in written.segments(offset, end) {
            if authored {
                let mut buf = vec![0u8; (e - s) as usize];
                file.read_exact_at(&mut buf, s).map_err(|err| {
                    warn!(%uid, error = %err, "staged blob read failed");
                    ReadError::Failed
                })?;
                out.extend_from_slice(&buf);
                continue;
            }
            let bend = e.min(m.base_size);
            if s < bend {
                out.extend_from_slice(&self.read_range_remote(
                    &uid,
                    m.base_mtime,
                    m.base_size,
                    s,
                    bend - s,
                    true,
                )?);
            }
            // Past the base: a hole the write extended over.
            out.resize(out.len() + e.saturating_sub(s.max(m.base_size)) as usize, 0);
        }
        Ok(out)
    }

    /// Fetch the block at `span`, joining a fetch already in flight rather than
    /// issuing a second one, and publish the result to everyone who joined.
    ///
    /// See [`BlockFlight`]. A follower whose leader disappears (a panic, or a
    /// cancelled `JoinSet`) fetches the block itself rather than failing — the
    /// leader's claim is gone by then, so this cannot recurse.
    async fn fetch_block(
        &self,
        reader: &Arc<dyn RevisionRead>,
        uid: &NodeUid,
        mtime: i64,
        fsize: u64,
        span: BlockSpan,
        cache_blocks: bool,
    ) -> BlockResult {
        let key: BlockKey = (uid.clone(), mtime, fsize, span);
        self.state
            .block_flight
            .join(key, || {
                self.read_block(reader, uid, mtime, fsize, span, cache_blocks)
            })
            .await
    }

    /// Download and decrypt one block, then put it where the next reader will
    /// find it: the in-memory ring always, the on-disk block cache too unless
    /// this is a disk-bypassing stream.
    ///
    /// The disk store is handed to a blocking thread — it is a 4 MiB write plus
    /// a cache-index update, and neither the reactor nor the kernel read waiting
    /// on these bytes should be held up by it.
    ///
    /// A block that comes back shorter than the file's size says it must be is
    /// never served, cached or promoted: it is repaired from the whole-file
    /// download, or the read fails. See [`Reads::repair_block`] (`docs/BUGS.md` B84).
    async fn read_block(
        &self,
        reader: &Arc<dyn RevisionRead>,
        uid: &NodeUid,
        mtime: i64,
        fsize: u64,
        span: BlockSpan,
        cache_blocks: bool,
    ) -> BlockResult {
        // The reader derives every block boundary from the revision's recorded
        // block sizes. If they do not add up to the size the node reports, this
        // file's boundaries are wrong, and the failure is not confined to short
        // reads: sizes that *overstate* a block shift every block after it and
        // return full-length reads of the wrong bytes. So a disagreement of any
        // kind takes the file off the range path entirely (`docs/BUGS.md` B84).
        let bytes = if reader.size() != fsize {
            warn!(
                %uid, bidx = span.idx, fsize,
                reader_size = reader.size(),
                reader_blocks = reader.block_sizes().len(),
                "the revision's block table disagrees with the node size"
            );
            self.repair_block(uid, mtime, fsize, span).await?
        } else {
            // Learned here rather than on a path of its own: this is where a
            // reader is open anyway, and recording the real geometry is what
            // lets the *next* read plan its blocks on the revision's own
            // boundaries instead of the 4 MiB fallback (`docs/BUGS.md` B85).
            if cache_blocks {
                self.cache
                    .store_block_geometry(uid, mtime, fsize, reader.block_sizes());
            }
            let bytes = reader.read_at(span.start, span.len).await.map_err(|e| {
                let offline = self.host.lost_link(&e, "read a block");
                warn!(%uid, start = span.start, len = span.len, error = %e, "block read failed");
                lost(offline)
            })?;
            self.count_download(bytes.len() as u64);
            if bytes.len() as u64 == span.len {
                bytes
            } else {
                warn!(
                    %uid, bidx = span.idx, blen = span.len, got = bytes.len(), fsize,
                    "block came back shorter than the range asked for"
                );
                self.repair_block(uid, mtime, fsize, span).await?
            }
        };
        let bytes = Arc::new(bytes);
        if cache_blocks {
            let cache = self.cache.clone();
            let uid = uid.clone();
            let bytes = bytes.clone();
            tokio::task::spawn_blocking(move || {
                let _ = cache.store_block(&uid, mtime, fsize, span, &bytes);
            });
        }
        self.state
            .block_ring
            .lock()
            .insert(uid, mtime, fsize, span, bytes.clone());
        Ok(bytes)
    }

    /// Recover the block at `span` of a file whose per-block reads cannot be
    /// by fetching the whole revision through the manifest-verified download and
    /// serving the block out of that.
    ///
    /// The range path derives every block boundary from the revision's recorded
    /// block sizes. When those understate the file, reads come back short with
    /// no error anywhere, and the caller hands userspace a truncated file that
    /// looks like a clean EOF (`docs/BUGS.md` B84). `download_file_to` does not do that
    /// arithmetic — it streams the block list — so it returns the whole file
    /// where the range path cannot, which is why pinning was the workaround.
    /// This does the same thing on the user's behalf, once, and the resulting
    /// blob answers every later read of the file before the block path is
    /// consulted at all.
    ///
    /// Bounded by [`REPAIR_MAX`]: past that, one unlucky read would pull down
    /// gigabytes, and a clear `EIO` plus a `pdfs pin` is the better trade.
    async fn repair_block(
        &self,
        uid: &NodeUid,
        mtime: i64,
        fsize: u64,
        span: BlockSpan,
    ) -> Result<Vec<u8>, ReadError> {
        let (bstart, blen) = (span.start, span.len);
        if fsize > REPAIR_MAX {
            warn!(
                %uid, fsize,
                "file is too large to repair from a whole-file download; pin it to read it"
            );
            return Err(ReadError::Failed);
        }
        // One download per file, not per block: every block of a file with a bad
        // block table discovers the same problem at once.
        let lock = {
            let mut locks = self.state.content_repairs.lock().await;
            locks.entry(uid.clone()).or_default().clone()
        };
        let guard = lock.clone().lock_owned().await;
        let downloaded = match self.cache.read_range(uid, mtime, fsize, bstart, blen) {
            // The first arrival did the work; the rest just read its blob.
            Some(bytes) if bytes.len() as u64 == blen => Ok(Some(bytes)),
            _ => self
                .download_whole_revision(uid, mtime, fsize)
                .await
                .map(|()| None),
        };
        // Before releasing, so the map entry is only dropped once no waiter is
        // still holding it.
        drop(guard);
        self.release_repair_lock(uid, lock).await;
        if let Some(bytes) = downloaded? {
            return Ok(bytes);
        }
        match self.cache.read_range(uid, mtime, fsize, bstart, blen) {
            Some(bytes) if bytes.len() as u64 == blen => {
                info!(%uid, bidx = span.idx, "served a short block from a repaired whole-file download");
                Ok(bytes)
            }
            _ => {
                error!(%uid, bidx = span.idx, fsize, "repairing a short block did not produce the block");
                Err(ReadError::Failed)
            }
        }
    }

    /// Download the whole of `uid`'s active revision to disk and adopt it as the
    /// cached blob, so the range path is bypassed entirely for this file.
    ///
    /// Streamed into a scratch file rather than memory: this runs for files up
    /// to [`REPAIR_MAX`], and buffering that per concurrent reader is not a cost
    /// a read should carry. A download that does not produce exactly `fsize`
    /// bytes is discarded — a short blob would fail the cache's own validity
    /// check anyway, and storing it would only hide the disagreement one layer
    /// further down.
    async fn download_whole_revision(
        &self,
        uid: &NodeUid,
        mtime: i64,
        fsize: u64,
    ) -> Result<(), ReadError> {
        let (mut file, path) = self.cache.create_scratch().map_err(|error| {
            error!(%uid, %error, "creating a scratch file for a repair download failed");
            ReadError::Failed
        })?;
        let outcome = self.drive.download_file_to(uid, &mut file).await;
        self.count_download(file.metadata().map_or(0, |m| m.len()));
        let stored = (|| {
            outcome.map_err(|error| {
                warn!(%uid, %error, "repair download failed");
                ReadError::Failed
            })?;
            file.sync_all().map_err(|error| {
                warn!(%uid, %error, "syncing a repair download failed");
                ReadError::Failed
            })?;
            let got = file.metadata().map(|m| m.len()).unwrap_or(0);
            if got != fsize {
                warn!(%uid, fsize, got, "repair download did not match the node size");
                return Err(ReadError::Failed);
            }
            self.cache
                .store_file(uid, mtime, fsize, &path)
                .map_err(|error| {
                    error!(%uid, %error, "adopting a repair download as cached content failed");
                    ReadError::Failed
                })
        })();
        // The blob is a hardlink to the same inode, so unlinking the scratch
        // name leaves it intact.
        let _ = std::fs::remove_file(&path);
        stored
    }

    /// Drop a repair lock's map entry once nobody else holds it, so a file
    /// repaired long ago does not keep a mutex alive forever.
    async fn release_repair_lock(&self, uid: &NodeUid, lock: Arc<tokio::sync::Mutex<()>>) {
        let mut locks = self.state.content_repairs.lock().await;
        // Two: the map's and ours. Anything more means a waiter still needs it.
        if Arc::strong_count(&lock) <= 2 {
            locks.remove(uid);
        }
    }

    /// Warm the blocks after a sequential read into the caches, in the
    /// background, so the next read finds them instead of paying a round-trip.
    ///
    /// A read that continues where the last one stopped doubles the window, up
    /// to [`PREFETCH_MAX`]; a seek drops it back to nothing and one more
    /// sequential read is needed to earn it again. Without this every read is a
    /// serial fetch/serve/stall chain: on a 100 ms link that ceilings a file at
    /// ~24 MB/s of the ~125 MB/s available, and the SDK's block concurrency is
    /// never exercised at all.
    ///
    /// Fire-and-forget, and permit-bounded ([`PREFETCH_BUDGET`]) so speculative
    /// work never sits in front of a read someone is waiting on. A failure here
    /// is not an error: the read that needs those bytes will fetch them itself.
    fn prefetch_ahead(
        &self,
        uid: &NodeUid,
        mtime: i64,
        fsize: u64,
        first: u64,
        last: u64,
        cache_blocks: bool,
    ) {
        let depth = self.state.prefetch.window(uid, first, last);
        // Under a limit that is used up, the next read needs the bandwidth more
        // than a guess about the one after it.
        if depth == 0 || !self.download_wait().is_zero() {
            return;
        }
        let geometry = self.block_geometry(uid, mtime, fsize);
        let last_block = geometry.blocks().saturating_sub(1);
        let wanted: Vec<BlockSpan> = ((last + 1)..=(last + depth).min(last_block))
            .filter_map(|bidx| geometry.span(bidx))
            .filter(|&span| {
                // Blocks already in memory need nothing; blocks already on disk
                // are cheap enough to serve that spending a round-trip to move
                // them into the ring would be the wrong trade.
                self.state
                    .block_ring
                    .lock()
                    .get(uid, mtime, fsize, span)
                    .is_none()
                    && !(cache_blocks && self.cache.has_block(uid, mtime, fsize, span))
            })
            .collect();
        if wanted.is_empty() {
            return;
        }
        let core = self.clone();
        let uid = uid.clone();
        self.rt.spawn(async move {
            let Ok(reader) = core.revision_reader(&uid, mtime, fsize).await else {
                return;
            };
            // Concurrently, for the same reason the demand path fetches its
            // misses concurrently: serially awaited blocks cost the sum of their
            // round-trips, and the reader catches up with the window before it
            // finishes.
            let mut set = tokio::task::JoinSet::new();
            for span in wanted {
                let key = (uid.clone(), mtime, fsize, span);
                let Some(claim) = core.state.claim_prefetch(key) else {
                    continue;
                };
                let (core, reader, uid) = (core.clone(), reader.clone(), uid.clone());
                set.spawn(async move {
                    let _claim = claim;
                    if let Err(error) = core
                        .fetch_block(&reader, &uid, mtime, fsize, span, cache_blocks)
                        .await
                    {
                        debug!(%uid, bidx = span.idx, ?error, "prefetch failed");
                    }
                });
            }
            while set.join_next().await.is_some() {}
        });
    }

    fn count_download(&self, bytes: u64) {
        if let Some(transfers) = self.host.transfers() {
            transfers.count_download(bytes);
        }
    }

    fn download_wait(&self) -> Duration {
        self.host
            .transfers()
            .map_or(Duration::ZERO, TransferRegistry::download_wait)
    }

    /// Wait until the download limit has room again, for at most
    /// [`LIMIT_WAIT_MAX`], or until the system goes to sleep.
    fn wait_for_limit(&self) {
        let wait = self.download_wait().min(LIMIT_WAIT_MAX);
        if wait.is_zero() {
            return;
        }
        self.rt.block_on(async {
            tokio::select! {
                () = tokio::time::sleep(wait) => {}
                () = self.host.sleep_entered() => {}
            }
        });
    }

    /// Read from the content cache, else the remote. The base-content path, with
    /// no awareness of queued writes — callers wanting the file's *current*
    /// content want [`Reads::read_range`]. Gap-filling a staged blob is the one
    /// caller that genuinely means "the base", since that is what its zeroed
    /// ranges have to be filled from.
    pub fn read_range_remote(
        &self,
        uid: &NodeUid,
        mtime: i64,
        fsize: u64,
        offset: u64,
        len: u64,
        cache_blocks: bool,
    ) -> Result<Vec<u8>, ReadError> {
        if let Some(bytes) = self.cache.read_range(uid, mtime, fsize, offset, len) {
            return Ok(bytes);
        }
        if offset >= fsize || len == 0 {
            return Ok(Vec::new());
        }
        let end = offset.saturating_add(len).min(fsize);
        let mut out = Vec::with_capacity((end - offset) as usize);
        // On the revision's own boundaries where they are known, and on the
        // 4 MiB fallback where they are not (`docs/BUGS.md` B85).
        let wanted = self.block_geometry(uid, mtime, fsize).spans(offset, end);
        let (Some(&head), Some(&tail)) = (wanted.first(), wanted.last()) else {
            return Ok(out);
        };
        let (first, last) = (head.idx, tail.idx);

        // Collect the blocks overlapping the request, serving any already cached
        // and fetching the rest concurrently. A multi-block read (e.g. a media
        // player buffering, or a large sequential read split into one FUSE call)
        // would otherwise stall on each block round-trip in turn; downloading the
        // misses in parallel saturates the connection and bounds latency at the
        // slowest single block instead of their sum.
        let mut blocks: Vec<Option<Arc<Vec<u8>>>> = Vec::with_capacity(wanted.len());
        let mut misses: Vec<BlockSpan> = Vec::new();
        for &span in &wanted {
            // The in-memory ring comes first on both paths: a streaming read has
            // no other cache at all, and a cached one would otherwise pay two
            // opens, a JSON parse and a 4 MiB read+alloc for every 128 KiB the
            // kernel asks for (audit T3).
            let hit = self.state.block_ring.lock().get(uid, mtime, fsize, span);
            let hit = hit.or_else(|| {
                if !cache_blocks {
                    return None;
                }
                let bytes = Arc::new(self.cache.cached_block(uid, mtime, fsize, span)?);
                // Promote it, so the other ~31 reads of this block are answered
                // from memory.
                self.state
                    .block_ring
                    .lock()
                    .insert(uid, mtime, fsize, span, bytes.clone());
                Some(bytes)
            });
            match hit {
                Some(b) => blocks.push(Some(b)),
                None => {
                    blocks.push(None);
                    misses.push(span);
                }
            }
        }

        if !misses.is_empty() {
            // Before the deadline starts: a read held back by the user's limit
            // is not one Drive left without an answer.
            self.wait_for_limit();
            // One deadline for the whole read, including any wait for a lost
            // link. A fetch that failed because the link went down is tried
            // once more when it is back, so a blip is a slow read, not an `EIO`.
            let deadline = Instant::now() + READ_FETCH_TIMEOUT;
            let mut retried = false;
            let fetched = loop {
                // A read parked here across a suspend aborts it (B311).
                if self.host.going_to_sleep() {
                    debug!(%uid, offset, len, "read of uncached blocks while going to sleep; failing it");
                    return Err(ReadError::Offline);
                }
                if !self.host.is_online() {
                    let wait =
                        READ_OFFLINE_WAIT.min(deadline.saturating_duration_since(Instant::now()));
                    if !self.host.wait_online(wait) {
                        debug!(%uid, offset, len, "read of uncached blocks while offline; failing it");
                        return Err(ReadError::Offline);
                    }
                }
                let fetch = async {
                    // Resolve the file's keys and block table once, then read every
                    // missing block through the shared reader. Previously each block
                    // called `download_range`, which redid that resolution per block.
                    let reader = self.revision_reader(uid, mtime, fsize).await?;

                    let mut set = tokio::task::JoinSet::new();
                    for &span in &misses {
                        let (core, reader, uid) = (self.clone(), reader.clone(), uid.clone());
                        set.spawn(async move {
                            core.fetch_block(&reader, &uid, mtime, fsize, span, cache_blocks)
                                .await
                                .map(|bytes| (span.idx, bytes))
                        });
                    }
                    let mut out = Vec::with_capacity(misses.len());
                    while let Some(joined) = set.join_next().await {
                        // A join error means the task panicked; surface it as EIO.
                        out.push(joined.map_err(|_| ReadError::Failed)??);
                    }
                    Ok::<_, ReadError>(out)
                };
                // Dropping the fetch on the deadline aborts the block tasks with
                // it; blocks that already landed stay cached for the retry. The
                // timer is built inside the runtime: a FUSE worker has no reactor
                // of its own, and building it out here panicked every remote read.
                // The system going to sleep ends the fetch as the deadline does:
                // the network is going away, and a read left waiting keeps its
                // caller out of the freezer (`docs/BUGS.md` B311).
                let budget = deadline.saturating_duration_since(Instant::now());
                let outcome = self.rt.block_on(async {
                    tokio::select! {
                        result = tokio::time::timeout(budget, fetch) => Some(result),
                        () = self.host.sleep_entered() => None,
                    }
                });
                let Some(outcome) = outcome else {
                    debug!(%uid, offset, len, "system is going to sleep; failing a read");
                    self.evict_reader(uid);
                    return Err(ReadError::Offline);
                };
                match outcome {
                    Ok(Ok(fetched)) => break fetched,
                    // The fetch saw the link go down; the top of the loop waits
                    // for it within what is left of the deadline. It may be back
                    // already, and the read failed for that (`docs/BUGS.md` B443).
                    Ok(Err(e))
                        if !retried && (e == ReadError::Offline || !self.host.is_online()) =>
                    {
                        retried = true;
                    }
                    Ok(Err(e)) => return Err(e),
                    Err(_) => {
                        warn!(
                            %uid, offset, len, secs = READ_FETCH_TIMEOUT.as_secs(),
                            "read got no answer from the network in time; failing it"
                        );
                        self.evict_reader(uid);
                        self.host.no_answer("read", READ_FETCH_TIMEOUT);
                        return Err(ReadError::Offline);
                    }
                }
            };
            for (bidx, bytes) in fetched {
                blocks[(bidx - first) as usize] = Some(bytes);
            }
        }
        // Also after a wholly-cached read: that is what keeps the window sliding
        // ahead of a sequential reader instead of stalling once it catches up.
        self.prefetch_ahead(uid, mtime, fsize, first, last, cache_blocks);

        for (span, block) in wanted.into_iter().zip(blocks) {
            let bstart = span.start;
            // Every slot is populated: cache hits up front, misses by the fetch above.
            let block = block.expect("block fetched or cached");
            // Both sources guarantee the length the geometry says the block has
            // — the cache validates it on read, the network path in `read_block`
            // — so this refuses rather than quietly contributing fewer bytes
            // than the range covers, which is what turned a bad block into a
            // truncated file (`docs/BUGS.md` B84).
            if block.len() as u64 != span.len {
                error!(
                    %uid, bidx = span.idx, len = block.len(), expected = span.len, fsize,
                    "assembling a read hit a short block"
                );
                return Err(ReadError::Failed);
            }
            let s = (offset.max(bstart) - bstart) as usize;
            let e = (end.min(bstart + block.len() as u64) - bstart) as usize;
            if s < e {
                out.extend_from_slice(&block[s..e]);
            }
        }
        Ok(out)
    }

    /// Bytes `[offset, offset + len)` of `uid`'s base revision, but only if the
    /// local caches can answer in full — the whole-file blob first, then every
    /// overlapping block. `None` the moment anything would have to be fetched.
    pub fn cached_range(
        &self,
        uid: &NodeUid,
        mtime: i64,
        fsize: u64,
        offset: u64,
        len: u64,
    ) -> Option<Vec<u8>> {
        if len == 0 {
            return Some(Vec::new());
        }
        if let Some(bytes) = self.cache.read_range(uid, mtime, fsize, offset, len) {
            return Some(bytes);
        }
        let end = offset.checked_add(len)?.min(fsize);
        if offset >= end {
            return None;
        }
        let mut out = Vec::with_capacity((end - offset) as usize);
        for span in self.block_geometry(uid, mtime, fsize).spans(offset, end) {
            let ring = self.state.block_ring.lock().get(uid, mtime, fsize, span);
            let block = match ring {
                Some(bytes) => bytes,
                None => Arc::new(self.cache.cached_block(uid, mtime, fsize, span)?),
            };
            let bstart = span.start;
            let s = (offset.max(bstart) - bstart) as usize;
            let e = (end.min(bstart + block.len() as u64) - bstart) as usize;
            if s >= e {
                return None;
            }
            out.extend_from_slice(&block[s..e]);
        }
        (out.len() as u64 == end - offset).then_some(out)
    }
}

/// The error for a call to Drive that failed: [`ReadError::Offline`] when it
/// failed for want of a link.
fn lost(offline: bool) -> ReadError {
    if offline {
        ReadError::Offline
    } else {
        ReadError::Failed
    }
}

#[cfg(test)]
mod block_ring_tests {
    use super::*;
    use pdfs_store::cache::BLOCK_SIZE;
    use proton_drive_rs::proton_sdk::ids::{LinkId, VolumeId};

    fn uid(link: &str) -> NodeUid {
        NodeUid::new(VolumeId::from("vol"), LinkId::from(link))
    }

    /// One block's worth of bytes, so byte accounting is exercised at the scale
    /// the ring actually sees.
    fn block(byte: u8) -> Arc<Vec<u8>> {
        Arc::new(vec![byte; BLOCK_SIZE as usize])
    }

    /// How many whole blocks fit before the ring starts evicting.
    fn capacity() -> u64 {
        RING_BYTES / BLOCK_SIZE
    }

    /// Block `idx` under the uniform geometry — the shape these tests are
    /// written against, since what they exercise is tagging and eviction rather
    /// than block layout.
    fn span(idx: u64) -> BlockSpan {
        BlockSpan {
            idx,
            start: idx * BLOCK_SIZE,
            len: BLOCK_SIZE,
        }
    }

    #[test]
    fn a_stored_block_is_served_back() {
        let mut ring = BlockRing::default();
        let node = uid("a");
        ring.insert(&node, 7, 100, span(3), block(0xab));
        assert_eq!(ring.get(&node, 7, 100, span(3)).map(|b| b[0]), Some(0xab));
    }

    #[test]
    fn a_block_of_another_revision_is_never_served() {
        let mut ring = BlockRing::default();
        let node = uid("a");
        ring.insert(&node, 7, 100, span(0), block(1));
        // Same node, newer revision: the tag moved, so the old bytes go.
        assert!(ring.get(&node, 8, 100, span(0)).is_none());
        assert!(ring.get(&node, 7, 101, span(0)).is_none());
    }

    #[test]
    fn a_new_revision_drops_what_the_old_one_left() {
        let mut ring = BlockRing::default();
        let node = uid("a");
        ring.insert(&node, 7, 100, span(0), block(1));
        ring.insert(&node, 8, 100, span(0), block(2));
        assert_eq!(ring.get(&node, 8, 100, span(0)).map(|b| b[0]), Some(2));
        assert_eq!(ring.bytes, BLOCK_SIZE);
    }

    #[test]
    fn the_ring_evicts_the_least_recently_used_block() {
        let mut ring = BlockRing::default();
        let node = uid("a");
        for idx in 0..capacity() {
            ring.insert(&node, 1, u64::MAX, span(idx), block(idx as u8));
        }
        // Re-reading block 0 makes block 1 the oldest instead.
        assert!(ring.get(&node, 1, u64::MAX, span(0)).is_some());
        ring.insert(&node, 1, u64::MAX, span(capacity()), block(0xff));
        assert!(ring.get(&node, 1, u64::MAX, span(0)).is_some());
        assert!(ring.get(&node, 1, u64::MAX, span(1)).is_none());
        assert_eq!(ring.bytes, RING_BYTES);
    }

    #[test]
    fn a_node_whose_last_block_ages_out_keeps_no_tag() {
        let mut ring = BlockRing::default();
        let (old, new) = (uid("old"), uid("new"));
        ring.insert(&old, 1, u64::MAX, span(0), block(1));
        for idx in 0..capacity() {
            ring.insert(&new, 1, u64::MAX, span(idx), block(2));
        }
        assert!(!ring.nodes.contains_key(&old));
        assert!(ring.nodes.contains_key(&new));
    }

    #[test]
    fn dropping_a_node_frees_only_its_own_bytes() {
        let mut ring = BlockRing::default();
        let (a, b) = (uid("a"), uid("b"));
        ring.insert(&a, 1, 100, span(0), block(1));
        ring.insert(&b, 1, 100, span(0), block(2));
        ring.drop_node(&a);
        assert!(ring.get(&a, 1, 100, span(0)).is_none());
        assert_eq!(ring.get(&b, 1, 100, span(0)).map(|x| x[0]), Some(2));
        assert_eq!(ring.bytes, BLOCK_SIZE);
    }
}

#[cfg(test)]
mod prefetch_tests {
    use super::*;
    use proton_drive_rs::proton_sdk::ids::{LinkId, VolumeId};

    fn uid(link: &str) -> NodeUid {
        NodeUid::new(VolumeId::from("vol"), LinkId::from(link))
    }

    /// Read `blocks` blocks in order, `request` bytes at a time, and return the
    /// window each block was entered with.
    fn windows_of_reads(request: u64, blocks: u64) -> Vec<u64> {
        let block = pdfs_store::cache::BLOCK_SIZE;
        let prefetch = Prefetch::default();
        let node = uid("a");
        let mut windows = Vec::new();
        let mut at = 0;
        while at < blocks * block {
            let window = prefetch.window(&node, at / block, (at + request - 1) / block);
            match at % block {
                0 => windows.push(window),
                _ => assert_eq!(window, 0, "asked for again inside a block"),
            }
            at += request;
        }
        windows
    }

    #[test]
    fn reads_smaller_than_a_block_ramp_up_too() {
        for request in [4 << 10, 128 << 10, 1 << 20, 4 << 20] {
            assert_eq!(
                windows_of_reads(request, 5),
                [PREFETCH_MIN, 4, PREFETCH_MAX, PREFETCH_MAX, PREFETCH_MAX],
                "{request} bytes at a time"
            );
        }
    }

    #[test]
    fn a_late_read_of_the_block_before_keeps_the_window() {
        let prefetch = Prefetch::default();
        let node = uid("a");
        for block in 0..3 {
            prefetch.window(&node, block, block);
        }
        assert_eq!(prefetch.window(&node, 1, 1), 0);
        assert_eq!(prefetch.window(&node, 3, 3), PREFETCH_MAX);
    }

    /// Drive files do not all have 4 MiB blocks, so a read can begin in one block
    /// and end in the next.
    #[test]
    fn a_read_across_a_block_boundary_goes_on() {
        let prefetch = Prefetch::default();
        let node = uid("a");
        let depths: Vec<u64> = (0..4)
            .map(|block| prefetch.window(&node, block, block + 1))
            .collect();
        assert_eq!(depths, vec![PREFETCH_MIN, 4, PREFETCH_MAX, PREFETCH_MAX]);
    }

    #[test]
    fn a_block_on_its_way_takes_no_second_permit() {
        let state = ReadState::default();
        let key = |idx: u64| {
            let span = pdfs_store::cache::BlockGeometry::uniform(1 << 30).span(idx);
            (uid("a"), 1, 1 << 30, span.unwrap())
        };
        let budget = PREFETCH_BUDGET as u64;
        let mut claims: Vec<_> = (0..budget - 1)
            .map(|idx| state.claim_prefetch(key(idx)).expect("the budget has room"))
            .collect();
        assert!(state.claim_prefetch(key(0)).is_none(), "claimed twice");
        claims.push(state.claim_prefetch(key(budget - 1)).expect("one is left"));
        assert!(state.claim_prefetch(key(budget)).is_none(), "over budget");
        drop(claims);
        assert!(state.claim_prefetch(key(0)).is_some(), "not given back");
    }

    #[test]
    fn a_sequential_reader_ramps_up_to_the_cap() {
        let prefetch = Prefetch::default();
        let node = uid("a");
        let depths: Vec<u64> = (0..6)
            .map(|next| prefetch.window(&node, next, next))
            .collect();
        assert_eq!(depths, vec![2, 4, 8, 8, 8, 8]);
    }

    #[test]
    fn two_readers_of_one_file_each_keep_their_window() {
        let prefetch = Prefetch::default();
        let node = uid("a");
        for block in 0..4 {
            prefetch.window(&node, block, block);
            prefetch.window(&node, 100 + block, 100 + block);
        }
        assert_eq!(prefetch.window(&node, 4, 4), PREFETCH_MAX);
        assert_eq!(prefetch.window(&node, 104, 104), PREFETCH_MAX);
    }

    #[test]
    fn a_file_read_at_random_follows_only_the_last_few_places() {
        let prefetch = Prefetch::default();
        let node = uid("a");
        for block in 1..50 {
            assert_eq!(prefetch.window(&node, block * 10, block * 10), 0);
        }
        assert_eq!(prefetch.streams.lock()[&node].len(), MAX_READERS_PER_FILE);
    }

    #[test]
    fn a_seek_forfeits_the_window() {
        let prefetch = Prefetch::default();
        let node = uid("a");
        assert_eq!(prefetch.window(&node, 0, 0), PREFETCH_MIN);
        assert_eq!(prefetch.window(&node, 40, 40), 0);
        // And has to be earned again from the bottom.
        assert_eq!(prefetch.window(&node, 41, 41), PREFETCH_MIN);
    }

    #[test]
    fn a_multi_block_read_advances_the_cursor_past_all_of_it() {
        let prefetch = Prefetch::default();
        let node = uid("a");
        assert_eq!(prefetch.window(&node, 0, 3), PREFETCH_MIN);
        assert_eq!(prefetch.window(&node, 4, 7), 4);
    }

    #[test]
    fn files_are_tracked_independently() {
        let prefetch = Prefetch::default();
        let (a, b) = (uid("a"), uid("b"));
        assert_eq!(prefetch.window(&a, 0, 0), PREFETCH_MIN);
        assert_eq!(prefetch.window(&b, 9, 9), 0);
        assert_eq!(prefetch.window(&a, 1, 1), 4);
    }

    #[test]
    fn the_stream_map_cannot_grow_without_bound() {
        let prefetch = Prefetch::default();
        for n in 0..=MAX_PREFETCH_STREAMS + 1 {
            prefetch.window(&uid(&n.to_string()), 0, 0);
        }
        assert!(prefetch.streams.lock().len() <= MAX_PREFETCH_STREAMS + 1);
    }
}

#[cfg(test)]
mod service_tests {
    use std::path::PathBuf;

    use pdfs_drive::node_size;
    use pdfs_drive::sim::fake_drive::{FakeClient, FakeDrive, Faults};
    use pdfs_store::db::Db;

    use super::*;

    /// A unique temp directory removed on drop; avoids a dev-dependency.
    struct TempDir(PathBuf);
    impl TempDir {
        fn new() -> Self {
            static N: AtomicU64 = AtomicU64::new(0);
            let p = std::env::temp_dir().join(format!(
                "pdfs-reads-{}-{}",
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

    /// Always online; goes to sleep when told to.
    #[derive(Clone)]
    struct Host {
        /// The client of a link that drops once, and is back by the time the
        /// failed call is reported.
        blip: Arc<Mutex<Option<FakeClient>>>,
        sleeping: Arc<tokio::sync::watch::Sender<bool>>,
        transfers: Arc<TransferRegistry>,
    }

    impl Host {
        fn new() -> Self {
            Self {
                blip: Arc::default(),
                sleeping: Arc::new(tokio::sync::watch::channel(false).0),
                transfers: TransferRegistry::new(),
            }
        }
    }

    impl ReadsHost for Host {
        fn is_online(&self) -> bool {
            true
        }
        fn wait_online(&self, _budget: Duration) -> bool {
            true
        }
        fn lost_link(&self, _error: &ProtonError, _what: &str) -> bool {
            let Some(client) = self.blip.lock().take() else {
                return false;
            };
            client.set_faults(Faults::none());
            true
        }
        fn no_answer(&self, _what: &str, _waited: Duration) {}
        fn going_to_sleep(&self) -> bool {
            *self.sleeping.borrow()
        }
        fn sleep_entered(&self) -> impl Future<Output = ()> + Send {
            let mut sleeping = self.sleeping.subscribe();
            async move {
                let _ = sleeping.wait_for(|s| *s).await;
            }
        }
        fn landed_uid(&self, _uid: &NodeUid) -> Option<NodeUid> {
            None
        }
        fn transfers(&self) -> Option<&TransferRegistry> {
            Some(&self.transfers)
        }
    }

    struct Fixture {
        _dir: TempDir,
        _rt: tokio::runtime::Runtime,
        client: FakeClient,
        host: Host,
        reads: Reads<Host>,
        uid: NodeUid,
        mtime: i64,
        size: u64,
        content: Vec<u8>,
    }

    /// A 10 MiB file whose blocks are 1 MiB, then 4 MiB, so no block boundary
    /// past the first falls where the 4 MiB fallback puts one.
    fn fixture() -> Fixture {
        let dir = TempDir::new();
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let drive = FakeDrive::new();
        drive.set_block_pattern(vec![1 << 20, 4 << 20]);
        let content: Vec<u8> = (0..10u32 << 20).map(|i| (i % 251) as u8).collect();
        let uid = drive.device().write("film.bin", &content);
        let client = drive.client(7, Faults::none());
        let node = rt
            .block_on(DriveApi::get_node(&client, &uid))
            .unwrap()
            .expect("the file exists");
        let db = Arc::new(Db::open(&dir.0.join("cache.db")).unwrap());
        let cache =
            Arc::new(ContentCache::open(dir.0.join("content"), dir.0.join("pins"), 0, db).unwrap());
        let host = Host::new();
        let reads = Reads::new(
            ReadState::default(),
            Arc::new(client.clone()),
            cache,
            WriteState::default(),
            rt.handle().clone(),
            host.clone(),
        );
        Fixture {
            _dir: dir,
            _rt: rt,
            client,
            host,
            reads,
            mtime: node.modification_time,
            size: node_size(&node),
            uid,
            content,
        }
    }

    impl Fixture {
        fn read(&self, offset: u64, len: u64) -> Result<Vec<u8>, ReadError> {
            self.reads
                .read_range(&self.uid, self.mtime, self.size, offset, len, true)
        }

        fn expected(&self, offset: u64, len: u64) -> &[u8] {
            let end = (offset + len).min(self.size) as usize;
            &self.content[(offset as usize).min(end)..end]
        }
    }

    #[test]
    fn ranges_across_block_boundaries_read_back_exactly() {
        let f = fixture();
        assert_eq!(f.size, 10 << 20);
        const MIB: u64 = 1 << 20;
        let ranges = [
            (0, 4096),
            (MIB - 100, 200),       // the short first block into the second
            (4 * MIB - 10, 20),     // where the fallback would cut
            (5 * MIB - 1, 2),       // the real second boundary
            (MIB - 1, 4 * MIB + 2), // one whole block and a byte either side
            (10 * MIB - 5, 100),    // past the end of the file
            (10 * MIB, 10),         // at the end
        ];
        for (offset, len) in ranges {
            let got = f.read(offset, len).unwrap();
            assert_eq!(got, f.expected(offset, len), "range {offset}+{len}");
        }
        // The first read planned on the 4 MiB fallback and learned the real
        // boundaries; a whole read on them fills every block.
        assert_eq!(f.read(0, f.size).unwrap(), f.content);
        assert_eq!(f.read(0, f.size).unwrap(), f.content);
        // Now everything is local, and the same ranges cost Drive nothing.
        let before = f.client.requests();
        for (offset, len) in ranges {
            assert_eq!(f.read(offset, len).unwrap(), f.expected(offset, len));
        }
        assert_eq!(f.client.requests(), before);
        assert!(
            f.reads
                .cached_range(&f.uid, f.mtime, f.size, MIB - 1, 2)
                .is_some()
        );
    }

    #[test]
    fn nothing_cached_means_no_local_range() {
        let f = fixture();
        let before = f.client.requests();
        assert!(
            f.reads
                .cached_range(&f.uid, f.mtime, f.size, 0, 10)
                .is_none()
        );
        assert_eq!(f.client.requests(), before);
    }

    #[test]
    fn reads_of_an_open_file_keep_to_the_download_limit() {
        let f = fixture();
        let transfers = &f.host.transfers;
        transfers.set_limits(0, 64 << 10);
        let started = Instant::now();
        assert_eq!(f.read(0, 4096).unwrap(), f.expected(0, 4096));
        assert!(started.elapsed() < Duration::from_secs(2));
        // At least a block of 1 MiB counted, which takes 16 s at this limit.
        assert!(transfers.download_wait() > Duration::from_secs(10));

        // The first read learned the file's real blocks; this one caches the
        // first of them.
        transfers.set_limits(0, 0);
        assert_eq!(f.read(0, 4096).unwrap(), f.expected(0, 4096));
        // A new limit forgets what the old one was owed.
        transfers.set_limits(0, 1 << 20);
        transfers.count_download(3 << 20);
        let started = Instant::now();
        assert_eq!(f.read(4096, 4096).unwrap(), f.expected(4096, 4096));
        assert!(started.elapsed() < Duration::from_secs(1), "a cached read");
        assert_eq!(f.read(9 << 20, 4096).unwrap(), f.expected(9 << 20, 4096));
        assert!(started.elapsed() > Duration::from_millis(1500));
    }

    #[test]
    fn a_read_held_back_by_the_limit_ends_when_the_system_goes_to_sleep() {
        let f = fixture();
        f.host.transfers.set_limits(0, 1024);
        f.host.transfers.count_download(1 << 20);
        let sleeping = f.host.sleeping.clone();
        let sleeper = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            sleeping.send_replace(true);
        });
        let started = Instant::now();
        assert_eq!(f.read(0, 4096), Err(ReadError::Offline));
        assert!(started.elapsed() < Duration::from_secs(10));
        sleeper.join().unwrap();
    }

    /// The link dropped under a read and was back before the read looked, so
    /// it was not tried again, and failed (`docs/BUGS.md` B443).
    #[test]
    fn a_read_is_tried_again_when_the_link_is_already_back() {
        let f = fixture();
        f.client.set_faults(Faults {
            fail: 1.0,
            ..Faults::none()
        });
        *f.host.blip.lock() = Some(f.client.clone());
        assert_eq!(f.read(0, 4096).as_deref(), Ok(f.expected(0, 4096)));
    }

    /// What Drive refuses while the link is up is not asked for again.
    #[test]
    fn a_read_refused_on_a_good_link_fails_at_once() {
        let f = fixture();
        f.client.set_faults(Faults {
            fail: 1.0,
            ..Faults::none()
        });
        let before = f.client.requests();
        assert_eq!(f.read(0, 4096), Err(ReadError::Failed));
        assert_eq!(f.client.requests(), before + 1);
    }

    #[test]
    fn a_stalled_fetch_ends_when_the_system_goes_to_sleep() {
        let f = fixture();
        f.client.set_faults(Faults {
            stall: 1.0,
            stall_for: Duration::from_secs(3600),
            ..Faults::none()
        });
        let sleeping = f.host.sleeping.clone();
        let sleeper = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            sleeping.send_replace(true);
        });
        let started = Instant::now();
        assert_eq!(f.read(0, 4096), Err(ReadError::Offline));
        assert!(started.elapsed() < Duration::from_secs(30));
        sleeper.join().unwrap();
        // While asleep a read fails before it asks Drive anything.
        let before = f.client.requests();
        assert_eq!(f.read(8 << 20, 4096), Err(ReadError::Offline));
        assert_eq!(f.client.requests(), before);
    }
}
