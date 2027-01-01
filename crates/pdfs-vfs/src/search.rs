//! Search over the database: the nodes of the Drive and the files of the home
//! index.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use pdfs_core::control::{LocalHit, SearchFilters, SearchHit, SearchSource};
use pdfs_core::search::relevance_score;
use pdfs_core::{CoreError, CoreResult};
use pdfs_drive::node_size;
use pdfs_store::cache::ContentCache;
use pdfs_store::db::Db;
use proton_drive_rs::Node;

/// Whether a folder above `node` is among the `pinned` uids. They are expanded
/// through pinned folders, so the folder it is in says it for all of them.
fn in_pinned_folder(pinned: &HashSet<String>, node: &Node) -> bool {
    node.parent_uid
        .as_ref()
        .is_some_and(|parent| pinned.contains(&parent.to_string()))
}

/// Search over the database's node and home indexes. Holds the database, the
/// content cache (to say whether a hit is on this computer), which on-demand
/// folders are mounted (to say through which a hit can be opened) and the home
/// indexer's busy flag.
pub struct Search {
    db: Arc<Db>,
    cache: Arc<ContentCache>,
    mounted: Arc<dyn Fn(i64) -> bool + Send + Sync>,
    indexing: Arc<AtomicBool>,
}

impl Search {
    /// `mounted` says whether the on-demand folder with this id is mounted
    /// now, `indexing` whether the home indexer is walking.
    pub fn new(
        db: Arc<Db>,
        cache: Arc<ContentCache>,
        mounted: Arc<dyn Fn(i64) -> bool + Send + Sync>,
        indexing: Arc<AtomicBool>,
    ) -> Self {
        Self {
            db,
            cache,
            mounted,
            indexing,
        }
    }

    /// Whether the home indexer is walking right now.
    pub fn indexing(&self) -> bool {
        self.indexing.load(Ordering::Relaxed)
    }

    /// The pinned uids, expanded through pinned folders, as one query.
    fn pinned_set(&self) -> HashSet<String> {
        self.db
            .pinned_uids()
            .unwrap_or_default()
            .into_iter()
            .collect()
    }

    /// The local locations a search result can be opened through, resolved once
    /// per search rather than once per hit.
    ///
    /// An on-demand folder only answers while its mount is live — without the
    /// mount its `local_path` is an ordinary empty directory. A mirror folder
    /// needs no mount: its files are real local copies the sync loop pushes
    /// back, so it is a valid open target whenever it is configured.
    ///
    /// This used to be a per-hit call that re-read the sync-folder list and ran
    /// an ancestor walk per folder, against a candidate pool of up to a
    /// thousand: the whole cost of a keystroke was in here.
    pub fn roots(&self) -> SearchRoots {
        let folders = self.db.sync_folder_list().unwrap_or_default();
        SearchRoots {
            roots: folders
                .into_iter()
                .filter(|folder| match folder.mode.as_str() {
                    "ondemand" => (self.mounted)(folder.id),
                    "mirror" => true,
                    _ => false,
                })
                .filter_map(|folder| {
                    let root = self.db.node_path(&folder.remote_uid).ok().flatten()?;
                    Some((root, PathBuf::from(folder.local_path)))
                })
                .collect(),
        }
    }

    pub fn search(
        &self,
        query: &str,
        limit: usize,
        scope: Option<&str>,
    ) -> CoreResult<Vec<SearchHit>> {
        let hits = self
            .db
            .search_in(query, limit, scope)
            .map_err(|e| CoreError::from_api(&e, "search"))?;
        let roots = self.roots();
        let pinned = self.pinned_set();
        Ok(hits
            .into_iter()
            .map(|h| SearchHit {
                name: h.node.name.clone(),
                is_dir: h.node.is_folder(),
                size: node_size(&h.node),
                modified: h.node.modification_time,
                pinned: pinned.contains(&h.node.uid.to_string()),
                pinned_by_folder: in_pinned_folder(&pinned, &h.node),
                cached: !h.node.is_folder()
                    && self.cache.is_cached(
                        &h.node.uid,
                        h.node.modification_time,
                        node_size(&h.node),
                    ),
                uid: h.node.uid.to_string(),
                mounted_path: roots.resolve(&h.path),
                path: h.path,
                score: 0,
            })
            .collect())
    }

