//! A full pass over a synced folder: walk both sides, plan every path, apply.
//!
//! [`Syncer::do_reconcile`] is the order of the stages. What the two walks
//! found is a [`Seen`], which nothing changes once both are done. What the pass
//! still has to do, and what it did, is a [`Work`].

use super::*;

/// What the walks of both sides and the baseline say, for one pass.
struct Seen<'a> {
    folder_id: i64,
    local_root: &'a Path,
    rules: &'a IgnoreRules,
    baseline: &'a HashMap<String, StoredSyncEntry>,
    local: &'a HashMap<String, LocalItem>,
    unscanned: &'a Unscanned,
    remote: &'a HashMap<String, RemoteItem>,
    gaps: &'a RemoteGaps,
}

impl Seen<'_> {
    /// The evidence of the pass. `remote_dirs` is not part of what was seen:
    /// it gains the folders the pass creates.
    fn evidence<'b>(
        &'b self,
        remote_dirs: &'b HashMap<String, NodeUid>,
    ) -> Evidence<'b, LocalItem, RemoteItem> {
        pass_evidence(
            self.rules,
            self.local,
            self.unscanned,
            self.remote,
            remote_dirs,
            self.gaps,
        )
    }
}

/// What a pass has queued and done so far.
struct Work {
    /// Every folder known on Drive, by rel path, to its uid: those the walk
    /// found and those this pass created.
    remote_dirs: HashMap<String, NodeUid>,
    /// Network work of the current depth, sent by `flush`.
    batch: Vec<Pending>,
    /// Folders to delete, collected here and removed deepest-first at the end
    /// so a parent is never removed before its children.
    delete_local_dirs: Vec<String>,
    delete_remote_dirs: Vec<(String, NodeUid)>,
    outcome: Outcome,
}

/// The walk of the folder's disk side.
struct LocalSide {
    items: HashMap<String, LocalItem>,
    unscanned: Unscanned,
    /// When the folder was last walked in full, by this pass or before.
    walked_at: Instant,
    /// Whether this pass walked all of it.
    in_full: bool,
}

