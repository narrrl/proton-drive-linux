//! Getting things back: the trash, earlier versions, and a synced folder
//! that is stuck.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Result, bail};

use super::cli::move_tree;
use super::moves::conflict_copies_below;
use super::regressions::Paused;
use crate::case::{Case, Ctx, skip};
use crate::daemon::Daemon;
use crate::sync_pair::{SENTINEL, SyncPair};
use crate::util::{check_bytes, hex_id, pattern, read, write_durable};

fn trashed_names(daemon: &Daemon, names: &BTreeSet<String>) -> Result<Vec<String>> {
    daemon.command(&["refresh", "trash"])?;
    let mut found: Vec<String> = daemon
        .trash()?
        .iter()
        .filter_map(|e| e["name"].as_str())
        .filter(|n| names.contains(*n))
        .map(str::to_owned)
        .collect();
    found.sort();
    Ok(found)
}

fn wait_for(what: &str, timeout: Duration, mut done: impl FnMut() -> Result<bool>) -> Result<()> {
    let deadline = Instant::now() + timeout;
    loop {
        if done()? {
            return Ok(());
        }
        check!(
            Instant::now() < deadline,
            "{what} within {}s",
            timeout.as_secs()
        );
        std::thread::sleep(Duration::from_secs(2));
    }
}

/// `rm` through the mount puts a file in the trash; `pdfs restore` puts it
/// back where it was, byte for byte; `pdfs delete-forever` takes it out of
/// the trash for good.
pub fn trash_restore_round_trip(ctx: &mut Ctx) -> Result<()> {
    let daemon =
        ctx.require_mount("a mirror folder's deletions reach the trash in its own passes")?;
    if super::cli::my_files_root(ctx).is_none() {
        return Err(skip("needs a root inside My files"));
    }
    let name = format!("trashed-{}.bin", hex_id(8));
    let path = ctx.path(&name);
    let payload = pattern(300 * 1024 + 7, &name);
    write_durable(&path, &payload)?;
    daemon.wait_for_queue()?;
    let Some(uid) = daemon.child_uid(&ctx.root, &name)? else {
        bail!("pdfs ls does not list {name}");
    };
    sys!(fs::remove_file(&path))?;
    daemon.wait_for_queue()?;
    wait_for(
        "the file did not show up in the trash",
        daemon.timeout,
        || daemon.trashed(&uid),
    )?;
    check!(!path.exists(), "{name} is still listed after rm");

    daemon.command(&["restore", "--", &uid])?;
    daemon.command(&["refresh", &ctx.root.to_string_lossy()])?;
    wait_for(
        "the restored file did not come back",
        daemon.timeout,
        || Ok(path.is_file()),
    )?;
    check_bytes(
        &read(&path)?,
        &payload,
        &format!("{name} after the restore"),
    )?;
    check!(
        !daemon.trashed(&uid)?,
        "{name} is still in the trash after the restore"
    );

    sys!(fs::remove_file(&path))?;
    daemon.wait_for_queue()?;
    wait_for(
        "the file did not show up in the trash again",
        daemon.timeout,
        || daemon.trashed(&uid),
    )?;
    let reply = daemon.command_with_stdin(&["delete-forever", &uid], "yes\n")?;
    check!(
        reply.contains("permanently deleted 1 item"),
        "pdfs delete-forever answered {:?}",
        reply.trim()
    );
    check!(
        !daemon.trashed(&uid)?,
        "{name} is still in the trash after delete-forever"
    );
    Ok(())
}

