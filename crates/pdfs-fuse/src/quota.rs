//! The account's storage quota, as `statfs(2)` and the control socket ask
//! for it.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use parking_lot::Mutex;
use pdfs_core::{CoreError, CoreResult};
use tracing::debug;

use super::{Core, QUOTA_TTL};

/// The last account quota answer, for `statfs(2)`, and whether a refresh
/// of it is running.
#[derive(Clone)]
pub(crate) struct QuotaCache {
    /// Last account quota answer and when it was learned, for `statfs(2)`.
    ///
    /// `df` and the free-space preflight of every file manager and installer ask
    /// for this, and the answer costs a round trip — so it is served from here
    /// for [`QUOTA_TTL`] and refreshed on a worker afterwards. Total account
    /// storage moves slowly enough that a minute-old number is a better answer
    /// than either a stall or the zeroes the default implementation returns.
    last: Arc<Mutex<Option<(std::time::Instant, i64, i64)>>>,
    /// Set while a `statfs` is refreshing [`QuotaCache::last`], so the others serve
    /// the last figures instead of each holding a worker on the same request.
    refreshing: Arc<AtomicBool>,
}

impl QuotaCache {
    pub(crate) fn new() -> Self {
        Self {
            last: Arc::new(Mutex::new(None)),
            refreshing: Arc::new(AtomicBool::new(false)),
        }
    }
}

impl Core {
    /// Total account storage usage `(max_space, used_space)` in bytes, across all
    /// Proton products (not Drive-only). A remote round-trip; nothing here is
    /// cached.
    pub(crate) fn account_quota(&self) -> CoreResult<(i64, i64)> {
        let q = self.block_on_bounded(self.drive.quota()).map_err(|e| {
            self.lost_link(&e, "account quota");
            CoreError::from_api(&e, "account quota")
        })?;
        *self.quota.last.lock() = Some((std::time::Instant::now(), q.max_space, q.used_space));
        Ok((q.max_space, q.used_space))
    }

    /// The account quota as `statfs(2)` needs it: cached for [`QUOTA_TTL`],
    /// refreshed after that, and `None` when there is no usable answer at all:
    /// offline with nothing cached.
    ///
    /// Blocks on the network only when nothing was ever learned. Once a figure
    /// exists, an expired one is served at once and refreshed on a job in the
    /// background, because the callers are `df` and every "is there room?"
    /// preflight of a file manager or installer, and a stale byte count is
    /// worth more to them than a stalled syscall. The refresh used to run on
    /// the caller once the figure was a minute old: on a slow link each such
    /// `statfs` held its caller and a metadata worker for the whole round trip,
    /// up to 9 s in a day's use. Offline, the last known figures keep being
    /// served rather than degrading to zero.
    pub(crate) fn account_quota_cached(&self) -> Option<(i64, i64)> {
        let cached = *self.quota.last.lock();
        let plan = quota_plan(
            cached.map(|(at, ..)| at.elapsed()),
            self.is_online(),
            || {
                self.quota
                    .refreshing
                    .swap(true, std::sync::atomic::Ordering::AcqRel)
            },
        );
        let last = cached.map(|(_, max, used)| (max, used));
        match plan {
            QuotaPlan::Serve => last,
            QuotaPlan::ServeAndRefresh => {
                let core = self.clone();
                let spawned = self.services.spawn_job("pdfs-quota", move || {
                    core.refresh_quota();
                });
                if spawned.is_err() {
                    // Stopping: no refresh will run, so let a later call try.
                    self.quota
                        .refreshing
                        .store(false, std::sync::atomic::Ordering::Release);
                }
                last
            }
            QuotaPlan::Fetch => self.refresh_quota().or(last),
        }
    }

    /// Fetch the quota now and clear the refresh flag a caller of
    /// [`account_quota_cached`](Self::account_quota_cached) set.
    fn refresh_quota(&self) -> Option<(i64, i64)> {
        let refreshed = self.account_quota();
        self.quota
            .refreshing
            .store(false, std::sync::atomic::Ordering::Release);
        match refreshed {
            Ok(q) => Some(q),
            Err(error) => {
                debug!(%error, "account quota refresh failed; serving the last known figures");
                None
            }
        }
    }
}

/// What [`Core::account_quota_cached`] does with the figures it has.
#[derive(Debug, PartialEq, Eq)]
enum QuotaPlan {
    /// Answer with the cached figures, or with nothing, and fetch nothing.
    Serve,
    /// Answer with the expired figures, and refresh them in the background.
    ServeAndRefresh,
    /// Nothing is cached: fetch on the caller, the only way to answer at all.
    Fetch,
}

/// The plan for a quota answer, given the age of the cached figures (`None`
/// when there are none), whether Drive is reachable, and `claim`, which takes
/// the single refresh slot and returns whether it was already taken. `claim`
/// is called only when a refresh would run.
fn quota_plan(age: Option<Duration>, online: bool, claim: impl FnOnce() -> bool) -> QuotaPlan {
    if age.is_some_and(|age| age < QUOTA_TTL) || !online {
        return QuotaPlan::Serve;
    }
    if claim() {
        // Another caller is refreshing; it will fill the cache.
        return QuotaPlan::Serve;
    }
    if age.is_some() {
        QuotaPlan::ServeAndRefresh
    } else {
        QuotaPlan::Fetch
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRESH: Duration = Duration::from_secs(1);
    const EXPIRED: Duration = Duration::from_secs(3600);

    #[test]
    fn fresh_figures_are_served_without_a_refresh() {
        let plan = quota_plan(Some(FRESH), true, || panic!("no refresh is claimed"));
        assert_eq!(plan, QuotaPlan::Serve);
    }

    #[test]
    fn expired_figures_are_served_while_they_refresh() {
        assert_eq!(
            quota_plan(Some(EXPIRED), true, || false),
            QuotaPlan::ServeAndRefresh
        );
    }

    #[test]
    fn only_an_empty_cache_waits_for_drive() {
        assert_eq!(quota_plan(None, true, || false), QuotaPlan::Fetch);
    }

    #[test]
    fn one_refresh_runs_at_a_time() {
        assert_eq!(quota_plan(Some(EXPIRED), true, || true), QuotaPlan::Serve);
        assert_eq!(quota_plan(None, true, || true), QuotaPlan::Serve);
    }

    #[test]
    fn offline_serves_what_is_known() {
        let plan = quota_plan(Some(EXPIRED), false, || panic!("no refresh offline"));
        assert_eq!(plan, QuotaPlan::Serve);
        assert_eq!(
            quota_plan(None, false, || panic!("no refresh offline")),
            QuotaPlan::Serve
        );
    }
}
