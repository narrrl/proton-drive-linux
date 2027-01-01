//! Remote-event invalidation and local-index background workers.

use super::localwatch::{self, LocalWatch};
use super::*;
use crate::shutdown::Shutdown;
use pdfs_core::error::session_revoked;
use pdfs_sched::jobs::JOBS;
use pdfs_sync::root::{Doubt, RootInput};
use pdfs_vfs::changes::{Changes, Fact};

/// Drop `uid` from one mount's tree and tell that mount's kernel session the
/// entry is gone. Shared by the trash and delete paths, which differ only in
/// which event carried them.
///
/// Returns whether this mount actually held the node, so the caller can evict
/// its content blob once if *any* mount did.
pub(crate) fn forget_and_notify(st: &mut State, notify: &mut NotifyBatch, uid: &NodeUid) -> bool {
    // Capture the inode before `forget` clears the uid mapping.
    let child = st.by_uid.get(uid).copied();
    let Some((parent, name)) = st.forget(uid) else {
        return false;
    };
    match child {
        Some(child) => notify.delete(parent, child, name),
        None => notify.inval_entry(parent, name),
    }
    true
}

fn hide_foreign_deleted_and_notify(st: &mut State, notify: &mut NotifyBatch, uid: &NodeUid) {
    let child = st.by_uid.get(uid).copied();
    let dentry = child.and_then(|ino| {
        st.entries
            .get(&ino)
            .map(|entry| (entry.parent, entry.node.name.clone()))
    });
    let changed = st.downgrade_shared_subtree(uid);
    st.hide_foreign_subtree(uid);
    notify.extend_inodes(&changed);
    if let (Some((parent, name)), Some(child)) = (dentry, child) {
        notify.delete(parent, child, name);
    }
}

/// Persist the fail-closed part of an access event and install the same denial
/// in resident state even when SQLite rejects the write. The caller must not
/// acknowledge the event when this returns an error.
fn apply_access_downgrade(
    db: &Db,
    event: &DriveEvent,
    mut deny: impl FnMut(Option<&NodeUid>),
) -> pdfs_core::Result<()> {
    match event {
        DriveEvent::NodeDeleted { node_uid, .. } => {
            let result = db.set_share_access(node_uid, Access::Viewer);
            deny(Some(node_uid));
            result
        }
        DriveEvent::ContinuityLost { .. }
        | DriveEvent::ScopeAccessLost { .. }
        | DriveEvent::SharedWithMeUpdated { .. } => {
            let result = db.downgrade_all_share_access().map(|_| ());
            deny(None);
            result
        }
        _ => Ok(()),
    }
}

fn apply_foreign_delete(
    db: &Db,
    uid: &NodeUid,
    mut deny_and_hide: impl FnMut(&NodeUid),
) -> pdfs_core::Result<()> {
    let result = db.tombstone_foreign_subtree(uid);
    deny_and_hide(uid);
    result
}

fn is_foreign_node_delete(event: &DriveEvent, own_volume: &VolumeId) -> bool {
    match event {
        DriveEvent::NodeDeleted { node_uid, .. } => {
            !is_own_or_virtual_uid(node_uid, own_volume) && !is_local_uid(node_uid)
        }
        _ => false,
    }
}

fn event_serializes_shared_publication(event: &DriveEvent, own_volume: &VolumeId) -> bool {
    matches!(
        event,
        DriveEvent::ContinuityLost { .. }
            | DriveEvent::ScopeAccessLost { .. }
            | DriveEvent::SharedWithMeUpdated { .. }
    ) || is_foreign_node_delete(event, own_volume)
}

/// Apply one remote event to the local cache and notify the kernel so it drops
/// any stale cached metadata/data for the affected inodes.
///
/// The cache is authoritative-by-absence: dropping a directory's `children`
/// entry forces the next `lookup`/`readdir` to re-enumerate from the remote, so
/// most events only need to invalidate listings rather than re-fetch eagerly.
///
/// Applied to the tree every mount shares, and told to **every** mounted
/// session. A `DriveEvent` names a uid, not a mount, so a file trashed from
/// another device has to be withdrawn from whichever of our sessions is showing
/// it — which for anything under a sync folder is a [`Core::fork_state`] fork.
/// Telling the primary session alone left forks serving a deleted file, the
/// read-side twin of `docs/BUGS.md` B74. [`Core::for_each_mount`] sends what
/// the kernel needs to hear to every session.
fn apply_event(core: &Core, event: &DriveEvent, dirty: &mut DirtyParents) -> pdfs_core::Result<()> {
    if let DriveEvent::ExternalInvitationsConvertible { node_uids, .. } = event {
        return account::remember_convertible(&core.db, node_uids);
    }
    let foreign_delete = is_foreign_node_delete(event, &core.primary_root_uid.volume_id);
    let serializes_shared_publication =
        event_serializes_shared_publication(event, &core.primary_root_uid.volume_id);
    let _publication = serializes_shared_publication.then(|| core.shared.shared_publication.lock());
    if serializes_shared_publication {
        core.invalidate_shared_refreshes();
    }
    let mut apply_result = if let DriveEvent::NodeDeleted { node_uid, .. } = event
        && foreign_delete
    {
        apply_foreign_delete(&core.db, node_uid, |uid| {
            core.for_each_mount(|st, notify| {
                hide_foreign_deleted_and_notify(st, notify, uid);
            });
        })
    } else {
        apply_access_downgrade(&core.db, event, |root| {
            core.for_each_mount(|st, notify| {
                let changed = match root {
                    Some(uid) => st.downgrade_shared_subtree(uid),
                    None => st.downgrade_known_shared_access(),
                };
                notify.extend_inodes(&changed);
            });
        })
    };
    // A mirror pass starts from its last walk of Drive and lists again only
    // the folders marked here, so a mark that cannot be made keeps the
    // event to be applied again.
    let marked = match event {
        DriveEvent::NodeUpdated {
            node_uid,
            parent_node_uid,
            ..
        } => core.db.sync_remote_changed(
            &node_uid.to_string(),
            parent_node_uid.as_ref().map(ToString::to_string).as_deref(),
        ),
        DriveEvent::NodeDeleted { node_uid, .. } => {
            core.db.sync_remote_changed(&node_uid.to_string(), None)
        }
        // What changed went by unseen: every pass walks Drive whole again.
        DriveEvent::ContinuityLost { .. } => {
            core.sync
                .roots
                .input_all(RootInput::Doubted(Doubt::EventGap));
            core.db.sync_walks_clear_all().map(|()| Vec::new())
        }
        _ => Ok(Vec::new()),
    };
    match marked {
        Ok(folders) => dirty.synced.extend(folders),
        Err(e) => apply_result = apply_result.and(Err(e)),
    }
    // What the kernel and the caches have to drop, from the fact the event
    // reports (`pdfs_vfs::changes`).
    match Fact::of(event) {
        Some(Fact::Bound { uid, parent }) => {
            apply_update(core, dirty, &uid, parent.as_ref(), false);
        }
        Some(Fact::Unbound {
            uid,
            parent,
            trashed: true,
        }) => {
            apply_update(core, dirty, &uid, parent.as_ref(), true);
        }
        Some(Fact::Unbound {
            uid: node_uid,
            trashed: false,
            ..
        }) => {
            core.cache.evict(&node_uid);
            if !foreign_delete {
                core.for_each_mount(|st, notify| {
                    forget_and_notify(st, notify, &node_uid);
                });
            }
        }
        // Losing event continuity or any shared-access signal makes persisted
        // shared roots untrustworthy. Keep owned/device trees unchanged, but
        // fail every known shared subtree closed until a root refresh carries a
        // current membership role.
        Some(Fact::Rebuild) => {
            warn!("event access continuity lost; downgrading shared trees and resyncing lazily");
            // Changes went by unseen, kept files among them (B282).
            core.recheck_all_pins();
            apply_result = apply_result.and(core.db.clear_state(SHARED_WITH_ME_SYNCED_MS));
            drop_all_listings(core);
        }
        // Moves only the cursor, which the caller stores.
        None => {}
    }
    apply_result
}