impl Syncer {
    /// The diff-and-apply core. A single path failing to apply (a transient
    /// upload error, an unreadable file, a name collision) must not abort the
    /// whole pass and strand every other path — otherwise one bad file in a
    /// large folder leaves the sync permanently incomplete and blocks the
    /// on-demand switch. So per-path failures are logged and counted in
    /// [`Outcome::errors`], and the walk continues. Only a failure to establish
    /// the diff itself (the walks / baseline load) aborts with `Err`.
    pub(super) fn do_reconcile(
        &self,
        folder_id: i64,
        local_root: &Path,
        remote_root: &NodeUid,
        rules: &IgnoreRules,
    ) -> Result<Outcome, PassAbort> {
        // Intents sent before this moment that the pass does not send again
        // are settled at its end (`effect`).
        let pass_began = now_secs();
        // Loaded before the walks: the remote one uses it to tell which files are
        // unchanged and so can skip decrypting their claimed size, and its size is
        // the only estimate available of how much this pass has to check — the walks
        // discover the real figure only by finishing.
        let step = Instant::now();
        let baseline = self
            .store
            .sync_entries(folder_id)
            .map_err(|e| format!("load baseline: {e:?}"))?;
        self.trace_phase(Phase::Baseline, step.elapsed());
        // Both sides are walked, so each baseline path is checked about twice.
        self.progress_scan_total(folder_id, baseline.len() * 2);

        // What the watcher reported since the last pass (`local_dirty`).
        // Claimed before the walk: a change made while it runs is newer than
        // the claim, and stays marked for the next pass.
        let claim = self.local_dirty.claim(folder_id);
        // What the root state says this pass must walk in full (`root`).
        let owed = self.roots.owed(folder_id);
        let step = Instant::now();
        let LocalSide {
            items: local,
            unscanned,
            walked_at,
            in_full: walked_in_full,
        } = self.walk_disk(folder_id, local_root, rules, &claim, owed.local)?;
        self.trace_phase(Phase::LocalWalk, step.elapsed());
        self.trace_count(Count::LocalEntries, local.len());
        // See `push_pass`: the guard must not count excluded paths as lost.
        guard_local_wipe(&tracked_baseline(&baseline, rules, &unscanned), &local)?;
        self.check_local_dirty(
            folder_id,
            &claim,
            walked_in_full,
            &tracked_baseline(&baseline, rules, &unscanned),
            &local,
        );

        let mut remote: HashMap<String, RemoteItem> = HashMap::new();
        let mut remote_dirs: HashMap<String, NodeUid> = HashMap::new();
        let mut gaps = RemoteGaps::default();
        remote_dirs.insert(String::new(), remote_root.clone());
        let step = Instant::now();
        let walked = self.walk_remote(
            folder_id,
            remote_root,
            &mut RemoteWalk {
                out: &mut remote,
                dirs: &mut remote_dirs,
                gaps: &mut gaps,
            },
            &baseline,
            owed.remote.is_none(),
        );
        // Timed even when cut short: a walk that never ends is the case the
        // trace exists for.
        self.trace_phase(Phase::RemoteWalk, step.elapsed());
        let remote_in_full = walked?;
        guard_remote_wipe(&tracked_baseline(&baseline, rules, &unscanned), &remote)?;

        let mut order = classification_order(&local, &remote, &baseline, rules);
        // A path the scan could not read is no more a local deletion than an
        // ignored one, and a remote path under it has nowhere to be written.
        // The same holds for a path the remote walk could not read: missing
        // from it, it would read as deleted on Drive (B212).
        // Only a path both walks know about is classified (`evidence`).
        order.retain(|rel| {
            pass_evidence(rules, &local, &unscanned, &remote, &remote_dirs, &gaps).classifiable(rel)
        });

        // The deletions this pass plans, added to those the folder made
        // lately: a tree lost a little at a time passes the guards above one
        // pass at a time.
        let window = self.claim_deletions(
            folder_id,
            tracked_baseline(&baseline, rules, &unscanned).len(),
            planned_deletions(&order, &local, &remote, &baseline),
        )?;

        let mut unscanned_report = unscanned.report();
        unscanned_report.extend(gaps.report());
        let outcome = Outcome {
            unscanned: unscanned_report,
            walked_in_full: (walked_in_full, remote_in_full),
            ..Default::default()
        };
        let seen = Seen {
            folder_id,
            local_root,
            rules,
            baseline: &baseline,
            local: &local,
            unscanned: &unscanned,
            remote: &remote,
            gaps: &gaps,
        };
        let mut work = Work {
            remote_dirs,
            batch: Vec::new(),
            delete_local_dirs: Vec::new(),
            delete_remote_dirs: Vec::new(),
            outcome,
        };
        self.apply_in_order(&seen, &mut work, &order)?;
        let cleanup = Instant::now();
        self.delete_local_dirs(&seen, &mut work)?;
        self.trash_remote_dirs(&seen, &mut work);
        let outcome = work.outcome;
        self.trace_phase(Phase::Cleanup, cleanup.elapsed());
        self.settle_deletions(folder_id, window, outcome.deleted);
        // Every path was looked at and planned: what an earlier pass left
        // unsettled and this one did not send again is no longer owed.
        if outcome.unscanned.is_empty() && outcome.deferred == 0 {
            self.supersede_intents(folder_id, pass_began);
        }
        // A change the pass could not apply stays dirty for the next one.
        self.local_dirty.looked(
            folder_id,
            &claim,
            outcome.errors == 0 && outcome.deferred == 0,
        );
        // The walk is kept for the next pass only when the pass changed
        // nothing on disk itself and could read everything. A change of its
        // own is marked only once the watcher reports it, which may come
        // after the next pass claims, and a path left out has to be looked
        // at again anyway.
        if outcome.local_changes == 0
            && outcome.errors == 0
            && outcome.deferred == 0
            && unscanned.is_empty()
        {
            self.local_dirty.keep_walk(
                folder_id,
                LocalWalk {
                    items: local,
                    rules: rules.source(),
                    walked_at,
                },
            );
        }

        Ok(outcome)
    }

