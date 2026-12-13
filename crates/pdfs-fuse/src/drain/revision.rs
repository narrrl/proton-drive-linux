//! What the write path asks of the revision drain, which runs in `pdfs-vfs`
//! ([`pdfs_vfs::drain::revision`]).

use proton_drive_rs::proton_sdk::ids::NodeUid;

use crate::Core;

impl Core {
    /// Tell an upload of `uid` that is on the wire to stop, if there is one
    /// ([`Drain::cancel_upload`]).
    ///
    /// [`Drain::cancel_upload`]: pdfs_vfs::drain::Drain::cancel_upload.
    pub(crate) fn cancel_upload(&self, uid: &NodeUid) {
        self.drainer().cancel_upload(uid);
    }
}
