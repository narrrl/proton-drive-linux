//! Reading and writing this machine's `profile.json` in its device root, and
//! the restore that rebuilds a machine from one.
//!
//! The document itself is defined in [`pdfs_core::profile`]; this is the half
//! that talks to Drive. Saving is best-effort and never blocks a user action:
//! the profile is a convenience for a *future* machine, so failing to write it
//! must not fail the folder add that triggered it.

use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use pdfs_core::control::{ProfileBackupState, Response, RestorableFolder};
use pdfs_core::mounts::MountMode;
use pdfs_core::profile::{
    PROFILE_DIR_NAME, PROFILE_FILE_NAME, PROFILE_VERSION, Profile, ProfileFolder, ProfilePin,
    is_profile_file_name, profile_file_name, saved_folder, saved_ignore_patterns,
};
use pdfs_core::{CoreError, CoreResult};
use proton_drive_rs::proton_sdk::ids::NodeUid;
use tracing::{info, warn};

use super::devices::Devices;
use super::drive::DriveApi;
use super::sync;
use super::{Core, now_secs, parse_uid, this_hostname};
use pdfs_core::lifecycle::ServiceBoard;
use pdfs_core::shutdown::Shutdown;
use pdfs_store::db::Db;
use std::sync::Arc;

/// `sync_state` keys of the backup: since when a change waits to be saved, when
/// the last save got through, and why the last one did not.
const DUE_KEY: &str = "profile_due_since";
const SAVED_KEY: &str = "profile_saved_at";
const ERROR_KEY: &str = "profile_save_error";
/// The settings from `config.json` in the last save that got through, as
/// [`saved_settings`] writes them.
const SETTINGS_KEY: &str = "profile_saved_settings";

/// How long after each failure in a row a save is tried again. Past the last
/// one it waits for the link, the next change or the next start.
const RETRY_AFTER: [Duration; 3] = [
    Duration::from_secs(5),
    Duration::from_secs(30),
    Duration::from_secs(300),
];

/// Coalescing flags for background profile saves.
///
/// A single burst of user actions (adding three folders, pinning a tree) should
/// cost one upload, not one per action. `SAVING` admits one worker at a time and
/// `DIRTY` records that something changed while it was busy, so the worker takes
/// exactly one more lap afterwards.
///
/// Process-global rather than a [`Core`] field because on-demand mounts fork
/// their own `Core` (`Core::fork_state`) and all of them describe the same
/// machine — there is one profile per daemon, so there is one flag pair.
static SAVE_STATE: OnceLock<(AtomicBool, AtomicBool)> = OnceLock::new();

fn save_state() -> &'static (AtomicBool, AtomicBool) {
    SAVE_STATE.get_or_init(|| (AtomicBool::new(false), AtomicBool::new(false)))
}

/// The backup of this machine's arrangement on Drive: which folders sync where
/// and in which mode. It writes the profile and reads the ones other machines
/// wrote, to offer their folders for restore.
///
/// It needs nothing from the filesystem. [`Core::profile`] builds one on
/// demand. A clone shares everything, which is how a save moves onto a
/// background job.
#[derive(Clone)]
pub(crate) struct ProfileBackup {
    drive: Arc<dyn DriveApi>,
    rt: tokio::runtime::Handle,
    db: Arc<Db>,
    services: ServiceBoard,
    shutdown: Arc<Shutdown>,
    devices: Devices,
}

impl Core {
    /// The profile backup.
    pub(crate) fn profile(&self) -> ProfileBackup {
        ProfileBackup {
            drive: self.drive.clone(),
            rt: self.rt.clone(),
            db: self.db.clone(),
            services: self.services.clone(),
            shutdown: self.shutdown.clone(),
            devices: self.devices(),
        }
    }

