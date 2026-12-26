//! Two accounts: B shares folders with A, and both work in them.
//!
//! Account B (the owner) makes a viewer, an editor and a third folder in a
//! root of its own, shares each with A, and A accepts the invitations. The
//! viewer and editor folders are what the B34 cases in the contract find
//! under "Shared with me"; the cases here run in the editor folder, with B's
//! daemon as the peer. The third folder is for the revocation case.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Result, bail};
use serde_json::Value;

use super::regressions::{SHARED_DIR_NAME, conflict_copies, shared_with_me, str_field};
use crate::case::{Case, Ctx};
use crate::daemon::Daemon;
use crate::janitor::Janitor;
use crate::journal::INTENDED_CONFLICT;
use crate::util::{check_bytes, hex_id, pattern, read, read_io, write_durable};

/// One folder B shared with A.
pub struct SharedFolder {
    pub name: String,
    /// The folder in B's mount.
    pub owner_path: PathBuf,
    /// The same folder in A's mount, under "Shared with me".
    pub member_path: PathBuf,
}

pub struct Shares {
    pub owner: Arc<Daemon>,
    pub member: Arc<Daemon>,
    pub folders: Vec<SharedFolder>,
}

impl Shares {
    pub fn folder(&self, name_prefix: &str) -> Result<&SharedFolder> {
        self.folders
            .iter()
            .find(|f| f.name.starts_with(name_prefix))
            .ok_or_else(|| anyhow::anyhow!("no {name_prefix} folder was shared"))
    }
}

/// The ids of A's pending invitations from `inviter` for folders named in `names`.
///
/// `pdfs invitations list` has no JSON form; its lines end in `[id]`.
fn invitations(member: &Daemon, inviter: &str, names: &[String]) -> Result<Vec<(String, String)>> {
    let text = member.command(&["invitations", "list"])?;
    Ok(text
        .lines()
        .filter(|line| line.starts_with(inviter))
        .filter_map(|line| {
            let name = names.iter().find(|n| line.contains(&format!("\"{n}\"")))?;
            let id = line.rsplit_once('[')?.1.strip_suffix(']')?;
            Some((name.clone(), id.to_owned()))
        })
        .collect())
}

/// Make the folders on B, share them with A, accept them on A, and wait
/// until A's mount lists them.
pub fn set_up(
    member: &Arc<Daemon>,
    owner: &Arc<Daemon>,
    owner_janitor: &Janitor,
    timeout: Duration,
) -> Result<Shares> {
    let owner_mount = owner.mountpoint()?;
    let member_mount = member.mountpoint()?;
    let member_name = member.username();
    let owner_name = owner.username();
    let root = owner_janitor.new_root(&owner_mount)?;
    sys!(fs::create_dir(&root))?;
    let tag = hex_id(8);
    let plan = [
        ("viewer", "viewer"),
        ("editor", "editor"),
        ("revoked", "editor"),
    ];
    let mut made = Vec::new();
    for (prefix, role) in plan {
        let name = format!("{prefix} {tag}");
        let path = root.join(&name);
        sys!(fs::create_dir(&path))?;
        write_durable(
            &path.join("seed.txt"),
            format!("shared by the suite, {role}\n").as_bytes(),
        )?;
        made.push((role, name, path));
    }
    owner.wait_for_queue()?;
    for (role, _, path) in &made {
        println!(
            "[shares] {owner_name} shares {} with {member_name} as {role}",
            path.display()
        );
        owner.command(&[
            "share",
            &path.to_string_lossy(),
            &member_name,
            "--role",
            role,
        ])?;
    }
    let names: Vec<String> = made.iter().map(|(_, n, _)| n.clone()).collect();
    let deadline = Instant::now() + timeout;
    let mut accepted = Vec::new();
    while accepted.len() < names.len() {
        for (name, id) in invitations(member, &owner_name, &names)? {
            if !accepted.contains(&name) {
                member.command(&["invitations", "accept", "--", &id])?;
                accepted.push(name);
            }
        }
        check!(
            Instant::now() < deadline || accepted.len() == names.len(),
            "{member_name} got {} of {} invitations from {owner_name}",
            accepted.len(),
            names.len()
        );
        std::thread::sleep(Duration::from_secs(2));
    }
    let mut folders = Vec::new();
    for (_, name, owner_path) in made {
        let member_path = loop {
            // The synthetic directory interns a share's node when it is
            // listed; until then the entry has no path.
            let _ = fs::read_dir(member_mount.join(SHARED_DIR_NAME)).map(|d| d.count());
            let entry = shared_with_me(member)?
                .into_iter()
                .find(|e| e["name"].as_str() == Some(name.as_str()));
            if let Some(path) = entry
                .as_ref()
                .and_then(|e| e["path"].as_str())
                .filter(|p| !p.is_empty())
            {
                let path = member_mount.join(path);
                if path.is_dir() {
                    break path;
                }
            }
            check!(
                Instant::now() < deadline,
                "{name} did not show up under {SHARED_DIR_NAME}/ on {member_name}"
            );
            let _ = member.command(&[
                "refresh",
                &member_mount.join(SHARED_DIR_NAME).to_string_lossy(),
            ]);
            std::thread::sleep(Duration::from_secs(2));
        };
        println!(
            "[shares] {member_name} sees {name} at {}",
            member_path.display()
        );
        folders.push(SharedFolder {
            name,
            owner_path,
            member_path,
        });
    }
    Ok(Shares {
        owner: owner.clone(),
        member: member.clone(),
        folders,
    })
}

