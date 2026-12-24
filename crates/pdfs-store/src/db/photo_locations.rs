//! Where photos were taken, read from the files themselves.
//!
//! Proton keeps a photo's location in its metadata only when the app that
//! uploaded it wrote one. For every other photo the position is in the file's
//! own EXIF data, and reading it takes a download. `photo_file_locations`
//! records the outcome of each such read, found or not, so no file is read
//! twice: the table is apart from `photos`, which a refresh of the timeline
//! rewrites and a change on Drive marks stale.
//!
//! A row holds for the content it was read from. When a photo's content hash
//! changes, its row no longer matches and the file is read again.

use rusqlite::{Connection, OptionalExtension, params};

use super::Db;
use pdfs_core::Result;

/// Whether the user agreed to have photo files read for their location.
const READ_FILES: &str = "photos_read_file_locations";

/// The photos whose file may hold a location Proton does not list: resolved,
/// without one, of a format that carries EXIF data, one per group. `f` is the
/// outcome of an earlier read of the same content.
///
/// PNG is left out although it can carry EXIF: cameras do not write it, and
/// screenshots would make up much of what is downloaded for nothing.
const UNLOCATED: &str = "FROM photos p LEFT JOIN photo_file_locations f \
     ON f.uid = p.uid AND f.content_hash IS p.content_hash \
     WHERE p.resolved_at IS NOT NULL AND p.latitude IS NULL \
     AND p.uid = COALESCE(p.group_key, p.uid) \
     AND (p.media_type IN ('image/jpeg', 'image/heic', 'image/heif', 'image/tiff', 'image/webp') \
          OR p.media_type LIKE 'image/x-%' \
          OR lower(p.name) GLOB '*.jp*g' OR lower(p.name) GLOB '*.hei[cf]' \
          OR lower(p.name) GLOB '*.dng')";

/// One located photo, for the map.
#[derive(Clone, Debug, PartialEq)]
pub struct StoredMapPoint {
    pub uid: String,
    pub capture_time: i64,
    pub latitude: f64,
    pub longitude: f64,
    pub place_id: Option<u32>,
}

/// What reading one photo's file came to.
#[derive(Clone, Debug, PartialEq)]
pub struct FileLocation {
    pub uid: String,
    /// `Ok(None)` when the file was read and holds no location; `Err` when it
    /// could not be read, which is tried again later.
    pub location: std::result::Result<Option<(f64, f64)>, ()>,
}

/// How many photo files are still to be read, and how many have been.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FileLocationCounts {
    pub read: usize,
    pub left: usize,
}

/// Seconds until a file that could not be read `attempts` times is tried
/// again: ten minutes, doubling, at most a week.
fn retry_after(attempts: i64) -> i64 {
    600_i64
        .saturating_mul(1 << (attempts - 1).clamp(0, 20))
        .min(7 * 24 * 3600)
}

/// The location read from `uid`'s file while it had this content, if any.
pub(super) fn from_file(
    conn: &Connection,
    uid: &str,
    content_hash: Option<&str>,
) -> rusqlite::Result<Option<(f64, f64)>> {
    Ok(conn
        .prepare_cached(
            "SELECT latitude, longitude FROM photo_file_locations \
             WHERE uid = ?1 AND content_hash IS ?2",
        )?
        .query_row(params![uid, content_hash], |r| {
            Ok(r.get::<_, Option<f64>>(0)?.zip(r.get::<_, Option<f64>>(1)?))
        })
        .optional()?
        .flatten())
}

impl Db {
    /// Whether photo files may be read for their location.
    pub fn read_file_locations(&self) -> Result<bool> {
        Ok(self.state_i64(READ_FILES)? == Some(1))
    }

    pub fn set_read_file_locations(&self, on: bool) -> Result<()> {
        self.set_state_i64(READ_FILES, i64::from(on))
    }

