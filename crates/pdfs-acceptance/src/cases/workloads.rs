//! Refusals, concurrency, real tools, sizes, names, trees, renames, coherency
//! and throughput: the rest of the contract every target runs.

use std::fs::{self, File};
use std::os::unix::fs::{FileExt, MetadataExt};
use std::path::Path;
use std::process::Command;
use std::time::Instant;

use anyhow::{Result, bail};
use sha2::{Digest, Sha256};

use super::contract::{list, truncate};
use crate::case::{Ctx, bytes_value};
use crate::sys;
use crate::util::{
    BLOCK, MIB, check_bytes, expect_errno, pattern, pread, pwrite_all, read, sha256_hex,
    write_durable,
};

/// Paths removed when this goes out of scope, if they exist.
struct RemoveOnDrop(Vec<std::path::PathBuf>);

impl Drop for RemoveOnDrop {
    fn drop(&mut self) {
        for path in &self.0 {
            let _ = fs::remove_file(path);
        }
    }
}

/// Operations the filesystem does not implement must fail cleanly, not hang.
///
/// Every one of these is probed by ordinary tools: git, rsync, `cp -a`, `df`,
/// installers. An unimplemented handler that returns EIO, or blocks, turns a
/// graceful fallback into a hard failure in software that never asked for the
/// feature in the first place.
pub fn unsupported_operations(ctx: &mut Ctx) -> Result<()> {
    let target = ctx.path("link-target");
    write_durable(&target, b"link-target")?;
    let link = ctx.path("symlink");
    // A sync folder never sends a symlink, fifo or device node, so one left in
    // a mirror folder is only on this disk, and switching the folder to
    // on-demand rightly refuses to delete it (B196). That stopped the account
    // run at its next pairing.
    let _leftovers = RemoveOnDrop(vec![
        link.clone(),
        ctx.path("hardlink"),
        ctx.path("fifo"),
        ctx.path("node"),
    ]);
    ctx.probe("symlink", || {
        std::os::unix::fs::symlink("link-target", &link)
    })?;
    if link.is_symlink() {
        check!(
            sys!(fs::read_link(&link))? == Path::new("link-target"),
            "readlink returned the wrong target"
        );
    }
    let hard = ctx.path("hardlink");
    ctx.probe("hardlink", || fs::hard_link(&target, &hard))?;
    let fifo = ctx.path("fifo");
    ctx.probe("mkfifo", || sys::mkfifo(&fifo, 0o600))?;
    let node = ctx.path("node");
    ctx.probe("mknod", || {
        sys::mknod(&node, 0o600 | libc::S_IFCHR, libc::makedev(1, 3))
    })?;

    // df and any installer that checks free space call statfs. It must answer.
    let info = sys!(sys::statvfs(&ctx.root))?;
    check!(info.bsize > 0, "statfs reported a zero block size");
    ctx.note("statfs.bsize", info.bsize);
    ctx.note("statfs.blocks", info.blocks);
    ctx.note("statfs.bavail", info.bavail);
    ctx.note("statfs.namemax", info.namemax);
    ctx.record("statfs_answers", true);
    check!(
        access(&ctx.root, libc::R_OK | libc::X_OK),
        "access(2) denied read and execute on the test root"
    );
    check!(
        access(&target, libc::R_OK),
        "access(2) denied read on a readable file"
    );

    {
        let file = sys!(sys::open(&target, libc::O_RDWR, 0))?;
        ctx.probe("flock", || sys::flock(&file, libc::LOCK_EX | libc::LOCK_NB))?;
        let _ = sys::flock(&file, libc::LOCK_UN);
        ctx.probe("posix_lock", || sys::posix_lock(&file, libc::F_WRLCK))?;
        let _ = sys::posix_lock(&file, libc::F_UNLCK);
    }
    let direct = ctx.probe("o_direct", || {
        sys::open(&target, libc::O_RDONLY | libc::O_DIRECT, 0)
    })?;
    if let Some(file) = direct.value {
        // O_DIRECT demands an aligned buffer.
        let layout = std::alloc::Layout::from_size_align(4096, 4096).expect("a valid layout");
        // SAFETY: a fresh, aligned, 4096-byte allocation, freed below.
        let buffer = unsafe { std::alloc::alloc_zeroed(layout) };
        if !buffer.is_null() {
            // SAFETY: the buffer is 4096 bytes and outlives the call.
            let slice = unsafe { std::slice::from_raw_parts_mut(buffer, 4096) };
            let _ = file.read_at(slice, 0);
            // SAFETY: allocated above with the same layout.
            unsafe { std::alloc::dealloc(buffer, layout) };
        }
    }
    // TCGETS against a filesystem must answer ENOTTY, which is what stops
    // fuser from logging a warning every time a program probes whether an fd
    // is a tty.
    let dir = sys!(sys::open(&ctx.root, libc::O_RDONLY | libc::O_DIRECTORY, 0))?;
    ctx.probe("ioctl_tcgets", || {
        let mut termios = [0u8; 64];
        // SAFETY: TCGETS writes at most a termios, which fits in 64 bytes.
        let result = unsafe {
            libc::ioctl(
                std::os::fd::AsRawFd::as_raw_fd(&dir),
                libc::TCGETS,
                termios.as_mut_ptr(),
            )
        };
        if result < 0 {
            Err(std::io::Error::last_os_error())
        } else {
            Ok(())
        }
    })?;
    Ok(())
}

