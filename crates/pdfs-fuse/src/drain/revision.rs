//! What the write path asks of the revision drain, which runs in `pdfs-vfs`
//! ([`pdfs_vfs::drain::revision`]).

use std::time::Duration;

use proton_drive_rs::proton_sdk::ids::NodeUid;

use crate::Core;

impl Core {
    /// How long a freshly queued revision of `uid` should wait before a worker
    /// may pick it up ([`Drain::revision_debounce`]).
    pub(crate) fn revision_debounce(&self, uid: &NodeUid) -> Duration {
        self.drainer().revision_debounce(uid)
    }

    /// Tell an upload of `uid` that is on the wire to stop, if there is one
    /// ([`Drain::cancel_upload`]).
    pub(crate) fn cancel_upload(&self, uid: &NodeUid) {
        self.drainer().cancel_upload(uid);
    }
}
