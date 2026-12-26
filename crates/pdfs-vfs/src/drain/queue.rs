//! The drain's worker loop: claiming due `pending_op` rows, checking each
//! against the write access its nodes have, performing it, and putting it back
//! on the clock when it fails.
//!
//! Two invariants matter more than anything else here, because between them
//! they are the only thing standing between a queued write and lost data:
//!
//! 1. A staged blob is the *only* copy of the user's bytes. It is dropped only
//!    after the op it belongs to has provably landed — never before, and never
//!    on a failure path that might be retried.
//! 2. A failure never pauses the queue. Recording it pushes that op's
//!    `next_attempt_at` past now, so one file wedged against a vanished parent
//!    cannot hold up an unrelated upload behind it.
//!
//! When the remote has moved on underneath a queued revision, the losing bytes
//! are kept as a conflict copy rather than discarded — see
//! [`Drain::revision_conflict`].

use std::time::Duration;

use parking_lot::Mutex;
use pdfs_core::control::SyncIssue;
use pdfs_drive::{is_network_error, parse_uid};
use pdfs_store::db::{
    OP_CREATE, OP_MKDIR, OP_RENAME, OP_REVISION, OP_TRASH, PARK_EXPIRY_MS, PendingOp, RenameMeta,
};
use proton_drive_rs::proton_sdk::api::ResponseCode;
use proton_drive_rs::proton_sdk::error::ProtonError;
use proton_drive_rs::proton_sdk::ids::NodeUid;
use tracing::{debug, error, info, warn};

use super::{
    ChangedSinceCheck, DRAIN_BACKOFF_MAX, DRAIN_BACKOFF_MIN, Drain, DrainHost, MayLandLate,
    NameHeld, ReadBackPending, TrashedMove, is_local_uid_str, now_millis,
};

/// How long the drain worker sleeps when it has nothing due. It is woken
/// directly on a new write or a reconnect, so this only bounds how late a
/// backoff can fire.
pub const DRAIN_IDLE_POLL: Duration = Duration::from_secs(30);

/// How soon an op the access check refused is looked at again.
pub const DRAIN_ACCESS_RECHECK: Duration = Duration::from_secs(5);

/// How long an op may stay access-deferred before the deferral is reported as a
/// failure instead of retried in silence.
///
/// An access deferral costs no attempt and records no error, which is right for
/// the case it was written for: a share downgraded while the queue was moving,
/// undone a moment later. It is wrong for anything that does not clear. Until
/// this window existed such an op was re-deferred every
/// [`DRAIN_ACCESS_RECHECK`] indefinitely with `attempts` at zero, `last_error`
/// null and only a `debug!` line to show for it, so `pdfs status` counted it
/// among ordinary queued uploads and nothing ever said otherwise.
///
/// The condition that produced that in practice — a node absent from the local
/// tree, which [`Db::effective_node_access`] used to report indistinguishably
/// from a revoked permission — is now answered directly by
/// [`Drain::resolve_unknown_authority`]. This window remains the backstop for
/// every deferral that does not resolve, including a refetch that keeps not
/// helping.
///
/// Five minutes is far longer than a permission change takes to settle and far
/// shorter than a user's patience with bytes that are not moving. Past it each
/// recheck records a failure, so the op enters the ordinary backoff and, at
/// [`FAILING_ATTEMPTS`], is counted and named by `Response::Status`.
///
/// [`Db::effective_node_access`]: pdfs_store::db::Db::effective_node_access
/// [`FAILING_ATTEMPTS`]: pdfs_store::db::FAILING_ATTEMPTS
pub const DRAIN_ACCESS_DEFER_LIMIT: Duration = Duration::from_secs(300);

/// Whether a node may be written, as agreed by every authority that has an
/// opinion — or the fact that none of them does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteAuthority {
    /// The persisted tree and every resident view agree: writable.
    Writable,
    /// At least one authority refuses it, or could not be consulted. Fails
    /// closed, so a lookup error lands here.
    Denied,
    /// The node is not in the local tree, so there is no authority to consult.
    /// Not the same as a refusal, and callers that can ask the remote should.
    Unknown,
}