    /// Search the index of files on this machine (outside Drive), built by the
    /// background scanner in the home indexer. Pure local lookup, never hits
    /// the network — and never touches the FUSE mount, which the scanner excludes.
    pub fn search_local(&self, query: &str, limit: usize) -> CoreResult<Vec<LocalHit>> {
        let hits = self
            .db
            .search_local(query, limit)
            .map_err(|e| CoreError::from_api(&e, "local search"))?;
        Ok(hits
            .into_iter()
            .map(|h| LocalHit {
                name: h.name,
                path: h.path,
                is_dir: h.is_dir,
                size: h.size.max(0) as u64,
                modified: h.mtime,
                score: 0,
            })
            .collect())
    }

    /// Search both prompt sources with identical query and per-source limits.
    /// Keeping the composition in the daemon core gives every control surface
    /// the same semantics while preserving the legacy source-specific methods.
    pub fn search_v2(
        &self,
        query: &str,
        limit: usize,
        filters: &SearchFilters,
    ) -> CoreResult<(Vec<SearchHit>, Vec<LocalHit>)> {
        if query.trim().is_empty() || limit == 0 {
            return Ok((Vec::new(), Vec::new()));
        }
        // Candidate generation is intentionally broader than the final result
        // cap: filtering and fuzzy rejection happen below, so limiting at the
        // SQLite boundary to `limit` would recreate the old empty-filter bug.
        let candidate_limit = limit.saturating_mul(10).clamp(100, 1_000);
        let mut drive_hits = if filters.sources.contains(&SearchSource::Drive) {
            let roots = self.roots();
            let pinned = self.pinned_set();
            self.db
                .search_candidates(query, candidate_limit)
                .map_err(|e| CoreError::from_api(&e, "search candidates"))?
                .into_iter()
                .filter(|hit| filters.kind.accepts(&hit.node.name, hit.node.is_folder()))
                .filter_map(|hit| {
                    let parent = Path::new(&hit.path)
                        .parent()
                        .map_or_else(String::new, |path| path.display().to_string());
                    let uid = hit.node.uid.to_string();
                    let is_pinned = pinned.contains(&uid);
                    let score = relevance_score(query, &hit.node.name, &parent)?
                        + if is_pinned { 250 } else { 0 };
                    Some(SearchHit {
                        name: hit.node.name.clone(),
                        is_dir: hit.node.is_folder(),
                        size: node_size(&hit.node),
                        modified: hit.node.modification_time,
                        pinned: is_pinned,
                        pinned_by_folder: in_pinned_folder(&pinned, &hit.node),
                        cached: !hit.node.is_folder()
                            && self.cache.is_cached(
                                &hit.node.uid,
                                hit.node.modification_time,
                                node_size(&hit.node),
                            ),
                        uid,
                        mounted_path: roots.resolve(&hit.path),
                        path: hit.path,
                        score,
                    })
                })
                .collect()
        } else {
            Vec::new()
        };
        let mut local_hits = if filters.sources.contains(&SearchSource::Local) {
            self.db
                .search_local_candidates(query, candidate_limit)
                .map_err(|e| CoreError::from_api(&e, "local search candidates"))?
                .into_iter()
                .filter(|hit| filters.kind.accepts(&hit.name, hit.is_dir))
                .filter_map(|hit| {
                    let parent = Path::new(&hit.path)
                        .parent()
                        .map_or_else(String::new, |path| path.display().to_string());
                    Some(LocalHit {
                        score: relevance_score(query, &hit.name, &parent)?,
                        name: hit.name,
                        path: hit.path,
                        is_dir: hit.is_dir,
                        size: hit.size.max(0) as u64,
                        modified: hit.mtime,
                    })
                })
                .collect()
        } else {
            Vec::new()
        };
        drive_hits.sort_by(|a, b| {
            b.score
                .cmp(&a.score)
                .then_with(|| a.name.cmp(&b.name))
                .then_with(|| a.path.cmp(&b.path))
        });
        local_hits.sort_by(|a, b| {
            b.score
                .cmp(&a.score)
                .then_with(|| a.name.cmp(&b.name))
                .then_with(|| a.path.cmp(&b.path))
        });
        drive_hits.truncate(limit);
        local_hits.truncate(limit);
        Ok((drive_hits, local_hits))
    }
}

