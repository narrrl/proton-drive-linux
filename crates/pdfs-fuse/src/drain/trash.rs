//! Draining a trash, and withdrawing a create that was removed before it
//! landed: in `pdfs-vfs` ([`pdfs_vfs::drain::trash`]), run with this daemon
//! as the host.

use super::*;

impl Core {
    /// Apply a queued trash to the remote. See [`Drain::drain_trash`].
    pub(crate) fn drain_trash(&self, op: &PendingOp) -> Result<(), Box<dyn std::error::Error>> {
        self.drainer().drain_trash(op)
    }

    /// Remove a trash op that landed. See [`Drain::retire_trash_op`].
    pub(crate) fn retire_trash_op(
        &self,
        op: &PendingOp,
        uid: &NodeUid,
    ) -> Result<(), Box<dyn std::error::Error>> {
        self.drainer().retire_trash_op(op, uid)
    }
}