    /// Attach remote device folders to local paths and let the sync engine fill
    /// them in.
    ///
    /// The download is not written here: a new sync-folder row starts with an
    /// empty baseline, and an empty baseline against an empty local directory
    /// and a populated remote already classifies as "download everything". The
    /// restore is therefore just bookkeeping plus a `Reconcile`, and it reuses
    /// the engine's conflict handling for the case where the local directory
    /// turns out not to be empty after all.
    pub(crate) fn restore_sync_folders(
        &self,
        items: &[pdfs_core::control::RestoreItem],
        device: Option<&str>,
    ) -> CoreResult<RestoreOutcome> {
        let _registration = super::devices::SYNC_ROOT_REGISTRATION.lock();
        if items.is_empty() {
            return Err(CoreError::invalid("nothing to restore"));
        }
        let own_backup = device.is_none();
        let device = self
            .devices()
            .restore_source(device)?
            .ok_or_else(|| CoreError::not_found("this computer has no backup to restore from"))?;
        let existing = self
            .db
            .sync_folder_list()
            .map_err(|e| CoreError::internal(format!("db: {e:?}")))?;

        // A caller must not smuggle a My files root into a device mapping,
        // where destructive device-only operations would otherwise be allowed.
        let device_root = super::parse_uid(&device.root_uid)
            .ok_or_else(|| CoreError::internal("invalid device root"))?;
        let children = self.devices().device_root_nodes(&device_root)?;
        // Before a folder is attached, so its first pass goes by them. Not
        // where folders are synced already: a pattern from elsewhere would
        // change what those sync.
        let patterns_problem = match own_backup && existing.is_empty() {
            true => self.profile().restore_ignore_patterns(&device_root).err(),
            false => None,
        };
        let reserved = crate::devices::sync_root_reserved();
        let mut roots: Vec<PathBuf> = existing
            .iter()
            .map(|f| PathBuf::from(&f.local_path))
            .collect();
        let mut restored = 0usize;
        let mut skipped: Vec<String> = Vec::new();
        for item in items {
            if !children.iter().any(|node| {
                node.uid.to_string() == item.remote_uid
                    && node.is_folder()
                    && !node.trashed
                    && node.name != PROFILE_DIR_NAME
            }) {
                skipped.push(format!(
                    "{}: not a folder under this device",
                    item.local_path
                ));
                continue;
            }
            // The path is proposed from the profile another machine wrote, and
            // may hold a folder name from Drive: checked like any new root.
            let local = match pdfs_core::syncroot::resolve(Path::new(&item.local_path)) {
                Ok(local) => local,
                Err(e) => {
                    skipped.push(format!("{}: {e}", item.local_path));
                    continue;
                }
            };
            if existing.iter().any(|f| f.remote_uid == item.remote_uid) {
                skipped.push(format!("{}: already synced", item.local_path));
                continue;
            }
            if let Some(problem) = pdfs_core::syncroot::problem(&local, &roots, &reserved) {
                skipped.push(format!("{}: {problem}", item.local_path));
                continue;
            }
            if let Err(e) = std::fs::create_dir_all(&local) {
                skipped.push(format!("{}: {e}", item.local_path));
                continue;
            }
            let mode = match restore_mode(&item.mode) {
                Some(mode) => mode,
                None => {
                    skipped.push(format!("{}: unknown mode {}", item.local_path, item.mode));
                    continue;
                }
            };
            let id = match self.db.sync_folder_add(
                &local.to_string_lossy(),
                &item.remote_uid,
                &device.share_id,
            ) {
                Ok(id) => id,
                Err(e) => {
                    // The folders restored before this one still need their
                    // watches.
                    let _ = self.sync.tx.send(sync::SyncMsg::Rewatch);
                    return Err(CoreError::internal(format!("db: {e:?}")));
                }
            };
            // `ondemand` is applied through the normal request path, which
            // mounts the FUSE session and handles the folder being busy — the
            // restore does not get its own copy of that logic.
            if mode == MountMode::OnDemand {
                let _ = self.request_sync_folder_mode(id, "ondemand");
            }
            let _ = self.sync.tx.send(sync::SyncMsg::Reconcile(id));
            roots.push(local);
            restored += 1;
        }
        let _ = self.sync.tx.send(sync::SyncMsg::Rewatch);

        // The reply is gone once the app has shown it; the log keeps why.
        for reason in &skipped {
            info!(reason, "restore skipped a folder");
        }
        info!(restored, skipped = skipped.len(), "restore complete");
        Ok(RestoreOutcome {
            restored,
            skipped,
            patterns_problem: patterns_problem.map(|e| e.message),
        })
    }
}

/// Note how a save went. `due` is when the change it took was made, and
/// `changed` whether another came while it ran. That one is still to be saved.
fn note_outcome(
    db: &Db,
    due: Option<i64>,
    changed: bool,
    outcome: &CoreResult<bool>,
) -> pdfs_core::Result<()> {
    match outcome {
        Ok(saved) => {
            match saved {
                true => db.set_state_i64(SAVED_KEY, now_secs())?,
                // No computer to save for: a time would claim a backup that
                // is not there.
                false => db.clear_state(SAVED_KEY)?,
            }
            db.clear_state(ERROR_KEY)?;
            if !changed && db.state_i64(DUE_KEY)? == due {
                db.clear_state(DUE_KEY)?;
            }
        }
        Err(e) => {
            db.set_state_str(ERROR_KEY, &e.message)?;
            // A change made just as the save before this one ended lost its
            // note to it. Without one, no later start makes this save.
            if db.state_i64(DUE_KEY)?.is_none() {
                db.set_state_i64(DUE_KEY, due.unwrap_or_else(now_secs))?;
            }
        }
    }
    Ok(())
}

impl ProfileBackup {
    /// Note that the arrangement this machine's profile describes has changed,
    /// and upload a fresh profile in the background.
    ///
    /// Fire-and-forget by design: callers are mutation paths (add/remove a sync
    /// folder, switch a mode, pin a node, save settings) whose success does not
    /// depend on the backup succeeding. The change is noted in the database
    /// until a save took it, so one that fails, offline say, is made when the
    /// link is back or the daemon starts ([`Self::resume_save`]). It used to
    /// wait for the next change (`docs/BUGS.md` B68).
    pub(crate) fn touch_profile(&self) {
        if let Err(error) = self.db.set_state_i64(DUE_KEY, now_secs()) {
            warn!(%error, "noting that the profile changed failed");
        }
        self.start_save();
    }

