//! Running cases: one thread each, a time limit, metrics, and the comparison
//! with the reference filesystem.

use std::any::Any;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use anyhow::{Result, bail};

use crate::case::{Case, Ctx, Kind, Known, Observations, Skip, Storage};
use crate::daemon::Daemon;
use crate::janitor::Janitor;
use crate::metrics;
use crate::report::{self, CaseResult, DIM, RED, Run, Status, fact, heading, paint, tally};
use crate::util::plural;

/// What the command line chose, for the cases that depend on it.
#[derive(Debug, Default)]
pub struct Options {
    /// The per-case limit.
    pub timeout: Duration,
    /// How long a sync folder may take to settle.
    pub sync_timeout: Duration,
    pub fail_fast: bool,
    pub quick: bool,
    pub durability: bool,
    /// Case-name filters: a case runs when its name contains any of them.
    pub only: Vec<String>,
    /// Where the run keeps its logs and stack dumps.
    pub run_dir: PathBuf,
}

static OPTIONS: OnceLock<Options> = OnceLock::new();

pub fn set_options(options: Options) {
    let _ = OPTIONS.set(options);
}

pub fn options() -> &'static Options {
    OPTIONS.get_or_init(|| Options {
        timeout: Duration::from_secs(180),
        sync_timeout: Duration::from_secs(180),
        ..Options::default()
    })
}

/// Where a run's cases go, and what they may use there.
#[derive(Clone)]
pub struct Target {
    pub label: String,
    pub kind: Kind,
    pub storage: Storage,
    pub root: PathBuf,
    pub location: PathBuf,
    pub owns_location: bool,
    pub daemon: Option<Arc<Daemon>>,
    pub peer: Option<Arc<Daemon>>,
    pub peer_root: Option<PathBuf>,
    pub share_role: Option<String>,
    pub extra: Option<Arc<dyn Any + Send + Sync>>,
}

impl Target {
    pub fn new(label: impl Into<String>, kind: Kind, storage: Storage, root: PathBuf) -> Self {
        Self {
            label: label.into(),
            kind,
            storage,
            location: root.parent().map(Path::to_owned).unwrap_or_default(),
            root,
            owns_location: false,
            daemon: None,
            peer: None,
            peer_root: None,
            share_role: None,
            extra: None,
        }
    }
}

/// The cases of `kind` the filter lets through.
pub fn select(pool: Vec<Case>, kind: Kind) -> Vec<Case> {
    let only = &options().only;
    pool.into_iter()
        .filter(|case| case.applies_to(kind))
        .filter(|case| only.is_empty() || only.iter().any(|n| case.name.to_lowercase().contains(n)))
        .collect()
}

/// Fail on a filter part that matches no case at all: a typo, not a filter.
pub fn check_filter(all: &[&str]) -> Result<()> {
    for needle in &options().only {
        check!(
            all.iter().any(|name| name.to_lowercase().contains(needle)),
            "--only: {needle:?} matches no case"
        );
    }
    Ok(())
}

pub fn describe_cases(kind: Kind, selected: usize, pool: &[Case]) -> String {
    let of_kind = pool.iter().filter(|c| c.applies_to(kind)).count();
    let mut text = format!("{selected} of {}", pool.len());
    if pool.len() > of_kind {
        let need = if kind == Kind::Reference {
            "a live target"
        } else {
            "the reference only"
        };
        text += &format!(", {} need {need}", pool.len() - of_kind);
    }
    if of_kind > selected {
        text += &format!(", {} left out by --only", of_kind - selected);
    }
    text
}

pub fn announce(run: &mut Run, facts: Vec<(&str, String)>) {
    heading(&run.label);
    for (key, value) in facts {
        fact(key, &value);
        run.facts.insert(key.to_owned(), value);
    }
}

type Outcome = (Result<()>, Observations, Vec<String>);

