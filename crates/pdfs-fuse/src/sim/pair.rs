//! Runs of two computers that mirror one folder (`docs/development/testing.md`,
//! "Two computers").
//!
//! The [mirror runs](super::mirror) play the other device from a script, which
//! changes Drive at once and never answers what this daemon does. Here both
//! sides are daemons, each with a folder, a database and a link of its own, on
//! one Drive, as after `pdfs devices join`. Programs change both folders in
//! rounds, while either daemon may be stopped or without a link. After each
//! round:
//!
//! 1. **Convergence.** Both folders on disk are the folder on Drive.
//! 2. **One writer.** `one/` and `two/` are what the [`Model`] of the computer
//!    that writes them says, with no conflict copy in either.
//! 3. **Two writers.** What either computer wrote to a file of `shared/` is
//!    there, whatever the other did to that file meanwhile.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use pdfs_store::db::Db;

use super::daemon::{Daemon, scratch, take_logged, wait_until};
use super::fake_drive::{FakeClient, FakeDrive, Faults};
use super::kill::perform;
use super::model::{Model, name_of};
use super::rng::Rng;
use super::run::{contents, diff, is_conflict_copy, read_tree, subtree};

pub(crate) struct Profile {
    pub(crate) name: &'static str,
    pub(crate) rounds: usize,
    /// Changes made on each computer in a round.
    pub(crate) changes: usize,
    pub(crate) faults: fn() -> Faults,
    /// Whether a daemon stops or loses its link during a round.
    pub(crate) outages: bool,
    /// How long the three sides may take to agree after a round.
    pub(crate) settle_budget: Duration,
}

/// The folder on Drive that both computers mirror.
const REMOTE: &str = "mirrored";

struct Computer {
    /// The folder only this computer writes.
    own: &'static str,
    dir: PathBuf,
    client: FakeClient,
    daemon: Option<Daemon>,
    model: Model,
}

impl Computer {
    fn local(&self) -> PathBuf {
        self.dir.join("local")
    }

    fn start(&mut self) -> Result<(), String> {
        let daemon = Daemon::start_retrying(&self.dir, &self.client)
            .map_err(|error| format!("the daemon of {} does not start: {error}", self.own))?;
        self.daemon = Some(daemon);
        Ok(())
    }

    fn stop(&mut self) {
        if let Some(daemon) = self.daemon.take() {
            let _ = daemon.stop();
        }
    }
}

struct Run {
    profile: &'static Profile,
    dir: PathBuf,
    drive: Arc<FakeDrive>,
    computers: [Computer; 2],
    /// Contents written to a file of `shared/` that nobody has replaced since,
    /// with the file.
    owed: Vec<(String, Vec<u8>)>,
    /// Files of `shared/` changed in this round.
    touched: BTreeSet<String>,
    /// Files of `shared/` that both computers changed at some time: only these
    /// may have a conflict copy.
    contested: BTreeSet<String>,
    moves: usize,
    log: Vec<String>,
    started: Instant,
}

/// Run `profile` on `seed`. It answers a report of what went wrong, if
/// anything did.
pub(crate) fn run(seed: u64, profile: &'static Profile) -> Result<(), String> {
    let mut rng = Rng::new(seed);
    let dir = scratch(&format!("{}-{seed}", profile.name));
    let drive = FakeDrive::new();
    take_logged();
    let mut computer = |own: &'static str| Computer {
        own,
        dir: dir.join(own),
        client: drive.client(rng.next_u64(), (profile.faults)()),
        daemon: None,
        model: Model::default(),
    };
    let computers = [computer("one"), computer("two")];
    let mut run = Run {
        profile,
        dir: dir.clone(),
        drive,
        computers,
        owed: Vec::new(),
        touched: BTreeSet::new(),
        contested: BTreeSet::new(),
        moves: 0,
        log: Vec::new(),
        started: Instant::now(),
    };
    let outcome = run.execute(&mut rng);
    for computer in &mut run.computers {
        computer.stop();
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
    let _ = std::fs::remove_dir_all(&run.dir);
    Ok(())
}

impl Run {
    fn execute(&mut self, rng: &mut Rng) -> Result<(), String> {
        let remote = self.drive.device().mkdir(REMOTE);
        for folder in ["one", "two", "shared"] {
            self.drive.device().mkdir(&format!("{REMOTE}/{folder}"));
        }
        for computer in &mut self.computers {
            std::fs::create_dir_all(computer.local()).map_err(|e| e.to_string())?;
            // The database is made by a first start.
            computer.start()?;
            computer.stop();
            Db::open(&computer.dir.join("pdfs.db"))
                .and_then(|db| {
                    let local = computer.local();
                    db.sync_folder_add(&local.to_string_lossy(), &remote.to_string(), "")
                })
                .map_err(|e| format!("adding the folder: {e}"))?;
            computer.start()?;
        }
        self.settled()?;
        for _ in 0..self.profile.rounds {
            self.touched.clear();
            if self.profile.outages {
                self.break_one(rng);
            }
            for _ in 0..self.profile.changes {
                for at in 0..2 {
                    self.change_own(at, rng)?;
                }
                if rng.chance(0.5) {
                    self.change_shared(rng)?;
                }
                std::thread::sleep(Duration::from_millis(rng.below(250)));
            }
            for computer in &mut self.computers {
                computer.client.set_online(true);
                if computer.daemon.is_none() {
                    computer.start()?;
                }
            }
            self.settled()?;
        }
        Ok(())
    }

