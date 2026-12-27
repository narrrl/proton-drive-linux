//! The write-back drain: turning queued mutations into remote calls.
//!
//! Every write the kernel hands us is answered the moment its bytes and its
//! `pending_op` row are on disk, which is what lets a `cp`
//! into the mount run at disk speed and lets an offline write succeed at all.
//! The drain is the other half: the workers that walk that queue and perform
//! the uploads, creates, renames and trashes it recorded. It runs in
//! `pdfs-vfs` ([`pdfs_vfs::drain`]), with this daemon as its host
//! ([`DrainHost`], in `host.rs`).

use pdfs_vfs::drain::Drain;
#[cfg(test)]
use {
    pdfs_store::cache::Baseline,
    pdfs_store::db::{OP_CREATE, OP_MKDIR, OP_RENAME, OP_REVISION, OP_TRASH, PendingOp},
    pdfs_vfs::drain::queue::*,
    pdfs_vfs::drain::{LandingUpload, keeps_landed_upload},
    proton_drive_rs::Node,
    proton_drive_rs::proton_sdk::ids::NodeUid,
    std::fs::File,
    std::sync::Arc,
    std::sync::atomic::Ordering,
    std::time::{Duration, Instant},
};

use super::Core;
#[cfg(test)]
use {
    super::parse_node_uid,
    parking_lot::Mutex,
    pdfs_core::control::SyncIssue,
    pdfs_store::db::{PARK_EXPIRY_MS, RenameMeta},
    pdfs_vfs::drain::{DRAIN_BACKOFF_MAX, DRAIN_BACKOFF_MIN, TrashedMove, WriteAuthority},
    proton_drive_rs::proton_sdk::api::ResponseCode,
    proton_drive_rs::proton_sdk::error::ProtonError,
};

mod host;
mod revision;

pub(crate) use pdfs_vfs::drain::DrainState;
#[cfg(test)]
use pdfs_vfs::drain::rename::trashed_move_folder;

impl Core {
    /// Drain the pending-op queue: the background half of every write
    /// ([`Drain::run_pending_drain`]). `primary` marks the one worker that also
    /// runs the queue's idle chores.
    pub(crate) fn run_pending_drain(&self, primary: bool) {
        self.drainer().run_pending_drain(primary);
    }

