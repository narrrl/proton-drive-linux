//! Reading where photos were taken from the photos themselves.
//!
//! Drive lists a location only for photos whose uploader wrote one into their
//! metadata; the web client and older apps did not. The position is then only
//! in the file's EXIF data. A file is read once: the outcome is stored (see
//! `pdfs_store::db::photo_locations`) and holds until its content changes.
//!
//! The first block of every such photo has to be downloaded, which for a large
//! library is many gigabytes, so nothing is read before the user asks for it
//! on the map. What Proton Gallery already read on this computer costs
//! nothing and is taken over without asking.

use futures::StreamExt;
use pdfs_core::control::{LocationReads, MapPoint};
use pdfs_store::db::FileLocation;
use proton_gallery_rs::places::embedded_coordinates;

use super::*;

/// How many photos one round reads before it stores what it found.
const ROUND: usize = 24;
/// Photos read at once. Few, so opening a file never waits behind the map.
const AT_ONCE: usize = 3;
/// How much of a file is read: EXIF data comes before the picture.
const EXIF_PREFIX: u64 = 1024 * 1024;
/// How long one photo may take. Drive hands out whole blocks of 4 MiB.
const READ_TIMEOUT: Duration = Duration::from_secs(60);
/// The pause after a round that got no answer, and after everything is read.
const PAUSE: Duration = Duration::from_secs(300);

/// Holds [`PhotoJobs::location_reading`] while a pass runs, also when it ends
/// early.
struct Reading(Arc<AtomicBool>);

impl Drop for Reading {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

impl Photos {
    /// Every located photo, newest first.
    pub(crate) fn photo_map(&self, excluded: &str) -> CoreResult<Vec<MapPoint>> {
        Ok(self
            .db
            .photo_map_points(excluded)
            .map_err(CoreError::from)?
            .into_iter()
            .map(|point| MapPoint {
                uid: point.uid,
                capture_time: point.capture_time,
                latitude: point.latitude,
                longitude: point.longitude,
                place_id: point.place_id,
            })
            .collect())
    }

    /// The timeline's photos among `uids`, newest first, without those in
    /// `excluded`, a JSON array: one may have been hidden since the map was
    /// drawn.
    pub(crate) fn photos_of(&self, uids: &[String], excluded: &str) -> CoreResult<Vec<PhotoItem>> {
        let hidden: HashSet<String> = serde_json::from_str(excluded)
            .map_err(|e| CoreError::internal(format!("hidden photos: {e}")))?;
        let mut photos = self.db.photos_by_uid(uids).map_err(CoreError::from)?;
        photos.retain(|photo| !hidden.contains(&photo.uid));
        photos.sort_by_key(|photo| std::cmp::Reverse(photo.capture_time));
        Ok(photos.into_iter().map(|p| self.photo_item(p)).collect())
    }

    pub(crate) fn location_reads(&self) -> CoreResult<LocationReads> {
        let counts = self.db.file_location_counts().map_err(CoreError::from)?;
        Ok(LocationReads {
            enabled: self.db.read_file_locations().map_err(CoreError::from)?,
            running: self.jobs.location_reading.load(Ordering::SeqCst),
            read: counts.read,
            left: counts.left,
        })
    }

    /// Start or stop reading photo files for their location. The choice is
    /// kept, so photos added later are read as well.
    pub(crate) fn set_location_reads(&self, on: bool) -> CoreResult<()> {
        self.db
            .set_read_file_locations(on)
            .map_err(CoreError::from)?;
        if on {
            *self.jobs.location_next.lock() = None;
            self.spawn_location_reads_when_due();
        }
        Ok(())
    }

    /// Take over what Proton Gallery read on this computer. Only photos still
    /// missing a location are looked at, and any failure is no more than a
    /// missed shortcut.
    pub(crate) fn adopt_gallery_locations(&self) -> CoreResult<()> {
        let Some(catalog) = pdfs_core::config::gallery_catalog().filter(|path| path.is_file())
        else {
            return Ok(());
        };
        let wanted: HashSet<String> = self
            .db
            .file_locations_wanted(i64::MAX, usize::MAX >> 1)
            .map_err(CoreError::from)?
            .into_iter()
            .collect();
        if wanted.is_empty() {
            return Ok(());
        }
        let outcomes: Vec<FileLocation> = db::gallery_locations(&catalog)
            .map_err(CoreError::from)?
            .into_iter()
            .filter(|read| wanted.contains(&read.uid))
            .collect();
        let found = self
            .db
            .store_file_locations(&outcomes, now_ms() / 1000)
            .map_err(CoreError::from)?;
        info!(
            photos = outcomes.len(),
            located = found,
            "took over photo locations from Proton Gallery"
        );
        if found > 0 {
            self.events.publish(&[Topic::Places]);
        }
        Ok(())
    }

