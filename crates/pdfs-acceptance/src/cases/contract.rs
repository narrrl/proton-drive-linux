//! The filesystem API contract: what an ordinary program expects of a filesystem.
//!
//! Each case runs on the reference directory first, and every Drive view is
//! then compared with what it recorded there.

use std::fs::{self, File};
use std::os::unix::fs::{FileExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::case::{Ctx, bytes_value};
use crate::sys::{
    self, FALLOC_FL_KEEP_SIZE, FALLOC_FL_PUNCH_HOLE, RENAME_EXCHANGE, RENAME_NOREPLACE,
};
use crate::util::{
    check_bytes, clean_and, expect_errno, pattern, pread, pwrite_all, read, sha256_hex,
    write_durable,
};

const O_RW_CREATE: i32 = libc::O_CREAT | libc::O_RDWR;

pub fn create_flags(ctx: &mut Ctx) -> Result<()> {
    let path = ctx.path("flags");
    let file = sys!(sys::open(
        &path,
        libc::O_CREAT | libc::O_EXCL | libc::O_RDWR,
        0o600
    ))?;
    sys!(pwrite_all(&file, b"abcdef", 0))?;
    drop(file);
    expect_errno(
        &[libc::EEXIST],
        || sys::open(&path, libc::O_CREAT | libc::O_EXCL | libc::O_RDONLY, 0o600),
        "O_EXCL",
    )?;
    let mut file = sys!(sys::open(&path, libc::O_WRONLY | libc::O_APPEND, 0))?;
    sys!(sys::lseek(&file, 0, libc::SEEK_SET))?;
    sys!(std::io::Write::write_all(&mut file, b"++"))?;
    drop(file);
    check!(read(&path)? == b"abcdef++", "O_APPEND ignored");
    let bytes = read(&path)?;
    ctx.record("append", bytes_value(&bytes));
    drop(sys!(sys::open(&path, libc::O_WRONLY | libc::O_TRUNC, 0))?);
    check!(
        sys!(fs::metadata(&path))?.len() == 0,
        "O_TRUNC did not truncate"
    );
    ctx.stat("truncated", &path)?;
    Ok(())
}

pub fn positioned_and_vectored_io(ctx: &mut Ctx) -> Result<()> {
    let path = ctx.path("positioned.bin");
    let base: Vec<u8> = (0..=255u8).cycle().take(256 * 32768).collect();
    write_durable(&path, &base)?;
    {
        let file = sys!(sys::open(&path, libc::O_RDWR, 0))?;
        check!(
            sys!(pread(&file, 19, 4093))? == base[4093..4112],
            "pread returned the wrong range"
        );
        check!(
            sys!(file.write_at(b"boundary-write", 4093))? == 14,
            "short pwrite"
        );
        check!(
            sys!(sys::pwritev(&file, &[b"vector-", b"write"], 65531))? == 12,
            "short pwritev"
        );
        let (mut a, mut b) = ([0u8; 7], [0u8; 5]);
        check!(
            sys!(sys::preadv(&file, &mut [&mut a, &mut b], 65531))? == 12,
            "short preadv"
        );
        check!(
            [&a[..], &b[..]].concat() == b"vector-write",
            "preadv data mismatch"
        );
        sys!(sys::fdatasync(&file))?;
    }
    let mut expected = base;
    expected[4093..4107].copy_from_slice(b"boundary-write");
    expected[65531..65543].copy_from_slice(b"vector-write");
    let got = read(&path)?;
    check!(
        got == expected,
        "a positioned write damaged the bytes around it"
    );
    let digest = sha256_hex(&got);
    ctx.record("digest", digest.clone());
    ctx.stat("file", &path)?;
    ctx.info(format!("sha256 {digest}"));
    Ok(())
}

pub fn resize_and_sparse_io(ctx: &mut Ctx) -> Result<()> {
    let path = ctx.path("resize");
    write_durable(&path, b"0123456789")?;
    sys!(truncate(&path, 4))?;
    check!(read(&path)? == b"0123", "a shrink did not keep the prefix");
    sys!(truncate(&path, 8193))?;
    let data = read(&path)?;
    check!(
        &data[..4] == b"0123" && data[4..].iter().all(|b| *b == 0) && data.len() == 8193,
        "the grown range is not zero-filled"
    );
    ctx.record("grown.digest", sha256_hex(&data));

    let sparse = ctx.path("sparse");
    let tail_at = 8 * 1024 * 1024 + 17;
    {
        let file = sys!(sys::open(&sparse, O_RW_CREATE, 0o600))?;
        sys!(pwrite_all(&file, b"head", 0))?;
        sys!(pwrite_all(&file, b"tail", tail_at))?;
        sys!(file.sync_all())?;
    }
    let size = sys!(fs::metadata(&sparse))?.len();
    check!(size == tail_at + 4, "sparse size mismatch: {size}");
    {
        let file = sys!(File::open(&sparse))?;
        check!(
            sys!(pread(&file, 8, 4))? == [0u8; 8],
            "the sparse hole is not zero-filled"
        );
        check!(
            sys!(pread(&file, 4, tail_at))? == b"tail",
            "the sparse tail is missing"
        );
        check!(
            sys!(pread(&file, 1, size + 4096))?.is_empty(),
            "a read beyond EOF is not empty"
        );
    }
    ctx.stat("sparse", &sparse)?;
    Ok(())
}

pub fn truncate(path: &Path, len: u64) -> std::io::Result<()> {
    fs::OpenOptions::new().write(true).open(path)?.set_len(len)
}

pub fn mmap_and_copy_paths(ctx: &mut Ctx) -> Result<()> {
    let source = ctx.path("mapped");
    let mut data: Vec<u8> = b"mmap-and-sendfile\0"
        .iter()
        .copied()
        .cycle()
        .take(1024 * 1024)
        .collect();
    write_durable(&source, &data)?;
    {
        let file = sys!(sys::open(&source, libc::O_RDWR, 0))?;
        let mut mapping = sys!(sys::Mapping::shared(&file, data.len()))?;
        mapping.as_mut()[4091..4107].copy_from_slice(b"mapped-boundary!");
        sys!(mapping.flush())?;
        drop(mapping);
        sys!(file.sync_all())?;
    }
    data[4091..4107].copy_from_slice(b"mapped-boundary!");
    check!(
        read(&source)? == data,
        "a shared mmap write did not read back"
    );

    let target = ctx.path("sendfile-copy");
    {
        let input = sys!(File::open(&source))?;
        let out = sys!(sys::open(
            &target,
            libc::O_CREAT | libc::O_WRONLY | libc::O_TRUNC,
            0o600
        ))?;
        let mut offset = 0i64;
        while (offset as usize) < data.len() {
            let left = data.len() - offset as usize;
            let count = sys!(sys::sendfile(&out, &input, &mut offset, left))?;
            check!(count > 0, "sendfile made no progress");
        }
        sys!(out.sync_all())?;
    }
    check!(read(&target)? == data, "the sendfile copy differs");
    let digest = sha256_hex(&read(&target)?);
    ctx.record("digest", digest);

    // coreutils reaches for copy_file_range before read/write, so a filesystem
    // that neither implements it nor refuses it cleanly breaks plain `cp`.
    let ranged = ctx.path("copy-file-range");
    let input = sys!(File::open(&source))?;
    let out = sys!(sys::open(
        &ranged,
        libc::O_CREAT | libc::O_WRONLY | libc::O_TRUNC,
        0o600
    ))?;
    let len = data.len();
    let copied = ctx.probe_allowing("copy_file_range", &clean_and(&[libc::EXDEV]), || {
        sys::copy_file_range_at_position(&input, &out, len)
    })?;
    drop((input, out));
    if let Some(count) = copied.value
        && count > 0
    {
        check!(
            read(&ranged)?[..count] == data[..count],
            "copy_file_range produced the wrong bytes"
        );
    }
    Ok(())
}

/// `copy_file_range` until `count` bytes moved or the source ran out.
///
/// Returns how many bytes moved, or None when the first call was refused
/// cleanly. The mount copies at most 16 MiB a call, and `cp` loops the same
/// way, so a large copy reaches it as several calls with growing offsets.
fn copy_range(
    ctx: &mut Ctx,
    key: &str,
    input: &File,
    out: &File,
    count: usize,
    offset_in: u64,
    offset_out: u64,
) -> Result<Option<usize>> {
    let first = ctx.probe_allowing(key, &clean_and(&[libc::EXDEV]), || {
        sys::copy_file_range(input, offset_in, out, offset_out, count)
    })?;
    let Some(mut step) = first.value else {
        return Ok(None);
    };
    let mut moved = 0;
    let mut calls = 1;
    while step > 0 && moved + step < count {
        moved += step;
        step = sys!(sys::copy_file_range(
            input,
            offset_in + moved as u64,
            out,
            offset_out + moved as u64,
            count - moved
        ))?;
        calls += 1;
    }
    ctx.note(&format!("{key}.calls"), calls);
    Ok(Some(moved + step))
}

/// `copy_file_range` beyond the first call, at offsets, and from an open file.
///
/// The mount answers the call from bytes this machine already has: the write
/// handle's scratch, a pending upload, or the cache. Each answer is a write
/// into the destination, so it has to land exactly where the offsets say, fill
/// a gap past the end with zeros, and survive the upload.
pub fn copy_file_range_ranges(ctx: &mut Ctx) -> Result<()> {
    let big = pattern(17 * 1024 * 1024 + 4099, "cfr-big");
    let source = ctx.path("cfr-source.bin");
    write_durable(&source, &big)?;

    let copy = |ctx: &mut Ctx,
                key: &str,
                src: &Path,
                dst: &Path,
                count: usize,
                off_in: u64,
                off_out: u64|
     -> Result<Option<usize>> {
        let input = sys!(File::open(src))?;
        let out = sys!(sys::open(dst, libc::O_CREAT | libc::O_WRONLY, 0o600))?;
        let moved = copy_range(ctx, key, &input, &out, count, off_in, off_out)?;
        sys!(out.sync_all())?;
        Ok(moved)
    };
    let mut expected: Vec<(PathBuf, Vec<u8>)> = Vec::new();

    let whole = ctx.path("cfr-whole.bin");
    if let Some(moved) = copy(ctx, "whole", &source, &whole, big.len(), 0, 0)? {
        check!(
            moved == big.len(),
            "whole: copy_file_range moved {moved} bytes, expected {}",
            big.len()
        );
        expected.push((whole, big.clone()));
    }

    // Into the middle of a file that exists, and past the end of another.
    let middle = ctx.path("cfr-middle.bin");
    let base = pattern(300_000, "cfr-base");
    write_durable(&middle, &base)?;
    if let Some(moved) = copy(ctx, "middle", &source, &middle, 100_000, 5_000_000, 123_457)? {
        check!(
            moved == 100_000,
            "middle: copy_file_range moved {moved} bytes, expected 100000"
        );
        let want = [
            &base[..123_457],
            &big[5_000_000..5_100_000],
            &base[223_457..],
        ]
        .concat();
        expected.push((middle, want));
    }
    let gap = ctx.path("cfr-gap.bin");
    write_durable(&gap, b"head")?;
    if let Some(moved) = copy(ctx, "gap", &source, &gap, 70_001, 1, 200_000)? {
        check!(
            moved == 70_001,
            "gap: copy_file_range moved {moved} bytes, expected 70001"
        );
        let want = [&b"head"[..], &vec![0u8; 200_000 - 4], &big[1..70_002]].concat();
        expected.push((gap, want));
    }

    // Past the source's end the copy is short.
    let tail = ctx.path("cfr-tail.bin");
    if let Some(moved) = copy(
        ctx,
        "tail",
        &source,
        &tail,
        10_000,
        (big.len() - 99) as u64,
        0,
    )? {
        check!(
            moved == 99,
            "tail: copy_file_range moved {moved} bytes, expected 99"
        );
        expected.push((tail, big[big.len() - 99..].to_vec()));
    }

    // From a file whose last write has not been released yet.
    let unsaved = ctx.path("cfr-unsaved.bin");
    let fresh = pattern(600_001, "cfr-unsaved");
    let into = ctx.path("cfr-from-unsaved.bin");
    let moved = {
        let writer = sys!(sys::open(
            &unsaved,
            libc::O_CREAT | libc::O_RDWR | libc::O_TRUNC,
            0o600
        ))?;
        sys!(pwrite_all(&writer, &fresh, 0))?;
        let moved = copy(ctx, "unsaved", &unsaved, &into, fresh.len(), 0, 0)?;
        drop(writer);
        moved
    };
    if let Some(moved) = moved {
        check!(
            moved == fresh.len(),
            "unsaved: copy_file_range moved {moved} bytes, expected {}",
            fresh.len()
        );
        expected.push((into, fresh));
    }

    let verify = |when: &str| -> Result<()> {
        for (path, data) in &expected {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let size = sys!(fs::symlink_metadata(path))?.len();
            check!(
                size == data.len() as u64,
                "{name} {when}: {size} bytes, expected {}",
                data.len()
            );
            check_bytes(&read(path)?, data, &format!("{name} {when}"))?;
        }
        Ok(())
    };
    verify("right after the copy")?;
    let Some(daemon) = ctx.daemon.clone().filter(|_| ctx.is_live()) else {
        return Ok(());
    };
    daemon.wait_for_queue()?;
    verify("after the upload")?;
    // A server-side copy has a new uid, so nothing of it is cached: reading
    // it reads what Drive holds.
    if super::cli::my_files_root(ctx).is_none() {
        return Ok(());
    }
    let landed = ctx.path("cfr-landed");
    sys!(fs::create_dir(&landed))?;
    daemon.wait_for_queue()?;
    for (path, _) in &expected {
        super::cli::pdfs_copy(&daemon, path, &landed)?;
    }
    for (path, data) in &expected {
        let name = path.file_name().unwrap_or_default();
        check_bytes(
            &read(&landed.join(name))?,
            data,
            &format!("{} as Drive holds it", name.to_string_lossy()),
        )?;
    }
    Ok(())
}

pub fn namespace_and_errors(ctx: &mut Ctx) -> Result<()> {
    let (a, b) = (ctx.path("dir-a"), ctx.path("dir-b"));
    sys!(fs::create_dir(&a))?;
    sys!(fs::create_dir(&b))?;
    sys!(fs::create_dir(a.join("nested")))?;
    write_durable(&a.join("nested/child"), b"child")?;
    write_durable(&ctx.path("source"), b"source")?;
    write_durable(&ctx.path("victim"), b"victim")?;
    sys!(fs::rename(ctx.path("source"), ctx.path("victim")))?;
    check!(
        read(&ctx.path("victim"))? == b"source" && !ctx.path("source").exists(),
        "replace failed"
    );
    sys!(fs::rename(ctx.path("victim"), b.join("moved")))?;
    check!(
        read(&b.join("moved"))? == b"source",
        "a cross-directory move failed"
    );
    check!(
        list(&b)?.contains(&"moved".to_owned()),
        "a cross-directory move is missing from readdir"
    );
    sys!(fs::rename(b.join("moved"), b.join("moved")))?;
    check!(
        read(&b.join("moved"))? == b"source",
        "a same-name rename changed the data"
    );
    let moved = read(&b.join("moved"))?;
    ctx.record("moved.bytes", bytes_value(&moved));

    expect_errno(
        &[libc::ENOTEMPTY, libc::EEXIST],
        || fs::remove_dir(&a),
        "rmdir(non-empty)",
    )?;
    expect_errno(
        &[libc::ENOTDIR],
        || fs::remove_dir(b.join("moved")),
        "rmdir(file)",
    )?;
    expect_errno(
        &[libc::EISDIR, libc::EPERM],
        || fs::remove_file(&a),
        "unlink(directory)",
    )?;
    expect_errno(
        &[libc::EINVAL],
        || fs::rename(&a, a.join("nested/cycle")),
        "directory cycle",
    )?;
    expect_errno(
        &[libc::ENOENT],
        || fs::remove_file(ctx.path("absent")),
        "unlink(absent)",
    )?;
    expect_errno(
        &[libc::ENOENT],
        || fs::rename(ctx.path("absent"), ctx.path("new")),
        "rename(absent)",
    )?;

    let (src, dst) = (ctx.path("empty-src"), ctx.path("empty-dst"));
    sys!(fs::create_dir(&src))?;
    sys!(fs::create_dir(&dst))?;
    sys!(fs::rename(&src, &dst))?;
    check!(
        dst.is_dir() && !src.exists(),
        "replacing an empty directory failed"
    );
    let nonempty = ctx.path("nonempty-dst");
    sys!(fs::create_dir(&nonempty))?;
    write_durable(&nonempty.join("keep"), b"keep")?;
    let replacement = ctx.path("replacement-dir");
    sys!(fs::create_dir(&replacement))?;
    expect_errno(
        &[libc::ENOTEMPTY, libc::EEXIST],
        || fs::rename(&replacement, &nonempty),
        "replace a non-empty dir",
    )?;
    check!(
        read(&nonempty.join("keep"))? == b"keep",
        "a failed replacement damaged the destination"
    );

    // renameat2 flags: git and dpkg use NOREPLACE, and a filesystem that
    // ignores the flag instead of refusing it turns a guarded rename into a
    // clobber.
    let (guard_src, guard_dst) = (ctx.path("guard-src"), ctx.path("guard-dst"));
    write_durable(&guard_src, b"guard-src")?;
    write_durable(&guard_dst, b"guard-dst")?;
    let guarded = ctx.probe_allowing("renameat2.noreplace", &clean_and(&[libc::EEXIST]), || {
        sys::renameat2(&guard_src, &guard_dst, RENAME_NOREPLACE)
    })?;
    check!(
        !guarded.ok(),
        "RENAME_NOREPLACE overwrote an existing destination"
    );
    check!(
        read(&guard_dst)? == b"guard-dst",
        "RENAME_NOREPLACE damaged the destination"
    );
    ctx.probe("renameat2.exchange", || {
        sys::renameat2(&guard_src, &guard_dst, RENAME_EXCHANGE)
    })?;
    Ok(())
}

/// The names in a directory.
pub fn list(dir: &Path) -> Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in sys!(fs::read_dir(dir))? {
        names.push(sys!(entry)?.file_name().to_string_lossy().into_owned());
    }
    Ok(names)
}

