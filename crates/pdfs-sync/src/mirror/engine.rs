//! Filesystem watcher, polling, and debounce control plane.

use std::panic::AssertUnwindSafe;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use pdfs_core::control::SyncEngineState;
use tracing::error;

use std::collections::{BTreeMap, BTreeSet};

use super::trace::PassTrace;
use super::*;
use crate::local_dirty::{LocalDirty, root_id};
use crate::root::{Doubt, RootInput};

/// How long the watcher must go quiet before a burst counts as finished.
///
/// Measured from the *last* event, not the first: applications do not write a
/// file once. An editor saves by writing a temp file and renaming it over the
/// target; an export or a database dump writes continuously for as long as it
/// takes. Settling a fixed interval after the first event walks the tree while
/// the file is still growing, and uploads a torn snapshot as a real revision —
/// corrected on the next pass, but only after spending the encrypt-and-upload
/// on a file that was never in that state.
const DEBOUNCE: Duration = Duration::from_secs(2);
/// Ceiling on the settle wait, so a directory under sustained change still
/// syncs. Without it, copying a large tree in — events arriving forever —
/// would postpone the reconcile for as long as the copy ran.
const MAX_SETTLE: Duration = Duration::from_secs(30);
/// How often to re-walk remotes so changes made on other clients are pulled in.
const POLL_INTERVAL: Duration = Duration::from_secs(120);
/// How many uploads/downloads/folder-creations a reconcile runs at once. The
/// per-item work is a network round-trip, so a folder with thousands of files is
/// unusable done one-at-a-time; this bounds concurrency like the bulk-upload
/// engine does. The daemon's admission (`SyncParts::admission`) enforces it.
pub const SYNC_CONCURRENCY: usize = 8;
/// How long after a failed watch the engine tries the watches again. Each try
/// walks the folder's whole tree, so not on every burst.
const REWATCH_RETRY: Duration = Duration::from_secs(600);
/// How long after a panic outside a pass the engine starts again, doubled for
/// each one in a row up to [`RESTART_MAX`].
const RESTART_MIN: Duration = Duration::from_secs(5);
const RESTART_MAX: Duration = Duration::from_secs(600);

/// A message to the sync engine's control thread.
pub enum SyncMsg {
    /// Reconcile one folder by id (a local change, or a targeted `SyncNow`).
    Reconcile(i64),
    /// Reconcile every mirror folder (periodic poll, or startup).
    ReconcileAll,
    /// Re-read the folder set and adjust the filesystem watches (after add/remove).
    Rewatch,
    /// The daemon is tearing down: finish the current pass and end the engine
    /// thread, so the mount can join it (`docs/BUGS.md` B44).
    Stop,
}

/// Whether the engine is alive and which pass it is on, for
/// [`Core::diagnostics`] and the supervisor.
///
/// A panic in a pass used to end the engine thread. Every later add, sync-now,
/// file event and poll then went into a channel nobody read, the folder stayed
/// `syncing`, and nothing said so until a restart (`docs/BUGS.md` B259).
#[derive(Default)]
pub struct EngineHealth {
    running: AtomicBool,
    pass: Mutex<Option<PassClock>>,
    panics: AtomicU64,
    /// The folders whose watch failed, by local path.
    unwatched: Mutex<BTreeSet<PathBuf>>,
    /// The running pass's trace, while a pass runs.
    trace: Mutex<Option<PassTrace>>,
    /// The last trace of each folder's pass that got past its checks.
    traces: Mutex<BTreeMap<i64, PassTrace>>,
}

#[derive(Clone, Copy)]
struct PassClock {
    folder: i64,
    started: Instant,
    moved: Instant,
    /// When the journal last heard about this pass.
    logged: Instant,
}

/// How often a running pass says in the journal how far it has got. A pass
/// over a large folder logs nothing else between its start and its end, and
/// one cut short by a stop hours in left no trace of where the time went
/// (`docs/BUGS.md` B294).
const PASS_HEARTBEAT: Duration = Duration::from_secs(300);

