//! Two computers of one account that sync the same folders.
//!
//! The second computer is another instance signed in to account A. It joins
//! the first one's backup with `pdfs devices join`, as a laptop next to a
//! desktop does, and keeps one of its folders in step in a directory of its
//! own. What one computer does must reach the other through Drive, with no
//! sync asked for: that is the wait the guide promises
//! (`docs/guide/computers.md`).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use serde_json::Value;

use crate::case::{Case, Ctx};
use crate::daemon::Daemon;
use crate::journal::INTENDED_CONFLICT;
use crate::sync_pair::SyncPair;
use crate::util::{hex_id, pattern, read, write_durable};

/// Both computers, and where each keeps the folders they share.
pub struct Computers {
    pub first: Arc<Daemon>,
    pub second: Arc<Daemon>,
    /// The folder both sync from the start.
    first_root: PathBuf,
    second_root: PathBuf,
    /// An empty directory of the first computer, for the case that adds a
    /// folder later, and where the second one puts it.
    later_first: PathBuf,
    later_second: PathBuf,
}

/// What a folder holds, by relative path; `None` is a folder.
type Tree = BTreeMap<String, Option<Vec<u8>>>;

fn tree(root: &Path) -> Result<Tree> {
    fn walk(root: &Path, at: &Path, found: &mut Tree) -> Result<()> {
        for entry in sys!(fs::read_dir(at))? {
            let path = sys!(entry)?.path();
            let rel = path.strip_prefix(root)?.to_string_lossy().into_owned();
            if path.is_dir() {
                found.insert(rel, None);
                walk(root, &path, found)?;
            } else {
                let content = sys!(fs::read(&path))?;
                found.insert(rel, Some(content));
            }
        }
        Ok(())
    }
    let mut found = Tree::new();
    walk(root, root, &mut found)?;
    Ok(found)
}

