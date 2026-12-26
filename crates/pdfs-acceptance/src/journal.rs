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
    REREAD,
    "panicked at",
];

// A stop aborts each mount's FUSE connection so the unmount cannot hang. A
// request still running then replies into a connection the kernel has
// closed, and the kernel refuses that reply with ENOENT. While a stop is in
// progress that error is expected (B276); at any other time it still counts.
const STOP_STARTED: &str = "aborted FUSE connection to unblock unmount";
const STOP_ENDED: &[&str] = &["daemon stopping", "control socket listening"];
const LATE_REPLY: &str = "Failed to send FUSE reply: No such file or directory";

// A daemon killed as it trashes the node of a create the user took back has no
// row for that node. The next one reads it again, once for each op the killed
// one had claimed. Any more than those still count.
const CLAIMS_LEFT: &str = "released drain claims left by a previous run ops=";
const REREAD: &str = "re-interned an authority missing from the local tree";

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
    let mut rereads: u32 = 0;
    for (index, line) in lines.iter().enumerate() {
        // A panic prints its message on the line after its location.
        if line.contains("panicked at") {
            let message = lines.get(index + 1).map_or("", |next| next.trim());
            found.push(format!("{line} {message}").trim_end().to_owned());
            continue;
        }
        if line.contains(STOP_STARTED) {
            stopping = true;
        } else if STOP_ENDED.iter().any(|m| line.contains(m)) {
            stopping = false;
        }
        if let Some((_, ops)) = line.split_once(CLAIMS_LEFT) {
            rereads = ops.trim().parse().unwrap_or(0);
        }
        if rereads > 0 && line.contains(REREAD) {
            rereads -= 1;
            continue;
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

/// The same problem logged again and again (a panic on every retry of one
/// listing, a reply dropped for each of them) as one line with a count, in
/// the order each first appeared. Lines count as the same when they differ
/// only in their timestamp, numbers and thread names.
pub fn grouped(problems: &[String]) -> Vec<(usize, String)> {
    let mut groups: Vec<(String, usize, String)> = Vec::new();
    for line in problems {
        let key = shape(line);
        match groups.iter_mut().find(|(k, _, _)| *k == key) {
            Some((_, count, _)) => *count += 1,
            None => groups.push((key, 1, line.clone())),
        }
    }
    groups
        .into_iter()
        .map(|(_, count, line)| (count, line))
        .collect()
}

fn shape(line: &str) -> String {
    // The timestamp first: "2026-12-16T10:56:16.148171Z  WARN …".
    let line = match line.split_once("Z ") {
        Some((stamp, rest)) if stamp.starts_with(|c: char| c.is_ascii_digit()) => rest,
        _ => line,
    };
    let mut key = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_ascii_digit() {
            while chars.peek().is_some_and(char::is_ascii_digit) {
                chars.next();
            }
            key.push('#');
        } else if key.ends_with("thread ") && c == '\'' {
            for c in chars.by_ref() {
                if c == '\'' {
                    break;
                }
            }
            key.push('#');
        } else {
            key.push(c);
        }
    }
    key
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

    #[test]
    fn a_problem_logged_again_is_counted_not_repeated() {
        let found = lines(
            "[acc-a] thread 'pdfs-fuse-meta-1' (257187) panicked at src/listing.rs:320:36:\n\
             [acc-a] 2026-12-16T10:56:16.148171Z  WARN fuser::reply: Reply not sent for operation 488\n\
             [acc-a] thread 'pdfs-fuse-6' (257192) panicked at src/listing.rs:320:36:\n\
             [acc-a] 2026-12-16T10:56:18.485302Z  WARN fuser::reply: Reply not sent for operation 490\n\
             [acc-b] thread 'pdfs-fuse-6' (1) panicked at src/listing.rs:320:36:",
        );
        let groups = grouped(&found);
        let counts: Vec<usize> = groups.iter().map(|(count, _)| *count).collect();
        assert_eq!(counts, [2, 2, 1], "{groups:?}");
        assert!(
            groups[0].1.contains("pdfs-fuse-meta-1"),
            "the first one is shown"
        );
    }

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
    fn a_killed_daemon_explains_as_many_rereads_as_it_had_claims() {
        let reread = "INFO re-interned an authority missing from the local tree; retrying";
        let left = "INFO released drain claims left by a previous run ops=1";
        let found = problems(&lines(&format!("{left}\n{reread}\n{reread}")));
        assert_eq!(found, [reread]);
        assert_eq!(problems(&lines(reread)).len(), 1);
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
