//! The daemon as the drain's host ([`DrainHost`]).

use std::fs::File;
use std::future::Future;
use std::path::Path;
use std::time::Duration;

use pdfs_core::control::ActivityKind;
use pdfs_vfs::drain::{DrainHost, WriteAuthority};
use pdfs_vfs::open::Intervals;
use proton_drive_rs::proton_sdk::error::ProtonError;
use proton_drive_rs::proton_sdk::ids::NodeUid;
use proton_drive_rs::{Node, Thumbnail};

use crate::Core;

impl DrainHost for Core {
    fn block_on_bounded<T>(
        &self,
        call: impl Future<Output = Result<T, ProtonError>>,
    ) -> Result<T, ProtonError> {
        Core::block_on_bounded(self, call)
    }

    fn block_on_within<T>(
        &self,
        limit: Duration,
        call: impl Future<Output = Result<T, ProtonError>>,
    ) -> Result<T, ProtonError> {
        Core::block_on_within(self, limit, call)
    }

    fn is_online(&self) -> bool {
        Core::is_online(self)
    }

    fn lost_link(&self, error: &ProtonError, what: &str) -> bool {
        Core::lost_link(self, error, what)
    }

    fn sync_paused(&self) -> bool {
        Core::sync_paused(self)
    }

    fn log_activity(
        &self,
        kind: ActivityKind,
        target: impl Into<String>,
        detail: impl std::fmt::Display,
        ok: bool,
    ) {
        Core::log_activity(self, kind, target, detail, ok);
    }

    fn access_changed(&self, inos: &[u64]) {
        self.notify_access_changes(inos);
    }

    fn entry_gone(&self, parent: u64, name: &str) {
        let mut batch = crate::NotifyBatch::default();
        batch.inval_entry(parent, name.to_owned());
        for mount in self.states.live() {
            batch.flush(mount.notifier.get());
        }
    }

    fn thumbnails(&self, blob: &Path, name: &str) -> Vec<Thumbnail> {
        self.photos().upload_thumbnails(blob, name)
    }

    fn idle_recovery(&self, online: bool) {
        self.recovery().recover_fsynced_writes();
        // One a stop cut off that waited for Drive.
        if online {
            self.recovery().settle_replaces(false);
        }
    }

    fn rename_remote(&self, uid: &NodeUid, name: &str) -> Result<(), ProtonError> {
        Core::rename_remote(self, uid, name)
    }

    fn move_rename_remote(
        &self,
        uid: &NodeUid,
        parent: &NodeUid,
        target_name: Option<&str>,
    ) -> Result<(), ProtonError> {
        Core::move_rename_remote(self, uid, parent, target_name)
    }

    fn conflict_name(&self, name: &str, stamp: i64) -> String {
        pdfs_sync::naming::conflict_name(name, stamp)
    }

    fn read_back(&self, uid: &NodeUid) -> Result<Node, Box<dyn std::error::Error>> {
        Core::read_back(self, uid).map_err(|e| self.errno_error(e, "fetch node").into())
    }

    fn root_uid(&self) -> Option<NodeUid> {
        // `None` only for a `Core::fork_state` sibling that has not interned
        // its root yet, which is not where the drain runs.
        let root = self.root_ino();
        self.state().entries.get(&root).map(|e| e.uid.clone())
    }

    fn upload_limit(&self, len: u64) -> Duration {
        crate::link::upload_deadline(len, self.transfers.upload_cap())
    }

    fn fill_gaps(
        &self,
        uid: &NodeUid,
        file: &File,
        len: u64,
        base_mtime: i64,
        base_size: u64,
        written: &Intervals,
    ) -> Result<(), Box<dyn std::error::Error>> {
        Core::fill_gaps(self, uid, file, len, base_mtime, base_size, written)
            .map_err(|e| self.errno_error(e, "gap-fill from base failed").into())
    }

    fn conflict_copy_kept(&self) {
        self.events.publish(&[
            pdfs_core::control::Topic::Files,
            pdfs_core::control::Topic::Conflicts,
        ]);
    }

    fn is_stopping(&self) -> bool {
        self.shutdown.is_stopping()
    }

    fn write_authority(&self, uid: &NodeUid) -> WriteAuthority {
        self.uid_write_authority(uid)
    }

    fn fill_gaps_cached(
        &self,
        uid: &NodeUid,
        file: &File,
        len: u64,
        base_mtime: i64,
        base_size: u64,
        written: &mut Intervals,
    ) {
        Core::fill_gaps_cached(self, uid, file, len, base_mtime, base_size, written);
    }
}
