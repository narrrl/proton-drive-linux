//! The console, the run record and the JSON and JUnit reports.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::case::Kind;
use crate::util::{duration, plural};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Pass,
    Fail,
    Timeout,
    Skip,
    Known,
}

impl Status {
    pub fn failed(self) -> bool {
        matches!(self, Self::Fail | Self::Timeout)
    }

    fn word(self) -> &'static str {
        match self {
            Self::Pass => "ok",
            Self::Skip => "skip",
            Self::Known => "known",
            Self::Fail => "FAIL",
            Self::Timeout => "TIMEOUT",
        }
    }

    fn style(self) -> &'static str {
        match self {
            Self::Pass => GREEN,
            Self::Skip => YELLOW,
            Self::Known => MAGENTA,
            Self::Fail | Self::Timeout => RED,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CaseResult {
    pub name: String,
    pub target: String,
    pub status: Status,
    pub seconds: f64,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub info: Vec<String>,
    /// Diagnostics deltas over the case: Drive calls, uploads, CPU.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub metrics: BTreeMap<String, Value>,
}

/// One target's run: the cases, and what they observed.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Run {
    pub label: String,
    /// The label without paths and random names, the same on every machine:
    /// what a baseline report is matched by.
    #[serde(default)]
    pub key: String,
    #[serde(with = "kind_name")]
    pub kind: Kind,
    #[serde(default)]
    pub facts: BTreeMap<String, String>,
    #[serde(default)]
    pub seconds: f64,
    #[serde(default)]
    pub results: Vec<CaseResult>,
    /// Per case: the observations compared against the reference.
    #[serde(default, deserialize_with = "lenient")]
    pub observations: BTreeMap<String, BTreeMap<String, Value>>,
    /// Per case: what may differ from the reference.
    #[serde(default, deserialize_with = "lenient")]
    pub notes: BTreeMap<String, BTreeMap<String, Value>>,
    #[serde(skip)]
    pub root: PathBuf,
}