/// Run one case on a thread of its own, so a hung filesystem call cannot
/// stop the run. Returns None when the case outlived `limit`; its thread is
/// left behind.
fn run_one(case: &Case, target: &Target, limit: Duration) -> Option<Outcome> {
    let (tx, rx) = mpsc::channel();
    let run = case.run;
    let target = target.clone();
    let spawned = std::thread::Builder::new()
        .name(format!("case {}", case.name))
        .spawn(move || {
            let mut obs = Observations::default();
            let (result, infos) = {
                let mut ctx = Ctx::new(
                    target.root.clone(),
                    &mut obs,
                    target.kind,
                    target.storage,
                    target.location.clone(),
                );
                ctx.daemon = target.daemon.clone();
                ctx.owns_location = target.owns_location;
                ctx.peer = target.peer.clone();
                ctx.peer_root = target.peer_root.clone();
                ctx.share_role = target.share_role.clone();
                ctx.extra = target.extra.clone();
                let result =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&mut ctx)))
                        .unwrap_or_else(|panic| {
                            let text = panic
                                .downcast_ref::<String>()
                                .cloned()
                                .or_else(|| panic.downcast_ref::<&str>().map(|s| (*s).to_owned()))
                                .unwrap_or_else(|| "a panic".into());
                            Err(anyhow::anyhow!("the case panicked: {text}"))
                        });
                (result, std::mem::take(&mut ctx.infos))
            };
            let _ = tx.send((result, obs, infos));
        });
    if let Err(error) = spawned {
        return Some((Err(error.into()), Observations::default(), Vec::new()));
    }
    rx.recv_timeout(limit).ok()
}

/// Whether a directory still answers within `limit`.
pub fn answers(path: &Path, limit: Duration) -> bool {
    let (tx, rx) = mpsc::channel();
    let path = path.to_owned();
    std::thread::spawn(move || {
        let _ = tx.send(std::fs::read_dir(&path).map(|d| d.count()).is_ok());
    });
    rx.recv_timeout(limit).unwrap_or(false)
}

/// The daemon's thread stacks, written next to its log, for a case that hung.
fn dump_stacks(daemon: &Daemon, case: &str) -> Option<String> {
    let pid = daemon.pid()?.to_string();
    let attempts: [(&str, Vec<&str>); 2] = [
        ("eu-stack", vec!["-p", pid.as_str()]),
        (
            "gdb",
            vec!["-p", pid.as_str(), "-batch", "-ex", "thread apply all bt"],
        ),
    ];
    for (tool, args) in attempts {
        let Ok(child) = std::process::Command::new(tool)
            .args(&args)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
        else {
            continue;
        };
        let Ok(output) = crate::daemon::wait_output(child, Duration::from_secs(60)) else {
            continue;
        };
        if output.stdout.is_empty() {
            continue;
        }
        let slug: String = case
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .take(60)
            .collect();
        let path = options()
            .run_dir
            .join(format!("stacks-{}-{slug}.txt", daemon.instance));
        if std::fs::write(&path, &output.stdout).is_ok() {
            return Some(format!(
                "the daemon's stacks ({tool}) are in {}",
                path.display()
            ));
        }
    }
    None
}

fn classify(result: Result<()>) -> (Status, String) {
    match result {
        Ok(()) => (Status::Pass, String::new()),
        Err(error) => {
            if let Some(skip) = error.downcast_ref::<Skip>() {
                (Status::Skip, skip.0.clone())
            } else if let Some(known) = error.downcast_ref::<Known>() {
                (Status::Known, known.0.clone())
            } else {
                (Status::Fail, format!("{error:#}"))
            }
        }
    }
}

