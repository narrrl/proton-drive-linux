//! Repairing photos whose capture time is when they were *imported* rather than
//! when they were taken.
//!
//! A Google Photos Takeout whose metadata sidecars did not match — a localized
//! `.supplemental-metadata` spelling, say — imports with no capture time at all,
//! and the SDK then seals "now" into every revision. A decade of photos lands on
//! one day.
//!
//! Proton has no API for editing a sealed capture time, so the repair is a
//! rewrite: download the photo, upload it again with the capture time its file
//! name implies and everything else Drive has on it, put the new copy back into
//! the albums and favorites the old one was in, then **trash** (not delete) the
//! original. Trash rather than delete so a bad run is recoverable from Proton's
//! own trash for 30 days. The video of a live photo and the other shots of a
//! burst go with their main photo.
//!
//! A photo is a candidate only when its name carries a date that disagrees with
//! its stored capture time by more than [`DRIFT`]. That is deliberately narrow:
//! a photo whose name says nothing about its date is left alone, because there
//! is nothing better to set it to.

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use pdfs_core::batch::{self, Outcome};
use pdfs_core::control::{RedateSummary, TransferDirection};
use pdfs_core::takeout::{capture_time_from_name, media_type_of};
use pdfs_core::{CoreError, CoreResult};
use proton_drive_rs::proton_sdk::ProtonError;
use proton_drive_rs::proton_sdk::ids::NodeUid;
use proton_drive_rs::{PhotoProperties, PhotoTag, PhotoTagsUpdate, PhotoUploadMetadata};
use tracing::{info, warn};

use super::Photos;
use crate::parse_uid as parse_node_uid;
use crate::transfers::CountingReader;

/// How far a stored capture time may sit from the one the file name implies
/// before the photo counts as mis-dated. A day, because a name usually carries
/// only the date and the stored time carries a clock — and because a timezone
/// can legitimately move a photo by hours.
const DRIFT: i64 = 86_400;

/// How many examples a report carries.
const SAMPLES: usize = 10;

/// The one re-date this daemon may be running, and how the last one ended.
/// Process-global for the same reasons as the Takeout import's state: one run
/// per daemon however many `Core` clones exist, and a front-end asking after it
/// finished must still find the report.
static REDATE: std::sync::LazyLock<parking_lot::Mutex<RedateState>> =
    std::sync::LazyLock::new(|| parking_lot::Mutex::new(RedateState::default()));

#[derive(Default)]
struct RedateState {
    running: bool,
    cancel: Option<Arc<AtomicBool>>,
    last: Option<RedateSummary>,
}

/// Whether a re-date is running, and the last one's report.
pub(crate) fn redate_status() -> (bool, Option<RedateSummary>) {
    let state = REDATE.lock();
    (state.running, state.last.clone())
}

/// Ask the running re-date to stop. False when none is running.
pub(crate) fn cancel_redate() -> bool {
    match &REDATE.lock().cancel {
        Some(flag) => {
            flag.store(true, Ordering::Relaxed);
            true
        }
        None => false,
    }
}

/// One photo to repair.
struct Candidate {
    uid: NodeUid,
    name: String,
    /// The capture time it carries now.
    stored: i64,
    /// The capture time its name implies.
    wanted: i64,
}

/// A photo as Drive has it now.
struct Original {
    uid: NodeUid,
    name: String,
    photo: PhotoProperties,
}

/// What [`rewrite`] put on Drive.
struct Rewritten {
    /// The originals it trashed, the photo itself and those related to it.
    replaced: Vec<NodeUid>,
    bytes: u64,
    album_links: usize,
}

/// The calls [`rewrite`] makes, so their order can be tested without Drive.
trait Rewriter {
    /// `None` when the photo is gone or in the trash.
    fn original(&self, uid: &NodeUid) -> CoreResult<Option<Original>>;
    /// Upload the bytes of `original` as a new photo. Answers its uid and size.
    fn upload(
        &self,
        original: &Original,
        metadata: PhotoUploadMetadata,
    ) -> CoreResult<(NodeUid, u64)>;
    fn favorite(&self, uid: &NodeUid) -> CoreResult<()>;
    fn add_to_album(&self, album: &NodeUid, uid: &NodeUid) -> CoreResult<()>;
    fn trash(&self, uids: &[NodeUid]) -> CoreResult<()>;
}

