//! Moves and copies between the two managed folders and My files.
//!
//! Every case waits for Drive before and after, so a pass means the move
//! happened on Drive, the content arrived intact, and no side put anything
//! back or made conflict copies.

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Result, bail};

use super::cli::move_tree;
use crate::case::{Case, Ctx, skip};
use crate::sync_pair::SyncPair;
use crate::util::{check_bytes, hex_id, random_bytes, read, sha256_hex, write_durable};

/// One place a move can start or end: a managed folder, or My files.
pub struct Location {
    pub name: String,
    pub folder: PathBuf,
    pub mode: String,
    pub root: PathBuf,
}

pub struct Moves {
    pub pair: Arc<SyncPair>,
    pub first: Location,
    pub second: Location,
    pub my_files: Option<Location>,
}

impl Moves {
    /// Wait until Drive holds everything written at `location` so far.
    pub fn settle(&self, location: &Location) -> Result<()> {
        self.pair.daemon.wait_for_queue()?;
        if location.mode == "mirror" {
            self.pair.force_sync(&location.folder)?;
        }
        Ok(())
    }

    fn timeout(&self) -> Duration {
        self.pair.timeout
    }

    /// `pdfs move`, retried while a mirror pass holds the folder.
    ///
    /// The daemon refuses a move that waited 5 s for a sync pass. A periodic
    /// pass over a folder earlier runs filled can take longer, so the move is
    /// tried again until it ends. With several sources, the ones an attempt
    /// already moved are gone, and only the rest are tried again.
    fn attempt(
        &self,
        sources: &[PathBuf],
        dest: &Path,
    ) -> Result<std::result::Result<String, String>> {
        let deadline = Instant::now() + self.timeout();
        let mut sources = sources.to_vec();
        loop {
            let mut args: Vec<String> = vec!["move".into()];
            args.extend(sources.iter().map(|p| p.display().to_string()));
            args.push(dest.display().to_string());
            let refs: Vec<&str> = args.iter().map(String::as_str).collect();
            let outcome = self.pair.daemon.try_command(&refs);
            if let Err(detail) = &outcome {
                if detail.contains("different Proton Drive volumes") {
                    return Err(skip(format!(
                        "the locations are on different volumes: {detail}"
                    )));
                }
                if detail.contains("busy syncing") && Instant::now() < deadline {
                    sources.retain(|s| fs::symlink_metadata(s).is_ok());
                    if !sources.is_empty() {
                        std::thread::sleep(Duration::from_secs(2));
                        continue;
                    }
                }
            }
            return Ok(outcome);
        }
    }

    pub fn move_ok(&self, sources: &[PathBuf], dest: &Path) -> Result<()> {
        if let Err(detail) = self.attempt(sources, dest)? {
            bail!("pdfs move {sources:?} {} failed: {detail}", dest.display());
        }
        Ok(())
    }

    pub fn move_refused(&self, sources: &[PathBuf], dest: &Path) -> Result<String> {
        match self.attempt(sources, dest)? {
            Ok(output) => bail!(
                "pdfs move {sources:?} {} should have been refused: {}",
                dest.display(),
                output.trim()
            ),
            Err(detail) => Ok(detail),
        }
    }

    fn my_files(&self) -> Result<&Location> {
        self.my_files
            .as_ref()
            .ok_or_else(|| skip("the daemon reports no My files mount"))
    }
}

pub fn conflict_copies_below(root: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut stack = vec![root.to_owned()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            if entry
                .file_name()
                .to_string_lossy()
                .contains("(sync-conflict")
            {
                found.push(path.display().to_string());
            }
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                stack.push(path);
            }
        }
    }
    found.sort();
    found
}

/// Wait until `root/relative` holds bytes with `digest`.
pub fn wait_for_copy(root: &Path, relative: &Path, digest: &str, timeout: Duration) -> Result<()> {
    let target = root.join(relative);
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if target.is_file() && crate::util::read_io(&target).is_ok_and(|d| sha256_hex(&d) == digest)
        {
            return Ok(());
        }
        std::thread::sleep(Duration::from_secs(2));
    }
    bail!(
        "{} did not converge byte-for-byte within {}s",
        target.display(),
        timeout.as_secs()
    )
}

type Files = BTreeMap<PathBuf, Vec<u8>>;