    /// Every located photo, newest first, one per group. `excluded` is a JSON
    /// list of the uids to leave out.
    pub fn photo_map_points(&self, excluded: &str) -> Result<Vec<StoredMapPoint>> {
        let conn = self.read()?;
        let mut stmt = conn.prepare(
            "SELECT uid, capture_time, latitude, longitude, place_id FROM photos \
             WHERE latitude IS NOT NULL AND longitude IS NOT NULL \
             AND NOT (latitude = 0 AND longitude = 0) \
             AND uid = COALESCE(group_key, uid) \
             AND uid NOT IN (SELECT value FROM json_each(?1)) ORDER BY seq",
        )?;
        let rows = stmt.query_map([excluded], |r| {
            Ok(StoredMapPoint {
                uid: r.get(0)?,
                capture_time: r.get(1)?,
                latitude: r.get(2)?,
                longitude: r.get(3)?,
                place_id: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// How far reading photo files for their location has got.
    pub fn file_location_counts(&self) -> Result<FileLocationCounts> {
        let conn = self.read()?;
        let left: i64 = conn.query_row(
            &format!("SELECT COUNT(*) {UNLOCATED} AND (f.uid IS NULL OR f.attempts > 0)"),
            [],
            |r| r.get(0),
        )?;
        let read: i64 = conn.query_row(
            "SELECT COUNT(*) FROM photo_file_locations f JOIN photos p ON p.uid = f.uid \
             WHERE f.attempts = 0",
            [],
            |r| r.get(0),
        )?;
        Ok(FileLocationCounts {
            read: read as usize,
            left: left as usize,
        })
    }

    /// The next photos whose file is to be read, newest first, at most
    /// `limit`. One that failed waits until its retry is due at `now`.
    pub fn file_locations_wanted(&self, now: i64, limit: usize) -> Result<Vec<String>> {
        let conn = self.read()?;
        let mut stmt = conn.prepare(&format!(
            "SELECT p.uid {UNLOCATED} \
             AND (f.uid IS NULL OR (f.attempts > 0 AND f.retry_at <= ?1)) \
             ORDER BY p.seq LIMIT ?2"
        ))?;
        let rows = stmt.query_map(params![now, limit as i64], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Record what reading photo files came to, and put the locations found
    /// on the map. A photo gone from the timeline meanwhile is left out.
    /// Returns how many photos gained a location.
    pub fn store_file_locations(&self, outcomes: &[FileLocation], now: i64) -> Result<usize> {
        let mut conn = self.conn.lock();
        let tx = conn.transaction()?;
        let mut found = 0;
        {
            let mut settled = tx.prepare(
                "INSERT INTO photo_file_locations \
                     (uid, content_hash, latitude, longitude, attempts, retry_at) \
                 SELECT uid, content_hash, ?2, ?3, 0, 0 FROM photos WHERE uid = ?1 \
                 ON CONFLICT(uid) DO UPDATE SET content_hash = excluded.content_hash, \
                     latitude = excluded.latitude, longitude = excluded.longitude, \
                     attempts = 0, retry_at = 0",
            )?;
            let mut attempts = tx.prepare(
                "SELECT COALESCE((SELECT f.attempts FROM photo_file_locations f \
                     JOIN photos p ON p.uid = f.uid AND p.content_hash IS f.content_hash \
                     WHERE f.uid = ?1), 0)",
            )?;
            let mut failed = tx.prepare(
                "INSERT INTO photo_file_locations \
                     (uid, content_hash, latitude, longitude, attempts, retry_at) \
                 SELECT uid, content_hash, NULL, NULL, ?2, ?3 FROM photos WHERE uid = ?1 \
                 ON CONFLICT(uid) DO UPDATE SET content_hash = excluded.content_hash, \
                     latitude = NULL, longitude = NULL, \
                     attempts = excluded.attempts, retry_at = excluded.retry_at",
            )?;
            // Proton's own record of the location wins over the file's.
            let mut locate = tx.prepare(
                "UPDATE photos SET latitude = ?2, longitude = ?3, place_id = ?4 \
                 WHERE uid = ?1 AND latitude IS NULL",
            )?;
            for outcome in outcomes {
                let Ok(location) = outcome.location else {
                    let attempts: i64 = attempts.query_row([&outcome.uid], |r| r.get(0))?;
                    let attempts = attempts + 1;
                    failed.execute(params![outcome.uid, attempts, now + retry_after(attempts)])?;
                    continue;
                };
                settled.execute(params![
                    outcome.uid,
                    location.map(|at| at.0),
                    location.map(|at| at.1)
                ])?;
                if let Some((latitude, longitude)) = location {
                    found += locate.execute(params![
                        outcome.uid,
                        latitude,
                        longitude,
                        pdfs_core::places::nearest(latitude, longitude).map(|city| city.id)
                    ])?;
                }
            }
        }
        tx.commit()?;
        Ok(found)
    }
}

/// What Proton Gallery's catalog at `path` knows about where photos were
/// taken, for every photo whose file it has read. Gallery reads the same files
/// for the same reason, so on a computer with both apps the download need not
/// happen twice.
///
/// The catalog belongs to another program. It is opened read-only, and a
/// layout this does not know is an error, never a guess.
pub fn gallery_locations(path: &std::path::Path) -> Result<Vec<FileLocation>> {
    use rusqlite::OpenFlags;
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    conn.busy_timeout(std::time::Duration::from_secs(2))?;
    let mut stmt =
        conn.prepare("SELECT volume || '~' || node, latitude, longitude FROM photo_locations")?;
    let rows = stmt.query_map([], |r| {
        let at = r.get::<_, Option<f64>>(1)?.zip(r.get::<_, Option<f64>>(2)?);
        Ok(FileLocation {
            uid: r.get(0)?,
            location: Ok(at),
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}
