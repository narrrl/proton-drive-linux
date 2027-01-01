//! The version history service ([`pdfs_vfs::revisions`]) with this daemon as
//! its host.

use std::sync::Arc;

use pdfs_core::CoreResult;
use pdfs_core::control::ActivityKind;
use pdfs_vfs::revisions::{Revisions, RevisionsHost};
use proton_drive_rs::proton_sdk::ids::NodeUid;

use super::Core;

impl RevisionsHost for Core {
    fn require_writable(&self, uid: &NodeUid, what: &str) -> CoreResult<()> {
        self.require_uid_writable(uid)
            .map_err(|error| self.errno_error(error, what))
    }

    fn content_replaced(&self, uid: &NodeUid) {
        // A restore may bring back the very revision an upload of ours
        // replaced, which a listing would otherwise take for a late one
        // (`docs/BUGS.md` B334).
        self.writes.forget_sealed(uid);
        self.cache.evict(uid);
        self.evict_reader(uid);
        // The tree and the kernel still hold the old revision's size: the
        // folder is listed again at the next lookup of the file.
        self.for_each_mount(|st, notify| {
            let Some(&ino) = st.by_uid.get(uid) else {
                return;
            };
            let Some((parent, name)) = st
                .entries
                .get(&ino)
                .map(|entry| (entry.parent, entry.node.name.clone()))
            else {
                return;
            };
            st.invalidate_listing(parent);
            notify.inval_inode(ino);
            notify.inval_entry(parent, name);
        });
        // A file kept offline gets the restored content back on disk, and
        // again when the event of the swap arrives (`docs/BUGS.md` B282).
        if self.cache.is_pinned(uid) {
            self.recheck_pinned(uid);
        }
    }

    fn log_activity(&self, kind: ActivityKind, target: String, detail: String, ok: bool) {
        Core::log_activity(self, kind, target, detail, ok);
    }
}

impl Core {
    /// The revisions service, with this daemon as its host.
    pub(crate) fn revisions(&self) -> Revisions {
        Revisions::new(
            self.drive.clone(),
            self.rt.clone(),
            self.transfers.clone(),
            Arc::new(self.clone()),
        )
    }
}