fn await_tree(moves: &Moves, dest: &Location, name: &str, files: &Files) -> Result<()> {
    for (relative, data) in files {
        wait_for_copy(&dest.root, relative, &sha256_hex(data), moves.timeout())?;
    }
    let deadline = Instant::now() + moves.timeout();
    while !dest.root.join(name).join("empty-dir").is_dir() {
        check!(
            Instant::now() < deadline,
            "{}: empty folder did not arrive",
            dest.name
        );
        std::thread::sleep(Duration::from_secs(1));
    }
    Ok(())
}

/// After both sides have synced again: the tree is only at the destination,
/// byte for byte, and neither side made conflict copies of it.
fn check_moved(
    moves: &Moves,
    source: &Location,
    dest: &Location,
    name: &str,
    files: &Files,
) -> Result<()> {
    moves.settle(source)?;
    moves.settle(dest)?;
    check!(
        !source.root.join(name).exists(),
        "{}: {name} came back after moving it to {}",
        source.name,
        dest.name
    );
    for (relative, data) in files {
        check_bytes(
            &read(&dest.root.join(relative))?,
            data,
            &format!("{}: {} after the move", dest.name, relative.display()),
        )?;
    }
    for location in [source, dest] {
        let copies = conflict_copies_below(&location.root);
        check!(
            copies.is_empty(),
            "{}: the move left conflict copies: {copies:?}",
            location.name
        );
    }
    Ok(())
}

fn moves_between(moves: &Moves, source: &Location, dest: &Location) -> Result<()> {
    let name = format!("tree-{}", hex_id(8));
    let files = move_tree(&source.root, &name)?;
    moves.settle(source)?;
    moves.move_ok(&[source.root.join(&name)], &dest.root)?;
    check!(
        !source.root.join(&name).exists(),
        "{}: {name} is still there after the move",
        source.name
    );
    await_tree(moves, dest, &name, &files)?;
    check_moved(moves, source, dest, &name, &files)
}

fn unchanged(location: &Location, files: &Files, what: &str) -> Result<()> {
    for (relative, data) in files {
        check_bytes(
            &read(&location.root.join(relative))?,
            data,
            &format!("{}: {} {what}", location.name, relative.display()),
        )?;
    }
    Ok(())
}

pub fn first_to_second(ctx: &mut Ctx) -> Result<()> {
    let moves = ctx.extra::<Moves>()?;
    moves_between(&moves, &moves.first, &moves.second)
}

pub fn second_to_first(ctx: &mut Ctx) -> Result<()> {
    let moves = ctx.extra::<Moves>()?;
    moves_between(&moves, &moves.second, &moves.first)
}

pub fn several_sources(ctx: &mut Ctx) -> Result<()> {
    let moves = ctx.extra::<Moves>()?;
    let (source, dest) = (&moves.first, &moves.second);
    let tag = hex_id(8);
    let files: Files = [
        (
            PathBuf::from(format!("one-{tag}.txt")),
            format!("first of several {tag}").into_bytes(),
        ),
        (
            PathBuf::from(format!("two-{tag}.bin")),
            random_bytes(70_001),
        ),
        (
            PathBuf::from(format!("dir-{tag}/inside.txt")),
            format!("inside {tag}").into_bytes(),
        ),
    ]
    .into_iter()
    .collect();
    for (relative, data) in &files {
        let path = source.root.join(relative);
        sys!(fs::create_dir_all(path.parent().expect("a parent")))?;
        write_durable(&path, data)?;
    }
    moves.settle(source)?;
    let mut tops: Vec<PathBuf> = files
        .keys()
        .filter_map(|r| r.components().next())
        .map(|c| PathBuf::from(c.as_os_str()))
        .collect();
    tops.sort();
    tops.dedup();
    let sources: Vec<PathBuf> = tops.iter().map(|t| source.root.join(t)).collect();
    moves.move_ok(&sources, &dest.root)?;
    for (relative, data) in &files {
        wait_for_copy(&dest.root, relative, &sha256_hex(data), moves.timeout())?;
    }
    moves.settle(source)?;
    moves.settle(dest)?;
    for top in &tops {
        check!(
            !source.root.join(top).exists(),
            "{}: {} came back after the move",
            source.name,
            top.display()
        );
    }
    unchanged(dest, &files, "after the move")
}

