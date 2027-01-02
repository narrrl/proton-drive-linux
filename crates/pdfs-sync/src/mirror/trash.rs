//! Carrying the deletions made here up to Drive.
//!
//! A folder deleted here goes to the trash as one item, with what is in it.
//! Its files used to be trashed first, each with a request of its own, which
//! left an empty folder and every file on its own in the trash: restoring the
//! folder brought nothing back (`docs/BUGS.md` B416).

use super::*;

/// How many nodes one request trashes. An answer that never comes leaves this
/// many deletions to be sent again.
const TRASH_BATCH: usize = 100;

/// How long to wait between reads of a node that Drive still answers for as it
/// was before the change just made to it.
pub(super) const READ_BACK_WAITS: [Duration; 4] = [
    Duration::from_millis(100),
    Duration::from_millis(200),
    Duration::from_millis(400),
    Duration::from_millis(800),
];

/// A path deleted here that is still on Drive.
pub(super) struct Deletion {
    pub(super) rel: String,
    pub(super) uid: NodeUid,
    /// The revision the pass knows of a file, or `None` for a folder.
    pub(super) file: Option<RemoteSeen>,
}

/// A node to trash, and how many deleted paths under it go with it.
pub(super) struct TrashTarget {
    rel: String,
    uid: NodeUid,
    below: usize,
    /// The files that go with it, itself included, as the pass knows them.
    files: Vec<(NodeUid, RemoteSeen)>,
}

/// The nodes to trash for `deletions`: each one whose folder is not trashed
/// with it. `stays` holds those that must stay on Drive, and the folders they
/// are in stay with them. A folder that stays does not cover what was deleted
/// in it.
pub(super) fn trash_targets(
    mut deletions: Vec<Deletion>,
    mut stays: HashSet<String>,
) -> Vec<TrashTarget> {
    let above: Vec<String> = stays
        .iter()
        .flat_map(|rel| ancestors(rel))
        .map(str::to_string)
        .collect();
    stays.extend(above);
    deletions.sort_by_key(|d| d.rel.matches('/').count());
    let mut targets: Vec<TrashTarget> = Vec::new();
    let mut at: HashMap<String, usize> = HashMap::new();
    for Deletion { rel, uid, file } in deletions {
        let file = file.map(|seen| (uid.clone(), seen));
        if let Some(over) = ancestors(&rel).find_map(|dir| at.get(dir)) {
            targets[*over].below += 1;
            targets[*over].files.extend(file);
        } else if !stays.contains(&rel) {
            at.insert(rel.clone(), targets.len());
            targets.push(TrashTarget {
                rel,
                uid,
                below: 0,
                files: file.into_iter().collect(),
            });
        }
    }
    targets
}

/// The folders `rel` is in, the nearest first, without the synced folder
/// itself.
fn ancestors(rel: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(Some(parent_rel(rel)), |dir| Some(parent_rel(dir)))
        .take_while(|dir| !dir.is_empty())
}

impl Syncer {
    /// Whether `rel`, gone when the pass scanned the disk, is back as the kind it
    /// was. The walk of
    /// Drive after the scan can take minutes. What was made or moved back
    /// meanwhile was not deleted: trashing it would take its history and links
    /// with it, only for the next pass to upload it as new.
    pub(super) fn is_back(&self, local_root: &Path, deletion: &Deletion) -> bool {
        let Deletion { rel, file, .. } = deletion;
        let back =
            std::fs::symlink_metadata(local_root.join(rel_to_path(rel))).is_ok_and(
                |meta| match file {
                    Some(_) => meta.is_file(),
                    None => meta.is_dir(),
                },
            );
        if back {
            info!(rel, "sync: back since the scan; not trashing it on Drive");
        }
        back
    }

