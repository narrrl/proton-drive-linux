//! Regressions from `docs/BUGS.md`: each case replays the reported failure.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Result, bail};
use serde_json::Value;

use super::contract::list;
use crate::case::{Ctx, skip};
use crate::daemon::Daemon;
use crate::sys;
use crate::util::{
    BLOCK, MIB, check_bytes, expect_errno, hex_id, pattern, plural, read, sha256_hex, write_durable,
};

/// The `(sync-conflict …)` copies directly in `root`.
///
/// A folder that cannot be listed fails the case: read as empty, it passed
/// every "no conflict copy" check and hid why a "one conflict copy" check
/// failed (B327 answered EIO here).
pub fn conflict_copies(root: &Path) -> Vec<String> {
    let entries = fs::read_dir(root)
        .and_then(|entries| entries.collect::<std::io::Result<Vec<_>>>())
        .unwrap_or_else(|error| panic!("listing {} for conflict copies: {error}", root.display()));
    let mut found: Vec<String> = entries
        .iter()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.contains("(sync-conflict"))
        .collect();
    found.sort();
    found
}

/// The mount `path` lives on.
pub fn enclosing_mount(path: &Path) -> PathBuf {
    let mut current = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    loop {
        if sys::is_mount(&current) {
            return current;
        }
        match current.parent() {
            Some(parent) if parent != current => current = parent.to_owned(),
            _ => return current,
        }
    }
}

fn sorted_list(dir: &Path) -> Result<Vec<String>> {
    let mut names = list(dir)?;
    names.sort();
    Ok(names)
}

fn paused(daemon: &Daemon) -> Result<bool> {
    Ok(daemon.status()?["mount"]["paused"]
        .as_bool()
        .unwrap_or(false))
}

/// Pause sync for a case, timed, so a run that dies leaves it paused for
/// minutes, not for good. Resumes on drop.
pub(super) struct Paused<'a>(&'a Daemon);

impl<'a> Paused<'a> {
    pub(super) fn new(daemon: &'a Daemon) -> Result<Self> {
        daemon.command(&["sync", "pause", "--for", "10m"])?;
        Ok(Self(daemon))
    }
}

impl Drop for Paused<'_> {
    fn drop(&mut self) {
        let _ = self.0.command(&["sync", "resume"]);
    }
}

pub(super) fn str_field<'a>(item: &'a Value, key: &str) -> &'a str {
    item[key].as_str().unwrap_or("")
}

/// A renamed directory must stay traversable (B7).
pub fn b7_renamed_directory(ctx: &mut Ctx) -> Result<()> {
    let original = ctx.path("b7 original dir");
    sys!(fs::create_dir(&original))?;
    write_durable(&original.join("child file.txt"), b"b7-child")?;
    sys!(fs::create_dir(original.join("sub dir")))?;
    write_durable(&original.join("sub dir/deep"), b"b7-deep")?;
    let before = std::os::unix::fs::MetadataExt::ino(&sys!(fs::symlink_metadata(&original))?);
    let renamed = ctx.path("b7 renamed dïr ünï");
    sys!(fs::rename(&original, &renamed))?;
    check!(renamed.is_dir(), "the renamed directory is not a directory");
    let children = sorted_list(&renamed)?;
    check!(
        children == ["child file.txt", "sub dir"],
        "the renamed directory lost children: {children:?}"
    );
    check!(
        read(&renamed.join("child file.txt"))? == b"b7-child",
        "a child is unreadable after the rename"
    );
    check!(
        read(&renamed.join("sub dir/deep"))? == b"b7-deep",
        "a grandchild is unreadable after the rename"
    );
    ctx.record("children", serde_json::json!(children));
    let after = std::os::unix::fs::MetadataExt::ino(&sys!(fs::symlink_metadata(&renamed))?);
    ctx.note("inode_stable", after == before);
    // Writing through the new path proves the entry is not merely readable.
    write_durable(&renamed.join("child file.txt"), b"b7-rewritten")?;
    check!(
        read(&renamed.join("child file.txt"))? == b"b7-rewritten",
        "a write through the renamed directory was lost"
    );
    Ok(())
}

/// Rewriting identical bytes must not fork a `(sync-conflict …)` copy (B69).
pub fn b69_identical_rewrite(ctx: &mut Ctx) -> Result<()> {
    let daemon = ctx.require_daemon()?;
    let path = ctx.path("b69-identical.bin");
    let payload = b"b69-identical-payload\n".repeat(4096);
    write_durable(&path, &payload)?;
    daemon.wait_for_queue()?;
    std::thread::sleep(Duration::from_secs(1));
    write_durable(&path, &payload)?;
    daemon.wait_for_queue()?;
    let conflicts = conflict_copies(&ctx.root);
    check!(
        conflicts.is_empty(),
        "an identical rewrite made conflict copies: {conflicts:?}"
    );
    check_bytes(
        &read(&path)?,
        &payload,
        "an identical rewrite changed the file",
    )?;
    ctx.record("conflicts", serde_json::json!([]));
    Ok(())
}

/// An in-flight browser download must not be sealed as a revision (B70).
pub fn b70_transient_download_name(ctx: &mut Ctx) -> Result<()> {
    let daemon = ctx.require_daemon()?;
    let partial = ctx.path("b70-download.zip.crdownload");
    let last = ctx.path("b70-download.zip");
    let payload = b"b70-final-payload\n".repeat(8192);
    {
        // Written in two parts with a pause, the way a download lands.
        let mut file = sys!(sys::open(
            &partial,
            libc::O_CREAT | libc::O_WRONLY | libc::O_TRUNC,
            0o600
        ))?;
        let half = payload.len() / 2;
        sys!(std::io::Write::write_all(&mut file, &payload[..half]))?;
        sys!(file.sync_all())?;
        std::thread::sleep(Duration::from_secs(2));
        sys!(std::io::Write::write_all(&mut file, &payload[half..]))?;
        sys!(file.sync_all())?;
    }
    sys!(fs::rename(&partial, &last))?;
    daemon.wait_for_queue()?;
    let listing = list(&ctx.root)?;
    check!(
        listing.iter().any(|n| n == "b70-download.zip"),
        "the finished download is missing after the rename"
    );
    check!(
        !listing.iter().any(|n| n == "b70-download.zip.crdownload"),
        "the transient name survived the rename"
    );
    let conflicts = conflict_copies(&ctx.root);
    check!(
        conflicts.is_empty(),
        "the download's rename made conflict copies: {conflicts:?}"
    );
    check_bytes(&read(&last)?, &payload, "the finished download")?;
    ctx.record("final.digest", sha256_hex(&payload));
    ctx.record("conflicts", serde_json::json!([]));
    Ok(())
}

/// Write, close, rename: the content must reach Drive (B74).
pub fn b74_rename_after_close(ctx: &mut Ctx) -> Result<()> {
    let daemon = ctx.require_daemon()?;
    let payload = b"b74-rename-after-close\n".repeat(6144);
    let temporary = ctx.path("b74-staging.tmp");
    let last = ctx.path("b74-final.bin");
    write_durable(&temporary, &payload)?;
    sys!(fs::rename(&temporary, &last))?;
    daemon.wait_for_queue()?;
    // The queue reports empty the moment the create lands; the revision that
    // carries the bytes can still be in flight behind it.
    std::thread::sleep(Duration::from_secs(5));
    daemon.wait_for_queue()?;
    check!(
        last.is_file(),
        "the renamed file is missing after the queue drained"
    );
    check_bytes(&read(&last)?, &payload, "the renamed file")?;
    check!(
        conflict_copies(&ctx.root).is_empty(),
        "a rename after close made conflict copies"
    );
    ctx.record("digest", sha256_hex(&payload));
    Ok(())
}