    /// Stop the daemon of one computer, or take its link, or neither.
    fn break_one(&mut self, rng: &mut Rng) {
        let computer = &mut self.computers[rng.below(2) as usize];
        let what = match rng.below(3) {
            0 => {
                computer.stop();
                "its daemon stops"
            }
            1 => {
                computer.client.set_online(false);
                "its link goes down"
            }
            _ => return,
        };
        let line = format!("{}: {what}", computer.own);
        self.note(line);
    }

    /// One call of a program in the folder only its computer writes.
    fn change_own(&mut self, at: usize, rng: &mut Rng) -> Result<(), String> {
        let computer = &mut self.computers[at];
        let op = computer.model.next_op(rng);
        let expected = computer.model.apply(&op);
        let actual = perform(&computer.local().join(computer.own), &op)
            .map_err(|error| error.raw_os_error().unwrap_or(libc::EIO));
        let own = computer.own;
        self.note(format!("{own}: {} = {actual:?}", op.describe()));
        match actual == expected {
            true => Ok(()),
            false => Err(format!(
                "the engine got in the way of {}: {actual:?}, expected {expected:?}",
                op.describe()
            )),
        }
    }

    /// Both computers change one file of `shared/` that nobody touched yet in
    /// this round, neither knowing what the other does.
    fn change_shared(&mut self, rng: &mut Rng) -> Result<(), String> {
        let name = format!("s{}.txt", rng.below(6));
        if !self.touched.insert(name.clone()) {
            return Ok(());
        }
        let first = rng.below(2) as usize;
        let [here, there] = [first, 1 - first].map(|at| self.computers[at].local().join("shared"));
        // Unlike any other, so it can be found again whatever it is called.
        let mut content = |at: usize| {
            let filler = "x".repeat(rng.below(9) as usize);
            format!("{at} {} {filler}", rng.next_u64()).into_bytes()
        };
        let (ours, others) = (content(first), content(1 - first));
        let kind = rng.below(5);
        let known = here.join(&name).exists() && there.join(&name).exists();
        let failed = |e: std::io::Error| format!("shared/{name}: {e}");
        let what = match kind {
            0 if known => {
                std::fs::remove_file(there.join(&name)).map_err(failed)?;
                std::fs::write(here.join(&name), &ours).map_err(failed)?;
                self.owed.retain(|(file, _)| *file != name);
                self.owed.push((name.clone(), ours));
                "written on one, deleted on the other".to_owned()
            }
            1 if known => {
                self.moves += 1;
                let to = format!("moved{}.txt", self.moves);
                std::fs::rename(here.join(&name), here.join(&to)).map_err(failed)?;
                std::fs::write(there.join(&name), &others).map_err(failed)?;
                self.owed.retain(|(file, _)| *file != name);
                self.owed.push((name.clone(), others));
                self.contested.insert(to.clone());
                format!("renamed to {to} on one, written on the other")
            }
            _ => {
                std::fs::write(here.join(&name), &ours).map_err(failed)?;
                std::fs::write(there.join(&name), &others).map_err(failed)?;
                self.owed.retain(|(file, _)| *file != name);
                self.owed.push((name.clone(), ours));
                self.owed.push((name.clone(), others));
                "written on both".to_owned()
            }
        };
        self.note(format!("shared/{name}: {what}"));
        self.contested.insert(name);
        Ok(())
    }

    /// Wait until all sides agree and hold what they should.
    fn settled(&mut self) -> Result<(), String> {
        let mut wrong = String::new();
        let settled = wait_until(self.profile.settle_budget, || {
            wrong = self.difference();
            wrong.is_empty()
        });
        if !settled {
            return Err(format!("the computers do not settle\n{wrong}"));
        }
        self.note("settled".into());
        Ok(())
    }

    fn difference(&self) -> String {
        let drive = subtree(&contents(self.drive.tree()), REMOTE);
        let mut wrong = String::new();
        for computer in &self.computers {
            let local = read_tree(&computer.local());
            wrong += &diff(&local, &drive, computer.own, "Drive");
            wrong += &diff(
                computer.model.tree(),
                &subtree(&drive, computer.own),
                &format!("the model of {}", computer.own),
                "Drive",
            );
        }
        let shared = subtree(&drive, "shared");
        let there: BTreeSet<&Vec<u8>> = shared.values().flatten().collect();
        for (name, content) in &self.owed {
            if !there.contains(content) {
                wrong += &format!(
                    "  shared/{name}: {:?} is gone\n",
                    String::from_utf8_lossy(content)
                );
            }
        }
        for path in shared.keys().filter(|path| is_conflict_copy(path)) {
            let stem = name_of(path).split(' ').next().unwrap_or_default();
            if !self.contested.contains(&format!("{stem}.txt")) {
                wrong += &format!("  shared/{path}: a conflict copy of a file with one writer\n");
            }
        }
        wrong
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
        name: "pair-lan",
        rounds: 3,
        changes: 8,
        faults: Faults::lan,
        outages: false,
        settle_budget: Duration::from_secs(90),
    };

    static OUTAGES: Profile = Profile {
        name: "pair-outages",
        rounds: 4,
        changes: 8,
        faults: Faults::lan,
        outages: true,
        settle_budget: Duration::from_secs(120),
    };

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse --lib sim::pair -- --ignored`"]
    fn two_computers_agree() {
        super::super::run::run_each_seed(3, 1, |seed| run(seed, &GOOD_LINK));
    }

    #[test]
    #[ignore = "mounts FUSE: run with `cargo test -p pdfs-fuse --lib sim::pair -- --ignored`"]
    fn two_computers_agree_after_an_outage() {
        super::super::run::run_each_seed(3, 1, |seed| run(seed, &OUTAGES));
    }
}