impl EngineHealth {
    /// Note that the running pass reported progress. Returns the pass's folder
    /// and age once every [`PASS_HEARTBEAT`], when it is time to log it.
    pub fn moved(&self) -> Option<(i64, Duration)> {
        let mut pass = self.pass.lock();
        let pass = pass.as_mut()?;
        let now = Instant::now();
        pass.moved = now;
        if now.duration_since(pass.logged) < PASS_HEARTBEAT {
            return None;
        }
        pass.logged = now;
        Some((pass.folder, now.duration_since(pass.started)))
    }

    /// The engine's state now. `try_lock`, like the rest of the diagnostics:
    /// a report must not wait on the thing it reports about.
    pub fn report(&self) -> SyncEngineState {
        let pass = self.pass.try_lock().and_then(|pass| *pass);
        let mut traces: Vec<_> = self
            .traces
            .try_lock()
            .map(|t| t.values().map(PassTrace::summary).collect())
            .unwrap_or_default();
        if let Some(running) = self
            .trace
            .try_lock()
            .and_then(|t| t.as_ref().map(PassTrace::summary))
        {
            traces.retain(|t| t.folder_id != running.folder_id);
            traces.insert(0, running);
        }
        SyncEngineState {
            running: self.running.load(Ordering::Relaxed),
            pass_folder: pass.map(|p| p.folder),
            pass_age_secs: pass.map_or(0, |p| p.started.elapsed().as_secs()),
            pass_idle_secs: pass.map_or(0, |p| p.moved.elapsed().as_secs()),
            panics: self.panics.load(Ordering::Relaxed),
            unwatched: self
                .unwatched
                .try_lock()
                .map(|u| u.iter().map(|p| p.to_string_lossy().into_owned()).collect())
                .unwrap_or_default(),
            traces,
        }
    }

    /// Run `pass` over `folder` as the current pass. Returns `false` when it
    /// panicked: the panic ends that pass, not the engine.
    pub(super) fn contain(&self, folder: i64, pass: impl FnOnce()) -> bool {
        let now = Instant::now();
        *self.pass.lock() = Some(PassClock {
            folder,
            started: now,
            moved: now,
            logged: now,
        });
        *self.trace.lock() = Some(PassTrace::new(folder));
        let finished = std::panic::catch_unwind(AssertUnwindSafe(pass)).is_ok();
        *self.pass.lock() = None;
        if !finished {
            self.panics.fetch_add(1, Ordering::Relaxed);
            self.end_trace("panicked");
        }
        // A pass that never ended its trace was skipped (paused, on-demand,
        // stopping) and has nothing worth keeping.
        if let Some(trace) = self.trace.lock().take()
            && trace.is_ended()
        {
            self.traces.lock().insert(trace.folder_id(), trace);
        }
        finished
    }

    /// Note the folders whose watch failed. Returns those that were watched, or
    /// not there, the last time, which are the ones to tell the user about.
    pub(super) fn note_unwatched(&self, failed: BTreeSet<PathBuf>) -> Vec<PathBuf> {
        let mut unwatched = self.unwatched.lock();
        let new = failed.difference(&unwatched).cloned().collect();
        *unwatched = failed;
        new
    }

    /// Apply `f` to the running pass's trace. Does nothing outside a pass.
    pub fn trace(&self, f: impl FnOnce(&mut PassTrace)) {
        if let Some(trace) = self.trace.lock().as_mut() {
            f(trace);
        }
    }

    /// Note that the running pass ended, `how`, and return its trace for the
    /// journal.
    pub fn end_trace(&self, how: &'static str) -> Option<PassTrace> {
        let mut trace = self.trace.lock();
        let trace = trace.as_mut()?;
        trace.end(how);
        Some(trace.clone())
    }
}

/// Marks the engine running for as long as it lives.
pub(super) struct Running<'a>(&'a EngineHealth);

impl<'a> Running<'a> {
    pub(super) fn start(health: &'a EngineHealth) -> Self {
        health.running.store(true, Ordering::Relaxed);
        Self(health)
    }
}

impl Drop for Running<'_> {
    fn drop(&mut self) {
        self.0.running.store(false, Ordering::Relaxed);
        if std::thread::panicking() {
            error!("sync engine stopped by a panic; nothing syncs until the daemon restarts");
        }
    }
}