/// The metadata of a new copy of `photo`: what the original has, with the
/// capture time `wanted`.
fn metadata_of(
    photo: &PhotoProperties,
    wanted: i64,
    main_photo_uid: Option<NodeUid>,
) -> PhotoUploadMetadata {
    PhotoUploadMetadata {
        capture_time: Some(wanted),
        last_modification_time: pdfs_core::timestamp::modification_time(wanted),
        main_photo_uid,
        // An upload does not take the favorite tag; it has a call of its own.
        tags: photo
            .tags
            .iter()
            .copied()
            .filter(|tag| *tag != PhotoTag::Favorite)
            .collect(),
        location: photo.location,
        media: photo.media,
        ..Default::default()
    }
}

/// Put a copy of the photo `uid` on Drive with the capture time `wanted`, and
/// trash the original. `None` when it is no longer there.
///
/// Order is load-bearing: upload first, file the new copy, and only then trash
/// the original. When a step before that fails, the new copy goes to the trash
/// instead, so the library is as it was and a second run starts over.
fn rewrite(drive: &impl Rewriter, uid: &NodeUid, wanted: i64) -> CoreResult<Option<Rewritten>> {
    let Some(main) = drive.original(uid)? else {
        return Ok(None);
    };
    let mut made = Vec::new();
    match copy(drive, &main, wanted, &mut made) {
        Ok(rewritten) => {
            drive.trash(&rewritten.replaced)?;
            Ok(Some(rewritten))
        }
        Err(e) => {
            if !made.is_empty()
                && let Err(error) = drive.trash(&made)
            {
                warn!(name = main.name, %error, "cannot take an unfinished copy back");
            }
            Err(e)
        }
    }
}

/// Upload `main` and the photos related to it, and file the copy as the
/// original was. Every copy that is on Drive is in `made`, also on a failure.
fn copy(
    drive: &impl Rewriter,
    main: &Original,
    wanted: i64,
    made: &mut Vec<NodeUid>,
) -> CoreResult<Rewritten> {
    // The video of a live photo can be the one with a date in its name. It stays
    // with its main photo.
    let metadata = metadata_of(&main.photo, wanted, main.photo.main_photo_uid.clone());
    let (new_uid, mut bytes) = drive.upload(main, metadata)?;
    made.push(new_uid.clone());
    let mut replaced = vec![main.uid.clone()];
    for uid in &main.photo.related_photo_uids {
        let Some(related) = drive.original(uid)? else {
            continue;
        };
        let metadata = metadata_of(&related.photo, wanted, Some(new_uid.clone()));
        let (copy, size) = drive.upload(&related, metadata)?;
        made.push(copy);
        bytes += size;
        replaced.push(related.uid);
    }
    if main.photo.tags.contains(&PhotoTag::Favorite) {
        drive.favorite(&new_uid)?;
    }
    for album in &main.photo.album_uids {
        drive.add_to_album(album, &new_uid)?;
    }
    Ok(Rewritten {
        replaced,
        bytes,
        album_links: main.photo.album_uids.len(),
    })
}

impl Photos {
    /// Re-date mis-dated photos. Blocking; run on its own thread.
    ///
    /// `cancel` stops the run at the next photo boundary. A photo is only ever
    /// trashed after its replacement has uploaded, so a cancel — or a crash —
    /// can leave a duplicate, never a hole.
    pub(crate) fn redate_photos(
        &self,
        dry_run: bool,
        limit: Option<usize>,
        range: Option<(i64, i64)>,
        cancel: Arc<AtomicBool>,
    ) -> CoreResult<RedateSummary> {
        let job = self.transfers.begin_job("Fixing photo dates");
        job.detail("looking for mis-dated photos");

        let stored = self
            .db
            .photos_all()
            .map_err(|e| CoreError::internal(format!("read timeline: {e}")))?;
        let mut summary = RedateSummary {
            examined: stored.len(),
            dry_run,
            ..Default::default()
        };

        let mut candidates = Vec::new();
        for photo in stored {
            if let Some((from, to)) = range
                && !(from..to).contains(&photo.capture_time)
            {
                continue;
            }
            let Some(name) = photo.name.filter(|n| !n.is_empty()) else {
                continue;
            };
            let Some(wanted) = capture_time_from_name(&name) else {
                continue;
            };
            if (wanted - photo.capture_time).abs() <= DRIFT {
                continue;
            }
            let Some(uid) = parse_node_uid(&photo.uid) else {
                continue;
            };
            candidates.push(Candidate {
                uid,
                name,
                stored: photo.capture_time,
                wanted,
            });
        }
        if let Some(limit) = limit {
            candidates.truncate(limit);
        }
        summary.candidates = candidates.len();
        // Sampled after the limit, so the examples are of photos the run would
        // actually touch.
        summary.samples = candidates
            .iter()
            .take(SAMPLES)
            .map(|c| (c.name.clone(), c.stored, c.wanted))
            .collect();
        job.set_total(candidates.len() as u64);
        info!(
            examined = summary.examined,
            candidates = summary.candidates,
            dry_run,
            "photo re-date scan complete"
        );

        if dry_run || candidates.is_empty() {
            return Ok(summary);
        }

        // Photos already rewritten along with the one they are related to.
        let mut replaced: HashSet<NodeUid> = HashSet::new();
        for candidate in candidates {
            if cancel.load(Ordering::Relaxed) || self.shutdown.is_stopping() {
                break;
            }
            job.detail(candidate.name.clone());
            if !replaced.contains(&candidate.uid) {
                match rewrite(self, &candidate.uid, candidate.wanted) {
                    Ok(Some(rewritten)) => {
                        summary.redated += 1;
                        summary.bytes += rewritten.bytes;
                        summary.album_links += rewritten.album_links;
                        replaced.extend(rewritten.replaced);
                        info!(
                            name = candidate.name,
                            from = candidate.stored,
                            to = candidate.wanted,
                            "photo re-dated"
                        );
                    }
                    Ok(None) => info!(name = candidate.name, "photo is gone; nothing to re-date"),
                    Err(e) => {
                        summary.failed += 1;
                        warn!(name = candidate.name, error = %e, "cannot re-date photo");
                    }
                }
            }
            job.step();
        }

        self.spawn_timeline_refresh();
        summary.cancelled = cancel.load(Ordering::Relaxed);
        Ok(summary)
    }