/// Drop every folder's listing in every mount, so each is read again: changes
/// went by that no event will name.
fn drop_all_listings(core: &Core) {
    core.for_each_mount(|st, notify| {
        let dirs = st.invalidate_all_listings();
        notify.extend_inodes(&dirs);
    });
}

/// Apply a node that changed on Drive, or went to its trash, to the caches and
/// every mount, recording its folder for the end of the batch.
fn apply_update(
    core: &Core,
    dirty: &mut DirtyParents,
    node_uid: &NodeUid,
    parent_node_uid: Option<&NodeUid>,
    is_trashed: bool,
) {
    // A node we owe an upload for is *ahead* of the remote, not behind
    // it: this event is almost always the echo of our own empty-file
    // create, and re-fetching would replace the size and mtime of the
    // write we just accepted with the stale revision's — making a file
    // that was copied in seconds ago read as empty until its upload
    // lands.
    //
    // A write that has already drained is the same story one step later:
    // the drain brought the tree level with the revision it sealed, so
    // the feed's report of that revision has nothing to add, and acting
    // on it evicts the very bytes we uploaded. Claimed unconditionally,
    // even for a trash, so an echo we no longer care about does not
    // linger to suppress a later foreign change.
    let echo = core.take_self_change(node_uid);
    // Removed here and restored by another device, it was left out of every
    // listing until the daemon restarted (`docs/BUGS.md` B488). Where our own
    // changes put it says nothing any more.
    if is_trashed {
        core.writes.reported_trashed(node_uid);
    } else if core.writes.reported_live(node_uid) {
        if let Err(e) = core.db.forget_landed_places(&node_uid.to_string()) {
            warn!(uid = %node_uid, error = %e, "db forget_landed_places failed");
        }
    } else if core.writes.awaits_trash_report(node_uid) {
        dirty.maybe_restored.insert(node_uid.clone());
    }
    let ours = !is_trashed && (echo || core.writes.is_queued(node_uid));
    if ours {
        debug!(uid = %node_uid, "ignoring remote event for a node with a queued write");
    }
    // A file kept offline keeps its copy through a change, and the
    // keeper replaces it once this batch's listings are read again.
    // The copy is checked against the revision's `(mtime, size)`, so
    // no read takes it for a newer revision. Evicted, it was gone until
    // something read the file, which then downloaded it (B282). A
    // node new in, or moved into, a kept folder is fetched by checking
    // that folder.
    let kept = match !is_trashed && !ours {
        true => kept_by_pin(core, node_uid, parent_node_uid),
        false => None,
    };
    let mut had_node = false;
    let mut moved_away = false;
    core.for_each_mount(|st, notify| {
        if is_trashed {
            // Trashing makes a node vanish from its parent listing.
            had_node |= forget_and_notify(st, notify, node_uid);
        } else if !ours && let Some(&ino) = st.by_uid.get(node_uid) {
            // Known node changed: drop its cached attrs/data (and
            // listing if it is a directory) so the next access
            // re-fetches. Its content blob may now be stale too.
            had_node = true;
            st.invalidate_listing(ino);
            notify.inval_inode(ino);
            // The event names the folder the node is in now. The one it was
            // moved out of is known only here (B434).
            let held_by = st.entries.get(&ino).map(|entry| entry.parent);
            if let Some(now_in) = parent_node_uid
                && let Some(left) = held_by.and_then(|parent| st.entries.get(&parent))
                && left.node.uid != *now_in
            {
                dirty.foreign.insert(left.node.uid.clone());
                moved_away = true;
            }
        }
    });
    // Where our own change put it says nothing any more. Left in, the folder it
    // was moved out of took it back from its row for a minute after that change,
    // and kept it until the next time it was read (B434).
    if moved_away && let Err(e) = core.db.forget_landed_places(&node_uid.to_string()) {
        warn!(uid = %node_uid, error = %e, "db forget_landed_places failed");
    }
    // Once, not once per mount: the content cache is per-daemon.
    if had_node && kept.is_none() {
        core.cache.evict(node_uid);
    }
    if let Some(kept) = kept {
        dirty.kept.insert(kept);
    }
    // A create, rename or move-in shows up as a change to the parent
    // listing too, which is recorded for the end of the batch rather
    // than acted on here — see [`DirtyParents`].
    if let Some(parent_uid) = parent_node_uid {
        match ours {
            true => dirty
                .ours
                .entry(parent_uid.clone())
                .or_default()
                .insert(node_uid.clone()),
            false => dirty.foreign.insert(parent_uid.clone()),
        };
    }
}

