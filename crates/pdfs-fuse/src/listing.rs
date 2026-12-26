//! Folder listings: when one is listed again, and what a listing from Drive
//! is merged with (queued ops, landed creates, offline copies).

use super::*;
use pdfs_vfs::listings::{Fetched, ListError, Listings, ListingsHost};

/// How many folders the mount lists on Drive at once, in the daemon's
/// admission ([`pdfs_sched::Class::Listing`]).
///
/// Above what the mount's workers ([`workers::FUSE_WORKERS`]) and a burst
/// of commands list at once, so for now the admission counts cold listings
/// in `pdfs diagnostics` and rarely makes one wait. A lookup must not queue
/// behind a pin walking a large tree; a lower limit waits for a policy that
/// tells the two apart.
pub(crate) const COLD_LISTINGS: usize = 32;

impl ListingsHost for Core {
    type Admission = pdfs_sched::Permit;

    fn is_online(&self) -> bool {
        Core::is_online(self)
    }

    fn lost_link(&self, error: &ProtonError, what: &str) -> bool {
        Core::lost_link(self, error, what)
    }

    fn admit_listing(&self) -> impl Future<Output = pdfs_sched::Permit> + Send {
        self.sync.admission.admit(pdfs_sched::Step {
            class: pdfs_sched::Class::Listing,
            root: 0,
        })
    }

    fn bounded<T: Send>(
        &self,
        limit: Duration,
        call: impl Future<Output = Result<T, ProtonError>> + Send,
    ) -> impl Future<Output = Result<T, ProtonError>> + Send {
        crate::link::bounded_by(limit, call)
    }
}

impl Core {
    /// The listing service over this daemon's DB, with this mount as its
    /// host.
    pub(super) fn listings(&self) -> Listings<Core> {
        Listings::new(
            self.drive.clone(),
            self.db.clone(),
            self.writes.clone(),
            self.rt.clone(),
            self.clone(),
        )
    }

    /// Whether [`Core::ensure_children`] would answer for `ino` without
    /// touching the network. Lets a handler decide between answering inline
    /// and handing off to a worker.
    ///
    /// A resident listing is not enough on its own. A shared folder's, or the
    /// Shared with me root's, is fetched again once it is a minute old, and
    /// that fetch ran on the dispatch loop, so every request on the mount
    /// waited for Drive to answer (`docs/BUGS.md` B219).
    pub(super) fn children_cached(&self, ino: u64) -> bool {
        let (uid, resident) = {
            let st = self.state();
            match st.entries.get(&ino) {
                Some(e) => (e.uid.clone(), st.children.contains_key(&ino)),
                // `list_children` answers ENOENT without the network.
                None => return true,
            }
        };
        if !resident {
            return false;
        }
        let freshness = if is_virtual_uid(&uid) {
            Some(SHARED_WITH_ME_SYNCED_MS.to_string())
        } else if !self.is_own_or_virtual(&uid) && !is_local_uid(&uid) {
            Some(Self::shared_folder_freshness_key(&uid))
        } else {
            None
        };
        freshness.is_none_or(|key| {
            !listing_needs_refresh(self.is_online(), self.shared_listing_stale(&key))
        })
    }

    /// Re-apply the optimistic size of any queued write to `nodes`.
    ///
    /// A node that arrives from the remote (or from its DB row) carries the size
    /// of the revision the *server* holds, which for a file with a write still
    /// queued is the pre-write size — often 0 for a file created moments ago.
    /// Interning it as-is silently reverts the optimistic size that
    /// `record_pending_write` stamped, and a file that stats as 0 bytes is a file
    /// the kernel will not issue a single `read` for: `cat` prints nothing and
    /// the staged blob that `read_range` would have served is never asked for.
    /// That reads as data loss even though nothing is lost (B11).
    ///
    /// [`Core::hydrate`] does the same thing for the restart case. This covers
    /// every *live* re-enumeration — which is what a rename or move triggers,
    /// since both invalidate the listings they touch.
    ///
    /// Snapshots the pending map and returns before any caller takes the state
    /// lock: no site in the daemon holds `pending` and `state` at once, and this
    /// is not the place to become the first.
    pub(super) fn stamp_pending_sizes(&self, nodes: &mut [Node]) {
        self.listings().stamp_pending_sizes(nodes);
    }