fn access(path: &Path, mode: i32) -> bool {
    let Ok(c) = std::ffi::CString::new(std::os::unix::ffi::OsStrExt::as_bytes(path.as_os_str()))
    else {
        return false;
    };
    // SAFETY: the path is NUL-terminated.
    unsafe { libc::access(c.as_ptr(), mode) == 0 }
}

pub fn concurrency(ctx: &mut Ctx) -> Result<()> {
    let root = ctx.root.clone();
    std::thread::scope(|scope| -> Result<()> {
        let handles: Vec<_> = (1u8..=16)
            .map(|index| {
                let root = &root;
                scope.spawn(move || -> Result<()> {
                    let data = vec![index; 131_072 + index as usize];
                    let path = root.join(format!("concurrent-{index}"));
                    write_durable(&path, &data)?;
                    check!(read(&path)? == data, "concurrent file {index} differs");
                    Ok(())
                })
            })
            .collect();
        for handle in handles {
            handle
                .join()
                .map_err(|_| anyhow::anyhow!("a writer thread panicked"))??;
        }
        Ok(())
    })?;

    let shared = ctx.path("concurrent-ranges");
    const EXTENT: usize = 64 * 1024;
    write_durable(&shared, &vec![0u8; EXTENT * 8])?;
    {
        let file = sys!(sys::open(&shared, libc::O_RDWR, 0))?;
        std::thread::scope(|scope| -> Result<()> {
            let handles: Vec<_> = (0..8u8)
                .map(|index| {
                    let file = &file;
                    scope.spawn(move || -> Result<()> {
                        let payload = vec![index + 1; EXTENT];
                        check!(
                            sys!(file.write_at(&payload, index as u64 * EXTENT as u64))? == EXTENT,
                            "a short concurrent pwrite {index}"
                        );
                        Ok(())
                    })
                })
                .collect();
            for handle in handles {
                handle
                    .join()
                    .map_err(|_| anyhow::anyhow!("a writer thread panicked"))??;
            }
            Ok(())
        })?;
        sys!(file.sync_all())?;
    }
    let expected: Vec<u8> = (0..8u8).flat_map(|i| vec![i + 1; EXTENT]).collect();
    check!(
        read(&shared)? == expected,
        "concurrent disjoint writes overlapped or vanished"
    );
    ctx.record("shared.digest", sha256_hex(&expected));
    Ok(())
}

fn sqlite_create(connection: &rusqlite::Connection) -> rusqlite::Result<()> {
    connection.execute("CREATE TABLE rows (id INTEGER PRIMARY KEY, value TEXT)", ())?;
    Ok(())
}

fn sqlite_insert(connection: &mut rusqlite::Connection) -> rusqlite::Result<()> {
    let transaction = connection.transaction()?;
    {
        let mut insert = transaction.prepare("INSERT INTO rows (value) VALUES (?1)")?;
        for index in 0..500 {
            insert.execute([format!("row-{index}")])?;
        }
    }
    transaction.commit()
}