/// Run `cases` into `run`, one console line each.
///
/// A timeout ends the loop when the target no longer answers: later cases
/// would only produce noise, and cleanup already has to fight for it. A
/// target that still answers was only slow, as on a poor link, and the run
/// goes on.
pub fn run_cases(run: &mut Run, cases: &[Case], target: &Target, timeout: Duration) -> Result<()> {
    let width = cases
        .iter()
        .map(|c| c.name.chars().count())
        .max()
        .unwrap_or(0)
        .min(report::columns().saturating_sub(32).max(40));
    let digits = cases.len().to_string().len();
    for (index, case) in cases.iter().enumerate() {
        let counter = format!("[{:>digits$}/{}]", index + 1, cases.len());
        let dots = paint(
            &".".repeat((width + 2).saturating_sub(case.name.chars().count()).max(2)),
            DIM,
        );
        let head = format!("  {counter} {} {dots} ", case.name);
        report::begin(&head);
        let measured = target.kind == Kind::Live;
        if measured {
            // What the case before left queued drains first, outside the
            // case's time, or its uploads count as this case's requests.
            // A queue that does not drain is the earlier case's failure; its
            // ops are set aside so that later cases do not wait for them too.
            for daemon in [&target.daemon, &target.peer].into_iter().flatten() {
                if daemon.wait_for_queue().is_err() {
                    daemon.remember_preexisting_ops();
                }
            }
        }
        let before = measured
            .then(|| metrics::Snapshot::take(target.daemon.as_deref(), target.peer.as_deref()));
        let started = Instant::now();
        let limit = timeout * case.budget_scale;
        let outcome = run_one(case, target, limit);
        let seconds = started.elapsed().as_secs_f64();
        let (mut status, mut message, infos, obs) = match outcome {
            Some((result, obs, infos)) => {
                let (status, message) = classify(result);
                (status, message, infos, Some(obs))
            }
            None => {
                let mut infos = Vec::new();
                if let Some(line) = target
                    .daemon
                    .as_deref()
                    .and_then(|d| dump_stacks(d, case.name))
                {
                    infos.push(line);
                }
                (
                    Status::Timeout,
                    format!("did not finish within {}s", limit.as_secs()),
                    infos,
                    None,
                )
            }
        };
        let mut case_metrics = BTreeMap::new();
        if let Some(before) = before {
            let after = metrics::Snapshot::take(target.daemon.as_deref(), target.peer.as_deref());
            case_metrics = before.delta(&after);
            if status == Status::Pass {
                let over = metrics::over_budget(case.name, &case_metrics);
                if !over.is_empty() {
                    status = Status::Fail;
                    message = format!("over its request budget: {}", over.join("; "));
                }
            }
        }
        let result = CaseResult {
            name: case.name.to_owned(),
            target: run.label.clone(),
            status,
            seconds,
            message,
            info: infos,
            metrics: case_metrics,
        };
        report::print_result(&head, counter.len() + 3, &result);
        if let Some(obs) = obs {
            if !obs.compared.is_empty() {
                run.observations.insert(case.name.to_owned(), obs.compared);
            }
            if !obs.noted.is_empty() {
                run.notes.insert(case.name.to_owned(), obs.noted);
            }
        }
        run.push(result);
        let left = cases.len() - index - 1;
        if status == Status::Timeout && left > 0 {
            if answers(&target.root, Duration::from_secs(20)) {
                println!(
                    "{}",
                    paint("  the target still answers, so the run goes on", DIM)
                );
                continue;
            }
            println!(
                "{}",
                paint(
                    &format!(
                        "  {} not run: the target stopped answering",
                        plural(left, "later case")
                    ),
                    DIM
                )
            );
            break;
        }
        if status.failed() && options().fail_fast {
            bail!("--fail-fast: {} failed", case.name);
        }
    }
    Ok(())
}

