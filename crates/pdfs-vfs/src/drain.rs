//! The drain's port: what sending queued changes to Drive needs from the
//! daemon it runs in.
//!
//! The drain itself (the workers that take `pending_op` rows and make the
//! creates, uploads, renames and trashes they record) still lives in
//! `pdfs-fuse`, and moves here one op at a time. Everything it needs that is
//! not the store, the cache, Drive or the tree goes through [`DrainHost`], so
//! a Cloud Files host can run the same drain with its own link state, its own
//! views and no kernel. See `docs/WINDOWS.md`, gap 6.

use std::future::Future;
use std::path::Path;
use std::time::Duration;

use pdfs_core::control::ActivityKind;
use proton_drive_rs::Thumbnail;
use proton_drive_rs::proton_sdk::error::ProtonError;

/// What the drain needs from the daemon it runs in.
pub trait DrainHost {
    /// Run a remote call the drain waits on, giving up after the host's
    /// interactive limit.
    fn block_on_bounded<T>(
        &self,
        call: impl Future<Output = Result<T, ProtonError>>,
    ) -> Result<T, ProtonError>;

    /// Run a remote call, giving up after `limit`: an upload, whose budget
    /// grows with its size.
    fn block_on_within<T>(
        &self,
        limit: Duration,
        call: impl Future<Output = Result<T, ProtonError>>,
    ) -> Result<T, ProtonError>;

    /// Whether Drive can be reached now.
    fn is_online(&self) -> bool;

    /// Report a failed remote call. Returns whether it failed for want of a
    /// link (or a session), in which case the host is offline now and the op
    /// waits for it to come back.
    fn lost_link(&self, error: &ProtonError, what: &str) -> bool;

    /// Whether the user paused sending: queued ops wait, nothing is lost.
    fn sync_paused(&self) -> bool;

    /// Record what landed, or failed, for the activity the user sees.
    fn log_activity(
        &self,
        kind: ActivityKind,
        target: impl Into<String>,
        detail: impl std::fmt::Display,
        ok: bool,
    );

    /// The drain changed the access of these tree inodes: tell every view
    /// showing them.
    fn access_changed(&self, inos: &[u64]);

    /// The drain took `name` out of the folder `parent` in the tree: tell
    /// every view showing it.
    fn entry_gone(&self, parent: u64, name: &str);

    /// The thumbnails to upload with the file staged at `blob`, named `name`:
    /// none for a file that is no image or video.
    fn thumbnails(&self, blob: &Path, name: &str) -> Vec<Thumbnail>;

    /// The queue is idle: settle what an unclean stop left behind. `online`
    /// says whether work that needs Drive can be done now.
    fn idle_recovery(&self, online: bool);
}