pub fn open_lifetime(ctx: &mut Ctx) -> Result<()> {
    let path = ctx.path("open-unlink");
    let data: Vec<u8> = b"held-open\0".repeat(4096);
    write_durable(&path, &data)?;
    let file = sys!(sys::open(&path, libc::O_RDWR, 0))?;
    sys!(fs::remove_file(&path))?;
    check!(!path.exists(), "an unlinked name stays visible");
    check!(
        sys!(pread(&file, data.len(), 0))? == data,
        "an open file lost its data after unlink"
    );
    sys!(pwrite_all(&file, b"still-open", 0))?;
    check!(
        sys!(pread(&file, 10, 0))? == b"still-open",
        "an unlinked open file is not writable"
    );
    drop(file);

    let (old, new) = (ctx.path("open-rename-old"), ctx.path("open-rename-new"));
    write_durable(&old, b"before")?;
    let file = sys!(sys::open(&old, libc::O_RDWR, 0))?;
    sys!(fs::rename(&old, &new))?;
    sys!(pwrite_all(&file, b"after!", 0))?;
    sys!(file.sync_all())?;
    drop(file);
    check!(
        !old.exists() && read(&new)? == b"after!",
        "an open handle did not follow its rename"
    );
    let bytes = read(&new)?;
    ctx.record("renamed.bytes", bytes_value(&bytes));
    Ok(())
}