/// `pdfs versions list` shows a file's revisions, and restoring an earlier
/// one makes it the content again.
pub fn versions_restore(ctx: &mut Ctx) -> Result<()> {
    let daemon = ctx.require_mount("versions are read through a mount path")?;
    if super::cli::my_files_root(ctx).is_none() {
        return Err(skip("needs a root inside My files"));
    }
    let path = ctx.path("versioned.txt");
    let arg = path.to_string_lossy().into_owned();
    let first = b"the first version\n".repeat(100);
    let second = b"the second version, longer than the first\n".repeat(100);
    write_durable(&path, &first)?;
    daemon.wait_for_queue()?;
    // Drive keeps mtimes in whole seconds; a revision in the same second can
    // fold into the first.
    std::thread::sleep(Duration::from_secs(2));
    write_durable(&path, &second)?;
    daemon.wait_for_queue()?;
    let mut items = Vec::new();
    wait_for(
        "pdfs versions list did not show two versions",
        daemon.timeout,
        || {
            items = daemon.json(&["versions", "list", &arg])?["items"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            Ok(items.len() >= 2)
        },
    )?;
    let active: Vec<_> = items
        .iter()
        .filter(|i| i["is_active"].as_bool() == Some(true))
        .collect();
    check!(
        active.len() == 1,
        "{} versions are marked current",
        active.len()
    );
    let older = items
        .iter()
        .filter(|i| i["is_active"].as_bool() != Some(true))
        .max_by_key(|i| i["created"].as_i64().unwrap_or(0))
        .and_then(|i| i["id"].as_str())
        .map(str::to_owned);
    let Some(older) = older else {
        bail!("no earlier version listed: {items:?}");
    };
    ctx.note("versions", items.len());
    daemon.command(&["versions", "restore", "--", &arg, &older])?;
    // The server applies a restore in the background.
    wait_for(
        "the restored version did not become the content",
        daemon.timeout,
        || {
            let _ = daemon.command(&["refresh", &ctx.root.to_string_lossy()]);
            Ok(read(&path).is_ok_and(|d| d == first))
        },
    )?;
    Ok(())
}

/// One mirror folder of the run's own, for cases that reset or empty it.
pub struct Recovery {
    pub pair: Arc<SyncPair>,
    pub root: PathBuf,
}

impl Recovery {
    /// A fresh tree with one file named after it, so that a trash entry of
    /// it cannot be anything else.
    fn tree(&self) -> Result<(String, BTreeMap<PathBuf, Vec<u8>>)> {
        let name = format!("kept-{}", hex_id(8));
        let mut files = move_tree(&self.root, &name)?;
        let named = PathBuf::from(&name).join(format!("{name}.txt"));
        let data = format!("named after its tree {name}").into_bytes();
        write_durable(&self.root.join(&named), &data)?;
        files.insert(named, data);
        Ok((name, files))
    }

    fn folder(&self) -> Result<serde_json::Value> {
        self.pair
            .daemon
            .sync_folders()?
            .into_iter()
            .find(|i| {
                fs::canonicalize(i["local_path"].as_str().unwrap_or(""))
                    .ok()
                    .as_deref()
                    == Some(&*self.root)
            })
            .ok_or_else(|| anyhow::anyhow!("the recovery folder is no longer registered"))
    }

    fn id(&self) -> String {
        self.pair.id(&self.root)
    }
}

fn unchanged_at(root: &Path, files: &BTreeMap<PathBuf, Vec<u8>>, what: &str) -> Result<()> {
    for (relative, data) in files {
        check_bytes(
            &read(&root.join(relative))?,
            data,
            &format!("{} {what}", relative.display()),
        )?;
    }
    Ok(())
}

/// Sync From Scratch compares the folder with Drive again and changes
/// nothing that already matched: no deletes, no conflict copies.
pub fn sync_reset_changes_nothing(ctx: &mut Ctx) -> Result<()> {
    let rc = ctx.extra::<Recovery>()?;
    let (name, mut files) = rc.tree()?;
    rc.pair.force_sync(&rc.root)?;
    rc.pair.daemon.command(&["sync", "reset", &rc.id()])?;
    // Added after the reset, so the pass after it has to upload it.
    let later = PathBuf::from(&name).join("added-after-the-reset.txt");
    let data = format!("only here when the pass starts {name}").into_bytes();
    write_durable(&rc.root.join(&later), &data)?;
    files.insert(later, data);
    rc.pair.force_sync(&rc.root)?;
    rc.pair.force_sync(&rc.root)?;
    unchanged_at(&rc.root, &files, "after Sync From Scratch")?;
    let copies = conflict_copies_below(&rc.root);
    check!(
        copies.is_empty(),
        "Sync From Scratch made conflict copies: {copies:?}"
    );
    let names = BTreeSet::from([name.clone(), format!("{name}.txt")]);
    let trashed = trashed_names(&rc.pair.daemon, &names)?;
    check!(trashed.is_empty(), "Sync From Scratch trashed {trashed:?}");
    // A pass the watcher started can still be running: wait for it to end.
    let deadline = Instant::now() + Duration::from_secs(60);
    let state = loop {
        let state = rc.folder()?;
        if state["state"] == "idle" || Instant::now() >= deadline {
            break state;
        }
        std::thread::sleep(Duration::from_secs(1));
    };
    check!(
        state["state"] == "idle",
        "the folder is {} 60s after Sync From Scratch",
        state["state"]
    );
    Ok(())
}

/// A mirror folder whose local files are all gone switches to online only,
/// and Drive keeps every file (B255, issue #46).
pub fn emptied_folder_switches_to_ondemand(ctx: &mut Ctx) -> Result<()> {
    let rc = ctx.extra::<Recovery>()?;
    let mut names = BTreeSet::new();
    let mut files = BTreeMap::new();
    for _ in 0..2 {
        let (name, tree) = rc.tree()?;
        names.insert(format!("{name}.txt"));
        names.insert(name);
        files.extend(tree);
    }
    rc.pair.force_sync(&rc.root)?;
    for entry in sys!(fs::read_dir(&rc.root))?.filter_map(Result::ok) {
        let path = entry.path();
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            sys!(fs::remove_dir_all(&path))?;
        } else {
            sys!(fs::remove_file(&path))?;
        }
    }
    rc.pair
        .daemon
        .command(&["sync", "mode", &rc.id(), "ondemand"])?;
    // The folder may pass through error while the guard holds the deletions
    // back; the switch has to land anyway.
    let deadline = Instant::now() + rc.pair.timeout;
    loop {
        let state = rc.folder()?;
        if state["mode"] == "ondemand"
            && state["pending_mode"].is_null()
            && crate::sys::is_mount(&rc.root)
        {
            break;
        }
        check!(
            Instant::now() < deadline,
            "the switch to on-demand did not land: {state}"
        );
        std::thread::sleep(Duration::from_secs(2));
    }
    let mut infos = Vec::new();
    for (relative, data) in &files {
        let path = rc.root.join(relative);
        let got = rc.pair.through_outage(
            &format!("reading {}", relative.display()),
            &mut infos,
            || read(&path),
        )?;
        check_bytes(
            &got,
            data,
            &format!(
                "{} on Drive after the local copy was gone",
                relative.display()
            ),
        )?;
    }
    check_bytes(
        &read(&rc.root.join(SENTINEL))?,
        &rc.pair.sentinels[&rc.root],
        &format!("{SENTINEL} on Drive"),
    )?;
    ctx.infos.extend(infos);
    let trashed = trashed_names(&rc.pair.daemon, &names)?;
    check!(
        trashed.is_empty(),
        "the switch trashed {trashed:?} on Drive"
    );
    Ok(())
}

