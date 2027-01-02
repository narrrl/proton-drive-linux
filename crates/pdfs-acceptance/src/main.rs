//! The acceptance suite: the filesystem contract, the regressions from
//! `docs/BUGS.md`, moves, recovery, shares between two accounts, and what
//! each of them costs in requests, run against test accounts on instances
//! of their own.
//!
//! Every case runs once on an ordinary local directory first, the reference,
//! and then on each Drive target, where its recorded observations have to
//! match the reference's. The user's own daemon, session and mounts are never
//! touched: each test account gets a `PDFS_INSTANCE` and a daemon that is a
//! child of this process.

/// `println!` that first ends an open case line, so nothing runs into it.
macro_rules! println {
    () => {{
        $crate::report::interrupt();
        ::std::println!();
    }};
    ($($arg:tt)*) => {{
        $crate::report::interrupt();
        ::std::println!($($arg)*);
    }};
}

#[macro_use]
mod util;
mod account;
mod case;
mod cases;
mod daemon;
mod janitor;
mod journal;
mod metrics;
mod report;
mod runner;
mod sync_pair;
mod sys;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use clap::Parser;

use crate::account::Account;
use crate::case::{Case, Kind, Storage};
use crate::cases::moves::{Location, Moves};
use crate::cases::recovery::Recovery;
use crate::daemon::Daemon;
use crate::janitor::{Janitor, is_suite_root};
use crate::report::{CaseResult, RED, Run, Status, fact, heading, paint, tally};
use crate::runner::{Target, announce, describe_cases, options, run_cases, run_contract, select};
use crate::sync_pair::SyncPair;
use crate::util::{duration, hex_id, plural};

#[derive(Parser, Debug)]
#[command(
    version,
    about = "Acceptance suite for Proton Drive on Linux, run on test accounts"
)]
struct Args {
    /// Env file of the account the suite runs as (`username=`, `password=`,
    /// `PROTON_TOTP_SECRET=`). Its whole Drive is the suite's: use a test account.
    #[arg(long, env = "PDFS_ACCEPTANCE_ACCOUNT_A", value_name = "ENV_FILE")]
    account_a: Option<PathBuf>,
    /// Env file of a second test account, which shares folders with the
    /// first. Without it the share cases skip.
    #[arg(long, env = "PDFS_ACCEPTANCE_ACCOUNT_B", value_name = "ENV_FILE")]
    account_b: Option<PathBuf>,
    /// The `pdfs` binary under test.
    #[arg(long, env = "PDFS_ACCEPTANCE_PDFS", default_value = "pdfs")]
    pdfs: PathBuf,
    /// Instance names for the two accounts' config, cache and mountpoint.
    #[arg(long, default_value = "acc-a")]
    instance_a: String,
    #[arg(long, default_value = "acc-b")]
    instance_b: String,
    /// Instance name for a second computer of account A, which syncs the same
    /// folders as the first.
    #[arg(long, default_value = "acc-a2")]
    instance_a2: String,
    /// Run only the reference: no account, no daemon. What CI runs.
    #[arg(long)]
    offline_only: bool,
    /// Print the cases and exit.
    #[arg(long)]
    list: bool,
    /// Seconds per case.
    #[arg(long, env = "PDFS_ACCEPTANCE_TIMEOUT", default_value_t = 180)]
    timeout: u64,
    /// Seconds a queue drain or a sync pass may take.
    #[arg(long, env = "PDFS_ACCEPTANCE_SYNC_TIMEOUT", default_value_t = 180)]
    sync_timeout: u64,
    /// Stop at the first failure.
    #[arg(long)]
    fail_fast: bool,
    /// One mode pairing of the sync folders instead of all four.
    #[arg(long)]
    quick: bool,
    /// Leave out the sync folders: no mode pairings, moves, recovery or second
    /// computer.
    #[arg(long)]
    no_sync_folders: bool,
    /// Restart the daemon mid-suite and check that written bytes survive.
    #[arg(long)]
    durability: bool,
    /// Fail if a daemon logs errors during the run.
    #[arg(long)]
    journal_check: bool,
    /// Run although My files holds more than the suite's own folders.
    #[arg(long)]
    allow_nonempty: bool,
    /// Only cases whose name contains one of these (comma-separated).
    #[arg(long, env = "PDFS_ACCEPTANCE_ONLY", value_delimiter = ',')]
    only: Vec<String>,
    #[arg(long, value_name = "PATH")]
    report_json: Option<PathBuf>,
    #[arg(long, value_name = "PATH")]
    report_junit: Option<PathBuf>,
    /// List cases slower than this many seconds.
    #[arg(long, env = "PDFS_ACCEPTANCE_BUDGET", default_value_t = 0.0)]
    budget: f64,
    /// Request budgets to use instead of the ones built in.
    #[arg(long, value_name = "PATH")]
    budgets: Option<PathBuf>,
    /// An earlier JSON report to compare times and CPU with. Only warns.
    #[arg(long, value_name = "PATH")]
    baseline: Option<PathBuf>,
    /// How much slower than the baseline a case may get before a warning.
    #[arg(long, default_value_t = 1.5)]
    warn_ratio: f64,
}