/// Whether `uid` may be written: the access the store records for it, and
/// every access `live` shows it with in a view, must all allow it. A node the
/// store does not have is [`WriteAuthority::Unknown`]; a lookup that fails is
/// a refusal.
pub fn write_authority_of(
    db: &pdfs_store::db::Db,
    uid: &NodeUid,
    live: &[pdfs_core::Access],
) -> WriteAuthority {
    let persisted = match db.effective_node_access(uid) {
        Ok(Some(access)) => access,
        Ok(None) => return WriteAuthority::Unknown,
        Err(error) => {
            error!(%uid, %error, "db effective access lookup failed");
            return WriteAuthority::Denied;
        }
    };
    if persisted.writable() && live.iter().all(|access| access.writable()) {
        WriteAuthority::Writable
    } else {
        WriteAuthority::Denied
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrainDisposition {
    Applied,
    AccessDeferred,
    /// An authority this op needs is missing from the local tree, so no access
    /// answer exists for it yet. Carries the uid to ask the remote about.
    AuthorityUnknown(NodeUid),
}

/// Why an op went back on the clock without consuming an attempt. Only affects
/// what the user is told — every variant is deferred and reported identically.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessDeferral {
    /// An authority the tree knows about refuses the write.
    NotWritable,
    /// An authority missing from the tree was just re-read from the remote and
    /// re-interned; the access check gets another look on the next pass.
    AuthorityRefetched,
    /// An authority missing from the tree could not be asked about.
    RemoteUnreachable,
}

impl AccessDeferral {
    pub fn log_reason(self) -> &'static str {
        match self {
            Self::NotWritable => "the node is not writable",
            Self::AuthorityRefetched => "the node was missing locally and has been re-read",
            Self::RemoteUnreachable => "the node is missing locally and the remote is unreachable",
        }
    }

    /// Phrased to complete "<reason> for 300s." in a recorded `last_error`, so
    /// the text the user sees names the actual condition rather than the
    /// permission question it used to be flattened into.
    pub fn failure_reason(self) -> &'static str {
        match self {
            Self::NotWritable => "the share has not been writable",
            Self::AuthorityRefetched => {
                "the node has been missing from the local tree, and re-reading it from the remote \
                 has not restored it"
            }
            Self::RemoteUnreachable => {
                "the node has been missing from the local tree and the remote has been unreachable"
            }
        }
    }
}

pub fn pending_op_authorities(op: &PendingOp) -> Result<Vec<NodeUid>, Box<dyn std::error::Error>> {
    let uid = || -> Result<NodeUid, Box<dyn std::error::Error>> {
        parse_uid(&op.uid)
            .ok_or_else(|| Box::<dyn std::error::Error>::from("pending op has an unparseable uid"))
    };
    let parent = || -> Result<NodeUid, Box<dyn std::error::Error>> {
        let parent = op
            .parent_uid
            .as_deref()
            .ok_or("pending op has no parent authority")?;
        parse_uid(parent).ok_or_else(|| {
            Box::<dyn std::error::Error>::from("pending op has an unparseable parent")
        })
    };
    match op.kind.as_str() {
        // What a withdrawn create leaves: nothing on Drive to ask about but
        // the folder it was sent to, where the node it may have made is
        // trashed (`Core::drain_trash`).
        OP_TRASH if is_local_uid_str(&op.uid) => match op.parent_uid.as_deref() {
            Some(folder) if !is_local_uid_str(folder) => Ok(vec![parent()?]),
            _ => Ok(Vec::new()),
        },
        OP_REVISION | OP_TRASH => Ok(vec![uid()?]),
        OP_CREATE | OP_MKDIR => Ok(vec![parent()?]),
        OP_RENAME => {
            let mut authorities = vec![uid()?];
            if let Some(json) = op.meta_json.as_deref() {
                let meta: RenameMeta = serde_json::from_str(json)?;
                authorities.push(
                    parse_uid(&meta.original_parent_uid)
                        .ok_or("rename op has an unparseable original parent")?,
                );
            } else {
                // Rows written by 1.1.1 predate foreign shared mounts. Their
                // source tree was necessarily owned, so the node plus desired
                // destination are the complete available authority set.
            }
            authorities.push(parent()?);
            authorities.dedup();
            Ok(authorities)
        }
        other => Err(format!("unknown pending op kind {other:?}").into()),
    }
}