    /// Save the profile if an earlier save of it did not get through, or if a
    /// setting in it has changed since. The app and `pdfs` write settings to
    /// `config.json` themselves, also while no daemon runs, so nothing tells
    /// of the change (`docs/BUGS.md` B382).
    pub(crate) fn resume_save(&self) {
        match self.db.state_i64(DUE_KEY) {
            Ok(Some(_)) => self.start_save(),
            Ok(None) if self.settings_changed() => self.touch_profile(),
            Ok(None) => {}
            Err(error) => warn!(%error, "reading whether the profile is saved failed"),
        }
    }

    /// Whether the last save holds other settings than `config.json` now.
    fn settings_changed(&self) -> bool {
        if !matches!(self.db.device_get(), Ok(Some(_))) {
            return false;
        }
        let Ok(dirs) = pdfs_core::config::AppDirs::new() else {
            return false;
        };
        // The defaults that stand in for a damaged file are no change by the
        // user, and must not replace what the backup holds.
        let Ok(cfg) = dirs.readable_config() else {
            return false;
        };
        let now = saved_settings(&cfg.ignore_patterns, cfg.cache_budget, &cfg.mountpoint);
        match self.db.state_str(SETTINGS_KEY) {
            Ok(saved) => saved.as_deref() != Some(now.as_str()),
            Err(error) => {
                warn!(%error, "reading which settings are saved failed");
                false
            }
        }
    }

    /// Take over the ignore patterns of the computer this one continues, unless
    /// it has patterns of its own. Without them the files left out there were
    /// synced here (`docs/BUGS.md` B382).
    ///
    /// A failure does not stop the restore of the folders, but the user has to
    /// hear of it: files the other computer left out are synced here then.
    fn restore_ignore_patterns(&self, root_uid: &NodeUid) -> CoreResult<()> {
        let settings = |e: pdfs_core::Error| CoreError::internal(e.to_string());
        let dirs = pdfs_core::config::AppDirs::new().map_err(settings)?;
        if dirs
            .readable_config()
            .map_err(settings)?
            .ignore_patterns
            .is_some()
        {
            return Ok(());
        }
        let (profiles, unread) = self.load_profiles(root_uid)?;
        let machine_id = dirs.machine_id().ok();
        let hostname = this_hostname();
        if let Some(saved) = saved_ignore_patterns(&profiles, machine_id.as_deref(), &hostname) {
            dirs.change_ignore_patterns(|list| *list = saved.to_vec())
                .map_err(settings)?;
            info!(patterns = saved.len(), "ignore patterns restored");
        }
        // The one that could not be read may be that of the computer this one
        // continues.
        unread.map_or(Ok(()), Err)
    }

    /// The state of the backup, for `pdfs diagnose`.
    pub(crate) fn backup_state(&self) -> ProfileBackupState {
        let read = |key| self.db.state_i64(key).ok().flatten();
        ProfileBackupState {
            saved_at: read(SAVED_KEY),
            due_since: read(DUE_KEY),
            error: self.db.state_str(ERROR_KEY).ok().flatten(),
        }
    }

    fn start_save(&self) {
        let (saving, dirty) = save_state();
        dirty.store(true, Ordering::SeqCst);
        // Someone is already uploading; they will see DIRTY and take another lap.
        if saving.swap(true, Ordering::SeqCst) {
            return;
        }
        let this = self.clone();
        if let Err(error) = self.services.spawn_job("pdfs-profile-backup", move || {
            let (saving, dirty) = save_state();
            loop {
                let mut waits = RETRY_AFTER.iter();
                while dirty.swap(false, Ordering::SeqCst) {
                    if this.save_noted() {
                        waits = RETRY_AFTER.iter();
                        continue;
                    }
                    match waits.next() {
                        Some(&wait) if this.wait_to_retry(wait) => {
                            dirty.store(true, Ordering::SeqCst);
                        }
                        _ => break,
                    }
                }
                saving.store(false, Ordering::SeqCst);
                // A change between the last look at `dirty` and the line above
                // saw a save under way and left it to this one.
                if !dirty.load(Ordering::SeqCst) || saving.swap(true, Ordering::SeqCst) {
                    return;
                }
            }
        }) {
            tracing::warn!(%error, "could not start pdfs-profile-backup");
            saving.store(false, Ordering::SeqCst);
        }
    }

    /// Wait out `wait` before a save that failed is tried again, or until the
    /// profile changes or the link is back. Whether to go on: not at a stop.
    fn wait_to_retry(&self, wait: Duration) -> bool {
        let until = Instant::now() + wait;
        while Instant::now() < until && !save_state().1.load(Ordering::SeqCst) {
            if !self.shutdown.sleep(Duration::from_millis(500)) {
                return false;
            }
        }
        true
    }