/// A write that closes while its file's create uploads must reach Drive (B101).
pub fn b101_write_during_create_upload(ctx: &mut Ctx) -> Result<()> {
    let daemon = ctx.require_daemon()?;
    let root = ctx.path("b101");
    sys!(fs::create_dir(&root))?;
    let mut payloads = Vec::new();
    for (index, pause) in [0.0, 0.5, 2.0, 5.0].into_iter().enumerate() {
        let path = root.join(format!("file-{index}"));
        let payload = pattern(BLOCK + 4096 * index + 1, &format!("b101-{index}"));
        {
            let mut file = sys!(sys::open(
                &path,
                libc::O_CREAT | libc::O_WRONLY | libc::O_TRUNC,
                0o600
            ))?;
            // Held open with nothing written, so the empty create can drain
            // (and land) before the bytes arrive.
            std::thread::sleep(Duration::from_secs_f64(pause));
            sys!(std::io::Write::write_all(&mut file, &payload))?;
            sys!(file.sync_all())?;
        }
        payloads.push((path, payload));
    }
    daemon.wait_for_queue()?;
    std::thread::sleep(Duration::from_secs(3));
    daemon.wait_for_queue()?;
    for (path, payload) in &payloads {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        check!(
            sys!(fs::symlink_metadata(path))?.len() == payload.len() as u64,
            "{name} has the wrong size after the upload"
        );
        check_bytes(&read(path)?, payload, &format!("{name} after the upload"))?;
    }
    check!(
        conflict_copies(&root).is_empty(),
        "writes during a create made conflict copies"
    );
    Ok(())
}

/// A new file renamed or moved before its upload drains is no conflict copy (B113).
pub fn b113_move_before_upload(ctx: &mut Ctx) -> Result<()> {
    let daemon = ctx
        .require_mount("a mirror folder uploads in its own passes, not through a minted create")?;
    if paused(&daemon)? {
        return Err(skip(
            "sync is paused already; this case has to pause and resume it itself",
        ));
    }
    let root = ctx.path("b113");
    let moved = root.join("moved here");
    sys!(fs::create_dir_all(&moved))?;
    daemon.wait_for_queue()?;
    let payloads: Vec<(&str, Vec<u8>)> = ["renamed", "moved", "both"]
        .iter()
        .enumerate()
        .map(|(i, name)| (*name, pattern(4096 * (i + 1) + 13, &format!("b113-{name}"))))
        .collect();
    {
        let _pause = Paused::new(&daemon)?;
        for (name, payload) in &payloads {
            write_durable(&root.join(format!("{name}.bin")), payload)?;
        }
        // Drive keeps mtimes in whole seconds: a move in the same second as
        // the create leaves the mtime as it was and hides the bug.
        std::thread::sleep(Duration::from_secs(2));
        sys!(fs::rename(
            root.join("renamed.bin"),
            root.join("renamed later.bin")
        ))?;
        sys!(fs::rename(root.join("moved.bin"), moved.join("moved.bin")))?;
        sys!(fs::rename(
            root.join("both.bin"),
            moved.join("both moved.bin")
        ))?;
        let held = daemon.queued(|_| true, 1, 5.0)?;
        check!(
            !held.is_empty(),
            "nothing was queued while sync was paused, so the moves raced nothing"
        );
        ctx.note("held_ops", held.len());
        ctx.note(
            "held_creates",
            held.iter().filter(|i| i["kind"] == "create").count(),
        );
    }
    daemon.wait_for_queue()?;
    // The queue reports empty as soon as the last op lands; give the revision
    // behind it time to show up, as B74 does.
    std::thread::sleep(Duration::from_secs(3));
    daemon.wait_for_queue()?;
    let expected = [
        (root.join("renamed later.bin"), &payloads[0].1),
        (moved.join("moved.bin"), &payloads[1].1),
        (moved.join("both moved.bin"), &payloads[2].1),
    ];
    for (path, payload) in expected {
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let size = sys!(fs::symlink_metadata(&path))?.len();
        check!(
            size == payload.len() as u64,
            "{name} is {size} bytes after the drain, expected {}",
            payload.len()
        );
        check_bytes(&read(&path)?, payload, &format!("{name} after the drain"))?;
    }
    let mut conflicts = conflict_copies(&root);
    conflicts.extend(conflict_copies(&moved));
    check!(
        conflicts.is_empty(),
        "moving files before their upload made conflict copies: {conflicts:?}"
    );
    let names = sorted_list(&root)?;
    check!(
        names == ["moved here", "renamed later.bin"],
        "old names are still listed: {names:?}"
    );
    Ok(())
}

/// Removing a folder drops the uploads queued for the files inside it (B102).
pub fn b102_removed_folder_takes_its_uploads(ctx: &mut Ctx) -> Result<()> {
    let daemon =
        ctx.require_mount("a mirror folder uploads in its own passes, not through the queue")?;
    if paused(&daemon)? {
        return Err(skip(
            "sync is paused already; this case has to pause and resume it itself",
        ));
    }
    let hows = ["by pdfs rm", "through the mount"];
    let mut files = Vec::new();
    for how in hows {
        let inner = ctx.path(format!("b102 {how}/inner"));
        sys!(fs::create_dir_all(&inner))?;
        let path = inner.join("queued.bin");
        write_durable(&path, b"b102 first version\n")?;
        files.push(path);
    }
    daemon.wait_for_queue()?;
    let folder = |path: &Path| {
        path.parent()
            .and_then(Path::parent)
            .map(Path::to_owned)
            .unwrap_or_default()
    };
    {
        let _pause = Paused::new(&daemon)?;
        for (how, path) in hows.iter().zip(&files) {
            write_durable(path, &pattern(BLOCK + 102, &format!("b102-{how}")))?;
        }
        let held: Vec<i64> = daemon
            .queued(|i| i["kind"] == "revision", files.len(), 10.0)?
            .iter()
            .filter_map(|i| i["id"].as_i64())
            .collect();
        check!(
            held.len() >= files.len(),
            "the rewrites queued {}, not {}, so B102 was not replayed",
            plural(held.len(), "revision"),
            files.len()
        );
        daemon.command(&["rm", &folder(&files[0]).to_string_lossy()])?;
        sys!(fs::remove_dir_all(folder(&files[1])))?;
        let left: Vec<String> = daemon
            .queue()?
            .iter()
            .filter(|i| i["id"].as_i64().is_some_and(|id| held.contains(&id)))
            .map(|i| format!("{} {}", str_field(i, "kind"), str_field(i, "path")))
            .collect();
        check!(
            left.is_empty(),
            "uploads queued in a removed folder are still queued: {}",
            left.join(", ")
        );
    }
    daemon.wait_for_queue()?;
    let listed = list(&ctx.root)?;
    let back: Vec<String> = files
        .iter()
        .map(|f| {
            folder(f)
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        })
        .filter(|n| listed.contains(n))
        .collect();
    check!(
        back.is_empty(),
        "a removed folder is listed again: {back:?}"
    );
    Ok(())
}