pub fn names_and_enumeration(ctx: &mut Ctx) -> Result<()> {
    let names = [
        "space name.txt",
        "unicodé-文件",
        ".hidden",
        "trailing.dot.",
        "case",
        "CASE",
    ];
    for (index, name) in names.iter().enumerate() {
        write_durable(&ctx.path(name), format!("name-{index}").as_bytes())?;
    }
    let listed = list(&ctx.root)?;
    for name in names {
        check!(
            listed.iter().any(|l| l == name),
            "enumeration left out the valid name {name:?}"
        );
    }
    for name in &listed {
        sys!(fs::symlink_metadata(ctx.path(name)))?;
    }
    let sensitive = read(&ctx.path("case"))? != read(&ctx.path("CASE"))?;
    ctx.record("case_sensitive", sensitive);
    let mut sorted: Vec<&str> = names.to_vec();
    sorted.sort_unstable();
    ctx.record("names", serde_json::json!(sorted));
    let long = ctx.path("x".repeat(256));
    expect_errno(
        &[libc::ENAMETOOLONG],
        || sys::open(&long, libc::O_CREAT | libc::O_WRONLY, 0o600),
        "overlong name",
    )?;
    Ok(())
}

/// Enumeration must not duplicate or lose entries when the directory moves.
///
/// readdir is served off the dispatch loop, so a pass that re-reads the child
/// list between two kernel-visible offsets can double-report or skip an entry.
/// A lister that sees one name twice deletes it twice.
pub fn readdir_stability(ctx: &mut Ctx) -> Result<()> {
    let dir = ctx.path("readdir-churn");
    sys!(fs::create_dir(&dir))?;
    let stable: Vec<String> = (0..64).map(|i| format!("stable-{i:03}")).collect();
    for name in &stable {
        write_durable(&dir.join(name), b"x")?;
    }
    let mut seen = Vec::new();
    let mut created = Vec::new();
    for (position, entry) in sys!(fs::read_dir(&dir))?.enumerate() {
        seen.push(sys!(entry)?.file_name().to_string_lossy().into_owned());
        // Mutate mid-enumeration: churn is the point.
        if position == 8 {
            for index in 0..4 {
                let name = format!("late-{index}");
                write_durable(&dir.join(&name), b"y")?;
                created.push(name);
            }
        }
        if position == 24 {
            sys!(fs::remove_file(dir.join(&stable[63])))?;
        }
    }
    let mut unique = seen.clone();
    unique.sort();
    unique.dedup();
    check!(
        unique.len() == seen.len(),
        "readdir reported duplicates: {seen:?}"
    );
    let survivors = list(&dir)?;
    check!(
        created.iter().all(|c| survivors.contains(c)),
        "entries created during enumeration were lost"
    );
    check!(
        !survivors.contains(&stable[63]),
        "an entry unlinked during enumeration came back"
    );
    let missing: Vec<&String> = stable[..63].iter().filter(|s| !seen.contains(s)).collect();
    check!(
        missing.is_empty(),
        "stable entries vanished from readdir: {missing:?}"
    );
    ctx.record("no_duplicates", true);
    ctx.record("survivors", survivors.len());
    let mut again = list(&dir)?;
    let mut settled = survivors;
    again.sort();
    settled.sort();
    check!(
        again == settled,
        "a second enumeration disagreed with the first"
    );
    Ok(())
}