    /// One save, with its outcome noted in the database. Whether it worked.
    fn save_noted(&self) -> bool {
        let due = self.db.state_i64(DUE_KEY).ok().flatten();
        let outcome = self.save_profile();
        if let Err(e) = &outcome {
            warn!(error = %e.message, "profile backup failed; it is tried again");
        }
        let changed = save_state().1.load(Ordering::SeqCst);
        if let Err(error) = note_outcome(&self.db, due, changed, &outcome) {
            warn!(%error, "noting the profile backup's outcome failed");
            return false;
        }
        outcome.is_ok()
    }

    /// Serialize this machine's arrangement and upload it to its own
    /// `profile-<machine id>.json` inside the device's `.proton-drive-linux`
    /// folder, replacing any existing one.
    ///
    /// Each machine writes its own file because several computers may sync
    /// into one device. They used to share `profile.json`, and each save
    /// replaced the other computers' folders with its own (B252). That file is
    /// left as it is, so a client before 3.5.0 still finds it.
    ///
    /// Does nothing when no device is registered: a machine that has never
    /// synced a folder has nothing to describe, and registering a device just to
    /// hold an empty profile would put a stray computer in the user's Drive.
    /// Returns whether there was one, and so whether anything was saved.
    pub(crate) fn save_profile(&self) -> CoreResult<bool> {
        let Some(device) = self
            .db
            .device_get()
            .map_err(|e| CoreError::internal(format!("db: {e:?}")))?
        else {
            return Ok(false);
        };
        let root_uid = parse_uid(&device.root_uid).ok_or_else(|| {
            CoreError::internal(format!("bad device root uid: {}", device.root_uid))
        })?;

        let machine_id = pdfs_core::config::AppDirs::new()
            .and_then(|dirs| dirs.machine_id())
            .map_err(|e| CoreError::internal(format!("machine id: {e}")))?;
        let file_name = profile_file_name(&machine_id);
        let profile = self.build_profile(&device.uid, &machine_id)?;
        let bytes = profile.to_bytes().map_err(CoreError::internal)?;
        let len = bytes.len() as i64;

        // The device root itself rejects file creation (B78), so the profile
        // lives one level down, in a folder created on first save.
        let (dir_uid, created) = self.ensure_profile_dir(&root_uid)?;

        // Replace the existing document rather than adding a second file of the
        // same name: the profile is a single mutable record, and a folder with
        // `profile.json` and `profile (1).json` in it teaches the restore
        // nothing about which to trust.
        // A folder made just now is empty, and Drive may not list it yet: the
        // first save of a new computer failed on that.
        let existing = if created {
            None
        } else {
            self.find_device_child_file(&dir_uid, &file_name)?
        };
        match existing {
            Some(uid) => self
                .rt
                .block_on(self.drive.upload_new_revision_from(
                    &uid,
                    Cursor::new(bytes),
                    len,
                    Vec::new(),
                    Some(now_secs()),
                ))
                .map(|_| ())
                .map_err(|e| CoreError::from_api(&e, "upload profile revision"))?,
            None => {
                self.rt
                    .block_on(self.drive.upload_file_replacing_draft_from(
                        &dir_uid,
                        &file_name,
                        "application/json",
                        Cursor::new(bytes),
                        len,
                        Vec::new(),
                        Some(now_secs()),
                        false,
                    ))
                    .map_err(|e| CoreError::from_api(&e, "upload profile"))?;
            }
        }
        let settings = saved_settings(
            &profile.ignore_patterns,
            profile.cache_budget,
            &profile.mountpoint,
        );
        self.db
            .set_state_str(SETTINGS_KEY, &settings)
            .map_err(|e| CoreError::internal(format!("db: {e:?}")))?;
        info!(folders = profile.folders.len(), "profile backed up");
        Ok(true)
    }

    /// Snapshot the local arrangement into a [`Profile`].
    pub(crate) fn build_profile(&self, device_uid: &str, machine_id: &str) -> CoreResult<Profile> {
        let folders = profile_folders(
            self.db
                .sync_folder_list()
                .map_err(|e| CoreError::internal(format!("db: {e:?}")))?,
        );
        let pins = self
            .db
            .pin_list()
            .map_err(|e| CoreError::internal(format!("db: {e:?}")))?
            .into_iter()
            .map(|row| ProfilePin {
                uid: row.uid,
                path: row.path,
                recursive: row.recursive,
            })
            .collect();
        // Not the defaults for a damaged file: they would replace the settings
        // the backup holds.
        let cfg = pdfs_core::config::AppDirs::new()
            .and_then(|dirs| dirs.readable_config())
            .map_err(|e| CoreError::internal(e.to_string()))?;
        Ok(Profile {
            version: PROFILE_VERSION,
            device_uid: device_uid.to_string(),
            hostname: this_hostname(),
            machine_id: Some(machine_id.to_string()),
            saved_at: now_secs(),
            folders,
            pins,
            ignore_patterns: cfg.ignore_patterns,
            cache_budget: cfg.cache_budget,
            mountpoint: cfg.mountpoint,
        })
    }

