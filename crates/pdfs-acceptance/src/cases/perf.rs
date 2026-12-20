//! Fixed workloads whose time and request counts are worth comparing from
//! release to release. The runner records the Drive calls; `budgets.json`
//! bounds them, and `--baseline` compares the times.

use std::fs;
use std::sync::atomic::AtomicU32;
use std::time::{Duration, Instant};

use anyhow::Result;

use crate::case::{Ctx, on_first_targets, skip};
use crate::util::{check_bytes, pattern, read, write_durable};

/// One edit of an uploaded file, from the write to its revision on Drive.
pub fn one_edit_latency(ctx: &mut Ctx) -> Result<()> {
    let daemon = ctx.require_mount("a mirror folder uploads on its own schedule")?;
    let path = ctx.path("edited.txt");
    write_durable(&path, &pattern(64 * 1024, "edit-0"))?;
    daemon.wait_for_queue()?;
    // Drive keeps mtimes in whole seconds.
    std::thread::sleep(Duration::from_secs(1));
    let edited = pattern(64 * 1024 + 1, "edit-1");
    let started = Instant::now();
    write_durable(&path, &edited)?;
    daemon.wait_for_queue()?;
    let seconds = started.elapsed().as_secs_f64();
    ctx.info(format!(
        "the edit reached Drive {seconds:.2}s after the write"
    ));
    ctx.note("perf.edit_seconds", (seconds * 100.0).round() / 100.0);
    check_bytes(&read(&path)?, &edited, "the edited file")
}

/// 50 small files in a new folder, from the writes until all are uploaded.
pub fn small_files_upload(ctx: &mut Ctx) -> Result<()> {
    let daemon = ctx.require_mount("a mirror folder uploads on its own schedule")?;
    let folder = ctx.path("small files");
    let started = Instant::now();
    sys!(fs::create_dir(&folder))?;
    for index in 0..50 {
        write_durable(
            &folder.join(format!("file-{index:02}.txt")),
            &pattern(4096 + index, &format!("small-{index}")),
        )?;
    }
    let written = started.elapsed().as_secs_f64();
    daemon.wait_for_queue()?;
    let seconds = started.elapsed().as_secs_f64();
    ctx.info(format!(
        "written in {written:.2}s, all on Drive after {seconds:.2}s ({:.1} files/s)",
        50.0 / seconds
    ));
    ctx.note(
        "perf.small_files_seconds",
        (seconds * 100.0).round() / 100.0,
    );
    let listed = daemon.listing(&folder)?;
    check!(
        listed.len() == 50,
        "pdfs ls lists {} of the 50 files",
        listed.len()
    );
    Ok(())
}

/// Files whose content is not on this device, from the open to the first byte
/// and to the last. A folder pinned and unpinned again evicts what it holds,
/// and the mount keeps no page cache across opens, so each read here goes to
/// Drive. The node keys the daemon already holds stay warm, as they do for a
/// user who opens a file they have listed.
pub fn cold_open_latency(ctx: &mut Ctx) -> Result<()> {
    use std::io::Read;

    let daemon = ctx.require_mount("an evicted file reads its content from Drive")?;
    let folder = ctx.path("cold");
    sys!(fs::create_dir(&folder))?;
    // One block, and two and a bit: a block is 4 MiB.
    let files = [
        ("small.bin", pattern(64 * 1024, "cold-small")),
        ("large.bin", pattern(8 * 1024 * 1024 + 4096, "cold-large")),
    ];
    for (name, data) in &files {
        write_durable(&folder.join(name), data)?;
    }
    daemon.wait_for_queue()?;

    let folder_arg = folder.display().to_string();
    daemon.command(&["pin", &folder_arg])?;
    daemon.command(&["unpin", &folder_arg])?;

    for (name, data) in &files {
        let path = folder.join(name);
        let started = Instant::now();
        let mut file = sys!(fs::File::open(&path))?;
        let mut first = [0u8; 4096];
        sys!(file.read_exact(&mut first))?;
        let first_byte = started.elapsed().as_secs_f64();
        let mut rest = Vec::with_capacity(data.len());
        rest.extend_from_slice(&first);
        sys!(file.read_to_end(&mut rest))?;
        let whole = started.elapsed().as_secs_f64();
        check_bytes(&rest, data, &format!("the evicted {name}"))?;
        let mib = data.len() as f64 / (1024.0 * 1024.0);
        ctx.info(format!(
            "{name} ({mib:.1} MiB): first 4 KiB after {first_byte:.2}s, all after {whole:.2}s"
        ));
        let key = name.trim_end_matches(".bin");
        ctx.note(
            &format!("perf.cold_{key}_first_byte_seconds"),
            (first_byte * 100.0).round() / 100.0,
        );
        ctx.note(
            &format!("perf.cold_{key}_read_seconds"),
            (whole * 100.0).round() / 100.0,
        );
    }
    Ok(())
}

/// A file of several blocks, from the write until it is on Drive, then read
/// back from Drive. A block is 4 MiB, so the upload sends seven and the
/// pipeline between them is what the time measures.
pub fn large_upload(ctx: &mut Ctx) -> Result<()> {
    const MIB: usize = 1024 * 1024;
    // The block path is the same on every mount: My files and the first
    // managed folder cover it.
    static RUNS: AtomicU32 = AtomicU32::new(0);
    let daemon = ctx.require_mount("a mirror folder uploads on its own schedule")?;
    if ctx.peer.is_some() {
        return Err(skip("covered on the account's own folders"));
    }
    on_first_targets(&RUNS, 2)?;
    let folder = ctx.path("large");
    sys!(fs::create_dir(&folder))?;
    let path = folder.join("large.bin");
    let data = pattern(24 * MIB + 4096, "large-upload");
    let started = Instant::now();
    write_durable(&path, &data)?;
    let written = started.elapsed().as_secs_f64();
    daemon.wait_for_queue()?;
    let seconds = started.elapsed().as_secs_f64();
    let mib = data.len() as f64 / MIB as f64;
    ctx.info(format!(
        "{mib:.1} MiB written in {written:.2}s, on Drive after {seconds:.2}s ({:.1} MiB/s)",
        mib / seconds
    ));
    ctx.note(
        "perf.large_upload_seconds",
        (seconds * 100.0).round() / 100.0,
    );

    // Evicted, so the read below comes from Drive and checks what was stored.
    let folder_arg = folder.display().to_string();
    daemon.command(&["pin", &folder_arg])?;
    daemon.command(&["unpin", &folder_arg])?;
    let started = Instant::now();
    let back = read(&path)?;
    let seconds = started.elapsed().as_secs_f64();
    ctx.note(
        "perf.large_download_seconds",
        (seconds * 100.0).round() / 100.0,
    );
    check_bytes(&back, &data, "the large file read back from Drive")
}
