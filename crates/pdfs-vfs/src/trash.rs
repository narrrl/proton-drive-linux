//! The Drive trash as the front-ends see it: listing it, refreshing that
//! listing in the background, restoring from it, deleting from it for good.

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use futures::StreamExt as _;
use pdfs_core::control::{DirEntry, ErrorKind};
use pdfs_core::lifecycle::ServiceBoard;
use pdfs_core::timestamp::now_secs;
use pdfs_core::{CoreError, CoreResult};
use pdfs_drive::{DriveApi, node_size, parse_uid};
use pdfs_store::db::{Db, StoredTrash};
use proton_drive_rs::TrashedNode;
use proton_drive_rs::proton_sdk::error::ProtonError;
use proton_drive_rs::proton_sdk::ids::NodeUid;
use tracing::{debug, info, warn};

use crate::drain::{TRASH_SYNCED_MS, now_millis};
use crate::writes::WriteState;

/// How long the stored trash listing is served before it is refreshed. Short,
/// because the trash is the one listing a user changes and then immediately
/// looks at — though our own mutations also invalidate it outright, so this
/// only covers other clients.
const TRASH_TTL: Duration = Duration::from_secs(60);
/// How many trashed nodes are materialized per
/// [`ProtonDriveClient::enumerate_nodes`] call, and persisted as a batch. The
/// trash of an account that has been through a conflict storm runs to thousands
/// of nodes, each costing an S2K unlock, so a single all-or-nothing call can
/// take minutes and lose everything it decrypted if it fails. Same value as the
/// SDK's own `MAX_BATCH_COUNT`: one chunk is exactly one request.
const TRASH_MATERIALIZE_CHUNK: usize = 150;
/// How long a `ListTrash` request waits for a first-ever refresh before
/// answering with whatever has materialized so far.
///
/// The refresh keeps running in the background either way — this bounds the
/// *reply*, not the work. It has to stay well under the front-ends' 120 s
/// control-socket read timeout (`pdfs_core::control`), because a request that
/// outlives that timeout is a hang from the user's side: the client gives up,
/// the user asks again, and the daemon accumulates another refresh.
const TRASH_FIRST_WAIT: Duration = Duration::from_secs(20);
/// How long one server call of a trash refresh may take before the refresh
/// gives up.
///
/// Refreshes are single-flight, so a call that never returns wedges the trash
/// listing for the life of the daemon: every later request joins the stuck
/// refresh, times out, and answers with the listing from before it. That hid
/// a just-trashed folder from a permanent delete for as long as the daemon ran
/// (`docs/BUGS.md` B103). One call is one request, so this is generous.
const TRASH_CALL_TIMEOUT: Duration = Duration::from_secs(120);
/// Set when a trash refresh finishes and cleared when one starts, so it is only
/// present while the stored listing is the whole trash as of some moment. A node
/// that a refresh finds and that listing lacks went to the trash since then; one
/// found after an interrupted refresh may have been there all along. Unlike
/// [`TRASH_SYNCED_MS`], our own mutations leave it alone.
const TRASH_COMPLETE_MS: &str = "trash_complete_ms";

/// `call`, failed with a remote error once it has run for
/// [`TRASH_CALL_TIMEOUT`].
async fn within_trash_call<T>(what: &str, call: impl Future<Output = T>) -> CoreResult<T> {
    tokio::time::timeout(TRASH_CALL_TIMEOUT, call)
        .await
        .map_err(|_| {
            CoreError::new(
                ErrorKind::Remote,
                format!("{what}: no answer within {}s", TRASH_CALL_TIMEOUT.as_secs()),
            )
        })
}

/// Whether a trash refresh is running, and the wake-up for requests waiting
/// on its progress.
#[derive(Clone, Default)]
pub struct TrashState {
    /// True while a background refresh of the trash is already running, so a
    /// burst of requests against a stale listing starts one refresh.
    trash_refreshing: Arc<AtomicBool>,
    /// Fires whenever a trash refresh persists a batch or finishes, so a
    /// `ListTrash` request waiting on a first-ever refresh wakes on progress
    /// instead of polling or blocking for the whole run. See
    /// [`Trash::await_trash_refresh`].
    trash_progress: Arc<tokio::sync::Notify>,
}