    /// Which of `deletions` moved on since the pass walked Drive: a file with
    /// another revision, and a folder that holds something else.
    ///
    /// The plan comes from a walk that may be minutes old, or from an earlier
    /// one that waits for an event to say what changed since. Another device's
    /// work made meanwhile is nothing this computer has ever had, so Drive is
    /// asked first, as before an upload (`docs/BUGS.md` B389).
    pub(super) fn changed_since(
        &self,
        deletions: &[Deletion],
        outcome: &mut Outcome,
    ) -> HashSet<String> {
        let mut changed = HashSet::new();
        let files: Vec<&Deletion> = deletions.iter().filter(|d| d.file.is_some()).collect();
        for batch in files.chunks(TRASH_BATCH) {
            let uids: Vec<NodeUid> = batch.iter().map(|d| d.uid.clone()).collect();
            let step = Instant::now();
            let nodes = self.rt.block_on(self.drive.enumerate_nodes(&uids));
            self.trace_call(Call::ReadNodesFull, step.elapsed());
            let nodes: HashMap<NodeUid, Node> = match nodes {
                Ok(nodes) => nodes.into_iter().map(|n| (n.uid.clone(), n)).collect(),
                Err(e) => {
                    let first = &batch[0].rel;
                    warn!(first, files = batch.len(), error = %e, "sync: check before trashing failed");
                    outcome.failed(&format!("{first}: {e}"));
                    changed.extend(batch.iter().map(|d| d.rel.clone()));
                    continue;
                }
            };
            for Deletion { rel, uid, file } in batch {
                let moved_on = nodes.get(uid).is_some_and(|node| {
                    !node.trashed && file.as_ref().is_some_and(|f| !f.still_current(node))
                });
                if moved_on {
                    info!(
                        rel,
                        "sync: deleted here, but changed on Drive since; not trashing it"
                    );
                    outcome.deferred += 1;
                    changed.insert(rel.clone());
                }
            }
        }
        let going: HashSet<&NodeUid> = deletions.iter().map(|d| &d.uid).collect();
        for Deletion { rel, uid, .. } in deletions.iter().filter(|d| d.file.is_none()) {
            match self.holds_more_than(uid, &going) {
                Ok(false) => {}
                Ok(true) => {
                    info!(
                        rel,
                        "sync: deleted here, but holds something on Drive still; not trashing it"
                    );
                    outcome.deferred += 1;
                    changed.insert(rel.clone());
                }
                Err(e) => {
                    warn!(rel, error = %e, "sync: check before trashing a folder on Drive failed");
                    outcome.failed(&format!("{rel}: {e}"));
                    changed.insert(rel.clone());
                }
            }
        }
        changed
    }

    /// Whether the folder `uid` holds anything live on Drive besides `going`.
    fn holds_more_than(
        &self,
        uid: &NodeUid,
        going: &HashSet<&NodeUid>,
    ) -> Result<bool, proton_drive_rs::proton_sdk::error::ProtonError> {
        let step = Instant::now();
        let mut left = self
            .rt
            .block_on(self.drive.enumerate_folder_children_node_uids(uid))?;
        self.trace_call(Call::ListChildren, step.elapsed());
        left.retain(|child| !going.contains(child));
        if left.is_empty() {
            return Ok(false);
        }
        let step = Instant::now();
        let nodes = self.rt.block_on(self.drive.enumerate_nodes_light(&left))?;
        self.trace_call(Call::ReadNodes, step.elapsed());
        Ok(nodes.iter().any(|node| !node.trashed))
    }

    /// Trash `targets` on Drive and drop their baseline rows. Returns the paths
    /// that went. One that fails keeps its rows, so the next pass tries it
    /// again, and so do those a stop leaves unsent.
    pub(super) fn trash_on_drive(
        &self,
        folder_id: i64,
        targets: &[TrashTarget],
        parent_uid: impl Fn(&str) -> Option<NodeUid>,
        outcome: &mut Outcome,
    ) -> Vec<String> {
        let mut gone = Vec::new();
        for batch in targets.chunks(TRASH_BATCH) {
            if self.shutdown.is_stopping() || self.pass_abandoned(folder_id) {
                break;
            }
            let intents: Vec<Option<StoredIntent>> = batch
                .iter()
                .map(|target| self.issue_effect(folder_id, &target.rel, effect::TRASH))
                .collect();
            let uids: Vec<NodeUid> = batch.iter().map(|target| target.uid.clone()).collect();
            let step = Instant::now();
            let answer = self.rt.block_on(self.drive.trash_nodes(&uids));
            self.trace_call(Call::Trash, step.elapsed());
            let failed: HashMap<String, String> = match answer {
                Ok(outcomes) => outcomes
                    .into_iter()
                    .filter_map(|(uid, result)| Some((uid.to_string(), result.err()?.to_string())))
                    .collect(),
                Err(e) => {
                    let e = e.to_string();
                    uids.iter()
                        .map(|uid| (uid.to_string(), e.clone()))
                        .collect()
                }
            };
            let went: Vec<&TrashTarget> = batch
                .iter()
                .filter(|target| !failed.contains_key(&target.uid.to_string()))
                .collect();
            let back = self.restore_changed(&went);
            for (target, intent) in batch.iter().zip(&intents) {
                let error = failed.get(&target.uid.to_string()).map(String::as_str);
                self.settle_effect(intent.as_ref(), error);
                match error {
                    Some(e) => self.trash_failed(target, e, outcome),
                    // Its rows stay, so the next pass sees what changed.
                    None if back.contains(&target.uid) => {
                        if let Some(parent) = parent_uid(&target.rel) {
                            self.invalidate_children_of(&parent);
                        }
                        outcome.deferred += 1;
                    }
                    None => {
                        self.trashed(folder_id, target, parent_uid(&target.rel), outcome);
                        gone.push(target.rel.clone());
                    }
                }
            }
        }
        gone
    }

