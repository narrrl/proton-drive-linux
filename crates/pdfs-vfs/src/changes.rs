//! What changed on Drive since a stored cursor, as facts an adapter applies to
//! what it shows.
//!
//! Drive's event feed names a node and, usually, its folder; never a name or a
//! revision. So a fact says only which node changed and where it sits:
//! [`Fact::Bound`] (created, edited, renamed or moved in), [`Fact::Unbound`]
//! (trashed or deleted) and [`Fact::Rebuild`] (changes went by unseen). An
//! adapter reads the node again for the rest. The FUSE adapter turns facts
//! into kernel invalidations; Cloud Files turns them into placeholder updates.
//!
//! [`Changes`] keeps the cursor in the DB. An adapter applies each event and
//! then acknowledges it, which stores the cursor, so after a restart the feed
//! resumes past the last event applied and replays nothing applied before. A
//! missing cursor, or one Drive no longer knows, is a rebuild: nothing can say
//! what changed before it.

use std::collections::{HashSet, VecDeque};
use std::future::Future;
use std::sync::Arc;

use pdfs_drive::DriveApi;
use pdfs_store::db::Db;
use proton_drive_rs::proton_sdk::error::ProtonError;
use proton_drive_rs::proton_sdk::ids::{DriveEventId, NodeUid};
use proton_drive_rs::{DriveEvent, DriveEventScopeId};

/// One change on Drive, as an adapter applies it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fact {
    /// `uid` is in Drive's tree, under `parent` when the feed names it. It is
    /// new there, or its content, name or place changed: read it again.
    Bound {
        uid: NodeUid,
        parent: Option<NodeUid>,
    },
    /// `uid` left `parent`: moved to the trash when `trashed`, else deleted
    /// for good or no longer shared with this account.
    Unbound {
        uid: NodeUid,
        parent: Option<NodeUid>,
        trashed: bool,
    },
    /// What changed went by unseen, or access to shared items may have
    /// changed: rebuild from full listings.
    Rebuild,
}

impl Fact {
    /// The fact one event reports, or `None` for one that only moves the
    /// cursor.
    pub fn of(event: &DriveEvent) -> Option<Fact> {
        match event {
            DriveEvent::NodeUpdated {
                node_uid,
                parent_node_uid,
                is_trashed: false,
                ..
            } => Some(Fact::Bound {
                uid: node_uid.clone(),
                parent: parent_node_uid.clone(),
            }),
            DriveEvent::NodeUpdated {
                node_uid,
                parent_node_uid,
                is_trashed: true,
                ..
            } => Some(Fact::Unbound {
                uid: node_uid.clone(),
                parent: parent_node_uid.clone(),
                trashed: true,
            }),
            DriveEvent::NodeDeleted {
                node_uid,
                parent_node_uid,
                ..
            } => Some(Fact::Unbound {
                uid: node_uid.clone(),
                parent: parent_node_uid.clone(),
                trashed: false,
            }),
            DriveEvent::ContinuityLost { .. }
            | DriveEvent::ScopeAccessLost { .. }
            | DriveEvent::SharedWithMeUpdated { .. } => Some(Fact::Rebuild),
            DriveEvent::CursorAdvanced { .. }
            | DriveEvent::ExternalInvitationsConvertible { .. } => None,
        }
    }
}

/// How many applied node-update ids [`Changes`] remembers. Far more than a
/// replay can reach back: one comes from a batch whose last event was not its
/// newest, so it repeats at most what that batch held.
pub const RECENT_EVENTS: usize = 4096;

/// The node updates applied lately, by event id, so one that comes round again
/// is skipped rather than applied twice.
///
/// The feed can deliver the same event twice in a batch, and a batch whose
/// events come out of order leaves the cursor short of its newest event, so the
/// next poll replays what lay past it. An update applied twice is not harmless
/// in the FUSE adapter: the first copy of its own change claims the echo it
/// recorded, and the second, unclaimed, reads as someone else's edit and evicts
/// the bytes a partial write is about to gap-fill from (`docs/BUGS.md` B123).
///
/// Only node updates: a delete is idempotent, and a continuity loss names the
/// cursor it lost, which is an id already applied.
#[derive(Default)]
struct RecentEvents {
    ids: HashSet<DriveEventId>,
    order: VecDeque<DriveEventId>,
}

impl RecentEvents {
    /// Whether `event` was applied already.
    fn contains(&self, event: &DriveEvent) -> bool {
        matches!(event, DriveEvent::NodeUpdated { id, .. } if self.ids.contains(id))
    }