/// A `*.part` file deleted before its rename leaves nothing queued (B94).
pub fn b94_deleted_transient_file(ctx: &mut Ctx) -> Result<()> {
    let daemon =
        ctx.require_mount("a mirror folder parks nothing; it only puts off a transient name")?;
    let path = ctx.path("b94 abandoned.part");
    write_durable(&path, &pattern(4096 + 94, "b94"))?;
    let parked: Vec<i64> = daemon
        .queue()?
        .iter()
        .filter(|i| {
            i["parked"].as_bool().unwrap_or(false)
                && str_field(i, "path").ends_with("b94 abandoned.part")
        })
        .filter_map(|i| i["id"].as_i64())
        .collect();
    check!(
        !parked.is_empty(),
        "the .part file's create was not parked, so B94 was not replayed"
    );
    sys!(fs::remove_file(&path))?;
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let left: Vec<String> = daemon
            .queue()?
            .iter()
            .filter(|i| i["id"].as_i64().is_some_and(|id| parked.contains(&id)))
            .map(|i| format!("{} {}", str_field(i, "kind"), str_field(i, "path")))
            .collect();
        if left.is_empty() {
            break;
        }
        check!(
            Instant::now() < deadline,
            "the deleted temp file is still queued: {}",
            left.join(", ")
        );
        std::thread::sleep(Duration::from_secs(1));
    }
    check!(
        !list(&ctx.root)?.contains(&"b94 abandoned.part".to_owned()),
        "the deleted temp file is listed again"
    );
    Ok(())
}

/// A file whose final name ends in `.tmp` or `.temp` uploads at once (B95).
pub fn b95_tmp_name_uploads(ctx: &mut Ctx) -> Result<()> {
    let daemon = ctx.require_mount(
        "a mirror folder uploads in its own passes, so the queue cannot show a park",
    )?;
    let folder = ctx.path("b95");
    sys!(fs::create_dir(&folder))?;
    let payloads: Vec<(&str, Vec<u8>)> = ["index.tmp", "preview.temp"]
        .iter()
        .enumerate()
        .map(|(i, n)| (*n, pattern(4096 + i, &format!("b95-{n}"))))
        .collect();
    for (name, payload) in &payloads {
        write_durable(&folder.join(name), payload)?;
    }
    // Fails at once on a parked op, naming it.
    daemon.wait_for_queue()?;
    let listed: Vec<String> = daemon
        .listing(&folder)?
        .iter()
        .map(|e| str_field(e, "name").to_owned())
        .collect();
    for (name, payload) in &payloads {
        check!(listed.iter().any(|l| l == name), "pdfs ls lists {listed:?}");
        check_bytes(
            &read(&folder.join(name))?,
            payload,
            &format!("{name} after the upload"),
        )?;
    }
    Ok(())
}

fn live_mount(ctx: &Ctx) -> Option<std::sync::Arc<Daemon>> {
    ctx.daemon
        .clone()
        .filter(|_| ctx.is_live() && ctx.is_fuse())
}

/// A file renamed and straight back keeps working, every time (B111).
pub fn b111_rename_back_at_once(ctx: &mut Ctx) -> Result<()> {
    let folder = ctx.path("b111");
    sys!(fs::create_dir(&folder))?;
    let original = folder.join("b111 original.txt");
    let other = folder.join("b111 other.txt");
    let payload = b"b111 rename back\n".repeat(64);
    write_durable(&original, &payload)?;
    let live = live_mount(ctx);
    if let Some(daemon) = &live {
        // The renames should race nothing but Drive.
        daemon.wait_for_queue()?;
    }
    for _ in 0..8 {
        sys!(fs::rename(&original, &other))?;
        sys!(fs::rename(&other, &original))?;
    }
    let names = sorted_list(&folder)?;
    check!(
        names == ["b111 original.txt"],
        "after renaming there and back: {names:?}"
    );
    check_bytes(
        &read(&original)?,
        &payload,
        "the file after renaming it there and back",
    )?;
    ctx.record("names", serde_json::json!(names));
    let Some(daemon) = live else {
        return Ok(());
    };
    for _ in 0..3 {
        daemon.command(&["rename", &original.to_string_lossy(), "b111 other.txt"])?;
        daemon.command(&["rename", &other.to_string_lossy(), "b111 original.txt"])?;
    }
    let mut listed: Vec<String> = daemon
        .listing(&folder)?
        .iter()
        .map(|e| str_field(e, "name").to_owned())
        .collect();
    listed.sort();
    check!(
        listed == ["b111 original.txt"],
        "pdfs ls lists {listed:?} after pdfs rename there and back"
    );
    check_bytes(
        &read(&original)?,
        &payload,
        "the file after pdfs rename there and back",
    )?;
    Ok(())
}

/// A file renamed and moved at once lands where it was sent (B121).
pub fn b121_move_right_after_rename(ctx: &mut Ctx) -> Result<()> {
    let folder = ctx.path("b121");
    let inner = folder.join("inner");
    sys!(fs::create_dir_all(&inner))?;
    let path = folder.join("b121 first.txt");
    let payload = b"b121 move right after rename\n".repeat(64);
    write_durable(&path, &payload)?;
    let live = live_mount(ctx);
    if let Some(daemon) = &live {
        daemon.wait_for_queue()?;
    }
    let started = Instant::now();
    let renamed = folder.join("b121 renamed.txt");
    sys!(fs::rename(&path, &renamed))?;
    sys!(fs::rename(&renamed, inner.join("b121 renamed.txt")))?;
    // A rename across folders is a rename and then a move of the same node.
    let back = folder.join("b121 back.txt");
    sys!(fs::rename(inner.join("b121 renamed.txt"), &back))?;
    ctx.info(format!(
        "renamed, moved and renamed back through the mount in {:.1}s",
        started.elapsed().as_secs_f64()
    ));
    let names = sorted_list(&folder)?;
    check!(
        names == ["b121 back.txt", "inner"],
        "after the rename and moves: {names:?}"
    );
    let inside = sorted_list(&inner)?;
    check!(inside.is_empty(), "inner still lists {inside:?}");
    check_bytes(
        &read(&back)?,
        &payload,
        "the file after the rename and moves",
    )?;
    ctx.record("names", serde_json::json!(names));
    let Some(daemon) = live else {
        return Ok(());
    };
    let started = Instant::now();
    daemon.command(&["rename", &back.to_string_lossy(), "b121 first.txt"])?;
    daemon.command(&["move", &path.to_string_lossy(), &inner.to_string_lossy()])?;
    ctx.info(format!(
        "pdfs rename and pdfs move took {:.1}s",
        started.elapsed().as_secs_f64()
    ));
    let listed: Vec<String> = daemon
        .listing(&inner)?
        .iter()
        .map(|e| str_field(e, "name").to_owned())
        .collect();
    check!(
        listed == ["b121 first.txt"],
        "pdfs ls lists {listed:?} in inner after pdfs rename and move"
    );
    check_bytes(
        &read(&inner.join("b121 first.txt"))?,
        &payload,
        "the file after pdfs rename and move",
    )?;
    Ok(())
}