/// Wait until `path` holds `expected`, refreshing its folder through
/// `daemon` once events had `quiet` to bring it. Says whether a refresh was
/// needed.
fn arrives(
    daemon: &Daemon,
    path: &Path,
    expected: &[u8],
    quiet: Duration,
    timeout: Duration,
) -> Result<bool> {
    let started = Instant::now();
    let mut refreshed = false;
    loop {
        if read_io(path).is_ok_and(|d| d == expected) {
            return Ok(refreshed);
        }
        if started.elapsed() >= timeout {
            let now = read_io(path)
                .map(|d| format!("{} bytes", d.len()))
                .unwrap_or_else(|e| e.to_string());
            bail!(
                "{} did not arrive within {}s; it reads as {now}",
                path.display(),
                timeout.as_secs()
            );
        }
        if started.elapsed() >= quiet
            && let Some(parent) = path.parent()
        {
            let _ = daemon.command(&["refresh", &parent.to_string_lossy()]);
            refreshed = true;
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}

fn editor(ctx: &Ctx) -> Result<(Arc<Shares>, PathBuf, PathBuf)> {
    let shares = ctx.extra::<Shares>()?;
    let folder = shares.folder("editor")?;
    let (owner, member) = (folder.owner_path.clone(), folder.member_path.clone());
    Ok((shares, owner, member))
}

/// What A writes in an editor share reaches B byte for byte.
pub fn member_edit_reaches_owner(ctx: &mut Ctx) -> Result<()> {
    let (shares, owner_dir, member_dir) = editor(ctx)?;
    let name = format!("from the member {}.bin", hex_id(8));
    let payload = pattern(300 * 1024 + 1, &name);
    write_durable(&member_dir.join(&name), &payload)?;
    shares.member.wait_for_queue()?;
    let refreshed = arrives(
        &shares.owner,
        &owner_dir.join(&name),
        &payload,
        Duration::from_secs(30),
        shares.owner.timeout,
    )?;
    ctx.note("needed_refresh", refreshed);
    if refreshed {
        ctx.info("the owner saw the file only after a refresh");
    }
    Ok(())
}

/// What B writes in its shared folder shows up in A's mount, through events.
pub fn owner_write_reaches_member(ctx: &mut Ctx) -> Result<()> {
    let (shares, owner_dir, member_dir) = editor(ctx)?;
    let name = format!("from the owner {}.bin", hex_id(8));
    let payload = pattern(200 * 1024 + 3, &name);
    write_durable(&owner_dir.join(&name), &payload)?;
    shares.owner.wait_for_queue()?;
    let started = Instant::now();
    let refreshed = arrives(
        &shares.member,
        &member_dir.join(&name),
        &payload,
        Duration::from_secs(60),
        shares.member.timeout,
    )?;
    ctx.info(format!(
        "the member read it {:.1}s after the owner's upload{}",
        started.elapsed().as_secs_f64(),
        if refreshed { ", after a refresh" } else { "" }
    ));
    ctx.note("needed_refresh", refreshed);
    Ok(())
}

/// A file B renames while A has it open still reads through A's handle, and
/// A's listing follows the rename.
pub fn owner_renames_while_member_reads(ctx: &mut Ctx) -> Result<()> {
    let (shares, owner_dir, member_dir) = editor(ctx)?;
    let tag = hex_id(8);
    let (before, after) = (format!("open {tag}.bin"), format!("renamed {tag}.bin"));
    let payload = pattern(1024 * 1024 + 5, &before);
    write_durable(&owner_dir.join(&before), &payload)?;
    shares.owner.wait_for_queue()?;
    arrives(
        &shares.member,
        &member_dir.join(&before),
        &payload,
        Duration::from_secs(30),
        shares.member.timeout,
    )?;
    let mut handle = sys!(fs::File::open(member_dir.join(&before)))?;
    let mut head = vec![0; 4096];
    sys!(handle.read_exact(&mut head))?;
    sys!(fs::rename(owner_dir.join(&before), owner_dir.join(&after)))?;
    shares.owner.wait_for_queue()?;
    let mut rest = Vec::new();
    sys!(handle.read_to_end(&mut rest))?;
    head.extend(rest);
    check_bytes(&head, &payload, "the open file after the owner renamed it")?;
    drop(handle);
    let deadline = Instant::now() + shares.member.timeout;
    loop {
        let names = super::contract::list(&member_dir)?;
        if names.contains(&after) && !names.contains(&before) {
            break;
        }
        check!(
            Instant::now() < deadline,
            "the member's listing did not follow the rename: {names:?}"
        );
        let _ = shares
            .member
            .command(&["refresh", &member_dir.to_string_lossy()]);
        std::thread::sleep(Duration::from_secs(2));
    }
    check_bytes(
        &read(&member_dir.join(&after))?,
        &payload,
        "the renamed file through the member's mount",
    )
}

/// Both accounts edit one file while A's sync is paused: A keeps exactly one
/// conflict copy, and neither edit is lost.
pub fn conflicting_edits(ctx: &mut Ctx) -> Result<()> {
    let (shares, owner_dir, member_dir) = editor(ctx)?;
    let name = format!("{INTENDED_CONFLICT}{}.txt", hex_id(8));
    let original = b"both accounts start from this\n".repeat(10);
    write_durable(&owner_dir.join(&name), &original)?;
    shares.owner.wait_for_queue()?;
    arrives(
        &shares.member,
        &member_dir.join(&name),
        &original,
        Duration::from_secs(30),
        shares.member.timeout,
    )?;
    let ours = b"the member's edit\n".repeat(11);
    let theirs = b"the owner's edit\n".repeat(12);
    {
        shares.member.command(&["sync", "pause", "--for", "10m"])?;
        let outcome = (|| -> Result<()> {
            write_durable(&member_dir.join(&name), &ours)?;
            std::thread::sleep(Duration::from_secs(2));
            write_durable(&owner_dir.join(&name), &theirs)?;
            // The write reaches the queue a moment after the close. Without
            // this the member resumed first, and the owner's edit was the one
            // kept as a copy.
            let revision =
                |i: &Value| i["kind"] == "revision" && str_field(i, "path").ends_with(&name);
            shares.owner.queued(revision, 1, 5.0)?;
            shares.owner.wait_for_queue()
        })();
        shares.member.command(&["sync", "resume"])?;
        outcome?;
    }
    shares.member.wait_for_queue()?;
    let _ = shares
        .member
        .command(&["refresh", &member_dir.to_string_lossy()]);
    let copies: Vec<String> = conflict_copies(&member_dir)
        .into_iter()
        .filter(|c| c.contains(name.trim_end_matches(".txt")))
        .collect();
    check!(
        copies.len() == 1,
        "the member has {} conflict copies of {name}: {copies:?}",
        copies.len()
    );
    let main = read(&member_dir.join(&name))?;
    let copy = read(&member_dir.join(&copies[0]))?;
    let mut both = [main, copy];
    both.sort();
    let mut wanted = [ours.clone(), theirs.clone()];
    wanted.sort();
    check!(
        both == wanted,
        "the file and its conflict copy do not hold the two edits"
    );
    Ok(())
}

/// When B stops sharing, the folder leaves A's mount and A queues nothing
/// for it.
pub fn revoked_share_goes_away(ctx: &mut Ctx) -> Result<()> {
    let shares = ctx.extra::<Shares>()?;
    let folder = shares.folder("revoked")?;
    let member_mount = shares.member.mountpoint()?;
    check!(
        folder.member_path.is_dir(),
        "{} is not there before the revocation",
        folder.member_path.display()
    );
    shares
        .owner
        .command(&["unshare", &folder.owner_path.to_string_lossy()])?;
    let deadline = Instant::now() + shares.member.timeout;
    loop {
        let listed = shared_with_me(&shares.member)?
            .iter()
            .any(|e| e["name"].as_str() == Some(folder.name.as_str()));
        if !listed && !folder.member_path.exists() {
            break;
        }
        check!(
            Instant::now() < deadline,
            "{} is still {} after the owner stopped sharing",
            folder.name,
            if listed {
                "listed as shared"
            } else {
                "in the mount"
            }
        );
        let _ = shares.member.command(&[
            "refresh",
            &member_mount.join(SHARED_DIR_NAME).to_string_lossy(),
        ]);
        std::thread::sleep(Duration::from_secs(3));
    }
    let attempt = fs::write(
        folder.member_path.join("after revocation.txt"),
        b"nowhere to go",
    );
    check!(
        attempt.is_err(),
        "a write into the revoked share was accepted"
    );
    let queued: Vec<String> = shares
        .member
        .queue()?
        .iter()
        .filter_map(|i| i["path"].as_str())
        .filter(|p| p.contains(&folder.name))
        .map(str::to_owned)
        .collect();
    check!(
        queued.is_empty(),
        "the member queued work for the revoked share: {queued:?}"
    );
    Ok(())
}

pub fn share_cases() -> Vec<Case> {
    use crate::case::Tag::Share;
    vec![
        Case::new(
            "an edit by the member reaches the owner byte for byte",
            member_edit_reaches_owner,
        )
        .live()
        .tag(Share),
        Case::new(
            "a write by the owner shows up in the member's mount",
            owner_write_reaches_member,
        )
        .live()
        .tag(Share),
        Case::new(
            "a rename by the owner while the member reads the file",
            owner_renames_while_member_reads,
        )
        .live()
        .tag(Share),
        Case::new(
            "both accounts edit one file: one conflict copy, no edit lost",
            conflicting_edits,
        )
        .live()
        .tag(Share),
        Case::new(
            "a share the owner revokes leaves the member's mount",
            revoked_share_goes_away,
        )
        .live()
        .tag(Share),
    ]
}
