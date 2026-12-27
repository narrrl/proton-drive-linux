//! Changes made in quick succession, as a program or a user makes them, whose
//! end on Drive has gone wrong before.
//!
//! Each case makes its changes in an ordinary folder first. The mount has to
//! end the same, here and on Drive, in three ways: with the changes queued
//! while sync is paused, with uploads running as they are made, and with the
//! daemon killed right after them.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU32;
use std::time::{Duration, Instant};

use anyhow::Result;

use super::regressions::Paused;
use crate::case::{Case, Ctx, Tag, on_first_targets, skip};
use crate::daemon::Daemon;
use crate::util::{check_bytes, hex_id, pattern, read, write_durable};

/// How many targets of a run make the changes. They go through the same queue
/// on every on-demand folder.
const TARGETS: u32 = 2;

/// Every path below a folder: its bytes, or `None` for a folder.
type Tree = BTreeMap<PathBuf, Option<Vec<u8>>>;

type Change = fn(&Path) -> Result<()>;

#[derive(Clone, Copy)]
enum Way {
    Queued,
    AtOnce,
    Killed,
}

impl Way {
    fn name(self) -> &'static str {
        match self {
            Way::Queued => "queued",
            Way::AtOnce => "at once",
            Way::Killed => "killed",
        }
    }
}

fn tree(root: &Path) -> Result<Tree> {
    let mut found = Tree::new();
    let mut open = vec![root.to_owned()];
    while let Some(dir) = open.pop() {
        for entry in sys!(fs::read_dir(&dir))? {
            let path = sys!(entry)?.path();
            let below = path.strip_prefix(root)?.to_owned();
            if path.is_dir() {
                found.insert(below, None);
                open.push(path);
            } else {
                found.insert(below, Some(read(&path)?));
            }
        }
    }
    Ok(found)
}

fn same(found: &Tree, expected: &Tree, when: &str) -> Result<()> {
    let (names, wanted): (Vec<_>, Vec<_>) = (found.keys().collect(), expected.keys().collect());
    check!(
        names == wanted,
        "{when} the folder has {names:?}, expected {wanted:?}"
    );
    for (path, data) in expected {
        let what = format!("{} {when}", path.display());
        match (&found[path], data) {
            (Some(found), Some(data)) => check_bytes(found, data, &what)?,
            (found, data) => check!(
                found.is_some() == data.is_some(),
                "{what}: a file and a folder changed places"
            ),
        }
    }
    Ok(())
}

/// What `before` and then `change` leave in an ordinary folder.
fn reference(before: Change, change: Change) -> Result<Tree> {
    let dir = std::env::temp_dir().join(format!("pdfs-acceptance-replay-{}", hex_id(8)));
    sys!(fs::create_dir(&dir))?;
    let left = before(&dir)
        .and_then(|()| change(&dir))
        .and_then(|()| tree(&dir));
    sys!(fs::remove_dir_all(&dir))?;
    left
}

fn replay(ctx: &mut Ctx, runs: &AtomicU32, before: Change, change: Change) -> Result<()> {
    let daemon = ctx.require_mount("a mirror folder makes its changes in its own passes")?;
    if ctx.peer.is_some() {
        return Err(skip("covered on the account's own folders"));
    }
    on_first_targets(runs, TARGETS)?;
    let expected = reference(before, change)?;
    for way in [Way::Queued, Way::AtOnce, Way::Killed] {
        if matches!(way, Way::Killed) && daemon.pid().is_none() {
            ctx.info("not killed: the daemon is not a child of this run");
            continue;
        }
        // The cases of a target share its root.
        let folder = ctx.path(format!("{} {}", way.name(), hex_id(8)));
        sys!(fs::create_dir(&folder))?;
        before(&folder)?;
        daemon.wait_for_queue()?;
        match way {
            Way::AtOnce => change(&folder)?,
            Way::Queued => {
                let _paused = Paused::new(&daemon)?;
                change(&folder)?;
            }
            Way::Killed => {
                let _paused = Paused::new(&daemon)?;
                change(&folder)?;
                daemon.crash()?;
                wait_until_listed(&folder)?;
                same(&tree(&folder)?, &expected, "after the kill")?;
            }
        }
        same(&tree(&folder)?, &expected, way.name())?;
        settled(&daemon, &folder)?;
        same(
            &tree(&folder)?,
            &expected,
            &format!("on Drive, {},", way.name()),
        )?;
    }
    Ok(())
}

/// Wait until the changes are on Drive, and drop what is cached here, so that
/// the next listing and the next reads come from there.
fn settled(daemon: &Daemon, folder: &Path) -> Result<()> {
    daemon.wait_for_queue()?;
    let folder = folder.to_string_lossy();
    daemon.command(&["pin", &folder])?;
    daemon.command(&["unpin", &folder])?;
    daemon.command(&["refresh", &folder])?;
    Ok(())
}

/// The folders of a daemon that has just come up may still be mounting.
fn wait_until_listed(folder: &Path) -> Result<()> {
    let deadline = Instant::now() + Duration::from_secs(60);
    while fs::read_dir(folder).is_err() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(200));
    }
    sys!(fs::read_dir(folder)).map(drop)
}

