//! What a case is, what it may touch, and how it says what it saw.

use std::any::Any;
use std::collections::BTreeMap;
use std::fmt;
use std::io;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use anyhow::{Result, anyhow};
use serde_json::Value;

use crate::daemon::Daemon;
use crate::util::{CLEAN_UNSUPPORTED, errno_name};

/// Where a case may run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// The local reference directory: an ordinary filesystem, no account.
    Reference,
    /// A Drive view of the test account: My files, a synced folder, a share.
    Live,
}

/// A case cannot run here, and that is not a failure.
#[derive(Debug)]
pub struct Skip(pub String);

impl fmt::Display for Skip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Skip {}

/// An open bug from `docs/BUGS.md` reproduced. Reported, but not a failure.
///
/// A case for an open bug returns this when the bug shows and passes when it
/// does not, so the run says when the entry can be closed.
#[derive(Debug)]
pub struct Known(pub String);

impl fmt::Display for Known {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Known {}

pub fn skip(reason: impl Into<String>) -> anyhow::Error {
    anyhow!(Skip(reason.into()))
}

/// Let a case go on for only the first `targets` targets of a run that get
/// this far, and skip it on the rest.
///
/// For a case whose result does not depend on the target, such as one on the
/// account's photos timeline: running it on every target repeats the same
/// work. Call it after the case's own skips, so that a target the case does
/// not apply to does not use up a turn.
pub fn on_first_targets(runs: &AtomicU32, targets: u32) -> Result<(), anyhow::Error> {
    if runs.fetch_add(1, Ordering::Relaxed) < targets {
        Ok(())
    } else {
        Err(skip(format!(
            "covered on the first {targets} target(s) of this run"
        )))
    }
}

/// Per-case facts, split into what must match the reference and what may not.
///
/// `record` is a claim about filesystem semantics: the mount has to agree with
/// an ordinary filesystem or the run fails. `note` is context (inode numbers,
/// block counts, which optional syscalls exist) that is reported in the diff
/// but never fails a run. Choosing between them at the call site is what keeps
/// the accepted-divergence list honest; there is no separate allowlist.
#[derive(Default)]
pub struct Observations {
    pub compared: BTreeMap<String, Value>,
    pub noted: BTreeMap<String, Value>,
}

impl Observations {
    pub fn record(&mut self, key: &str, value: impl Into<Value>) {
        self.compared.insert(key.to_owned(), value.into());
    }

    pub fn note(&mut self, key: &str, value: impl Into<Value>) {
        self.noted.insert(key.to_owned(), value.into());
    }
}

/// Bytes as a JSON value: text when it is UTF-8, escaped where it is not.
pub fn bytes_value(data: &[u8]) -> Value {
    Value::String(
        data.utf8_chunks()
            .map(|chunk| {
                let mut text = chunk.valid().to_owned();
                for byte in chunk.invalid() {
                    text += &format!("\\x{byte:02x}");
                }
                text
            })
            .collect(),
    )
}

/// The target a case runs in, as the case needs to know it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Storage {
    /// A plain local directory: the reference, or a mirror folder.
    Local,
    /// A FUSE mount of the client.
    Fuse,
}

/// Everything a case may touch: its sandbox, its recorder, and the daemon.
pub struct Ctx<'a> {
    pub root: PathBuf,
    obs: &'a mut Observations,
    pub kind: Kind,
    pub storage: Storage,
    pub daemon: Option<Arc<Daemon>>,
    /// The folder the sandbox was made in. Only when the run created that
    /// folder itself does `owns_location` allow a case to aim a destructive
    /// command at it, on the chance that the command is not refused.
    pub location: PathBuf,
    pub owns_location: bool,
    /// The other account's daemon, for the share target.
    pub peer: Option<Arc<Daemon>>,
    /// The same folder as the peer sees it, for the share target.
    pub peer_root: Option<PathBuf>,
    /// The share role the target was given: `viewer` or `editor`.
    pub share_role: Option<String>,
    pub infos: Vec<String>,
    /// What a family of cases shares beyond this: the move cases' locations,
    /// the recovery cases' sync folder.
    pub extra: Option<Arc<dyn Any + Send + Sync>>,
}

/// The result of an optional operation: did it work, and if not, why.
pub struct Outcome<T> {
    pub value: Option<T>,
}

impl<T> Outcome<T> {
    pub fn ok(&self) -> bool {
        self.value.is_some()
    }
}

impl<'a> Ctx<'a> {
    pub fn new(
        root: PathBuf,
        obs: &'a mut Observations,
        kind: Kind,
        storage: Storage,
        location: PathBuf,
    ) -> Self {
        Self {
            root,
            obs,
            kind,
            storage,
            daemon: None,
            location,
            owns_location: false,
            peer: None,
            peer_root: None,
            share_role: None,
            infos: Vec::new(),
            extra: None,
        }
    }

    /// The shared state the runner gave this family of cases.
    pub fn extra<T: Any + Send + Sync>(&self) -> Result<Arc<T>> {
        self.extra
            .clone()
            .and_then(|extra| extra.downcast::<T>().ok())
            .ok_or_else(|| anyhow!("this case runs only inside its own target"))
    }