fn uploads_named(daemon: &Daemon, name: &str) -> Result<Vec<Value>> {
    let transfers = daemon.json(&["transfers"])?;
    Ok(transfers["items"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|i| i["direction"] == "Upload" && i["name"] == name)
        .collect())
}

pub fn describe_uploads(items: &[Value]) -> String {
    items
        .iter()
        .map(|i| format!("{} of {} bytes", i["bytes_completed"], i["bytes_total"]))
        .collect::<Vec<_>>()
        .join(", ")
}

/// An upload that a new write supersedes ends, and the new bytes land (B98).
pub fn b98_superseded_upload_ends(ctx: &mut Ctx) -> Result<()> {
    let daemon =
        ctx.require_mount("a mirror folder uploads in its own passes, not through the drain")?;
    let name = "b98 growing.bin";
    let path = ctx.path(name);
    let first = pattern(64 * MIB, "b98-first");
    write_durable(&path, &first)?;
    let deadline = Instant::now() + Duration::from_secs(60);
    while uploads_named(&daemon, name)?.is_empty() {
        if Instant::now() >= deadline {
            return Err(skip(
                "the upload was never seen on the wire, so nothing could supersede it",
            ));
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let tail = pattern(MIB + 3, "b98-tail");
    {
        let mut file = sys!(fs::OpenOptions::new().append(true).open(&path))?;
        sys!(std::io::Write::write_all(&mut file, &tail))?;
        sys!(file.sync_all())?;
    }
    if let Err(error) = daemon.wait_for_queue() {
        bail!(
            "{error}; still uploading: {}",
            describe_uploads(&uploads_named(&daemon, name)?)
        );
    }
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let stuck = uploads_named(&daemon, name)?;
        if stuck.is_empty() {
            break;
        }
        check!(
            Instant::now() < deadline,
            "the superseded upload is still listed after the queue drained: {}",
            describe_uploads(&stuck)
        );
        std::thread::sleep(Duration::from_secs(1));
    }
    let expected = [first, tail].concat();
    let size = sys!(fs::symlink_metadata(&path))?.len();
    check!(
        size == expected.len() as u64,
        "{name} is {size} bytes after the drain, expected {}",
        expected.len()
    );
    check_bytes(&read(&path)?, &expected, &format!("{name} after the drain"))?;
    check!(
        conflict_copies(&ctx.root).is_empty(),
        "superseding an upload made conflict copies"
    );
    Ok(())
}

/// A new file is found by `pdfs search`, also after it is rewritten (B80).
pub fn b80_new_file_is_searchable(ctx: &mut Ctx) -> Result<()> {
    let daemon = ctx.require_mount(
        "the case checks what a mount indexes as it writes; a mirror folder writes in its own passes",
    )?;
    let token = format!("b80x{}", hex_id(12));
    let folder = ctx.path("b80");
    sys!(fs::create_dir(&folder))?;
    let name = format!("findable {token}.txt");
    let path = folder.join(&name);
    write_durable(&path, b"b80 first version\n")?;
    daemon.wait_for_queue()?;
    write_durable(&path, b"b80 rewritten\n")?;
    daemon.wait_for_queue()?;
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let found = daemon.command(&["search", &token])?;
        if found.contains(&name) {
            return Ok(());
        }
        check!(
            Instant::now() < deadline,
            "pdfs search {token} does not find the file: {}",
            found.trim()
        );
        std::thread::sleep(Duration::from_secs(2));
    }
}

/// A folder whose children were all just unlinked can be removed at once (B48).
pub fn b48_emptied_folder_removes_at_once(ctx: &mut Ctx) -> Result<()> {
    let folder = ctx.path("b48");
    let elsewhere = ctx.path("b48 elsewhere");
    sys!(fs::create_dir(&folder))?;
    sys!(fs::create_dir(&elsewhere))?;
    for index in 0..12 {
        write_durable(
            &folder.join(format!("child-{index:02}.txt")),
            format!("b48 child {index}\n").as_bytes(),
        )?;
    }
    let live = live_mount(ctx);
    if let Some(daemon) = &live {
        daemon.wait_for_queue()?;
    }
    // Listed, so the kernel caches the folder before the move into it.
    list(&folder)?;
    write_durable(&elsewhere.join("moved in.txt"), b"b48 moved in\n")?;
    sys!(fs::rename(
        elsewhere.join("moved in.txt"),
        folder.join("moved in.txt")
    ))?;
    let names = sorted_list(&folder)?;
    ctx.record("names", serde_json::json!(names));
    for name in &names {
        sys!(fs::remove_file(folder.join(name)))?;
    }
    if let Some(daemon) = &live {
        daemon.command(&["refresh", &folder.to_string_lossy()])?;
    }
    let left = sorted_list(&folder)?;
    check!(
        left.is_empty(),
        "unlinked children are listed again: {left:?}"
    );
    sys!(fs::remove_dir(&folder))?;
    check!(
        !list(&ctx.root)?.contains(&"b48".to_owned()),
        "the removed folder is still listed"
    );
    Ok(())
}

/// Run a pdfs command that has to fail, and return what it said.
pub fn refused(daemon: &Daemon, args: &[&str]) -> Result<String> {
    match daemon.try_command(args) {
        Err(message) => Ok(message),
        Ok(output) => bail!(
            "pdfs {} should have been refused: {}",
            args.join(" "),
            output.trim()
        ),
    }
}