pub fn run_authorized_drain(
    op: &PendingOp,
    mut authority_of: impl FnMut(&NodeUid) -> WriteAuthority,
    apply: impl FnOnce() -> Result<(), Box<dyn std::error::Error>>,
) -> Result<DrainDisposition, Box<dyn std::error::Error>> {
    // This check is the admission/linearization point. A downgrade that lands
    // first defers the op; one observed afterwards does not revoke this admitted
    // attempt. Every later queued operation rechecks. No permission lock is
    // held across remote latency.
    for authority in pending_op_authorities(op)? {
        let mut access = authority_of(&authority);
        // The trash of a node a withdrawn create made after all. The node was
        // never in the tree, and the folder it is in answers for it. Read from
        // Drive instead, the deleted node got a row here, and its trash waited
        // for that (`docs/BUGS.md` B425).
        if access == WriteAuthority::Unknown
            && op.kind == OP_TRASH
            && let Some(folder) = op.parent_uid.as_deref().and_then(parse_uid)
        {
            access = authority_of(&folder);
        }
        match access {
            WriteAuthority::Writable => {}
            WriteAuthority::Denied => return Ok(DrainDisposition::AccessDeferred),
            // Nothing in the tree can answer for this node. Deferring on it
            // waits for a permission change that has no reason to come, so the
            // caller asks the remote instead (B83).
            WriteAuthority::Unknown => {
                return Ok(DrainDisposition::AuthorityUnknown(authority));
            }
        }
    }
    apply()?;
    Ok(DrainDisposition::Applied)
}