fn main() -> ExitCode {
    let args = Args::parse();
    // A case that panics is reported as its failure, with the message; the
    // default hook would also print it into the middle of the case's line.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if !std::thread::current()
            .name()
            .is_some_and(|n| n.starts_with("case "))
        {
            default_hook(info);
        }
    }));
    match run(&args) {
        Ok(code) => code,
        Err(error) => {
            report::interrupt();
            eprintln!("error: {error:#}");
            ExitCode::from(2)
        }
    }
}

fn all_cases() -> Vec<(&'static str, Vec<Case>)> {
    vec![
        ("contract", cases::contract_cases()),
        ("shares", cases::shares::share_cases()),
        ("moves", cases::moves::move_cases()),
        ("recovery", cases::recovery::recovery_cases()),
        ("computers", cases::computers::computer_cases()),
    ]
}

fn run(args: &Args) -> Result<ExitCode> {
    if args.list {
        for (family, cases) in all_cases() {
            for case in cases {
                let kinds = if case.applies_to(Kind::Reference) {
                    "reference,live"
                } else {
                    "live"
                };
                println!("{family:<9} {kinds:<15} {}", case.name);
            }
        }
        return Ok(ExitCode::SUCCESS);
    }
    let run_dir = janitor::acceptance_home("logs").join(chrono_stamp());
    if !args.offline_only {
        std::fs::create_dir_all(&run_dir)
            .with_context(|| format!("creating {}", run_dir.display()))?;
    }
    runner::set_options(runner::Options {
        timeout: Duration::from_secs(args.timeout),
        sync_timeout: Duration::from_secs(args.sync_timeout),
        fail_fast: args.fail_fast,
        quick: args.quick,
        durability: args.durability,
        only: args
            .only
            .iter()
            .map(|o| o.trim().to_lowercase())
            .filter(|o| !o.is_empty())
            .collect(),
        run_dir: run_dir.clone(),
    });
    let names: Vec<&str> = all_cases()
        .iter()
        .flat_map(|(_, c)| c.iter().map(|c| c.name))
        .collect();
    runner::check_filter(&names)?;
    metrics::set_budgets(match &args.budgets {
        Some(path) => metrics::Budgets::load(path)?,
        None => metrics::Budgets::parse(metrics::DEFAULT_BUDGETS)?,
    });
    let baseline = args
        .baseline
        .as_deref()
        .map(report::Report::load)
        .transpose()?;

    let started = Instant::now();
    let mut suite = describe_run(args, &run_dir);
    let reference = run_reference()?;
    if reference.counts().fail > 0 {
        fact(
            "warning",
            &paint(
                "this failed on an ordinary filesystem: suspect the runner or this machine",
                RED,
            ),
        );
    }
    let mut journal = journal::Watch::new();
    let live = if args.offline_only {
        Ok(())
    } else {
        run_accounts(args, &reference, &run_dir, &mut journal, &mut suite)
    };
    let stopped = live.as_ref().err().map(|error| format!("{error:#}"));
    let code = finish(
        args,
        &journal,
        baseline.as_ref(),
        suite,
        stopped,
        started.elapsed().as_secs_f64(),
    );
    // A setup problem is the operator's to fix: exit 2, as for bad arguments.
    Ok(if live.is_err() {
        ExitCode::from(2)
    } else {
        code
    })
}

fn chrono_stamp() -> String {
    // Seconds since the epoch are unique enough per run, and sort.
    format!("run-{}-{}", util::now_secs(), hex_id(4))
}