/// The folders one batch of events changed, collected so the listings are
/// dropped once at the end of the batch rather than once per event.
///
/// Both halves of that matter. A burst of uploads produces one event per file
/// all naming the *same* folder, and dropping the listing per event made every
/// interleaved lookup re-enumerate that folder from the API — quadratic in its
/// size, and slow enough to stall a busy mount. Splitting foreign changes from
/// our own then removes the re-enumeration entirely for the common case: a file
/// this daemon created is already in the tree under the right parent, so there
/// is nothing for a re-enumeration to discover.
///
/// Neither is a weakening. The state after the batch is what it always was.
#[derive(Default)]
struct DirtyParents {
    /// Folders changed by someone else. Their listings must go: an event names
    /// no name, so a rename inside a folder is indistinguishable from a write to
    /// a file in it, and only re-enumerating can tell us which happened.
    foreign: HashSet<NodeUid>,
    /// Folders changed by this daemon, and the children the changes were about.
    /// Checked per mount — a mount that already lists every one of those
    /// children under that parent keeps its listing.
    ours: HashMap<NodeUid, HashSet<NodeUid>>,
    /// Nodes removed here that the batch reports live, without having reported
    /// them in the trash ([`list_restored`]).
    maybe_restored: HashSet<NodeUid>,
    /// Pinned files and folders the batch changed, for the pin keeper to
    /// check once the listings above are dropped (`keeper`).
    kept: HashSet<NodeUid>,
    /// Mirror folders the batch changed on Drive. The batch marked the
    /// folders it touched dirty in their saved walk of Drive, and each gets a
    /// pass, which lists those folders again (`docs/development/sync-engine.md`).
    synced: HashSet<i64>,
}

/// What the pin keeper has to check after a remote change to `node_uid`,
/// whose parent is now `parent_uid`: the node itself when a pin keeps it, or
/// else the parent, when a pinned folder holds it and the node is new there.
fn kept_by_pin(core: &Core, node_uid: &NodeUid, parent_uid: Option<&NodeUid>) -> Option<NodeUid> {
    if core.cache.is_pinned(node_uid) {
        return Some(node_uid.clone());
    }
    parent_uid
        .filter(|parent| core.cache.is_pinned(parent))
        .cloned()
}

/// Whether this mount's cached listing of `parent_uid` already accounts for
/// `child_uid`, so a change we made to that child leaves nothing to re-read.
///
/// "Nothing cached" counts as current: an absent listing is re-enumerated on the
/// next `readdir` regardless, so there is nothing to drop.
fn listing_accounts_for(st: &State, parent_uid: &NodeUid, child_uid: &NodeUid) -> bool {
    let Some(&parent) = st.by_uid.get(parent_uid) else {
        return true;
    };
    let Some(children) = st.children.get(&parent) else {
        return true;
    };
    let Some(&child) = st.by_uid.get(child_uid) else {
        return false;
    };
    children.contains(&child) && st.entries.get(&child).is_some_and(|e| e.parent == parent)
}

/// Drop the cached listing of every folder a batch of events changed, in every
/// mount that holds one, so the next `readdir`/`lookup` re-enumerates it.
///
/// Runs strictly after the whole batch is applied: doing it per event would
/// leave a window where a concurrent `readdir` re-populates a listing that a
/// later event in the same batch then has to drop again.
fn flush_dirty_parents(core: &Core, dirty: &DirtyParents) {
    if dirty.foreign.is_empty() && dirty.ours.is_empty() {
        return;
    }
    fn drop_listing(st: &mut State, notify: &mut NotifyBatch, parent_uid: &NodeUid) {
        let Some(&parent) = st.by_uid.get(parent_uid) else {
            return;
        };
        st.invalidate_listing(parent);
        notify.inval_inode(parent);
    }
    core.for_each_mount(|st, notify| {
        for parent_uid in &dirty.foreign {
            drop_listing(st, notify, parent_uid);
        }
        for (parent_uid, children) in &dirty.ours {
            if dirty.foreign.contains(parent_uid) {
                continue;
            }
            // One child this mount has not placed is enough: the listing it is
            // serving is missing something the user just made.
            if children
                .iter()
                .all(|child| listing_accounts_for(st, parent_uid, child))
            {
                continue;
            }
            drop_listing(st, notify, parent_uid);
        }
    });
}

/// How long a node removed here may be reported live before Drive is asked
/// about it. Mostly the report is a late one of an older change, and the trash
/// is reported by then.
const RESTORE_CHECK_DELAY: Duration = Duration::from_secs(if cfg!(test) { 3 } else { 30 });

/// List the nodes of `maybe` again that Drive has live although they were
/// removed here, once they are due.
///
/// One removed here and restored by another device between two polls may be
/// reported live only. Nothing then told it from a node whose removal is still
/// to be reported, and it was left out until the daemon restarted
/// (`docs/BUGS.md` B488).
async fn list_restored(
    core: &Core,
    client: &Arc<dyn DriveApi>,
    maybe: &mut HashMap<NodeUid, Instant>,
) {
    maybe.retain(|uid, _| core.writes.awaits_trash_report(uid));
    let now = Instant::now();
    let due: Vec<NodeUid> = maybe
        .iter()
        .filter(|(_, at)| **at <= now)
        .map(|(uid, _)| uid.clone())
        // Its removal is still to be sent.
        .filter(|uid| matches!(core.db.has_any_op(&uid.to_string()), Ok(false)))
        .collect();
    if due.is_empty() {
        return;
    }
    let nodes = match link::bounded(client.enumerate_nodes_light(&due)).await {
        Ok(nodes) => nodes,
        Err(e) => {
            debug!(error = %e, "asking about nodes that may be restored failed; asking again");
            return;
        }
    };
    for uid in &due {
        maybe.remove(uid);
    }
    let mut dirty = DirtyParents::default();
    for node in nodes.into_iter().filter(|node| !node.trashed) {
        info!(uid = %node.uid, "a node removed here was restored elsewhere");
        core.writes.unhide(&node.uid);
        if let Err(e) = core.db.forget_landed_places(&node.uid.to_string()) {
            warn!(uid = %node.uid, error = %e, "db forget_landed_places failed");
        }
        dirty.foreign.extend(node.parent_uid);
    }
    if !dirty.foreign.is_empty() {
        flush_dirty_parents(core, &dirty);
        core.events.publish(&[Topic::Files, Topic::Trash]);
    }
}