impl<H: DrainHost> Drain<'_, H> {
    /// Drain the pending-op queue: the background half of every write.
    ///
    /// Runs for the life of the mount. Ops are replayed oldest-first, each
    /// retried with doubling backoff and *never* dropped on failure — the staged
    /// blob is the only copy of the user's bytes, so a failed op stays queued
    /// until it lands or the user deletes the file.
    ///
    /// A failure does not pause the queue. Recording it pushes that op's
    /// `next_attempt_at` past `now`, so the next pass simply picks the next op
    /// that is due — one file wedged against a folder that no longer exists must
    /// not hold up an unrelated upload behind it. The worker only blocks once
    /// nothing is due at all.
    ///
    /// Several of these run at once (`DRAIN_WORKERS` in `pdfs-fuse`), sharing the queue
    /// through [`Db::claim_next_due_op`]: the alternative was that a 10 GiB
    /// upload held every queued rename, trash and small write behind it for as
    /// long as it took. Ordering only has to hold *per node*, and the claim
    /// query is what guarantees it — no two workers are ever on one uid.
    ///
    /// `primary` marks the one worker that also runs the queue's idle chores.
    /// They are cheap, but they are not per-op work and doing them in every
    /// worker would just multiply them.
    ///
    /// [`Db::claim_next_due_op`]: pdfs_store::db::Db::claim_next_due_op
    pub fn run_pending_drain(&self, primary: bool) {
        loop {
            // Between ops, never inside one: an op that has started is either
            // retired or released, so stopping here cannot leave the queue with
            // a row claimed by a worker that no longer exists (`docs/BUGS.md` B44).
            if self.host.is_stopping() {
                debug!(primary, "drain worker stopping");
                return;
            }
            let now = now_millis();
            // Offline or paused, nothing is claimed. A claimed create may be on
            // the wire, so trashing its folder kept it as a trash; claimed
            // only to be handed back, it was kept although nothing had sent
            // it (`docs/BUGS.md` B178).
            let online = self.host.is_online();
            let paused = self.host.sync_paused();
            // One row, chosen and *claimed* by the database. Reading the whole
            // queue to pick one op made a long queue quadratic to drain, and
            // held the shared connection — and so every FUSE metadata call —
            // for the duration.
            let due = match (online && !paused)
                .then(|| self.db.claim_next_due_op(now))
                .transpose()
            {
                Ok(due) => due.flatten(),
                Err(error) => {
                    error!(%error, "claiming the next pending operation failed");
                    self.wait_for_drain_work();
                    continue;
                }
            };
            let op = match due {
                Some(op) => op,
                None => {
                    if primary {
                        // Nothing to upload is exactly when the connection is
                        // free, so this is where the read path's buffered LRU
                        // touches get written (`ContentCache::flush_touches`).
                        // Cheap and a no-op when empty.
                        self.cache.flush_touches();
                        self.host.idle_recovery(online);
                        // Parked rows are invisible to `claim_next_due_op`, so
                        // an idle queue is exactly when a park that has outlived
                        // its writer has to be noticed.
                        self.sweep_parked_creates();
                    }
                    self.wait_for_drain_work_or_due(online && !paused);
                    continue;
                }
            };
            let outcome = run_authorized_drain(
                &op,
                |uid| self.host.write_authority(uid),
                || self.drain_op(&op),
            );
            if matches!(outcome, Ok(DrainDisposition::AccessDeferred)) {
                self.defer_for_access(&op, AccessDeferral::NotWritable);
                continue;
            }
            if let Ok(DrainDisposition::AuthorityUnknown(ref authority)) = outcome {
                self.resolve_unknown_authority(&op, authority);
                continue;
            }
            // The access check let this attempt through, so any earlier run of
            // deferrals is over and must not be counted against the next one.
            if matches!(outcome, Ok(DrainDisposition::Applied)) {
                if let Err(error) = self.db.clear_op_access_deferral(op.id) {
                    debug!(uid = %op.uid, %error, "clearing an access-deferral window failed");
                }
                // What landed may have made other ops claimable: the files
                // made in a folder that has its uid now, the next change to the
                // same node. This worker only takes one of them; the others
                // slept until the next idle poll.
                self.wake();
            }
            if let Err(e) = outcome {
                let attempts = op.attempts + 1;
                let err_str = e.to_string();
                // Never infer that user data is disposable from an error string
                // or an arbitrary retry count. The staged blob and this row are
                // the only durable description of an accepted write. Even a
                // permission/quota error can become recoverable after the user
                // changes account state, and deleting the row here made the blob
                // unreachable after five ordinary network failures.
                //
                // A name a change of ours is about to free is a wait, not a
                // failure: the trash or rename holding it lands in moments.
                let held = waits_for_name(e.as_ref());
                let short = held
                    || waits_for_read_back(e.as_ref())
                    || waits_for_check(e.as_ref())
                    || waits_for_late_create(e.as_ref());
                let backoff = drain_backoff(attempts, short, op.id);
                warn!(uid = %op.uid, attempts, error = %err_str, "pending upload failed; will retry");
                if let Err(e) = self.db.record_attempt_failure(
                    op.id,
                    &op.kind,
                    &err_str,
                    now_millis() + backoff.as_millis() as i64,
                ) {
                    error!(uid = %op.uid, error = %e, "recording a drain failure failed");
                    self.release_claim(&op);
                    self.wait_for_drain_work();
                    continue;
                }
                // What held the name wakes the ops waiting for it as it lets go
                // (`Db::wake_ops_waiting_for`). Letting go between our check and
                // the record above woke nothing, and the op sat out its backoff.
                // A create on the wire holds it where the database cannot see:
                // woken here, the op spent its waits in milliseconds and landed
                // under a conflict name (`docs/BUGS.md` B154).
                if held
                    && let Some(name) = op.name.as_deref()
                    && !self.creating_named(&op, name)
                    && let Err(e) = self.db.wake_ops_waiting_for(name)
                {
                    debug!(uid = %op.uid, error = %e, "waking the ops waiting for a name failed");
                }
                // A drain that cannot reach Drive has lost the link as surely as
                // a syscall that cannot. Unmarked, a short outage only the drain
                // met had no probe to see the link return, and the op sat out
                // its backoff long after (`docs/BUGS.md` B189).
                if let Some(proton) = proton_error(e.as_ref()) {
                    self.host.lost_link(proton, "drain");
                }
                // A failure to reach Drive says nothing about an earlier refusal,
                // so it keeps the issue that refusal recorded.
                if let Some(issue) = refusal(e.as_ref()) {
                    self.record_issue(&op, issue);
                }
                match self.db.retry_if_retargeted(
                    op.id,
                    op.parent_uid.as_deref(),
                    op.name.as_deref(),
                    op.blob_path.as_deref(),
                ) {
                    Ok(true) => {
                        debug!(uid = %op.uid, "create was renamed or rewritten while it failed; retrying")
                    }
                    Ok(false) => {}
                    Err(e) => {
                        debug!(uid = %op.uid, error = %e, "checking a failed create's target failed")
                    }
                }
            }
            // Unconditionally, on every path: a handler that retired its own row
            // leaves nothing to release, and one that returned without retiring
            // must not leave the row claimed by a worker that has moved on.
            self.release_claim(&op);
        }
    }

    /// Put an op the access check refused back on the clock, and decide whether
    /// its refusal is still news.
    ///
    /// Inside [`DRAIN_ACCESS_DEFER_LIMIT`] a deferral is what it always was: no
    /// attempt consumed, no error recorded, retried in five seconds. Past it the
    /// deferral is reported through [`Db::record_op_failure`] like any other
    /// stuck op, which is what puts it in `attempts`, in `last_error`, and — at
    /// [`FAILING_ATTEMPTS`] — in the `failing_ops` count and error text that
    /// `pdfs status` and the GUI show. The row and its staged blob stay exactly
    /// where they are either way; this changes only whether the user can see
    /// them.
    ///
    /// [`Db::record_op_failure`]: pdfs_store::db::Db::record_op_failure
    /// [`FAILING_ATTEMPTS`]: pdfs_store::db::FAILING_ATTEMPTS
    pub fn defer_for_access(&self, op: &PendingOp, reason: AccessDeferral) {
        let now = now_millis();
        let next_attempt_at = now + DRAIN_ACCESS_RECHECK.as_millis() as i64;
        let since = match self.db.defer_op_for_access(op.id, now, next_attempt_at) {
            Ok(since) => since,
            Err(error) => {
                error!(
                    uid = %op.uid,
                    %error,
                    "deferring access-blocked pending operation failed"
                );
                self.release_claim(op);
                self.wait_for_drain_work();
                return;
            }
        };
        let blocked = Duration::from_millis(now.saturating_sub(since).max(0) as u64);
        if since == now {
            // The first deferral of a run, at `warn!`: a write the mount accepted
            // is not going anywhere for now, and that is worth a line even when
            // the next recheck clears it.
            warn!(
                uid = %op.uid,
                kind = %op.kind,
                reason = reason.log_reason(),
                "pending operation deferred"
            );
        }
        if blocked >= DRAIN_ACCESS_DEFER_LIMIT {
            let attempts = op.attempts + 1;
            let backoff = DRAIN_BACKOFF_MIN
                .saturating_mul(1u32 << attempts.min(6))
                .min(DRAIN_BACKOFF_MAX);
            let error = format!(
                "{} for {}s. The staged bytes are kept.",
                reason.failure_reason(),
                blocked.as_secs()
            );
            warn!(uid = %op.uid, attempts, blocked_secs = blocked.as_secs(),
                  "pending operation has been access-blocked past the limit; reporting it");
            if let Err(error) =
                self.db
                    .record_op_failure(op.id, &error, now_millis() + backoff.as_millis() as i64)
            {
                error!(uid = %op.uid, %error, "recording an access-deferral failure failed");
            }
            if reason != AccessDeferral::RemoteUnreachable {
                self.record_issue(op, Some(SyncIssue::Access));
            }
        } else {
            debug!(
                uid = %op.uid,
                next_attempt_at,
                blocked_secs = blocked.as_secs(),
                reason = reason.log_reason(),
                "pending operation deferred until access is writable"
            );
        }
        self.release_claim(op);
    }

    /// Answer an authority the local tree has no row for by asking the remote,
    /// rather than deferring on a permission question nobody asked (B83).
    ///
    /// Three outcomes, and the point of the whole exercise is that they are
    /// three:
    ///
    /// * the node is still there — the tree simply lost it (a pruned subtree, a
    ///   mount whose registration went away). Re-intern it and the next pass has
    ///   a real access answer to work with.
    /// * the node is gone remotely. That is a permanent, *known* condition, so
    ///   it is recorded as a failure immediately instead of waiting out
    ///   [`DRAIN_ACCESS_DEFER_LIMIT`] to say so. The row and its staged blob are
    ///   kept, as on every other failure path — the bytes are still the user's,
    ///   and `pdfs recover` is how they get them back.
    /// * we could not ask. Ordinary deferral; the network is the network.
    pub fn resolve_unknown_authority(&self, op: &PendingOp, authority: &NodeUid) {
        let fetched = self.fetch_node_remote(authority);
        // The trash a withdrawn create left looks for the node it may have made
        // in the folder it was sent to. A folder trashed or gone took that node
        // with it, so there is nothing left to trash. Most often it is gone
        // because the user removed it with the file, and its trash landed first
        // (`docs/BUGS.md` B168).
        let folder_gone = match &fetched {
            Ok(None) => true,
            Ok(Some(node)) => node.trashed,
            Err(_) => false,
        };
        if op.kind == OP_TRASH
            && is_local_uid_str(&op.uid)
            && folder_gone
            && let Some(uid) = parse_uid(&op.uid)
        {
            debug!(uid = %op.uid, %authority, "a withdrawn create's folder is gone; trash op satisfied");
            if let Err(error) = self.retire_trash_op(op, &uid) {
                error!(uid = %op.uid, %error, "retiring a withdrawn create's trash failed");
                self.release_claim(op);
                return;
            }
            return;
        }
        match fetched {
            Ok(Some(node)) => {
                if let Err(error) = self.db.upsert_node(&node) {
                    error!(uid = %op.uid, %authority, %error,
                           "re-interning a queued operation's missing authority failed");
                } else {
                    info!(uid = %op.uid, %authority,
                          "re-interned an authority missing from the local tree; retrying");
                }
                // Deferred, not applied: the re-read has to go through the same
                // access check as everything else, on the next pass. The window
                // keeps running, so a refetch that never actually helps still
                // gets reported instead of looping in silence.
                self.defer_for_access(op, AccessDeferral::AuthorityRefetched);
            }
            Ok(None) => {
                let attempts = op.attempts + 1;
                let backoff = DRAIN_BACKOFF_MIN
                    .saturating_mul(1u32 << attempts.min(6))
                    .min(DRAIN_BACKOFF_MAX);
                let error = format!(
                    "{authority} no longer exists remotely, so this operation has nothing to \
                     apply to. The staged bytes are kept."
                );
                warn!(uid = %op.uid, %authority, attempts,
                      "a queued operation's authority is gone remotely; reporting it");
                if let Err(error) = self.db.record_op_failure(
                    op.id,
                    &error,
                    now_millis() + backoff.as_millis() as i64,
                ) {
                    error!(uid = %op.uid, %error, "recording a missing-authority failure failed");
                }
                self.record_issue(op, Some(SyncIssue::Missing));
                self.release_claim(op);
            }
            Err(error) => {
                debug!(uid = %op.uid, %authority, %error,
                       "could not ask the remote about a missing authority");
                self.defer_for_access(op, AccessDeferral::RemoteUnreachable);
            }
        }
    }

    /// Store why Drive refused `op`, or that its latest failure was no refusal.
    pub fn record_issue(&self, op: &PendingOp, issue: Option<SyncIssue>) {
        if let Err(error) = self.db.set_op_issue(op.id, issue.map(SyncIssue::as_str)) {
            error!(uid = %op.uid, %error, "recording a sync issue failed");
        }
    }

    /// Block until there is plausibly something to do: a new op, a reconnect, or
    /// the shortest outstanding backoff elapsing.
    pub fn wait_for_drain_work(&self) {
        sleep_for_drain_work(
            &self.state.drain_wake,
            || self.host.is_stopping(),
            DRAIN_IDLE_POLL,
        );
    }

    /// Like [`wait_for_drain_work`](Self::wait_for_drain_work), but first
    /// checks whether a debounced or backed-off op is due before the idle-poll
    /// ceiling. A 2-second debounce must not sleep 30 seconds.
    ///
    /// `claiming` is false while the worker claims nothing (offline or
    /// paused); see [`idle_wait`].
    pub fn wait_for_drain_work_or_due(&self, claiming: bool) {
        let earliest = if claiming {
            self.db.earliest_due_at().ok().flatten()
        } else {
            None
        };
        let timeout = idle_wait(claiming, earliest, now_millis());
        sleep_for_drain_work(&self.state.drain_wake, || self.host.is_stopping(), timeout);
    }

    /// Perform one queued op and retire it.
    pub fn drain_op(&self, op: &PendingOp) -> Result<(), Box<dyn std::error::Error>> {
        // Adopting the node rebases a queued write of it onto the create's
        // revision in the database. Sent as it was read before, the write was
        // still based on the file as it was made here, and one that did not
        // cover the file landed as a conflict copy (`docs/BUGS.md` B319).
        let reread;
        let op = if self.finish_adoption(op)? && op.kind == OP_REVISION {
            // A write always has a sidecar: none means the op went meanwhile,
            // replaced by a trash, and there is nothing left to send.
            let meta = self
                .db
                .op_meta(op.id)?
                .ok_or("the queued write was dropped while its node was adopted")?;
            reread = PendingOp {
                meta_json: Some(meta),
                ..op.clone()
            };
            &reread
        } else {
            op
        };
        let ended = match op.kind.as_str() {
            OP_REVISION => self.drain_revision(op),
            OP_CREATE | OP_MKDIR => self.drain_local_node(op),
            OP_RENAME => self.drain_rename(op),
            OP_TRASH => self.drain_trash(op),
            other => Err(format!("unknown pending op kind {other:?}").into()),
        };
        self.release_twins(op);
        ended
    }

    /// Retire parks that are never going to end (docs/BUGS.md B70).
    ///
    /// A parked create waits for one event: the rename from the transient name
    /// to the finished one. Nothing else ever un-parks it, and plenty of writers
    /// never perform it — an editor unlinks its swap file, a download is
    /// abandoned, or the file was always going to be called `index.tmp`. Such a
    /// row stayed at `PARK_UNTIL` for the life of the database, pinning the
    /// only copy of its bytes in `staging/` and counting against the queue.
    ///
    /// Two outcomes, and neither deletes bytes a user can still see:
    ///
    /// * The node is gone from the tree — the file was deleted while its create
    ///   was parked, so the create is no longer wanted. The op and its blob go,
    ///   which is what [`Drain::discard_queued_ops`] would have done had the
    ///   delete path reached it.
    /// * The node is still there and has been parked past
    ///   [`PARK_EXPIRY_MS`] with nothing holding it open — the park has outlived
    ///   the writer it was protecting. Un-park it, and the ordinary drain
    ///   uploads it like any other create.
    ///
    /// An open node is left alone whatever its age: it is still being written.
    pub fn sweep_parked_creates(&self) {
        let parked = match self.db.parked_create_ops() {
            Ok(parked) if !parked.is_empty() => parked,
            Ok(_) => return,
            Err(error) => {
                warn!(%error, "reading parked creates failed; skipping the park sweep");
                return;
            }
        };
        let now = now_millis();
        let (mut released, mut dropped) = (0usize, 0usize);
        for op in &parked {
            let Some(uid) = parse_uid(&op.uid) else {
                continue;
            };
            let name = op.name.as_deref().unwrap_or("?");
            let listed = match self.db.node_by_uid(&op.uid) {
                Ok(known) => known.is_some(),
                // Never infer "deleted" from a failed read: that would discard
                // the bytes over a transient database error.
                Err(error) => {
                    debug!(%uid, %error, "cannot tell whether a parked node still exists");
                    continue;
                }
            };
            match park_verdict(op.created_at, now, self.is_open_anywhere(&uid), listed) {
                ParkVerdict::Keep => continue,
                ParkVerdict::Drop => {
                    if let Err(error) = self.discard_queued_ops(&uid) {
                        warn!(%uid, name, ?error, "dropping a deleted transient's parked create failed");
                        continue;
                    }
                    dropped += 1;
                    debug!(%uid, name, "dropped a parked create whose file was deleted");
                    continue;
                }
                ParkVerdict::Release => {}
            }
            match self.db.set_create_hold(&op.uid, false) {
                Ok(true) => {
                    released += 1;
                    info!(%uid, name, parked_ms = now - op.created_at,
                          "un-parked a transient create that was never renamed; uploading it");
                }
                Ok(false) => {}
                Err(error) => warn!(%uid, name, %error, "un-parking an expired park failed"),
            }
        }
        if released > 0 || dropped > 0 {
            info!(released, dropped, "swept parked creates");
        }
        if released > 0 {
            self.wake();
        }
    }
}