fn pdfs_version(pdfs: &Path) -> String {
    match std::process::Command::new(pdfs)
        .arg("--version")
        .stdin(std::process::Stdio::null())
        .output()
    {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).trim().to_owned(),
        Ok(_) => "no version".into(),
        Err(error) => format!("not runnable ({error})"),
    }
}

fn describe_run(args: &Args, run_dir: &Path) -> BTreeMap<String, String> {
    let mode = if args.offline_only {
        "the account-free reference only"
    } else {
        "test accounts"
    };
    heading(&format!("pdfs acceptance suite on {mode}"));
    let mut facts = BTreeMap::new();
    let mut put = |key: &str, value: String| {
        fact(key, &value);
        facts.insert(key.to_owned(), value);
    };
    if !args.offline_only {
        put(
            "pdfs",
            format!("{}, {}", args.pdfs.display(), pdfs_version(&args.pdfs)),
        );
    }
    let mut limits = format!(
        "{}s per case, {}s per sync",
        args.timeout, args.sync_timeout
    );
    if args.budget > 0.0 {
        limits += &format!(", {}s budget", args.budget);
    }
    put("limits", limits);
    let flags: Vec<String> = [
        ("--quick", args.quick),
        ("--fail-fast", args.fail_fast),
        ("--durability", args.durability),
        ("--journal-check", args.journal_check),
        ("--no-sync-folders", args.no_sync_folders),
    ]
    .iter()
    .filter(|(_, on)| *on)
    .map(|(flag, _)| (*flag).to_owned())
    .chain((!args.only.is_empty()).then(|| format!("--only {}", args.only.join(","))))
    .collect();
    if !flags.is_empty() {
        put("options", flags.join(", "));
    }
    if !args.offline_only {
        put("logs", run_dir.display().to_string());
    }
    facts
}

fn run_reference() -> Result<Run> {
    let directory = std::env::temp_dir().join(format!("pdfs-api-reference-{}", hex_id(12)));
    std::fs::create_dir(&directory)?;
    let target = Target::new(
        "local filesystem API reference (no account)",
        Kind::Reference,
        Storage::Local,
        directory.clone(),
    );
    let run = run_contract(target, None, None);
    let _ = std::fs::remove_dir_all(&directory);
    run
}

/// Start an account's daemon on its instance, signing in first if needed.
fn bring_up(
    args: &Args,
    env_file: &Path,
    instance: &str,
    run_dir: &Path,
) -> Result<(Arc<Daemon>, Account)> {
    let account = Account::from_env_file(env_file)?;
    let daemon = Arc::new(Daemon::new(
        &args.pdfs,
        instance,
        Duration::from_secs(args.sync_timeout),
        run_dir.join(format!("{instance}.log")),
    ));
    if daemon.status().is_ok_and(|s| !s["mount"].is_null()) {
        bail!(
            "a daemon for instance {instance} is already running; stop it first \
             (PDFS_INSTANCE={instance} pdfs service stop, or kill its `pdfs daemon`)"
        );
    }
    if !daemon.logged_in() {
        println!(
            "[setup] signing in {} on instance {instance}",
            account.username
        );
        account.login(&args.pdfs, instance)?;
    }
    println!(
        "[setup] starting the {instance} daemon; it logs to {}",
        daemon.log.display()
    );
    daemon.start()?;
    let signed_in = daemon.username();
    check!(
        signed_in.eq_ignore_ascii_case(&account.username),
        "instance {instance} is signed in as {signed_in}, not {}: sign it out and run again",
        account.username
    );
    daemon.wait_for_mount(&daemon.mountpoint()?)?;
    Ok((daemon, account))
}

/// Refuse an account whose My files holds more than the suite's folders: the
/// suite moves, trashes and empties things, and a real account is not its.
fn require_test_account(daemon: &Daemon, my_files: &Path, allow: bool) -> Result<()> {
    if allow {
        return Ok(());
    }
    let foreign: Vec<String> = daemon
        .listing(my_files)?
        .iter()
        .filter_map(|e| e["name"].as_str())
        .filter(|n| !is_suite_root(n) && *n != cases::regressions::SHARED_DIR_NAME)
        .map(str::to_owned)
        .collect();
    check!(
        foreign.is_empty(),
        "My files of {} holds {} the suite did not make ({}); the suite needs a test account of its own. \
         Pass --allow-nonempty to run anyway.",
        daemon.username(),
        plural(foreign.len(), "item"),
        foreign
            .iter()
            .take(5)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ")
    );
    Ok(())
}