/// The Drive trash as a service: listing it, refreshing that listing, and
/// restoring or deleting from it.
///
/// It holds only the handles it calls, and reaches the mounted trees through
/// [`TrashHost`]. A clone shares everything, which is how a refresh moves onto a
/// background task.
#[derive(Clone)]
pub struct Trash {
    drive: Arc<dyn DriveApi>,
    rt: tokio::runtime::Handle,
    db: Arc<Db>,
    services: ServiceBoard,
    writes: WriteState,
    jobs: TrashState,
    host: Arc<dyn TrashHost>,
}

/// What the trash needs from the mounted trees.
pub trait TrashHost: Send + Sync {
    /// Re-enumerate these folders on next access, in every mount, because a
    /// restored node reappears under one of them.
    fn invalidate_listings_of(&self, parents: &[NodeUid]);
    /// Forget nodes the server no longer has, in every mount, with any cached
    /// content they own.
    fn drop_local(&self, uids: &[NodeUid]);
    /// The stored listing changed: tell whoever shows it.
    fn changed(&self);
}

impl Trash {
    /// The trash of the account behind `drive`. Every service of one daemon
    /// gets the same `jobs`, so they join one refresh.
    pub fn new(
        drive: Arc<dyn DriveApi>,
        rt: tokio::runtime::Handle,
        db: Arc<Db>,
        services: ServiceBoard,
        writes: WriteState,
        jobs: TrashState,
        host: Arc<dyn TrashHost>,
    ) -> Self {
        Self {
            drive,
            rt,
            db,
            services,
            writes,
            jobs,
            host,
        }
    }

    /// List the account's trash, from the DB. Trashed nodes are outside the
    /// mounted tree — the FUSE side forgot them when they were trashed — so the
    /// listing is persisted in its own table rather than derived from `State`, and
    /// each entry is identified by its uid (its only remaining handle) with an
    /// empty path.
    ///
    /// Stale-while-revalidate, like the photos timeline: a persisted listing comes
    /// back at DB speed and is refreshed in the background past [`TRASH_TTL`].
    /// Our own trash mutations invalidate it outright (see
    /// [`Trash::invalidate_trash`]), so the TTL only covers changes made elsewhere.
    ///
    /// The refresh always runs *off* the request: a never-fetched trash waits for
    /// it, but only for [`TRASH_FIRST_WAIT`], and then answers with the batches
    /// that have landed so far. Blocking the request on the whole refresh is what
    /// made a large trash unlistable — the refresh outran the front-end's read
    /// timeout, the user asked again, and each attempt left another full refresh
    /// grinding in the daemon (`docs/BUGS.md` B72).
    pub fn list_trash(&self) -> CoreResult<Vec<DirEntry>> {
        let never_fetched = self.db.state_i64(TRASH_SYNCED_MS).ok().flatten().is_none();
        if never_fetched || listing_stale(&self.db, TRASH_SYNCED_MS, TRASH_TTL) {
            self.spawn_trash_refresh();
        }
        if never_fetched {
            self.await_trash_refresh(TRASH_FIRST_WAIT);
        }

        let items = self.db.trash_list().map_err(CoreError::from)?;
        let trashed: HashSet<&str> = items.iter().map(|item| item.uid.as_str()).collect();
        let trashed_parents: Vec<Option<String>> = items
            .iter()
            .map(|item| {
                item.parent_uid
                    .clone()
                    .filter(|parent| trashed.contains(parent.as_str()))
            })
            .collect();
        // Most of a trash comes from a handful of folders.
        let mut origins: HashMap<String, Option<String>> = HashMap::new();
        Ok(items
            .into_iter()
            .zip(trashed_parents)
            .map(|(item, trashed_parent)| DirEntry {
                trashed_from: item.parent_uid.as_ref().and_then(|parent| {
                    origins
                        .entry(parent.clone())
                        .or_insert_with(|| self.db.node_path(parent).ok().flatten())
                        .clone()
                }),
                trashed_parent,
                trashed_at: item.trashed_at.unwrap_or(0),
                name: item.name,
                is_dir: item.is_dir,
                size: item.size.max(0) as u64,
                modified: item.mtime,
                // A trashed node can't be pinned or served from the mount, so its
                // content is never current cache: report neither.
                pinned: false,
                pinned_by_folder: false,
                cached: false,
                uid: item.uid,
                path: String::new(),
                role: String::new(),
                shared_by: String::new(),
                shared_at: 0,
                shared_by_unverified: false,
                issue: None,
            })
            .collect())
    }