/// `pdfs mkdir`, `rename` and `rm` take a local path in every location (B88).
pub fn b88_cli_changes_by_local_path(ctx: &mut Ctx) -> Result<()> {
    let daemon = ctx.require_daemon()?;
    let root = ctx.root.clone();
    let payload = b"b88-by-path\n".repeat(512);
    if !ctx.is_fuse() {
        let canonical = fs::canonicalize(&root)?;
        let mirrors: Vec<PathBuf> = daemon
            .sync_folders()?
            .iter()
            .filter(|f| f["mode"] == "mirror")
            .filter_map(|f| fs::canonicalize(str_field(f, "local_path")).ok())
            .collect();
        if !mirrors.iter().any(|m| canonical.starts_with(m)) {
            return Err(skip(format!(
                "{} is neither a mount nor a mirror folder of this daemon",
                root.display()
            )));
        }
        let local = root.join("b88 local.txt");
        write_durable(&local, &payload)?;
        let (r, l) = (
            root.to_string_lossy().into_owned(),
            local.to_string_lossy().into_owned(),
        );
        for args in [
            vec!["mkdir", r.as_str(), "b88 folder"],
            vec!["rename", l.as_str(), "b88 renamed.txt"],
            vec!["rm", l.as_str()],
        ] {
            let message = refused(&daemon, &args)?;
            check!(
                message.contains("mirrored folder"),
                "pdfs {} in a mirror folder: {message}",
                args[0]
            );
        }
        check!(
            !root.join("b88 folder").exists(),
            "pdfs mkdir changed a mirror folder"
        );
        check_bytes(
            &read(&local)?,
            &payload,
            "a refused command changed the local file",
        )?;
        return Ok(());
    }
    let folder = root.join("b88 folder");
    daemon.command(&["mkdir", &root.to_string_lossy(), "b88 folder"])?;
    check!(folder.is_dir(), "pdfs mkdir by local path made no folder");
    write_durable(&folder.join("note.txt"), &payload)?;
    daemon.wait_for_queue()?;
    daemon.command(&[
        "rename",
        &folder.join("note.txt").to_string_lossy(),
        "renamed.txt",
    ])?;
    let inside = list(&folder)?;
    check!(inside == ["renamed.txt"], "after pdfs rename: {inside:?}");
    check_bytes(
        &read(&folder.join("renamed.txt"))?,
        &payload,
        "the renamed file",
    )?;
    let renamed = root.join("b88 renamed folder");
    daemon.command(&["rename", &folder.to_string_lossy(), "b88 renamed folder"])?;
    check!(
        list(&root)?.contains(&"b88 renamed folder".to_owned()),
        "pdfs rename by local path did not rename the folder"
    );
    check_bytes(
        &read(&renamed.join("renamed.txt"))?,
        &payload,
        "the file in the renamed folder",
    )?;
    daemon.command(&["rm", &renamed.join("renamed.txt").to_string_lossy()])?;
    let inside = list(&renamed)?;
    check!(inside.is_empty(), "after pdfs rm of the file: {inside:?}");
    daemon.command(&["rm", &renamed.to_string_lossy()])?;
    check!(
        !list(&root)?.contains(&"b88 renamed folder".to_owned()),
        "pdfs rm by local path left the folder listed"
    );

    // Renaming a root to its own name changes nothing even if it gets through.
    let mount = enclosing_mount(&root);
    let mount_name = mount
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let message = refused(&daemon, &["rename", &mount.to_string_lossy(), &mount_name])?;
    check!(
        message.contains("root of a synced location"),
        "pdfs rename of {}: {message}",
        mount.display()
    );
    if ctx.owns_location && fs::canonicalize(&ctx.location).ok().as_deref() == Some(mount.as_path())
    {
        let message = refused(&daemon, &["rm", &mount.to_string_lossy()])?;
        check!(
            message.contains("root of a synced location"),
            "pdfs rm of {}: {message}",
            mount.display()
        );
        ctx.note("rm_root", "refused");
    }
    let root_name = root
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    check!(
        sys::is_mount(&mount) && list(&mount)?.contains(&root_name),
        "{} changed under a refusal",
        mount.display()
    );

    let outside_dir = std::env::temp_dir().join(format!("pdfs-b88-outside-{}", hex_id(12)));
    sys!(fs::create_dir(&outside_dir))?;
    let outside = outside_dir.join("outside.txt");
    let result = (|| -> Result<()> {
        sys!(fs::write(&outside, &payload))?;
        let message = refused(&daemon, &["rm", &outside.to_string_lossy()])?;
        check!(
            message.contains("not under the mountpoint"),
            "pdfs rm outside every mount: {message}"
        );
        check!(
            read(&outside)? == payload,
            "pdfs rm changed a file outside every mount"
        );
        Ok(())
    })();
    let _ = fs::remove_dir_all(&outside_dir);
    result
}

/// `pdfs ls | head` ends quietly when the reader stops early.
///
/// Rust's `println!` panics when stdout is a closed pipe, so a listing longer
/// than `head` read ended with a panic message and exit status 101. The
/// reading end is closed before the command starts, so its first line fails.
pub fn cli_output_into_a_closed_pipe(ctx: &mut Ctx) -> Result<()> {
    let daemon = ctx.require_daemon()?;
    let Ok(mountpoint) = daemon.mountpoint() else {
        return Err(skip("the daemon reports no My files mount to list"));
    };
    let mountpoint = mountpoint.to_string_lossy().into_owned();
    for args in [
        vec!["ls", mountpoint.as_str()],
        vec!["--json", "ls", mountpoint.as_str()],
        vec!["status"],
    ] {
        let mut fds = [0; 2];
        // SAFETY: `fds` has room for both ends.
        check!(
            unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) } == 0,
            "pipe failed"
        );
        // SAFETY: closing the read end we own; the write end becomes the child's stdout.
        unsafe { libc::close(fds[0]) };
        let writer =
            unsafe { <std::os::fd::OwnedFd as std::os::fd::FromRawFd>::from_raw_fd(fds[1]) };
        let child = sys!(
            std::process::Command::new(&daemon.pdfs)
                .args(&args)
                .env(pdfs_core::config::INSTANCE_ENV, &daemon.instance)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::from(writer))
                .stderr(std::process::Stdio::piped())
                .spawn()
        )?;
        let output = sys!(crate::daemon::wait_output(child, daemon.timeout))?;
        let stderr = String::from_utf8_lossy(&output.stderr);
        let command = format!("pdfs {}", args.join(" "));
        check!(
            output.status.success(),
            "{command} into a closed pipe exited with {}: {}",
            output.status,
            stderr.trim()
        );
        check!(
            stderr.trim().is_empty(),
            "{command} into a closed pipe wrote: {}",
            stderr.trim()
        );
    }
    Ok(())
}

/// A name `pdfs rm` or `pdfs rename` took away stops resolving at once (B114).
pub fn b114_removed_name_stops_resolving(ctx: &mut Ctx) -> Result<()> {
    let daemon = ctx.require_mount("a mirror folder has no kernel entry cache to go stale")?;
    let removed = ctx.path("b114 removed.txt");
    let renamed = ctx.path("b114 renamed.txt");
    for path in [&removed, &renamed] {
        write_durable(path, b"b114\n")?;
    }
    daemon.wait_for_queue()?;
    // Looked up, so the kernel holds both names.
    sys!(fs::symlink_metadata(&removed))?;
    sys!(fs::symlink_metadata(&renamed))?;
    daemon.command(&["rm", &removed.to_string_lossy()])?;
    daemon.command(&["rename", &renamed.to_string_lossy(), "b114 new name.txt"])?;
    let listed = list(&ctx.root)?;
    check!(
        !listed
            .iter()
            .any(|n| n == "b114 removed.txt" || n == "b114 renamed.txt"),
        "old names still listed: {listed:?}"
    );
    let stale: Vec<String> = [(&removed, "pdfs rm"), (&renamed, "pdfs rename")]
        .iter()
        .filter(|(p, _)| fs::symlink_metadata(p).is_ok())
        .map(|(p, c)| {
            format!(
                "{} ({c})",
                p.file_name().unwrap_or_default().to_string_lossy()
            )
        })
        .collect();
    let verb = if stale.len() == 1 {
        "resolves"
    } else {
        "resolve"
    };
    check!(
        stale.is_empty(),
        "{} still {verb}, though no longer listed",
        stale.join(" and ")
    );
    Ok(())
}

