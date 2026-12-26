//! Runs of a mirrored folder (`docs/TESTING.md`, "Mirror runs").
//!
//! A mirror is a plain folder on disk, so nothing here goes through a mount:
//! programs change `local/` whenever they like, other devices change its folder
//! on Drive, and the engine brings the two together. A run changes both sides
//! in rounds, with the daemon running, stopped or without a link, and lets the
//! engine settle after each. Then it checks:
//!
//! 1. **Convergence.** The folder on disk is the folder on Drive.
//! 2. **One writer.** `mine/` is what the local [`Model`] says and `theirs/`
//!    what the other device made, with no conflict copy in either.
//! 3. **Two writers.** Where both sides wrote a file in `shared/` in the same
//!    round, both contents are there, one of them as a conflict copy. A file one
//!    side wrote and the other deleted keeps what was written.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use pdfs_store::db::Db;

use super::daemon::{Daemon, scratch, take_logged, wait_until};
use super::fake_drive::{FakeClient, FakeDrive, Faults};
use super::kill::perform;
use super::model::{Model, Tree, data, join, name_of, parent_of};
use super::rng::Rng;
use super::run::{contents, diff, is_conflict_copy, read_tree, subtree};

pub(crate) struct Profile {
    pub(crate) name: &'static str,
    pub(crate) rounds: usize,
    /// Changes made on each side in a round.
    pub(crate) changes: usize,
    pub(crate) faults: fn() -> Faults,
    /// Whether the link goes down and the daemon stops during a round.
    pub(crate) outages: bool,
    /// How long the two sides may take to agree after a round.
    pub(crate) settle_budget: Duration,
}

/// The mirrored folder on Drive.
const REMOTE: &str = "mirrored";

struct Run {
    profile: &'static Profile,
    dir: PathBuf,
    drive: Arc<FakeDrive>,
    client: FakeClient,
    daemon: Option<Daemon>,
    mine: Model,
    theirs: Tree,
    /// Contents written to a file of `shared/` that nobody has replaced since,
    /// with the file.
    owed: Vec<(String, Vec<u8>)>,
    log: Vec<String>,
    started: Instant,
}