/// One folder's pass, contained: a panic in it sets the folder to `error` and
/// leaves the engine running for the next one.
fn run_pass(core: &Syncer, folder: &StoredSyncFolder) {
    if core
        .engine
        .contain(folder.id, || core.reconcile_folder(folder))
    {
        return;
    }
    core.progress_end(folder.id);
    let _ = core
        .store
        .sync_folder_set_state(folder.id, "error", folder.last_sync);
    error!(
        id = folder.id,
        path = %folder.local_path,
        "sync: pass panicked; the folder is set to error and tried again on the next poll"
    );
    core.log_activity(
        ActivityKind::Sync,
        format!("sync failed for {}", base_name(&folder.local_path)),
        "an internal error stopped the pass; it is tried again on the next poll",
        false,
    );
}

/// The pass a `Reconcile(id)` asked for. A folder removed since, or one the
/// database cannot read, is said so rather than dropped in silence.
fn run_pass_by_id(core: &Syncer, id: i64) {
    match core.store.sync_folder_get(id) {
        Ok(Some(folder)) => run_pass(core, &folder),
        Ok(None) => debug!(id, "sync: folder removed before its pass; skipping"),
        Err(e) => warn!(id, error = ?e, "sync: cannot read folder; skipping its pass"),
    }
}

/// The sync engine, run on the daemon's `pdfs-sync` thread: it owns the
/// filesystem watcher and serialises reconcile passes, and starts the periodic
/// poll thread. It receives on `rx`; senders live in [`SyncParts::tx`]. Passes
/// never overlap. Returns on [`SyncMsg::Stop`] or when the channel closes.
///
/// A panic outside a pass starts it again on the same channel, so what was
/// sent to it meanwhile is still there (`docs/BUGS.md` B259).
pub fn run(core: Syncer, rx: Receiver<SyncMsg>) {
    let health = core.engine.clone();
    let _running = Running::start(&health);
    // No pass runs before this thread starts one, so a folder in `syncing` was
    // left there by a daemon that stopped mid-pass. It would read as busy
    // until its next pass ends, which on a large folder is hours away. Not an
    // error: a shutdown that waited out its limit leaves one there too (B336).
    match core.store.sync_folders_reset_syncing() {
        Ok(0) => {}
        Ok(n) => info!(
            folders = n,
            "sync: folders left syncing by the last run set to interrupted"
        ),
        Err(e) => warn!(error = ?e, "sync: cannot reset folders left syncing"),
    }
    // An effect still `issued` was sent by a daemon that stopped before it
    // heard back: it may or may not have happened (`effect`).
    match core.store.sync_intents_move(
        effect::EffectState::Issued.name(),
        effect::EffectState::Unsure.name(),
    ) {
        Ok(0) => {}
        Ok(n) => info!(
            effects = n,
            "sync: effects the last run sent and did not hear back from"
        ),
        Err(e) => warn!(error = ?e, "sync: cannot read the effects the last run sent"),
    }
    spawn_poll(&core);
    keep_running(
        || serve(&core, &rx),
        |again_in| {
            health.panics.fetch_add(1, Ordering::Relaxed);
            // The watches went with the run that panicked. A change made until
            // they are back has no event, so the next passes walk in full.
            core.local_dirty.lost();
            core.roots.input_all(RootInput::Doubted(Doubt::WatchLost));
            error!(
                again_in_secs = again_in.as_secs(),
                "sync engine stopped by a panic outside a pass; starting it again"
            );
            core.shutdown.sleep(again_in)
        },
    );
}

/// Call `serve` until it returns. After a panic in it, `pause` is given how
/// long to wait, and says whether to go on. A run that lasted longer than
/// [`RESTART_MAX`] starts the waits from the shortest again.
pub(super) fn keep_running(mut serve: impl FnMut(), mut pause: impl FnMut(Duration) -> bool) {
    let mut wait = RESTART_MIN;
    loop {
        let started = Instant::now();
        if std::panic::catch_unwind(AssertUnwindSafe(&mut serve)).is_ok() {
            return;
        }
        if started.elapsed() > RESTART_MAX {
            wait = RESTART_MIN;
        }
        if !pause(wait) {
            return;
        }
        wait = (wait * 2).min(RESTART_MAX);
    }
}