    pub(super) fn is_own_or_virtual(&self, uid: &NodeUid) -> bool {
        is_own_or_virtual_uid(uid, &self.primary_root_uid.volume_id)
    }

    /// Serve a listing without the network: the one already in memory if any,
    /// else whatever children the DB still knows. The fallback only answers
    /// until the link is back, when [`Core::relist_offline_listings`] drops it:
    /// a listing dropped as stale may lack a child another device made, and a
    /// create over that name lands as a conflict copy rather than an `EIO` now.
    pub(super) fn adopt_stale_listing(
        &self,
        ino: u64,
        folder_uid: &NodeUid,
        cached: bool,
        primary_root: bool,
        asked: Option<u64>,
    ) -> Result<(), Errno> {
        if cached {
            return Ok(());
        }
        let nodes = self.db.known_children(folder_uid).map_err(|e| {
            warn!(%folder_uid, error = %e, "db known_children failed");
            Errno::EIO
        })?;
        debug!(%folder_uid, count = nodes.len(), "offline: listing a folder from what the DB knows");
        self.link.stale_listings.lock().insert(ino);
        self.adopt_db_listing(ino, folder_uid, nodes, primary_root, asked)
    }

    /// Relist every folder [`Core::adopt_stale_listing`] served while offline.
    pub(crate) fn relist_offline_listings(&self) {
        let stale = std::mem::take(&mut *self.link.stale_listings.lock());
        if stale.is_empty() {
            return;
        }
        let mut st = self.state();
        for &ino in &stale {
            st.invalidate_listing(ino);
        }
        drop(st);
        for mount in self.states.live() {
            if let Some(notifier) = mount.notifier.get() {
                for &ino in &stale {
                    let _ = notifier.inval_inode(ino);
                }
            }
        }
    }

    /// Install `nodes`, read from the DB, as `ino`'s listing. With `asked`,
    /// answers EAGAIN if the listing was dropped since
    /// ([`State::listing_dropped_since`]).
    pub(super) fn adopt_db_listing(
        &self,
        ino: u64,
        folder_uid: &NodeUid,
        mut nodes: Vec<Node>,
        primary_root: bool,
        asked: Option<u64>,
    ) -> Result<(), Errno> {
        let folder_uid = folder_uid.clone();
        if primary_root {
            nodes.retain(|node| !is_virtual_uid(&node.uid));
        }
        // Before the lock: a DB row carries the size the server last
        // sealed, which a queued write is ahead of (B11).
        self.stamp_pending_sizes(&mut nodes);
        let hidden = self.writes.hidden();
        let mut st = self.state();
        if st.children.contains_key(&ino) {
            return Ok(());
        }
        if asked.is_some_and(|asked| st.listing_dropped_since(ino, asked)) {
            return Err(Errno::EAGAIN);
        }
        let mut child_inos = Vec::with_capacity(nodes.len());
        let mut needs_size = Vec::new();
        for node in nodes {
            if !node_visible(&node, &folder_uid, &hidden) {
                continue;
            }
            if matches!(
                &node.kind,
                NodeKind::File {
                    claimed_size: None,
                    ..
                }
            ) {
                needs_size.push(node.uid.clone());
            }
            child_inos.push(st.intern_from_db(ino, node));
        }
        st.children.insert(ino, child_inos.into());
        let root_snapshot = primary_root.then(|| RootListingSnapshot::capture(&st, ino).unwrap());
        drop(st);
        self.flush_access_changes();
        if let Some(snapshot) = root_snapshot {
            self.reconcile_virtual_root_dentry(ino, snapshot)?;
        }
        // Rows persisted from a cheap enumeration whose upgrade never
        // ran (a restart in between, say) still owe their real sizes.
        self.spawn_size_upgrade(ino, needs_size);
        Ok(())
    }

    /// Enumerate `ino`'s children from the remote and cache them. No-op if the
    /// directory has already been listed. Network I/O happens without the lock
    /// held so concurrent metadata reads aren't blocked behind a fetch.
    ///
    /// A listing that changed while it was being published answers EAGAIN: the
    /// root listed again after a restart, an event, a newer refresh of a shared
    /// folder. The listing is still owed, so it is taken again rather than
    /// handed to the lookup or open that asked (B159).
    ///
    /// The last attempt takes what Drive answers even if the listing was
    /// dropped meanwhile: a folder that changes without pause still has to be
    /// listed, and its next change drops the listing again.
    pub(super) fn ensure_children(&self, ino: u64) -> Result<(), Errno> {
        for _ in 1..LISTING_ATTEMPTS {
            match self.list_children(ino, false) {
                Err(e) if e.code() == Errno::EAGAIN.code() => {
                    debug!(ino, "listing changed while it was published; listing again");
                }
                done => return done,
            }
        }
        self.list_children(ino, true)
    }