    /// Record `event` as applied.
    fn record(&mut self, event: &DriveEvent) {
        let DriveEvent::NodeUpdated { id, .. } = event else {
            return;
        };
        if !self.ids.insert(id.clone()) {
            return;
        }
        self.order.push_back(id.clone());
        if self.order.len() > RECENT_EVENTS
            && let Some(old) = self.order.pop_front()
        {
            self.ids.remove(&old);
        }
    }
}

/// The event feed of one Drive scope, from the cursor stored in the DB.
pub struct Changes {
    drive: Arc<dyn DriveApi>,
    db: Arc<Db>,
    scope: DriveEventScopeId,
    cursor: Option<DriveEventId>,
    /// The last event applied since the cursor was stored.
    unsaved: Option<DriveEventId>,
    recent: RecentEvents,
}

impl Changes {
    /// Resume from the cursor the DB holds, if it holds one.
    pub fn open(
        drive: Arc<dyn DriveApi>,
        db: Arc<Db>,
        scope: DriveEventScopeId,
    ) -> pdfs_core::Result<Self> {
        let cursor = db.get_event_cursor()?.map(DriveEventId::from);
        Ok(Changes {
            drive,
            db,
            scope,
            cursor,
            unsaved: None,
            recent: RecentEvents::default(),
        })
    }

    /// The event the feed resumes after.
    pub fn cursor(&self) -> Option<&DriveEventId> {
        self.cursor.as_ref()
    }

    /// Whether there is no cursor to resume from. The adapter rebuilds what it
    /// shows from full listings, then calls [`Changes::head`] and
    /// [`Changes::adopt`].
    pub fn needs_rebuild(&self) -> bool {
        self.cursor.is_none()
    }

    /// The newest event in the scope, or `None` when the scope has none yet.
    pub fn head(&self) -> impl Future<Output = Result<Option<DriveEventId>, ProtonError>> + Send {
        let drive = self.drive.clone();
        let scope = self.scope.clone();
        async move {
            let events = drive.enumerate_events(&scope, None).await?;
            Ok(events.last().map(|e| e.id().clone()))
        }
    }

    /// Store `head` as the cursor, after a rebuild.
    pub fn adopt(&mut self, head: DriveEventId) -> pdfs_core::Result<()> {
        self.db.set_event_cursor(head.as_str())?;
        self.cursor = Some(head);
        self.unsaved = None;
        Ok(())
    }

    /// The events past the cursor. Owns what it needs, so the caller can bound
    /// it.
    pub fn poll(&self) -> impl Future<Output = Result<Vec<DriveEvent>, ProtonError>> + Send {
        let drive = self.drive.clone();
        let scope = self.scope.clone();
        let cursor = self.cursor.clone();
        async move { drive.enumerate_events(&scope, cursor.as_ref()).await }
    }