pub fn through_my_files(ctx: &mut Ctx) -> Result<()> {
    let moves = ctx.extra::<Moves>()?;
    let my_files = moves.my_files()?;
    let name = format!("tree-{}", hex_id(8));
    let files = move_tree(&moves.first.root, &name)?;
    moves.settle(&moves.first)?;
    moves.move_ok(&[moves.first.root.join(&name)], &my_files.root)?;
    await_tree(&moves, my_files, &name, &files)?;
    check_moved(&moves, &moves.first, my_files, &name, &files)?;
    moves.move_ok(&[my_files.root.join(&name)], &moves.second.root)?;
    await_tree(&moves, &moves.second, &name, &files)?;
    check_moved(&moves, my_files, &moves.second, &name, &files)
}

fn copy_between(moves: &Moves, source: &Location, dest: &Location) -> Result<()> {
    let name = format!("copied-{}", hex_id(8));
    let files = move_tree(&source.root, &name)?;
    moves.settle(source)?;
    super::regressions::copy_tree(&source.root.join(&name), &dest.root.join(&name))?;
    for (relative, data) in &files {
        let size = sys!(fs::symlink_metadata(dest.root.join(relative)))?.len();
        check!(
            size == data.len() as u64,
            "{}: {} is {size} bytes right after the copy, expected {}",
            dest.name,
            relative.display(),
            data.len()
        );
    }
    unchanged(dest, &files, "right after the copy")?;
    moves.settle(source)?;
    moves.settle(dest)?;
    for location in [source, dest] {
        unchanged(location, &files, "after the copy settled")?;
        check!(
            location.root.join(&name).join("empty-dir").is_dir(),
            "{}: the empty folder is missing",
            location.name
        );
        let copies = conflict_copies_below(&location.root);
        check!(
            copies.is_empty(),
            "{}: the copy left conflict copies: {copies:?}",
            location.name
        );
    }
    Ok(())
}

pub fn copy_between_locations(ctx: &mut Ctx) -> Result<()> {
    let moves = ctx.extra::<Moves>()?;
    copy_between(&moves, &moves.first, &moves.second)
}

pub fn copy_out_of_my_files(ctx: &mut Ctx) -> Result<()> {
    let moves = ctx.extra::<Moves>()?;
    copy_between(&moves, moves.my_files()?, &moves.first)
}

pub fn refuses_a_taken_name(ctx: &mut Ctx) -> Result<()> {
    let moves = ctx.extra::<Moves>()?;
    let (source, dest) = (&moves.first, &moves.second);
    let name = format!("clash-{}.txt", hex_id(8));
    let ours = format!("source side {name}").into_bytes();
    let theirs = format!("destination side {name}").into_bytes();
    write_durable(&source.root.join(&name), &ours)?;
    write_durable(&dest.root.join(&name), &theirs)?;
    moves.settle(source)?;
    moves.settle(dest)?;
    moves.move_refused(&[source.root.join(&name)], &dest.root)?;
    moves.settle(source)?;
    moves.settle(dest)?;
    unchanged(
        source,
        &[(PathBuf::from(&name), ours)].into_iter().collect(),
        "after a refused move",
    )?;
    unchanged(
        dest,
        &[(PathBuf::from(&name), theirs)].into_iter().collect(),
        "after a refused move",
    )
}

pub fn refuses_a_folder_into_itself(ctx: &mut Ctx) -> Result<()> {
    let moves = ctx.extra::<Moves>()?;
    let source = &moves.first;
    let name = format!("self-{}", hex_id(8));
    let relative = PathBuf::from(&name).join("sub/kept.txt");
    let files: Files = [(relative.clone(), format!("kept {name}").into_bytes())]
        .into_iter()
        .collect();
    sys!(fs::create_dir_all(source.root.join(&name).join("sub")))?;
    write_durable(&source.root.join(&relative), &files[&relative])?;
    moves.settle(source)?;
    moves.move_refused(
        &[source.root.join(&name)],
        &source.root.join(&name).join("sub"),
    )?;
    moves.settle(source)?;
    unchanged(source, &files, "after refusing to move it into itself")
}