    /// What `read` finds in the listing of folder `ino`, listed first if it is
    /// not resident.
    ///
    /// The listing can be dropped again between [`Core::ensure_children`] and
    /// the lock it is read under: by an event, or a refresh. What is gone then
    /// is what the folder holds, not the files in it, so it is listed again
    /// rather than read as empty (`docs/BUGS.md` B350).
    pub(super) fn listed<T>(
        &self,
        ino: u64,
        read: impl Fn(&State, &[u64]) -> T,
    ) -> Result<T, Errno> {
        for _ in 0..LISTING_READ_ATTEMPTS {
            if let Some(found) = self.listed_once(ino, &read)? {
                return Ok(found);
            }
            debug!(ino, "listing dropped before it was read; listing again");
        }
        Err(Errno::EAGAIN)
    }

    /// One attempt of [`Core::listed`]: `None` when the listing was dropped
    /// before it could be read. For the dispatch loop, which must leave listing
    /// it again to a worker.
    pub(super) fn listed_once<T>(
        &self,
        ino: u64,
        read: impl Fn(&State, &[u64]) -> T,
    ) -> Result<Option<T>, Errno> {
        self.ensure_children(ino)?;
        let st = self.state();
        Ok(st.children.get(&ino).map(|kids| read(&st, kids)))
    }

