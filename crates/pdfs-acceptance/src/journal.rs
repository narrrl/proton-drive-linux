//! Fail a run that leaves errors in a daemon's log.
//!
//! A suite can pass every assertion while the daemon logs a stream of
//! failures behind it; that has happened here before, and it was only noticed
//! by reading the journal by hand. The daemons are children of the run and
//! log to its directory, so this reads their log files.

use std::sync::Arc;

use crate::daemon::Daemon;

/// Warnings that mean the daemon got something wrong, though it carried on.
///
/// A conflict copy of a run's own write is B69, B105 or B113 come back; a FUSE
/// job held for minutes is the shape of B107 and B110. A queued op whose
/// authority had to be re-read lost its row to a control move (B117) or to a
/// folder that had just landed (B120). A panic goes to stderr without a
/// tracing level, so the ERROR match does not see it (B276).
const WARNINGS: &[&str] = &[
    "queued write conflicts; keeping a conflict copy",
    "a fuse worker has held the same job for a long time",
    "re-interned an authority missing from the local tree",
    "panicked at",
];

// A stop aborts each mount's FUSE connection so the unmount cannot hang. A
// request still running then replies into a connection the kernel has
// closed, and the kernel refuses that reply with ENOENT. While a stop is in
// progress that error is expected (B276); at any other time it still counts.
const STOP_STARTED: &str = "aborted FUSE connection to unblock unmount";
const STOP_ENDED: &[&str] = &["daemon stopping", "control socket listening"];
const LATE_REPLY: &str = "Failed to send FUSE reply: No such file or directory";

/// Files a case makes conflict on purpose carry this in their name, and the
/// daemon's conflict warning names the file.
pub const INTENDED_CONFLICT: &str = "intended-conflict-";

fn error_level(line: &str) -> bool {
    line.split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .any(|word| word == "ERROR")
}

/// The lines that count as problems.
pub fn problems(lines: &[String]) -> Vec<String> {
    let mut found = Vec::new();
    let mut stopping = false;
    for line in lines {
        if line.contains(STOP_STARTED) {
            stopping = true;
        } else if STOP_ENDED.iter().any(|m| line.contains(m)) {
            stopping = false;
        }
        if (stopping && line.contains(LATE_REPLY)) || line.contains(INTENDED_CONFLICT) {
            continue;
        }
        if error_level(line) || WARNINGS.iter().any(|w| line.contains(w)) {
            found.push(line.clone());
        }
    }
    found
}

/// The problems each daemon logged since the watch started.
pub struct Watch {
    daemons: Vec<(Arc<Daemon>, u64)>,
}

impl Watch {
    pub fn new() -> Self {
        Self {
            daemons: Vec::new(),
        }
    }

    pub fn add(&mut self, daemon: &Arc<Daemon>) {
        self.daemons.push((daemon.clone(), daemon.log_len()));
    }

    pub fn problems(&self) -> Vec<String> {
        let several = self.daemons.len() > 1;
        self.daemons
            .iter()
            .flat_map(|(daemon, since)| {
                problems(&daemon.log_since(*since))
                    .into_iter()
                    .map(move |line| {
                        if several {
                            format!("[{}] {line}", daemon.instance)
                        } else {
                            line
                        }
                    })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Vec<String> {
        text.lines().map(str::to_owned).collect()
    }

    #[test]
    fn errors_and_listed_warnings_count() {
        let found = problems(&lines(
            "2026 INFO all fine\n\
             2026 ERROR pdfs_fuse: upload failed\n\
             2026 WARN pdfs_fuse: queued write conflicts; keeping a conflict copy\n\
             thread 'x' panicked at src/lib.rs:1\n\
             2026 INFO an ERRORS word is no level",
        ));
        assert_eq!(found.len(), 3, "{found:?}");
    }

    #[test]
    fn a_late_fuse_reply_during_a_stop_is_expected() {
        let found = problems(&lines(
            "INFO aborted FUSE connection to unblock unmount\n\
             ERROR Failed to send FUSE reply: No such file or directory\n\
             INFO daemon stopping\n\
             ERROR Failed to send FUSE reply: No such file or directory",
        ));
        assert_eq!(found.len(), 1, "{found:?}");
    }
}
