//! Draining a rename or a move: the op runs in `pdfs-vfs`
//! ([`pdfs_vfs::drain::rename`]).

use super::*;

impl Core {
    /// Apply a queued rename/move to the remote.
    pub(crate) fn drain_rename(&self, op: &PendingOp) -> Result<(), Box<dyn std::error::Error>> {
        self.drainer().drain_rename(op)
    }
}