    pub fn is_live(&self) -> bool {
        self.kind == Kind::Live
    }

    pub fn is_fuse(&self) -> bool {
        self.storage == Storage::Fuse
    }

    pub fn path(&self, name: impl AsRef<Path>) -> PathBuf {
        self.root.join(name)
    }

    /// Something worth showing under the case's result, like a measured rate.
    pub fn info(&mut self, line: impl Into<String>) {
        self.infos.push(line.into());
    }

    pub fn record(&mut self, key: &str, value: impl Into<Value>) {
        self.obs.record(key, value);
    }

    pub fn note(&mut self, key: &str, value: impl Into<Value>) {
        self.obs.note(key, value);
    }

    /// Record the portable half of a stat and note the rest.
    pub fn stat(&mut self, key: &str, path: &Path) -> Result<std::fs::Metadata> {
        let info = sys!(std::fs::symlink_metadata(path))?;
        let mode = info.mode();
        self.record(&format!("{key}.type"), mode & libc::S_IFMT);
        self.record(&format!("{key}.size"), info.len());
        self.record(&format!("{key}.is_dir"), info.is_dir());
        self.note(&format!("{key}.mode"), info.permissions().mode() & 0o7777);
        self.note(&format!("{key}.nlink"), info.nlink());
        self.note(&format!("{key}.blocks"), info.blocks());
        Ok(info)
    }

    /// Run an optional operation; demand that failure at least be clean.
    ///
    /// The reference filesystem supports more than a network filesystem can,
    /// so the outcome is a note. What is asserted is the shape of a refusal: a
    /// recognised errno, never EIO and never a hang.
    pub fn probe<T>(
        &mut self,
        key: &str,
        operation: impl FnOnce() -> io::Result<T>,
    ) -> Result<Outcome<T>> {
        self.probe_allowing(key, CLEAN_UNSUPPORTED, operation)
    }

    pub fn probe_allowing<T>(
        &mut self,
        key: &str,
        allow: &[i32],
        operation: impl FnOnce() -> io::Result<T>,
    ) -> Result<Outcome<T>> {
        match operation() {
            Ok(value) => {
                self.note(key, "ok");
                Ok(Outcome { value: Some(value) })
            }
            Err(error) => {
                let code = error.raw_os_error().unwrap_or(0);
                check!(
                    allow.contains(&code),
                    "{key}: refused with {}; expected success or one of {}",
                    errno_name(code),
                    allow
                        .iter()
                        .map(|c| errno_name(*c))
                        .collect::<Vec<_>>()
                        .join(", ")
                );
                self.note(key, format!("errno:{}", errno_name(code)));
                Ok(Outcome { value: None })
            }
        }
    }

    pub fn require_daemon(&self) -> Result<Arc<Daemon>> {
        self.daemon
            .clone()
            .ok_or_else(|| skip("no pdfs daemon for this target"))
    }

    /// The live daemon, or a skip on a mirror folder whose uploads go through
    /// its own passes rather than the queue the case watches.
    pub fn require_mount(&self, why_not: &str) -> Result<Arc<Daemon>> {
        if !self.is_fuse() {
            return Err(skip(why_not));
        }
        self.require_daemon()
    }
}

pub type CaseFn = fn(&mut Ctx<'_>) -> Result<()>;

/// What a case is about, for `--list` and for the budgets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tag {
    Contract,
    Regression,
    Cli,
    Share,
    Perf,
    Fault,
    Photos,
}

pub struct Case {
    pub name: &'static str,
    pub run: CaseFn,
    pub kinds: &'static [Kind],
    /// A case whose work is bound by per-operation server round trips gets a
    /// multiple of the per-case timeout rather than a smaller workload.
    pub budget_scale: u32,
    pub tag: Tag,
}

pub const BOTH: &[Kind] = &[Kind::Reference, Kind::Live];
pub const LIVE: &[Kind] = &[Kind::Live];

impl Case {
    pub const fn new(name: &'static str, run: CaseFn) -> Self {
        Self {
            name,
            run,
            kinds: BOTH,
            budget_scale: 1,
            tag: Tag::Contract,
        }
    }

    pub const fn live(mut self) -> Self {
        self.kinds = LIVE;
        self
    }

    pub const fn scale(mut self, scale: u32) -> Self {
        self.budget_scale = scale;
        self
    }

    pub const fn tag(mut self, tag: Tag) -> Self {
        self.tag = tag;
        self
    }

    pub fn applies_to(&self, kind: Kind) -> bool {
        self.kinds.contains(&kind)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_case_limited_to_two_targets_skips_from_the_third() {
        let runs = AtomicU32::new(0);
        assert!(on_first_targets(&runs, 2).is_ok());
        assert!(on_first_targets(&runs, 2).is_ok());
        let third = on_first_targets(&runs, 2).unwrap_err();
        assert!(third.downcast_ref::<Skip>().is_some());
    }
}