fn run_accounts(
    args: &Args,
    reference: &Run,
    run_dir: &Path,
    journal: &mut journal::Watch,
    suite: &mut BTreeMap<String, String>,
) -> Result<()> {
    let Some(env_a) = &args.account_a else {
        bail!(
            "no test account: pass --account-a ENV_FILE (or PDFS_ACCEPTANCE_ACCOUNT_A), or --offline-only"
        );
    };
    Daemon::refuse_without_instances(&args.pdfs)?;
    let (daemon_a, account_a) = bring_up(args, env_a, &args.instance_a, run_dir)?;
    let my_files = daemon_a.mountpoint()?;
    fact(
        "account",
        &format!(
            "{} on instance {}, My files at {}",
            account_a.username,
            args.instance_a,
            my_files.display()
        ),
    );
    suite.insert("account".into(), args.instance_a.clone());
    require_test_account(&daemon_a, &my_files, args.allow_nonempty)?;
    if args.journal_check {
        journal.add(&daemon_a);
    }
    let stale = Janitor::reap(&daemon_a, Some(&my_files));
    check!(
        stale.is_empty(),
        "leftovers from an earlier run could not be removed: {stale:?}"
    );
    let janitor_a = Janitor::start(daemon_a.clone())?;

    let peer = match &args.account_b {
        None => {
            fact(
                "shares",
                "no second account (--account-b); the share cases skip",
            );
            None
        }
        Some(env_b) => {
            let (daemon_b, account_b) = bring_up(args, env_b, &args.instance_b, run_dir)?;
            fact(
                "peer",
                &format!("{} on instance {}", account_b.username, args.instance_b),
            );
            if args.journal_check {
                journal.add(&daemon_b);
            }
            let b_files = daemon_b.mountpoint()?;
            require_test_account(&daemon_b, &b_files, args.allow_nonempty)?;
            let stale = Janitor::reap(&daemon_b, Some(&b_files));
            check!(
                stale.is_empty(),
                "leftovers on the second account could not be removed: {stale:?}"
            );
            let janitor_b = Janitor::start(daemon_b.clone())?;
            Some((daemon_b, janitor_b))
        }
    };

    let outcome = (|| -> Result<()> {
        let shares = match &peer {
            Some((daemon_b, janitor_b)) => Some(Arc::new(cases::shares::set_up(
                &daemon_a,
                daemon_b,
                janitor_b,
                Duration::from_secs(args.sync_timeout),
            )?)),
            None => None,
        };
        let mut target = Target::new(
            format!("My files {}", my_files.display()),
            Kind::Live,
            Storage::Fuse,
            my_files.clone(),
        );
        target.daemon = Some(daemon_a.clone());
        run_contract(target, Some(&janitor_a), Some(reference))?;
        if let Some(shares) = &shares {
            run_shares(shares)?;
        }
        if !args.no_sync_folders {
            let paths = vec![janitor_a.new_sync_folder()?, janitor_a.new_sync_folder()?];
            run_managed_matrix(&daemon_a, paths, reference, &janitor_a, &my_files)?;
            run_recovery(&daemon_a, &janitor_a)?;
            run_computers(args, env_a, &daemon_a, &janitor_a, run_dir, journal)?;
        }
        Ok(())
    })();

    let started = Instant::now();
    let mut leftovers = Vec::new();
    if let Some((_, janitor_b)) = &peer {
        leftovers.extend(janitor_b.cleanup());
    }
    leftovers.extend(janitor_a.cleanup());
    let mut cleanup = Run::new("cleanup", Kind::Live, janitor_a.directory.clone());
    cleanup.push(CaseResult {
        name: "the run left nothing behind".into(),
        target: "cleanup".into(),
        status: if leftovers.is_empty() {
            Status::Pass
        } else {
            Status::Fail
        },
        seconds: started.elapsed().as_secs_f64(),
        message: leftovers.join("; "),
        info: Vec::new(),
        metrics: BTreeMap::new(),
    });
    report::report().push(cleanup);
    if let Some((daemon_b, _)) = &peer {
        daemon_b.stop();
    }
    daemon_a.stop();
    outcome
}

