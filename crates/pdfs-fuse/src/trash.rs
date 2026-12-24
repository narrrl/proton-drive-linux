//! The trash service ([`pdfs_vfs::trash`]) with this daemon as its host.

use super::*;
use pdfs_vfs::trash::{Trash, TrashHost};

impl TrashHost for Core {
    fn invalidate_listings_of(&self, parents: &[NodeUid]) {
        // Keyed by uid, so it applies to every mount: a restored node reappears
        // in whichever mounts show its parent, not only the primary one.
        self.for_each_state(|st| {
            for parent in parents {
                if let Some(&ino) = st.by_uid.get(parent) {
                    st.invalidate_listing(ino);
                }
            }
        });
    }

    fn drop_local(&self, uids: &[NodeUid]) {
        Core::drop_local(self, uids);
    }

    fn changed(&self) {
        self.events.publish(&[Topic::Trash]);
    }
}

impl Core {
    /// [`Trash::invalidate_trash`], without building the service.
    pub(super) fn invalidate_trash(&self) {
        pdfs_vfs::trash::invalidate_trash(&self.db);
    }

    /// The trash service, with this daemon as its host.
    pub(crate) fn trash(&self) -> Trash {
        Trash::new(
            self.drive.clone(),
            self.rt.clone(),
            self.db.clone(),
            self.services.clone(),
            self.writes.clone(),
            self.trash_jobs.clone(),
            Arc::new(self.clone()),
        )
    }
}