    /// Start a re-date on its own thread. Errors when one is already running.
    pub(crate) fn spawn_redate(
        &self,
        dry_run: bool,
        limit: Option<usize>,
        range: Option<(i64, i64)>,
    ) -> CoreResult<()> {
        let cancel = Arc::new(AtomicBool::new(false));
        {
            let mut state = REDATE.lock();
            if state.running {
                return Err(CoreError::conflict(
                    "a photo re-date is already running; wait for it to finish or cancel it",
                ));
            }
            state.running = true;
            state.cancel = Some(cancel.clone());
            state.last = None;
        }

        let this = self.clone();
        if let Err(error) = self.services.spawn_job("pdfs-redate", move || {
            let outcome = this.redate_photos(dry_run, limit, range, cancel);
            let mut state = REDATE.lock();
            state.running = false;
            state.cancel = None;
            state.last = Some(match &outcome {
                Ok(summary) => summary.clone(),
                Err(e) => RedateSummary {
                    error: Some(e.to_string()),
                    dry_run,
                    ..Default::default()
                },
            });
            match &outcome {
                Ok(summary) => info!(
                    candidates = summary.candidates,
                    redated = summary.redated,
                    failed = summary.failed,
                    "photo re-date finished"
                ),
                Err(e) => warn!(error = %e, "photo re-date failed"),
            }
        }) {
            tracing::warn!(%error, "could not start pdfs-redate");
        }
        Ok(())
    }
}

impl Rewriter for Photos {
    fn original(&self, uid: &NodeUid) -> CoreResult<Option<Original>> {
        let node = self
            .rt
            .block_on(self.photos_api().get_node(uid))
            .map_err(|e| CoreError::from_api(&e, "read photo"))?;
        let Some(node) = node.filter(|node| !node.trashed) else {
            return Ok(None);
        };
        let photo = node
            .photo
            .ok_or_else(|| CoreError::remote("Drive did not send the photo's details"))?;
        Ok(Some(Original {
            uid: node.uid,
            name: node.name,
            photo,
        }))
    }

    fn upload(
        &self,
        original: &Original,
        mut metadata: PhotoUploadMetadata,
    ) -> CoreResult<(NodeUid, u64)> {
        let name = &original.name;
        let path = self.open_photo(&original.uid)?;
        let size = std::fs::metadata(&path)
            .map_err(|e| CoreError::internal(format!("stat {}: {e}", path.display())))?
            .len();
        let media_type = media_type_of(name).unwrap_or("application/octet-stream");
        let thumbnails = self.upload_thumbnails(&path, name);
        metadata.media = metadata.media.or_else(|| super::media_of_file(&path));

        let guard = self
            .transfers
            .begin(name.clone(), "", TransferDirection::Upload, size);
        let file = std::fs::File::open(&path)
            .map_err(|e| CoreError::internal(format!("open {}: {e}", path.display())))?;
        let reader = CountingReader::new(std::io::BufReader::new(file), &guard);
        let uid = self
            .rt
            .block_on(self.photos_api().upload_photo_from(
                name,
                media_type,
                reader,
                size as i64,
                thumbnails,
                metadata,
                false,
            ))
            .map_err(|e| CoreError::from_api(&e, "re-upload photo"))?;
        Ok((uid, size))
    }