/// What a malformed database on the mount looks like next to a local replay.
///
/// The same statements from the same library write the same bytes, so the
/// pages that differ, and whether a stray journal sat next to the file, say
/// whether the mount lost a write, served a stale read or let a rollback in.
fn sqlite_diagnosis(database: &Path) -> String {
    let mut notes = Vec::new();
    let name = database
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    if let Some(parent) = database.parent()
        && let Ok(entries) = fs::read_dir(parent)
    {
        let mut files: Vec<String> = entries
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().starts_with(&name))
            .map(|e| {
                format!(
                    "{}={}",
                    e.file_name().to_string_lossy(),
                    e.metadata().map_or(0, |m| m.len())
                )
            })
            .collect();
        files.sort();
        notes.push(format!("files [{}]", files.join(", ")));
    }
    let Ok(actual) = fs::read(database) else {
        notes.push("reading the database failed".into());
        return notes.join("; ");
    };
    let scratch =
        std::env::temp_dir().join(format!("pdfs-sqlite-reference-{}", crate::util::hex_id(12)));
    let _ = fs::create_dir_all(&scratch);
    let reference = scratch.join(&name);
    let expected = (|| -> rusqlite::Result<Vec<u8>> {
        let mut connection = rusqlite::Connection::open(&reference)?;
        sqlite_create(&connection)?;
        sqlite_insert(&mut connection)?;
        drop(connection);
        Ok(fs::read(&reference).unwrap_or_default())
    })()
    .unwrap_or_default();
    let _ = fs::remove_dir_all(&scratch);
    let page = expected
        .get(16..18)
        .map(|b| u16::from_be_bytes([b[0], b[1]]) as usize)
        .filter(|p| *p > 1)
        .unwrap_or(65536);
    notes.push(format!(
        "size {} vs reference {}",
        actual.len(),
        expected.len()
    ));
    let mut differing = Vec::new();
    for offset in (0..actual.len().max(expected.len())).step_by(page) {
        let ours = &actual[offset.min(actual.len())..(offset + page).min(actual.len())];
        let theirs = &expected[offset.min(expected.len())..(offset + page).min(expected.len())];
        if ours != theirs {
            let kind = if ours.iter().all(|b| *b == 0) {
                "zeros"
            } else {
                "differs"
            };
            differing.push(format!("{}:{kind}", offset / page + 1));
        }
    }
    let shown: Vec<String> = differing.into_iter().take(16).collect();
    notes.push(format!(
        "pages differing [{}]",
        if shown.is_empty() {
            "none".into()
        } else {
            shown.join(", ")
        }
    ));
    notes.join("; ")
}

fn have(tool: &str) -> bool {
    Command::new("sh")
        .args(["-c", &format!("command -v {tool}")])
        .output()
        .is_ok_and(|o| o.status.success())
}