    /// The disk side of the pass: the last pass's walk brought up to date with
    /// what the watcher reported (`claim`), or a walk of the whole folder.
    /// `doubt` is why the root state asks for the latter, when it does.
    fn walk_disk(
        &self,
        folder_id: i64,
        local_root: &Path,
        rules: &IgnoreRules,
        claim: &Claim,
        doubt: Option<Doubt>,
    ) -> Result<LocalSide, PassAbort> {
        let mut local: HashMap<String, LocalItem> = HashMap::new();
        let mut unscanned = Unscanned::default();
        // The last pass's walk, when the claim can bring it up to date: the
        // watch was live since that pass claimed, the ignore rules are the
        // same, the folder was walked in full lately, and the root state owes
        // the disk nothing.
        let kept = self.local_dirty.take_walk(folder_id).filter(|kept| {
            claim.trusted
                && kept.rules == rules.source()
                && kept.walked_at.elapsed() < LOCAL_AUDIT_INTERVAL
        });
        let kept = match (kept, doubt) {
            (Some(_), Some(doubt)) => {
                info!(
                    id = folder_id,
                    ?doubt,
                    "sync: the root state asks for a walk of the whole disk"
                );
                None
            }
            (kept, _) => kept,
        };
        let began = Instant::now();
        let writing = open_for_write_set(local_root);
        let (walked_at, walked_in_full) = match kept {
            Some(kept) => {
                local = kept.items;
                self.trace_count(Count::LocalReused, local.len());
                // What is taken from the kept walk counts as scanned at once.
                self.progress_scanned_many(folder_id, local.len());
                rewalk_local_tree(
                    local_root,
                    rules,
                    &writing,
                    claim,
                    &mut local,
                    &mut unscanned,
                    &mut |rel| self.progress_scanned(folder_id, base_name(rel)),
                )?;
                (kept.walked_at, false)
            }
            None => {
                self.walk_local(
                    folder_id,
                    local_root,
                    rules,
                    &writing,
                    &mut local,
                    &mut unscanned,
                )?;
                (began, true)
            }
        };
        Ok(LocalSide {
            items: local,
            unscanned,
            walked_at,
            in_full: walked_in_full,
        })
    }

    /// Plan and apply every path of `order`, parents before what is in them.
    ///
    /// Single depth-ascending pass. Network work (folder creation, file
    /// upload/download) is queued into `batch` and flushed concurrently at
    /// each depth boundary — so a parent folder is created before the deeper
    /// paths inside it are classified (their parent uid is then in
    /// `remote_dirs`), while everything within a depth runs in parallel.
    /// Interleaving by depth also means files start uploading as soon as
    /// their folder exists, instead of after every folder in the tree.
    /// Cheap, dependency-free work (local mkdir, baseline rows, entry
    /// removals, deletions) is done inline; a per-item failure is logged and
    /// counted, never fatal.
    fn apply_in_order(
        &self,
        seen: &Seen<'_>,
        work: &mut Work,
        order: &[String],
    ) -> Result<(), PassAbort> {
        let mut batch_depth = 0usize;
        // The plan stage is the loop's time without the batches it flushes,
        // which `flush_batch` times as the apply stage.
        let planning = Instant::now();
        let mut applying = Duration::ZERO;

        for rel in order {
            let depth = rel.matches('/').count();
            if depth > batch_depth {
                let step = Instant::now();
                let flushed = self.flush(seen, work);
                applying += step.elapsed();
                if flushed.is_err() {
                    self.trace_phase(Phase::Plan, planning.elapsed().saturating_sub(applying));
                }
                flushed?;
                batch_depth = depth;
                // A depth boundary is the pass's natural checkpoint — everything
                // queued has been applied, so stopping here leaves nothing half done.
                if self.ondemand_queued(seen.folder_id) {
                    self.trace_phase(Phase::Plan, planning.elapsed().saturating_sub(applying));
                    return Err(PassAbort::Interrupted);
                }
            }

            let l = seen.local.get(rel);
            let r = seen.remote.get(rel);
            let is_dir = l.map(|x| x.is_dir).or(r.map(|x| x.is_dir)).unwrap_or(false);
            if is_dir {
                self.plan_folder(seen, work, rel);
            } else {
                self.plan_or_apply_file(seen, work, rel);
            }
        }
        self.trace_phase(Phase::Plan, planning.elapsed().saturating_sub(applying));
        // Flush the deepest level's batch.
        self.flush(seen, work)
    }