pub fn never_loses_a_mirror_copy(ctx: &mut Ctx) -> Result<()> {
    let moves = ctx.extra::<Moves>()?;
    let Some((source, dest)) = [(&moves.first, &moves.second), (&moves.second, &moves.first)]
        .into_iter()
        .find(|(a, _)| a.mode == "mirror")
    else {
        return Err(skip("needs a mirror source"));
    };
    let name = format!("unsynced-{}", hex_id(8));
    let relative = PathBuf::from(&name).join("data.txt");
    let files: Files = [(relative.clone(), format!("synced {name}").into_bytes())]
        .into_iter()
        .collect();
    sys!(fs::create_dir(source.root.join(&name)))?;
    write_durable(&source.root.join(&relative), &files[&relative])?;
    // Sync skips symlinks, so Drive never gets this one: removing the local
    // copy after a move would lose it.
    sys!(std::os::unix::fs::symlink(
        "data.txt",
        source.root.join(&name).join("link")
    ))?;
    let outcome = keeps_what_drive_lacks(&moves, source, dest, &name, &files);
    // The link stays local-only wherever it ended up, and a mirror folder
    // holding one refuses the switch to on-demand the next pairing makes.
    for location in [source, dest] {
        let _ = fs::remove_file(location.root.join(&name).join("link"));
    }
    outcome
}

fn keeps_what_drive_lacks(
    moves: &Moves,
    source: &Location,
    dest: &Location,
    name: &str,
    files: &Files,
) -> Result<()> {
    moves.settle(source)?;
    let same_fs = fs::metadata(&source.folder)?.dev() == fs::metadata(&dest.folder)?.dev();
    if dest.mode == "mirror" && same_fs {
        // Between two mirrors on one filesystem the local copy is renamed
        // along, so the move loses nothing and goes ahead.
        moves.move_ok(&[source.root.join(name)], &dest.root)?;
        check!(
            dest.root.join(name).join("link").is_symlink(),
            "the symlink did not move along"
        );
        moves.settle(dest)?;
        unchanged(dest, files, "after the move")?;
        check!(
            !source.root.join(name).exists(),
            "{}: {name} is still there",
            source.name
        );
        return Ok(());
    }
    let detail = moves.move_refused(&[source.root.join(name)], &dest.root)?;
    check!(
        detail.contains("not fully synced"),
        "unexpected refusal: {detail}"
    );
    check!(
        source.root.join(name).join("link").is_symlink(),
        "the symlink was lost by a refused move"
    );
    unchanged(source, files, "after a refused move")?;
    moves.settle(dest)?;
    check!(
        !dest.root.join(name).exists(),
        "{}: {name} appeared after a refused move",
        dest.name
    );
    Ok(())
}

pub fn refuses_a_file_being_written(ctx: &mut Ctx) -> Result<()> {
    let moves = ctx.extra::<Moves>()?;
    let Some((source, dest)) = [(&moves.first, &moves.second), (&moves.second, &moves.first)]
        .into_iter()
        .find(|(a, _)| a.mode == "ondemand")
    else {
        return Err(skip("needs an on-demand source"));
    };
    let name = format!("open-{}", hex_id(8));
    let path = source.root.join(&name).join("open.txt");
    sys!(fs::create_dir(source.root.join(&name)))?;
    write_durable(&path, b"before")?;
    moves.settle(source)?;
    {
        let mut file = sys!(fs::OpenOptions::new().append(true).open(&path))?;
        sys!(std::io::Write::write_all(&mut file, b" and after"))?;
        let refused = moves.move_refused(&[source.root.join(&name)], &dest.root);
        sys!(file.sync_all())?;
        refused?;
    }
    moves.settle(source)?;
    unchanged(
        source,
        &[(
            PathBuf::from(&name).join("open.txt"),
            b"before and after".to_vec(),
        )]
        .into_iter()
        .collect(),
        "after a refused move",
    )?;
    moves.settle(dest)?;
    check!(
        !dest.root.join(&name).exists(),
        "{}: {name} appeared after a refused move",
        dest.name
    );
    Ok(())
}

pub fn move_cases() -> Vec<Case> {
    vec![
        Case::new(
            "move a folder from the first location to the second",
            first_to_second,
        )
        .live(),
        Case::new(
            "move a folder from the second location to the first",
            second_to_first,
        )
        .live(),
        Case::new("move several sources in one command", several_sources).live(),
        Case::new("move into My files and out again", through_my_files).live(),
        Case::new(
            "copy a tree between the two locations",
            copy_between_locations,
        )
        .live(),
        Case::new("copy a tree out of My files", copy_out_of_my_files).live(),
        Case::new(
            "move refuses a name taken at the destination",
            refuses_a_taken_name,
        )
        .live(),
        Case::new(
            "move refuses a folder into itself",
            refuses_a_folder_into_itself,
        )
        .live(),
        Case::new(
            "move never loses a mirror copy Drive lacks",
            never_loses_a_mirror_copy,
        )
        .live(),
        Case::new(
            "move refuses a file still being written",
            refuses_a_file_being_written,
        )
        .live(),
    ]
}