/// The observations that differ from the reference, in cases that passed on
/// both. A case that failed or was skipped has been reported already, and its
/// partial observations would only repeat that.
pub fn compare_runs(reference: &Run, target: &Run) -> (Vec<String>, usize) {
    let shared: Vec<&str> = reference
        .passed()
        .intersection(&target.passed())
        .copied()
        .collect();
    let mut divergences = Vec::new();
    let mut compared = 0;
    let empty = BTreeMap::new();
    for case in shared {
        let expected = reference.observations.get(case).unwrap_or(&empty);
        let actual = target.observations.get(case).unwrap_or(&empty);
        compared += expected.len();
        for (key, value) in expected {
            match actual.get(key) {
                None => divergences.push(format!("{case}.{key}: missing on {}", target.label)),
                Some(got) if got != value => {
                    divergences.push(format!(
                        "{case}.{key}: {}={got} reference={value}",
                        target.label
                    ));
                }
                Some(_) => {}
            }
        }
        for key in actual.keys().filter(|k| !expected.contains_key(*k)) {
            divergences.push(format!(
                "{case}.{key}: present on {}, absent from reference",
                target.label
            ));
        }
    }
    (divergences, compared)
}

/// Noted values that differ: accepted capability differences, reported only.
pub fn capability_differences(reference: &Run, target: &Run) -> Vec<String> {
    let mut lines = Vec::new();
    for (case, notes) in &reference.notes {
        let Some(theirs) = target.notes.get(case) else {
            continue;
        };
        for (key, value) in notes {
            if let Some(got) = theirs.get(key)
                && got != value
            {
                lines.push(format!(
                    "{case}.{key}: {}={got} reference={value}",
                    target.label
                ));
            }
        }
    }
    lines
}

fn summarize_divergence(reference: &Run, target: &mut Run) {
    let (divergences, compared) = compare_runs(reference, target);
    let capabilities = capability_differences(reference, target);
    if !divergences.is_empty() {
        let verb = if divergences.len() == 1 {
            "differs"
        } else {
            "differ"
        };
        fact(
            "reference",
            &format!(
                "{} from the ordinary filesystem:",
                paint(
                    &format!(
                        "{} of {compared} {verb}",
                        plural(divergences.len(), "observation")
                    ),
                    RED
                )
            ),
        );
        for line in &divergences {
            println!("               ! {line}");
        }
    } else if compared > 0 {
        fact(
            "reference",
            &format!(
                "matches the ordinary filesystem in {}",
                plural(compared, "compared observation")
            ),
        );
    } else {
        fact(
            "reference",
            "nothing to compare: no case that records one passed on both",
        );
    }
    if !capabilities.is_empty() {
        let noun = if capabilities.len() == 1 {
            "capability"
        } else {
            "capabilities"
        };
        fact(
            "accepted",
            &format!("{} {noun} differ:", capabilities.len()),
        );
        for line in &capabilities {
            println!("{}", paint(&format!("               - {line}"), DIM));
        }
    }
    if divergences.is_empty() && compared == 0 {
        return;
    }
    let label = target.label.clone();
    target.push(CaseResult {
        name: "differential comparison against the reference filesystem".into(),
        target: label,
        status: if divergences.is_empty() {
            Status::Pass
        } else {
            Status::Fail
        },
        seconds: 0.0,
        message: divergences.join("; "),
        info: Vec::new(),
        metrics: BTreeMap::new(),
    });
}

pub fn describe_storage(path: &Path) -> String {
    let (mountpoint, fstype) = mount_of(path);
    if fstype.starts_with("fuse") {
        format!("FUSE mount {} ({fstype})", mountpoint.display())
    } else if fstype.is_empty() {
        "local directory on an unknown filesystem".into()
    } else {
        format!("local directory on {fstype}")
    }
}

/// The mount `path` lives on and its type, from /proc/self/mountinfo.
pub fn mount_of(path: &Path) -> (PathBuf, String) {
    let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let mut best = (PathBuf::from("/"), String::new());
    let Ok(text) = std::fs::read_to_string("/proc/self/mountinfo") else {
        return best;
    };
    for line in text.lines() {
        let fields: Vec<&str> = line.split(' ').collect();
        let Some(point) = fields.get(4) else { continue };
        let point = PathBuf::from(unescape_mountinfo(point));
        let fstype = fields
            .iter()
            .position(|f| *f == "-")
            .and_then(|i| fields.get(i + 1))
            .copied()
            .unwrap_or("");
        if path.starts_with(&point) && point.components().count() >= best.0.components().count() {
            best = (point, fstype.to_owned());
        }
    }
    best
}

