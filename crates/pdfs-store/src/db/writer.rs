//! The write connection, timed at each place that takes it.
//!
//! SQLite has one writer, and every write in the daemon queues for it: a file
//! created through the mount, the drain recording an upload, a listing being
//! applied. A caller that holds it across something slow makes every other
//! one wait, and from outside that only shows as a slow `open(2)`. Each lock
//! records, under the source line that took it, how long it waited and how
//! long it held the connection, so `pdfs diagnostics` can name the holder.

use std::collections::HashMap;
use std::panic::Location;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use pdfs_core::control::DbWriterSite;
use pdfs_core::lockrank::{Rank, Ranked, RankedGuard};
use rusqlite::Connection;

/// The write connection and its timings. `lock` is the only way in.
pub(crate) struct Writer {
    conn: Ranked<Connection>,
    sites: Mutex<HashMap<&'static Location<'static>, Site>>,
    /// Who holds the connection now, and since when.
    holder: Mutex<Option<(&'static Location<'static>, Instant)>>,
    /// Rows the connection had inserted, updated or deleted when it was last
    /// let go: SQLite's own count, read as each holder leaves.
    changes: AtomicU64,
}

/// What one source line did with the connection since start.
#[derive(Default, Clone, Copy)]
struct Site {
    count: u64,
    waited: Duration,
    longest_wait: Duration,
    held: Duration,
    longest_hold: Duration,
}

impl Writer {
    pub(super) fn new(conn: Connection) -> Self {
        Self {
            conn: Ranked::new(Rank::DbWriter, conn),
            sites: Mutex::new(HashMap::new()),
            holder: Mutex::new(None),
            changes: AtomicU64::new(0),
        }
    }

    /// The connection itself, for a caller that takes the `Db` apart.
    pub(super) fn into_inner(self) -> Connection {
        self.conn.into_inner()
    }

    /// Block until the connection is free, timing the wait for the caller's
    /// line.
    #[track_caller]
    pub(super) fn lock(&self) -> WriterGuard<'_> {
        let site = Location::caller();
        let asked = Instant::now();
        let guard = self.conn.lock();
        let taken = Instant::now();
        *self.holder.lock() = Some((site, taken));
        WriterGuard {
            guard,
            writer: self,
            site,
            waited: taken - asked,
            taken,
        }
    }

    /// Rows changed through this connection since it opened, as of the last
    /// time it was let go. It only grows; a reader that sees the same number
    /// twice knows nothing was written in between.
    pub(super) fn changes(&self) -> u64 {
        self.changes.load(Ordering::Acquire)
    }

    /// Every line that took the connection, the one that held it longest in
    /// total first.
    pub(super) fn sites(&self) -> Vec<DbWriterSite> {
        let holder = *self.holder.lock();
        let mut sites: Vec<DbWriterSite> = self
            .sites
            .lock()
            .iter()
            .map(|(location, site)| DbWriterSite {
                site: site_name(location),
                count: site.count,
                waited_ms: millis(site.waited),
                longest_wait_ms: millis(site.longest_wait),
                held_ms: millis(site.held),
                longest_hold_ms: millis(site.longest_hold),
                holding_ms: None,
            })
            .collect();
        if let Some((location, since)) = holder {
            let name = site_name(location);
            let holding = Some(millis(since.elapsed()));
            match sites.iter_mut().find(|site| site.site == name) {
                Some(site) => site.holding_ms = holding,
                None => sites.push(DbWriterSite {
                    site: name,
                    holding_ms: holding,
                    ..DbWriterSite::default()
                }),
            }
        }
        sites.sort_by(|a, b| b.held_ms.cmp(&a.held_ms).then(a.site.cmp(&b.site)));
        sites
    }
}

/// The write connection, held. Its hold time is recorded when it drops.
pub(crate) struct WriterGuard<'a> {
    guard: RankedGuard<'a, Connection>,
    writer: &'a Writer,
    site: &'static Location<'static>,
    waited: Duration,
    taken: Instant,
}

impl std::ops::Deref for WriterGuard<'_> {
    type Target = Connection;

    fn deref(&self) -> &Connection {
        &self.guard
    }
}

impl std::ops::DerefMut for WriterGuard<'_> {
    fn deref_mut(&mut self) -> &mut Connection {
        &mut self.guard
    }
}

impl Drop for WriterGuard<'_> {
    fn drop(&mut self) {
        let held = self.taken.elapsed();
        self.writer
            .changes
            .store(self.guard.total_changes(), Ordering::Release);
        *self.writer.holder.lock() = None;
        let mut sites = self.writer.sites.lock();
        let site = sites.entry(self.site).or_default();
        site.count += 1;
        site.waited += self.waited;
        site.longest_wait = site.longest_wait.max(self.waited);
        site.held += held;
        site.longest_hold = site.longest_hold.max(held);
    }
}

/// `nodes.rs:675` for a line in `crates/pdfs-store/src/db/nodes.rs`: the file
/// names the table group, which is enough to find the method.
fn site_name(location: &Location<'_>) -> String {
    let file = location.file();
    let file = file.rsplit('/').next().unwrap_or(file);
    format!("{file}:{}", location.line())
}

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lock_is_counted_under_the_line_that_took_it() {
        let writer = Writer::new(Connection::open_in_memory().unwrap());
        for _ in 0..3 {
            writer.lock().execute_batch("SELECT 1").unwrap();
        }
        let sites = writer.sites();
        assert_eq!(sites.len(), 1);
        assert_eq!(sites[0].count, 3);
        assert!(sites[0].site.starts_with("writer.rs:"), "{}", sites[0].site);
        assert_eq!(sites[0].holding_ms, None);
    }

    #[test]
    fn the_current_holder_is_reported_while_it_holds() {
        let writer = Writer::new(Connection::open_in_memory().unwrap());
        let held = writer.lock();
        let sites = writer.sites();
        assert_eq!(sites.len(), 1);
        assert!(sites[0].holding_ms.is_some());
        assert_eq!(sites[0].count, 0);
        drop(held);
        assert_eq!(writer.sites()[0].holding_ms, None);
    }
}