/// `pdfs ls` reports a file's real size, not the size Drive stores (B115).
pub fn b115_ls_reports_the_real_size(ctx: &mut Ctx) -> Result<()> {
    let daemon =
        ctx.require_mount("pdfs ls lists a mount; a mirror folder is plain local storage")?;
    let folder = ctx.path("b115");
    sys!(fs::create_dir(&folder))?;
    let sizes = [
        ("six.txt", 6usize),
        ("page.bin", 4097),
        ("block.bin", BLOCK + 7),
    ];
    for (name, size) in sizes {
        write_durable(&folder.join(name), &pattern(size, &format!("b115-{name}")))?;
    }
    daemon.wait_for_queue()?;
    let mut listings = Vec::new();
    for when in ["after the upload", "after pdfs refresh"] {
        if when == "after pdfs refresh" {
            daemon.command(&["refresh", &folder.to_string_lossy()])?;
        }
        let listed: Vec<(String, u64)> = daemon
            .listing(&folder)?
            .iter()
            .map(|e| {
                (
                    str_field(e, "name").to_owned(),
                    e["size"].as_u64().unwrap_or(u64::MAX),
                )
            })
            .collect();
        let mut names: Vec<&str> = listed.iter().map(|(n, _)| n.as_str()).collect();
        names.sort_unstable();
        let mut want: Vec<&str> = sizes.iter().map(|(n, _)| *n).collect();
        want.sort_unstable();
        check!(names == want, "pdfs ls {when} lists {names:?}");
        listings.push((when, listed));
    }
    for (name, size) in sizes {
        check!(
            sys!(fs::symlink_metadata(folder.join(name)))?.len() == size as u64,
            "{name} has the wrong size through the mount"
        );
    }
    let mut wrong = Vec::new();
    for (name, size) in sizes {
        let shown: Vec<(&str, u64)> = listings
            .iter()
            .filter_map(|(when, listed)| {
                listed
                    .iter()
                    .find(|(n, _)| n == name)
                    .map(|(_, s)| (*when, *s))
                    .filter(|(_, s)| *s != size as u64)
            })
            .collect();
        if !shown.is_empty() {
            let parts: Vec<String> = shown
                .iter()
                .map(|(when, n)| format!("{n} {when}"))
                .collect();
            wrong.push(format!("{name}: not {size} bytes but {}", parts.join(", ")));
        }
    }
    check!(
        wrong.is_empty(),
        "pdfs ls shows the wrong size\n{}",
        wrong.join("\n")
    );
    Ok(())
}

/// Trashing a folder drops the creates queued in its subfolders (B116).
pub fn b116_trashed_folder_drops_deeper_creates(ctx: &mut Ctx) -> Result<()> {
    let daemon =
        ctx.require_mount("a mirror folder uploads in its own passes, not through the queue")?;
    if paused(&daemon)? {
        return Err(skip(
            "sync is paused already; this case has to pause and resume it itself",
        ));
    }
    let folder = ctx.path("b116");
    let deeper = folder.join("sub/deeper");
    sys!(fs::create_dir_all(&deeper))?;
    daemon.wait_for_queue()?;
    let Some(uid) = daemon.child_uid(&ctx.root, "b116")? else {
        bail!("pdfs ls does not list b116");
    };
    let name = "b116 held.bin";
    let path = deeper.join(name);
    let payload = pattern(4096 + 116, "b116");
    let stray = enclosing_mount(&ctx.root).join(name);
    let mut survived = Vec::new();
    let outcome = (|| -> Result<()> {
        let _pause = Paused::new(&daemon)?;
        let partial = deeper.join(format!("{name}.part"));
        write_durable(&partial, &payload)?;
        // The rename to a final name lets the parked create go, but sync is paused.
        sys!(fs::rename(&partial, &path))?;
        let held: Vec<i64> = daemon
            .queue()?
            .iter()
            .filter(|i| {
                i["kind"] == "create"
                    && !i["parked"].as_bool().unwrap_or(false)
                    && str_field(i, "path").ends_with(name)
            })
            .filter_map(|i| i["id"].as_i64())
            .collect();
        check!(
            !held.is_empty(),
            "the renamed file's create was not queued, so B116 was not replayed"
        );
        daemon.command(&["rm", &folder.to_string_lossy()])?;
        survived = daemon
            .queue()?
            .iter()
            .filter(|i| i["id"].as_i64().is_some_and(|id| held.contains(&id)))
            .map(|i| format!("{} #{}", str_field(i, "kind"), i["id"]))
            .collect();
        daemon.command(&["restore", &uid])?;
        Ok(())
    })();
    let drained = outcome.and_then(|()| daemon.wait_for_queue());
    // Only a create that drained while its folder was trashed lands there.
    let mut in_root = false;
    if stray.is_file() && read(&stray).ok().as_deref() == Some(payload.as_slice()) {
        let _ = fs::remove_file(&stray);
        in_root = true;
        ctx.info(format!(
            "the drain put {name} in {}; it is in the trash now",
            ctx.root.display()
        ));
    }
    drained?;
    check!(
        survived.is_empty(),
        "the create of b116/sub/deeper/{name} ({}) stayed queued after pdfs rm b116",
        survived.join(", ")
    );
    check!(
        !in_root,
        "the drain put {name} in the root, although its folder was restored first"
    );
    Ok(())
}

/// A queued upload of a file `pdfs move` moved keeps its path and goes at once (B117).
pub fn b117_moved_upload_keeps_its_path(ctx: &mut Ctx) -> Result<()> {
    let daemon =
        ctx.require_mount("a mirror folder uploads in its own passes, not through the queue")?;
    if paused(&daemon)? {
        return Err(skip(
            "sync is paused already; this case has to pause and resume it itself",
        ));
    }
    let folder = ctx.path("b117");
    let target = folder.join("moved here");
    sys!(fs::create_dir_all(&target))?;
    let name = "b117 moved.bin";
    let path = folder.join(name);
    write_durable(&path, b"b117 first version\n")?;
    daemon.wait_for_queue()?;
    let Some(uid) = daemon.child_uid(&folder, name)? else {
        bail!("pdfs ls does not list {name}");
    };
    let payload = pattern(BLOCK + 117, "b117");
    let log_start = daemon.log_len();
    let shown: Vec<String>;
    {
        let _pause = Paused::new(&daemon)?;
        write_durable(&path, &payload)?;
        // Waited for before the move: an upload queued after it would race nothing.
        let held: Vec<i64> = daemon
            .queued(
                |i| i["kind"] == "revision" && str_field(i, "path").ends_with(name),
                1,
                10.0,
            )?
            .iter()
            .filter_map(|i| i["id"].as_i64())
            .collect();
        check!(
            !held.is_empty(),
            "the rewrite queued no revision, so B117 was not replayed"
        );
        daemon.command(&["move", &path.to_string_lossy(), &target.to_string_lossy()])?;
        shown = daemon
            .queue()?
            .iter()
            .filter(|i| i["id"].as_i64().is_some_and(|id| held.contains(&id)))
            .map(|i| str_field(i, "path").to_owned())
            .collect();
        check!(
            !shown.is_empty(),
            "the queued revision left the queue while sync was paused"
        );
    }
    daemon.wait_for_queue()?;
    std::thread::sleep(Duration::from_secs(3));
    daemon.wait_for_queue()?;
    check_bytes(
        &read(&target.join(name))?,
        &payload,
        &format!("{name} after the move and the drain"),
    )?;
    check!(
        !list(&folder)?.contains(&name.to_owned()),
        "{name} is still listed where it was"
    );
    let mut conflicts = conflict_copies(&folder);
    conflicts.extend(conflict_copies(&target));
    check!(
        conflicts.is_empty(),
        "moving a file with a queued upload made conflict copies: {conflicts:?}"
    );
    let mut symptoms: Vec<String> = shown
        .iter()
        .filter(|p| !p.ends_with(&format!("moved here/{name}")))
        .map(|p| format!("pdfs sync queue listed its upload as {p}"))
        .collect();
    if let Some(line) = daemon
        .log_since(log_start)
        .into_iter()
        .find(|l| l.contains(&uid) && l.contains("pending operation deferred"))
    {
        symptoms.push(format!("its upload was put off: {line}"));
    }
    check!(
        symptoms.is_empty(),
        "after pdfs move\n{}",
        symptoms.join("\n")
    );
    Ok(())
}