/// Poll the remote event cursor forever, applying each batch to the shared
/// state. Resumes from the cursor persisted in the DB so changes made while
/// unmounted are applied; only a first-ever mount seeds from the server head.
/// The cursor is persisted after every batch. Runs as a Tokio task; returns
/// only on fatal error.
///
/// Takes the whole `Core` rather than the primary mount's pieces: an event has
/// to reach every mounted session, and the registry that enumerates them lives
/// on the `Core` (see [`apply_event`]).
pub(super) async fn run_event_sync(
    client: Arc<dyn DriveApi>,
    scope: DriveEventScopeId,
    core: Core,
) {
    let db = core.db.clone();
    let mut changes = match Changes::open(client.clone(), db.clone(), scope) {
        Ok(changes) => changes,
        Err(e) => {
            error!(error = %e, "read persisted cursor failed; live sync disabled");
            return;
        }
    };
    // Resume: pick up exactly where the last run left off. Without a cursor,
    // seed one at the server head and persist it, so the next restart resumes
    // instead of reseeding (which would skip everything that changed offline).
    // Seeding needs the network, and this task also runs on mounts that
    // started offline, so retry rather than give up, which used to disable
    // live sync for the life of the daemon.
    if changes.needs_rebuild() {
        // Nothing says what changed before this cursor, so a persisted SDK
        // entity cache from an earlier run cannot be trusted: drop it rather
        // than serve metadata no event will ever invalidate.
        if let Some(cache) = pdfs_core::sdkcache::SdkCache::opened()
            && let Err(e) = cache.clear_now()
        {
            warn!(error = %e, "clearing the persisted SDK entity cache failed");
        }
        let mut delay = ONLINE_PROBE_MIN;
        loop {
            match changes.head().await {
                Ok(head) => {
                    // No walk of Drive saved before can say what changed
                    // before this cursor either.
                    if let Err(e) = db.sync_walks_clear_all() {
                        warn!(error = %e, ?delay, "dropping the saved walks of Drive failed; retrying");
                        tokio::time::sleep(delay).await;
                        delay = (delay * 2).min(ONLINE_PROBE_MAX);
                        continue;
                    }
                    let Some(head) = head else {
                        break;
                    };
                    // Nor can a folder listed before it (B362).
                    drop_all_listings(&core);
                    if let Err(e) = changes.adopt(head) {
                        warn!(error = %e, ?delay, "persist seed cursor failed; retrying");
                        tokio::time::sleep(delay).await;
                        delay = (delay * 2).min(ONLINE_PROBE_MAX);
                        continue;
                    }
                    break;
                }
                // Refused for good: retrying would be refused the same way
                // for the life of the daemon. The next login restarts it.
                Err(e) if session_revoked(&e) => {
                    core.mark_session_expired("seed event cursor", &e);
                    return;
                }
                Err(e) => {
                    warn!(error = %e, ?delay, "seed event cursor failed; retrying");
                    tokio::time::sleep(delay).await;
                    delay = (delay * 2).min(ONLINE_PROBE_MAX);
                }
            }
        }
    }
    info!(cursor = ?changes.cursor(), "event sync started");
    let mut maybe_restored = HashMap::new();

    let mut access_lost = false;
    loop {
        core.next_poll(poll_interval(access_lost)).await;
        let events = match link::bounded(changes.poll()).await {
            Ok(events) => events,
            Err(e) if core.lost_link(&e, "poll events") => continue,
            Err(e) => {
                warn!(error = %e, "event poll failed; retrying after interval");
                continue;
            }
        };
        if closed_scope(&events) {
            if std::mem::replace(&mut access_lost, true) {
                continue;
            }
            error!("Drive closed the event feed of My files to this account");
        } else {
            access_lost = false;
        }
        list_restored(&core, &client, &mut maybe_restored).await;
        if events.is_empty() {
            core.sync
                .events_read_at
                .store(now_secs(), Ordering::Relaxed);
            continue;
        }
        debug!(count = events.len(), "applying remote events");
        // Folders whose listing this batch invalidates, applied once at the end
        // rather than per event — see [`DirtyParents`]. Every `break` below falls
        // through to that flush, so an interrupted batch still publishes what it
        // did apply.
        let mut dirty = DirtyParents::default();
        let mut whole = true;
        for event in &events {
            if changes.is_repeat(event) {
                debug!(id = %event.id().as_str(), "skipping an event already applied");
                continue;
            }
            // Converge the SDK's own caches (folder keys, entity cache) on the
            // server before applying the event to our tree (SDK plan #9).
            // `apply_event` only touches our FUSE state, so nothing else does
            // this.
            if let Err(e) = changes.converge(event).await {
                warn!(error = %e, "sdk cache invalidation for event failed; retaining cursor for retry");
                whole = false;
                break;
            }
            // Advance only once this exact event is applied. If a later event
            // fails, polling resumes from here.
            if let Err(e) = changes.acknowledge(event, apply_event(&core, event, &mut dirty)) {
                warn!(error = %e, "event application or acknowledgment failed; retaining prior cursor for retry");
                whole = false;
                break;
            }
        }
        flush_dirty_parents(&core, &dirty);
        for uid in &dirty.kept {
            core.recheck_pinned(uid);
        }
        let due = Instant::now() + RESTORE_CHECK_DELAY;
        for uid in std::mem::take(&mut dirty.maybe_restored) {
            maybe_restored.insert(uid, due);
        }
        for &id in &dirty.synced {
            let _ = core.sync.tx.send(crate::sync::SyncMsg::Reconcile(id));
        }
        // Only now that the listings above are dropped in the database too: a
        // stop before that has to be offered these events again (B361). One
        // that could not be dropped there is made up for first (B57).
        if let Err(e) = db.repair_lost_tree_writes().and_then(|()| changes.save()) {
            warn!(error = %e, "storing the event cursor failed; retrying after the next batch");
        }
        if whole {
            core.sync
                .events_read_at
                .store(now_secs(), Ordering::Relaxed);
        }
        // Another device changed the tree: whatever a front-end lists may have
        // moved, including what is shared and what is in the trash.
        core.events
            .publish(&[Topic::Files, Topic::Trash, Topic::Shares, Topic::Conflicts]);
    }
}

