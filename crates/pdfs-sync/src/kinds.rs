//! Paths that changed their kind: a folder where the last sync had a file, or a
//! file where it had a folder.
//!
//! A pass plans each path as one kind. A path that is a file on one side and a
//! folder on the other fits neither plan, so it is taken apart first
//! ([`kind_clash`]): the old one is deleted by this pass, as any deletion is,
//! and the new one synced by the next. When both sides have something to keep,
//! the one here is set aside as a conflict copy (`docs/BUGS.md` B391).

use pdfs_store::db::StoredSyncEntry;

use crate::model::{LocalItem, LocalSig, RemoteItem};
use crate::planner::{remote_sig, revision_moved};

/// What to do about a path that is not the kind it was, or not the same kind on
/// both sides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KindClash {
    /// Only the baseline row is of the other kind. Without it the path is
    /// new, which it is.
    ForgetRow,
    /// Drive has the new one, and nothing changed here: delete ours.
    TakeDrive,
    /// The new one is here, and nothing changed on Drive: trash Drive's.
    TakeLocal,
    /// Both sides have something the other never had: set ours aside.
    KeepBoth,
    /// A program is writing the file here: leave the path alone for now.
    Busy,
}

/// Whether the baseline row is a folder's. Only a file's has what Drive said of
/// its content.
pub(crate) fn is_dir_row(row: &StoredSyncEntry) -> bool {
    row.remote_rev.is_none()
}

/// What to do about a path that is `local` here, `remote` on Drive and had the
/// row `base`, or `None` when its kind is the same everywhere.
/// `changed_below` says whether Drive's folder holds what this computer has
/// never had.
pub fn kind_clash(
    local: Option<&LocalItem>,
    remote: Option<&RemoteItem>,
    base: Option<&StoredSyncEntry>,
    changed_below: impl FnOnce() -> bool,
) -> Option<KindClash> {
    let was_dir = base.map(is_dir_row);
    let (l, r) = match (local, remote) {
        (Some(l), Some(r)) if l.is_dir != r.is_dir => (l, r),
        _ => {
            let is_dir = local.map(|l| l.is_dir).or(remote.map(|r| r.is_dir))?;
            return was_dir
                .is_some_and(|was| was != is_dir)
                .then_some(KindClash::ForgetRow);
        }
    };
    if l.open_for_write {
        return Some(KindClash::Busy);
    }
    let Some(base) = base else {
        return Some(KindClash::KeepBoth);
    };
    let keep_both = if is_dir_row(base) == l.is_dir {
        // Drive's is the new one. A folder here is only removed once nothing
        // unsynced is left in it, so it needs no check.
        !l.is_dir && !LocalSig::from(l).same_content(&LocalSig::from(base))
    } else if r.is_dir {
        changed_below()
    } else {
        remote_sig(base) != Some((r.mtime, r.size))
            || revision_moved(Some(base), r.revision.as_deref())
    };
    Some(match (keep_both, is_dir_row(base) == l.is_dir) {
        (true, _) => KindClash::KeepBoth,
        (false, true) => KindClash::TakeDrive,
        (false, false) => KindClash::TakeLocal,
    })
}

#[cfg(test)]
mod tests {
    use proton_drive_rs::proton_sdk::ids::{LinkId, NodeUid, VolumeId};

    use super::*;

    fn local(is_dir: bool, mtime: i64) -> LocalItem {
        LocalItem {
            is_dir,
            mtime,
            mtime_ns: None,
            size: 1,
            open_for_write: false,
        }
    }

    fn remote(is_dir: bool, revision: &str) -> RemoteItem {
        RemoteItem {
            uid: NodeUid::new(VolumeId::from("v"), LinkId::from("l")),
            is_dir,
            mtime: 5,
            size: 1,
            revision: (!is_dir).then(|| revision.to_owned()),
            sha1: None,
            document: false,
        }
    }

    fn row(is_dir: bool) -> StoredSyncEntry {
        let of_file = |value: &str| (!is_dir).then(|| value.to_owned());
        StoredSyncEntry {
            rel_path: "a".into(),
            remote_uid: Some("v~l".into()),
            local_mtime: 1,
            local_mtime_ns: None,
            local_size: 1,
            remote_rev: of_file("5"),
            remote_hash: of_file("1"),
            remote_revision_id: of_file("r1"),
        }
    }

    const FILE: bool = false;
    const DIR: bool = true;

    #[test]
    fn a_path_of_one_kind_is_no_clash() {
        for kind in [FILE, DIR] {
            let (l, r, base) = (local(kind, 9), remote(kind, "r2"), row(kind));
            for (l, r) in [(Some(&l), Some(&r)), (Some(&l), None), (None, Some(&r))] {
                assert_eq!(kind_clash(l, r, Some(&base), || true), None);
                assert_eq!(kind_clash(l, r, None, || true), None);
            }
            assert_eq!(kind_clash(None, None, Some(&base), || true), None);
        }
    }

    #[test]
    fn a_new_kind_on_one_side_or_the_same_on_both_is_a_new_path() {
        for kind in [FILE, DIR] {
            let (l, r, base) = (local(kind, 9), remote(kind, "r2"), row(!kind));
            for (l, r) in [(Some(&l), Some(&r)), (Some(&l), None), (None, Some(&r))] {
                assert_eq!(
                    kind_clash(l, r, Some(&base), || true),
                    Some(KindClash::ForgetRow)
                );
            }
        }
    }

    #[test]
    fn the_side_that_did_not_change_gives_way() {
        let clash = |l: LocalItem, r: RemoteItem, base: bool, below: bool| {
            kind_clash(Some(&l), Some(&r), Some(&row(base)), || below).unwrap()
        };
        // Drive's is new.
        assert_eq!(
            clash(local(FILE, 1), remote(DIR, ""), FILE, true),
            KindClash::TakeDrive
        );
        assert_eq!(
            clash(local(DIR, 9), remote(FILE, "r2"), DIR, true),
            KindClash::TakeDrive
        );
        // Ours is new.
        assert_eq!(
            clash(local(DIR, 9), remote(FILE, "r1"), FILE, true),
            KindClash::TakeLocal
        );
        assert_eq!(
            clash(local(FILE, 9), remote(DIR, ""), DIR, false),
            KindClash::TakeLocal
        );
    }

    #[test]
    fn what_changed_on_both_sides_is_kept_twice() {
        let clash = |l: LocalItem, r: RemoteItem, base: Option<bool>| {
            let base = base.map(row);
            kind_clash(Some(&l), Some(&r), base.as_ref(), || true)
        };
        for (l, r, base) in [
            // Never synced.
            (local(FILE, 1), remote(DIR, ""), None),
            (local(DIR, 1), remote(FILE, "r1"), None),
            // Edited here, replaced there.
            (local(FILE, 9), remote(DIR, ""), Some(FILE)),
            // Replaced here, edited there.
            (local(DIR, 9), remote(FILE, "r2"), Some(FILE)),
            (local(FILE, 9), remote(DIR, ""), Some(DIR)),
        ] {
            assert_eq!(clash(l, r, base), Some(KindClash::KeepBoth));
        }
    }

    #[test]
    fn a_file_being_written_is_left_alone() {
        let writing = LocalItem {
            open_for_write: true,
            ..local(FILE, 1)
        };
        assert_eq!(
            kind_clash(
                Some(&writing),
                Some(&remote(DIR, "")),
                Some(&row(FILE)),
                || { false }
            ),
            Some(KindClash::Busy)
        );
    }
}
