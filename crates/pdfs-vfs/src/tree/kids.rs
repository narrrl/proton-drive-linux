//! What a listed folder holds, and finding one of its children by name.
//!
//! A listing is a list of inodes, and the names are in the tree's entries. A
//! `lookup` compared them one by one, so `ls -l` of a folder with 5,000 files
//! compared 12 million names (`docs/BUGS.md` B379).
//!
//! A large listing keeps an index of its names, made at the first lookup. The
//! index must never miss a name: a file it does not find is a file that does
//! not exist. Two things can change an answer, and neither can happen unseen:
//!
//! - **The listing.** [`Kids`] gives out its inodes for reading only, and
//!   `push` and `retain` tell the index.
//! - **An entry**, which may take another name, go, or come back. [`Entries`]
//!   gives them out for reading only as well, and notes the inode of every
//!   entry it hands out to be changed. An index reads those notes before it
//!   answers.
//!
//! Debug builds index every listing and compare each answer with a search.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::hash::{BuildHasher as _, RandomState};
use std::ops::Deref;

use super::Entry;

/// A listing shorter than this is searched: that is as fast, and most folders
/// are small. Debug builds index every listing, so the tests cover the index.
const INDEX_FROM: usize = if cfg!(debug_assertions) { 1 } else { 64 };

/// Notes kept for the indexes. One that fell further behind is made again.
const MAX_NOTES: usize = 4096;

/// The entries of the tree by inode, with a note of every one that may have
/// changed. Reads go to the map itself.
#[derive(Default)]
pub struct Entries {
    map: HashMap<u64, Entry>,
    /// Inodes handed out for changing, oldest first.
    notes: Vec<u64>,
    /// How many notes were dropped before the first of `notes`.
    dropped: u64,
}

impl Entries {
    pub fn get_mut(&mut self, ino: &u64) -> Option<&mut Entry> {
        self.note(*ino);
        self.map.get_mut(ino)
    }

    pub fn insert(&mut self, ino: u64, entry: Entry) -> Option<Entry> {
        self.note(ino);
        self.map.insert(ino, entry)
    }

    pub fn remove(&mut self, ino: &u64) -> Option<Entry> {
        self.note(*ino);
        self.map.remove(ino)
    }

    #[cfg(test)]
    pub fn clear(&mut self) {
        self.map.clear();
        self.drop_notes();
        // Every index is behind now, also one that had read all the notes.
        self.dropped += 1;
    }

    fn note(&mut self, ino: u64) {
        if self.notes.len() >= MAX_NOTES {
            self.drop_notes();
        }
        self.notes.push(ino);
    }

    fn drop_notes(&mut self) {
        self.dropped += self.notes.len() as u64;
        self.notes.clear();
    }

    /// The end of the notes, for an index that is up to date.
    fn noted(&self) -> u64 {
        self.dropped + self.notes.len() as u64
    }

    /// The notes from `seen` on, `None` if some of them are gone.
    fn notes_since(&self, seen: u64) -> Option<&[u64]> {
        let skip = usize::try_from(seen.checked_sub(self.dropped)?).ok()?;
        self.notes.get(skip..)
    }
}

impl Deref for Entries {
    type Target = HashMap<u64, Entry>;

    fn deref(&self) -> &Self::Target {
        &self.map
    }
}

/// The children of a listed folder, by inode, in the order they were listed.
/// Reads like a slice.
#[derive(Default)]
pub struct Kids {
    inos: Vec<u64>,
    /// Filled while the tree is only borrowed, under the tree's lock.
    names: RefCell<Option<Names>>,
}

impl Kids {
    /// Add a child at the end. The caller checks that it is not in here yet.
    pub fn push(&mut self, ino: u64) {
        self.inos.push(ino);
        if let Some(names) = self.names.get_mut() {
            names.hashes.insert(ino, None);
            names.added.push(ino);
        }
    }