fn run_shares(shares: &Arc<cases::shares::Shares>) -> Result<()> {
    let editor = shares.folder("editor")?;
    let mut target = Target::new(
        format!("shared editor folder {}", editor.member_path.display()),
        Kind::Live,
        Storage::Fuse,
        editor.member_path.clone(),
    );
    target.daemon = Some(shares.member.clone());
    target.peer = Some(shares.owner.clone());
    target.peer_root = Some(editor.owner_path.clone());
    target.share_role = Some("editor".into());
    target.extra = Some(shares.clone() as Arc<dyn std::any::Any + Send + Sync>);
    let pool = cases::shares::share_cases();
    let selected = select(cases::shares::share_cases(), Kind::Live);
    let mut run = Run::new(target.label.clone(), Kind::Live, target.root.clone());
    announce(
        &mut run,
        vec![
            ("member", shares.member.describe()),
            ("owner", shares.owner.describe()),
            ("cases", describe_cases(Kind::Live, selected.len(), &pool)),
        ],
    );
    let started = Instant::now();
    let outcome = run_cases(&mut run, &selected, &target, options().timeout);
    fact(
        "result",
        &tally(run.counts(), Some(started.elapsed().as_secs_f64())),
    );
    report::report().push(run);
    outcome
}

fn run_managed_matrix(
    daemon: &Arc<Daemon>,
    paths: Vec<PathBuf>,
    reference: &Run,
    janitor: &Janitor,
    my_files: &Path,
) -> Result<()> {
    let pair = Arc::new(SyncPair::new(daemon.clone(), paths, options().sync_timeout));
    // Trees in a mirror folder wait until the folder is on-demand, and go then
    // through the mount, or with the folder at the end. Removing one from a
    // mirror folder takes nine tenths of what the folder holds, which its wipe
    // guard refuses as a lost tree (B270).
    let mut deferred: Vec<PathBuf> = Vec::new();
    let outcome = (|| -> Result<()> {
        pair.create()?;
        // --quick still puts each mode on each side once; the full matrix adds
        // the same-mode pairs, where a move never changes kind of storage.
        let pairings: &[[&str; 2]] = if options().quick {
            &[["ondemand", "mirror"]]
        } else {
            &[
                ["ondemand", "ondemand"],
                ["ondemand", "mirror"],
                ["mirror", "ondemand"],
                ["mirror", "mirror"],
            ]
        };
        for (index, modes) in pairings.iter().enumerate() {
            heading(&format!(
                "Mode pairing {}/{}: first folder {}, second {}",
                index + 1,
                pairings.len(),
                modes[0],
                modes[1]
            ));
            pair.set_modes(*modes)?;
            remove_deferred(&pair, *modes, &mut deferred)?;
            for (path, mode) in pair.paths.iter().zip(modes) {
                let storage = if *mode == "ondemand" {
                    Storage::Fuse
                } else {
                    Storage::Local
                };
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                let mut target = Target::new(
                    format!("managed {mode} {name}"),
                    Kind::Live,
                    storage,
                    path.clone(),
                );
                target.daemon = Some(daemon.clone());
                target.owns_location = true;
                let run = run_contract(target, None, Some(reference))?;
                daemon.wait_for_queue()?;
                if *mode == "mirror" {
                    deferred.push(run.root);
                    // Mirror changes are asynchronous; await a pass before the
                    // mode changes, so no authored bytes are lost.
                    pair.force_sync(path)?;
                } else {
                    pair.remove_tree(&run.root)?;
                    daemon.wait_for_queue()?;
                }
            }
            run_moves(&pair, *modes, janitor, my_files, &mut deferred)?;
            for (path, mode) in pair.paths.iter().zip(modes) {
                if *mode == "mirror" {
                    pair.force_sync(path)?;
                }
            }
        }
        Ok(())
    })();
    let switches = pair.switches.lock().clone();
    if !switches.results.is_empty() {
        report::report().push(switches);
    }
    outcome
}