/// A file written through the mount stays cached once its upload lands (B119).
pub fn b119_uploaded_file_stays_cached(ctx: &mut Ctx) -> Result<()> {
    let daemon = ctx.require_mount("a mirror folder keeps its files on local storage")?;
    let folder = ctx.path("b119");
    sys!(fs::create_dir(&folder))?;
    let sizes = [("small.txt", 119usize), ("block.bin", BLOCK + 119)];
    for (name, size) in sizes {
        write_durable(&folder.join(name), &pattern(size, &format!("b119-{name}")))?;
    }
    daemon.wait_for_queue()?;
    let listed = daemon.listing(&folder)?;
    let mut names: Vec<&str> = listed.iter().map(|e| str_field(e, "name")).collect();
    names.sort_unstable();
    check!(
        names == ["block.bin", "small.txt"],
        "pdfs ls lists {names:?}"
    );
    let uncached: Vec<&str> = listed
        .iter()
        .filter(|e| !e["cached"].as_bool().unwrap_or(false))
        .map(|e| str_field(e, "name"))
        .collect();
    check!(
        uncached.is_empty(),
        "{} not cached after the upload, so reading it needs the network",
        uncached.join(", ")
    );
    for (name, size) in sizes {
        check_bytes(
            &read(&folder.join(name))?,
            &pattern(size, &format!("b119-{name}")),
            &format!("{name} after the upload"),
        )?;
    }
    Ok(())
}

pub const SHARED_DIR_NAME: &str = "Shared with me";

fn locations(daemon: &Daemon) -> Result<Vec<Value>> {
    Ok(daemon.json(&["locations"])?["items"]
        .as_array()
        .cloned()
        .unwrap_or_default())
}

pub fn shared_with_me(daemon: &Daemon) -> Result<Vec<Value>> {
    Ok(daemon.json(&["shared-with-me"])?["entries"]
        .as_array()
        .cloned()
        .unwrap_or_default())
}

/// The local path of an accepted share held at `role`.
///
/// Skips when the account has no such share: the role cases need a second
/// account to have shared something at that role. The two-account run sets
/// both up before the first target.
pub fn shared_root(daemon: &Daemon, mount: &Path, role: &str) -> Result<PathBuf> {
    let entries: Vec<Value> = shared_with_me(daemon)?
        .into_iter()
        .filter(|e| e["role"] == role)
        .collect();
    if entries.is_empty() {
        return Err(skip(format!(
            "no accepted {role}-role share on this account"
        )));
    }
    for entry in &entries {
        // `path` is mount-relative and filled in only once the synthetic
        // directory has interned the node, so list it first.
        let _ = fs::read_dir(mount.join(SHARED_DIR_NAME)).map(|d| d.count());
        let relative = str_field(entry, "path");
        if !relative.is_empty() {
            let candidate = mount.join(relative);
            if candidate.exists() {
                return Ok(candidate);
            }
        }
    }
    Err(skip(format!(
        "the {role}-role share is not listed under {SHARED_DIR_NAME}/"
    )))
}

fn mode_of(path: &Path) -> Result<u32> {
    Ok(sys!(fs::metadata(path))?.permissions().mode() & 0o7777)
}

fn writable(path: &Path) -> bool {
    let Ok(c) = std::ffi::CString::new(std::os::unix::ffi::OsStrExt::as_bytes(path.as_os_str()))
    else {
        return false;
    };
    // SAFETY: the path is NUL-terminated.
    unsafe { libc::access(c.as_ptr(), libc::W_OK) == 0 }
}

/// A viewer-role share must be read-only and queue nothing (B34).
///
/// The harm B34 names is not the mode bits: a local write into a read-only
/// share was accepted, queued, and then failed 403 in the drain forever. So
/// the queue depth staying the same across the attempts is the assertion that
/// tells the fix from cosmetics.
pub fn b34_viewer_share_is_read_only(ctx: &mut Ctx) -> Result<()> {
    let daemon = ctx.require_daemon()?;
    let mount = enclosing_mount(&ctx.root);
    let root = shared_root(&daemon, &mount, "viewer")?;
    let before = daemon.status()?["mount"].clone();
    let mode = mode_of(&root)?;
    check!(mode == 0o555, "the viewer share is {mode:o}, expected 555");
    check!(!writable(&root), "the viewer share reports itself writable");
    let target = root.join("b34-should-not-exist");
    expect_errno(
        &[libc::EACCES],
        || fs::create_dir(&target),
        "mkdir in a viewer share",
    )?;
    expect_errno(
        &[libc::EACCES],
        || sys::open(&target, libc::O_CREAT | libc::O_WRONLY, 0o600),
        "create in a viewer share",
    )?;
    let mut children = list(&root)?;
    children.sort();
    if let Some(child) = children.first().map(|c| root.join(c)) {
        let is_dir = child.is_dir();
        let child_mode = mode_of(&child)?;
        let expected = if is_dir { 0o555 } else { 0o444 };
        check!(
            child_mode == expected,
            "{} is {child_mode:o}, expected {expected:o}",
            child.display()
        );
        expect_errno(
            &[libc::EACCES],
            || sys::open(&child, libc::O_WRONLY, 0),
            "open-for-write in a viewer share",
        )?;
        expect_errno(
            &[libc::EACCES],
            || fs::rename(&child, child.with_file_name("b34-renamed")),
            "rename in a viewer share",
        )?;
        expect_errno(
            &[libc::EACCES],
            || {
                if is_dir {
                    fs::remove_dir(&child)
                } else {
                    fs::remove_file(&child)
                }
            },
            "remove from a viewer share",
        )?;
    }
    let after = daemon.status()?["mount"].clone();
    for key in ["pending_uploads", "pending_changes"] {
        check!(
            before[key] == after[key],
            "a refused write changed {key}: {} -> {}",
            before[key],
            after[key]
        );
    }
    ctx.record("viewer.mode", format!("{mode:o}"));
    ctx.record("viewer.queue_unchanged", true);
    Ok(())
}

/// The fail-open half of B34: an editor share stays writable.
pub fn b34b_editor_share_still_writes(ctx: &mut Ctx) -> Result<()> {
    let daemon = ctx.require_daemon()?;
    let mount = enclosing_mount(&ctx.root);
    let root = shared_root(&daemon, &mount, "editor")?;
    let is_dir = root.is_dir();
    let mode = mode_of(&root)?;
    let expected = if is_dir { 0o755 } else { 0o644 };
    check!(
        mode == expected,
        "the editor share is {mode:o}, expected {expected:o}"
    );
    check!(
        writable(&root),
        "the editor share reports itself unwritable"
    );
    ctx.record("editor.mode", format!("{mode:o}"));
    // A shared file is someone else's document: only a shared folder gets a
    // real write, and only into a file this suite created.
    if !is_dir {
        ctx.note("editor.write", "skipped: the editor share is a file");
        return Ok(());
    }
    let payload = b"b34b-editor-write\n".repeat(64);
    let target = root.join(format!("b34b-editor-write-{}.bin", hex_id(8)));
    write_durable(&target, &payload)?;
    daemon.wait_for_queue()?;
    let result = check_bytes(&read(&target)?, &payload, "an editor-share write");
    let _ = fs::remove_file(&target);
    daemon.wait_for_queue()?;
    result
}