    /// One attempt of [`Core::ensure_children`], the last one if `last`.
    pub(super) fn list_children(&self, ino: u64, last: bool) -> Result<(), Errno> {
        let (folder_uid, cached) = {
            let st = self.state();
            match st.entries.get(&ino) {
                Some(e) => (e.uid.clone(), st.children.contains_key(&ino)),
                None => return Err(Errno::ENOENT),
            }
        };
        if is_virtual_uid(&folder_uid) {
            return self.ensure_shared_children(ino);
        }

        let primary_root =
            is_primary_root_listing(self.session.primary, &folder_uid, &self.primary_root_uid);
        let foreign = !self.is_own_or_virtual(&folder_uid) && !is_local_uid(&folder_uid);
        let foreign_key = foreign.then(|| Self::shared_folder_freshness_key(&folder_uid));
        let refresh_foreign = foreign_key.as_deref().is_some_and(|key| {
            listing_needs_refresh(self.is_online(), self.shared_listing_stale(key))
        });
        if cached && !refresh_foreign {
            if primary_root {
                self.reconcile_virtual_root_dentry(ino, self.resident_root_listing_snapshot(ino)?)?;
            }
            return Ok(());
        }
        // Noted before the DB is read, and the DB read once it has every change
        // the tree has. A listing is dropped under the lock and its row is
        // written after it, so a caller in between found the folder still
        // listed and put the dropped listing back (B366).
        let noted = ListingAsked::begin(self, ino);
        let asked = (!last).then_some(noted.drops);
        // Offline fast path: a folder the DB still records as fully enumerated
        // can be rebuilt from disk without hitting the API, even if its listing
        // was trimmed from the hot cache mid-run.
        let cached_nodes = if refresh_foreign {
            Ok(None)
        } else {
            self.db.children_if_listed(&folder_uid)
        };
        match cached_nodes {
            Ok(Some(nodes)) => {
                return self.adopt_db_listing(ino, &folder_uid, nodes, primary_root, asked);
            }
            Ok(None) => {}
            Err(e) => warn!(%folder_uid, error = %e, "db children_if_listed failed"),
        }
        // Drive knows nothing by a stand-in. Until its mkdir lands the folder
        // is only here, and once it has, the DB holds what Drive does. A
        // listing dropped meanwhile was asked of Drive, and every lookup in
        // the folder failed with EIO (`docs/BUGS.md` B125).
        if is_local_uid(&folder_uid) {
            let nodes = self.db.known_children(&folder_uid).map_err(|e| {
                warn!(%folder_uid, error = %e, "db known_children failed");
                Errno::EIO
            })?;
            return self.adopt_db_listing(ino, &folder_uid, nodes, primary_root, asked);
        }
        if !self.is_online() {
            return self.adopt_stale_listing(ino, &folder_uid, cached, primary_root, asked);
        }
        // Single flight: callers that find the folder unlisted at the same
        // time share one listing. Each used to ask Drive itself, and all but
        // the first threw the answer away. A follower waits for the leader and
        // takes what it published; when the leader failed, the follower lists
        // the folder itself, so each caller still gets its own answer. A
        // shared folder's refresh is left out: its generation check answers a
        // caller EAGAIN on its own.
        let _lead = if foreign {
            None
        } else {
            match self.listing_flights.join(&folder_uid) {
                Some(lead) => Some(lead),
                None if self.state().children.contains_key(&ino) => return Ok(()),
                None => None,
            }
        };

        // Every shared folder's publication is checked against the generation
        // it was fetched under, a first listing as much as a refresh. Only a
        // refresh used to read it, and a listing an owner's change had
        // dropped from the cache panicked the mount thread (B327).
        let generation = foreign.then(|| self.shared.shared_generation.load(Ordering::SeqCst));
        // Read before the queue is: a create that lands from here on may retire
        // a stand-in the listing holds (B330).
        let landings = self.writes.landings();
        let fetched = ListingAsked::begin(self, ino);
        // The service asks Drive, inside the daemon's admission of cold
        // listings, and lays the queue over a folder of the account's own
        // (B132, B166). A shared folder's listing is published as Drive has it.
        let Fetched {
            listed: uids,
            nodes: mut filtered_nodes,
        } = match self.listings().fetch(&folder_uid, !foreign) {
            Ok(fetched) => fetched,
            Err(ListError::Offline) => {
                return self.adopt_stale_listing(ino, &folder_uid, cached, primary_root, asked);
            }
            Err(ListError::Failed) => return Err(Errno::EIO),
        };
        if foreign {
            let hidden = self.writes.hidden();
            for node in &mut filtered_nodes {
                node.parent_uid = Some(folder_uid.clone());
            }
            let _publication = self.shared.shared_publication.lock();
            let current = self.shared.shared_generation.load(Ordering::SeqCst);
            if generation.is_some_and(|fetched| !refresh_generation_is_current(fetched, current)) {
                return Err(Errno::EAGAIN);
            }
            let removed = self
                .db
                .publish_foreign_children(&folder_uid, &uids, &filtered_nodes)
                .map_err(|error| {
                    error!(%folder_uid, %error, "publishing foreign-folder listing failed");
                    Errno::EIO
                })?;
            let mut snapshot = self.db.visible_children(&folder_uid).map_err(|error| {
                error!(%folder_uid, %error, "loading published foreign-folder listing failed");
                Errno::EIO
            })?;
            self.stamp_pending_sizes(&mut snapshot);
            snapshot.retain(|node| node_visible(node, &folder_uid, &hidden));
            let needs_size: Vec<NodeUid> = snapshot
                .iter()
                .filter(|node| {
                    matches!(
                        &node.kind,
                        NodeKind::File {
                            claimed_size: None,
                            ..
                        }
                    )
                })
                .map(|node| node.uid.clone())
                .collect();
            let mut st = self.state();
            for uid in &removed {
                st.hide_foreign_subtree(uid);
            }
            let children: Vec<u64> = snapshot
                .into_iter()
                .map(|node| st.intern_from_db(ino, node))
                .collect();
            st.children.insert(ino, children.into());
            drop(st);
            self.flush_access_changes();
            if let Some(key) = foreign_key.as_deref() {
                self.mark_shared_refresh_success(key);
            }
            self.spawn_size_upgrade(ino, needs_size);
            return Ok(());
        }

        let preassigned = state::inos_for(&self.db, &filtered_nodes);
        let mut st = self.state();
        // Lost the race? Another thread already populated it.
        if st.children.contains_key(&ino) {
            return Ok(());
        }
        // A create that landed after the queue was read gave its node the real
        // uid, in its row and in the tree. The stand-in the listing still
        // holds was put in as a node of its own, under an inode nothing else
        // knew, and what was made in the folder by its path afterwards was
        // sent to a parent Drive never had. Taken again, the listing has the
        // node as it landed (B330).
        //
        // The same for a file that Drive lists where a lost answer had left it,
        // and that was moved here meanwhile: it showed in both folders (B409).
        if self.writes.landings() != landings
            && (lists_a_landed_stand_in(&self.db, &filtered_nodes)
                || lists_what_is_elsewhere(&st, ino, &filtered_nodes))
        {
            return Err(Errno::EAGAIN);
        }
        // An event dropped the folder's listing while this one was on its way,
        // so Drive may have answered before the change the event reports.
        // Published, it stayed until something else changed in the folder, and
        // a file or folder made on another device was missing (B359).
        if !last && st.listing_dropped_since(ino, fetched.drops) {
            return Err(Errno::EAGAIN);
        }
        let mut child_inos = Vec::with_capacity(filtered_nodes.len());
        // Files whose real size the cheap enumeration could not read. Collected
        // before interning so the upgrade below has the uids without re-walking.
        let needs_size: Vec<NodeUid> = filtered_nodes
            .iter()
            .filter(|n| {
                matches!(
                    &n.kind,
                    NodeKind::File {
                        claimed_size: None,
                        ..
                    }
                )
            })
            .map(|n| n.uid.clone())
            .collect();
        let inos = st.intern_batch_with_inos(ino, filtered_nodes, preassigned);
        child_inos.extend(inos);
        st.children.insert(ino, child_inos.into());
        let root_snapshot = primary_root.then(|| RootListingSnapshot::capture(&st, ino).unwrap());
        // Record the listing as complete so a later restart (or a trimmed hot
        // cache) can rebuild it from the DB without the API. Written with the
        // children's rows when the lock goes, not under it.
        st.record_listed(folder_uid.clone());
        drop(st);
        self.flush_access_changes();
        if let Some(snapshot) = root_snapshot {
            self.reconcile_virtual_root_dentry(ino, snapshot)?;
        }
        self.spawn_size_upgrade(ino, needs_size);
        Ok(())
    }