/// Remove the deferred trees whose folder is on-demand now.
fn remove_deferred(pair: &SyncPair, modes: [&str; 2], deferred: &mut Vec<PathBuf>) -> Result<()> {
    let mut kept = Vec::new();
    for root in deferred.drain(..) {
        let ondemand = pair
            .paths
            .iter()
            .zip(modes)
            .any(|(folder, mode)| mode == "ondemand" && root.starts_with(folder));
        if ondemand {
            pair.remove_tree(&root)?;
            pair.daemon.wait_for_queue()?;
        } else {
            kept.push(root);
        }
    }
    *deferred = kept;
    Ok(())
}

fn run_moves(
    pair: &Arc<SyncPair>,
    modes: [&str; 2],
    janitor: &Janitor,
    my_files: &Path,
    deferred: &mut Vec<PathBuf>,
) -> Result<()> {
    let location = |name: &str, folder: &Path, mode: &str| Location {
        name: name.to_owned(),
        folder: folder.to_owned(),
        mode: mode.to_owned(),
        root: folder.join(janitor::new_root_name()),
    };
    let first = location("first", &pair.paths[0], modes[0]);
    let second = location("second", &pair.paths[1], modes[1]);
    let my = Location {
        name: "My files".into(),
        folder: my_files.to_owned(),
        mode: "ondemand".into(),
        root: janitor.new_root(my_files)?,
    };
    for location in [&first, &second, &my] {
        sys!(std::fs::create_dir(&location.root))?;
    }
    let moves = Arc::new(Moves {
        pair: pair.clone(),
        first,
        second,
        my_files: Some(my),
    });
    for location in [&moves.first, &moves.second] {
        moves.settle(location)?;
    }
    moves.pair.daemon.wait_for_queue()?;
    let label = format!("managed move {}/{}", modes[0], modes[1]);
    let mut target = Target::new(
        label.clone(),
        Kind::Live,
        Storage::Local,
        moves.first.root.clone(),
    );
    target.daemon = Some(pair.daemon.clone());
    target.extra = Some(moves.clone() as Arc<dyn std::any::Any + Send + Sync>);
    let pool = cases::moves::move_cases();
    let selected = select(cases::moves::move_cases(), Kind::Live);
    let mut run = Run::new(label, Kind::Live, moves.first.root.clone());
    announce(
        &mut run,
        vec![
            (
                "first",
                format!("{}, {}", moves.first.mode, moves.first.folder.display()),
            ),
            (
                "second",
                format!("{}, {}", moves.second.mode, moves.second.folder.display()),
            ),
            ("my files", my_files.display().to_string()),
            ("cases", describe_cases(Kind::Live, selected.len(), &pool)),
        ],
    );
    let started = Instant::now();
    // A pass settles Drive several times over, so it gets the sync timeout
    // per settle rather than the per-case filesystem limit.
    let limit = options().timeout.max(options().sync_timeout * 8);
    let outcome = run_cases(&mut run, &selected, &target, limit);
    fact(
        "result",
        &tally(run.counts(), Some(started.elapsed().as_secs_f64())),
    );
    report::report().push(run);
    // The janitor removes the My files root; each sync folder's tree goes
    // here, or later from a mirror folder.
    for location in [&moves.first, &moves.second] {
        if location.mode == "mirror" {
            deferred.push(location.root.clone());
            continue;
        }
        if let Err(error) = pair
            .remove_tree(&location.root)
            .and_then(|()| moves.settle(location))
        {
            println!(
                "WARNING: could not remove {}: {error:#}",
                location.root.display()
            );
        }
    }
    outcome
}

fn run_recovery(daemon: &Arc<Daemon>, janitor: &Janitor) -> Result<()> {
    let pool = cases::recovery::recovery_cases();
    let selected = select(cases::recovery::recovery_cases(), Kind::Live);
    if selected.is_empty() {
        return Ok(());
    }
    let path = janitor.new_sync_folder()?;
    let pair = Arc::new(SyncPair::new(
        daemon.clone(),
        vec![path],
        options().sync_timeout,
    ));
    let root = pair.paths[0].clone();
    let mut run = Run::new("sync folder recovery", Kind::Live, root.clone());
    announce(
        &mut run,
        vec![
            ("folder", format!("mirror, {}", root.display())),
            ("cases", describe_cases(Kind::Live, selected.len(), &pool)),
        ],
    );
    let started = Instant::now();
    pair.create()?;
    let mut target = Target::new(
        "sync folder recovery",
        Kind::Live,
        Storage::Local,
        root.clone(),
    );
    target.daemon = Some(daemon.clone());
    target.extra = Some(Arc::new(Recovery {
        pair: pair.clone(),
        root,
    }) as Arc<dyn std::any::Any + Send + Sync>);
    let limit = options().timeout.max(options().sync_timeout * 8);
    let outcome = run_cases(&mut run, &selected, &target, limit);
    fact(
        "result",
        &tally(run.counts(), Some(started.elapsed().as_secs_f64())),
    );
    report::report().push(run);
    outcome
}