/// Follow the Photos volume and commit changes with its durable event cursor.
pub(super) async fn run_photos_event_sync(core: Core) {
    let photos = core.photos_api();
    // The photos volume only exists once the user has used Photos at all, and
    // the daemon may well start before the network does.
    let scope = loop {
        match link::bounded(photos.get_photos_root()).await {
            Ok(Some(root)) => break root.tree_event_scope_id(),
            Ok(None) => core.next_poll(POLL_INTERVAL).await,
            Err(error) if session_revoked(&error) => {
                core.mark_session_expired("read the photos root", &error);
                return;
            }
            Err(error) => {
                warn!(%error, "reading the photos root failed; retrying");
                tokio::time::sleep(ONLINE_PROBE_MAX).await;
            }
        }
    };

    let key = format!("photos_event_cursor:{}", scope.volume_id());
    let mut cursor = loop {
        match core.db.state_str(&key) {
            Ok(cursor) => break cursor.map(DriveEventId::from),
            Err(error) => {
                warn!(%error, "reading the photo event checkpoint failed");
                core.next_poll(POLL_INTERVAL).await;
            }
        }
    };
    info!("photo event sync started");
    if let Err(error) = core.db.photos_retry_unnamed() {
        warn!(%error, "marking the photos without metadata failed");
    }
    let adopting = core.photos();
    tokio::task::spawn_blocking(move || {
        if let Err(error) = adopting.adopt_gallery_locations() {
            debug!(%error, "Proton Gallery's photo locations were not taken over");
        }
    });

    let mut access_lost = false;
    loop {
        let events = match link::bounded(photos.enumerate_events(&scope, cursor.as_ref())).await {
            Ok(events) => events,
            Err(error) => {
                if !core.lost_link(&error, "poll photo events") {
                    warn!(%error, "photo event poll failed; retrying after interval");
                }
                core.next_poll(POLL_INTERVAL).await;
                continue;
            }
        };
        if closed_scope(&events) {
            if std::mem::replace(&mut access_lost, true) {
                core.next_poll(poll_interval(true)).await;
                continue;
            }
            warn!("Drive closed the event feed of the photos volume to this account");
        } else {
            access_lost = false;
        }
        if let Some(head) = events.last().map(|event| event.id().clone()) {
            if let Err(error) = invalidate_photo_events(&core, &events).await {
                warn!(%error, "invalidating photo event metadata failed");
                core.next_poll(POLL_INTERVAL).await;
                continue;
            }
            let convertible: Vec<NodeUid> = events
                .iter()
                .filter_map(|event| match event {
                    DriveEvent::ExternalInvitationsConvertible { node_uids, .. } => {
                        Some(node_uids.clone())
                    }
                    _ => None,
                })
                .flatten()
                .collect();
            if let Err(error) = account::remember_convertible(&core.db, &convertible) {
                warn!(%error, "noting registered invitees failed");
                core.next_poll(POLL_INTERVAL).await;
                continue;
            }
            // A failed database write must replay all changes, including echoes.
            let plan = classify_photo_events(&events, |_| false);
            if let Err(error) = core.db.photos_apply_events(
                &key,
                head.as_str(),
                &plan.gone,
                &plan.touched,
                plan.full,
                cursor.is_none(),
            ) {
                warn!(%error, "committing the photo event checkpoint failed");
                core.next_poll(POLL_INTERVAL).await;
                continue;
            }
            cursor = Some(head);
            if !plan.is_empty() {
                core.events.publish(&[Topic::Photos]);
                core.wake_gallery_refresh();
            }
        }
        if core.db.photos_need_work().unwrap_or(true) {
            core.photos().spawn_timeline_refresh_when_due();
        } else {
            core.photos().spawn_location_reads_when_due();
        }
        core.next_poll(poll_interval(access_lost)).await;
    }
}

/// Whether Drive closed the feed to us. Every later poll answers the same.
fn closed_scope(events: &[DriveEvent]) -> bool {
    matches!(events.last(), Some(DriveEvent::ScopeAccessLost { .. }))
}

/// How long to wait for the next poll of a feed. One that is closed is asked
/// now and then only: it was applied once, and may open again.
fn poll_interval(access_lost: bool) -> Duration {
    if access_lost {
        Duration::from_secs(60 * 60)
    } else {
        POLL_INTERVAL
    }
}

async fn invalidate_photo_events(
    core: &Core,
    events: &[DriveEvent],
) -> proton_drive_rs::proton_sdk::error::Result<()> {
    for event in events {
        core.client.invalidate_caches_for_event(event).await?;
    }
    Ok(())
}

/// What one batch of photos-volume events asks the gallery's tables to do.
#[derive(Debug, Default, PartialEq)]
pub(super) struct PhotoEventPlan {
    /// Photos that left the volume, by delete or by trash.
    pub(super) gone: Vec<String>,
    /// Photos whose node changed, so their stored metadata is no longer trusted.
    pub(super) touched: Vec<String>,
    /// Whether the whole timeline has to be read again.
    pub(super) full: bool,
}

impl PhotoEventPlan {
    fn is_empty(&self) -> bool {
        self.gone.is_empty() && self.touched.is_empty() && !self.full
    }
}

/// Read one batch of photos-volume events. Pure, so the classification is
/// testable without a volume behind it.
///
/// `is_echo` claims an event as this daemon's own write. The feed replays our
/// writes back at us and a `NodeUpdated` carries no revision id, so without this
/// every favorite the user toggles here would mark its own photo stale and buy
/// a resolve of a node we just wrote.
fn classify_photo_events(
    events: &[DriveEvent],
    mut is_echo: impl FnMut(&NodeUid) -> bool,
) -> PhotoEventPlan {
    let mut plan = PhotoEventPlan::default();
    let mut seen = HashSet::new();
    for event in events.iter().rev() {
        match event {
            DriveEvent::NodeDeleted { node_uid, .. } => {
                if seen.insert(node_uid) {
                    plan.gone.push(node_uid.to_string());
                }
            }
            DriveEvent::NodeUpdated {
                node_uid,
                is_trashed,
                ..
            } => {
                if !seen.insert(node_uid) {
                    continue;
                }
                if *is_trashed {
                    plan.gone.push(node_uid.to_string());
                } else if !is_echo(node_uid) {
                    // An untrash, a rename, a favorite toggled on the phone: the
                    // event says which node changed but never what about it, so
                    // the uid is marked stale and the next refresh reads it.
                    plan.touched.push(node_uid.to_string());
                }
            }
            // The daemon cannot know what it missed here, so everything it
            // thinks it knows about every photo is dropped.
            DriveEvent::ContinuityLost { .. } | DriveEvent::ScopeAccessLost { .. } => {
                plan.full = true;
            }
            DriveEvent::CursorAdvanced { .. }
            | DriveEvent::SharedWithMeUpdated { .. }
            | DriveEvent::ExternalInvitationsConvertible { .. } => {}
        }
    }
    plan.gone.reverse();
    plan.touched.reverse();
    plan
}

