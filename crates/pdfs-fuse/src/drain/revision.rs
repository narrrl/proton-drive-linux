//! Draining a revision: the op runs in `pdfs-vfs`
//! ([`pdfs_vfs::drain::revision`]).

use super::*;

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

    /// Upload a staged revision of a file the server already knows about
    /// ([`Drain::drain_revision`]).
    pub(crate) fn drain_revision(&self, op: &PendingOp) -> Result<(), Box<dyn std::error::Error>> {
        self.drainer().drain_revision(op)
    }
}