/// The synthetic `Shared with me/` directory behaves like a real directory.
pub fn shared_directory_contract(ctx: &mut Ctx) -> Result<()> {
    ctx.require_daemon()?;
    let mount = enclosing_mount(&ctx.root);
    let shared = mount.join(SHARED_DIR_NAME);
    if !shared.is_dir() {
        return Err(skip(format!(
            "{SHARED_DIR_NAME}/ is not present in this mount"
        )));
    }
    let mode = mode_of(&shared)?;
    check!(
        mode == 0o555,
        "{SHARED_DIR_NAME}/ is {mode:o}, expected 555"
    );
    // Enumerating must not fail: it is what the whole feature exists for.
    let names = list(&shared)?;
    expect_errno(
        &[libc::EACCES],
        || fs::create_dir(shared.join("b34-synthetic-child")),
        &format!("mkdir inside {SHARED_DIR_NAME}/"),
    )?;
    expect_errno(
        &[libc::EACCES, libc::ENOTEMPTY, libc::EBUSY],
        || fs::remove_dir(&shared),
        &format!("rmdir {SHARED_DIR_NAME}/"),
    )?;
    expect_errno(
        &[libc::EACCES, libc::EEXIST],
        || fs::rename(&shared, mount.join("b34-renamed-shared")),
        &format!("rename {SHARED_DIR_NAME}/"),
    )?;
    ctx.record("shared.mode", format!("{mode:o}"));
    ctx.note("shared.entries", names.len());
    Ok(())
}

/// An on-demand device folder must accept writes (B79).
pub fn b79_ondemand_location_accepts_writes(ctx: &mut Ctx) -> Result<()> {
    let daemon = ctx.require_daemon()?;
    let found = locations(&daemon)?.into_iter().find(|l| {
        l["kind"]["kind"] == "device"
            && l["mode"] == "ondemand"
            && l["mounted"].as_bool().unwrap_or(false)
            && l["access"] == "rw"
    });
    let Some(location) = found else {
        return Err(skip("no mounted on-demand device folder on this machine"));
    };
    let root = PathBuf::from(str_field(&location, "local_path"));
    let payload = b"b79-ondemand-write\n".repeat(128);
    let dir = root.join(format!("pdfs-b79-acceptance-{}", hex_id(8)));
    let target = dir.join("write.bin");
    let result = (|| -> Result<()> {
        sys!(fs::create_dir(&dir))?;
        write_durable(&target, &payload)?;
        daemon.wait_for_queue()?;
        check_bytes(&read(&target)?, &payload, "an on-demand write")
    })();
    let _ = fs::remove_file(&target);
    let _ = fs::remove_dir(&dir);
    let _ = daemon.wait_for_queue();
    result?;
    ctx.record("b79.location", "a mounted on-demand device folder");
    Ok(())
}

/// A tree copied in from another volume reads back at its exact sizes (B100).
pub fn b100_copied_tree_exact_sizes(ctx: &mut Ctx) -> Result<()> {
    let sizes = [0usize, 1, 53, 4095, 4096, 20_000, 131_073, 1_000_003];
    let copy = ctx.path("b100-copy");
    let source = std::env::temp_dir().join(format!("pdfs-b100-source-{}", hex_id(12)));
    let mut files = Vec::new();
    for index in 0..48 {
        let relative = PathBuf::from(format!(
            "dir-{}/sub-{}/file-{index:02}.bin",
            index % 6,
            index % 3
        ));
        files.push((
            relative,
            pattern(sizes[index % sizes.len()], &format!("b100-{index}")),
        ));
    }
    let made = (|| -> Result<()> {
        for (relative, data) in &files {
            let path = source.join(relative);
            sys!(fs::create_dir_all(
                path.parent().expect("a file has a folder")
            ))?;
            write_durable(&path, data)?;
        }
        copy_tree(&source, &copy)
    })();
    let _ = fs::remove_dir_all(&source);
    made?;
    let verify = |when: &str| -> Result<()> {
        for (relative, data) in &files {
            let size = sys!(fs::symlink_metadata(copy.join(relative)))?.len();
            check!(
                size == data.len() as u64,
                "{} {when}: {size} bytes, expected {}",
                relative.display(),
                data.len()
            );
            check_bytes(
                &read(&copy.join(relative))?,
                data,
                &format!("{} {when}", relative.display()),
            )?;
        }
        Ok(())
    };
    verify("right after the copy")?;
    let mut lengths: Vec<usize> = files.iter().map(|(_, d)| d.len()).collect();
    lengths.sort_unstable();
    ctx.record("sizes", serde_json::json!(lengths));
    let Some(daemon) = ctx.daemon.clone().filter(|_| ctx.is_live()) else {
        return Ok(());
    };
    daemon.wait_for_queue()?;
    verify("after the upload")?;
    let mut folders: Vec<PathBuf> = files
        .iter()
        .map(|(r, _)| copy.join(r.parent().unwrap_or(Path::new(""))))
        .collect();
    folders.push(copy.clone());
    folders.sort();
    folders.dedup();
    for folder in &folders {
        if let Err(error) = daemon.try_command(&["refresh", &folder.to_string_lossy()]) {
            // A mirror folder is plain local storage with no listing to drop.
            ctx.note("refresh", error);
            return Ok(());
        }
    }
    verify("after dropping the cached listing")
}

/// `cp -r`: a tree copied file by file, as `shutil.copytree` does.
pub fn copy_tree(source: &Path, dest: &Path) -> Result<()> {
    sys!(fs::create_dir(dest))?;
    let mut entries: Vec<_> = sys!(fs::read_dir(source))?.filter_map(Result::ok).collect();
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let to = dest.join(entry.file_name());
        if sys!(entry.file_type())?.is_dir() {
            copy_tree(&entry.path(), &to)?;
        } else {
            sys!(fs::copy(entry.path(), &to))?;
        }
    }
    Ok(())
}

/// Written bytes must survive a daemon restart (staging/ and recovery/).
pub fn durability_across_restart(ctx: &mut Ctx) -> Result<()> {
    let daemon = ctx.require_daemon()?;
    if !crate::runner::options().durability {
        return Err(skip("restart drill not requested; pass --durability"));
    }
    let path = ctx.path("durability.bin");
    let payload = {
        use sha2::Digest;
        sha2::Sha256::digest(b"durability").repeat(8192)
    };
    write_durable(&path, &payload)?;
    daemon.wait_for_queue()?;
    let mountpoint = enclosing_mount(&ctx.root);
    daemon.restart()?;
    if ctx.is_fuse() {
        daemon.wait_for_mount(&mountpoint)?;
    }
    daemon.wait_for_queue()?;
    check!(path.is_file(), "the file vanished across a daemon restart");
    check!(
        read(&path)? == payload,
        "the file changed across a daemon restart"
    );
    check!(
        conflict_copies(&ctx.root).is_empty(),
        "the restart made conflict copies"
    );
    ctx.record("digest", sha256_hex(&payload));
    Ok(())
}