/// Run `profile` on `seed`. It answers a report of what went wrong, if
/// anything did.
pub(crate) fn run(seed: u64, profile: &'static Profile) -> Result<(), String> {
    let mut rng = Rng::new(seed);
    let dir = scratch(&format!("{}-{seed}", profile.name));
    let drive = FakeDrive::new();
    let client = drive.client(rng.next_u64(), (profile.faults)());
    take_logged();
    let mut run = Run {
        profile,
        dir: dir.clone(),
        drive,
        client,
        daemon: None,
        mine: Model::default(),
        theirs: Tree::new(),
        owed: Vec::new(),
        log: Vec::new(),
        started: Instant::now(),
    };
    let outcome = run.execute(&mut rng);
    if let Some(daemon) = run.daemon.take() {
        let _ = daemon.stop();
    }
    outcome.map_err(|failure| {
        let steps = run.log.join("\n");
        let _ = std::fs::write(dir.join("steps.log"), format!("{steps}\n"));
        let _ = std::fs::write(dir.join("daemon.log"), take_logged().join("\n"));
        format!(
            "{} seed {seed} failed: {failure}\nreplay with PDFS_SIM_SEED={seed}; state kept in {}\n{steps}",
            profile.name,
            dir.display(),
        )
    })?;
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

impl Run {
    fn execute(&mut self, rng: &mut Rng) -> Result<(), String> {
        let remote = self.drive.device().mkdir(REMOTE);
        for folder in ["theirs", "shared"] {
            self.drive.device().mkdir(&format!("{REMOTE}/{folder}"));
        }
        std::fs::create_dir_all(self.local().join("mine")).map_err(|e| e.to_string())?;
        // The database is made by a first start.
        self.start()?;
        self.stop();
        Db::open(&self.dir.join("pdfs.db"))
            .and_then(|db| {
                db.sync_folder_add(&self.local().to_string_lossy(), &remote.to_string(), "")
            })
            .map_err(|e| format!("adding the folder: {e}"))?;
        self.start()?;
        self.settled()?;
        for _ in 0..self.profile.rounds {
            let outage = self.profile.outages.then(|| rng.below(3));
            match outage {
                Some(0) => self.stop(),
                Some(1) => {
                    self.note("the link goes down".into());
                    self.client.set_online(false);
                }
                _ => {}
            }
            for _ in 0..self.profile.changes {
                self.change_mine(rng)?;
                self.change_theirs(rng);
                if rng.chance(0.4) {
                    self.change_shared(rng)?;
                }
                std::thread::sleep(Duration::from_millis(rng.below(250)));
            }
            self.client.set_online(true);
            if self.daemon.is_none() {
                self.start()?;
            }
            self.settled()?;
        }
        Ok(())
    }

    /// One call of a local program in `mine/`.
    fn change_mine(&mut self, rng: &mut Rng) -> Result<(), String> {
        let op = self.mine.next_op(rng);
        let expected = self.mine.apply(&op);
        let actual = perform(&self.local().join("mine"), &op)
            .map_err(|error| error.raw_os_error().unwrap_or(libc::EIO));
        self.note(format!("mine: {} = {actual:?}", op.describe()));
        match actual == expected {
            true => Ok(()),
            false => Err(format!(
                "the engine got in the way of {}: {actual:?}, expected {expected:?}",
                op.describe()
            )),
        }
    }

    /// One change by the other device in `theirs/`.
    fn change_theirs(&mut self, rng: &mut Rng) {
        const NAMES: [&str; 5] = ["a.txt", "b.txt", "c.bin", "d", "e.md"];
        let device = self.drive.device();
        let on_drive = |path: &str| format!("{REMOTE}/theirs/{path}");
        let paths: Vec<String> = self.theirs.keys().cloned().collect();
        let folders: Vec<String> = std::iter::once(String::new())
            .chain(paths.iter().filter(|p| self.theirs[*p].is_none()).cloned())
            .collect();
        let folder = rng.pick(&folders).expect("the top is one").clone();
        let below = |path: &str, top: &str| path == top || path.starts_with(&format!("{top}/"));
        let picked = rng.pick(&paths).cloned();
        let line = match (rng.below(100), picked) {
            (0..15, _) => {
                let path = join(&folder, rng.pick(&["x", "y"]).expect("names"));
                if self.theirs.contains_key(&path) || path.matches('/').count() > 2 {
                    return;
                }
                device.mkdir(&on_drive(&path));
                self.theirs.insert(path.clone(), None);
                format!("mkdir {path}")
            }
            (15..35, Some(path)) => {
                device.trash(&on_drive(&path));
                self.theirs.retain(|other, _| !below(other, &path));
                format!("trash {path}")
            }
            (35..55, Some(path)) => {
                let name = rng.pick(&NAMES).expect("names");
                let to = join(parent_of(&path), name);
                if self.theirs.contains_key(&to) {
                    return;
                }
                device.rename(&on_drive(&path), name);
                let moved: Vec<String> = paths.into_iter().filter(|p| below(p, &path)).collect();
                for from in moved {
                    let entry = self.theirs.remove(&from).expect("listed above");
                    self.theirs
                        .insert(format!("{to}{}", &from[path.len()..]), entry);
                }
                format!("rename {path} -> {to}")
            }
            _ => {
                let path = join(&folder, rng.pick(&NAMES).expect("names"));
                if self.theirs.get(&path).is_some_and(Option::is_none) {
                    return;
                }
                let bytes = data(rng);
                device.write(&on_drive(&path), &bytes);
                let line = format!("write {path} ({} bytes)", bytes.len());
                self.theirs.insert(path, Some(bytes));
                line
            }
        };
        self.note(format!("theirs: {line}"));
    }

    /// Both sides change one file of `shared/`, each without knowing what the
    /// other does: a file nobody touched yet in this round.
    fn change_shared(&mut self, rng: &mut Rng) -> Result<(), String> {
        let name = format!("s{}.txt", rng.below(6));
        let path = format!("shared/{name}");
        let on_drive = format!("{REMOTE}/{path}");
        let touched = format!("touched {path}");
        let round = self.log.iter().rev().take_while(|l| !l.contains("settled"));
        if round.clone().any(|line| line.contains(&touched)) {
            return Ok(());
        }
        let local = self.local().join(&path);
        // Unlike any other, so it can be found again whatever it is called.
        let mut content = |side: &str| {
            format!(
                "{side} {} {}",
                rng.next_u64(),
                "x".repeat(rng.below(9) as usize)
            )
            .into_bytes()
        };
        let (ours, others) = (content("ours"), content("theirs"));
        let known = local.exists() && self.drive.lookup(&on_drive).is_some();
        self.owed.retain(|(file, _)| *file != name);
        let write = |bytes: &[u8]| std::fs::write(&local, bytes).map_err(|e| e.to_string());
        let what = match rng.below(4) {
            0 if known => {
                self.drive.device().trash(&on_drive);
                write(&ours)?;
                self.owed.push((name, ours));
                "written here, deleted there"
            }
            1 if known => {
                std::fs::remove_file(&local).map_err(|e| e.to_string())?;
                self.drive.device().write(&on_drive, &others);
                self.owed.push((name, others));
                "deleted here, written there"
            }
            _ => {
                write(&ours)?;
                self.drive.device().write(&on_drive, &others);
                self.owed.push((name.clone(), ours));
                self.owed.push((name, others));
                "written on both sides"
            }
        };
        self.note(format!("{touched}: {what}"));
        Ok(())
    }

    /// Wait until both sides agree and hold what they should.
    fn settled(&mut self) -> Result<(), String> {
        let mut wrong = String::new();
        let settled = wait_until(self.profile.settle_budget, || {
            wrong = self.difference();
            wrong.is_empty()
        });
        if !settled {
            return Err(format!("the two sides do not settle\n{wrong}"));
        }
        self.note("settled".into());
        Ok(())
    }

    fn difference(&self) -> String {
        let local = read_tree(&self.local());
        let drive = subtree(&contents(self.drive.tree()), REMOTE);
        let mut wrong = diff(&local, &drive, "the disk", "Drive");
        let part = |folder| subtree(&local, folder);
        wrong += &diff(self.mine.tree(), &part("mine"), "the model", "mine/");
        wrong += &diff(&self.theirs, &part("theirs"), "the device", "theirs/");
        let shared = part("shared");
        let there: BTreeSet<&Vec<u8>> = shared.values().flatten().collect();
        for (name, content) in &self.owed {
            if !there.contains(content) {
                wrong += &format!(
                    "  shared/{name}: {:?} is gone\n",
                    String::from_utf8_lossy(content)
                );
            }
        }
        // A copy is only for a file both sides wrote.
        for path in shared.keys().filter(|path| is_conflict_copy(path)) {
            let stem = name_of(path).split(' ').next().unwrap_or_default();
            if !self
                .log
                .iter()
                .any(|l| l.contains(&format!("shared/{stem}.txt: written on both")))
            {
                wrong += &format!("  shared/{path}: a conflict copy of a file with one writer\n");
            }
        }
        wrong
    }

    fn local(&self) -> PathBuf {
        self.dir.join("local")
    }

    fn start(&mut self) -> Result<(), String> {
        self.note("the daemon starts".into());
        let mut last = None;
        let up = wait_until(Duration::from_secs(20), || {
            match Daemon::start(&self.dir, self.client.clone()) {
                Ok(daemon) => {
                    self.daemon = Some(daemon);
                    true
                }
                Err(error) => {
                    last = Some(error);
                    false
                }
            }
        });
        match up {
            true => Ok(()),
            false => Err(format!("the daemon does not start: {last:?}")),
        }
    }

    fn stop(&mut self) {
        if let Some(daemon) = self.daemon.take() {
            self.note("the daemon stops".into());
            let _ = daemon.stop();
        }
    }

    fn note(&mut self, line: String) {
        let at = self.started.elapsed().as_secs_f64();
        self.log.push(format!("{at:>8.3}s {line}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static GOOD_LINK: Profile = Profile {
        name: "mirror-lan",
        rounds: 3,
        changes: 8,
        faults: Faults::lan,
        outages: false,
        settle_budget: Duration::from_secs(60),
    };

    static OUTAGES: Profile = Profile {
        name: "mirror-outages",
        rounds: 4,
        changes: 8,
        faults: Faults::lan,
        outages: true,
        settle_budget: Duration::from_secs(90),
    };

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse --lib sim::mirror -- --ignored`"]
    fn a_mirror_and_another_device_agree() {
        super::super::run::run_each_seed(3, 1, |seed| run(seed, &GOOD_LINK));
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse --lib sim::mirror -- --ignored`"]
    fn a_mirror_catches_up_after_an_outage() {
        super::super::run::run_each_seed(3, 1, |seed| run(seed, &OUTAGES));
    }
}