/// A file that became a folder here becomes one on Drive, and a folder that
/// became a file does too (B391).
///
/// `pdfs ls` has no answer for a mirror folder, so what Drive holds is
/// downloaded again, into a folder emptied while sync was paused.
pub fn changed_kinds_reach_drive(ctx: &mut Ctx) -> Result<()> {
    let rc = ctx.extra::<Recovery>()?;
    let (name, mut files) = rc.tree()?;
    let below = |rest: &str| PathBuf::from(&name).join(rest);
    let (file, folder) = (below("was a file"), below("was a folder"));
    write_durable(&rc.root.join(&file), b"a file")?;
    sys!(fs::create_dir(rc.root.join(&folder)))?;
    write_durable(&rc.root.join(&folder).join("inside.txt"), b"inside")?;
    rc.pair.force_sync(&rc.root)?;

    sys!(fs::remove_file(rc.root.join(&file)))?;
    sys!(fs::create_dir(rc.root.join(&file)))?;
    sys!(fs::remove_dir_all(rc.root.join(&folder)))?;
    files.insert(file.join("new inside.txt"), b"new inside".to_vec());
    files.insert(folder, b"a file now".to_vec());
    for (relative, data) in &files {
        write_durable(&rc.root.join(relative), data)?;
    }
    rc.pair.force_sync(&rc.root)?;
    rc.pair.force_sync(&rc.root)?;

    {
        let _paused = Paused::new(&rc.pair.daemon)?;
        sys!(fs::remove_dir_all(rc.root.join(&name)))?;
        rc.pair.daemon.command(&["sync", "reset", &rc.id()])?;
    }
    wait_for(
        "the folder did not come back from Drive",
        rc.pair.timeout,
        || {
            rc.pair.force_sync(&rc.root)?;
            Ok(files.keys().all(|file| rc.root.join(file).is_file()))
        },
    )?;
    unchanged_at(&rc.root, &files, "from Drive")?;
    let copies = conflict_copies_below(&rc.root.join(&name));
    check!(copies.is_empty(), "conflict copies: {copies:?}");
    Ok(())
}