/// Start the thread that asks for a pass over every folder once every
/// [`POLL_INTERVAL`].
fn spawn_poll(core: &Syncer) {
    let tx = core.tx.clone();
    let shutdown = core.shutdown.clone();
    let spawned = std::thread::Builder::new()
        .name("pdfs-sync-poll".into())
        .spawn(move || {
            while shutdown.sleep(POLL_INTERVAL) {
                if tx.send(SyncMsg::ReconcileAll).is_err() {
                    break;
                }
            }
        });
    if let Err(e) = spawned {
        warn!(error = %e, "sync: no poll thread; changes on Drive are found late");
    }
}

/// Watch the folders and run the passes asked for on `rx`, until a stop.
fn serve(core: &Syncer, rx: &Receiver<SyncMsg>) {
    // Paths the watcher currently covers, mapped to their folder id, so an event
    // path can be resolved back to the folder it belongs to.
    let watched: Arc<Mutex<Vec<(PathBuf, i64)>>> = Arc::new(Mutex::new(Vec::new()));

    let tx_events = core.tx.clone();
    let watched_events = watched.clone();
    let dirty = core.local_dirty.clone();
    let roots = core.roots.clone();
    let handler = move |res: notify::Result<notify::Event>| {
        let event = match res {
            Ok(event) => event,
            // Running out of inotify watches for a new subfolder, say: that
            // subfolder's changes are then found by the poll only (B262).
            // Nothing says which, so no folder's dirty set is whole now.
            Err(e) => {
                warn!(error = %e, "sync: filesystem watcher error");
                dirty.lost();
                roots.input_all(RootInput::Doubted(Doubt::WatchLost));
                return;
            }
        };
        if event.need_rescan() {
            dirty.overflowed();
            roots.input_all(RootInput::Doubted(Doubt::Overflow));
        }
        // Ignore pure metadata/access noise; content changes are what matter.
        if matches!(event.kind, notify::EventKind::Access(_)) {
            return;
        }
        let watched = watched_events.lock();
        mark_dirty(&dirty, &watched, &event.paths);
        let msg = event_target(&watched, &event.paths);
        drop(watched);
        let _ = tx_events.send(msg);
    };
    // The local walk skips symlinks, so following them here would only watch
    // trees outside the folder, and run passes over it for changes made there.
    let config = notify::Config::default().with_follow_symlinks(false);
    let mut watcher = match notify::RecommendedWatcher::new(handler, config) {
        Ok(w) => w,
        Err(e) => {
            warn!(error = %e, "filesystem watcher unavailable; sync is poll-only");
            // Still run the loop so polling and explicit SyncNow work.
            poll_only_loop(core, rx);
            return;
        }
    };

    let (mut unwatched, _) = rewatch(core, &mut watcher, &watched);
    let mut last_rewatch = Instant::now();
    run_burst(core, &HashSet::new(), true);

    while let Ok(msg) = rx.recv() {
        let mut ids: HashSet<i64> = HashSet::new();
        let mut all = false;
        let mut do_rewatch = false;
        if !classify(msg, &mut ids, &mut all, &mut do_rewatch)
            || !settle(rx, &mut ids, &mut all, &mut do_rewatch)
        {
            info!("sync engine stopping");
            return;
        }

        // A folder whose watch failed is tried again now and then, not only
        // when the folder set changes.
        if unwatched && last_rewatch.elapsed() >= REWATCH_RETRY {
            do_rewatch = true;
        }
        if do_rewatch {
            let newly;
            (unwatched, newly) = rewatch(core, &mut watcher, &watched);
            // A change made before its folder was watched has no event. A
            // folder whose root came back was watched only after the pass
            // that found it walked it, so what was written in between waits
            // for this pass, which walks it in full: its claim is not trusted
            // yet.
            ids.extend(newly);
            last_rewatch = Instant::now();
        }
        run_burst(core, &ids, all);
    }
}