/// chmod and utimes must succeed even where they cannot be stored.
///
/// Drive has no POSIX mode or owner, and `setattr` accepts and ignores them. A
/// modification time goes with the file's next upload, if one is to come.
/// That is only correct if it reports success: `cp -p`, `tar -x` and `rsync
/// -a` all treat a refused chmod as a fatal error.
pub fn metadata_updates(ctx: &mut Ctx) -> Result<()> {
    let path = ctx.path("metadata");
    write_durable(&path, b"metadata")?;
    sys!(fs::set_permissions(
        &path,
        fs::Permissions::from_mode(0o640)
    ))?;
    let mode = sys!(fs::symlink_metadata(&path))?.permissions().mode() & 0o7777;
    ctx.note("mode.after_chmod", mode);
    sys!(set_times(&path, 1_600_000_000, 1_600_000_123))?;
    let mtime = sys!(fs::symlink_metadata(&path))?.mtime();
    ctx.note("mtime.after_utime", mtime);
    ctx.record("chmod_and_utime_succeeded", true);

    let dir = ctx.path("metadata-dir");
    sys!(fs::create_dir(&dir))?;
    sys!(fs::set_permissions(&dir, fs::Permissions::from_mode(0o750)))?;
    let now = crate::util::now_secs() as i64;
    sys!(set_times(&dir, now, now))?;

    // A path-based truncate with no open handle is a separate write path (a
    // shell's `> file`), and it is the one that has to work offline.
    write_durable(&path, b"0123456789")?;
    sys!(truncate(&path, 0))?;
    check!(
        read(&path)?.is_empty(),
        "a closed-file truncate to zero did not empty the file"
    );
    let size = sys!(fs::symlink_metadata(&path))?.len();
    ctx.record("closed_truncate.size", size);
    sys!(fs::write(&path, b"redirect"))?;
    check!(
        read(&path)? == b"redirect",
        "reopen-and-write after a truncate lost bytes"
    );
    ctx.record("redirect.bytes", "redirect");
    Ok(())
}