    /// An untrashed *file* named `name` directly under `parent_uid`.
    ///
    /// The sibling of `find_device_child_folder`; kept separate because a folder
    /// named `profile.json` must not be mistaken for the profile.
    pub(crate) fn find_device_child_file(
        &self,
        parent_uid: &NodeUid,
        name: &str,
    ) -> CoreResult<Option<NodeUid>> {
        let uids = self
            .rt
            .block_on(self.drive.enumerate_folder_children_node_uids(parent_uid))
            .map_err(|e| CoreError::from_api(&e, "list device root"))?;
        if uids.is_empty() {
            return Ok(None);
        }
        let nodes = self
            .rt
            .block_on(self.drive.enumerate_nodes(&uids))
            .map_err(|e| CoreError::from_api(&e, "resolve device root children"))?;
        Ok(nodes
            .into_iter()
            .find(|n| !n.is_folder() && !n.trashed && n.name == name)
            .map(|n| n.uid))
    }

    /// The untrashed files directly under `parent_uid` whose name passes
    /// `keep`.
    pub(crate) fn device_child_files(
        &self,
        parent_uid: &NodeUid,
        keep: impl Fn(&str) -> bool,
    ) -> CoreResult<Vec<NodeUid>> {
        let uids = self
            .rt
            .block_on(self.drive.enumerate_folder_children_node_uids(parent_uid))
            .map_err(|e| CoreError::from_api(&e, "list device root"))?;
        if uids.is_empty() {
            return Ok(Vec::new());
        }
        let nodes = self
            .rt
            .block_on(self.drive.enumerate_nodes(&uids))
            .map_err(|e| CoreError::from_api(&e, "resolve device root children"))?;
        Ok(nodes
            .into_iter()
            .filter(|n| !n.is_folder() && !n.trashed && keep(&n.name))
            .map(|n| n.uid)
            .collect())
    }

    /// The device's `.proton-drive-linux` folder, creating it if this is the
    /// first save on this device. Also whether it was made now.
    ///
    /// Reused by stable identity rather than recreated: a second folder of the
    /// same name would split the profile across two documents, and the restore
    /// would have no way to tell which is current.
    pub(crate) fn ensure_profile_dir(&self, root_uid: &NodeUid) -> CoreResult<(NodeUid, bool)> {
        if let Some(uid) = self
            .devices
            .find_device_child_folder(root_uid, PROFILE_DIR_NAME)?
        {
            return Ok((uid, false));
        }
        let uid = self
            .rt
            .block_on(
                self.drive
                    .create_folder(root_uid, PROFILE_DIR_NAME, Some(now_secs())),
            )
            .map_err(|e| CoreError::from_api(&e, "create profile folder"))?;
        info!(name = PROFILE_DIR_NAME, "created device profile folder");
        Ok((uid, true))
    }

    /// Download and parse the profiles of every computer that syncs this
    /// device.
    ///
    /// Reads every profile in `.proton-drive-linux/`: one per machine, and the
    /// shared `profile.json` of clients before 3.5.0. Falls back to the device
    /// root, where clients before the B78 fix wrote it. The fallback is
    /// read-only: the next save writes to the folder, and the legacy document
    /// is left alone rather than trashed, so an older client on another
    /// machine keeps working. A profile that cannot be read is left out and
    /// logged; the others still count.
    pub(crate) fn load_profiles(
        &self,
        root_uid: &NodeUid,
    ) -> CoreResult<(Vec<Profile>, Option<CoreError>)> {
        let mut uids = match self
            .devices
            .find_device_child_folder(root_uid, PROFILE_DIR_NAME)?
        {
            Some(dir_uid) => self.device_child_files(&dir_uid, is_profile_file_name)?,
            None => Vec::new(),
        };
        if uids.is_empty() {
            uids = self.device_child_files(root_uid, |name| name == PROFILE_FILE_NAME)?;
            if !uids.is_empty() {
                info!("reading legacy profile from the device root");
            }
        }
        let mut profiles = Vec::new();
        let mut unread = None;
        for uid in uids {
            let mut buf: Vec<u8> = Vec::new();
            let parsed = self
                .rt
                .block_on(self.drive.download_file_to(&uid, &mut buf))
                .map_err(|e| CoreError::from_api(&e, "download profile"))
                .and_then(|()| Profile::parse(&buf).map_err(CoreError::invalid));
            match parsed {
                Ok(profile) => profiles.push(profile),
                Err(e) => {
                    warn!(%uid, error = %e.message, "could not read a profile; leaving it out");
                    unread = Some(e);
                }
            }
        }
        Ok((profiles, unread))
    }

    // ---- restore ----------------------------------------

