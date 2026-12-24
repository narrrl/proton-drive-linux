//! The search service ([`pdfs_vfs::search`]) over this daemon's indexes.

use super::*;
use pdfs_vfs::search::{Search, SearchRoots};

impl Core {
    /// Search, over this daemon's indexes.
    pub(crate) fn searcher(&self) -> Search {
        let mounts = self.mounts.clone();
        Search::new(
            self.db.clone(),
            self.cache.clone(),
            Arc::new(move |folder| mounts.lock().contains_key(&folder)),
            self.indexing.clone(),
        )
    }

    /// See [`Search::roots`].
    pub(super) fn search_roots(&self) -> SearchRoots {
        self.searcher().roots()
    }
}