fn write(root: &Path, name: &str, seed: &str) -> Result<()> {
    write_durable(&root.join(name), &pattern(3000 + 100 * seed.len(), seed))
}

fn rename(root: &Path, from: &str, to: &str) -> Result<()> {
    sys!(fs::rename(root.join(from), root.join(to)))
}

fn remove(root: &Path, name: &str) -> Result<()> {
    sys!(fs::remove_file(root.join(name)))
}

fn mkdir(root: &Path, name: &str) -> Result<()> {
    sys!(fs::create_dir(root.join(name)))
}

fn swap(root: &Path, one: &str, two: &str) -> Result<()> {
    rename(root, one, "between.txt")?;
    rename(root, two, one)?;
    rename(root, "between.txt", two)
}

/// Two files swap their names, and so do two that have never been on Drive.
fn swapped_names(ctx: &mut Ctx) -> Result<()> {
    static RUNS: AtomicU32 = AtomicU32::new(0);
    replay(
        ctx,
        &RUNS,
        |dir| {
            write(dir, "one.txt", "one")?;
            write(dir, "two.txt", "the second")
        },
        |dir| {
            swap(dir, "one.txt", "two.txt")?;
            write(dir, "new one.txt", "new")?;
            write(dir, "new two.txt", "new, the second")?;
            swap(dir, "new one.txt", "new two.txt")
        },
    )
}

/// A folder moves into a new one that took its name.
fn folder_into_its_name(ctx: &mut Ctx) -> Result<()> {
    static RUNS: AtomicU32 = AtomicU32::new(0);
    replay(
        ctx,
        &RUNS,
        |dir| {
            mkdir(dir, "work")?;
            write(dir, "work/inside.txt", "inside")
        },
        |dir| {
            rename(dir, "work", "old work")?;
            mkdir(dir, "work")?;
            rename(dir, "old work", "work/work")?;
            write(dir, "work/beside.txt", "beside")
        },
    )
}

/// A file goes into a folder, is edited there and comes back out, and the
/// folder is deleted. So does one made in a folder that is new itself.
fn out_of_a_deleted_folder(ctx: &mut Ctx) -> Result<()> {
    static RUNS: AtomicU32 = AtomicU32::new(0);
    replay(
        ctx,
        &RUNS,
        |dir| {
            mkdir(dir, "folder")?;
            write(dir, "folder/goes.txt", "goes")?;
            write(dir, "stays.txt", "stays")
        },
        |dir| {
            rename(dir, "stays.txt", "folder/stays.txt")?;
            write(dir, "folder/stays.txt", "stays, edited in the folder")?;
            rename(dir, "folder/stays.txt", "stays.txt")?;
            sys!(fs::remove_dir_all(dir.join("folder")))?;
            mkdir(dir, "new folder")?;
            write(dir, "new folder/made there.txt", "made there")?;
            rename(dir, "new folder/made there.txt", "made there.txt")?;
            sys!(fs::remove_dir(dir.join("new folder")))
        },
    )
}

/// Files are deleted and made again under the same names, and renamed as
/// they upload.
fn names_used_again(ctx: &mut Ctx) -> Result<()> {
    static RUNS: AtomicU32 = AtomicU32::new(0);
    replay(
        ctx,
        &RUNS,
        |dir| write(dir, "note.txt", "note"),
        |dir| {
            remove(dir, "note.txt")?;
            write(dir, "note.txt", "note, made again")?;
            rename(dir, "note.txt", "other.txt")?;
            remove(dir, "other.txt")?;
            write(dir, "other.txt", "other")?;
            write(dir, "note.txt", "note, the third")?;
            write(dir, "download.bin", "download")?;
            rename(dir, "download.bin", "download (1).bin")?;
            rename(dir, "download (1).bin", "done.bin")?;
            write(dir, "download.bin", "the next download")
        },
    )
}

/// Programs save by renaming a new file over the old one. Another file is
/// deleted as soon as it is made, and one is renamed.
fn saved_by_rename(ctx: &mut Ctx) -> Result<()> {
    static RUNS: AtomicU32 = AtomicU32::new(0);
    replay(
        ctx,
        &RUNS,
        |dir| {
            write(dir, "saved.txt", "saved")?;
            write(dir, "before.txt", "renamed")
        },
        |dir| {
            for n in 0..3 {
                write(dir, "saved.new", &format!("saved again, {n}"))?;
                rename(dir, "saved.new", "saved.txt")?;
            }
            write(dir, "short lived.txt", "short lived")?;
            remove(dir, "short lived.txt")?;
            rename(dir, "before.txt", "after.txt")
        },
    )
}

pub fn replay_cases() -> Vec<Case> {
    let case = |name, run| Case::new(name, run).live().scale(2).tag(Tag::Regression);
    vec![
        case(
            "regression B404: files swap names, new ones too",
            swapped_names,
        ),
        case(
            "regression B412: a folder moves into a new one of its name",
            folder_into_its_name,
        ),
        case(
            "regression B424: a file moved back out outlives its folder",
            out_of_a_deleted_folder,
        ),
        case(
            "regression B419: names deleted, renamed and used again",
            names_used_again,
        ),
        case(
            "regression B386: a file saved by renaming over it",
            saved_by_rename,
        ),
    ]
}
