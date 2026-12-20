//! The photos timeline: an upload, its thumbnail, a favorite, an album and
//! the trash, and how long a full refresh of the timeline takes.
//!
//! These go through `pdfs`, as the other CLI cases do, and run once, on
//! My files: the photos volume is the account's, not a target's.

use std::fs;
use std::io::Cursor;
use std::sync::atomic::AtomicU32;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};

use crate::case::{Ctx, on_first_targets, skip};
use crate::daemon::Daemon;
use crate::util::{check_bytes, hex_id, pattern};

/// One line of `pdfs photos` or `pdfs album`.
struct Entry {
    uid: String,
    capture_time: i64,
    favorite: bool,
    thumbnail: Option<String>,
}

/// A page of the timeline or of an album, or a skip when the account has no
/// photos volume.
fn page(daemon: &Daemon, args: &[&str]) -> Result<Vec<Entry>> {
    let text = daemon.command(args)?;
    let mut entries = Vec::new();
    for line in text.lines() {
        if line.starts_with("This account has no photos volume") {
            return Err(skip("the account has no photos volume"));
        }
        if line.trim().is_empty() || line.trim() == "No photos." {
            continue;
        }
        // `{favorite} {capture time}  {uid}  {thumbnail path}`
        let favorite = line.starts_with('*');
        let mut fields = line.get(2..).unwrap_or("").splitn(3, "  ");
        let capture_time = fields
            .next()
            .and_then(|t| t.trim().parse().ok())
            .with_context(|| format!("pdfs {}: no capture time in {line:?}", args.join(" ")))?;
        let uid = fields
            .next()
            .map(|u| u.trim().to_owned())
            .filter(|u| !u.is_empty())
            .with_context(|| format!("pdfs {}: no uid in {line:?}", args.join(" ")))?;
        let thumbnail = fields
            .next()
            .map(str::trim)
            .filter(|t| *t != "(no thumbnail)")
            .map(str::to_owned);
        entries.push(Entry {
            uid,
            capture_time,
            favorite,
            thumbnail,
        });
    }
    Ok(entries)
}

fn find<'a>(entries: &'a [Entry], uid: &str) -> Option<&'a Entry> {
    entries.iter().find(|e| e.uid == uid)
}

/// A JPEG no other run has uploaded: Photos may match a photo by its content.
fn jpeg(seed: &str) -> Result<Vec<u8>> {
    let tint = pattern(3, seed);
    let image = image::RgbImage::from_fn(640, 480, |x, y| {
        image::Rgb([
            (x / 3) as u8 ^ tint[0],
            (y / 2) as u8 ^ tint[1],
            ((x + y) / 5) as u8 ^ tint[2],
        ])
    });
    let mut out = Cursor::new(Vec::new());
    image
        .write_to(&mut out, image::ImageFormat::Jpeg)
        .context("encoding the test JPEG")?;
    Ok(out.into_inner())
}

/// What the round trip made on the account, for the cleanup.
#[derive(Default)]
struct Made {
    album: Option<String>,
    trashed: bool,
}

/// A photo uploaded with `pdfs upload-photo` heads the timeline with a
/// thumbnail, opens to the bytes uploaded, takes and drops a favorite, goes
/// into an album and out again, and leaves the timeline when trashed.
pub fn photo_round_trip(ctx: &mut Ctx) -> Result<()> {
    // The timeline is the account's, the same from every target.
    static RUNS: AtomicU32 = AtomicU32::new(0);
    let daemon = ctx.require_daemon()?;
    page(&daemon, &["photos", "--limit", "1"])?;
    on_first_targets(&RUNS, 1)?;

    let id = hex_id(8);
    let dir = std::env::temp_dir().join(format!("pdfs-acceptance-photo-{id}"));
    sys!(fs::create_dir_all(&dir))?;
    let file = dir.join(format!("acceptance-{id}.jpg"));
    let bytes = jpeg(&id)?;
    sys!(fs::write(&file, &bytes))?;
    let started = Instant::now();
    let uploaded = daemon.command(&["upload-photo", &file.display().to_string()]);
    let _ = fs::remove_dir_all(&dir);
    let uid = uploaded?.trim().to_owned();
    let seconds = started.elapsed().as_secs_f64();
    ctx.info(format!(
        "a {} KiB JPEG reached the timeline in {seconds:.2}s",
        bytes.len() / 1024
    ));
    ctx.note(
        "perf.photo_upload_seconds",
        (seconds * 100.0).round() / 100.0,
    );

    let mut made = Made::default();
    let outcome = round_trip(ctx, &daemon, &uid, &bytes, &id, &mut made);
    let cleanup = clean_up(&daemon, &uid, &made);
    outcome?;
    cleanup
}