/// Run a tool in `cwd`; its stdout, or a failure with what it said.
pub fn run_tool(args: &[&str], cwd: &Path) -> Result<String> {
    let output = sys!(
        Command::new(args[0])
            .args(&args[1..])
            .current_dir(cwd)
            .output()
    )?;
    if !output.status.success() {
        let detail = if output.stderr.is_empty() {
            &output.stdout
        } else {
            &output.stderr
        };
        bail!(
            "{} failed in {}: {}",
            args.join(" "),
            cwd.display(),
            String::from_utf8_lossy(detail).trim()
        );
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Real tools, because they combine syscalls in ways a matrix will not.
///
/// Each of these has broken on a network filesystem before: the editor save
/// dance (write temp, fsync, rename over), git's lock files and many small
/// objects, tar's metadata restore, sqlite's journal and locking.
pub fn application_workloads(ctx: &mut Ctx) -> Result<()> {
    let workloads = ctx.path("workloads");
    sys!(fs::create_dir(&workloads))?;

    // The atomic-save cycle every editor performs, repeated so a stale inode
    // or a mishandled replace shows up rather than passing once by luck.
    let document = workloads.join("document.txt");
    for revision in 0..5 {
        let temporary = workloads.join(format!(".document.txt.{revision}.tmp"));
        let payload = format!("revision {revision}\n").repeat(128);
        write_durable(&temporary, payload.as_bytes())?;
        sys!(fs::rename(&temporary, &document))?;
        check!(
            read(&document)? == payload.as_bytes(),
            "an atomic save lost revision {revision}"
        );
    }
    let saved = read(&document)?;
    ctx.record("atomic_save.bytes", bytes_value(&saved));

    // tar restores mode and mtime on extract; a filesystem that refuses either
    // makes every extraction fail loudly.
    let tree = workloads.join("tree");
    sys!(fs::create_dir_all(tree.join("nested")))?;
    write_durable(&tree.join("nested/leaf"), &b"leaf".repeat(512))?;
    write_durable(&tree.join("top"), b"top")?;
    if have("tar") {
        run_tool(&["tar", "-cf", "tree.tar", "tree"], &workloads)?;
        let extracted = workloads.join("extracted");
        sys!(fs::create_dir(&extracted))?;
        run_tool(&["tar", "-xpf", "../tree.tar"], &extracted)?;
        check!(
            read(&extracted.join("tree/nested/leaf"))? == b"leaf".repeat(512),
            "tar extraction produced the wrong bytes"
        );
        let size = sys!(fs::symlink_metadata(extracted.join("tree/nested/leaf")))?.len();
        ctx.record("tar.leaf_size", size);
    } else {
        ctx.note("tar", "not installed");
    }

    // sqlite exercises locking, journal creation and unlink, and fsync ordering.
    let database = workloads.join("workload.db");
    let mut step = "open";
    let result = (|| -> rusqlite::Result<i64> {
        let mut connection = rusqlite::Connection::open(&database)?;
        step = "create table";
        sqlite_create(&connection)?;
        step = "insert";
        sqlite_insert(&mut connection)?;
        step = "checkpoint";
        let _ = connection.query_row("PRAGMA wal_checkpoint(TRUNCATE)", (), |_| Ok(()));
        step = "count";
        connection.query_row("SELECT COUNT(*) FROM rows", (), |row| row.get(0))
    })();
    let count = match result {
        Ok(count) => count,
        Err(error) => bail!(
            "sqlite failed at {step}: {error}; {}",
            sqlite_diagnosis(&database)
        ),
    };
    check!(count == 500, "sqlite lost rows: {count}");
    ctx.record("sqlite.rows", count);
    let integrity: String = sys!(
        rusqlite::Connection::open(&database).and_then(|c| c.query_row(
            "PRAGMA integrity_check",
            (),
            |row| row.get(0)
        ))
    )?;
    check!(
        integrity == "ok",
        "the sqlite integrity check failed after reopening: {integrity}"
    );
    ctx.record("sqlite.integrity", "ok");

    if have("git") {
        let repo = workloads.join("repository");
        sys!(fs::create_dir(&repo))?;
        run_tool(&["git", "init", "--quiet", "."], &repo)?;
        run_tool(
            &["git", "config", "user.email", "acceptance@example.invalid"],
            &repo,
        )?;
        run_tool(&["git", "config", "user.name", "pdfs acceptance"], &repo)?;
        run_tool(&["git", "config", "commit.gpgsign", "false"], &repo)?;
        for index in 0..3 {
            write_durable(
                &repo.join(format!("file-{index}")),
                format!("content {index}\n").repeat(64).as_bytes(),
            )?;
            run_tool(&["git", "add", "-A"], &repo)?;
            run_tool(
                &["git", "commit", "--quiet", "-m", &format!("commit {index}")],
                &repo,
            )?;
        }
        let status = run_tool(&["git", "status", "--porcelain"], &repo)?;
        check!(
            status.trim().is_empty(),
            "git saw a dirty tree after committing: {status:?}"
        );
        run_tool(&["git", "fsck", "--no-progress"], &repo)?;
        ctx.record("git.clean_status", true);
    } else {
        ctx.note("git", "not installed");
    }

    if have("rsync") {
        let mirror = workloads.join("rsync-mirror");
        sys!(fs::create_dir(&mirror))?;
        run_tool(&["rsync", "-a", "tree/", "rsync-mirror/"], &workloads)?;
        check!(
            read(&mirror.join("nested/leaf"))? == b"leaf".repeat(512),
            "rsync mirrored the wrong bytes"
        );
        let size = sys!(fs::symlink_metadata(mirror.join("nested/leaf")))?.len();
        ctx.record("rsync.leaf_size", size);
    } else {
        ctx.note("rsync", "not installed");
    }
    Ok(())
}

/// Sizes on either side of every boundary the stack has.
///
/// The kernel moves 4 KiB pages, FUSE 128 KiB requests, and Drive 4 MiB
/// blocks. An off-by-one at any of them truncates, pads or shifts a file by
/// one byte, and only a file of exactly that size shows it.
pub fn block_boundaries_and_overwrites(ctx: &mut Ctx) -> Result<()> {
    let root = ctx.path("boundaries");
    sys!(fs::create_dir(&root))?;
    let sizes = [
        0,
        1,
        4095,
        4096,
        4097,
        131_071,
        131_072,
        131_073,
        BLOCK - 1,
        BLOCK,
        BLOCK + 1,
        2 * BLOCK + 3,
    ];
    let content = |size: usize| pattern(size, &format!("size-{size}"));
    for size in sizes {
        write_durable(&root.join(format!("size-{size}")), &content(size))?;
    }
    let mut reported_sizes = Vec::new();
    for size in sizes {
        let path = root.join(format!("size-{size}"));
        let reported = sys!(fs::symlink_metadata(&path))?.len();
        check!(
            reported == size as u64,
            "a {size}-byte file reports {reported} bytes"
        );
        check_bytes(&read(&path)?, &content(size), &format!("{size}-byte file"))?;
        reported_sizes.push(reported);
    }
    ctx.record("sizes", serde_json::json!(reported_sizes));

    // Overwrites that change how many blocks a file has, in both directions.
    let path = root.join("reshaped");
    write_durable(&path, &pattern(2 * BLOCK + 3, "reshaped"))?;
    let mut model = pattern(BLOCK + 7, "shorter");
    write_durable(&path, &model)?;
    check_bytes(&read(&path)?, &model, "an overwrite with fewer blocks")?;
    {
        let file = sys!(sys::open(&path, libc::O_RDWR, 0))?;
        let straddle = pattern(8192, "straddle");
        sys!(pwrite_all(&file, &straddle, (BLOCK - 4096) as u64))?;
        // Past the end of the shorter file: the write grows it.
        let end = (BLOCK + 4096).min(model.len());
        model.splice(BLOCK - 4096..end, straddle);
        let tail = pattern(BLOCK, "tail");
        sys!(pwrite_all(&file, &tail, model.len() as u64))?;
        model.extend_from_slice(&tail);
        // Back to exactly one block, then past the end, leaving a hole.
        sys!(file.set_len(BLOCK as u64))?;
        model.truncate(BLOCK);
        sys!(pwrite_all(&file, b"after-hole", (BLOCK + 10) as u64))?;
        model.extend_from_slice(&[0u8; 10]);
        model.extend_from_slice(b"after-hole");
        sys!(file.sync_all())?;
    }
    check!(
        sys!(fs::symlink_metadata(&path))?.len() == model.len() as u64,
        "block-crossing edits left the wrong size"
    );
    check_bytes(
        &read(&path)?,
        &model,
        "block-crossing edits after reopening",
    )?;
    ctx.record("reshaped.digest", sha256_hex(&model));

    // Until the queue drains, reads come from the staged copy. What reached
    // Drive is only visible after it has, so read everything again from there.
    if let Some(daemon) = ctx.daemon.clone().filter(|_| ctx.is_live()) {
        daemon.wait_for_queue()?;
        for size in sizes {
            let path = root.join(format!("size-{size}"));
            check!(
                sys!(fs::symlink_metadata(&path))?.len() == size as u64,
                "a {size}-byte file changed size on upload"
            );
            check_bytes(
                &read(&path)?,
                &content(size),
                &format!("uploaded {size}-byte file"),
            )?;
        }
        check_bytes(
            &read(&root.join("reshaped"))?,
            &model,
            "uploaded block-crossing edits",
        )?;
    }
    Ok(())
}

pub const UNUSUAL_NAMES: &[&str] = &[
    " leading space",
    "trailing space ",
    "trailing dot.",
    "...",
    "-starts-with-dash",
    "#hash & ampersand",
    "percent%20encoded",
    "semi;colon,comma",
    "quote's \"double\"",
    "back\\slash",
    "colon:star*question?",
    "<angle>|pipe",
    "tab\there",
    "new\nline",
    "emoji 📁🗂️",
    "zero\u{200b}width",
    "rtl\u{202e}override",
    "cjk 文件夹",
    "latin ñ ü ß",
    "nfc-\u{e9}",
    "nfd-e\u{301}",
];

fn unusual_names() -> Vec<String> {
    // The longest name a name may be, then 127 two-byte characters: 254
    // bytes, one under the limit.
    let mut names = vec!["a".repeat(255), "é".repeat(127)];
    names.extend(UNUSUAL_NAMES.iter().map(|s| (*s).to_owned()));
    names
}

/// Every byte sequence Linux allows in a name must survive a round trip.
///
/// Drive's own clients refuse some of these (Windows forbids `:*?"<>|`, macOS
/// normalizes Unicode), but a Linux program may create any of them, and one
/// that is silently renamed or dropped loses the file for that program.
pub fn unusual_names_case(ctx: &mut Ctx) -> Result<()> {
    let root = ctx.path("names");
    sys!(fs::create_dir(&root))?;
    let names = unusual_names();
    check!(
        names[0].len() == 255,
        "the long name is {} bytes",
        names[0].len()
    );
    for name in &names {
        write_durable(&root.join(name), name.as_bytes())?;
    }
    let spaced = root.join(" spaced dir ");
    sys!(fs::create_dir(&spaced))?;
    write_durable(&spaced.join("child"), b"child")?;
    let mut listed = list(&root)?;
    let missing: Vec<&String> = names.iter().filter(|n| !listed.contains(n)).collect();
    check!(
        missing.is_empty(),
        "names missing from readdir: {missing:?}"
    );
    for name in &names {
        check_bytes(
            &read(&root.join(name))?,
            name.as_bytes(),
            &format!("contents of {name:?}"),
        )?;
    }
    check_bytes(
        &read(&spaced.join("child"))?,
        b"child",
        "the child of a spaced directory",
    )?;
    for (index, name) in names.iter().enumerate() {
        sys!(fs::rename(
            root.join(name),
            root.join(format!("renamed-{index}"))
        ))?;
        sys!(fs::rename(
            root.join(format!("renamed-{index}")),
            root.join(name)
        ))?;
    }
    let mut again = list(&root)?;
    listed.sort();
    again.sort();
    check!(
        again == listed,
        "renaming names away and back changed the listing"
    );

    write_durable(&root.join("Case-Only.txt"), b"case")?;
    sys!(fs::rename(
        root.join("Case-Only.txt"),
        root.join("case-only.txt")
    ))?;
    let after = list(&root)?;
    check!(
        after.iter().any(|n| n == "case-only.txt") && !after.iter().any(|n| n == "Case-Only.txt"),
        "a case-only rename did not stick"
    );
    check_bytes(
        &read(&root.join("case-only.txt"))?,
        b"case",
        "a case-only rename",
    )?;
    let mut sorted = after;
    sorted.sort();
    ctx.record("names", serde_json::json!(sorted));
    Ok(())
}

pub fn deep_tree(ctx: &mut Ctx) -> Result<()> {
    let root = ctx.path("deep-tree");
    let deep = root.join("deep");
    let relative: std::path::PathBuf = (0..24).map(|level| format!("level-{level:02}")).collect();
    let leaf = deep.join(&relative);
    sys!(fs::create_dir_all(&leaf))?;
    write_durable(&leaf.join("leaf.txt"), b"deep leaf")?;
    sys!(fs::rename(&deep, root.join("deep-renamed")))?;
    let moved = root.join("deep-renamed").join(&relative);
    check_bytes(
        &read(&moved.join("leaf.txt"))?,
        b"deep leaf",
        "a leaf 24 levels down after renaming the top",
    )?;
    sys!(fs::remove_dir_all(&root))?;
    check!(!root.exists(), "rm -rf left the tree behind");
    check!(
        !list(&ctx.root)?.contains(&"deep-tree".to_owned()),
        "rm -rf left the tree in readdir"
    );
    Ok(())
}

/// More entries than one readdir reply holds, created and removed in parallel.
///
/// The kernel serializes creates and unlinks within one directory, so the
/// threads only overlap the parts outside that lock. The per-create time is
/// noted: online, each create is a round trip to the server.
pub fn wide_directory(ctx: &mut Ctx) -> Result<()> {
    let root = ctx.path("wide");
    sys!(fs::create_dir(&root))?;
    let names: Vec<String> = (0..128).map(|i| format!("entry-{i:04}.txt")).collect();
    let started = Instant::now();
    parallel(&names, 8, |name| {
        write_durable(&root.join(name), name.as_bytes())
    })?;
    ctx.note(
        "wide.create_ms",
        (started.elapsed().as_millis() / names.len() as u128) as u64,
    );
    let mut listed = list(&root)?;
    listed.sort();
    check!(
        listed == names,
        "a {}-entry directory lists {} entries",
        names.len(),
        listed.len()
    );
    let wrong: Vec<&String> = names
        .iter()
        .filter(|n| fs::metadata(root.join(n)).map_or(true, |m| m.len() != n.len() as u64))
        .take(10)
        .collect();
    check!(
        wrong.is_empty(),
        "wrong sizes in a wide directory: {wrong:?}"
    );
    for name in names.iter().step_by(17) {
        check_bytes(
            &read(&root.join(name))?,
            name.as_bytes(),
            &format!("wide entry {name}"),
        )?;
    }
    let half = names.len() / 2;
    parallel(&names[..half], 8, |name| {
        Ok(sys!(fs::remove_file(root.join(name)))?)
    })?;
    let mut left = list(&root)?;
    left.sort();
    check!(
        left == names[half..],
        "concurrent unlinks left the wrong entries"
    );
    ctx.record("wide.count", listed.len());
    sys!(fs::remove_dir_all(&root))?;
    check!(!root.exists(), "rm -rf left the directory behind");
    check!(
        !list(&ctx.root)?.contains(&"wide".to_owned()),
        "rm -rf left the directory in readdir"
    );
    Ok(())
}

/// Run `work` over `items` on `threads` threads; the first error, if any.
pub fn parallel<T: Sync>(
    items: &[T],
    threads: usize,
    work: impl Fn(&T) -> Result<()> + Sync,
) -> Result<()> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| -> Result<()> {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| -> Result<()> {
                    loop {
                        let index = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(item) = items.get(index) else {
                            return Ok(());
                        };
                        work(item)?;
                    }
                })
            })
            .collect();
        for handle in handles {
            handle
                .join()
                .map_err(|_| anyhow::anyhow!("a worker thread panicked"))??;
        }
        Ok(())
    })
}