    /// The folders under a device that could be synced here, each carrying a
    /// proposed local path. `device` names another registered device by uid;
    /// `None` is this machine's own.
    ///
    /// The proposal comes from the profile when one exists and its path is
    /// usable on this machine, and from `~/<name>` otherwise — a restored
    /// `/home/other-user/Documents` would be wrong on a machine where that user
    /// does not exist, and silently creating it would be worse.
    pub(crate) fn list_restorable_folders(
        &self,
        device: Option<&str>,
    ) -> CoreResult<Vec<RestorableFolder>> {
        let Some(device) = self.devices.restore_source(device)? else {
            return Ok(Vec::new());
        };
        let root_uid = parse_uid(&device.root_uid).ok_or_else(|| {
            CoreError::internal(format!("bad device root uid: {}", device.root_uid))
        })?;

        let profiles = match self.load_profiles(&root_uid) {
            Ok((profiles, _)) => profiles,
            // A missing or unreadable profile is not fatal: the remote tree
            // alone is enough to offer a restore, just with plainer defaults.
            Err(e) => {
                warn!(error = %e.message, "could not read profiles; proposing defaults");
                Vec::new()
            }
        };
        let hostname = this_hostname();
        // Without an id, profiles are told apart by hostname alone.
        let machine_id = pdfs_core::config::AppDirs::new()
            .and_then(|dirs| dirs.machine_id())
            .map_err(|e| warn!(error = %e, "no machine id; matching profiles by hostname"))
            .ok();

        let uids = self
            .rt
            .block_on(self.drive.enumerate_folder_children_node_uids(&root_uid))
            .map_err(|e| CoreError::from_api(&e, "list device root"))?;
        let nodes = if uids.is_empty() {
            Vec::new()
        } else {
            self.rt
                .block_on(self.drive.enumerate_nodes(&uids))
                .map_err(|e| CoreError::from_api(&e, "resolve device root children"))?
        };

        // Folders already synced here are not restorable — they are already
        // restored — but they are still listed, flagged, so the picker can show
        // the whole device rather than a confusing subset.
        let existing: Vec<String> = self
            .db
            .sync_folder_list()
            .map_err(|e| CoreError::internal(format!("db: {e:?}")))?
            .into_iter()
            .map(|f| f.remote_uid)
            .collect();

        Ok(nodes
            .into_iter()
            // `.proton-drive-linux` holds the profile itself, not user data:
            // offering it as a restorable folder would sync the bookkeeping
            // back onto the machine it describes.
            .filter(|n| n.is_folder() && !n.trashed && n.name != PROFILE_DIR_NAME)
            // The name becomes a folder under the home folder: one with a `/`
            // or a `..` in it would put the restore somewhere else.
            .filter(|n| crate::remote_name_is_safe(&n.name))
            .map(|n| {
                let uid = n.uid.to_string();
                let saved = saved_folder(&profiles, &uid, machine_id.as_deref(), &hostname);
                let proposed = saved
                    .map(|f| PathBuf::from(&f.local_path))
                    .filter(|p| path_is_usable_here(p))
                    .unwrap_or_else(|| default_local_path(&n.name));
                RestorableFolder {
                    already_synced: existing.iter().any(|e| e == &uid),
                    remote_uid: uid,
                    name: n.name,
                    local_path: proposed.to_string_lossy().to_string(),
                    mode: saved
                        .map(|f| f.mode.to_string())
                        .unwrap_or_else(|| "mirror".into()),
                }
            })
            .collect())
    }
}

/// The settings of `config.json` that a [`Profile`] holds, as one text to
/// compare.
fn saved_settings(
    ignore_patterns: &Option<Vec<String>>,
    cache_budget: Option<u64>,
    mountpoint: &Option<String>,
) -> String {
    serde_json::json!([ignore_patterns, cache_budget, mountpoint]).to_string()
}

/// Only device backups belong in the device's cross-machine profile.
fn profile_folders(folders: Vec<pdfs_store::db::StoredSyncFolder>) -> Vec<ProfileFolder> {
    folders
        .into_iter()
        .filter(|f| f.kind == "device")
        .map(|f| ProfileFolder {
            remote_uid: f.remote_uid,
            local_path: f.local_path,
            mode: MountMode::from(f.pending_mode.unwrap_or(f.mode).as_str()),
        })
        .collect()
}

/// What a restore did: how many folders it attached, and why it left out the
/// others.
pub(crate) struct RestoreOutcome {
    pub(crate) restored: usize,
    pub(crate) skipped: Vec<String>,
    /// Why the ignore patterns of the backup could not be taken over, if so.
    pub(crate) patterns_problem: Option<String>,
}

impl RestoreOutcome {
    /// The activity entry's headline.
    pub(crate) fn summary(&self) -> String {
        match (self.restored, self.skipped.len()) {
            (n, 0) => format!("restored {n} folder(s)"),
            (0, k) => format!("restored no folders; skipped {k}"),
            (n, k) => format!("restored {n} folder(s); skipped {k}"),
        }
    }