/// The answer from Drive somewhere in `e`'s chain, if it got that far.
pub fn proton_error<'e>(e: &'e (dyn std::error::Error + 'static)) -> Option<&'e ProtonError> {
    std::iter::successors(Some(e), |e| e.source()).find_map(|e| e.downcast_ref::<ProtonError>())
}

/// What a failed attempt says about its op's sync issue: `None` when Drive
/// could not be reached, which says nothing; otherwise the issue Drive's answer
/// is, or `Some(None)` for a failure that is not a refusal.
pub fn refusal(e: &(dyn std::error::Error + 'static)) -> Option<Option<SyncIssue>> {
    if e.is::<TrashedMove>() {
        return Some(Some(SyncIssue::Trashed));
    }
    let proton = proton_error(e)?;
    // A refused session refuses everything, so it says nothing about this
    // op either; the mount is offline for it (`Core::lost_link`).
    if is_network_error(proton) || pdfs_core::error::session_revoked(proton) {
        return None;
    }
    let ProtonError::Api(api) = proton else {
        return Some(None);
    };
    Some(match api.code {
        ResponseCode::InsufficientQuota
        | ResponseCode::InsufficientSpace
        | ResponseCode::InsufficientVolumeQuota => Some(SyncIssue::Quota),
        ResponseCode::Forbidden | ResponseCode::NotEnoughPermissions => Some(SyncIssue::Access),
        ResponseCode::DoesNotExist => Some(SyncIssue::Missing),
        ResponseCode::TooManyChildren | ResponseCode::NestingTooDeep => Some(SyncIssue::Limit),
        ResponseCode::InvalidValue | ResponseCode::IncompatibleState => Some(SyncIssue::Rejected),
        _ => None,
    })
}

/// What the park sweep does with one parked create.
#[derive(Debug, PartialEq, Eq)]
pub enum ParkVerdict {
    /// Leave it parked: the rename it waits for can still come.
    Keep,
    /// Un-park it: nothing will rename it now, so the bytes go up as they are.
    Release,
    /// Drop it: the file was deleted, so the create is no longer wanted.
    Drop,
}

/// How long a parked create whose node is not `listed` is kept anyway. The
/// create is queued before its node is written, and a sweep in between took the
/// file for deleted (docs/BUGS.md B145).
pub const PARK_UNLISTED_GRACE_MS: i64 = 60 * 1000;

/// Judge one parked create by its age and whether its node is `listed`. An open
/// node is kept whatever its age — it is still being written, and the rename is
/// the writer's last step.
pub fn park_verdict(created_at: i64, now: i64, open: bool, listed: bool) -> ParkVerdict {
    let age = now - created_at;
    if open {
        ParkVerdict::Keep
    } else if !listed {
        if age < PARK_UNLISTED_GRACE_MS {
            ParkVerdict::Keep
        } else {
            ParkVerdict::Drop
        }
    } else if age < PARK_EXPIRY_MS {
        ParkVerdict::Keep
    } else {
        ParkVerdict::Release
    }
}

/// Whether a failed attempt only waited for a name ([`NameHeld`]).
pub fn waits_for_name(e: &(dyn std::error::Error + 'static)) -> bool {
    std::iter::successors(Some(e), |e| e.source()).any(|e| e.is::<NameHeld>())
}

/// Whether `e`, or an error it wraps, is a write waiting for the read-back of
/// the file's last upload ([`ReadBackPending`]): a short wait, like a held name.
pub fn waits_for_read_back(e: &(dyn std::error::Error + 'static)) -> bool {
    std::iter::successors(Some(e), |e| e.source()).any(|e| e.is::<ReadBackPending>())
}

/// Whether `e`, or an error it wraps, is a write whose file changed between
/// its check and its upload ([`ChangedSinceCheck`]): a short wait, like a held
/// name.
pub fn waits_for_check(e: &(dyn std::error::Error + 'static)) -> bool {
    std::iter::successors(Some(e), |e| e.source()).any(|e| e.is::<ChangedSinceCheck>())
}

/// Whether `e`, or an error it wraps, is an op waiting for what an unanswered
/// create may still make ([`MayLandLate`]): a short wait, like a held name.
pub fn waits_for_late_create(e: &(dyn std::error::Error + 'static)) -> bool {
    std::iter::successors(Some(e), |e| e.source()).any(|e| e.is::<MayLandLate>())
}

/// How long an op waits after its `attempts`-th failure: doubling from
/// [`DRAIN_BACKOFF_MIN`] up to [`DRAIN_BACKOFF_MAX`], plus up to a fifth more,
/// different for each op (`seed`), so that ops that failed together are not
/// all retried in the same second. One that waits for a name (`held`) waits
/// the minimum.
///
/// The doubling stopped at 2^6, 128 s, so the maximum was never reached.
pub fn drain_backoff(attempts: i64, held: bool, seed: i64) -> Duration {
    if held {
        return DRAIN_BACKOFF_MIN;
    }
    let base = DRAIN_BACKOFF_MIN
        .saturating_mul(1u32 << attempts.clamp(0, 8))
        .min(DRAIN_BACKOFF_MAX);
    // A cheap, stable spread: the same op and attempt always wait the same.
    let spread = (seed.wrapping_mul(0x9E37_79B9).wrapping_add(attempts) as u64 % 21) as u32;
    base + base * spread / 100
}

/// Sleep on the drain's `wake` for up to `timeout`, unless a wake-up came
/// since a worker last took one, or the mount is `stopping`.
///
/// One wake-up wakes every worker, and the first to wake takes it. A worker
/// that came to sleep after that slept out its timeout, the stop's included,
/// and the stop gave up on it after 10 s (`docs/BUGS.md` B180). The stop sets
/// its flag before it takes the lock, so a worker that finds it unset under
/// the lock is asleep when the wake-up comes.
pub fn sleep_for_drain_work(
    wake: &(Mutex<bool>, parking_lot::Condvar),
    stopping: impl Fn() -> bool,
    timeout: Duration,
) {
    let (lock, cv) = wake;
    let mut woken = lock.lock();
    if !*woken && !stopping() {
        cv.wait_for(&mut woken, timeout);
    }
    *woken = false;
}

/// How long an idle drain worker sleeps: until the earliest queued op falls
/// due, at most the idle poll.
///
/// A worker that claims nothing — offline or paused — sleeps the full idle
/// poll whatever is due. Every op already queued is due "now" for it, so
/// sleeping until then was a zero wait, and all the workers spun on the queue
/// for as long as the outage lasted (`docs/BUGS.md` B200). A reconnect or a
/// resume wakes the drain, so nothing waits the full poll for it.
pub fn idle_wait(claiming: bool, earliest_due: Option<i64>, now: i64) -> Duration {
    match earliest_due {
        Some(ts) if claiming => {
            Duration::from_millis((ts - now).max(0) as u64).min(DRAIN_IDLE_POLL)
        }
        _ => DRAIN_IDLE_POLL,
    }
}