/// How two trees differ, by name and size; empty when they do not.
fn difference(first: &Tree, second: &Tree) -> String {
    let size = |tree: &Tree, name: &str| match tree.get(name) {
        None => "missing".to_owned(),
        Some(None) => "a folder".to_owned(),
        Some(Some(content)) => format!("{} bytes", content.len()),
    };
    let mut names: Vec<&String> = first.keys().chain(second.keys()).collect();
    names.sort();
    names.dedup();
    names
        .into_iter()
        .filter(|name| first.get(*name) != second.get(*name))
        .map(|name| {
            format!(
                "{name}: {} on the first, {} on the second",
                size(first, name),
                size(second, name)
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// The sync folder `daemon` has at `path`.
fn folder(daemon: &Daemon, path: &Path) -> Result<Option<Value>> {
    Ok(daemon
        .sync_folders()?
        .into_iter()
        .find(|item| item["local_path"].as_str().map(Path::new) == Some(path)))
}

fn folder_id(daemon: &Daemon, path: &Path) -> Result<String> {
    folder(daemon, path)?
        .map(|item| item["id"].to_string())
        .with_context(|| format!("{} is no synced folder", path.display()))
}

/// The answers to `pdfs sync restore`'s question per folder: `local` for the
/// one named `name`, and no for every other. The second computer runs on the
/// same machine as the first, so a proposed path is the first one's own.
fn restore_answers(daemon: &Daemon, name: &str, local: &Path) -> Result<String> {
    let offered = daemon.json(&["sync", "restore"])?;
    let mut answers = String::new();
    let mut found = false;
    for item in offered["items"].as_array().into_iter().flatten() {
        if item["already_synced"].as_bool() == Some(true) {
            continue;
        }
        if item["name"].as_str() == Some(name) {
            found = true;
            answers += &format!("{}\n", local.display());
        } else {
            answers += "n\n";
        }
    }
    check!(found, "{name} is not offered to the second computer");
    Ok(answers)
}

/// The uid of the computer `daemon` syncs as.
fn computer(daemon: &Daemon) -> Result<String> {
    daemon.json(&["devices", "list"])?["items"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|item| item["this_device"].as_bool() == Some(true))
        .and_then(|item| item["uid"].as_str().map(str::to_owned))
        .context("pdfs devices list marks no computer as this one")
}

/// Forget every folder the second computer synced below `home` and delete its
/// local copies. What is on Drive stays: it is the first computer's, whose
/// cleanup removes it.
pub fn detach(second: &Daemon, home: &Path) -> Result<()> {
    for item in second.sync_folders()? {
        let local = PathBuf::from(item["local_path"].as_str().unwrap_or(""));
        check!(
            local.starts_with(home),
            "instance {} syncs {}, which the suite did not add",
            second.instance,
            local.display()
        );
        second.command(&["sync", "rm", &item["id"].to_string()])?;
    }
    match fs::remove_dir_all(home) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            bail!("removing {}: {error}", home.display())
        }
        _ => Ok(()),
    }
}

/// Fill the first computer's folder and join the second one to it.
///
/// `pair` holds the first computer's synced folder, `later` an empty
/// directory of it that is not synced yet, and `home` is the second
/// computer's own directory.
pub fn set_up(
    pair: &SyncPair,
    second: &Arc<Daemon>,
    later: PathBuf,
    home: &Path,
) -> Result<Computers> {
    let first = pair.daemon.clone();
    let first_root = pair.paths[0].clone();
    sys!(fs::create_dir_all(first_root.join("notes/old")))?;
    write_durable(&first_root.join("notes/today.txt"), b"written first\n")?;
    write_durable(
        &first_root.join("notes/old/photo.bin"),
        &pattern(700 * 1024 + 11, "photo"),
    )?;
    pair.force_sync(&first_root)?;

    let name = first_root
        .file_name()
        .context("the folder has a name")?
        .to_string_lossy()
        .into_owned();
    sys!(fs::create_dir_all(home))?;
    let home = sys!(fs::canonicalize(home))?;
    let second_root = home.join("shared");
    let uid = computer(&first)?;
    println!(
        "[computers] {} joins the computer of {}",
        second.instance, first.instance
    );
    // The join asks about each folder in turn. Adopting the computer first
    // says which ones, so the answers can be written down.
    second.command(&["devices", "adopt", "--", &uid])?;
    let answers = restore_answers(second, &name, &second_root)?;
    second.command_with_stdin(&["devices", "join", "--", &uid], &format!("yes\n{answers}"))?;
    check!(
        folder(second, &second_root)?.is_some(),
        "the second computer does not sync {}",
        second_root.display()
    );
    Ok(Computers {
        first,
        second: second.clone(),
        first_root,
        second_root,
        later_first: later,
        later_second: home.join("later"),
    })
}

impl Computers {
    /// Wait until both folders hold the same, and that is `wanted`. Says how
    /// long it took.
    fn agree(&self, what: &str, wanted: impl Fn(&Tree) -> bool) -> Result<Duration> {
        let started = Instant::now();
        // The guide says about two minutes, which is one poll.
        let limit = self.first.timeout.max(Duration::from_secs(240));
        loop {
            // A file a pass is renaming into place can go between the listing
            // and the read, so an error here is one more try.
            let now = match (tree(&self.first_root), tree(&self.second_root)) {
                (Ok(first), Ok(second)) => {
                    let differs = difference(&first, &second);
                    if differs.is_empty() && wanted(&first) {
                        return Ok(started.elapsed());
                    }
                    if differs.is_empty() {
                        format!("both hold {:?}", first.keys().collect::<Vec<_>>())
                    } else {
                        differs
                    }
                }
                (Err(error), _) | (_, Err(error)) => format!("{error:#}"),
            };
            check!(
                started.elapsed() < limit,
                "{what}: the computers do not agree within {}s: {now}",
                limit.as_secs()
            );
            std::thread::sleep(Duration::from_secs(2));
        }
    }
}

/// What was in the folder when the second computer joined is there, and
/// nothing was changed on the first.
fn joined_folder_arrives(ctx: &mut Ctx) -> Result<()> {
    let computers = ctx.extra::<Computers>()?;
    let before = tree(&computers.first_root)?;
    let took = computers.agree("after the join", |now| *now == before)?;
    ctx.info(format!(
        "the folder was there {:.0}s later",
        took.as_secs_f64()
    ));
    Ok(())
}

/// A new file and an edit go both ways.
fn changes_go_both_ways(ctx: &mut Ctx) -> Result<()> {
    let computers = ctx.extra::<Computers>()?;
    let tag = hex_id(8);
    for (from, root) in [
        ("first", &computers.first_root),
        ("second", &computers.second_root),
    ] {
        let name = format!("from the {from} {tag}.bin");
        for (what, size) in [("a new file", 200 * 1024 + 3), ("an edit", 90 * 1024 + 1)] {
            let payload = pattern(size, &format!("{name} {what}"));
            write_durable(&root.join(&name), &payload)?;
            let took = computers.agree(&format!("{what} on the {from}"), |now| {
                now.get(&name).and_then(Option::as_ref) == Some(&payload)
            })?;
            ctx.info(format!(
                "{what} on the {from} computer reached the other after {:.0}s",
                took.as_secs_f64()
            ));
        }
    }
    Ok(())
}

/// A folder renamed on one computer and a file deleted on the other end up
/// so on both, and no old name comes back.
fn renames_and_deletions_go_both_ways(ctx: &mut Ctx) -> Result<()> {
    let computers = ctx.extra::<Computers>()?;
    let (first, second) = (&computers.first_root, &computers.second_root);
    let tag = hex_id(8);
    let (before, after) = (format!("plans {tag}"), format!("archive {tag}"));
    sys!(fs::create_dir(first.join(&before)))?;
    for name in ["keep.txt", "drop.txt"] {
        write_durable(&first.join(&before).join(name), name.as_bytes())?;
    }
    computers.agree("the new folder", |now| {
        now.contains_key(&format!("{before}/drop.txt"))
            && now.contains_key(&format!("{before}/keep.txt"))
    })?;
    sys!(fs::rename(second.join(&before), second.join(&after)))?;
    computers.agree("the renamed folder", |now| {
        now.contains_key(&format!("{after}/keep.txt")) && !now.contains_key(&before)
    })?;
    sys!(fs::remove_file(first.join(&after).join("drop.txt")))?;
    computers.agree("the deleted file", |now| {
        now.contains_key(&format!("{after}/keep.txt"))
            && !now.contains_key(&format!("{after}/drop.txt"))
            && !now.contains_key(&before)
    })?;
    Ok(())
}

/// Both computers edit one file while neither hears of the other: both end
/// with the same file and one conflict copy, which hold the two edits.
fn edits_on_both_are_both_kept(ctx: &mut Ctx) -> Result<()> {
    let computers = ctx.extra::<Computers>()?;
    let (first, second) = (&computers.first_root, &computers.second_root);
    let stem = format!("{INTENDED_CONFLICT}{}", hex_id(8));
    let name = format!("{stem}.txt");
    let original = b"both computers start from this\n".repeat(10);
    write_durable(&first.join(&name), &original)?;
    computers.agree("the file to edit", |now| {
        now.get(&name).and_then(Option::as_ref) == Some(&original)
    })?;
    let mut edits = [
        b"the edit on the first computer\n".repeat(11),
        b"the edit on the second computer\n".repeat(12),
    ];
    let sides = [
        (&computers.first, folder_id(&computers.first, first)?),
        (&computers.second, folder_id(&computers.second, second)?),
    ];
    for (daemon, id) in &sides {
        daemon.command(&["sync", "pause", "--folder", id])?;
    }
    let written = write_durable(&first.join(&name), &edits[0])
        .and_then(|()| write_durable(&second.join(&name), &edits[1]));
    let mut resumed = Ok(());
    for (daemon, id) in &sides {
        if let Err(error) = daemon.command(&["sync", "resume", "--folder", id]) {
            resumed = Err(error);
        }
    }
    written?;
    resumed?;
    edits.sort();
    computers.agree("the edits on both", |now| {
        let mut kept: Vec<&Vec<u8>> = now
            .iter()
            .filter(|(path, _)| path.starts_with(&stem))
            .filter_map(|(_, content)| content.as_ref())
            .collect();
        kept.sort();
        now.contains_key(&name) && kept.len() == 2 && kept.into_iter().eq(&edits)
    })?;
    Ok(())
}

/// A folder the first computer adds after the join is offered to the second,
/// which does not sync it by itself, and is in step once it is restored.
fn later_folder_is_offered(ctx: &mut Ctx) -> Result<()> {
    let computers = ctx.extra::<Computers>()?;
    let (first, second) = (&computers.first, &computers.second);
    let name = computers
        .later_first
        .file_name()
        .context("the folder has a name")?
        .to_string_lossy()
        .into_owned();
    let payload = pattern(64 * 1024 + 9, "added later");
    write_durable(&computers.later_first.join("later.bin"), &payload)?;
    first.command(&["sync", "add", &computers.later_first.to_string_lossy()])?;
    let before = second.sync_folders()?.len();
    let answers = restore_answers(second, &name, &computers.later_second)?;
    check!(
        second.sync_folders()?.len() == before,
        "the second computer synced a folder nobody restored there"
    );
    second.command_with_stdin(&["sync", "restore"], &answers)?;
    let deadline = Instant::now() + second.timeout;
    let arrived = computers.later_second.join("later.bin");
    while !arrived.is_file() || read(&arrived)? != payload {
        check!(
            Instant::now() < deadline,
            "the folder added later did not arrive on the second computer"
        );
        std::thread::sleep(Duration::from_secs(2));
    }
    Ok(())
}

pub fn computer_cases() -> Vec<Case> {
    vec![
        Case::new(
            "two computers: a joined folder arrives whole",
            joined_folder_arrives,
        )
        .live(),
        Case::new(
            "two computers: new files and edits go both ways",
            changes_go_both_ways,
        )
        .live(),
        Case::new(
            "two computers: renames and deletions go both ways",
            renames_and_deletions_go_both_ways,
        )
        .live(),
        Case::new(
            "two computers: edits of one file on both are both kept",
            edits_on_both_are_both_kept,
        )
        .live(),
        Case::new(
            "two computers: a folder added later is offered to the other",
            later_folder_is_offered,
        )
        .live(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_difference_names_what_each_side_holds() {
        let first = Tree::from([("a".into(), Some(vec![1, 2])), ("d".into(), None)]);
        let second = Tree::from([("a".into(), Some(vec![1])), ("d".into(), None)]);
        assert_eq!(difference(&first, &first), "");
        assert_eq!(
            difference(&first, &second),
            "a: 2 bytes on the first, 1 bytes on the second"
        );
        assert_eq!(
            difference(&first, &Tree::new()),
            "a: 2 bytes on the first, missing on the second; \
             d: a folder on the first, missing on the second"
        );
    }
}