/// The rename sequences programs actually use, not just single renames.
pub fn rename_patterns(ctx: &mut Ctx) -> Result<()> {
    let root = ctx.path("renames");
    sys!(fs::create_dir(&root))?;
    let (first, second, spare) = (
        root.join("a.txt"),
        root.join("b.txt"),
        root.join("swap.tmp"),
    );
    write_durable(&first, b"alpha")?;
    write_durable(&second, b"beta")?;
    sys!(fs::rename(&first, &spare))?;
    sys!(fs::rename(&second, &first))?;
    sys!(fs::rename(&spare, &second))?;
    check!(
        read(&first)? == b"beta" && read(&second)? == b"alpha",
        "a three-way swap mixed up contents"
    );

    write_durable(&root.join("chain-0"), b"chain")?;
    for step in 1..6 {
        sys!(fs::rename(
            root.join(format!("chain-{}", step - 1)),
            root.join(format!("chain-{step}"))
        ))?;
    }
    let chain: Vec<String> = list(&root)?
        .into_iter()
        .filter(|n| n.starts_with("chain"))
        .collect();
    check!(chain == ["chain-5"], "a rename chain left {chain:?}");
    check_bytes(
        &read(&root.join("chain-5"))?,
        b"chain",
        "the end of a rename chain",
    )?;

    // Log rotation: rename away and recreate the name straight after.
    let log = root.join("app.log");
    write_durable(&log, b"first generation\n")?;
    sys!(fs::rename(&log, root.join("app.log.1")))?;
    write_durable(&log, b"second generation\n")?;
    check_bytes(
        &read(&root.join("app.log.1"))?,
        b"first generation\n",
        "the rotated log",
    )?;
    check_bytes(&read(&log)?, b"second generation\n", "the recreated log")?;

    // Replacing a file must not change what an already open reader sees.
    let target = root.join("replaced.txt");
    write_durable(&target, b"old contents")?;
    {
        let reader = sys!(File::open(&target))?;
        write_durable(&root.join("replacement.tmp"), b"new contents!")?;
        sys!(fs::rename(root.join("replacement.tmp"), &target))?;
        check_bytes(
            &sys!(pread(&reader, 64, 0))?,
            b"old contents",
            "an open reader after its file was replaced",
        )?;
    }
    check_bytes(&read(&target)?, b"new contents!", "the replacement")?;

    sys!(fs::create_dir(root.join("a-dir")))?;
    expect_errno(
        &[libc::EISDIR],
        || fs::rename(&first, root.join("a-dir")),
        "rename(file over directory)",
    )?;
    expect_errno(
        &[libc::ENOTDIR],
        || fs::rename(root.join("a-dir"), &first),
        "rename(directory over file)",
    )?;
    expect_errno(
        &[libc::ENOENT],
        || fs::rename(&first, root.join("missing/a.txt")),
        "rename(into a missing directory)",
    )?;

    sys!(fs::create_dir(root.join("left")))?;
    sys!(fs::create_dir(root.join("right")))?;
    write_durable(&root.join("left/payload"), b"travels")?;
    sys!(fs::rename(root.join("left"), root.join("right/left")))?;
    sys!(fs::rename(root.join("right/left"), root.join("left")))?;
    check_bytes(
        &read(&root.join("left/payload"))?,
        b"travels",
        "a directory moved out and back",
    )?;
    let mut listing = list(&root)?;
    listing.sort();
    ctx.record("listing", serde_json::json!(listing));
    Ok(())
}

