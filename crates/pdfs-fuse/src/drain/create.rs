//! Draining a create or a mkdir: the op runs in `pdfs-vfs`
//! ([`pdfs_vfs::drain::create`]). The park sweep stays here.

use super::*;

impl Core {
    /// Finish adopting the node `op` is for, if its create landed but could
    /// not be read back ([`Drain::finish_adoption`]).
    pub(crate) fn finish_adoption(&self, op: &PendingOp) -> Result<(), Box<dyn std::error::Error>> {
        self.drainer().finish_adoption(op)
    }

    /// Make a node that so far exists only on this machine real
    /// ([`Drain::drain_local_node`]).
    pub(crate) fn drain_local_node(
        &self,
        op: &PendingOp,
    ) -> Result<(), Box<dyn std::error::Error>> {
        self.drainer().drain_local_node(op)
    }

    /// Whether a create other than `op` is on the wire under `name`, in any
    /// folder.
    pub(crate) fn creating_named(&self, op: &PendingOp, name: &str) -> bool {
        self.drainer().creating_named(op, name)
    }

    /// Retire parks that are never going to end (docs/BUGS.md B70).
    ///
    /// A parked create waits for one event: the rename from the transient name
    /// to the finished one. Nothing else ever un-parks it, and plenty of writers
    /// never perform it — an editor unlinks its swap file, a download is
    /// abandoned, or the file was always going to be called `index.tmp`. Such a
    /// row stayed at [`PARK_UNTIL`] for the life of the database, pinning the
    /// only copy of its bytes in `staging/` and counting against the queue.
    ///
    /// Two outcomes, and neither deletes bytes a user can still see:
    ///
    /// * The node is gone from the tree — the file was deleted while its create
    ///   was parked, so the create is no longer wanted. The op and its blob go,
    ///   which is what [`Core::discard_queued_ops`] would have done had the
    ///   delete path reached it.
    /// * The node is still there and has been parked past
    ///   [`PARK_EXPIRY_MS`] with nothing holding it open — the park has outlived
    ///   the writer it was protecting. Un-park it, and the ordinary drain
    ///   uploads it like any other create.
    ///
    /// An open node is left alone whatever its age: it is still being written.
    pub(crate) fn sweep_parked_creates(&self) {
        let parked = match self.db.parked_create_ops() {
            Ok(parked) if !parked.is_empty() => parked,
            Ok(_) => return,
            Err(error) => {
                warn!(%error, "reading parked creates failed; skipping the park sweep");
                return;
            }
        };
        let now = now_millis();
        let (mut released, mut dropped) = (0usize, 0usize);
        for op in &parked {
            let Some(uid) = parse_node_uid(&op.uid) else {
                continue;
            };
            let name = op.name.as_deref().unwrap_or("?");
            let listed = match self.db.node_by_uid(&op.uid) {
                Ok(known) => known.is_some(),
                // Never infer "deleted" from a failed read: that would discard
                // the bytes over a transient database error.
                Err(error) => {
                    debug!(%uid, %error, "cannot tell whether a parked node still exists");
                    continue;
                }
            };
            match park_verdict(op.created_at, now, self.uid_is_open(&uid), listed) {
                ParkVerdict::Keep => continue,
                ParkVerdict::Drop => {
                    if let Err(error) = self.discard_queued_ops(&uid) {
                        warn!(%uid, name, ?error, "dropping a deleted transient's parked create failed");
                        continue;
                    }
                    dropped += 1;
                    debug!(%uid, name, "dropped a parked create whose file was deleted");
                    continue;
                }
                ParkVerdict::Release => {}
            }
            match self.db.set_create_hold(&op.uid, false) {
                Ok(true) => {
                    released += 1;
                    info!(%uid, name, parked_ms = now - op.created_at,
                          "un-parked a transient create that was never renamed; uploading it");
                }
                Ok(false) => {}
                Err(error) => warn!(%uid, name, %error, "un-parking an expired park failed"),
            }
        }
        if released > 0 || dropped > 0 {
            info!(released, dropped, "swept parked creates");
        }
        if released > 0 {
            self.wake_drain();
        }
    }
}
