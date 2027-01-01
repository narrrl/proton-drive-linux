//! What a case cost the daemon: Drive calls, uploads, CPU and memory, from
//! `pdfs diagnostics` before and after it, checked against request budgets
//! and compared with an earlier report.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::OnceLock;

use anyhow::{Context, Result};
use pdfs_core::control::Diagnostics;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::daemon::Daemon;
use crate::report::{Report, Status};

/// The diagnostics of the run's daemons at one moment.
pub struct Snapshot {
    own: Option<Diagnostics>,
    peer: Option<Diagnostics>,
}

impl Snapshot {
    pub fn take(own: Option<&Daemon>, peer: Option<&Daemon>) -> Self {
        Self {
            own: own.and_then(read),
            peer: peer.and_then(read),
        }
    }

    /// What changed between this snapshot and `after`.
    ///
    /// A daemon that restarted in between (the durability drill) counts from
    /// zero again; its deltas would be negative, so they are left out.
    pub fn delta(&self, after: &Self) -> BTreeMap<String, Value> {
        let mut out = BTreeMap::new();
        if let (Some(before), Some(after)) = (&self.own, &after.own) {
            out.extend(delta(before, after, ""));
        }
        if let (Some(before), Some(after)) = (&self.peer, &after.peer) {
            out.extend(delta(before, after, "peer_"));
        }
        out
    }
}

/// A daemon's diagnostics, saying once per run why there are none.
fn read(daemon: &Daemon) -> Option<Diagnostics> {
    static WARNED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    match daemon.diagnostics() {
        Ok(diagnostics) => Some(diagnostics),
        Err(error) => {
            if !WARNED.swap(true, std::sync::atomic::Ordering::Relaxed) {
                println!(
                    "WARNING: no metrics from the {} daemon: {error:#}",
                    daemon.instance
                );
            }
            None
        }
    }
}

/// The counted call that never leaves the machine: dropping the SDK's caches
/// for an event, once for each event another case caused.
const LOCAL_CALL: &str = "invalidate_caches_for_event";

/// The requests to Drive in `metrics`. Counted from the calls by kind, since
/// the total in reports before 4.6.0 has the local call in it.
fn drive_requests(metrics: &BTreeMap<String, Value>) -> u64 {
    let Some(calls) = metrics.get("drive_calls").and_then(Value::as_object) else {
        return 0;
    };
    calls
        .iter()
        .filter(|(call, _)| *call != LOCAL_CALL)
        .filter_map(|(_, stat)| stat["count"].as_u64())
        .sum()
}

/// How long Drive took to answer a small read on average over `runs`, in
/// milliseconds: what says whether two reports were made on a like link.
pub fn answer_ms(runs: &[crate::report::Run]) -> Option<u64> {
    let (mut count, mut ms) = (0, 0);
    for result in runs.iter().flat_map(|run| &run.results) {
        if let Some(stat) = result
            .metrics
            .get("drive_calls")
            .and_then(|calls| calls.get("enumerate_nodes"))
        {
            count += stat["count"].as_u64().unwrap_or(0);
            ms += stat["ms"].as_u64().unwrap_or(0);
        }
    }
    (count > 0).then(|| ms / count)
}

fn delta(before: &Diagnostics, after: &Diagnostics, prefix: &str) -> BTreeMap<String, Value> {
    let mut out = BTreeMap::new();
    if after.uptime_secs < before.uptime_secs {
        return out;
    }
    let mut calls = serde_json::Map::new();
    let mut total = 0u64;
    let mut errors = 0u64;
    for stat in &after.drive_calls {
        let old = before.drive_calls.iter().find(|s| s.call == stat.call);
        let count = stat.count.saturating_sub(old.map_or(0, |s| s.count));
        if count == 0 {
            continue;
        }
        let failed = stat.errors.saturating_sub(old.map_or(0, |s| s.errors));
        let ms = stat.total_ms.saturating_sub(old.map_or(0, |s| s.total_ms));
        if stat.call != LOCAL_CALL {
            total += count;
        }
        errors += failed;
        calls.insert(
            stat.call.clone(),
            json!({ "count": count, "errors": failed, "ms": ms }),
        );
    }
    out.insert(format!("{prefix}drive_calls"), Value::Object(calls));
    out.insert(format!("{prefix}drive_call_total"), json!(total));
    out.insert(format!("{prefix}drive_call_errors"), json!(errors));
    let mut uploads = serde_json::Map::new();
    for stat in &after.upload_paths {
        let old = before
            .upload_paths
            .iter()
            .find(|s| s.path == stat.path)
            .map_or(0, |s| s.count);
        let count = stat.count.saturating_sub(old);
        if count > 0 {
            uploads.insert(stat.path.clone(), json!(count));
        }
    }
    if !uploads.is_empty() {
        out.insert(format!("{prefix}uploads"), Value::Object(uploads));
    }
    let cpu = |d: &Diagnostics| d.thread_cpu.iter().map(|t| t.cpu_ms).sum::<u64>();
    out.insert(
        format!("{prefix}cpu_ms"),
        json!(cpu(after).saturating_sub(cpu(before))),
    );
    out.insert(format!("{prefix}rss_bytes"), json!(after.rss_bytes));
    out
}