/// Keep the local-file index fresh for the launcher prompt's "This computer"
/// results; runs on its own thread for the life of the daemon.
///
/// Every folder a scan indexes is watched (see [`super::localwatch`]), and
/// between scans the thread applies what the kernel reports every
/// [`LOCAL_WATCH_TICK`]. A full scan runs when the index is older than
/// [`LOCAL_INDEX_BACKSTOP`], or [`LOCAL_INDEX_TTL`] while some folders go
/// unwatched or events were lost. Without inotify at all it falls back to the
/// scan every [`LOCAL_INDEX_TTL`] it always did.
///
/// The walk is the one part of the daemon that touches the wider filesystem, so
/// it is deliberately kept off every hot path: it never runs on a FUSE or
/// control-socket thread, and it excludes the mountpoint (walking it would fault
/// every remote node in through FUSE, defeating on-demand hydration).
pub(super) fn run_local_index(
    db: Arc<Db>,
    indexing: Arc<AtomicBool>,
    transfers: Arc<TransferRegistry>,
    mountpoint: PathBuf,
    shutdown: Arc<Shutdown>,
) {
    let mut watch = match LocalWatch::new() {
        Ok(watch) => Some(watch),
        Err(e) => {
            warn!(error = %e, "local index: cannot watch the home folder; rescanning on a timer");
            None
        }
    };
    let mut scanned_at = db.local_indexed_at().ok().flatten();
    let mut primed = false;
    let mut lost_events = false;
    loop {
        let watching = !lost_events && watch.as_ref().is_some_and(|w| w.complete());
        let ttl = if watching {
            LOCAL_INDEX_BACKSTOP
        } else {
            LOCAL_INDEX_TTL
        };
        let stale =
            scanned_at.is_none_or(|at| now_secs().saturating_sub(at) >= ttl.as_secs() as i64);
        if stale {
            if let Some(watch) = watch.as_mut() {
                watch.reset_incomplete();
            }
            primed = true;
            // The walk runs on the walker's own threads: its CPU time is
            // theirs, and the job counts its wall time.
            let scanned = JOBS.run("home-scan", || {
                scan_local_once(&db, &indexing, &transfers, &mountpoint, watch.as_mut())
            });
            match scanned {
                Some(at) => {
                    scanned_at = Some(at);
                    lost_events = false;
                }
                // Try again in a while, not at the next tick.
                None => {
                    scanned_at = Some(now_secs());
                    lost_events = true;
                }
            }
        } else if let Some(watch) = watch.as_mut() {
            if !primed {
                JOBS.run("home-watch-setup", || {
                    prime_local_watch(&db, watch, &mountpoint)
                });
                primed = true;
            }
            let changes = watch.drain();
            if watch.take_overflow() {
                warn!("local index: the kernel dropped folder events; rescanning");
                lost_events = true;
            }
            if !changes.is_empty()
                && let Some(scope) = LocalScope::resolve(&mountpoint)
                && let Err(e) = JOBS.run("home-watch", || {
                    localwatch::apply(&db, watch, changes, &scope.excludes)
                })
            {
                warn!(error = %e, "local index: applying folder events failed; rescanning");
                lost_events = true;
            }
        }
        let tick = if watch.is_some() {
            LOCAL_WATCH_TICK
        } else {
            LOCAL_INDEX_CHECK
        };
        // Interruptible, so teardown joins this thread instead of leaving it to
        // keep rewriting the index for a mount that is gone (`docs/BUGS.md` B44).
        if !shutdown.sleep(tick) {
            return;
        }
    }
}

/// Where a scan looks: the home folder, and what in it never to index.
struct LocalScope {
    home: PathBuf,
    excludes: Vec<PathBuf>,
}

impl LocalScope {
    /// Resolved per scan rather than once at startup: mounts come and go, and a
    /// mount that appeared since the daemon started is exactly the one most
    /// likely to be a half-alive network filesystem (see `nested_mount_points`).
    fn resolve(mountpoint: &Path) -> Option<Self> {
        let dirs = match AppDirs::new() {
            Ok(d) => d,
            Err(e) => {
                warn!(error = %e, "local index: cannot resolve app dirs");
                return None;
            }
        };
        let Some(home) = dirs.home_dir() else {
            warn!("local index: cannot resolve home directory");
            return None;
        };
        let mut excludes =
            localindex::default_excludes(mountpoint, &dirs.state_dir(), &dirs.cache_dir());
        excludes.extend(localindex::nested_mount_points(&home));
        Some(Self { home, excludes })
    }
}

/// Watch the folders an index from an earlier run holds, so a daemon that
/// starts on a fresh index sees changes without walking the home folder.
/// Folders gone since are skipped by the kernel; anything that changed while
/// no daemon ran is found by the next full scan.
fn prime_local_watch(db: &Db, watch: &mut LocalWatch, mountpoint: &Path) {
    let Some(scope) = LocalScope::resolve(mountpoint) else {
        return;
    };
    let dirs = match db.local_dirs() {
        Ok(dirs) => dirs,
        Err(e) => {
            warn!(error = %e, "local index: cannot list indexed folders");
            return;
        }
    };
    watch.watch(&scope.home);
    for dir in dirs {
        let dir = Path::new(&dir);
        if !scope.excludes.iter().any(|e| dir.starts_with(e)) {
            watch.watch(dir);
        }
    }
    info!(
        folders = watch.watched(),
        "local index: watching the home folder"
    );
}