    /// A page of the photos timeline (newest first), sliced out of the DB.
    /// `Ok(None)` when the account has no photos volume.
    ///
    /// Stale-while-revalidate: a persisted timeline is served *immediately*, and
    /// refreshed on the runtime if it is older than [`TIMELINE_TTL`] — so opening
    /// the app paints from disk rather than waiting on a full `enumerate_timeline`
    /// (which returns the whole timeline, not a page). Only an empty DB blocks on
    /// the network, i.e. the very first run.
    ///
    /// Metadata only: a thumbnail path is attached for photos whose thumbnail is
    /// already cached, and nothing is downloaded here — the front-end pulls the
    /// thumbnails it actually paints via [`Photos::photo_thumbs`](crate::photos::Photos::photo_thumbs).
    pub(super) fn listing_stale(&self, key: &str, ttl: Duration) -> bool {
        pdfs_vfs::trash::listing_stale(&self.db, key, ttl)
    }
}

/// A listing asked of Drive, noted in the tree until it is dropped
/// ([`State::listing_asked`]).
struct ListingAsked<'a> {
    core: &'a Core,
    ino: u64,
    /// How often the folder's listing had been dropped when it was asked.
    drops: u64,
}

impl<'a> ListingAsked<'a> {
    fn begin(core: &'a Core, ino: u64) -> Self {
        let mut st = core.state();
        let drops = st.listing_asked(ino);
        st.settle();
        Self { core, ino, drops }
    }
}

impl Drop for ListingAsked<'_> {
    fn drop(&mut self) {
        self.core.state().listing_answered(self.ino);
    }
}

/// Whether `nodes`, a listing read from the queue, hold a stand-in whose row
/// is gone: its create has landed, or it was deleted, since the queue was
/// read.
fn lists_a_landed_stand_in(db: &Db, nodes: &[Node]) -> bool {
    nodes.iter().any(|node| {
        is_local_uid(&node.uid) && matches!(db.node_by_uid(&node.uid.to_string()), Ok(None))
    })
}

/// Whether the tree has one of `nodes`, a listing of folder `ino`, in another
/// folder.
fn lists_what_is_elsewhere(st: &State, ino: u64, nodes: &[Node]) -> bool {
    nodes.iter().any(|node| {
        let known = st.by_uid.get(&node.uid).and_then(|at| st.entries.get(at));
        known.is_some_and(|entry| entry.parent != ino)
    })
}