    /// Send the queued work of one depth.
    fn flush(&self, seen: &Seen<'_>, work: &mut Work) -> Result<(), PassAbort> {
        self.flush_batch(
            seen.folder_id,
            seen.local_root,
            &mut work.remote_dirs,
            std::mem::take(&mut work.batch),
            &mut work.outcome,
        )
    }

    /// One folder: made here at once, or queued to be made on Drive, or noted
    /// for deletion at the end of the pass.
    fn plan_folder(&self, seen: &Seen<'_>, work: &mut Work, rel: &String) {
        let l = seen.local.get(rel);
        let r = seen.remote.get(rel);
        let in_base = seen.baseline.contains_key(rel);
        match (l.is_some(), r.is_some()) {
            // Written only when it changed: every baseline write
            // marks the folder it is in to be listed on Drive again.
            (true, true)
                if seen.baseline.get(rel) == Some(&dir_row(rel, &seen.remote[rel].uid)) => {}
            (true, true) => {
                if let Err(e) = self.baseline_dir(seen.folder_id, rel, &seen.remote[rel].uid) {
                    warn!(rel, error = %e, "sync: folder step failed; continuing");
                    work.outcome.failed(&format!("{rel}: {e}"));
                }
            }
            (true, false) if !in_base => {
                // New local folder → create remotely (batched).
                match work.remote_dirs.get(parent_rel(rel)) {
                    Some(parent) => work.batch.push(Pending::CreateDir {
                        rel: rel.clone(),
                        parent: parent.clone(),
                    }),
                    None => {
                        warn!(rel, "sync: no remote parent for folder; continuing");
                        work.outcome
                            .failed(&format!("{rel}: no remote parent for folder"));
                    }
                }
            }
            (true, false) => {
                // In baseline, gone remotely → the remote side deleted it.
                if self.refuses_deletion(
                    &seen.evidence(&work.remote_dirs),
                    rel,
                    Side::Local,
                    &mut work.outcome,
                ) {
                    return;
                }
                work.delete_local_dirs.push(rel.clone());
            }
            (false, true) if !in_base => {
                // New remote folder → create locally (cheap, inline).
                work.outcome.local_changes += 1;
                if let Err(e) = std::fs::create_dir_all(seen.local_root.join(rel_to_path(rel)))
                    .map_err(|e| format!("mkdir {rel}: {e}"))
                    .and_then(|()| self.baseline_dir(seen.folder_id, rel, &seen.remote[rel].uid))
                {
                    warn!(rel, error = %e, "sync: folder step failed; continuing");
                    work.outcome.failed(&format!("{rel}: {e}"));
                }
            }
            (false, true) => {
                // In baseline, gone locally → the local side deleted it.
                if self.refuses_deletion(
                    &seen.evidence(&work.remote_dirs),
                    rel,
                    Side::Remote,
                    &mut work.outcome,
                ) {
                    return;
                }
                work.delete_remote_dirs
                    .push((rel.clone(), seen.remote[rel].uid.clone()));
            }
            (false, false) => {
                let _ = self.store.sync_entry_remove(seen.folder_id, rel);
            }
        }
    }

