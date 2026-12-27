//! Large deletions a wipe guard stopped, and the user's word to make them.
//!
//! A guard cannot tell a disk that is not mounted from a folder emptied on
//! purpose, so it stops the pass and the paths are kept here. A confirmation
//! holds for these paths and no others: when more are missing at the next pass,
//! that pass stops too, and the user is asked again.
//!
//! Kept in memory only. After a restart the first pass stops again.

use std::collections::{HashMap, HashSet};

use parking_lot::Mutex;
use pdfs_core::control::HeldDeletions;

/// The paths a pass would delete, by the side it would delete them on.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Deletions {
    /// Gone from this computer: to be trashed on Drive.
    pub on_drive: HashSet<String>,
    /// Gone from Drive: to be deleted on this computer.
    pub here: HashSet<String>,
}

impl Deletions {
    pub fn len(&self) -> usize {
        self.on_drive.len() + self.here.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn covers(&self, other: &Self) -> bool {
        other.on_drive.is_subset(&self.on_drive) && other.here.is_subset(&self.here)
    }

    fn count(&self) -> HeldDeletions {
        HeldDeletions {
            on_drive: self.on_drive.len() as u64,
            here: self.here.len() as u64,
        }
    }
}

struct Entry {
    deletions: Deletions,
    confirmed: bool,
}

/// What each mirror folder's pass was stopped from deleting.
#[derive(Default)]
pub struct Held(Mutex<HashMap<i64, Entry>>);

impl Held {
    /// Whether the user confirmed all of `planned` for `folder`. When not, it
    /// is kept to be asked about.
    ///
    /// Paths confirmed before stay in what is asked: a pass has more than one
    /// guard, and each names its own paths, so without them a confirmation for
    /// one guard would undo the one for another.
    pub fn allows(&self, folder: i64, planned: Deletions) -> bool {
        let mut held = self.0.lock();
        match held.get_mut(&folder) {
            Some(entry) if entry.confirmed && entry.deletions.covers(&planned) => true,
            Some(entry) if entry.confirmed => {
                entry.deletions.on_drive.extend(planned.on_drive);
                entry.deletions.here.extend(planned.here);
                entry.confirmed = false;
                false
            }
            _ => {
                held.insert(
                    folder,
                    Entry {
                        deletions: planned,
                        confirmed: false,
                    },
                );
                false
            }
        }
    }

    /// What waits for the user's word in `folder`.
    pub fn waiting(&self, folder: i64) -> Option<HeldDeletions> {
        self.0
            .lock()
            .get(&folder)
            .filter(|entry| !entry.confirmed)
            .map(|entry| entry.deletions.count())
    }

    /// Take the user's word for the deletions held in `folder`, if they are as
    /// many as the user was `shown`. Answers whether they are.
    pub fn confirm(&self, folder: i64, shown: HeldDeletions) -> bool {
        match self.0.lock().get_mut(&folder) {
            Some(entry) if !entry.confirmed && entry.deletions.count() == shown => {
                entry.confirmed = true;
                true
            }
            _ => false,
        }
    }

    /// Drop what `folder` holds: a pass went through, or the folder starts
    /// afresh.
    pub fn forget(&self, folder: i64) {
        self.0.lock().remove(&folder);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gone_here(paths: &[&str]) -> Deletions {
        Deletions {
            on_drive: paths.iter().map(|p| p.to_string()).collect(),
            here: HashSet::new(),
        }
    }

    #[test]
    fn a_confirmation_holds_for_the_paths_it_was_given_for() {
        let held = Held::default();
        assert!(!held.allows(1, gone_here(&["a", "b"])));
        let shown = held.waiting(1).unwrap();
        assert_eq!((shown.on_drive, shown.here), (2, 0));
        assert!(held.confirm(1, shown));
        assert_eq!(held.waiting(1), None);
        assert!(held.allows(1, gone_here(&["a", "b"])));
        // Some are deleted already when a pass is cut short.
        assert!(held.allows(1, gone_here(&["b"])));

        // As many, but not the same ones.
        assert!(!held.allows(1, gone_here(&["a", "c"])));
        assert_eq!(held.waiting(1).unwrap().on_drive, 3);
        assert!(!held.allows(2, gone_here(&["a"])));
    }

    #[test]
    fn a_confirmation_for_another_count_or_side_is_refused() {
        let held = Held::default();
        assert!(!held.confirm(1, HeldDeletions::default()));
        held.allows(1, gone_here(&["a", "b"]));
        for shown in [(1, 0), (0, 2), (2, 1)] {
            let (on_drive, here) = shown;
            assert!(
                !held.confirm(1, HeldDeletions { on_drive, here }),
                "{shown:?}"
            );
        }
        held.forget(1);
        assert!(!held.confirm(
            1,
            HeldDeletions {
                on_drive: 2,
                here: 0
            }
        ));
    }
}