/// mountinfo writes a space as `\040`, and so on.
fn unescape_mountinfo(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\'
            && i + 3 < bytes.len()
            && let Ok(code) = u8::from_str_radix(&text[i + 1..i + 4], 8)
        {
            out.push(code);
            i += 4;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Run the contract in a fresh root under `parent`.
///
/// With a janitor the root is registered before it exists and removed by the
/// janitor, through the daemon; without one it is this function's to delete.
pub fn run_contract(
    mut target: Target,
    janitor: Option<&Janitor>,
    reference: Option<&Run>,
) -> Result<Run> {
    let parent = target.root.clone();
    let root = match janitor {
        Some(janitor) => janitor.new_root(&parent)?,
        None => parent.join(format!("pdfs-acceptance-{}", crate::util::hex_id(32))),
    };
    // Ops already queued are someone else's; the root's own create is not.
    if let Some(daemon) = &target.daemon {
        daemon.remember_preexisting_ops();
    }
    sys!(std::fs::create_dir(&root))?;
    target.location = parent;
    target.root = root.clone();
    let mut run = Run::new(target.label.clone(), target.kind, root.clone());
    let pool = crate::cases::contract_cases();
    let selected = select(crate::cases::contract_cases(), target.kind);
    let daemon = match (&target.daemon, target.kind) {
        (Some(daemon), _) => daemon.describe(),
        (None, Kind::Reference) => "not used".into(),
        (None, Kind::Live) => "none; cases that need it skip".into(),
    };
    announce(
        &mut run,
        vec![
            ("root", root.display().to_string()),
            ("storage", describe_storage(&root)),
            ("daemon", daemon),
            ("cases", describe_cases(target.kind, selected.len(), &pool)),
        ],
    );
    let started = Instant::now();
    let outcome = run_cases(&mut run, &selected, &target, options().timeout);
    if let Some(reference) = reference {
        summarize_divergence(reference, &mut run);
    }
    fact(
        "result",
        &tally(run.counts(), Some(started.elapsed().as_secs_f64())),
    );
    if janitor.is_none() && target.kind == Kind::Reference {
        let _ = std::fs::remove_dir_all(&root);
    }
    report::report().push(run.clone());
    outcome.map(|()| run)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn run_with(label: &str, case: &str, status: Status, observed: serde_json::Value) -> Run {
        let mut run = Run::new(label, Kind::Live, PathBuf::new());
        run.push(CaseResult {
            name: case.into(),
            target: label.into(),
            status,
            seconds: 0.0,
            message: String::new(),
            info: Vec::new(),
            metrics: BTreeMap::new(),
        });
        run.observations
            .insert(case.into(), serde_json::from_value(observed).unwrap());
        run
    }

    #[test]
    fn a_differing_observation_is_reported() {
        let reference = run_with(
            "reference",
            "a",
            Status::Pass,
            json!({"size": 3, "kind": "file"}),
        );
        let target = run_with(
            "mount",
            "a",
            Status::Pass,
            json!({"size": 4, "kind": "file", "extra": 1}),
        );
        let (divergences, compared) = compare_runs(&reference, &target);
        assert_eq!(compared, 2);
        assert_eq!(divergences.len(), 2, "{divergences:?}");
        assert!(divergences[0].starts_with("a.size: mount=4"));
    }

    #[test]
    fn a_case_that_failed_on_either_side_is_not_compared() {
        let reference = run_with("reference", "a", Status::Pass, json!({"size": 3}));
        let target = run_with("mount", "a", Status::Fail, json!({"size": 4}));
        assert_eq!(compare_runs(&reference, &target), (Vec::new(), 0));
    }

    #[test]
    fn mountinfo_escapes_are_undone() {
        assert_eq!(
            unescape_mountinfo("/home/a/My\\040Drive"),
            "/home/a/My Drive"
        );
    }
}