/// Fallback loop when no filesystem watcher could be created: poll + SyncNow only.
fn poll_only_loop(core: &Syncer, rx: &Receiver<SyncMsg>) {
    report_all_unwatched(core);
    run_burst(core, &HashSet::new(), true);
    while let Ok(msg) = rx.recv() {
        let mut ids: HashSet<i64> = HashSet::new();
        let mut all = false;
        let mut do_rewatch = false;
        if !classify(msg, &mut ids, &mut all, &mut do_rewatch)
            || !settle(rx, &mut ids, &mut all, &mut do_rewatch)
        {
            info!("sync engine stopping");
            return;
        }
        // Folders were added, removed or came back; none of them is watched.
        if do_rewatch {
            report_all_unwatched(core);
        }
        run_burst(core, &ids, all);
    }
}

/// Run the passes one burst asked for: the folders named by id, then, when the
/// burst also holds a `ReconcileAll`, every other folder.
///
/// The named folders go first. A poll's `ReconcileAll` in the same burst used
/// to take their place, and a folder just added, which has the highest id,
/// waited behind a full pass over every other folder (`docs/BUGS.md` B260).
///
/// Skipped while sync is paused, and cut short when a pause lands between
/// passes: the resume sends a fresh [`SyncMsg::ReconcileAll`], which walks
/// everything the watcher reported meanwhile.
fn run_burst(core: &Syncer, ids: &HashSet<i64>, all: bool) {
    if core.sync_paused() {
        debug!("sync: paused, skipping reconcile");
        return;
    }
    let folders = if all {
        match core.store.sync_folder_list() {
            Ok(folders) => folders,
            Err(e) => {
                warn!(error = ?e, "sync: cannot list folders");
                Vec::new()
            }
        }
    } else {
        Vec::new()
    };
    let listed: Vec<i64> = folders.iter().map(|f| f.id).collect();
    let listed = if listed.len() > 1 {
        match core.store.sync_entry_counts() {
            Ok(counts) => smallest_first(&listed, &counts),
            Err(e) => {
                warn!(error = ?e, "sync: cannot count baseline rows; keeping the folder order");
                listed
            }
        }
    } else {
        listed
    };
    for id in burst_order(ids, &listed) {
        if core.sync_paused() {
            break;
        }
        // A folder named by id is read again: it may have been added or
        // changed after the list was read.
        match folders.iter().find(|f| f.id == id) {
            Some(folder) if !ids.contains(&id) => run_pass(core, folder),
            _ => run_pass_by_id(core, id),
        }
    }
}

/// `listed` with the folders that have the fewest baseline rows first, ties
/// in their own order.
///
/// A burst over every folder used to go by id. A folder so large that its pass
/// could not finish before the daemon stopped then took the first turn after
/// every start, and the folders after it never got one: a user who restarts to
/// get sync going waits on the same pass each time (`docs/BUGS.md` B294).
/// Small folders first keeps the large one from holding back the rest; it
/// still runs once in every burst.
pub(super) fn smallest_first(listed: &[i64], counts: &HashMap<i64, usize>) -> Vec<i64> {
    let mut order = listed.to_vec();
    order.sort_by_key(|id| counts.get(id).copied().unwrap_or(0));
    order
}

/// The order of a burst's passes: the folders named by id, lowest first, then
/// the rest of `listed` in its own order.
pub(super) fn burst_order(ids: &HashSet<i64>, listed: &[i64]) -> Vec<i64> {
    let mut order: Vec<i64> = ids.iter().copied().collect();
    order.sort_unstable();
    order.extend(listed.iter().copied().filter(|id| !ids.contains(id)));
    order
}