/// A case's request budget: at most so many calls of a kind to Drive.
#[derive(Debug, Default, Deserialize)]
pub struct Budget {
    /// Call name to the most it may be made; `*` is all calls together.
    #[serde(default)]
    pub max_calls: BTreeMap<String, u64>,
    /// The most calls that may fail; none when absent.
    pub max_errors: Option<u64>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Budgets {
    #[serde(default)]
    pub cases: BTreeMap<String, Budget>,
}

impl Budgets {
    pub fn parse(text: &str) -> Result<Self> {
        serde_json::from_str(text).context("parsing the budgets")
    }

    pub fn load(path: &Path) -> Result<Self> {
        Self::parse(
            &std::fs::read_to_string(path)
                .with_context(|| format!("reading {}", path.display()))?,
        )
    }

    /// What a case's metrics exceed of its budget.
    pub fn over(&self, case: &str, metrics: &BTreeMap<String, Value>) -> Vec<String> {
        let Some(budget) = self.cases.get(case) else {
            return Vec::new();
        };
        let mut over = Vec::new();
        let calls = metrics.get("drive_calls").and_then(Value::as_object);
        for (call, limit) in &budget.max_calls {
            let total = |key: &str| metrics.get(key).and_then(Value::as_u64).unwrap_or(0);
            let of_kind = |key: &str| {
                calls
                    .and_then(|c| c.get(call))
                    .and_then(|c| c[key].as_u64())
                    .unwrap_or(0)
            };
            let (made, failed) = if call == "*" {
                (total("drive_call_total"), total("drive_call_errors"))
            } else {
                (of_kind("count"), of_kind("errors"))
            };
            if made > *limit {
                let what = if call == "*" {
                    "Drive calls".to_owned()
                } else {
                    format!("{call} calls")
                };
                // A call that never reached Drive is made again and counts
                // twice, so a dropped connection shows here as well.
                let failed = match failed {
                    0 => String::new(),
                    n => format!(" ({n} failed)"),
                };
                over.push(format!("{made} {what}{failed}, budget {limit}"));
            }
        }
        if let Some(limit) = budget.max_errors {
            let failed = metrics
                .get("drive_call_errors")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            if failed > limit {
                over.push(format!("{failed} failed Drive calls, budget {limit}"));
            }
        }
        over
    }
}

/// The budgets shipped with the suite.
pub const DEFAULT_BUDGETS: &str = include_str!("../budgets.json");

static BUDGETS: OnceLock<Budgets> = OnceLock::new();

pub fn set_budgets(budgets: Budgets) {
    let _ = BUDGETS.set(budgets);
}

pub fn over_budget(case: &str, metrics: &BTreeMap<String, Value>) -> Vec<String> {
    BUDGETS
        .get()
        .map(|b| b.over(case, metrics))
        .unwrap_or_default()
}

/// Cases that got slower, or busier, than in `baseline` by more than `ratio`.
///
/// Wall time and CPU vary with the link and the machine, so this warns and
/// never fails. Times under a second are too noisy to compare.
pub fn compare_with_baseline(
    baseline: &Report,
    current: &[crate::report::Run],
    ratio: f64,
) -> Vec<String> {
    let mut lines = Vec::new();
    for (at, run) in current.iter().enumerate() {
        // Several runs can share a key, one for each pair of locations things
        // are moved between. They come in the same order every time.
        let nth = current[..at].iter().filter(|r| r.key == run.key).count();
        let Some(old) = baseline.runs.iter().filter(|r| r.key == run.key).nth(nth) else {
            continue;
        };
        for result in run.results.iter().filter(|r| r.status == Status::Pass) {
            let Some(before) = old
                .results
                .iter()
                .find(|r| r.name == result.name && r.status == Status::Pass)
            else {
                continue;
            };
            if before.seconds >= 1.0
                && result.seconds > before.seconds * ratio
                && result.seconds - before.seconds >= 1.0
            {
                lines.push(format!(
                    "{}: {} took {:.1}s, {:.1}x the {:.1}s before",
                    run.key,
                    result.name,
                    result.seconds,
                    result.seconds / before.seconds,
                    before.seconds
                ));
            }
            for key in ["cpu_ms", "drive_call_total"] {
                let of = |metrics: &BTreeMap<String, Value>| match key {
                    "drive_call_total" => drive_requests(metrics),
                    _ => metrics.get(key).and_then(Value::as_u64).unwrap_or(0),
                };
                let (now, then) = (of(&result.metrics), of(&before.metrics));
                // Small counts move by a call or two without meaning anything,
                // and the daemon spends CPU on its own schedule too (the local
                // index, event polling), so a second or less says nothing.
                let floor = if key == "cpu_ms" { 1000 } else { 20 };
                if then >= floor && now as f64 > then as f64 * ratio && now - then >= floor {
                    let what = if key == "cpu_ms" {
                        "ms of daemon CPU"
                    } else {
                        "Drive calls"
                    };
                    lines.push(format!(
                        "{}: {} used {now} {what}, {then} before",
                        run.key, result.name
                    ));
                }
            }
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::case::Kind;
    use crate::report::{CaseResult, Run};

    fn metrics(total: u64, upload: u64, errors: u64) -> BTreeMap<String, Value> {
        BTreeMap::from([
            (
                "drive_calls".into(),
                json!({ "upload": { "count": upload, "errors": 0, "ms": 1 } }),
            ),
            ("drive_call_total".into(), json!(total)),
            ("drive_call_errors".into(), json!(errors)),
        ])
    }

    #[test]
    fn the_shipped_budgets_parse() {
        Budgets::parse(DEFAULT_BUDGETS).unwrap();
    }

    #[test]
    fn a_case_over_its_budget_says_by_how_much() {
        let budgets = Budgets::parse(
            r#"{"cases": {"c": {"max_calls": {"*": 10, "upload": 2}, "max_errors": 0}}}"#,
        )
        .unwrap();
        assert!(budgets.over("c", &metrics(10, 2, 0)).is_empty());
        let over = budgets.over("c", &metrics(11, 3, 1));
        assert_eq!(
            over,
            [
                "11 Drive calls (1 failed), budget 10",
                "3 upload calls, budget 2",
                "1 failed Drive calls, budget 0"
            ]
        );
        assert!(
            budgets
                .over("another case", &metrics(1000, 1000, 9))
                .is_empty()
        );
    }

    fn report_with(seconds: f64, cpu: u64) -> Run {
        let mut run = Run::new("My files /x", Kind::Live, Default::default());
        run.push(CaseResult {
            name: "a deep tree".into(),
            target: "My files /x".into(),
            status: Status::Pass,
            seconds,
            message: String::new(),
            info: Vec::new(),
            metrics: BTreeMap::from([("cpu_ms".into(), json!(cpu))]),
        });
        run
    }

    #[test]
    fn runs_that_share_a_key_are_compared_in_order() {
        let runs = || vec![report_with(2.0, 0), report_with(20.0, 0)];
        let baseline = Report {
            suite: BTreeMap::new(),
            runs: runs(),
        };
        assert!(compare_with_baseline(&baseline, &runs(), 1.5).is_empty());
        let slower = [report_with(2.0, 0), report_with(40.0, 0)];
        assert_eq!(compare_with_baseline(&baseline, &slower, 1.5).len(), 1);
    }

    #[test]
    fn cache_drops_are_no_requests_to_drive() {
        let run = |reads: u64, drops: u64| {
            let mut run = report_with(2.0, 0);
            run.results[0].metrics = BTreeMap::from([(
                "drive_calls".into(),
                json!({
                    "enumerate_nodes": { "count": reads, "errors": 0, "ms": reads * 70 },
                    (LOCAL_CALL): { "count": drops, "errors": 0, "ms": 0 },
                }),
            )]);
            run
        };
        let baseline = Report {
            suite: BTreeMap::new(),
            runs: vec![run(25, 0)],
        };
        assert!(compare_with_baseline(&baseline, &[run(25, 90)], 1.5).is_empty());
        let lines = compare_with_baseline(&baseline, &[run(60, 90)], 1.5);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(
            lines[0].contains("used 60 Drive calls, 25 before"),
            "{lines:?}"
        );
        assert_eq!(answer_ms(&[run(25, 90)]), Some(70));
        assert_eq!(answer_ms(&[report_with(2.0, 0)]), None);
    }

    #[test]
    fn a_slower_case_warns_against_the_baseline() {
        let baseline = Report {
            suite: BTreeMap::new(),
            runs: vec![report_with(2.0, 1500)],
        };
        assert!(compare_with_baseline(&baseline, &[report_with(2.5, 1600)], 1.5).is_empty());
        let lines = compare_with_baseline(&baseline, &[report_with(4.0, 4000)], 1.5);
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(lines[0].contains("2.0x"));
        // CPU under a second, and a slowdown under a second, are noise.
        let small = Report {
            suite: BTreeMap::new(),
            runs: vec![report_with(1.0, 100)],
        };
        assert!(compare_with_baseline(&small, &[report_with(1.9, 400)], 1.5).is_empty());
    }
}