    /// One file: queued to be sent or fetched, or its deletion applied at once.
    fn plan_or_apply_file(&self, seen: &Seen<'_>, work: &mut Work, rel: &String) {
        let l = seen.local.get(rel);
        let r = seen.remote.get(rel);
        match plan_file(l, r, seen.baseline.get(rel)) {
            // The size was read for real for a row without a revision id
            // (B254), and still matches: give the row the id, so later
            // walks trust the recorded size again.
            FilePlan::Unchanged => {
                if let (Some(base), Some(revision)) =
                    (seen.baseline.get(rel), r.and_then(|r| r.revision.as_ref()))
                    && base.remote_revision_id.is_none()
                {
                    let row = StoredSyncEntry {
                        remote_revision_id: Some(revision.clone()),
                        ..base.clone()
                    };
                    if let Err(e) = self.store.sync_entry_upsert(seen.folder_id, &row) {
                        debug!(rel, error = ?e, "sync: cannot record the revision id");
                    }
                }
            }
            FilePlan::AdoptBaseline => {
                // First sync of a file the same size on both sides: the apply
                // step hashes the local copy and records the baseline only if
                // it matches Drive's digest (B248).
                let local = l.expect("adopt baseline requires a local file");
                let remote = r.expect("adopt baseline requires a remote file");
                let sha1 = remote
                    .sha1
                    .clone()
                    .expect("adopt baseline requires a remote digest");
                work.batch.push(Pending::Adopt {
                    rel: rel.clone(),
                    uid: remote.uid.clone(),
                    seen: RemoteSeen::from(remote),
                    sha1,
                    local: LocalSig::from(local),
                });
            }
            FilePlan::Deferred => {
                debug!(
                    rel,
                    "sync: file open for write by another process; deferring upload"
                );
                work.outcome.deferred += 1;
            }
            FilePlan::UploadRevision => {
                let remote = r.expect("upload revision requires a remote file");
                // A document takes no revision of file bytes: Drive refuses
                // it on every pass. Keep the edit as a conflict copy and
                // put the document's link back (#305).
                if remote.document {
                    info!(
                        rel,
                        "sync: a Proton Docs document was edited here; keeping the edit as a conflict copy"
                    );
                    work.batch.push(Pending::Conflict {
                        rel: rel.clone(),
                        uid: remote.uid.clone(),
                        seen: RemoteSeen::from(remote),
                    });
                    return;
                }
                work.batch.push(Pending::UploadRevision {
                    rel: rel.clone(),
                    uid: remote.uid.clone(),
                    seen: RemoteSeen::from(remote),
                });
            }
            FilePlan::Download => {
                let remote = r.expect("download requires a remote file");
                work.batch.push(Pending::Download {
                    rel: rel.clone(),
                    uid: remote.uid.clone(),
                    seen: RemoteSeen::from(remote),
                    // What the walk saw here, so the apply step can tell a
                    // stale plan from a live one before it overwrites.
                    local: l.map(LocalSig::from),
                });
            }
            FilePlan::Conflict => {
                let remote = r.expect("conflict requires a remote file");
                if !remote.document
                    && self.landed_unanswered(seen.folder_id, rel, remote.sha1.as_deref())
                {
                    info!(
                        rel,
                        "sync: the file on Drive is an upload of ours that went unanswered; sending the newer local bytes as a revision of it"
                    );
                    work.batch.push(Pending::UploadRevision {
                        rel: rel.clone(),
                        uid: remote.uid.clone(),
                        seen: RemoteSeen::from(remote),
                    });
                    return;
                }
                work.batch.push(Pending::Conflict {
                    rel: rel.clone(),
                    uid: remote.uid.clone(),
                    seen: RemoteSeen::from(remote),
                });
            }
            FilePlan::UploadNew => match work.remote_dirs.get(parent_rel(rel)) {
                Some(parent) => work.batch.push(Pending::UploadNew {
                    rel: rel.clone(),
                    parent: parent.clone(),
                }),
                None => {
                    warn!(rel, "sync: no remote parent for file; continuing");
                    work.outcome
                        .failed(&format!("{rel}: no remote parent for file"));
                }
            },
            FilePlan::DeleteLocal => self.delete_local_file(seen, work, rel, l),
            FilePlan::DeleteRemote => {
                let remote = r.expect("remote deletion requires a remote file");
                self.trash_remote_file(seen, work, rel, &remote.uid);
            }
            FilePlan::ForgetBaseline => {
                let _ = self.store.sync_entry_remove(seen.folder_id, rel);
            }
        }
    }