    pub fn retain(&mut self, mut keep: impl FnMut(&u64) -> bool) {
        let names = self.names.get_mut();
        self.inos.retain(|ino| {
            let keep = keep(ino);
            if !keep && let Some(names) = names.as_mut() {
                names.remove(*ino);
            }
            keep
        });
    }

    /// The first child called `name`.
    pub fn named(&self, entries: &Entries, name: &str) -> Option<u64> {
        let search = || {
            let is_named = |ino: &u64| entries.get(ino).is_some_and(|e| e.node.name == name);
            self.inos.iter().copied().find(is_named)
        };
        if self.inos.len() < INDEX_FROM {
            return search();
        }
        let found = {
            let mut names = self.names.borrow_mut();
            let names = names.get_or_insert_default();
            names.catch_up(&self.inos, entries);
            names.find(entries, name)
        };
        let found = match found {
            Found::None => None,
            Found::One(ino) => Some(ino),
            // Two children share the name for a moment. Which one is first
            // only the listing says.
            Found::Several => search(),
        };
        debug_assert_eq!(found, search(), "the name index differs from the listing");
        found
    }
}

impl From<Vec<u64>> for Kids {
    fn from(inos: Vec<u64>) -> Self {
        Self {
            inos,
            names: RefCell::default(),
        }
    }
}

impl Deref for Kids {
    type Target = [u64];

    fn deref(&self) -> &Self::Target {
        &self.inos
    }
}

impl<'a> IntoIterator for &'a Kids {
    type Item = &'a u64;
    type IntoIter = std::slice::Iter<'a, u64>;

    fn into_iter(self) -> Self::IntoIter {
        self.inos.iter()
    }
}

impl std::fmt::Debug for Kids {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.inos.fmt(f)
    }
}

impl PartialEq<Vec<u64>> for Kids {
    fn eq(&self, other: &Vec<u64>) -> bool {
        self.inos == *other
    }
}

enum Found {
    None,
    One(u64),
    Several,
}

/// The names in one listing, as hashes: the names themselves stay in the
/// entries, and an answer is checked there.
#[derive(Default)]
struct Names {
    hasher: RandomState,
    /// Hash of a name, then the child that has it.
    by_hash: BTreeSet<(u64, u64)>,
    /// Every child of the listing. `None` while it has no entry, or its name
    /// was not read yet.
    hashes: HashMap<u64, Option<u64>>,
    /// Children whose name has not been read yet.
    added: Vec<u64>,
    /// How far this has read the notes of [`Entries`]. `None` before the index
    /// is made.
    seen: Option<u64>,
}

impl Names {
    /// Take in what changed since the last lookup, or read every name if that
    /// is no longer known.
    fn catch_up(&mut self, inos: &[u64], entries: &Entries) {
        match self.seen.and_then(|seen| entries.notes_since(seen)) {
            Some(notes) => {
                for &ino in notes {
                    if self.hashes.contains_key(&ino) {
                        self.read_name(ino, entries);
                    }
                }
                for ino in std::mem::take(&mut self.added) {
                    // It can have been taken out again since.
                    if self.hashes.contains_key(&ino) {
                        self.read_name(ino, entries);
                    }
                }
            }
            None => {
                self.by_hash.clear();
                self.hashes.clear();
                self.added.clear();
                for &ino in inos {
                    self.read_name(ino, entries);
                }
            }
        }
        self.seen = Some(entries.noted());
    }

    fn read_name(&mut self, ino: u64, entries: &Entries) {
        let hash = entries
            .get(&ino)
            .map(|entry| self.hasher.hash_one(entry.node.name.as_str()));
        let old = self.hashes.insert(ino, hash).flatten();
        if old == hash {
            return;
        }
        if let Some(old) = old {
            self.by_hash.remove(&(old, ino));
        }
        if let Some(hash) = hash {
            self.by_hash.insert((hash, ino));
        }
    }

    fn remove(&mut self, ino: u64) {
        if let Some(Some(hash)) = self.hashes.remove(&ino) {
            self.by_hash.remove(&(hash, ino));
        }
    }