    /// Read the photo files still missing a location in the background, if
    /// the user asked for that and no pass runs or pauses.
    pub(crate) fn spawn_location_reads_when_due(&self) {
        let due = self
            .jobs
            .location_next
            .lock()
            .is_none_or(|at| Instant::now() >= at);
        if !due
            || !self.db.read_file_locations().unwrap_or(false)
            || self.jobs.location_reading.swap(true, Ordering::SeqCst)
        {
            return;
        }
        let reading = Reading(self.jobs.location_reading.clone());
        let this = self.clone();
        self.services
            .spawn_task_job(&self.rt, "pdfs-photo-locations", async move {
                let result = this.read_file_locations().await;
                *this.jobs.location_next.lock() = Some(Instant::now() + PAUSE);
                drop(reading);
                match result {
                    Ok(0) => {}
                    Ok(_) => this.events.publish(&[Topic::Places]),
                    Err(e) => warn!(error = %e, "reading photo locations stopped"),
                }
            });
    }

    /// Read photo files until none is left, returning how many were read.
    async fn read_file_locations(&self) -> CoreResult<usize> {
        let mut read = 0;
        while !self.shutdown.is_stopping()
            && self.db.read_file_locations().map_err(CoreError::from)?
        {
            let now = now_ms() / 1000;
            let wanted = self
                .db
                .file_locations_wanted(now, ROUND)
                .map_err(CoreError::from)?;
            if wanted.is_empty() {
                break;
            }
            let round: Vec<_> = futures::stream::iter(wanted)
                .map(|uid| async move {
                    let location = self.file_location(&uid).await;
                    (uid, location)
                })
                .buffer_unordered(AT_ONCE)
                .collect()
                .await;
            let (outcomes, lost) = settle_round(round);
            read += outcomes.len();
            let found = self
                .db
                .store_file_locations(&outcomes, now)
                .map_err(CoreError::from)?;
            debug!(
                read = outcomes.len(),
                found, "read photo files for their location"
            );
            // Also when none was found: the map shows how far this has got.
            self.events.publish(&[Topic::Places]);
            if let Some(error) = lost {
                return Err(CoreError::from_api(&error, "read photo locations"));
            }
        }
        Ok(read)
    }

    /// Where the photo `uid` was taken, as its file says.
    async fn file_location(
        &self,
        uid: &str,
    ) -> std::result::Result<Option<(f64, f64)>, ProtonError> {
        let Some(uid) = parse_uid(uid) else {
            return Ok(None);
        };
        let head = link::bounded_by(READ_TIMEOUT, async {
            let reader = self.client.open_revision(&uid).await?;
            reader.read_at(0, reader.size().min(EXIF_PREFIX)).await
        })
        .await?;
        Ok(embedded_coordinates(&head).map(|at| (at.latitude, at.longitude)))
    }
}

/// A photo's uid and what reading its file came to.
type ReadLocation = (String, std::result::Result<Option<(f64, f64)>, ProtonError>);

/// What a round of reads leaves to store, and the error that ends the pass.
///
/// A photo that could not be read is counted against it, so it waits longer
/// each time. When nothing in the round could be read and the errors are of
/// the kind that pass by themselves, the link is at fault and not the photos:
/// none is counted, and the pass ends.
fn settle_round(round: Vec<ReadLocation>) -> (Vec<FileLocation>, Option<ProtonError>) {
    let link_down = round
        .iter()
        .all(|(_, read)| read.as_ref().is_err_and(link::answer_can_come_later));
    if link_down {
        return (
            Vec::new(),
            round.into_iter().find_map(|(_, read)| read.err()),
        );
    }
    let outcomes = round
        .into_iter()
        .map(|(uid, read)| FileLocation {
            uid,
            location: read.map_err(|error| {
                debug!(%error, "a photo could not be read for its location");
            }),
        })
        .collect();
    (outcomes, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lost_link_is_not_held_against_the_photos() {
        let lost = || Err(link::no_answer(READ_TIMEOUT));
        let (outcomes, error) = settle_round(vec![("a".into(), lost()), ("b".into(), lost())]);
        assert!(outcomes.is_empty());
        assert!(error.is_some());
    }

    #[test]
    fn one_photo_that_fails_beside_others_is_counted() {
        let round = vec![
            ("a".into(), Err(link::no_answer(READ_TIMEOUT))),
            ("b".into(), Ok(Some((52.5, 13.4)))),
            ("c".into(), Ok(None)),
        ];
        let (outcomes, error) = settle_round(round);
        assert!(error.is_none());
        let settled: Vec<_> = outcomes.iter().map(|o| o.location).collect();
        assert_eq!(settled, [Err(()), Ok(Some((52.5, 13.4))), Ok(None)]);
    }
}