pub fn set_times(path: &Path, atime: i64, mtime: i64) -> std::io::Result<()> {
    let c = std::ffi::CString::new(std::os::unix::ffi::OsStrExt::as_bytes(path.as_os_str()))
        .map_err(|_| std::io::Error::from_raw_os_error(libc::EINVAL))?;
    let times = [
        libc::timespec {
            tv_sec: atime,
            tv_nsec: 0,
        },
        libc::timespec {
            tv_sec: mtime,
            tv_nsec: 0,
        },
    ];
    // SAFETY: the path is NUL-terminated and `times` holds two timespecs.
    if unsafe { libc::utimensat(libc::AT_FDCWD, c.as_ptr(), times.as_ptr(), 0) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

/// The thumbnail xattr interface, including its two-call size protocol.
pub fn extended_attributes(ctx: &mut Ctx) -> Result<()> {
    let path = ctx.path("attributes.txt");
    write_durable(&path, b"attributes")?;
    expect_errno(
        &[libc::ENODATA],
        || sys::getxattr(&path, "user.proton.definitely-absent"),
        "getxattr(unknown name)",
    )?;
    ctx.probe("setxattr", || sys::setxattr(&path, "user.pdfs.probe", b"v"))?;
    let mut listed = sys!(sys::listxattr(&path))?;
    listed.sort();
    ctx.note("listxattr", serde_json::json!(listed));
    // Thumbnails exist only for images and video; advertising them on a text
    // file is what made `ls -l` issue a network round trip per file (B5).
    check!(
        !listed
            .iter()
            .any(|n| n == "user.proton.thumbnail" || n == "user.proton.preview"),
        "a text file advertised thumbnail attributes: {listed:?}"
    );
    ctx.record("no_thumbnail_on_text", true);
    if !ctx.is_live() {
        return Ok(());
    }
    // Opportunistic: if the mount holds a real image, exercise the size
    // protocol against it. Nothing here creates one, because only the server can.
    let parent = ctx.root.parent().map(Path::to_owned).unwrap_or_default();
    for candidate in thumbnailable(&parent) {
        let names = sys::listxattr(&candidate).unwrap_or_default();
        if !names.iter().any(|n| n == "user.proton.thumbnail") {
            continue;
        }
        let size = sys::getxattr_into(&candidate, "user.proton.thumbnail", 0).map_or(0, |(_, n)| n);
        if size == 0 {
            continue;
        }
        expect_errno(
            &[libc::ERANGE],
            || sys::getxattr_into(&candidate, "user.proton.thumbnail", size - 1),
            "getxattr(undersized buffer)",
        )?;
        let payload = sys!(sys::getxattr(&candidate, "user.proton.thumbnail"))?;
        check!(
            payload.len() == size,
            "the thumbnail's length disagreed with its size probe"
        );
        ctx.note("thumbnail.bytes", size);
        return Ok(());
    }
    ctx.note("thumbnail.bytes", "no thumbnailable file found");
    Ok(())
}

fn thumbnailable(dir: &Path) -> Vec<PathBuf> {
    const SUFFIXES: &[&str] = &["jpg", "jpeg", "png", "heic", "mp4", "mov", "webp", "gif"];
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    paths.sort();
    paths.truncate(200);
    paths
        .into_iter()
        .filter(|p| {
            p.is_file()
                && p.extension().is_some_and(|e| {
                    SUFFIXES.contains(&e.to_string_lossy().to_lowercase().as_str())
                })
        })
        .collect()
}

/// fallocate, including the punched hole that must survive the upload.
///
/// A punched range reads as zero. The commit path gap-fills unauthored ranges
/// from the remote baseline, so if the hole is not claimed as authored the
/// original bytes come back and the hole silently disappears after close.
pub fn allocation_and_holes(ctx: &mut Ctx) -> Result<()> {
    let path = ctx.path("allocated");
    write_durable(&path, &vec![b'A'; 256 * 1024])?;
    {
        let file = sys!(sys::open(&path, libc::O_RDWR, 0))?;
        ctx.probe("posix_fallocate", || {
            sys::posix_fallocate(&file, 0, 512 * 1024)
        })?;
        sys!(file.sync_all())?;
    }
    let size = sys!(fs::symlink_metadata(&path))?.len();
    ctx.note("allocated.size", size);

    let holed = ctx.path("punched");
    const K64: usize = 64 * 1024;
    write_durable(&holed, &vec![b'B'; 3 * K64])?;
    let punched = {
        let file = sys!(sys::open(&holed, libc::O_RDWR, 0))?;
        let outcome = ctx.probe("punch_hole", || {
            sys::fallocate(
                &file,
                FALLOC_FL_PUNCH_HOLE | FALLOC_FL_KEEP_SIZE,
                K64 as i64,
                K64 as i64,
            )
        })?;
        if outcome.ok() {
            check!(
                sys!(pread(&file, K64, K64 as u64))? == vec![0u8; K64],
                "the punched range did not read as zeros"
            );
        }
        sys!(file.sync_all())?;
        outcome.ok()
    };
    if punched {
        check!(
            sys!(fs::symlink_metadata(&holed))?.len() == 3 * K64 as u64,
            "a punch with KEEP_SIZE changed the size"
        );
        let expected = [vec![b'B'; K64], vec![0u8; K64], vec![b'B'; K64]].concat();
        // Reopening is the assertion that matters: it is where a gap-fill from
        // the remote baseline would undo the hole.
        check!(
            read(&holed)? == expected,
            "the punched hole did not survive close and reopen"
        );
        // A note: whether the filesystem can punch at all is a capability.
        let digest = sha256_hex(&read(&holed)?);
        ctx.note("punched.digest", digest);
    }
    // tar and `cp --sparse` navigate with SEEK_HOLE and SEEK_DATA.
    let file = sys!(File::open(&holed))?;
    let allow = clean_and(&[libc::ENXIO]);
    ctx.probe_allowing("seek_data", &allow, || {
        sys::lseek(&file, 0, libc::SEEK_DATA)
    })?;
    ctx.probe_allowing("seek_hole", &allow, || {
        sys::lseek(&file, 0, libc::SEEK_HOLE)
    })?;
    Ok(())
}