    /// Bring the SDK's own caches (folder keys, entity cache) level with
    /// `event`, before the adapter applies it. Without this a node re-keyed or
    /// moved by another client keeps a stale key in the SDK.
    pub fn converge<'a>(
        &self,
        event: &'a DriveEvent,
    ) -> impl Future<Output = Result<(), ProtonError>> + Send + 'a {
        let drive = self.drive.clone();
        async move { drive.invalidate_caches_for_event(event).await }
    }

    /// Whether `event` was applied already, so the adapter skips it. Only an
    /// acknowledged event counts: one whose apply failed is offered again by
    /// the next poll, and is no repeat then. A repeat moves the cursor in
    /// memory only: the stored one already covers it.
    pub fn is_repeat(&mut self, event: &DriveEvent) -> bool {
        let repeat = self.recent.contains(event);
        if repeat {
            self.cursor = Some(event.id().clone());
        }
        repeat
    }

    /// Move the cursor past `event`, once `applied` says it was applied. On an
    /// error it stays, so the next poll offers the event again. The stored
    /// cursor follows with [`Changes::save`].
    pub fn acknowledge(
        &mut self,
        event: &DriveEvent,
        applied: pdfs_core::Result<()>,
    ) -> pdfs_core::Result<()> {
        applied?;
        self.recent.record(event);
        self.cursor = Some(event.id().clone());
        self.unsaved = self.cursor.clone();
        Ok(())
    }

    /// Store the cursor, once everything the acknowledged events changed is
    /// stored too. An event applied but not yet stored comes back after a
    /// restart and is applied again, which only drops cached state once more.
    /// On an error the next call stores it.
    pub fn save(&mut self) -> pdfs_core::Result<()> {
        if let Some(id) = &self.unsaved {
            self.db.set_event_cursor(id.as_str())?;
            self.unsaved = None;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    use pdfs_drive::sim::fake_drive::{FakeDrive, Faults, VOLUME};
    use proton_drive_rs::proton_sdk::ids::{LinkId, VolumeId};

    use super::*;

    struct TempDir(PathBuf);
    impl TempDir {
        fn new() -> Self {
            static N: AtomicU64 = AtomicU64::new(0);
            let p = std::env::temp_dir().join(format!(
                "pdfs-changes-{}-{}",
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

    fn uid(link: &str) -> NodeUid {
        NodeUid::new(VolumeId::from("vol"), LinkId::from(link))
    }

    fn update(id: &str) -> DriveEvent {
        DriveEvent::NodeUpdated {
            id: DriveEventId::from(id),
            node_uid: uid("file"),
            parent_node_uid: None,
            is_trashed: false,
            is_shared: false,
        }
    }

    struct Fixture {
        dir: TempDir,
        rt: tokio::runtime::Runtime,
        drive: Arc<FakeDrive>,
    }

    impl Fixture {
        fn new() -> Self {
            Fixture {
                dir: TempDir::new(),
                rt: tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .unwrap(),
                drive: FakeDrive::new(),
            }
        }

        /// The feed as a daemon starting now sees it: the DB is the one an
        /// earlier run left.
        fn start(&self) -> Changes {
            let db = Arc::new(Db::open(&self.dir.0.join("cache.db")).unwrap());
            let client = self.drive.client(5, Faults::none());
            let scope = DriveEventScopeId::new(VolumeId::from(VOLUME));
            Changes::open(Arc::new(client), db, scope).unwrap()
        }

        /// Seed a first run's cursor at Drive's head.
        fn seed(&self, changes: &mut Changes) {
            assert!(changes.needs_rebuild());
            let head = self.rt.block_on(changes.head()).unwrap().expect("a head");
            changes.adopt(head).unwrap();
        }

        fn facts(&self, changes: &Changes) -> Vec<(DriveEvent, Option<Fact>)> {
            self.rt
                .block_on(changes.poll())
                .unwrap()
                .into_iter()
                .map(|e| {
                    let fact = Fact::of(&e);
                    (e, fact)
                })
                .collect()
        }
    }

    #[test]
    fn a_stored_cursor_replays_the_same_facts_after_restart() {
        let f = Fixture::new();
        f.drive.device().mkdir("docs");
        let mut first = f.start();
        f.seed(&mut first);

        let file = f.drive.device().write("docs/a.txt", b"alpha");
        f.drive.device().rename("docs/a.txt", "b.txt");
        f.drive.device().trash("docs/b.txt");
        let batch = f.facts(&first);
        assert!(batch.len() >= 3, "a create, a rename and a trash");
        assert!(batch.iter().any(|(_, fact)| matches!(
            fact,
            Some(Fact::Bound { uid, .. }) if *uid == file
        )));
        assert!(matches!(
            batch.last().unwrap().1,
            Some(Fact::Unbound { ref uid, trashed: true, .. }) if *uid == file
        ));

        // Apply only the first event, then stop.
        let (event, _) = &batch[0];
        first.acknowledge(event, Ok(())).unwrap();
        first.save().unwrap();
        drop(first);

        let mut second = f.start();
        assert!(!second.needs_rebuild());
        let again = f.facts(&second);
        let rest: Vec<_> = batch[1..].iter().map(|(_, fact)| fact.clone()).collect();
        let replayed: Vec<_> = again.iter().map(|(_, fact)| fact.clone()).collect();
        assert_eq!(replayed, rest, "the rest, and nothing applied before");

        for (event, _) in &again {
            assert!(!second.is_repeat(event));
            second.acknowledge(event, Ok(())).unwrap();
        }
        // Stopped before the cursor was stored: they all come again.
        drop(second);
        let mut third = f.start();
        let again = f.facts(&third);
        assert_eq!(again.len(), rest.len());
        for (event, _) in &again {
            third.acknowledge(event, Ok(())).unwrap();
        }
        third.save().unwrap();
        drop(third);
        assert!(f.facts(&f.start()).is_empty(), "everything was applied");
    }

    #[test]
    fn a_failed_apply_keeps_the_event_for_the_next_poll() {
        let f = Fixture::new();
        let mut changes = f.start();
        f.seed(&mut changes);
        f.drive.device().write("a.txt", b"alpha");
        let batch = f.facts(&changes);
        let failed = Err(pdfs_core::Error::Other("the DB is full".into()));
        assert!(changes.acknowledge(&batch[0].0, failed).is_err());
        changes.save().unwrap();
        drop(changes);
        let ids = |batch: &[(DriveEvent, Option<Fact>)]| -> Vec<String> {
            batch
                .iter()
                .map(|(e, _)| e.id().as_str().to_string())
                .collect()
        };
        assert_eq!(ids(&f.facts(&f.start())), ids(&batch));
    }

    #[test]
    fn a_lost_cursor_leads_to_a_rebuild() {
        let f = Fixture::new();
        // No cursor at all: a first run, or a DB that lost it.
        let mut changes = f.start();
        assert!(changes.needs_rebuild());
        f.seed(&mut changes);
        drop(changes);
        let mut changes = f.start();
        assert!(!changes.needs_rebuild());

        // A cursor Drive no longer knows.
        changes
            .adopt(DriveEventId::from("expired-long-ago"))
            .unwrap();
        let batch = f.facts(&changes);
        assert_eq!(batch.len(), 1);
        assert_eq!(batch[0].1, Some(Fact::Rebuild));
    }

    /// An event whose apply failed comes back with the next poll, and has to
    /// be applied then: skipped as a repeat, its change was lost and the
    /// cursor moved past it with the next event.
    #[test]
    fn a_failed_event_is_no_repeat_when_it_comes_back() {
        let f = Fixture::new();
        let mut changes = f.start();
        let event = update("e1");
        assert!(!changes.is_repeat(&event));
        let failed = Err(pdfs_core::Error::Other("not applied".into()));
        assert!(changes.acknowledge(&event, failed).is_err());
        assert!(!changes.is_repeat(&event), "offered again, applied again");
        changes.acknowledge(&event, Ok(())).unwrap();
        assert!(changes.is_repeat(&event));
    }

    #[test]
    fn a_node_update_seen_again_is_skipped_but_other_events_are_not() {
        let f = Fixture::new();
        let mut changes = f.start();
        for id in ["e1", "e2"] {
            let event = update(id);
            assert!(!changes.is_repeat(&event));
            changes.acknowledge(&event, Ok(())).unwrap();
        }
        assert!(changes.is_repeat(&update("e1")), "a duplicate or replay");
        assert_eq!(changes.cursor().map(|c| c.as_str()), Some("e1"));
        let lost = DriveEvent::ContinuityLost {
            id: DriveEventId::from("e2"),
        };
        assert!(
            !changes.is_repeat(&lost),
            "names the cursor, which was applied"
        );
    }

    #[test]
    fn recent_events_forget_the_oldest_past_their_bound() {
        let update = |n: usize| update(&format!("e{n}"));
        let mut recent = RecentEvents::default();
        for n in 0..=RECENT_EVENTS {
            assert!(!recent.contains(&update(n)));
            recent.record(&update(n));
        }
        assert_eq!(recent.ids.len(), RECENT_EVENTS);
        assert!(!recent.contains(&update(0)), "the oldest was forgotten");
        assert!(recent.contains(&update(RECENT_EVENTS)));
    }

    #[test]
    fn each_event_is_one_fact() {
        let parent = Some(uid("folder"));
        let trashed = DriveEvent::NodeUpdated {
            id: DriveEventId::from("t"),
            node_uid: uid("file"),
            parent_node_uid: parent.clone(),
            is_trashed: true,
            is_shared: false,
        };
        let deleted = DriveEvent::NodeDeleted {
            id: DriveEventId::from("d"),
            node_uid: uid("file"),
            parent_node_uid: parent.clone(),
        };
        assert_eq!(
            Fact::of(&update("u")),
            Some(Fact::Bound {
                uid: uid("file"),
                parent: None
            })
        );
        assert_eq!(
            Fact::of(&trashed),
            Some(Fact::Unbound {
                uid: uid("file"),
                parent: parent.clone(),
                trashed: true
            })
        );
        assert_eq!(
            Fact::of(&deleted),
            Some(Fact::Unbound {
                uid: uid("file"),
                parent,
                trashed: false
            })
        );
        let id = DriveEventId::from("c");
        assert_eq!(
            Fact::of(&DriveEvent::CursorAdvanced { id: id.clone() }),
            None
        );
        for lost in [
            DriveEvent::ContinuityLost { id: id.clone() },
            DriveEvent::ScopeAccessLost { id: id.clone() },
            DriveEvent::SharedWithMeUpdated { id },
        ] {
            assert_eq!(Fact::of(&lost), Some(Fact::Rebuild));
        }
    }
}