/// Walk `$HOME` once and replace the local-file index with what it finds,
/// watching each folder it passes. Batches stream straight into SQLite, so
/// peak memory is one batch — not the whole home directory. When the scan
/// finished, as epoch seconds.
///
/// Reports itself as a job: the first scan after a fresh install walks the whole
/// home directory, and `indexing` alone only tells the launcher prompt to say
/// "still indexing" — nothing else showed that the daemon was busy.
fn scan_local_once(
    db: &Db,
    indexing: &AtomicBool,
    transfers: &Arc<TransferRegistry>,
    mountpoint: &Path,
    mut watch: Option<&mut LocalWatch>,
) -> Option<i64> {
    let LocalScope { home, excludes } = LocalScope::resolve(mountpoint)?;
    let generation = match db.local_begin_scan() {
        Ok(g) => g,
        Err(e) => {
            warn!(error = %e, "local index: cannot open scan generation");
            return None;
        }
    };

    indexing.store(true, Ordering::Relaxed);
    let started = Instant::now();

    // The walk has no idea how many files it will find, so the job counts what it
    // has seen and stays indeterminate.
    let job = transfers.begin_background_job("Indexing this computer");
    job.detail("Scanning your files");
    if let Some(watch) = watch.as_mut() {
        watch.watch(&home);
    }
    let mut failed = false;
    let walked = localindex::scan(&[home], &excludes, |batch| {
        // A folder is watched once listed: a change in it between the two is
        // left to the next full scan.
        if let Some(watch) = watch.as_mut() {
            for dir in batch.iter().filter(|e| e.is_dir) {
                watch.watch(Path::new(&dir.path));
            }
        }
        if let Err(e) = db.local_upsert_batch(generation, &batch) {
            warn!(error = %e, "local index: batch write failed");
            failed = true;
        }
    });

    // Prune what this scan did not see, unless it did not see everything:
    // a path it never reached, or one whose batch failed to write, is not a
    // path that is gone (`docs/BUGS.md` B217).
    job.detail("Building the search index");
    let finished_at = now_secs();
    let finished = if failed || walked >= localindex::MAX_ENTRIES {
        db.local_finish_partial_scan(finished_at)
    } else {
        db.local_finish_scan(generation, finished_at)
    };
    indexing.store(false, Ordering::Relaxed);
    match finished {
        Ok(indexed) => {
            info!(
                walked,
                indexed,
                watched = watch.as_ref().map(|w| w.watched()),
                elapsed_ms = started.elapsed().as_millis() as u64,
                "local index rebuilt"
            );
            Some(finished_at)
        }
        Err(e) => {
            warn!(error = %e, "local index: finish failed");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn uid(link: &str) -> NodeUid {
        NodeUid::new(VolumeId::from("vol"), LinkId::from(link))
    }

    fn folder(volume: &str, link: &str, parent: Option<NodeUid>, name: &str) -> Node {
        Node {
            uid: NodeUid::new(VolumeId::from(volume), LinkId::from(link)),
            parent_uid: parent,
            kind: NodeKind::Folder,
            name: name.to_string(),
            creation_time: 1,
            modification_time: 1,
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

    #[test]
    fn foreign_delete_invalidates_an_earlier_refresh_generation() {
        let own_volume = VolumeId::from("own");
        let event = DriveEvent::NodeDeleted {
            id: DriveEventId::from("foreign-delete"),
            node_uid: NodeUid::new(VolumeId::from("foreign"), LinkId::from("child")),
            parent_node_uid: None,
        };
        let generation = AtomicU64::new(7);
        let captured = generation.load(Ordering::SeqCst);

        assert!(event_serializes_shared_publication(&event, &own_volume));
        generation.fetch_add(1, Ordering::SeqCst);

        assert!(!refresh_generation_is_current(
            captured,
            generation.load(Ordering::SeqCst)
        ));
        let own_delete = DriveEvent::NodeDeleted {
            id: DriveEventId::from("own-delete"),
            node_uid: NodeUid::new(own_volume.clone(), LinkId::from("child")),
            parent_node_uid: None,
        };
        assert!(!event_serializes_shared_publication(
            &own_delete,
            &own_volume
        ));
    }

    #[test]
    fn foreign_delete_tombstones_subtree_and_advances_cursor_after_success() {
        let db = Arc::new(Db::open(std::path::Path::new(":memory:")).unwrap());
        let root = folder("own", "root", None, "My Files");
        let deleted = folder(
            "foreign",
            "deleted",
            Some(root.uid.clone()),
            "Deleted foreign",
        );
        let deep = folder(
            "foreign",
            "deep",
            Some(deleted.uid.clone()),
            "Searchable descendant",
        );
        db.upsert_nodes(&[root, deleted.clone(), deep.clone()])
            .unwrap();
        db.set_share_access(&deleted.uid, Access::Editor).unwrap();
        db.enqueue_op(&PendingOp {
            id: 0,
            kind: OP_RENAME.to_string(),
            uid: deep.uid.to_string(),
            parent_uid: Some(deleted.uid.to_string()),
            name: Some("pending".to_string()),
            blob_path: None,
            meta_json: Some("{}".to_string()),
            created_at: 1,
            attempts: 0,
            last_error: None,
            next_attempt_at: 0,
        })
        .unwrap();
        let event = DriveEvent::NodeDeleted {
            id: DriveEventId::from("foreign-delete-success"),
            node_uid: deleted.uid.clone(),
            parent_node_uid: deleted.parent_uid.clone(),
        };
        let denied = Cell::new(false);

        let applied = apply_foreign_delete(&db, &deleted.uid, |_| denied.set(true));
        acknowledge(&db, &event, applied).unwrap();

        assert!(denied.get());
        assert_eq!(
            db.get_event_cursor().unwrap().as_deref(),
            Some("foreign-delete-success")
        );
        for uid in [&deleted.uid, &deep.uid] {
            assert!(db.node_by_uid(&uid.to_string()).unwrap().unwrap().trashed);
        }
        assert!(db.search("Searchable", 10).unwrap().is_empty());
        assert_eq!(db.pending_ops().unwrap().len(), 1);
        assert_eq!(db.share_access(&deleted.uid).unwrap(), Some(Access::Viewer));
    }

    /// Acknowledge and store `event` the way `run_event_sync` does.
    fn acknowledge(
        db: &Arc<Db>,
        event: &DriveEvent,
        applied: pdfs_core::Result<()>,
    ) -> pdfs_core::Result<()> {
        use pdfs_drive::sim::fake_drive::{FakeDrive, Faults, VOLUME};
        let client = Arc::new(FakeDrive::new().client(1, Faults::none()));
        let scope = DriveEventScopeId::new(VolumeId::from(VOLUME));
        let mut changes = Changes::open(client, db.clone(), scope)?;
        let acknowledged = changes.acknowledge(event, applied);
        changes.save()?;
        acknowledged
    }

    #[test]
    fn foreign_delete_db_failure_denies_memory_and_retains_prior_cursor() {
        let db = Arc::new(Db::open(std::path::Path::new(":memory:")).unwrap());
        let root = folder("own", "root", None, "My Files");
        let deleted = folder(
            "foreign",
            "deleted",
            Some(root.uid.clone()),
            "Deleted foreign",
        );
        let deep = folder(
            "foreign",
            "deep",
            Some(deleted.uid.clone()),
            "Still searchable",
        );
        db.upsert_nodes(&[root, deleted.clone(), deep.clone()])
            .unwrap();
        db.set_share_access(&deleted.uid, Access::Editor).unwrap();
        db.set_event_cursor("prior-event").unwrap();
        db.with_conn(|conn| {
            conn.execute_batch(
                "CREATE TRIGGER reject_foreign_tombstone
                 BEFORE UPDATE OF trashed ON nodes
                 WHEN OLD.uid = 'foreign~deleted'
                 BEGIN SELECT RAISE(ABORT, 'forced tombstone failure'); END;",
            )?;
            Ok(())
        })
        .unwrap();
        let event = DriveEvent::NodeDeleted {
            id: DriveEventId::from("foreign-delete-failed"),
            node_uid: deleted.uid.clone(),
            parent_node_uid: deleted.parent_uid.clone(),
        };
        let denied = Cell::new(false);

        let applied = apply_foreign_delete(&db, &deleted.uid, |_| denied.set(true));

        assert!(applied.is_err());
        assert!(
            denied.get(),
            "resident state must fail closed on DB failure"
        );
        assert!(acknowledge(&db, &event, applied).is_err());
        assert_eq!(
            db.get_event_cursor().unwrap().as_deref(),
            Some("prior-event")
        );
        assert!(
            !db.node_by_uid(&deleted.uid.to_string())
                .unwrap()
                .unwrap()
                .trashed
        );
        assert_eq!(db.search("searchable", 10).unwrap().len(), 1);
        assert_eq!(
            db.share_access(&deleted.uid).unwrap(),
            Some(Access::Editor),
            "the failed atomic transaction must not partially publish"
        );
    }

    #[test]
    fn deleted_share_downgrade_failure_denies_memory_and_retains_cursor() {
        let db = Arc::new(Db::open(std::path::Path::new(":memory:")).unwrap());
        let root = uid("shared");
        db.set_share_access(&root, Access::Editor).unwrap();
        db.with_conn(|conn| {
            conn.execute_batch(
                "CREATE TRIGGER reject_share_update
                 BEFORE UPDATE ON share_access
                 BEGIN SELECT RAISE(FAIL, 'forced downgrade failure'); END;",
            )?;
            Ok(())
        })
        .unwrap();
        let event = DriveEvent::NodeDeleted {
            id: DriveEventId::from("event-1"),
            node_uid: root,
            parent_node_uid: None,
        };
        let denied = Cell::new(false);

        let applied = apply_access_downgrade(&db, &event, |root| {
            denied.set(root.is_some());
        });
        assert!(applied.is_err());
        assert!(denied.get(), "resident state must fail closed immediately");
        assert!(acknowledge(&db, &event, applied).is_err());
        assert!(
            db.get_event_cursor().unwrap().is_none(),
            "failed downgrade must leave the event unacknowledged"
        );
    }

    #[test]
    fn deleted_resident_root_without_share_row_is_denied_and_tombstoned() {
        let db = Arc::new(Db::open(std::path::Path::new(":memory:")).unwrap());
        let root = uid("resident-without-row");
        assert!(db.share_access(&root).unwrap().is_none());
        let resident = std::cell::RefCell::new(std::collections::HashMap::from([(
            root.clone(),
            Access::Editor,
        )]));
        let event = DriveEvent::NodeDeleted {
            id: DriveEventId::from("event-missing-row"),
            node_uid: root.clone(),
            parent_node_uid: None,
        };

        let applied = apply_access_downgrade(&db, &event, |target| {
            assert_eq!(target, Some(&root));
            resident.borrow_mut().insert(root.clone(), Access::Viewer);
        });
        assert!(applied.is_ok());
        assert_eq!(resident.borrow().get(&root), Some(&Access::Viewer));
        assert_eq!(db.share_access(&root).unwrap(), Some(Access::Viewer));

        acknowledge(&db, &event, applied).unwrap();
        assert_eq!(
            db.get_event_cursor().unwrap().as_deref(),
            Some("event-missing-row")
        );
    }

    #[test]
    fn continuity_downgrade_failure_denies_memory_and_retains_cursor() {
        let db = Arc::new(Db::open(std::path::Path::new(":memory:")).unwrap());
        let root = uid("shared");
        db.set_share_access(&root, Access::Editor).unwrap();
        db.with_conn(|conn| {
            conn.execute_batch(
                "CREATE TRIGGER reject_all_share_updates
                 BEFORE UPDATE ON share_access
                 BEGIN SELECT RAISE(FAIL, 'forced global downgrade failure'); END;",
            )?;
            Ok(())
        })
        .unwrap();
        let event = DriveEvent::ContinuityLost {
            id: DriveEventId::from("event-2"),
        };
        let denied_all = Cell::new(false);

        let applied = apply_access_downgrade(&db, &event, |root| {
            denied_all.set(root.is_none());
        });
        assert!(applied.is_err());
        assert!(
            denied_all.get(),
            "all resident shared roots must fail closed immediately"
        );
        assert!(acknowledge(&db, &event, applied).is_err());
        assert!(db.get_event_cursor().unwrap().is_none());
    }

    /// A photo trashed or deleted elsewhere leaves the gallery; one that only
    /// changed is marked stale, so the next refresh reads that node and no other.
    #[test]
    fn a_photo_event_names_what_it_changed() {
        let plan = classify_photo_events(
            &[
                DriveEvent::NodeDeleted {
                    id: DriveEventId::from("e1"),
                    node_uid: uid("deleted"),
                    parent_node_uid: None,
                },
                DriveEvent::NodeUpdated {
                    id: DriveEventId::from("e2"),
                    node_uid: uid("trashed"),
                    parent_node_uid: None,
                    is_trashed: true,
                    is_shared: false,
                },
                DriveEvent::NodeUpdated {
                    id: DriveEventId::from("e3"),
                    node_uid: uid("favorited"),
                    parent_node_uid: None,
                    is_trashed: false,
                    is_shared: false,
                },
            ],
            |_| false,
        );
        assert_eq!(
            plan,
            PhotoEventPlan {
                gone: vec![uid("deleted").to_string(), uid("trashed").to_string()],
                touched: vec![uid("favorited").to_string()],
                full: false,
            }
        );
    }

    /// The feed replays this daemon's own writes. Applying one would cost a
    /// resolve of a node whose changed field the daemon just wrote itself.
    #[test]
    fn our_own_photo_write_is_not_a_remote_change() {
        let plan = classify_photo_events(
            &[DriveEvent::NodeUpdated {
                id: DriveEventId::from("e1"),
                node_uid: uid("ours"),
                parent_node_uid: None,
                is_trashed: false,
                is_shared: false,
            }],
            |claimed| *claimed == uid("ours"),
        );
        assert_eq!(plan, PhotoEventPlan::default());
    }

    /// A gap in the stream means the daemon cannot know what it missed, so it
    /// keeps nothing.
    #[test]
    fn a_lost_photo_event_stream_asks_for_everything() {
        for event in [
            DriveEvent::ContinuityLost {
                id: DriveEventId::from("e1"),
            },
            DriveEvent::ScopeAccessLost {
                id: DriveEventId::from("e1"),
            },
        ] {
            let plan = classify_photo_events(std::slice::from_ref(&event), |_| false);
            assert!(plan.full, "{event:?}");
            assert!(plan.gone.is_empty());
            assert!(plan.touched.is_empty());
        }
    }

    /// Bookkeeping events change nothing about the gallery, and must not buy a
    /// refresh of it.
    #[test]
    fn photo_bookkeeping_events_ask_for_nothing() {
        let plan = classify_photo_events(
            &[
                DriveEvent::CursorAdvanced {
                    id: DriveEventId::from("e1"),
                },
                DriveEvent::SharedWithMeUpdated {
                    id: DriveEventId::from("e2"),
                },
            ],
            |_| false,
        );
        assert_eq!(plan, PhotoEventPlan::default());
    }
}