    /// The parts of the daemon the drain works on, with this daemon as its
    /// host: what the drain in `pdfs-vfs` runs on.
    pub(crate) fn drainer(&self) -> Drain<'_, Core> {
        Drain {
            host: self,
            drive: &*self.drive,
            db: &self.db,
            cache: &self.cache,
            tree: &self.state,
            writes: &self.writes,
            reads: &self.reads,
            state: &self.drain,
            transfers: &self.transfers,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pdfs_core::Access;
    use pdfs_store::db::Db;
    use pdfs_vfs::drain::revision::{
        is_own_self_supersede, placeholder_base, placeholder_record, revision_changed,
    };
    use pdfs_vfs::drain::{adoptable, held_by_queued_change, holds_bytes};
    use pdfs_vfs::open::WriteHandle;
    use proton_drive_rs::NodeKind;
    use proton_drive_rs::proton_sdk::ids::{LinkId, VolumeId};
    use std::cell::Cell;
    use std::sync::atomic::AtomicU64;

    #[test]
    fn a_drain_worker_that_missed_the_stop_wake_up_does_not_sleep() {
        // Another worker took the stop's wake-up, and this one slept out its
        // timeout, past the stop's deadline (B180).
        let wake = (Mutex::new(false), parking_lot::Condvar::new());
        let started = Instant::now();
        sleep_for_drain_work(&wake, || true, Duration::from_secs(5));
        assert!(started.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn an_offline_worker_waits_the_idle_poll_for_a_past_due_op() {
        // The op fell due long ago, and offline nobody attempts it, so it
        // stays due: waiting for it was a zero wait, forever (B200).
        assert_eq!(idle_wait(false, Some(0), 10_000), DRAIN_IDLE_POLL);
    }

    #[test]
    fn a_claiming_worker_waits_only_until_the_next_op_falls_due() {
        assert_eq!(
            idle_wait(true, Some(12_000), 10_000),
            Duration::from_secs(2)
        );
        assert_eq!(idle_wait(true, Some(0), 10_000), Duration::ZERO);
        assert_eq!(idle_wait(true, None, 10_000), DRAIN_IDLE_POLL);
    }

    fn pending(kind: &str) -> PendingOp {
        PendingOp {
            id: 0,
            kind: kind.to_string(),
            uid: NodeUid::new(VolumeId::from("v"), LinkId::from("node")).to_string(),
            parent_uid: Some(NodeUid::new(VolumeId::from("v"), LinkId::from("parent")).to_string()),
            name: Some("name".to_string()),
            blob_path: (kind == OP_REVISION).then(|| "/staging/blob".to_string()),
            meta_json: None,
            created_at: 1,
            attempts: 0,
            last_error: None,
            next_attempt_at: 0,
        }
    }

    /// The park's only ordinary exit is the transient-to-final rename. The
    /// sweep is what happens when that rename never comes.
    #[test]
    fn a_park_expires_only_once_it_is_old_and_nobody_holds_the_file() {
        let now = PARK_EXPIRY_MS * 10;
        // Fresh: the writer may still rename it.
        assert_eq!(
            park_verdict(now - PARK_EXPIRY_MS + 1, now, false, true),
            ParkVerdict::Keep
        );
        // Old, but still open: a slow write is not an abandoned one.
        assert_eq!(
            park_verdict(now - PARK_EXPIRY_MS, now, true, true),
            ParkVerdict::Keep
        );
        // Old and closed: no rename is coming.
        assert_eq!(
            park_verdict(now - PARK_EXPIRY_MS, now, false, true),
            ParkVerdict::Release
        );
    }

    /// A transient create is queued a moment before its node is written. A
    /// sweep in between dropped it, and the rename to the finished name then
    /// failed with `EBUSY` (B145).
    #[test]
    fn a_refusal_from_drive_is_sorted_into_an_issue_and_the_network_is_not() {
        use proton_drive_rs::proton_sdk::error::ProtonApiError;
        let api = |code, http_status| {
            ProtonError::Api(ProtonApiError {
                code,
                http_status,
                message: String::new(),
                details: None,
            })
        };
        let issue = |e: ProtonError| refusal(&e);
        assert_eq!(
            issue(api(ResponseCode::InsufficientQuota, 422)),
            Some(Some(SyncIssue::Quota))
        );
        assert_eq!(
            issue(api(ResponseCode::NotEnoughPermissions, 403)),
            Some(Some(SyncIssue::Access))
        );
        assert_eq!(
            issue(api(ResponseCode::DoesNotExist, 404)),
            Some(Some(SyncIssue::Missing))
        );
        assert_eq!(
            issue(api(ResponseCode::TooManyChildren, 422)),
            Some(Some(SyncIssue::Limit))
        );
        // A refusal nobody sorted clears an earlier issue; the network keeps it.
        assert_eq!(issue(api(ResponseCode::AlreadyExists, 422)), Some(None));
        assert_eq!(issue(api(ResponseCode::RequestTimeout, 408)), None);
        // An error that is no refusal from Drive at all is no issue either.
        assert_eq!(refusal(&std::io::Error::other("disk")), None);

        // The drain sees Drive's error wrapped by whatever called it.
        #[derive(Debug)]
        struct Wrapped(ProtonError);
        impl std::fmt::Display for Wrapped {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("uploading")
            }
        }
        impl std::error::Error for Wrapped {
            fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
                Some(&self.0)
            }
        }
        let wrapped = Wrapped(api(ResponseCode::InsufficientSpace, 422));
        assert_eq!(refusal(&wrapped), Some(Some(SyncIssue::Quota)));
    }

    /// An op that waited for a queued trash to free its name retried only
    /// after the doubled backoff, past the moment the trash landed.
    #[test]
    fn a_held_name_is_a_wait_and_other_failures_are_not() {
        assert!(waits_for_name(held_by_queued_change("c.bin").as_ref()));
        assert_eq!(
            held_by_queued_change("c.bin").to_string(),
            "c.bin is still held by a node whose trash or rename is queued"
        );
        assert!(!waits_for_name(&std::io::Error::other("disk")));
    }

    /// A write waiting for its file's read-back is retried after the shortest
    /// wait, not the doubling backoff of a failure (B317), and is no name wait.
    #[test]
    fn a_write_waiting_for_its_read_back_is_retried_soon() {
        use pdfs_vfs::drain::{DRAIN_BACKOFF_MIN, read_back_pending};
        let e = read_back_pending();
        assert!(waits_for_read_back(e.as_ref()));
        assert!(!waits_for_name(e.as_ref()));
        assert!(!waits_for_read_back(&std::io::Error::other("disk")));
        assert!(!waits_for_read_back(
            held_by_queued_change("c.bin").as_ref()
        ));
        assert_eq!(
            drain_backoff(5, waits_for_read_back(e.as_ref()), 7),
            DRAIN_BACKOFF_MIN
        );
    }

    #[test]
    fn a_parked_create_is_dropped_only_once_its_file_is_gone_and_closed() {
        let now = PARK_EXPIRY_MS * 10;
        // Just queued, its node not written yet.
        assert_eq!(park_verdict(now - 3, now, false, false), ParkVerdict::Keep);
        // Still open: the writer has not let go of it.
        assert_eq!(
            park_verdict(now - PARK_UNLISTED_GRACE_MS, now, true, false),
            ParkVerdict::Keep
        );
        // Gone for a while and closed: the file was deleted.
        assert_eq!(
            park_verdict(now - PARK_UNLISTED_GRACE_MS, now, false, false),
            ParkVerdict::Drop
        );
    }

    #[test]
    fn drain_authorities_match_each_operation_kind() {
        for kind in [OP_REVISION, OP_TRASH] {
            assert_eq!(pending_op_authorities(&pending(kind)).unwrap().len(), 1);
        }
        for kind in [OP_CREATE, OP_MKDIR] {
            let authorities = pending_op_authorities(&pending(kind)).unwrap();
            assert_eq!(authorities.len(), 1);
            assert_eq!(authorities[0].to_string(), "v~parent");
        }
        let authorities = pending_op_authorities(&pending(OP_RENAME)).unwrap();
        assert_eq!(authorities.len(), 2);
        assert_eq!(authorities[0].to_string(), "v~node");
        assert_eq!(authorities[1].to_string(), "v~parent");
        let withdrawn = PendingOp {
            uid: "local~never-landed".to_string(),
            ..pending(OP_TRASH)
        };
        let authorities = pending_op_authorities(&withdrawn).unwrap();
        assert_eq!(authorities.len(), 1);
        assert_eq!(authorities[0].to_string(), "v~parent");
        let withdrawn = PendingOp {
            parent_uid: None,
            ..withdrawn
        };
        assert!(pending_op_authorities(&withdrawn).unwrap().is_empty());
    }

    fn folder_node(link: &str, parent: Option<&str>) -> Node {
        Node {
            uid: NodeUid::new(VolumeId::from("v"), LinkId::from(link)),
            parent_uid: parent
                .map(|parent| NodeUid::new(VolumeId::from("v"), LinkId::from(parent))),
            kind: NodeKind::Folder,
            name: link.to_string(),
            creation_time: 0,
            modification_time: 0,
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
    fn a_refused_move_identifies_a_trashed_ancestor_on_either_side() {
        let source = folder_node("source", Some("old"));
        let destination = folder_node("destination", Some("new"));
        let mut old = folder_node("old", None);
        let mut new = folder_node("new", None);
        let find = |old: &Node, new: &Node| {
            trashed_move_folder([&source.uid, &destination.uid], |uid| {
                [&source, &destination, old, new]
                    .into_iter()
                    .find(|node| node.uid == *uid)
                    .cloned()
            })
        };
        old.trashed = true;
        assert_eq!(find(&old, &new).as_deref(), Some("old"));
        old.trashed = false;
        new.trashed = true;
        let error = TrashedMove(find(&old, &new).unwrap());
        assert_eq!(refusal(&error), Some(Some(SyncIssue::Trashed)));
        assert!(error.to_string().contains("‘new’"));
        new.trashed = false;
        assert_eq!(find(&old, &new), None);
    }

    #[test]
    fn queued_cross_parent_rename_retains_viewer_source_authority_after_local_move() {
        use std::sync::atomic::{AtomicU64, Ordering};

        static N: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "pdfs-drain-rename-access-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let db = Db::open(&dir.join("cache.db")).unwrap();
        let source = folder_node("source", None);
        let destination = folder_node("destination", None);
        let mut moved = file_node(1, 0, None);
        moved.parent_uid = Some(destination.uid.clone());
        for node in [&source, &destination, &moved] {
            db.upsert_node(node).unwrap();
        }
        db.set_share_access(&source.uid, Access::Viewer).unwrap();
        db.set_share_access(&destination.uid, Access::Editor)
            .unwrap();

        let mut op = pending(OP_RENAME);
        op.uid = moved.uid.to_string();
        op.parent_uid = Some(destination.uid.to_string());
        op.meta_json = Some(
            serde_json::to_string(&RenameMeta {
                original_parent_uid: source.uid.to_string(),
                original_name: Some(moved.name.clone()),
            })
            .unwrap(),
        );
        let authorities = pending_op_authorities(&op).unwrap();
        assert_eq!(authorities.len(), 3);
        assert_eq!(authorities[1], source.uid);

        let applied = Cell::new(false);
        let disposition = run_authorized_drain(
            &op,
            |uid| match db.effective_node_access(uid).unwrap() {
                Some(access) if access.writable() => WriteAuthority::Writable,
                Some(_) => WriteAuthority::Denied,
                None => WriteAuthority::Unknown,
            },
            || {
                applied.set(true);
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(disposition, DrainDisposition::AccessDeferred);
        assert!(!applied.get());
        assert_eq!(
            db.effective_node_access(&moved.uid).unwrap(),
            Some(Access::Editor),
            "the node's optimistic destination ancestry is writable"
        );
        drop(db);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn viewer_deferred_drain_never_applies_or_consumes_an_attempt() {
        use std::sync::atomic::{AtomicU64, Ordering};

        static N: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "pdfs-drain-access-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let db = Db::open(&dir.join("cache.db")).unwrap();
        let mut queued = pending(OP_REVISION);
        queued.attempts = 2;
        db.enqueue_op(&queued).unwrap();
        let op = db.pending_ops().unwrap().remove(0);
        let before_count = db.pending_op_counts().unwrap();
        let applied = Cell::new(false);

        let disposition = run_authorized_drain(
            &op,
            |_| WriteAuthority::Denied,
            || {
                applied.set(true);
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(disposition, DrainDisposition::AccessDeferred);
        assert!(!applied.get(), "no API surrogate may run while read-only");
        db.defer_op_without_attempt(op.id, 5_000).unwrap();

        let retained = db.pending_ops().unwrap();
        let after_count = db.pending_op_counts().unwrap();
        assert_eq!(retained.len(), 1);
        assert_eq!(retained[0].attempts, op.attempts);
        assert_eq!(after_count.uploads, before_count.uploads);
        assert_eq!(after_count.changes, before_count.changes);
        drop(db);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A deferral that never clears has to stop being silent. Found in the field
    /// as revision ops whose node had left the local tree: `require_uid_access`
    /// reads an unknown node as `EACCES`, so they were re-deferred every five
    /// seconds for thirty days with `attempts` at zero, `last_error` null and
    /// `failing_ops` at zero — 18 GiB of accepted writes that `pdfs status`
    /// reported as ordinary queued uploads.
    #[test]
    fn an_access_deferral_that_outlives_the_limit_is_reported_as_failing() {
        use std::sync::atomic::{AtomicU64, Ordering};

        static N: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "pdfs-drain-defer-limit-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let db = Db::open(&dir.join("cache.db")).unwrap();
        db.enqueue_op(&pending(OP_REVISION)).unwrap();
        let op = db.pending_ops().unwrap().remove(0);

        // Two deferrals a recheck apart: the window opens on the first and the
        // second is measured against it, not against itself.
        let now = 1_000_000i64;
        let since = db.defer_op_for_access(op.id, now, now + 5_000).unwrap();
        assert_eq!(since, now, "the first deferral opens the window");
        let later = now + DRAIN_ACCESS_RECHECK.as_millis() as i64;
        assert_eq!(
            db.defer_op_for_access(op.id, later, later + 5_000).unwrap(),
            now,
            "a later deferral keeps the original stamp"
        );
        let queued = db.pending_ops().unwrap();
        assert_eq!(queued[0].attempts, 0, "deferrals consume no attempt");
        assert!(queued[0].last_error.is_none());

        // Past the limit the same deferral is reported like any other stuck op.
        let past = now + DRAIN_ACCESS_DEFER_LIMIT.as_millis() as i64;
        assert_eq!(
            db.defer_op_for_access(op.id, past, past + 5_000).unwrap(),
            now
        );
        db.record_op_failure(op.id, "not writable locally", past + 10_000)
            .unwrap();
        let failed = db.pending_ops().unwrap();
        assert_eq!(failed.len(), 1, "the row and its staged bytes stay queued");
        assert_eq!(failed[0].attempts, 1);
        assert_eq!(
            failed[0].last_error.as_deref(),
            Some("not writable locally")
        );

        // Reporting closes the window, so the next deferral starts a fresh one
        // rather than escalating on every recheck from here on.
        let after = past + 20_000;
        assert_eq!(
            db.defer_op_for_access(op.id, after, after + 5_000).unwrap(),
            after,
            "recording the failure re-armed the window"
        );
        drop(db);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// An op that gets through the access check is no longer blocked, so a
    /// deferral after it must not inherit the earlier run's age and escalate
    /// immediately.
    #[test]
    fn clearing_the_window_makes_the_next_deferral_a_fresh_run() {
        use std::sync::atomic::{AtomicU64, Ordering};

        static N: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "pdfs-drain-defer-clear-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let db = Db::open(&dir.join("cache.db")).unwrap();
        db.enqueue_op(&pending(OP_REVISION)).unwrap();
        let op = db.pending_ops().unwrap().remove(0);

        let now = 2_000_000i64;
        assert_eq!(
            db.defer_op_for_access(op.id, now, now + 5_000).unwrap(),
            now
        );
        db.clear_op_access_deferral(op.id).unwrap();
        let later = now + DRAIN_ACCESS_DEFER_LIMIT.as_millis() as i64;
        assert_eq!(
            db.defer_op_for_access(op.id, later, later + 5_000).unwrap(),
            later,
            "the window reopens at the new deferral, not the old one"
        );
        drop(db);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_authority_the_tree_does_not_have_is_reported_as_unknown_not_deferred() {
        // The B83 distinction, at the point it is made: a uid with no row must
        // not come back as `AccessDeferred`, because deferring waits on a
        // permission change that nothing is going to make. The caller answers
        // an `AuthorityUnknown` by asking the remote instead.
        let op = pending(OP_REVISION);
        let applied = Cell::new(false);
        let disposition = run_authorized_drain(
            &op,
            |_| WriteAuthority::Unknown,
            || {
                applied.set(true);
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(
            disposition,
            DrainDisposition::AuthorityUnknown(parse_node_uid(&op.uid).unwrap())
        );
        assert!(!applied.get(), "an unresolved authority never applies");
    }

    #[test]
    fn a_missing_parent_authority_names_the_parent_not_the_node() {
        // A create's authority is its parent, so that is the uid the remote has
        // to be asked about — reporting the node instead would refetch the
        // thing that does not exist yet.
        let mut op = pending(OP_CREATE);
        let parent = folder_node("vanished-parent", None);
        op.parent_uid = Some(parent.uid.to_string());
        let disposition =
            run_authorized_drain(&op, |_| WriteAuthority::Unknown, || Ok(())).unwrap();
        assert_eq!(
            disposition,
            DrainDisposition::AuthorityUnknown(parent.uid.clone())
        );
    }

    /// A file deleted while its create was sent has no row here, only a trash
    /// that names the folder it was made in (B425).
    #[test]
    fn a_folder_answers_for_the_trash_of_a_node_never_in_the_tree() {
        let folder = folder_node("folder", None).uid;
        let mut op = pending(OP_TRASH);
        op.parent_uid = Some(folder.to_string());
        let ask = |answer: WriteAuthority| {
            let folder = folder.clone();
            run_authorized_drain(
                &op,
                |uid| match *uid == folder {
                    true => answer,
                    false => WriteAuthority::Unknown,
                },
                || Ok(()),
            )
            .unwrap()
        };
        assert_eq!(ask(WriteAuthority::Writable), DrainDisposition::Applied);
        assert_eq!(
            ask(WriteAuthority::Denied),
            DrainDisposition::AccessDeferred
        );
        assert_eq!(
            ask(WriteAuthority::Unknown),
            DrainDisposition::AuthorityUnknown(pdfs_drive::parse_uid(&op.uid).unwrap())
        );
    }

    #[test]
    fn owner_and_editor_drain_authorities_apply_normally() {
        for access in [Access::Owner, Access::Editor] {
            let applied = Cell::new(false);
            let disposition = run_authorized_drain(
                &pending(OP_REVISION),
                |_| {
                    if access.writable() {
                        WriteAuthority::Writable
                    } else {
                        WriteAuthority::Denied
                    }
                },
                || {
                    applied.set(true);
                    Ok(())
                },
            )
            .unwrap();
            assert_eq!(disposition, DrainDisposition::Applied);
            assert!(applied.get());
        }
    }

    fn file_node(mtime: i64, size: i64, rev: Option<&str>) -> Node {
        Node {
            uid: NodeUid::new(VolumeId::from("v"), LinkId::from("l")),
            parent_uid: None,
            kind: NodeKind::File {
                media_type: "text/plain".into(),
                total_size_on_storage: size,
                active_revision_state: None,
                active_revision_id: rev.map(String::from),
                claimed_size: Some(size),
                claimed_modification_time: None,
                content_sha1: None,
            },
            name: "f.txt".into(),
            creation_time: 0,
            modification_time: mtime,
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
    fn a_failing_op_backs_off_to_the_maximum_with_a_spread() {
        let at = |attempts| drain_backoff(attempts, false, 7);
        assert!(at(1) >= DRAIN_BACKOFF_MIN * 2);
        assert!(at(2) > at(1));
        // Reached, which the doubling capped at 2^6 never did.
        assert!(at(8) >= DRAIN_BACKOFF_MAX);
        assert!(at(30) <= DRAIN_BACKOFF_MAX + DRAIN_BACKOFF_MAX / 5);
        // Ops that failed together do not all come back together.
        let waits: std::collections::HashSet<_> =
            (1..=20).map(|id| drain_backoff(8, false, id)).collect();
        assert!(waits.len() > 5, "{waits:?}");
        // A wait for a name stays short however often it repeats.
        assert_eq!(drain_backoff(30, true, 7), DRAIN_BACKOFF_MIN);
    }

    #[test]
    fn only_a_fresh_empty_twin_of_the_same_kind_is_adopted() {
        // The op was queued at t=1000 s, after a create that got no answer.
        let queued = 1_000_000;
        let made = |mut node: Node, secs: i64| {
            node.creation_time = secs;
            node
        };
        assert!(adoptable(
            false,
            &made(file_node(0, 0, None), 990),
            queued,
            &[]
        ));
        assert!(adoptable(
            true,
            &made(folder_node("d", None), 990),
            queued,
            &[]
        ));
        // Made long before the op: someone else's file, not our lost create.
        assert!(!adoptable(
            false,
            &made(file_node(0, 0, None), 800),
            queued,
            &[]
        ));
        // Our create leaves a file empty; one with other content is someone
        // else's.
        assert!(!adoptable(
            false,
            &made(file_node(0, 5, None), 990),
            queued,
            &[]
        ));
        // The kind has to match what the op makes.
        assert!(!adoptable(
            true,
            &made(file_node(0, 0, None), 990),
            queued,
            &[]
        ));
        assert!(!adoptable(
            false,
            &made(folder_node("d", None), 990),
            queued,
            &[]
        ));
    }

    #[test]
    fn a_twin_holding_the_bytes_the_create_sent_is_adopted() {
        // The create uploaded its bytes and lost the answer (B127).
        let queued = 1_000_000;
        let mut twin = file_node(0, 5, None);
        twin.creation_time = 990;
        if let NodeKind::File { content_sha1, .. } = &mut twin.kind {
            *content_sha1 = Some("AA55".into());
        }
        let sent = |shas: &[&str]| shas.iter().map(|sha| sha.to_string()).collect::<Vec<_>>();
        assert!(adoptable(false, &twin, queued, &sent(&["aa55"])));
        assert!(!adoptable(false, &twin, queued, &sent(&["bb66"])));
        assert!(!adoptable(false, &twin, queued, &[]));
        assert!(!adoptable(true, &twin, queued, &sent(&["aa55"])));
        // An attempt sent these bytes before a write replaced them (B156).
        assert!(adoptable(false, &twin, queued, &sent(&["aa55", "bb66"])));
        assert!(holds_bytes(&twin, "aa55"));
        assert!(!holds_bytes(&twin, "bb66"));
    }

    #[test]
    fn a_landed_upload_stays_cached_unless_it_would_crowd_the_cache_out() {
        const GIB: u64 = 1 << 30;
        let budget = 5 * GIB;
        // An edited document or a source file: read back from disk, not Drive.
        assert!(keeps_landed_upload(false, 40_000, budget));
        assert!(keeps_landed_upload(false, budget / 16, budget));
        // A video the user copied in would push out what they read lately.
        assert!(!keeps_landed_upload(false, budget / 16 + 1, budget));
        // Pinned content is kept whatever its size, and so is everything when
        // the cache has no cap.
        assert!(keeps_landed_upload(true, 4 * GIB, budget));
        assert!(keeps_landed_upload(false, 4 * GIB, 0));
    }

    #[test]
    fn a_landing_upload_counts_until_its_guard_goes() {
        let count = Arc::new(AtomicU64::new(0));
        let first = LandingUpload::begin(&count);
        let landed = || -> Result<(), ()> {
            let _second = LandingUpload::begin(&count);
            assert_eq!(count.load(Ordering::SeqCst), 2);
            Err(())
        };
        // Uncounted on an early return too, or the queue never reads empty.
        assert!(landed().is_err());
        assert_eq!(count.load(Ordering::SeqCst), 1);
        drop(first);
        assert_eq!(count.load(Ordering::SeqCst), 0);
    }

    fn baseline(mtime: i64, size: u64, rev: Option<&str>) -> Baseline {
        Baseline {
            mtime,
            size,
            hash: None,
            revision_id: rev.map(String::from),
        }
    }

    #[test]
    fn same_revision_id_is_not_a_conflict_despite_mtime_drift() {
        // The exact shape of the reported bug: same revision, server re-stamped
        // its mtime (1784897777 -> 1784897780), same size. Must NOT conflict.
        let base = baseline(1_784_897_777, 87_438, Some("rev-A"));
        let remote = file_node(1_784_897_780, 87_438, Some("rev-A"));
        assert_eq!(revision_changed(&base, &remote), None);
    }

    #[test]
    fn a_new_revision_id_is_a_conflict_even_at_the_same_size() {
        // A same-size edit by another device advances the revision id: this is a
        // real conflict the id catches where (mtime, size) alone could miss it.
        let base = baseline(100, 40, Some("rev-A"));
        let remote = file_node(100, 40, Some("rev-B"));
        assert!(revision_changed(&base, &remote).is_some());
    }

    /// A write released while its file's create landed keeps the
    /// placeholder's base: the local mtime, a second before the server's
    /// stamp, and no revision id.
    #[test]
    fn a_write_based_on_a_landed_create_placeholder_is_not_a_conflict() {
        let placeholder = baseline(1_795_799_834, 28, None);
        let created = baseline(1_795_799_834, 28, Some("rev-create"));
        let landed = file_node(1_795_799_835, 28, Some("rev-create"));
        assert!(revision_changed(&placeholder, &landed).is_some());
        let base = placeholder_base(&placeholder, Some(&created));
        assert_eq!(revision_changed(&base, &landed), None);
        // Another device writing over the create is still a conflict.
        let edited = file_node(1_795_799_835, 28, Some("theirs"));
        assert!(revision_changed(&base, &edited).is_some());
        // A base with a revision of its own, or another stamp, is left alone.
        let other = baseline(1_795_799_830, 28, None);
        assert_eq!(placeholder_base(&other, Some(&created)), other);
        let revised = baseline(1_795_799_834, 28, Some("older"));
        assert_eq!(placeholder_base(&revised, Some(&created)), revised);
    }

    /// B310: the write was open on the placeholder when the create landed, and
    /// had grown it from 23 bytes to 60. The record of what the create sent
    /// took the tree's 60, matched no base, and the write was a conflict copy
    /// of its own create.
    #[test]
    fn the_placeholder_record_has_the_size_the_create_sent() {
        let landed = file_node(1_797_309_350, 23, Some("rev-create"));
        let created = placeholder_record(1_797_309_349, &landed).expect("a record");
        assert_eq!(created, baseline(1_797_309_349, 23, Some("rev-create")));
        let base = placeholder_base(&baseline(1_797_309_349, 23, None), Some(&created));
        assert_eq!(revision_changed(&base, &landed), None);
        // Drive kept the stamp: the rebase sees every write, no record needed.
        assert_eq!(placeholder_record(1_797_309_350, &landed), None);
        assert_eq!(
            placeholder_record(1_797_309_349, &file_node(1, 23, None)),
            None
        );
    }

    /// The reported shape (docs/BUGS.md B113): a downloader creates a file
    /// through the mount, and the file is moved before its write drains. The
    /// move re-stamps the node's mtime on the server (1790955809 -> 1790956593),
    /// but the revision is still the empty one the create minted.
    #[test]
    fn a_move_before_the_first_write_drains_is_not_a_conflict() {
        let minted = file_node(1_790_955_809, 0, Some("empty"));
        let path = std::env::temp_dir().join(format!("pdfs-drain-test-{}", std::process::id()));
        let file = File::create(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        let h = WriteHandle::created(2, &minted, file, path);
        let base = baseline(h.base_mtime, h.base_size, h.base_revision_id.as_deref());

        let moved = file_node(1_790_956_593, 0, Some("empty"));
        assert_eq!(revision_changed(&base, &moved), None);
        // Another device writing it is still a conflict.
        let edited = file_node(1_790_956_593, 0, Some("theirs"));
        assert!(revision_changed(&base, &edited).is_some());
    }

    #[test]
    fn without_ids_it_falls_back_to_mtime_and_size() {
        // Old sidecar (no revision id): the (mtime, size) tuple still governs.
        let base = baseline(100, 40, None);
        assert_eq!(revision_changed(&base, &file_node(100, 40, None)), None);
        assert!(revision_changed(&base, &file_node(101, 40, None)).is_some());
        assert!(revision_changed(&base, &file_node(100, 41, None)).is_some());
    }

    #[test]
    fn a_base_known_only_by_its_bytes_is_compared_by_them() {
        // An upload of ours landed and was not read back: the queued write
        // after it is based on its bytes, not on an id or stamp (B322).
        let base = Baseline {
            mtime: 0,
            size: 40,
            hash: Some("AA55".into()),
            revision_id: None,
        };
        let with_sha = |sha: Option<&str>, size: i64| {
            let mut node = file_node(1_797_000_000, size, Some("rev-7"));
            if let NodeKind::File { content_sha1, .. } = &mut node.kind {
                *content_sha1 = sha.map(String::from);
            }
            node
        };
        assert_eq!(revision_changed(&base, &with_sha(Some("aa55"), 40)), None);
        // Another device's bytes, or the same hash claimed at another size.
        assert!(revision_changed(&base, &with_sha(Some("bb66"), 40)).is_some());
        assert!(revision_changed(&base, &with_sha(Some("aa55"), 41)).is_some());
        // Nothing to compare: the stamp it does not have decides, so it forks.
        assert!(revision_changed(&base, &with_sha(None, 40)).is_some());
    }

    #[test]
    fn a_complete_write_over_our_own_sealed_revision_chains_not_forks() {
        // B70 layer B: the partial we sealed ourselves (rev-mine) is what the
        // remote holds; the resume rewrote the whole file. Not a foreign change.
        assert!(is_own_self_supersede(
            true,
            Some("rev-mine"),
            Some("rev-mine")
        ));
    }

    #[test]
    fn a_move_to_a_revision_we_did_not_seal_still_forks() {
        // Another device wrote rev-theirs; we only ever sealed rev-mine. Fork.
        assert!(!is_own_self_supersede(
            true,
            Some("rev-theirs"),
            Some("rev-mine")
        ));
    }

    #[test]
    fn an_incomplete_blob_never_self_supersedes() {
        // Its gaps still refer to the stale base; overwriting would mix
        // revisions, so it must take the conflict-copy path even over our seal.
        assert!(!is_own_self_supersede(
            false,
            Some("rev-mine"),
            Some("rev-mine")
        ));
    }

    #[test]
    fn a_missing_remote_id_never_self_supersedes() {
        // No id to prove the revision was ours: fall through to a fork rather
        // than matching None==None.
        assert!(!is_own_self_supersede(true, None, None));
    }
}

#[cfg(test)]
mod debounce_tests {
    use super::*;
    use pdfs_vfs::drain::revision::{
        DRAIN_REVISION_DEBOUNCE, DRAIN_REVISION_DEBOUNCE_MAX, adaptive_debounce,
    };

    #[test]
    fn a_node_never_uploaded_keeps_the_fixed_grace_period() {
        assert_eq!(adaptive_debounce(None), DRAIN_REVISION_DEBOUNCE);
    }

    #[test]
    fn a_fast_upload_does_not_shorten_the_grace_period() {
        // The 2 seconds are not about upload time at all — they are the window
        // in which a preallocate-then-write tool supersedes its own first
        // close. A file that sends in 50 ms must still get them.
        assert_eq!(
            adaptive_debounce(Some(Duration::from_millis(50))),
            DRAIN_REVISION_DEBOUNCE
        );
    }

    #[test]
    fn a_slow_upload_widens_the_grace_period_to_match() {
        // The case the fixed debounce got wrong: saves arriving faster than the
        // upload completes, each superseding one already on the wire.
        assert_eq!(
            adaptive_debounce(Some(Duration::from_secs(25))),
            Duration::from_secs(25)
        );
    }

    #[test]
    fn a_pathological_upload_cannot_park_a_node() {
        assert_eq!(
            adaptive_debounce(Some(Duration::from_secs(6000))),
            DRAIN_REVISION_DEBOUNCE_MAX
        );
    }
}