    fn favorite(&self, uid: &NodeUid) -> CoreResult<()> {
        let update = PhotoTagsUpdate {
            node_uid: uid.clone(),
            tags_to_add: vec![PhotoTag::Favorite],
            tags_to_remove: Vec::new(),
        };
        all_went(
            self.rt.block_on(self.photos_api().update_photos(&[update])),
            "favorite the re-dated photo",
        )?;
        // As in `set_photo_favorite`: claim our own echo, so the tag we just
        // set does not come back as a remote change.
        self.host.note_self_change(uid);
        Ok(())
    }

    fn add_to_album(&self, album: &NodeUid, uid: &NodeUid) -> CoreResult<()> {
        all_went(
            self.rt.block_on(
                self.photos_api()
                    .add_photos_to_album(album, std::slice::from_ref(uid)),
            ),
            "put the re-dated photo into its album",
        )
    }

    fn trash(&self, uids: &[NodeUid]) -> CoreResult<()> {
        all_went(
            self.rt.block_on(self.drive.trash_nodes(uids)),
            "trash the replaced photo",
        )
    }
}

/// The first error of a call that answers for each photo.
fn all_went(outcomes: Result<Vec<Outcome>, ProtonError>, what: &str) -> CoreResult<()> {
    outcomes
        .and_then(batch::into_unit)
        .map_err(|e| CoreError::from_api(&e, what))
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use proton_drive_rs::{PhotoLocation, PhotoMedia};

    use super::*;

    /// A photos volume in memory.
    #[derive(Default)]
    struct Library {
        photos: RefCell<Vec<Stored>>,
        refuse_albums: bool,
    }

    #[derive(Clone)]
    struct Stored {
        uid: NodeUid,
        name: String,
        trashed: bool,
        photo: PhotoProperties,
    }

    impl Library {
        fn add(&self, name: &str, change: impl FnOnce(&mut PhotoProperties)) -> NodeUid {
            let mut photos = self.photos.borrow_mut();
            let uid = parse_node_uid(&format!("vol~{}", photos.len())).unwrap();
            let mut photo = PhotoProperties {
                capture_time: 1,
                content_hash: None,
                main_photo_uid: None,
                related_photo_uids: Vec::new(),
                tags: Vec::new(),
                album_uids: Vec::new(),
                location: None,
                media: None,
            };
            change(&mut photo);
            if let Some(main) = &photo.main_photo_uid {
                let main = photos.iter_mut().find(|copy| copy.uid == *main).unwrap();
                main.photo.related_photo_uids.push(uid.clone());
            }
            photos.push(Stored {
                uid: uid.clone(),
                name: name.to_string(),
                trashed: false,
                photo,
            });
            uid
        }

        fn with<T>(&self, uid: &NodeUid, change: impl FnOnce(&mut Stored) -> T) -> T {
            let mut photos = self.photos.borrow_mut();
            change(photos.iter_mut().find(|copy| copy.uid == *uid).unwrap())
        }

        /// The photos not in the trash, in the order they were uploaded.
        fn live(&self) -> Vec<Stored> {
            let photos = self.photos.borrow();
            photos
                .iter()
                .filter(|copy| !copy.trashed)
                .cloned()
                .collect()
        }
    }

    impl Rewriter for Library {
        fn original(&self, uid: &NodeUid) -> CoreResult<Option<Original>> {
            Ok(self.with(uid, |copy| copy.clone()).into_original())
        }

        fn upload(
            &self,
            original: &Original,
            metadata: PhotoUploadMetadata,
        ) -> CoreResult<(NodeUid, u64)> {
            let uid = self.add(&original.name, |photo| {
                photo.capture_time = metadata.capture_time.unwrap();
                photo.main_photo_uid = metadata.main_photo_uid;
                photo.tags = metadata.tags;
                photo.location = metadata.location;
                photo.media = metadata.media;
            });
            Ok((uid, 10))
        }

        fn favorite(&self, uid: &NodeUid) -> CoreResult<()> {
            self.with(uid, |copy| copy.photo.tags.push(PhotoTag::Favorite));
            Ok(())
        }

        fn add_to_album(&self, album: &NodeUid, uid: &NodeUid) -> CoreResult<()> {
            if self.refuse_albums {
                return Err(CoreError::remote("no answer"));
            }
            self.with(uid, |copy| copy.photo.album_uids.push(album.clone()));
            Ok(())
        }

        fn trash(&self, uids: &[NodeUid]) -> CoreResult<()> {
            for uid in uids {
                self.with(uid, |copy| copy.trashed = true);
            }
            Ok(())
        }
    }

    impl Stored {
        fn into_original(self) -> Option<Original> {
            (!self.trashed).then_some(Original {
                uid: self.uid,
                name: self.name,
                photo: self.photo,
            })
        }
    }

    /// A live photo with all Drive can have on it, and its video.
    fn live_photo(library: &Library) -> (NodeUid, NodeUid) {
        let still = library.add("IMG_20190101.jpg", |photo| {
            photo.tags = vec![PhotoTag::Favorite, PhotoTag::LivePhoto];
            photo.album_uids = vec![parse_node_uid("vol~album").unwrap()];
            photo.location = PhotoLocation::from_claimed(Some(64.1), Some(-21.9));
            photo.media = PhotoMedia::from_claimed(Some(40.0), Some(30.0), None, Some(6.0));
        });
        let video = library.add("IMG_20190101.mov", |photo| {
            photo.main_photo_uid = Some(still.clone());
            photo.media = PhotoMedia::from_claimed(Some(40.0), Some(30.0), Some(2.5), None);
        });
        (still, video)
    }

    /// Only the favorite tag and the albums this computer had opened came
    /// along, and the video stayed with the photo in the trash (B430).
    #[test]
    fn a_re_dated_photo_keeps_all_but_its_date() {
        let library = Library::default();
        let (still, video) = live_photo(&library);
        let before = library.live();

        let rewritten = rewrite(&library, &still, 5).unwrap().unwrap();
        assert_eq!(rewritten.replaced, [still.clone(), video]);
        assert_eq!((rewritten.bytes, rewritten.album_links), (20, 1));

        let after = library.live();
        assert_eq!(after.len(), 2);
        for (old, new) in before.iter().zip(&after) {
            assert_ne!(old.uid, new.uid);
            assert_eq!(old.name, new.name);
            assert_eq!(new.photo.capture_time, 5);
            assert_eq!(old.photo.location, new.photo.location);
            assert_eq!(old.photo.media, new.photo.media);
            assert_eq!(old.photo.album_uids, new.photo.album_uids);
            assert_eq!(old.photo.tags.len(), new.photo.tags.len());
            assert!(
                old.photo
                    .tags
                    .iter()
                    .all(|tag| new.photo.tags.contains(tag))
            );
        }
        assert_eq!(after[0].photo.related_photo_uids, [after[1].uid.clone()]);
        assert_eq!(after[1].photo.main_photo_uid, Some(after[0].uid.clone()));

        assert!(
            rewrite(&library, &still, 5).unwrap().is_none(),
            "it is gone"
        );
    }

    /// The original went to the trash all the same, and with it the album's
    /// only copy (B430).
    #[test]
    fn a_photo_its_album_refuses_is_left_as_it_was() {
        let library = Library {
            refuse_albums: true,
            ..Default::default()
        };
        let (still, video) = live_photo(&library);

        assert!(rewrite(&library, &still, 5).is_err());
        let live: Vec<_> = library.live().into_iter().map(|copy| copy.uid).collect();
        assert_eq!(live, [still, video]);
    }

    /// Only the video has a date in its name.
    #[test]
    fn a_video_re_dated_alone_stays_with_its_photo() {
        let library = Library::default();
        let (still, video) = live_photo(&library);

        let rewritten = rewrite(&library, &video, 5).unwrap().unwrap();
        assert_eq!(rewritten.replaced, [video]);
        let after = library.live();
        assert_eq!(after.len(), 2);
        assert_eq!(after[0].uid, still);
        assert_eq!(after[1].photo.main_photo_uid, Some(still));
        assert_eq!(after[1].photo.media.unwrap().duration, Some(2.5));
    }

    #[test]
    fn a_uid_without_both_halves_is_not_a_node() {
        assert!(parse_node_uid("vol~link").is_some());
        assert!(parse_node_uid("vol~").is_none());
        assert!(parse_node_uid("~link").is_none());
        assert!(parse_node_uid("nothing").is_none());
    }

    #[test]
    fn only_a_disagreement_larger_than_a_day_counts() {
        // The name says 2023-02-19; a stored time inside that day is fine.
        let wanted = capture_time_from_name("IMG-20230219-WA0001.jpg").unwrap();
        assert!((wanted - (wanted + 3_600)).abs() <= DRIFT);
        // An import three years later is not.
        assert!((wanted - (wanted + 3 * 365 * 86_400)).abs() > DRIFT);
    }
}