/// Per-case maps, or nothing from a report that keeps them flat (the Python
/// suite's): a baseline only needs the results.
fn lenient<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<BTreeMap<String, BTreeMap<String, Value>>, D::Error> {
    let value = Value::deserialize(d)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

mod kind_name {
    use super::Kind;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(kind: &Kind, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(match kind {
            Kind::Reference => "reference",
            Kind::Live => "live",
        })
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Kind, D::Error> {
        Ok(match String::deserialize(d)?.as_str() {
            "reference" => Kind::Reference,
            _ => Kind::Live,
        })
    }
}

/// A run label without what changes from machine to machine.
pub fn stable_key(label: &str) -> String {
    label
        .split_whitespace()
        .filter(|word| !word.contains('/') && !word.starts_with("pdfs-acceptance-"))
        .collect::<Vec<_>>()
        .join(" ")
}

impl Run {
    pub fn new(label: impl Into<String>, kind: Kind, root: PathBuf) -> Self {
        let label = label.into();
        Self {
            key: stable_key(&label),
            label,
            kind,
            facts: BTreeMap::new(),
            seconds: 0.0,
            results: Vec::new(),
            observations: BTreeMap::new(),
            notes: BTreeMap::new(),
            root,
        }
    }

    pub fn counts(&self) -> Counts {
        let mut counts = Counts::default();
        for result in &self.results {
            counts.add(result.status);
        }
        counts
    }

    /// The cases that passed.
    pub fn passed(&self) -> BTreeSet<&str> {
        self.results
            .iter()
            .filter(|r| r.status == Status::Pass)
            .map(|r| r.name.as_str())
            .collect()
    }

    pub fn push(&mut self, result: CaseResult) {
        self.seconds += result.seconds;
        self.results.push(result);
    }
}

#[derive(Default, Clone, Copy)]
pub struct Counts {
    pub pass: usize,
    pub fail: usize,
    pub skip: usize,
    pub known: usize,
}

impl Counts {
    pub fn add(&mut self, status: Status) {
        match status {
            Status::Pass => self.pass += 1,
            Status::Fail | Status::Timeout => self.fail += 1,
            Status::Skip => self.skip += 1,
            Status::Known => self.known += 1,
        }
    }

    pub fn merge(&mut self, other: Self) {
        self.pass += other.pass;
        self.fail += other.fail;
        self.skip += other.skip;
        self.known += other.known;
    }
}

/// `23 passed, 2 skipped, 1 known issue in 4m12s`, leaving out the zeros.
pub fn tally(counts: Counts, seconds: Option<f64>) -> String {
    let mut parts = vec![format!("{} passed", counts.pass)];
    if counts.fail > 0 {
        parts.push(format!("{} failed", counts.fail));
    }
    if counts.skip > 0 {
        parts.push(format!("{} skipped", counts.skip));
    }
    if counts.known > 0 {
        parts.push(plural(counts.known, "known issue"));
    }
    let mut text = parts.join(", ");
    if let Some(seconds) = seconds {
        text += &format!(" in {}", duration(seconds));
    }
    text
}

// ---------------------------------------------------------------------------
// Console
// ---------------------------------------------------------------------------

pub const BOLD: &str = "1";
pub const DIM: &str = "2";
pub const RED: &str = "1;31";
pub const GREEN: &str = "32";
pub const YELLOW: &str = "33";
pub const MAGENTA: &str = "35";

/// Whether a case's line is open, waiting for its result.
static PENDING: AtomicBool = AtomicBool::new(false);

static COLOR: LazyLock<bool> = LazyLock::new(|| {
    std::io::stdout().is_terminal()
        && std::env::var_os("NO_COLOR").is_none()
        && std::env::var("TERM").map_or(true, |t| t != "dumb")
});

pub fn columns() -> usize {
    let mut size: libc::winsize = unsafe { std::mem::zeroed() };
    // SAFETY: TIOCGWINSZ fills `size`.
    if unsafe { libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut size) } == 0
        && size.ws_col > 0
    {
        usize::from(size.ws_col)
    } else {
        100
    }
}

pub fn paint(text: &str, style: &str) -> String {
    if *COLOR {
        format!("\x1b[{style}m{text}\x1b[0m")
    } else {
        text.to_owned()
    }
}

/// End the open case line before anything else is written.
pub fn interrupt() {
    if PENDING.swap(false, Ordering::SeqCst) {
        let mut out = std::io::stdout().lock();
        let _ = out.write_all(b"\n");
        let _ = out.flush();
    }
}

pub fn heading(text: &str) {
    println!();
    println!("{}", paint(&format!("==> {text}"), BOLD));
}

pub fn fact(key: &str, value: &str) {
    println!("  -> {key:<10}{value}");
}

/// Write a case's line up to its result, and leave it open.
pub fn begin(head: &str) {
    interrupt();
    let mut out = std::io::stdout().lock();
    let _ = out.write_all(head.as_bytes());
    let _ = out.flush();
    PENDING.store(true, Ordering::SeqCst);
}

/// End the line `begin` opened, or write it whole if something broke it.
fn finish(head: &str, tail: &str) {
    let open = PENDING.swap(false, Ordering::SeqCst);
    let mut out = std::io::stdout().lock();
    let line = if open {
        format!("{tail}\n")
    } else {
        format!("{head}{tail}\n")
    };
    let _ = out.write_all(line.as_bytes());
    let _ = out.flush();
}

pub fn bug_reference(name: &str) -> Option<String> {
    let bytes = name.as_bytes();
    (0..bytes.len()).find_map(|i| {
        let boundary = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
        if !boundary || bytes[i] != b'B' {
            return None;
        }
        let digits: String = name[i + 1..]
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        (!digits.is_empty()).then_some(digits)
    })
}

pub fn print_result(head: &str, indent: usize, result: &CaseResult) {
    let status = paint(
        &format!("{:<7}", result.status.word()),
        result.status.style(),
    );
    finish(head, &format!("{status} {:>6}", duration(result.seconds)));
    let pad = " ".repeat(indent);
    let quiet = matches!(result.status, Status::Pass | Status::Skip);
    for line in result.message.lines() {
        if quiet {
            println!("{pad}{}", paint(line, DIM));
        } else {
            println!("{pad}{line}");
        }
    }
    for line in &result.info {
        println!("{pad}{}", paint(line, DIM));
    }
    if result.status.failed()
        && let Some(number) = bug_reference(&result.name)
    {
        println!(
            "{pad}{}",
            paint(&format!("see docs/BUGS.md B{number}"), DIM)
        );
    }
}

pub fn indented(text: &str, width: usize) -> String {
    let pad = " ".repeat(width);
    text.lines()
        .map(|line| format!("{pad}{line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

// ---------------------------------------------------------------------------
// The report
// ---------------------------------------------------------------------------

/// Every run so far, in order.
pub static REPORT: LazyLock<Mutex<Vec<Run>>> = LazyLock::new(|| Mutex::new(Vec::new()));

pub fn report() -> std::sync::MutexGuard<'static, Vec<Run>> {
    REPORT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[derive(Serialize, Deserialize)]
pub struct Report {
    #[serde(default)]
    pub suite: BTreeMap<String, String>,
    pub runs: Vec<Run>,
}

impl Report {
    pub fn load(path: &Path) -> Result<Self> {
        let text =
            std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        let mut report: Self =
            serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
        for run in &mut report.runs {
            if run.key.is_empty() {
                run.key = stable_key(&run.label);
            }
        }
        Ok(report)
    }
}

pub fn write_json(path: &Path, suite: BTreeMap<String, String>) -> Result<()> {
    let runs = report();
    let body = serde_json::json!({ "suite": suite, "runs": &*runs });
    std::fs::write(path, serde_json::to_string_pretty(&body)?)
        .with_context(|| format!("writing {}", path.display()))?;
    drop(runs);
    fact("report", &path.display().to_string());
    Ok(())
}

fn xml_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if (c as u32) < 0x20 && !matches!(c, '\n' | '\r' | '\t') => {}
            c => out.push(c),
        }
    }
    out
}

pub fn junit_xml(runs: &[Run]) -> String {
    let mut xml = String::from("<?xml version='1.0' encoding='UTF-8'?>\n<testsuites>\n");
    for run in runs {
        let failures = run.results.iter().filter(|r| r.status.failed()).count();
        let skipped = run
            .results
            .iter()
            .filter(|r| matches!(r.status, Status::Skip | Status::Known))
            .count();
        let _ = writeln!(
            xml,
            "  <testsuite name=\"{}\" tests=\"{}\" failures=\"{failures}\" skipped=\"{skipped}\" time=\"{:.3}\">",
            xml_escape(&run.label),
            run.results.len(),
            run.seconds
        );
        for result in &run.results {
            let _ = write!(
                xml,
                "    <testcase name=\"{}\" classname=\"{}\" time=\"{:.3}\"",
                xml_escape(&result.name),
                xml_escape(&run.label),
                result.seconds
            );
            match result.status {
                Status::Pass => xml.push_str(" />\n"),
                Status::Fail | Status::Timeout => {
                    let kind = if result.status == Status::Fail {
                        "fail"
                    } else {
                        "timeout"
                    };
                    let _ = write!(
                        xml,
                        ">\n      <failure type=\"{kind}\">{}</failure>\n    </testcase>\n",
                        xml_escape(&result.message)
                    );
                }
                Status::Skip => {
                    let _ = write!(
                        xml,
                        ">\n      <skipped message=\"{}\" />\n    </testcase>\n",
                        xml_escape(&result.message)
                    );
                }
                // JUnit has no expected failure; a skip is what CI shows as neither.
                Status::Known => {
                    let _ = write!(
                        xml,
                        ">\n      <skipped message=\"known issue: {}\" />\n    </testcase>\n",
                        xml_escape(&result.message)
                    );
                }
            }
        }
        xml.push_str("  </testsuite>\n");
    }
    xml.push_str("</testsuites>\n");
    xml
}

pub fn write_junit(path: &Path) -> Result<()> {
    let xml = junit_xml(&report());
    std::fs::write(path, xml).with_context(|| format!("writing {}", path.display()))?;
    fact("report", &path.display().to_string());
    Ok(())
}

pub fn print_summary_table() {
    let runs = report();
    let width = runs
        .iter()
        .map(|r| r.label.len())
        .chain([5])
        .max()
        .unwrap_or(5);
    let mut header = format!("  {:<width$}  ", "target");
    for name in ["pass", "fail", "skip", "known"] {
        header += &format!("{name:>7}");
    }
    header += &format!("{:>9}", "time");
    println!("{header}");
    let mut totals = Counts::default();
    let mut total_time = 0.0;
    for run in runs.iter() {
        let counts = run.counts();
        totals.merge(counts);
        total_time += run.seconds;
        let cell = |n: usize, style: Option<&str>| {
            let text = format!("{n:>7}");
            match style {
                Some(style) if n > 0 => paint(&text, style),
                _ => text,
            }
        };
        println!(
            "  {:<width$}  {}{}{}{}{:>9}",
            run.label,
            cell(counts.pass, None),
            cell(counts.fail, Some(RED)),
            cell(counts.skip, Some(YELLOW)),
            cell(counts.known, Some(MAGENTA)),
            duration(run.seconds)
        );
    }
    if runs.len() > 1 {
        let line = format!(
            "  {:<width$}  {:>7}{:>7}{:>7}{:>7}{:>9}",
            "total",
            totals.pass,
            totals.fail,
            totals.skip,
            totals.known,
            duration(total_time)
        );
        println!("{}", paint(&line, BOLD));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bug_reference_is_found_in_a_case_name() {
        assert_eq!(
            bug_reference("regression B113: moving a file").as_deref(),
            Some("113")
        );
        assert_eq!(
            bug_reference("regression B34b: an editor share").as_deref(),
            Some("34")
        );
        assert_eq!(bug_reference("ABC123 is no bug"), None);
    }

    #[test]
    fn a_label_keys_the_same_on_every_machine() {
        assert_eq!(stable_key("My files /home/a/ProtonDrive-acc-a"), "My files");
        assert_eq!(
            stable_key("managed mirror pdfs-acceptance-0123456789abcdef0123456789abcdef"),
            "managed mirror"
        );
    }

    #[test]
    fn junit_escapes_messages_and_marks_known_issues_skipped() {
        let mut run = Run::new("t <1>", Kind::Live, PathBuf::new());
        run.push(CaseResult {
            name: "a & b".into(),
            target: "t".into(),
            status: Status::Known,
            seconds: 1.0,
            message: "\"quoted\"".into(),
            info: vec![],
            metrics: BTreeMap::new(),
        });
        let xml = junit_xml(&[run]);
        assert!(xml.contains("name=\"t &lt;1&gt;\""));
        assert!(xml.contains("known issue: &quot;quoted&quot;"));
        assert!(xml.contains("skipped=\"1\""));
    }

    #[test]
    fn a_python_report_loads_as_a_baseline() {
        let text = r#"{"runs":[{"label":"My files /x","kind":"live","facts":{},"seconds":2.0,
            "results":[{"name":"a deep tree","target":"My files /x","status":"pass","seconds":2.0,"message":"","info":[]}],
            "observations":{"a deep tree.depth":3},"notes":{}}]}"#;
        let dir =
            std::env::temp_dir().join(format!("pdfs-acceptance-test-{}", crate::util::hex_id(8)));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("r.json");
        std::fs::write(&path, text).unwrap();
        let report = Report::load(&path).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(report.runs[0].key, "My files");
        assert_eq!(report.runs[0].results[0].status, Status::Pass);
    }
}