/// The cases with a second computer of account A. Its daemon runs only for
/// them, so that it does not answer for the calls the other cases count.
fn run_computers(
    args: &Args,
    env_file: &Path,
    first: &Arc<Daemon>,
    janitor: &Janitor,
    run_dir: &Path,
    journal: &mut journal::Watch,
) -> Result<()> {
    let pool = cases::computers::computer_cases();
    let selected = select(cases::computers::computer_cases(), Kind::Live);
    if selected.is_empty() {
        return Ok(());
    }
    check!(
        args.instance_a2 != args.instance_a && args.instance_a2 != args.instance_b,
        "--instance-a2 needs an instance of its own"
    );
    let (second, _) = bring_up(args, env_file, &args.instance_a2, run_dir)?;
    if args.journal_check {
        journal.add(&second);
    }
    let home = janitor::acceptance_home(&args.instance_a2);
    let outcome = (|| -> Result<()> {
        // What a run that died left synced there.
        cases::computers::detach(&second, &home)?;
        let pair = SyncPair::new(
            first.clone(),
            vec![janitor.new_sync_folder()?],
            options().sync_timeout,
        );
        let mut run = Run::new("two computers", Kind::Live, pair.paths[0].clone());
        announce(
            &mut run,
            vec![
                ("first", first.describe()),
                ("second", second.describe()),
                ("cases", describe_cases(Kind::Live, selected.len(), &pool)),
            ],
        );
        let started = Instant::now();
        pair.create()?;
        let computers =
            cases::computers::set_up(&pair, &second, janitor.new_sync_folder()?, &home)?;
        let mut target = Target::new(
            "two computers",
            Kind::Live,
            Storage::Local,
            pair.paths[0].clone(),
        );
        target.daemon = Some(first.clone());
        target.extra = Some(Arc::new(computers) as Arc<dyn std::any::Any + Send + Sync>);
        let limit = options().timeout.max(options().sync_timeout * 8);
        let outcome = run_cases(&mut run, &selected, &target, limit);
        fact(
            "result",
            &tally(run.counts(), Some(started.elapsed().as_secs_f64())),
        );
        report::report().push(run);
        outcome
    })();
    // Before the first computer's cleanup deletes the folders on Drive.
    let detached = cases::computers::detach(&second, &home);
    second.stop();
    outcome.and(detached)
}