/// The sync folders a search hit can be opened through, as
/// (Drive-relative root path, local directory) pairs.
///
/// Built once per search by [`Search::roots`]; resolving a hit against it
/// is string arithmetic over the paths the index already carries, with no
/// further queries.
pub struct SearchRoots {
    roots: Vec<(String, PathBuf)>,
}

impl SearchRoots {
    /// The absolute local path for a hit at Drive-relative `path`, through the
    /// most specific root covering it. A node can sit below several configured
    /// roots, so the one leaving the shortest descendant path wins.
    pub fn resolve(&self, path: &str) -> Option<String> {
        self.roots
            .iter()
            .filter_map(|(root, local)| {
                let relative = relative_to(root, path)?;
                // Name by name, so Windows gets its own separator throughout.
                let mut target = local.clone();
                target.extend(relative.split('/').filter(|name| !name.is_empty()));
                Some((relative.split('/').count(), target))
            })
            .min_by_key(|(depth, _)| *depth)
            .map(|(_, path)| path.to_string_lossy().into_owned())
    }
}

/// `path` expressed relative to `root`, or `None` if it is not below it. The
/// root itself resolves to the empty path; an empty root is the mount itself
/// and covers everything.
fn relative_to<'a>(root: &str, path: &'a str) -> Option<&'a str> {
    if root.is_empty() {
        return Some(path);
    }
    if path == root {
        return Some("");
    }
    path.strip_prefix(root)?.strip_prefix('/')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roots(pairs: &[(&str, &str)]) -> SearchRoots {
        SearchRoots {
            roots: pairs
                .iter()
                .map(|(root, local)| ((*root).to_string(), PathBuf::from(local)))
                .collect(),
        }
    }

    /// The path of `names` below `local`, with this system's separator.
    fn local(local: &str, names: &[&str]) -> Option<String> {
        let mut path = PathBuf::from(local);
        path.extend(names);
        Some(path.to_string_lossy().into_owned())
    }

    #[test]
    fn a_hit_below_a_root_resolves_through_it() {
        let roots = roots(&[("Videos/Anime", "/home/u/anime")]);
        assert_eq!(
            roots.resolve("Videos/Anime/s01/e01.mkv"),
            local("/home/u/anime", &["s01", "e01.mkv"])
        );
    }

    #[test]
    fn a_hit_outside_every_root_resolves_nowhere() {
        let roots = roots(&[("Videos/Anime", "/home/u/anime")]);
        assert_eq!(roots.resolve("Documents/tax.pdf"), None);
    }

    #[test]
    fn a_sibling_sharing_a_name_prefix_is_not_below_the_root() {
        // `Videos/Anime2` starts with `Videos/Anime` as a string and is a
        // different folder; only a `/` boundary makes it a descendant.
        let roots = roots(&[("Videos/Anime", "/home/u/anime")]);
        assert_eq!(roots.resolve("Videos/Anime2/e01.mkv"), None);
    }

    #[test]
    fn the_most_specific_root_wins() {
        let roots = roots(&[
            ("Videos", "/home/u/videos"),
            ("Videos/Anime", "/home/u/anime"),
        ]);
        assert_eq!(
            roots.resolve("Videos/Anime/e01.mkv"),
            local("/home/u/anime", &["e01.mkv"]),
            "the root leaving the shortest descendant path is the one the user \
             configured for this content"
        );
    }

    #[test]
    fn a_root_covering_the_whole_drive_resolves_everything() {
        let roots = roots(&[("", "/home/u/drive")]);
        assert_eq!(
            roots.resolve("Documents/tax.pdf"),
            local("/home/u/drive", &["Documents", "tax.pdf"])
        );
    }

    #[test]
    fn the_root_folder_itself_resolves_to_its_local_directory() {
        let roots = roots(&[("Videos/Anime", "/home/u/anime")]);
        assert_eq!(roots.resolve("Videos/Anime"), local("/home/u/anime", &[]));
    }
}