/// Absorb the rest of an event burst, returning once the watcher has been quiet
/// for `quiet` or `cap` has elapsed since the first event — whichever comes
/// first. The caller has already classified the event that opened the burst.
///
/// Split out with its timings as parameters so the settling behaviour can be
/// tested in milliseconds rather than in the tens of seconds the real constants
/// describe.
pub(super) fn settle_with(
    rx: &Receiver<SyncMsg>,
    ids: &mut HashSet<i64>,
    all: &mut bool,
    do_rewatch: &mut bool,
    quiet: Duration,
    cap: Duration,
) -> bool {
    let deadline = Instant::now() + cap;
    loop {
        let now = Instant::now();
        if now >= deadline {
            break;
        }
        // Never wait past the cap, however quiet the watcher goes.
        let wait = quiet.min(deadline - now);
        match rx.recv_timeout(wait) {
            // Another event: the burst is still going, so the quiet window
            // starts again from here.
            // A stop lands mid-burst: give up the rest of the burst rather
            // than settling for it, and let the caller end the loop.
            Ok(m) => {
                if !classify(m, ids, all, do_rewatch) {
                    return false;
                }
            }
            // Quiet for a full window: whatever was being written has stopped.
            Err(RecvTimeoutError::Timeout) => break,
            // Every sender is gone; the caller's loop is about to end anyway.
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    true
}

/// [`settle_with`] at the real timings.
fn settle(
    rx: &Receiver<SyncMsg>,
    ids: &mut HashSet<i64>,
    all: &mut bool,
    do_rewatch: &mut bool,
) -> bool {
    settle_with(rx, ids, all, do_rewatch, DEBOUNCE, MAX_SETTLE)
}

/// Fold one message into the pending work of the current burst. Returns `false`
/// for [`SyncMsg::Stop`], which is not work but an instruction to end the loop.
pub(super) fn classify(
    msg: SyncMsg,
    ids: &mut HashSet<i64>,
    all: &mut bool,
    rewatch: &mut bool,
) -> bool {
    match msg {
        SyncMsg::Reconcile(id) => {
            ids.insert(id);
        }
        SyncMsg::ReconcileAll => *all = true,
        SyncMsg::Rewatch => *rewatch = true,
        SyncMsg::Stop => return false,
    }
    true
}

/// The reconcile a watcher event asks for: the one mirror folder all its paths
/// lie in, so an edit in one folder does not walk every other one too. An event
/// that spans folders, or that no watched folder claims (a watch list a moment
/// out of date), falls back to every folder.
pub(super) fn event_target(watched: &[(PathBuf, i64)], paths: &[PathBuf]) -> SyncMsg {
    let mut ids = paths.iter().map(|path| {
        watched
            .iter()
            .filter(|(root, _)| path.starts_with(root))
            // The deepest root, should one mirror folder sit inside another.
            .max_by_key(|(root, _)| root.components().count())
            .map(|(_, id)| *id)
    });
    match ids.next() {
        Some(Some(first)) if ids.all(|id| id == Some(first)) => SyncMsg::Reconcile(first),
        _ => SyncMsg::ReconcileAll,
    }
}

/// Mark each of `paths` in the local dirty set of the folder it is in.
pub(super) fn mark_dirty(dirty: &LocalDirty, watched: &[(PathBuf, i64)], paths: &[PathBuf]) {
    for path in paths {
        let Some((root, id)) = watched
            .iter()
            .filter(|(root, _)| path.starts_with(root))
            .max_by_key(|(root, _)| root.components().count())
        else {
            continue;
        };
        let Ok(rel) = path.strip_prefix(root) else {
            continue;
        };
        // A name that is not UTF-8 cannot be keyed: the folder that holds
        // it is marked instead, so the walk of it reports the name it leaves
        // out.
        let parts: Vec<&str> = rel
            .components()
            .map_while(|c| c.as_os_str().to_str())
            .collect();
        dirty.mark(*id, &parts.join("/"));
    }
}

/// Bring the filesystem watches in line with the current mirror-folder set:
/// watch newly-added folders, drop removed ones. Returns whether a folder is
/// left unwatched because its watch failed, and the folders watched anew.
///
/// The watch calls run on a copy, outside the lock: the watcher's event
/// callback takes the same lock, and a backend that hands a watch request to
/// its event thread and waits for the answer would deadlock against it.
fn rewatch(
    core: &Syncer,
    watcher: &mut notify::RecommendedWatcher,
    watched: &Mutex<Vec<(PathBuf, i64)>>,
) -> (bool, Vec<i64>) {
    let Some(want) = folders_to_watch(core) else {
        return (false, Vec::new());
    };
    let mut have = watched.lock().clone();
    let before = have.clone();
    // Drop watches no longer wanted.
    for path in keep_wanted(&mut have, &want) {
        let _ = watcher.unwatch(&path);
        if let Some((_, id)) = before.iter().find(|(p, _)| *p == path) {
            core.local_dirty.forget(*id);
            core.held.forget(*id);
            core.roots.forget(*id);
        }
    }
    // A root that is gone took its watch with it, and a root made again is
    // another folder than the one watched: drop the watch, so the root is
    // watched again below.
    have.retain(|(path, id)| {
        let same = core
            .local_dirty
            .watched_root(*id)
            .is_some_and(|root| root_id(path) == Some(root));
        if !same {
            let _ = watcher.unwatch(path);
            core.local_dirty.unwatched(*id);
        }
        same
    });
    // Add newly wanted watches.
    let mut failed = BTreeSet::new();
    let mut newly = Vec::new();
    for (path, id) in &want {
        if have.iter().any(|(p, _)| p == path) {
            continue;
        }
        match watcher.watch(path, RecursiveMode::Recursive) {
            Ok(()) => {
                have.push((path.clone(), *id));
                core.local_dirty.watched(*id, root_id(path));
                newly.push(*id);
            }
            Err(e) => {
                core.local_dirty.unwatched(*id);
                // A recursive watch that fails partway keeps the watches it had
                // added. Their events would match no folder and run a pass over
                // every one, and they hold watches the next folder needs (B262).
                let _ = watcher.unwatch(path);
                failed.insert(path.clone());
                warn!(
                    path = %path.display(),
                    error = %e,
                    "sync: watch failed; the poll finds this folder's changes until a retry \
                     works. A low fs.inotify.max_user_watches is the usual cause"
                );
            }
        }
    }
    *watched.lock() = have;
    let any_failed = !failed.is_empty();
    report_unwatched(core, failed);
    (any_failed, newly)
}

/// The folders a watch belongs on, by local path and id. `None` when the
/// database cannot say.
fn folders_to_watch(core: &Syncer) -> Option<Vec<(PathBuf, i64)>> {
    match core.store.sync_folder_list() {
        Ok(folders) => Some(
            folders
                .into_iter()
                .filter(|f| f.mode == "mirror")
                .map(|f| (PathBuf::from(f.local_path), f.id))
                .collect(),
        ),
        Err(e) => {
            warn!(error = ?e, "sync: cannot list folders to watch");
            None
        }
    }
}

/// Without a watcher no folder is watched: report every one.
fn report_all_unwatched(core: &Syncer) {
    if let Some(folders) = folders_to_watch(core) {
        report_unwatched(core, folders.into_iter().map(|(path, _)| path).collect());
    }
}

/// Keep `failed`, the folders without a watch, for the diagnostics, and tell
/// the user about those that had one until now.
fn report_unwatched(core: &Syncer, failed: BTreeSet<PathBuf>) {
    for path in core.engine.note_unwatched(only_present(failed)) {
        core.log_activity(
            ActivityKind::Sync,
            format!("cannot watch {}", base_name(&path.to_string_lossy())),
            "changes to files in it are found every two minutes, not at once; raising \
             fs.inotify.max_user_watches or max_user_instances usually helps",
            false,
        );
    }
}

/// Leave out the folders that are gone, such as one on a disk that is not
/// plugged in. They cannot be watched either, but no limit is to blame, and
/// their pass says that they are missing.
pub(super) fn only_present(mut folders: BTreeSet<PathBuf>) -> BTreeSet<PathBuf> {
    folders.retain(|path| root_id(path).is_some());
    folders
}

/// Keep the watches in `have` that `want` still asks for, and return the paths
/// of the others, to unwatch.
///
/// A path is matched alone, but takes the id `want` gives it: a folder removed
/// and added again in one burst keeps its watch, and its events go to the new
/// row rather than to the removed one (`docs/BUGS.md` B272).
pub(super) fn keep_wanted(have: &mut Vec<(PathBuf, i64)>, want: &[(PathBuf, i64)]) -> Vec<PathBuf> {
    let mut dropped = Vec::new();
    have.retain_mut(|(path, id)| match want.iter().find(|(p, _)| p == path) {
        Some((_, wanted)) => {
            *id = *wanted;
            true
        }
        None => {
            dropped.push(path.clone());
            false
        }
    });
    dropped
}

// ---- reconcile ------------------------------------------------------------