/// What one handle writes, every other handle and every later open sees.
pub fn handle_coherency(ctx: &mut Ctx) -> Result<()> {
    let path = ctx.path("coherent");
    write_durable(&path, b"")?;
    {
        let writer = sys!(sys::open(&path, libc::O_WRONLY, 0))?;
        let reader = sys!(File::open(&path))?;
        sys!(pwrite_all(&writer, b"visible without fsync", 0))?;
        check_bytes(
            &sys!(pread(&reader, 64, 0))?,
            b"visible without fsync",
            "a second handle before fsync",
        )?;
    }

    let log = ctx.path("appenders");
    write_durable(&log, b"")?;
    {
        let mut handles = [
            sys!(sys::open(&log, libc::O_WRONLY | libc::O_APPEND, 0))?,
            sys!(sys::open(&log, libc::O_WRONLY | libc::O_APPEND, 0))?,
        ];
        for index in 0..50 {
            sys!(std::io::Write::write_all(
                &mut handles[index % 2],
                format!("record {index:02}\n").as_bytes()
            ))?;
        }
    }
    let text = String::from_utf8(read(&log)?)?;
    let lines: Vec<&str> = text.lines().collect();
    let want: Vec<String> = (0..50).map(|i| format!("record {i:02}")).collect();
    check!(lines == want, "two O_APPEND handles overwrote each other");
    ctx.record("appenders.lines", lines.len());

    // Rewrite and reread in a tight loop: a stale page cache or attribute
    // cache serves the previous generation, or the previous generation's size.
    let churn = ctx.path("churn");
    for generation in 0..30 {
        let payload = pattern(1000 + generation * 37, &format!("generation-{generation}"));
        write_durable(&churn, &payload)?;
        check!(
            sys!(fs::symlink_metadata(&churn))?.len() == payload.len() as u64,
            "generation {generation}: a stale size"
        );
        check_bytes(
            &read(&churn)?,
            &payload,
            &format!("generation {generation} after close and reopen"),
        )?;
    }

    let shrink = ctx.path("shrink-under-reader");
    write_durable(&shrink, &[b'x'; 8192])?;
    let reader = sys!(File::open(&shrink))?;
    sys!(truncate(&shrink, 100))?;
    check!(
        sys!(reader.metadata())?.size() == 100,
        "an open handle missed a truncate by path"
    );
    check_bytes(
        &sys!(pread(&reader, 8192, 0))?,
        &[b'x'; 100],
        "an open handle read past a truncate",
    )?;
    Ok(())
}