    /// Whether the restore did all it was asked. A skipped folder is a
    /// failure the user has to see: a restore that skipped every folder used
    /// to be logged as a success, so nothing anywhere said that nothing would
    /// download (`docs/BUGS.md` B269).
    pub(crate) fn complete(&self) -> bool {
        self.skipped.is_empty() && self.patterns_problem.is_none()
    }

    /// What went wrong, in one line. Empty after a complete restore.
    pub(crate) fn problems(&self) -> String {
        let patterns = self.patterns_problem.iter().map(|why| {
            format!("the ignore patterns could not be restored, check them in Preferences: {why}")
        });
        let all: Vec<String> = self.skipped.iter().cloned().chain(patterns).collect();
        all.join("; ")
    }

    /// The answer to the request: an error that says which folders were left
    /// out and why, if any were.
    pub(crate) fn into_reply(self) -> Response {
        if self.complete() {
            return Response::Ok {
                message: self.summary(),
            };
        }
        Response::error(CoreError::invalid(format!(
            "{}: {}",
            self.summary(),
            self.problems()
        )))
    }
}

/// Accept only modes this build can safely restore. `MountMode` itself is
/// tolerant so a future value does not reject the whole profile; the folder
/// carrying that value is skipped here with the message assembled above.
fn restore_mode(value: &str) -> Option<MountMode> {
    match MountMode::from(value) {
        MountMode::Mirror => Some(MountMode::Mirror),
        MountMode::OnDemand => Some(MountMode::OnDemand),
        MountMode::Unknown => None,
    }
}

/// Whether a path recorded on another machine can be reused verbatim here.
///
/// Requires the *parent* to exist: `~/Documents` on a machine with the same
/// username is a fine proposal even though the directory itself is gone (the
/// restore creates it), but `/home/someone-else/Documents` is not.
fn path_is_usable_here(path: &Path) -> bool {
    path.is_absolute() && path.parent().is_some_and(|p| p.is_dir())
}