/// A folder deleted from a mirror folder is one item in the trash, and
/// restoring it brings its files back (B416).
pub fn deleted_folder_comes_back_whole(ctx: &mut Ctx) -> Result<()> {
    let rc = ctx.extra::<Recovery>()?;
    let daemon = &rc.pair.daemon;
    let (name, files) = rc.tree()?;
    rc.pair.force_sync(&rc.root)?;
    sys!(fs::remove_dir_all(rc.root.join(&name)))?;
    rc.pair.force_sync(&rc.root)?;
    let names = BTreeSet::from([name.clone(), format!("{name}.txt")]);
    let mut trashed = Vec::new();
    wait_for(
        "the folder did not show up in the trash",
        daemon.timeout,
        || {
            trashed = trashed_names(daemon, &names)?;
            Ok(trashed.contains(&name))
        },
    )?;
    check!(trashed == [name.clone()], "the trash holds {trashed:?}");
    let entries = daemon.trash()?;
    let uid = entries.iter().find(|e| e["name"] == name.as_str());
    let Some(uid) = uid.and_then(|e| e["uid"].as_str()) else {
        bail!("the trash entry of {name} has no uid");
    };

    daemon.command(&["restore", "--", uid])?;
    wait_for(
        "the restored folder did not come back",
        daemon.timeout,
        || {
            rc.pair.force_sync(&rc.root)?;
            Ok(files.keys().all(|file| rc.root.join(file).is_file()))
        },
    )?;
    unchanged_at(&rc.root, &files, "after the restore")
}

pub fn recovery_cases() -> Vec<Case> {
    vec![
        Case::new(
            "regression B391: a file that became a folder does so on Drive",
            changed_kinds_reach_drive,
        )
        .live(),
        Case::new(
            "regression B416: a folder deleted from a mirror comes back whole",
            deleted_folder_comes_back_whole,
        )
        .live(),
        Case::new(
            "Sync From Scratch changes nothing that already matched",
            sync_reset_changes_nothing,
        )
        .live(),
        Case::new(
            "regression B255: an emptied mirror folder switches to on-demand",
            emptied_folder_switches_to_ondemand,
        )
        .live(),
    ]
}