fn finish(
    args: &Args,
    journal: &journal::Watch,
    baseline: Option<&report::Report>,
    suite: BTreeMap<String, String>,
    stopped: Option<String>,
    seconds: f64,
) -> ExitCode {
    let problems = journal.problems();
    heading("Summary");
    report::print_summary_table();
    if let Some(path) = &args.report_json
        && let Err(error) = report::write_json(path, suite)
    {
        println!("WARNING: {error:#}");
    }
    if let Some(path) = &args.report_junit
        && let Err(error) = report::write_junit(path)
    {
        println!("WARNING: {error:#}");
    }
    let runs = report::report().clone();
    let results: Vec<(&Run, &CaseResult)> = runs
        .iter()
        .flat_map(|r| r.results.iter().map(move |c| (r, c)))
        .collect();

    let mut slowest: Vec<&(&Run, &CaseResult)> =
        results.iter().filter(|(_, r)| r.seconds >= 1.0).collect();
    slowest.sort_by(|a, b| b.1.seconds.total_cmp(&a.1.seconds));
    if !slowest.is_empty() {
        heading("Slowest cases");
        for (run, result) in slowest.iter().take(5) {
            println!(
                "  {:>7}  {}  {}",
                duration(result.seconds),
                result.name,
                paint(&run.label, report::DIM)
            );
        }
    }
    let busiest = {
        let mut busy: Vec<(&Run, &CaseResult, u64)> = results
            .iter()
            .filter_map(|(run, r)| {
                r.metrics
                    .get("drive_call_total")
                    .and_then(|v| v.as_u64())
                    .map(|n| (*run, *r, n))
            })
            .filter(|(_, _, n)| *n > 0)
            .collect();
        busy.sort_by_key(|b| std::cmp::Reverse(b.2));
        busy
    };
    if !busiest.is_empty() {
        heading("Most Drive calls");
        for (run, result, calls) in busiest.iter().take(5) {
            println!(
                "  {calls:>7}  {}  {}",
                result.name,
                paint(&run.label, report::DIM)
            );
        }
    }
    if args.budget > 0.0 {
        let slow: Vec<_> = results
            .iter()
            .filter(|(_, r)| r.status == Status::Pass && r.seconds > args.budget)
            .collect();
        if !slow.is_empty() {
            heading(&format!(
                "Over the {}s budget ({})",
                args.budget,
                slow.len()
            ));
            for (run, result) in slow {
                println!(
                    "  - {}: {} took {:.1}s",
                    run.label, result.name, result.seconds
                );
            }
        }
    }
    if let Some(baseline) = baseline {
        let lines = metrics::compare_with_baseline(baseline, &runs, args.warn_ratio);
        heading(&format!("Against the baseline ({} warnings)", lines.len()));
        // Times from another link compare links, not versions.
        if let (Some(now), Some(then)) = (
            metrics::answer_ms(&runs),
            metrics::answer_ms(&baseline.runs),
        ) {
            println!("  Drive answered a small read in {now} ms on average, {then} ms before");
        }
        if lines.is_empty() {
            println!("  nothing slower than {}x the baseline", args.warn_ratio);
        }
        for line in lines {
            println!("  ~ {line}");
        }
    }
    let known: Vec<_> = results
        .iter()
        .filter(|(_, r)| r.status == Status::Known)
        .collect();
    if !known.is_empty() {
        heading(&format!(
            "Known issues that still reproduce ({})",
            known.len()
        ));
        for (run, result) in known {
            println!("  - {}  {}", result.name, paint(&run.label, report::DIM));
            println!("{}", report::indented(&result.message, 6));
        }
    }
    if !problems.is_empty() {
        heading(&format!(
            "The daemon logged {} during the run",
            plural(problems.len(), "problem")
        ));
        let groups = journal::grouped(&problems);
        for (count, line) in groups.iter().take(20) {
            if *count > 1 {
                println!(
                    "  ! {line}  {}",
                    paint(&format!("({count} times)"), report::DIM)
                );
            } else {
                println!("  ! {line}");
            }
        }
        if groups.len() > 20 {
            println!("  … and {} more kinds", groups.len() - 20);
        }
    }
    let failures: Vec<_> = results.iter().filter(|(_, r)| r.status.failed()).collect();
    if !failures.is_empty() {
        heading(&format!("Failures ({})", failures.len()));
        for (number, (run, result)) in failures.iter().enumerate() {
            let word = if result.status == Status::Timeout {
                "TIMEOUT"
            } else {
                "FAIL"
            };
            println!("  {}) {}", number + 1, result.name);
            println!("     target   {}", run.label);
            println!(
                "     {} {}",
                paint(&format!("{word:<8}"), RED),
                report::indented(&result.message, 14).trim_start()
            );
            if let Some(bug) = report::bug_reference(&result.name) {
                println!("     see      docs/BUGS.md B{bug}");
            }
        }
    }
    let mut totals = report::Counts::default();
    for run in &runs {
        totals.merge(run.counts());
    }
    println!();
    if let Some(reason) = stopped {
        println!(
            "{} the run stopped early ({reason}); {}",
            paint("FAIL:", RED),
            tally(totals, Some(seconds))
        );
        return ExitCode::FAILURE;
    }
    if failures.is_empty() && problems.is_empty() {
        println!(
            "{} {}",
            paint("PASS:", report::GREEN),
            tally(totals, Some(seconds))
        );
        ExitCode::SUCCESS
    } else {
        let mut verdict = paint("FAIL:", RED);
        if failures.is_empty() {
            verdict += &format!(" the daemon logged {};", plural(problems.len(), "problem"));
        }
        println!("{verdict} {}", tally(totals, Some(seconds)));
        ExitCode::FAILURE
    }
}