fn env_float(name: &str, default: f64) -> f64 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

/// Measured, printed, and held to floors a working mount clears easily.
///
/// The floors catch a pathological slowdown (a server round trip per write, a
/// re-download per read), not a slow link. Writes land in local staging and
/// reads of just-written data come from the cache, so neither should depend
/// on the network. `PDFS_ACCEPTANCE_MIN_MIBPS` and `PDFS_ACCEPTANCE_MIN_OPS`
/// move the floors; 0 turns one off. Metadata has a lower default floor on a
/// FUSE target, where a create with `local_first` off waits for Drive.
pub fn throughput(ctx: &mut Ctx) -> Result<()> {
    let min_rate = env_float("PDFS_ACCEPTANCE_MIN_MIBPS", 10.0);
    let min_ops = env_float(
        "PDFS_ACCEPTANCE_MIN_OPS",
        if ctx.is_fuse() { 3.0 } else { 20.0 },
    );
    let root = ctx.path("throughput");
    sys!(fs::create_dir(&root))?;
    let chunk = pattern(MIB, "throughput");
    const TOTAL: usize = 64;

    let path = root.join("sequential.bin");
    let started = Instant::now();
    {
        let mut file = sys!(sys::open(
            &path,
            libc::O_CREAT | libc::O_WRONLY | libc::O_TRUNC,
            0o600
        ))?;
        for _ in 0..TOTAL {
            sys!(std::io::Write::write_all(&mut file, &chunk))?;
        }
        sys!(file.sync_all())?;
    }
    let write_rate = TOTAL as f64 / started.elapsed().as_secs_f64().max(1e-6);

    // Hashed after the clock stops: in a debug build SHA-256 is slower than
    // any filesystem, and the rate is the filesystem's.
    let started = Instant::now();
    let mut back = Vec::with_capacity(TOTAL * MIB);
    {
        let mut file = sys!(File::open(&path))?;
        sys!(std::io::Read::read_to_end(&mut file, &mut back))?;
    }
    let read_rate = TOTAL as f64 / started.elapsed().as_secs_f64().max(1e-6);
    check!(
        Sha256::digest(&back)[..] == Sha256::digest(chunk.repeat(TOTAL))[..],
        "the 64 MiB file read back wrong"
    );

    // Many small writes: one upload per write, or a lock held across each,
    // shows up here long before it shows up in a large copy.
    let small = root.join("small-writes.bin");
    let started = Instant::now();
    {
        let mut file = sys!(sys::open(
            &small,
            libc::O_CREAT | libc::O_WRONLY | libc::O_TRUNC,
            0o600
        ))?;
        for piece in chunk.chunks(4096) {
            sys!(std::io::Write::write_all(&mut file, piece))?;
        }
    }
    let small_rate = 1.0 / started.elapsed().as_secs_f64().max(1e-6);
    check_bytes(&read(&small)?, &chunk, "1 MiB written 4 KiB at a time")?;

    let started = Instant::now();
    let names: Vec<_> = (0..100)
        .map(|i| root.join(format!("meta-{i:03}")))
        .collect();
    for name in &names {
        write_durable(name, b"m")?;
    }
    for name in &names {
        sys!(fs::symlink_metadata(name))?;
    }
    list(&root)?;
    for name in &names {
        sys!(fs::remove_file(name))?;
    }
    let ops_rate = (3 * names.len() + 1) as f64 / started.elapsed().as_secs_f64().max(1e-6);

    ctx.info(format!(
        "write {write_rate:.0} MiB/s, read {read_rate:.0} MiB/s, 4 KiB writes {small_rate:.1} MiB/s, metadata {ops_rate:.0} ops/s"
    ));
    let round = |v: f64, places: i32| (v * 10f64.powi(places)).round() / 10f64.powi(places);
    ctx.note("write_mibps", round(write_rate, 1));
    ctx.note("read_mibps", round(read_rate, 1));
    ctx.note("small_write_mibps", round(small_rate, 2));
    ctx.note("metadata_ops", round(ops_rate, 1));
    for (label, rate, floor) in [
        ("sequential write", write_rate, min_rate),
        ("sequential read", read_rate, min_rate),
        ("4 KiB writes", small_rate, min_rate / 10.0),
    ] {
        check!(
            floor == 0.0 || rate >= floor,
            "{label} ran at {rate:.1} MiB/s, under the {floor} MiB/s floor"
        );
    }
    check!(
        min_ops == 0.0 || ops_rate >= min_ops,
        "metadata ran at {ops_rate:.1} ops/s, under the {min_ops} floor"
    );
    ctx.record("within_floors", true);
    Ok(())
}