    fn find(&self, entries: &Entries, name: &str) -> Found {
        let hash = self.hasher.hash_one(name);
        let mut found = Found::None;
        for &(_, ino) in self.by_hash.range((hash, 0)..=(hash, u64::MAX)) {
            // Two names can have one hash.
            if entries.get(&ino).is_none_or(|e| e.node.name != name) {
                continue;
            }
            match found {
                Found::None => found = Found::One(ino),
                _ => return Found::Several,
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pdfs_core::Access;
    use proton_drive_rs::proton_sdk::ids::{LinkId, NodeUid, VolumeId};
    use proton_drive_rs::{Node, NodeKind};

    fn entry(name: &str) -> Entry {
        let uid = NodeUid::new(VolumeId("vol".into()), LinkId(name.into()));
        Entry {
            uid: uid.clone(),
            parent: 1,
            node: Node {
                uid,
                name: name.into(),
                kind: NodeKind::Folder,
                ..super::super::tests::node("x", "root", name, true)
            },
            access: Access::Owner,
            lookup_count: 1,
            open_count: 0,
            unlinked: false,
        }
    }

    fn folder(files: u64) -> (Entries, Kids) {
        let mut entries = Entries::default();
        for ino in 1..=files {
            entries.insert(ino, entry(&format!("file {ino}")));
        }
        (entries, (1..=files).collect::<Vec<_>>().into())
    }

    #[test]
    fn a_child_is_found_through_every_change() {
        let (mut entries, mut kids) = folder(100);
        assert_eq!(kids.named(&entries, "file 7"), Some(7));
        assert_eq!(kids.named(&entries, "new"), None);

        entries.insert(101, entry("new"));
        assert_eq!(kids.named(&entries, "new"), None, "not in the listing yet");
        kids.push(101);
        assert_eq!(kids.named(&entries, "new"), Some(101));

        entries.get_mut(&7).unwrap().node.name = "other".into();
        assert_eq!(kids.named(&entries, "file 7"), None);
        assert_eq!(kids.named(&entries, "other"), Some(7));

        kids.retain(|&ino| ino != 7);
        assert_eq!(kids.named(&entries, "other"), None);
        // Its entry changes after it left the listing.
        entries.get_mut(&7).unwrap().node.name = "file 8".into();
        assert_eq!(kids.named(&entries, "file 8"), Some(8));

        entries.remove(&8);
        assert_eq!(kids.named(&entries, "file 8"), None);
        entries.insert(8, entry("back"));
        assert_eq!(kids.named(&entries, "back"), Some(8));
    }

    #[test]
    fn a_child_added_and_taken_out_between_two_lookups_stays_out() {
        let (mut entries, mut kids) = folder(3);
        kids.named(&entries, "file 1");
        entries.insert(4, entry("new"));
        kids.push(4);
        kids.retain(|&ino| ino != 4);
        assert_eq!(kids.named(&entries, "new"), None);
    }

    #[test]
    fn of_two_children_with_one_name_the_first_listed_is_found() {
        let (mut entries, mut kids) = folder(5);
        kids.named(&entries, "file 1");
        entries.get_mut(&4).unwrap().node.name = "same".into();
        entries.get_mut(&2).unwrap().node.name = "same".into();
        kids.retain(|&ino| ino != 2);
        kids.push(2);
        assert_eq!(kids.named(&entries, "same"), Some(4));
        kids.retain(|&ino| ino != 4);
        assert_eq!(kids.named(&entries, "same"), Some(2));
    }

    #[test]
    fn an_index_that_fell_behind_is_made_again() {
        let (mut entries, kids) = folder(10);
        assert_eq!(kids.named(&entries, "file 3"), Some(3));
        entries.get_mut(&3).unwrap().node.name = "renamed".into();
        for _ in 0..=MAX_NOTES {
            entries.get_mut(&5);
        }
        assert_eq!(kids.named(&entries, "renamed"), Some(3));
        assert_eq!(kids.named(&entries, "file 3"), None);

        entries.clear();
        assert_eq!(kids.named(&entries, "renamed"), None);
    }
}