/// `~/<name>`, or `/<name>` if the home directory cannot be determined.
fn default_local_path(name: &str) -> PathBuf {
    match pdfs_core::config::AppDirs::new()
        .ok()
        .and_then(|d| d.home_dir())
    {
        Some(home) => home.join(name),
        None => PathBuf::from("/").join(name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `pdfs diagnose` says of the backup, and whether the next start
    /// makes it, both come from these notes (B68).
    #[test]
    fn the_outcome_of_a_save_is_noted() {
        let dir = crate::sim::daemon::scratch("profile-save-outcome");
        let db = Db::open(&dir.join("cache.db")).unwrap();
        let at = |key| db.state_i64(key).unwrap();
        let failed: CoreResult<bool> = Err(CoreError::internal("no route to host"));

        db.set_state_i64(DUE_KEY, 5).unwrap();
        note_outcome(&db, Some(5), false, &Ok(true)).unwrap();
        assert!(at(SAVED_KEY).is_some() && at(DUE_KEY).is_none());

        // Another change came while the save ran.
        db.set_state_i64(DUE_KEY, 5).unwrap();
        note_outcome(&db, Some(5), true, &Ok(true)).unwrap();
        assert_eq!(at(DUE_KEY), Some(5));
        note_outcome(&db, Some(4), false, &Ok(true)).unwrap();
        assert_eq!(at(DUE_KEY), Some(5));

        // The save before took the note of the change this one failed to save.
        db.clear_state(DUE_KEY).unwrap();
        note_outcome(&db, None, false, &failed).unwrap();
        assert!(at(DUE_KEY).is_some());
        assert!(db.state_str(ERROR_KEY).unwrap().is_some());

        // Without a computer on Drive there is no backup to give a time for.
        let due = at(DUE_KEY);
        note_outcome(&db, due, false, &Ok(false)).unwrap();
        assert!(at(SAVED_KEY).is_none() && at(DUE_KEY).is_none());
        assert!(db.state_str(ERROR_KEY).unwrap().is_none());
        drop(db);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn attached_my_files_folders_are_not_in_the_device_profile() {
        let dir = crate::sim::daemon::scratch("profile-folder-kinds");
        let db = pdfs_store::db::Db::open(&dir.join("cache.db")).unwrap();
        db.sync_folder_add("/backup", "vol~backup", "device-share")
            .unwrap();
        db.sync_folder_attach("/work", "vol~work", "my-files-share")
            .unwrap();
        let folders = profile_folders(db.sync_folder_list().unwrap());
        assert_eq!(folders.len(), 1);
        assert_eq!(folders[0].remote_uid, "vol~backup");
        drop(db);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn foreign_home_is_not_reused() {
        assert!(!path_is_usable_here(Path::new(
            "/home/definitely-not-a-user-here/Documents"
        )));
        assert!(!path_is_usable_here(Path::new("relative/path")));
    }

    /// The folders are back, but without the patterns they sync more than they
    /// did on the old computer (B382).
    #[test]
    fn a_restore_without_the_ignore_patterns_says_so() {
        let mut outcome = RestoreOutcome {
            restored: 2,
            skipped: Vec::new(),
            patterns_problem: None,
        };
        assert!(outcome.complete() && outcome.problems().is_empty());
        outcome.patterns_problem = Some("no route to host".into());
        assert!(!outcome.complete());
        let Response::Error { message, .. } = outcome.into_reply() else {
            panic!("reported as complete");
        };
        assert!(message.starts_with("restored 2 folder(s): the ignore patterns"));
        assert!(message.ends_with("no route to host"));
    }

    #[test]
    fn unknown_profile_mode_is_skipped_without_rejecting_known_modes() {
        assert_eq!(restore_mode("mirror"), Some(MountMode::Mirror));
        assert_eq!(restore_mode("ondemand"), Some(MountMode::OnDemand));
        assert_eq!(restore_mode("streaming"), None);
        assert_eq!(restore_mode("unknown"), None);
    }

    /// The device root refuses file creation (B78), so every upload in
    /// `save_profile` must be addressed to the profile folder. Checked against
    /// the source because both branches are pure network calls.
    #[test]
    fn the_profile_is_never_uploaded_to_the_device_root() {
        let source = include_str!("profile.rs");
        let save = function_source(source, "fn save_profile(");
        assert!(
            save.contains("ensure_profile_dir(&root_uid)"),
            "save_profile resolves the profile folder"
        );
        for upload in [
            "upload_new_revision_from",
            "upload_file_replacing_draft_from",
        ] {
            let call = save.find(upload).expect("upload call exists");
            let args = &save[call..];
            let root = args.find("&root_uid").unwrap_or(usize::MAX);
            let dir = args.find("&dir_uid").unwrap_or(usize::MAX);
            assert!(dir < root, "{upload} must target the profile folder");
        }
    }

    /// A read has to keep finding profiles written before the fix, which sat in
    /// the device root.
    #[test]
    fn loading_falls_back_to_a_legacy_device_root_profile() {
        let source = include_str!("profile.rs");
        let load = function_source(source, "fn load_profiles(");
        assert!(load.contains("PROFILE_DIR_NAME"), "prefers the folder");
        assert!(
            load.find("PROFILE_DIR_NAME").unwrap()
                < load.find("legacy profile").expect("legacy fallback exists"),
            "the folder is consulted before the device root"
        );
    }

    /// Several computers may share a device, so each saves to a file named
    /// after its own machine id and never to the shared `profile.json`
    /// (B252).
    #[test]
    fn each_machine_saves_its_own_profile() {
        let save = function_source(include_str!("profile.rs"), "fn save_profile(");
        assert!(save.contains("profile_file_name(&machine_id)"));
        assert!(!save.contains("PROFILE_FILE_NAME"));
    }

    /// The profile folder is the client's own bookkeeping: neither the restore
    /// picker nor `add_sync_folder` may treat it as a user folder.
    #[test]
    fn the_profile_folder_is_not_offered_as_user_data() {
        let restorable = function_source(include_str!("profile.rs"), "fn list_restorable_folders(");
        assert!(
            restorable.contains("n.name != PROFILE_DIR_NAME"),
            "restorable folders exclude the profile folder"
        );
        let add = function_source(include_str!("devices.rs"), "fn add_sync_folder(");
        assert_before(add, "PROFILE_DIR_NAME", "ensure_device()");
    }

    /// Restoring another computer's folders reads that device, but must not
    /// rewrite the cached device row: this machine would then back up as the
    /// other computer.
    #[test]
    fn restoring_from_another_device_keeps_this_machines_identity() {
        let source = function_source(include_str!("devices.rs"), "fn restore_source(");
        assert!(source.contains("identify()"), "None is this machine");
        assert!(
            !source.contains("device_set"),
            "the cached row is untouched"
        );
    }

    fn function_source<'a>(source: &'a str, signature: &str) -> &'a str {
        let start = source.find(signature).expect("function signature exists");
        let body = &source[start..];
        let open = body.find('{').expect("function body starts");
        let mut depth = 0usize;
        for (offset, byte) in body.as_bytes()[open..].iter().enumerate() {
            match byte {
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        return &body[..open + offset + 1];
                    }
                }
                _ => {}
            }
        }
        panic!("function body closes")
    }

    fn assert_before(source: &str, first: &str, second: &str) {
        let first_at = source.find(first).expect("first operation exists");
        let second_at = source.find(second).expect("second operation exists");
        assert!(first_at < second_at, "{first} must precede {second}");
    }

    /// A path whose parent exists but which does not itself is exactly the
    /// restore case — the directory is about to be created.
    #[test]
    fn missing_leaf_under_existing_parent_is_reused() {
        let dir = std::env::temp_dir().join("pdfs-restore-probe");
        std::fs::create_dir_all(&dir).unwrap();
        assert!(path_is_usable_here(&dir.join("Documents")));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