fn round_trip(
    ctx: &mut Ctx,
    daemon: &Daemon,
    uid: &str,
    bytes: &[u8],
    id: &str,
    made: &mut Made,
) -> Result<()> {
    // The file's modification time is now, so it is the newest photo.
    let timeline = page(daemon, &["photos", "--limit", "20"])?;
    let entry = find(&timeline, uid);
    check!(
        entry.is_some(),
        "the uploaded photo {uid} is not in the first 20 of the timeline"
    );
    let entry = entry.unwrap();
    check!(!entry.favorite, "the new photo is already a favorite");
    match &entry.thumbnail {
        Some(path) => {
            let size = sys!(fs::metadata(path))?.len();
            check!(size > 0, "the thumbnail at {path} is empty");
            ctx.note("photos.thumbnail_bytes", size);
        }
        None => anyhow::bail!("the uploaded JPEG has no thumbnail"),
    }

    let opened = daemon.command(&["open-photo", uid])?;
    let opened = opened.trim();
    check_bytes(&sys!(fs::read(opened))?, bytes, "the opened photo")?;

    daemon.command(&["favorite", uid])?;
    let favorites = page(daemon, &["photos", "--favorites", "--limit", "200"])?;
    check!(
        find(&favorites, uid).is_some(),
        "pdfs photos --favorites does not list the photo just marked"
    );
    daemon.command(&["favorite", uid, "--remove"])?;
    let favorites = page(daemon, &["photos", "--favorites", "--limit", "200"])?;
    check!(
        find(&favorites, uid).is_none(),
        "pdfs photos --favorites still lists the photo after --remove"
    );

    let name = format!("acceptance {id}");
    let album = daemon.command(&["new-album", &name])?.trim().to_owned();
    made.album = Some(album.clone());
    daemon.command(&["add-to-album", &album, uid])?;
    let inside = page(daemon, &["album", &album])?;
    check!(
        inside.len() == 1 && inside[0].uid == uid,
        "the album holds {:?}, not the one photo added",
        inside.iter().map(|e| &e.uid).collect::<Vec<_>>()
    );
    // Drive counts an album's photos on its own time: the album can hold
    // the photo a few seconds before its count says so.
    let listed = |l: &str| l.contains(&name) && l.split_whitespace().next() == Some("1");
    let deadline = Instant::now() + Duration::from_secs(30);
    let line = loop {
        let albums = daemon.command(&["albums"])?;
        let line = albums
            .lines()
            .find(|l| l.contains(album.as_str()))
            .map(str::to_owned);
        if line.as_deref().is_some_and(listed) || Instant::now() >= deadline {
            break line;
        }
        std::thread::sleep(Duration::from_secs(2));
    };
    check!(
        line.as_deref().is_some_and(listed),
        "pdfs albums does not list {name} with one photo within 30s: {line:?}"
    );
    daemon.command(&["remove-from-album", &album, uid])?;
    let inside = page(daemon, &["album", &album])?;
    check!(
        inside.is_empty(),
        "the album still holds {} photo(s) after the removal",
        inside.len()
    );
    // Removing it from the album leaves it in the timeline.
    let timeline = page(daemon, &["photos", "--limit", "20"])?;
    check!(
        find(&timeline, uid).is_some(),
        "taking the photo out of the album took it out of the timeline"
    );
    daemon.command(&["delete-album", &album])?;
    made.album = None;
    let albums = daemon.command(&["albums"])?;
    check!(
        !albums.contains(album.as_str()),
        "pdfs albums still lists the deleted album"
    );

    let reply = daemon.command(&["trash-photos", uid])?;
    made.trashed = true;
    check!(
        reply.contains(uid),
        "pdfs trash-photos answered {:?}",
        reply.trim()
    );
    daemon.command(&["refresh", "photos"])?;
    let timeline = page(daemon, &["photos", "--limit", "200"])?;
    check!(
        find(&timeline, uid).is_none(),
        "the trashed photo is still in the timeline after a refresh"
    );
    Ok(())
}

/// Take away what the round trip made, whether it passed or not.
fn clean_up(daemon: &Daemon, uid: &str, made: &Made) -> Result<()> {
    if let Some(album) = &made.album {
        let _ = daemon.command(&["delete-album", album]);
    }
    if !made.trashed {
        daemon.command(&["trash-photos", uid])?;
    }
    // The trash lists photos too; one not listed there is gone already.
    if daemon.trashed(uid)? {
        daemon.command_with_stdin(&["delete-forever", uid], "yes\n")?;
    }
    Ok(())
}

/// `pdfs refresh photos --full` reads every photo's details again and
/// finishes, and the timeline it leaves pages consistently, newest first.
/// On a large library this is the refresh that never finished on a slow CPU
/// (`docs/BUGS.md` B347); its time is worth comparing from release to release.
pub fn timeline_full_refresh(ctx: &mut Ctx) -> Result<()> {
    static RUNS: AtomicU32 = AtomicU32::new(0);
    let daemon = ctx.require_daemon()?;
    page(&daemon, &["photos", "--limit", "1"])?;
    on_first_targets(&RUNS, 1)?;
    let started = Instant::now();
    daemon.command(&["refresh", "photos", "--full"])?;
    let seconds = started.elapsed().as_secs_f64();
    ctx.note(
        "perf.photos_full_refresh_seconds",
        (seconds * 100.0).round() / 100.0,
    );

    let whole = page(&daemon, &["photos", "--limit", "40"])?;
    let first = page(&daemon, &["photos", "--limit", "20"])?;
    let second = page(&daemon, &["photos", "--limit", "20", "--offset", "20"])?;
    ctx.info(format!(
        "a full refresh took {seconds:.2}s; the first page holds {} photo(s)",
        whole.len()
    ));
    let paged: Vec<&str> = first
        .iter()
        .chain(&second)
        .map(|e| e.uid.as_str())
        .collect();
    let listed: Vec<&str> = whole.iter().map(|e| e.uid.as_str()).collect();
    check!(
        paged == listed,
        "two pages of 20 disagree with one page of 40: {paged:?} against {listed:?}"
    );
    check!(
        whole
            .windows(2)
            .all(|pair| pair[0].capture_time >= pair[1].capture_time),
        "the timeline is not newest first"
    );
    Ok(())
}