    /// A file Drive deleted: delete it here too.
    fn delete_local_file(
        &self,
        seen: &Seen<'_>,
        work: &mut Work,
        rel: &str,
        l: Option<&LocalItem>,
    ) {
        if self.refuses_deletion(
            &seen.evidence(&work.remote_dirs),
            rel,
            Side::Local,
            &mut work.outcome,
        ) {
            return;
        }
        let path = seen.local_root.join(rel_to_path(rel));
        // The plan comes from a scan taken before the remote walk,
        // which can take minutes. An edit saved since then is not
        // something Drive deleted: keep it, and the next pass
        // uploads it as a new file (B213).
        if l.is_some_and(|planned| changed_since_scan(&path, planned)) {
            info!(rel, "sync: changed since the scan; not deleting it");
            work.outcome.deferred += 1;
            return;
        }
        work.outcome.local_changes += 1;
        let intent = self.issue_effect(seen.folder_id, rel, effect::DELETE_LOCAL);
        let removed = removed_locally(std::fs::remove_file(&path));
        let error = removed.as_ref().err().map(ToString::to_string);
        self.settle_effect(intent.as_ref(), error.as_deref());
        if let Err(e) = removed {
            warn!(rel, error = %e, "sync: remove local file failed");
            self.log_activity(ActivityKind::Trash, base_name(rel), e.to_string(), false);
            work.outcome.failed(&format!("{rel}: {e}"));
            return;
        }
        let _ = self.store.sync_entry_remove(seen.folder_id, rel);
        self.log_activity(ActivityKind::Trash, base_name(rel), "removed locally", true);
        work.outcome.deleted += 1;
    }

    /// A file deleted here: trash it on Drive.
    fn trash_remote_file(&self, seen: &Seen<'_>, work: &mut Work, rel: &str, uid: &NodeUid) {
        if self.refuses_deletion(
            &seen.evidence(&work.remote_dirs),
            rel,
            Side::Remote,
            &mut work.outcome,
        ) {
            return;
        }
        let intent = self.issue_effect(seen.folder_id, rel, effect::TRASH);
        let step = Instant::now();
        let trashed = self
            .rt
            .block_on(self.drive.trash_nodes(std::slice::from_ref(uid)))
            .and_then(batch::into_unit);
        self.trace_call(Call::Trash, step.elapsed());
        let error = trashed.as_ref().err().map(ToString::to_string);
        self.settle_effect(intent.as_ref(), error.as_deref());
        if let Err(e) = trashed {
            warn!(rel, error = %e, "sync: trash remote failed");
            self.log_activity(ActivityKind::Trash, base_name(rel), e.to_string(), false);
            work.outcome.failed(&format!("{rel}: {e}"));
            return;
        }
        if let Some(parent) = parent_uid_of(rel, &work.remote_dirs, seen.baseline) {
            self.invalidate_children_of(&parent);
        }
        let _ = self.store.sync_entry_remove(seen.folder_id, rel);
        self.log_activity(
            ActivityKind::Trash,
            base_name(rel),
            "removed on Drive",
            true,
        );
        work.outcome.deleted += 1;
    }