    /// Wait, for a moment at most, until Drive answers that `targets` are in the
    /// trash. An answer from before that does not show an edit from before it
    /// either.
    fn wait_until_trashed(&self, targets: &[&TrashTarget]) {
        let mut left: Vec<NodeUid> = targets
            .iter()
            .filter(|target| !target.files.is_empty())
            .map(|target| target.uid.clone())
            .collect();
        for wait in READ_BACK_WAITS {
            if left.is_empty() {
                return;
            }
            let step = Instant::now();
            let nodes = self.rt.block_on(self.drive.enumerate_nodes_light(&left));
            self.trace_call(Call::ReadNodes, step.elapsed());
            let Ok(nodes) = nodes else { return };
            left = nodes
                .into_iter()
                .filter(|node| !node.trashed)
                .map(|node| node.uid)
                .collect();
            if !left.is_empty() {
                std::thread::sleep(wait);
            }
        }
    }

    /// Take back out of the trash what another computer changed between the
    /// check before the request and the request: Drive trashes a file whatever
    /// revision it is at, and the other computer then deletes its own copy as
    /// one removed on Drive (B494). Returns the targets that are back.
    fn restore_changed(&self, trashed: &[&TrashTarget]) -> HashSet<NodeUid> {
        self.wait_until_trashed(trashed);
        let files: Vec<(&TrashTarget, &NodeUid, &RemoteSeen)> = trashed
            .iter()
            .flat_map(|target| target.files.iter().map(|(uid, seen)| (*target, uid, seen)))
            .collect();
        let mut changed: HashMap<NodeUid, &str> = HashMap::new();
        for batch in files.chunks(TRASH_BATCH) {
            let uids: Vec<NodeUid> = batch.iter().map(|(_, uid, _)| (*uid).clone()).collect();
            let step = Instant::now();
            let nodes = self.rt.block_on(self.drive.enumerate_nodes(&uids));
            self.trace_call(Call::ReadNodesFull, step.elapsed());
            let nodes: HashMap<NodeUid, Node> = match nodes {
                Ok(nodes) => nodes.into_iter().map(|n| (n.uid.clone(), n)).collect(),
                Err(e) => {
                    warn!(files = batch.len(), error = %e, "sync: check after trashing failed");
                    continue;
                }
            };
            for (target, uid, seen) in batch {
                if nodes
                    .get(*uid)
                    .is_some_and(|node| !seen.still_current(node))
                {
                    changed.insert(target.uid.clone(), &target.rel);
                }
            }
        }
        let mut back = HashSet::new();
        for (uid, rel) in changed {
            match self
                .rt
                .block_on(self.drive.restore_nodes(std::slice::from_ref(&uid)))
                .and_then(batch::into_unit)
            {
                Ok(()) => {
                    info!(rel, "sync: changed on Drive as it was trashed; restored it");
                    back.insert(uid);
                }
                Err(e) => {
                    warn!(rel, error = %e, "sync: changed on Drive as it was trashed, and cannot be restored");
                    self.log_activity(
                        ActivityKind::Trash,
                        base_name(rel),
                        format!("another computer's change went to the trash with it: {e}"),
                        false,
                    );
                }
            }
        }
        back
    }

    fn trash_failed(&self, target: &TrashTarget, error: &str, outcome: &mut Outcome) {
        let rel = &target.rel;
        warn!(rel, error, "sync: trash remote failed");
        self.log_activity(ActivityKind::Trash, base_name(rel), error, false);
        outcome.failed(&format!("{rel}: {error}"));
    }

    fn trashed(
        &self,
        folder_id: i64,
        target: &TrashTarget,
        parent: Option<NodeUid>,
        outcome: &mut Outcome,
    ) {
        if let Some(parent) = parent {
            self.invalidate_children_of(&parent);
        }
        let (_, detail) = match target.below {
            0 => (
                self.store.sync_entry_remove(folder_id, &target.rel),
                "removed on Drive".to_string(),
            ),
            below => (
                self.store
                    .sync_entries_remove_subtree(folder_id, &target.rel),
                format!("removed on Drive, with {below} item(s) in it"),
            ),
        };
        self.log_activity(ActivityKind::Trash, base_name(&target.rel), detail, true);
        outcome.deleted += 1 + target.below;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn targets(rels: &[&str], stays: &[&str]) -> Vec<(String, usize)> {
        let deletions = rels
            .iter()
            .map(|rel| Deletion {
                rel: rel.to_string(),
                uid: parse_uid(&format!("v~{}", rel.replace('/', "-"))).unwrap(),
                file: None,
            })
            .collect();
        trash_targets(deletions, stays.iter().map(|rel| rel.to_string()).collect())
            .into_iter()
            .map(|t| (t.rel, t.below))
            .collect()
    }

    #[test]
    fn a_deleted_folder_takes_what_was_in_it_along() {
        assert_eq!(
            targets(&["d/a", "d/e/b", "d/e", "d", "dd", "x/y"], &[]),
            [("d".into(), 3), ("dd".into(), 0), ("x/y".into(), 0)]
        );
    }

    /// What stays keeps the folders it is in, however deep it is.
    #[test]
    fn a_folder_that_stays_does_not_take_its_files_along() {
        assert_eq!(
            targets(&["d", "d/a", "d/e", "d/e/b", "d/f", "d/f/c"], &["d/f/c"]),
            [("d/a".into(), 0), ("d/e".into(), 1)]
        );
    }
}