    /// What a trashed folder holds: its children on the server, and the
    /// stored trash entries trashed inside it before it went.
    pub fn list_trashed_folder(&self, uid: &str) -> CoreResult<Vec<DirEntry>> {
        let folder =
            parse_uid(uid).ok_or_else(|| CoreError::invalid(format!("invalid uid: {uid}")))?;
        let children = self
            .rt
            .block_on(within_trash_call(
                "enumerate trashed folder",
                self.drive.enumerate_folder_children_node_uids(&folder),
            ))?
            .map_err(|e| CoreError::from_api(&e, "enumerate trashed folder"))?;
        let mut nodes = Vec::with_capacity(children.len());
        for chunk in children.chunks(TRASH_MATERIALIZE_CHUNK) {
            nodes.extend(
                self.rt
                    .block_on(within_trash_call(
                        "enumerate nodes",
                        self.drive.enumerate_trashed_nodes_light(chunk),
                    ))?
                    .map_err(|e| CoreError::from_api(&e, "enumerate nodes"))?,
            );
        }
        let stored = self.db.trash_list().map_err(CoreError::from)?;
        let stored_at: HashMap<&str, Option<i64>> = stored
            .iter()
            .map(|item| (item.uid.as_str(), item.trashed_at))
            .collect();
        let mut entries: Vec<DirEntry> = nodes
            .iter()
            .map(|TrashedNode { node, trash_time }| {
                let uid = node.uid.to_string();
                let trashed_at = trash_time
                    .or_else(|| stored_at.get(uid.as_str()).copied().flatten())
                    .unwrap_or(0);
                trashed_entry(
                    uid,
                    node.name.clone(),
                    node.is_folder(),
                    node_size(node) as i64,
                    node.modification_time,
                    trashed_at,
                    folder.to_string(),
                )
            })
            .collect();
        let listed: HashSet<String> = entries.iter().map(|e| e.uid.clone()).collect();
        entries.extend(
            stored
                .into_iter()
                .filter(|item| {
                    item.parent_uid.as_deref() == Some(uid) && !listed.contains(&item.uid)
                })
                .map(|item| {
                    trashed_entry(
                        item.uid,
                        item.name,
                        item.is_dir,
                        item.size,
                        item.mtime,
                        item.trashed_at.unwrap_or(0),
                        folder.to_string(),
                    )
                }),
        );
        entries.sort_by(|a, b| {
            b.is_dir
                .cmp(&a.is_dir)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        Ok(entries)
    }

    /// Re-fetch the trash listing from the server and persist it.
    ///
    /// Only nodes the stored listing does not hold yet are read, and light: a
    /// trashed file needs no content key, so none is unlocked. Each chunk of
    /// [`TRASH_MATERIALIZE_CHUNK`] is stored as it lands, so a large trash
    /// fills the page while it loads. Rows the server no longer lists go once
    /// the whole listing is in, never earlier.
    pub async fn refresh_trash(&self) -> CoreResult<()> {
        let started = Instant::now();
        let uids = within_trash_call("enumerate trash", self.drive.enumerate_trash_node_uids())
            .await?
            .map_err(|e| CoreError::from_api(&e, "enumerate trash"))?;
        info!(
            count = uids.len(),
            elapsed_ms = started.elapsed().as_millis() as u64,
            "trash refresh: enumerated"
        );

        let seen = self.db.trash_seen().unwrap_or_default();
        let complete = self
            .db
            .state_i64(TRASH_COMPLETE_MS)
            .ok()
            .flatten()
            .is_some();
        let now = now_secs();

        let listed: HashSet<String> = uids.iter().map(ToString::to_string).collect();
        let removed = self.db.trash_retain(&listed).map_err(CoreError::from)?;
        if removed > 0 {
            self.jobs.trash_progress.notify_waiters();
        }
        let missing: Vec<NodeUid> = uids
            .into_iter()
            .filter(|uid| !seen.contains_key(&uid.to_string()))
            .collect();
        let mut materialized = 0usize;
        for chunk in missing.chunks(TRASH_MATERIALIZE_CHUNK) {
            let chunk_started = Instant::now();
            let nodes = within_trash_call(
                "enumerate nodes",
                self.drive.enumerate_trashed_nodes_light(chunk),
            )
            .await?
            .map_err(|e| CoreError::from_api(&e, "enumerate nodes"))?;
            let items: Vec<StoredTrash> = nodes
                .into_iter()
                .map(|TrashedNode { node, trash_time }| {
                    let uid = node.uid.to_string();
                    StoredTrash {
                        trashed_at: trash_time
                            .or_else(|| first_seen_in_trash(&seen, &uid, complete, now)),
                        uid,
                        name: node.name.clone(),
                        is_dir: node.is_folder(),
                        size: node_size(&node) as i64,
                        mtime: node.modification_time,
                        // The folder the node will go back to, which is also what
                        // tells a restore whether that folder is itself in the trash.
                        parent_uid: node.parent_uid.as_ref().map(|uid| uid.to_string()),
                    }
                })
                .collect();
            materialized += items.len();
            self.db.trash_upsert(&items).map_err(CoreError::from)?;
            self.jobs.trash_progress.notify_waiters();
            self.host.changed();
            debug!(
                materialized,
                total = missing.len(),
                chunk_ms = chunk_started.elapsed().as_millis() as u64,
                "trash refresh: batch"
            );
        }

        let _ = self.db.set_state_i64(TRASH_SYNCED_MS, now_millis());
        let _ = self.db.set_state_i64(TRASH_COMPLETE_MS, now_millis());
        info!(
            count = listed.len(),
            new = materialized,
            removed,
            elapsed_ms = started.elapsed().as_millis() as u64,
            "trash refresh: done"
        );
        Ok(())
    }

    /// Refresh the trash off the request path. At most one refresh at a time —
    /// including the one a first-ever [`Trash::list_trash`] waits on, so a burst
    /// of requests against an unfetched trash joins one refresh instead of
    /// starting one apiece.
    pub fn spawn_trash_refresh(&self) {
        if self.jobs.trash_refreshing.swap(true, Ordering::SeqCst) {
            return;
        }
        let this = self.clone();
        self.services
            .spawn_task_job(&self.rt, "pdfs-trash-refresh", async move {
                let refreshed = this.refresh_trash().await;
                this.jobs.trash_refreshing.store(false, Ordering::SeqCst);
                match refreshed {
                    Ok(_) => this.host.changed(),
                    Err(e) => warn!(error = %e, "background trash refresh failed"),
                }
                // After the flag, so a waiter that wakes on this sees it cleared.
                this.jobs.trash_progress.notify_waiters();
            });
    }

    /// Wait for the in-flight trash refresh to make progress, for at most
    /// `budget`. Returns early when it finishes; never cancels it — the refresh
    /// is a detached task, so giving up here costs the work nothing.
    pub fn await_trash_refresh(&self, budget: Duration) {
        let deadline = Instant::now() + budget;
        self.rt.block_on(async {
            while self.jobs.trash_refreshing.load(Ordering::SeqCst) {
                let Some(left) = deadline.checked_duration_since(Instant::now()) else {
                    break;
                };
                let notified = self.jobs.trash_progress.notified();
                tokio::pin!(notified);
                // Register before re-checking the flag: a refresh that finishes
                // in between must not leave us waiting for a notify that has
                // already fired.
                notified.as_mut().enable();
                if !self.jobs.trash_refreshing.load(Ordering::SeqCst) {
                    break;
                }
                if tokio::time::timeout(left, notified).await.is_err() {
                    warn!(
                        budget_s = budget.as_secs(),
                        "trash refresh still running; answering with what has materialized"
                    );
                    break;
                }
            }
        });
    }

    /// Drop the persisted trash listing's freshness stamp after we changed the
    /// trash ourselves. The next Trash page then *waits* for a fresh listing
    /// rather than painting one from before the mutation — the user just made the
    /// change and is about to look straight at it.
    pub fn invalidate_trash(&self) {
        invalidate_trash(&self.db);
    }

    /// Restore trashed nodes to the folders they were trashed from, together
    /// with the rest of the trashed tree they belong to.
    ///
    /// The trash is a flat list, but a user deletes a shape: a folder, and often
    /// items inside it that were trashed separately beforehand. Restoring one of
    /// those in isolation is not what anyone means by it — a folder would come
    /// back without the contents that were deleted with it, and a file would come
    /// back inside a folder that is still in the trash, which is to say nowhere
    /// the user can see. So a restore takes the whole connected piece:
    /// every trashed descendant of what was asked for, and every trashed ancestor
    /// above it. See [`expand_restore`] for the exact rule.
    ///
    /// The waves are restored shallowest first, because a node cannot be put back
    /// under a parent that is still trashed.
    ///
    /// The destination parents are read *before* the restore — a restored node
    /// reappears in a listing the daemon may already have cached, so each one is
    /// invalidated and re-enumerated on next access.
    pub fn restore(&self, uids: &[String]) -> CoreResult<usize> {
        let requested = parse_uids(uids)?;
        // A listing we could not read is not a reason to refuse the restore: it
        // only costs the expansion, and the requested nodes still go back.
        let relations = self.db.trash_parents().unwrap_or_default();
        let waves = expand_restore(uids, &relations);
        let waves: Vec<Vec<NodeUid>> = if waves.is_empty() {
            vec![requested.clone()]
        } else {
            waves
                .iter()
                .map(|wave| {
                    wave.iter()
                        .filter_map(|uid| parse_uid(uid))
                        .collect::<Vec<_>>()
                })
                .filter(|wave: &Vec<NodeUid>| !wave.is_empty())
                .collect()
        };

        let all: Vec<NodeUid> = waves.iter().flatten().cloned().collect();
        let parents: Vec<NodeUid> = self
            .rt
            .block_on(self.drive.enumerate_nodes(&all))
            .map_err(|e| CoreError::from_api(&e, "enumerate nodes"))?
            .into_iter()
            .filter_map(|n| n.parent_uid)
            .collect();
        // Streamed per-node outcomes: a uid the server refuses (already restored,
        // gone) leaves the rest of the batch restored, and each node is unhidden
        // as *its* batch lands rather than after the last one — a daemon killed
        // half way through a large restore leaves local state describing what the
        // server actually did. Only a batch that restored nothing is an error the
        // caller can act on.
        let mut restored: Vec<NodeUid> = Vec::with_capacity(all.len());
        let mut first_error: Option<ProtonError> = None;
        for wave in &waves {
            self.rt
                .block_on(async {
                    let mut outcomes = std::pin::pin!(self.drive.restore_nodes_streaming(wave));
                    while let Some(item) = outcomes.next().await {
                        let (uid, outcome) = item?;
                        match outcome {
                            Ok(()) => {
                                self.writes.unhide(&uid);
                                if let Err(e) = self.db.forget_landed_places(&uid.to_string()) {
                                    warn!(%uid, error = %e, "db forget_landed_places failed");
                                }
                                restored.push(uid);
                            }
                            Err(e) => {
                                warn!(%uid, error = %e, "restore failed for a node");
                                first_error.get_or_insert(e);
                            }
                        }
                    }
                    Ok::<(), ProtonError>(())
                })
                .map_err(|e| CoreError::from_api(&e, "restore"))?;
        }
        if restored.is_empty()
            && let Some(error) = first_error
        {
            return Err(CoreError::from_api(&error, "restore"));
        }
        // Keyed by uid, so it applies to every mount: a restored node reappears
        // in whichever mounts show its parent, not only the primary one.
        self.host.invalidate_listings_of(&parents);
        let back: Vec<String> = restored.iter().map(ToString::to_string).collect();
        let _ = self.db.trash_remove(&back);
        self.invalidate_trash();
        Ok(restored.len())
    }

    /// Permanently delete trashed nodes. Irreversible on the server; locally it
    /// drops any metadata and cached content the node still owns.
    pub fn delete_forever(&self, uids: &[String]) -> CoreResult<usize> {
        let parsed = parse_uids(uids)?;
        // Streamed, and each node's local state is dropped as its batch lands.
        // A permanent delete is irreversible, so the useful property is that a
        // daemon interrupted mid-batch has already forgotten exactly the nodes
        // the server destroyed — never more, never fewer.
        let mut deleted = 0usize;
        let mut gone: Vec<String> = Vec::new();
        let mut first_error: Option<ProtonError> = None;
        self.rt
            .block_on(async {
                let mut outcomes = std::pin::pin!(self.drive.delete_nodes_streaming(&parsed));
                while let Some(item) = outcomes.next().await {
                    let (uid, outcome) = item?;
                    match outcome {
                        Ok(()) => {
                            self.host.drop_local(std::slice::from_ref(&uid));
                            gone.push(uid.to_string());
                            deleted += 1;
                        }
                        Err(e) => {
                            warn!(%uid, error = %e, "permanent delete failed for a node");
                            first_error.get_or_insert(e);
                        }
                    }
                }
                Ok::<(), ProtonError>(())
            })
            .map_err(|e| CoreError::from_api(&e, "delete"))?;
        if deleted == 0
            && let Some(error) = first_error
        {
            return Err(CoreError::from_api(&error, "delete"));
        }
        let _ = self.db.trash_remove(&gone);
        self.invalidate_trash();
        Ok(deleted)
    }

    /// Permanently delete everything in the trash.
    ///
    /// The stored listing says what goes, so the blobs of items trashed by
    /// another client, which this daemon may still hold, are reclaimed too. It
    /// is not read from the server again first: on a large trash that listing
    /// is what kept the delete from ever being sent (`docs/BUGS.md` B293).
    /// The stored listing is cleared at once, and the server is asked again
    /// after [`TRASH_TTL`], so anything it still holds then shows up again.
    pub fn empty_trash(&self) -> CoreResult<usize> {
        let uids: Vec<String> = self
            .db
            .trash_seen()
            .map_err(CoreError::from)?
            .into_keys()
            .collect();
        self.rt
            .block_on(within_trash_call("empty trash", self.drive.empty_trash()))?
            .map_err(|e| CoreError::from_api(&e, "empty trash"))?;
        let parsed: Vec<NodeUid> = uids.iter().filter_map(|uid| parse_uid(uid)).collect();
        self.host.drop_local(&parsed);
        let _ = self.db.trash_replace(&[]);
        let _ = self.db.set_state_i64(TRASH_SYNCED_MS, now_millis());
        self.host.changed();
        Ok(uids.len())
    }
}

/// An entry inside a trashed folder, for [`Trash::list_trashed_folder`].
fn trashed_entry(
    uid: String,
    name: String,
    is_dir: bool,
    size: i64,
    mtime: i64,
    trashed_at: i64,
    parent: String,
) -> DirEntry {
    DirEntry {
        name,
        is_dir,
        size: size.max(0) as u64,
        modified: mtime,
        pinned: false,
        pinned_by_folder: false,
        cached: false,
        uid,
        path: String::new(),
        role: String::new(),
        shared_by: String::new(),
        shared_at: 0,
        shared_by_unverified: false,
        trashed_at,
        trashed_from: None,
        trashed_parent: Some(parent),
        issue: None,
    }
}

/// When a node a trash refresh found went to the trash, as far as the daemon
/// can tell. A node the stored listing already had keeps the time it had. A new
/// one went there since the last refresh, so now is close, but only when that
/// refresh saw the whole trash (`complete`): after a first or interrupted one,
/// a node missing from the listing may be years old, and no date beats a wrong
/// one.
fn first_seen_in_trash(
    seen: &HashMap<String, Option<i64>>,
    uid: &str,
    complete: bool,
    now: i64,
) -> Option<i64> {
    match seen.get(uid) {
        Some(at) => *at,
        None if complete => Some(now),
        None => None,
    }
}

/// Expand a restore request across the trashed tree, and order it so a parent is
/// always restored before its children.
///
/// `relations` is the persisted trash listing as `(uid, parent_uid)` pairs; a
/// parent that is not itself in the listing is a live folder, which ends the
/// walk upward. The rule is:
///
/// - every trashed descendant of a requested node joins the restore, so a folder
///   comes back with the items that were trashed inside it;
/// - every trashed ancestor of a requested node joins it too, so a file never
///   lands in a folder that is still in the trash;
/// - a requested uid the listing does not know about is restored on its own,
///   because a stale or half-materialised listing must not silently drop it.
///
/// The result is one wave per depth, shallowest first. Waves are disjoint and
/// together contain each uid exactly once.
fn expand_restore(
    requested: &[String],
    relations: &[(String, Option<String>)],
) -> Vec<Vec<String>> {
    let parents: HashMap<&str, Option<&str>> = relations
        .iter()
        .map(|(uid, parent)| (uid.as_str(), parent.as_deref()))
        .collect();
    let mut children: HashMap<&str, Vec<&str>> = HashMap::new();
    for (uid, parent) in relations {
        // Only a trashed parent: a live one keeps its child as a root here.
        if let Some(parent) = parent.as_deref()
            && parents.contains_key(parent)
        {
            children.entry(parent).or_default().push(uid.as_str());
        }
    }

    let mut selected: HashSet<&str> = HashSet::new();
    for uid in requested {
        let uid = uid.as_str();
        if !parents.contains_key(uid) {
            selected.insert(uid);
            continue;
        }
        // Upward: every trashed ancestor, so the destination folder exists again.
        let mut cursor = Some(uid);
        while let Some(current) = cursor {
            // A parent outside the listing is live: the walk stops under it.
            if !parents.contains_key(current) || !selected.insert(current) {
                break;
            }
            cursor = parents.get(current).copied().flatten();
        }
        // Downward: the whole trashed subtree, so the folder comes back full.
        let mut stack = vec![uid];
        while let Some(current) = stack.pop() {
            for child in children.get(current).into_iter().flatten() {
                if selected.insert(child) {
                    stack.push(child);
                }
            }
        }
    }

    // Depth within the *trash*, not within the drive: a node whose parent is live
    // (or unknown) is at depth 0 and can be restored straight away.
    let mut waves: Vec<Vec<String>> = Vec::new();
    for uid in &selected {
        let mut depth = 0usize;
        let mut cursor = parents.get(uid).copied().flatten();
        // Only trashed ancestors count, and the walk is bounded by the listing's
        // size: server data that somehow describes a cycle must not spin here.
        while let Some(current) = cursor
            && parents.contains_key(current)
            && depth < parents.len()
        {
            depth += 1;
            cursor = parents.get(current).copied().flatten();
        }
        if waves.len() <= depth {
            waves.resize(depth + 1, Vec::new());
        }
        waves[depth].push((*uid).to_string());
    }
    // Stable output, so a restore of the same trash is the same sequence of calls
    // every time — the batches are what shows up in the log and in the tests.
    for wave in &mut waves {
        wave.sort();
    }
    waves.retain(|wave| !wave.is_empty());
    waves
}

/// Mark the stored trash listing stale, so the next listing waits for a
/// fresh one.
pub fn invalidate_trash(db: &Db) {
    let _ = db.clear_state(TRASH_SYNCED_MS);
}

/// Whether the listing stamped under `key` is older than `ttl`, or was never
/// stamped.
pub fn listing_stale(db: &Db, key: &str, ttl: Duration) -> bool {
    match db.state_i64(key).ok().flatten() {
        Some(ms) => now_millis().saturating_sub(ms) >= ttl.as_millis() as i64,
        None => true,
    }
}

/// The nodes a front-end named by uid. An empty list or a malformed uid is a
/// mistake of the caller.
pub fn parse_uids(uids: &[String]) -> CoreResult<Vec<NodeUid>> {
    if uids.is_empty() {
        return Err(CoreError::invalid("no nodes given"));
    }
    uids.iter()
        .map(|u| parse_uid(u).ok_or_else(|| CoreError::invalid(format!("invalid uid: {u}"))))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `(uid, parent)` pairs in the shape [`Db::trash_parents`] returns.
    fn relations(pairs: &[(&str, Option<&str>)]) -> Vec<(String, Option<String>)> {
        pairs
            .iter()
            .map(|(uid, parent)| (uid.to_string(), parent.map(str::to_string)))
            .collect()
    }

    fn uids(values: &[&str]) -> Vec<String> {
        values.iter().map(|v| v.to_string()).collect()
    }

    /// Restoring a folder brings back what was trashed inside it, and the folder
    /// goes first: the server has nowhere to put a child whose parent is trashed.
    #[test]
    fn restoring_a_folder_restores_its_trashed_contents_parents_first() {
        let trash = relations(&[
            ("dir", Some("live")),
            ("file", Some("dir")),
            ("deep", Some("sub")),
            ("sub", Some("dir")),
        ]);
        assert_eq!(
            expand_restore(&uids(&["dir"]), &trash),
            vec![
                vec!["dir".to_string()],
                vec!["file".to_string(), "sub".to_string()],
                vec!["deep".to_string()],
            ]
        );
    }

    /// Restoring a file inside a trashed folder restores the folder too —
    /// otherwise the file comes back somewhere the user cannot reach.
    #[test]
    fn restoring_content_restores_the_trashed_parents_above_it() {
        let trash = relations(&[
            ("dir", Some("live")),
            ("sub", Some("dir")),
            ("file", Some("sub")),
            ("other", Some("dir")),
        ]);
        // `other` is a sibling of `sub`, not an ancestor of `file`: it stays put.
        assert_eq!(
            expand_restore(&uids(&["file"]), &trash),
            vec![
                vec!["dir".to_string()],
                vec!["sub".to_string()],
                vec!["file".to_string()],
            ]
        );
    }

    /// A node whose parent is not in the trash is already at the top: one wave,
    /// no ancestors invented.
    #[test]
    fn a_node_under_a_live_parent_restores_on_its_own() {
        let trash = relations(&[("file", Some("live")), ("elsewhere", None)]);
        assert_eq!(
            expand_restore(&uids(&["file"]), &trash),
            vec![vec!["file".to_string()]]
        );
    }

    /// The listing is materialised in chunks and can be stale, so a uid it does
    /// not know about must still be restored rather than dropped.
    #[test]
    fn an_unlisted_uid_is_still_restored() {
        let trash = relations(&[("dir", None)]);
        assert_eq!(
            expand_restore(&uids(&["missing"]), &trash),
            vec![vec!["missing".to_string()]]
        );
    }

    /// Asking for both a folder and something inside it restores each node once.
    #[test]
    fn overlapping_requests_do_not_duplicate_nodes() {
        let trash = relations(&[("dir", None), ("file", Some("dir"))]);
        assert_eq!(
            expand_restore(&uids(&["dir", "file"]), &trash),
            vec![vec!["dir".to_string()], vec!["file".to_string()]]
        );
    }

    /// A node keeps the time it was first seen in the trash; a new one is dated
    /// now only when the previous refresh saw the whole trash.
    #[test]
    fn trash_dates_are_kept_and_only_guessed_after_a_complete_refresh() {
        let seen = HashMap::from([("old".to_string(), Some(5)), ("unknown".to_string(), None)]);
        assert_eq!(first_seen_in_trash(&seen, "old", true, 9), Some(5));
        assert_eq!(first_seen_in_trash(&seen, "old", false, 9), Some(5));
        assert_eq!(first_seen_in_trash(&seen, "unknown", true, 9), None);
        assert_eq!(first_seen_in_trash(&seen, "new", true, 9), Some(9));
        assert_eq!(first_seen_in_trash(&seen, "new", false, 9), None);
    }

    /// A parent chain that loops back on itself must terminate.
    #[test]
    fn a_cyclic_listing_terminates() {
        let trash = relations(&[("a", Some("b")), ("b", Some("a"))]);
        let waves = expand_restore(&uids(&["a"]), &trash);
        let total: usize = waves.iter().map(Vec::len).sum();
        assert_eq!(total, 2);
    }
}