    /// Deferred folder deletions, deepest first. A folder that holds what
    /// Drive never had stays, and its baseline row goes, so the next pass
    /// creates it on Drive again and uploads what it holds (B211).
    fn delete_local_dirs(&self, seen: &Seen<'_>, work: &mut Work) -> Result<(), PassAbort> {
        let dirs = std::mem::take(&mut work.delete_local_dirs);
        if dirs.is_empty() {
            return Ok(());
        }
        let mut current = self
            .store
            .sync_entries(seen.folder_id)
            .map_err(|e| format!("reload baseline: {e:?}"))?;
        let intents: HashMap<String, StoredIntent> = dirs
            .iter()
            .filter_map(|rel| {
                let intent = self.issue_effect(seen.folder_id, rel, effect::DELETE_LOCAL)?;
                Some((rel.clone(), intent))
            })
            .collect();
        for removal in remove_local_dirs(seen.local_root, dirs, &mut current) {
            work.outcome.local_changes += 1;
            // Kept is settled too: nothing is left to do about it.
            let (rel, error) = match &removal {
                DirRemoval::Removed(rel) | DirRemoval::Kept(rel, _) => (rel, None),
                DirRemoval::Failed(rel, e) => (rel, Some(e.to_string())),
            };
            self.settle_effect(intents.get(rel), error.as_deref());
            match removal {
                DirRemoval::Removed(rel) => {
                    let _ = self.store.sync_entry_remove(seen.folder_id, &rel);
                    self.log_activity(
                        ActivityKind::Trash,
                        base_name(&rel),
                        "removed locally",
                        true,
                    );
                    work.outcome.deleted += 1;
                }
                DirRemoval::Kept(rel, reason) => {
                    warn!(
                        rel,
                        reason, "sync: deleted on Drive, but holds unsynced data; keeping it"
                    );
                    let _ = self.store.sync_entry_remove(seen.folder_id, &rel);
                    self.log_activity(
                        ActivityKind::Trash,
                        base_name(&rel),
                        format!("deleted on Proton Drive, but kept here: {reason}"),
                        false,
                    );
                }
                DirRemoval::Failed(rel, e) => {
                    warn!(rel, error = %e, "sync: remove local folder failed");
                    self.log_activity(ActivityKind::Trash, base_name(&rel), e.to_string(), false);
                    work.outcome.failed(&format!("{rel}: {e}"));
                }
            }
        }
        Ok(())
    }

    /// Trash the folders deleted here, deepest first.
    fn trash_remote_dirs(&self, seen: &Seen<'_>, work: &mut Work) {
        let mut dirs = std::mem::take(&mut work.delete_remote_dirs);
        dirs.sort_by_key(|(p, _)| std::cmp::Reverse(p.matches('/').count()));
        for (rel, uid) in dirs {
            // Deleted here, but another device has put something new in it on
            // Drive. This pass downloaded that, so the folder is back here
            // with it; trashing the folder now would take it away again (B214).
            if let Some(reason) = remote_subtree_changed(&rel, seen.remote, seen.baseline) {
                warn!(
                    rel,
                    reason, "sync: deleted here, but changed on Drive; not trashing it"
                );
                self.log_activity(
                    ActivityKind::Trash,
                    base_name(&rel),
                    format!("deleted here, but kept on Proton Drive: {reason}"),
                    false,
                );
                continue;
            }
            let intent = self.issue_effect(seen.folder_id, &rel, effect::TRASH);
            let step = Instant::now();
            let trashed = self
                .rt
                .block_on(self.drive.trash_nodes(&[uid]))
                .and_then(batch::into_unit);
            self.trace_call(Call::Trash, step.elapsed());
            let error = trashed.as_ref().err().map(ToString::to_string);
            self.settle_effect(intent.as_ref(), error.as_deref());
            if let Err(e) = trashed {
                warn!(rel, error = %e, "sync: trash remote folder failed");
                self.log_activity(ActivityKind::Trash, base_name(&rel), e.to_string(), false);
                work.outcome.failed(&format!("{rel}: {e}"));
                continue;
            }
            if let Some(parent) = parent_uid_of(&rel, &work.remote_dirs, seen.baseline) {
                self.invalidate_children_of(&parent);
            }
            let _ = self.store.sync_entry_remove(seen.folder_id, &rel);
            self.log_activity(
                ActivityKind::Trash,
                base_name(&rel),
                "removed on Drive",
                true,
            );
            work.outcome.deleted += 1;
        }
    }
}
