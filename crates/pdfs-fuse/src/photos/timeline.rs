//! The photos timeline and what is built on it: favorites, duplicates and
//! similar shots, places, on this day, groups, and trashing photos.

use super::*;

impl Photos {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn photos_timeline(
        &self,
        offset: usize,
        limit: usize,
        kind: Option<PhotoKind>,
        range: Option<(i64, i64)>,
        favorites: bool,
        not_in_album: bool,
        excluded: &str,
    ) -> CoreResult<Option<Vec<PhotoItem>>> {
        let count = self.db.photos_count().map_err(CoreError::from)?;
        let listed = self
            .db
            .state_i64(PHOTOS_SYNCED_MS)
            .map_err(CoreError::from)?
            .is_some();
        if !listed {
            if count == 0 {
                if !self.refresh_timeline_joined()? {
                    return Ok(None);
                }
            } else {
                self.spawn_timeline_refresh();
            }
        } else if self
            .db
            .state_i64(PHOTOS_AVAILABLE)
            .map_err(CoreError::from)?
            == Some(0)
        {
            return Ok(None);
        }
        // The filter is only as good as the album contents on disk, and those
        // are fetched lazily, per album opened. Fill in the missing ones before
        // the first page; later pages reuse what that fetch stored.
        if not_in_album && offset == 0 {
            self.ensure_album_contents()?;
        }

        let page = self
            .db
            .photos_page_visible(
                offset,
                limit,
                kind,
                range,
                favorites,
                not_in_album,
                excluded,
            )
            .map_err(CoreError::from)?;
        Ok(Some(page.into_iter().map(|p| self.photo_item(p)).collect()))
    }

    /// Project a persisted photo into the wire item the front-end paints: its
    /// learned aspect ratio, its thumbnail verdict, and the on-disk path of its
    /// thumbnail when one is cached (tagged with the capture time, which is the
    /// only revision handle a photo carries).
    pub(crate) fn photo_item(&self, photo: StoredPhoto) -> PhotoItem {
        let thumb_path = parse_uid(&photo.uid).and_then(|uid| {
            self.cache
                .cached_thumbnail_path(&uid, ThumbnailType::Thumbnail.as_i32(), photo.capture_time)
                .map(|p| p.display().to_string())
        });
        PhotoItem {
            uid: photo.uid,
            capture_time: photo.capture_time,
            thumb_path,
            name: photo.name,
            ratio: photo.ratio,
            no_thumb: photo.thumb_state == db::THUMB_NONE,
            kind: photo.kind,
            favorite: photo.favorite,
            group_size: photo.group_size as u32,
            has_raw: photo.has_raw,
            place_id: photo.place_id,
        }
    }

    /// Add or remove Proton's `Favorite` tag on a photo, then record the change
    /// locally so the gallery reflects it without waiting for a timeline refresh.
    ///
    /// The SDK reports one outcome per photo rather than failing the call, so the
    /// single outcome is unwrapped back into this request's result.
    pub(crate) fn set_photo_favorite(&self, uid: &NodeUid, favorite: bool) -> CoreResult<()> {
        let outcomes = if favorite {
            self.add_favorites(vec![uid.clone()])
        } else {
            let update = PhotoTagsUpdate {
                node_uid: uid.clone(),
                tags_to_add: Vec::new(),
                tags_to_remove: vec![PhotoTag::Favorite],
            };
            self.rt.block_on(self.photos_api().update_photos(&[update]))
        };
        outcomes
            .and_then(pdfs_core::batch::into_unit)
            .map_err(|e| CoreError::from_api(&e, "update photo tags"))?;
        // The photo event feed replays this write back at us as a bare
        // `NodeUpdated`, which is indistinguishable from the same photo being
        // favorited on a phone. Claim the echo, or the gallery pays for a
        // resolve of a node whose one changed field is already stored below.
        self.host.note_self_change(uid);
        self.db
            .photos_set_favorite(&uid.to_string(), favorite)
            .map_err(CoreError::from)?;
        Ok(())
    }

    /// The timeline's duplicate sets, as wire items (see
    /// [`db::Db::photo_duplicates`]).
    pub(crate) fn photo_duplicates(&self) -> CoreResult<Vec<Vec<PhotoItem>>> {
        let sets = self.db.photo_duplicates().map_err(CoreError::from)?;
        Ok(sets
            .into_iter()
            .map(|set| set.into_iter().map(|p| self.photo_item(p)).collect())
            .collect())
    }

    /// The sets of shots that look alike, as wire items (see
    /// [`db::Db::photo_similar`]), how far hashing has got while it runs, and
    /// how many shots couldn't be compared once it's done. Starts a hashing
    /// pass for the shots not hashed yet unless one is running, or the last
    /// one just tried them all.
    pub(crate) fn photo_similar(
        &self,
    ) -> CoreResult<(Vec<Vec<PhotoItem>>, Option<MappingProgress>, usize)> {
        if self.similar_hashing_due()? {
            self.spawn_similar_hashing();
        }
        let sets = self.db.photo_similar().map_err(CoreError::from)?;
        let (done, total) = self.db.similar_progress().map_err(CoreError::from)?;
        let hashing = self
            .jobs
            .similar_hashing
            .load(Ordering::SeqCst)
            .then_some(MappingProgress { done, total });
        let uncompared = if hashing.is_some() { 0 } else { total - done };
        let sets = sets
            .into_iter()
            .map(|set| set.into_iter().map(|p| self.photo_item(p)).collect())
            .collect();
        Ok((sets, hashing, uncompared))
    }

    /// Whether a hashing pass has something to try. A front-end asks again
    /// until no pass runs, so one started by each question would never let it
    /// see the end while a photo has no thumbnail (`docs/BUGS.md` B486).
    fn similar_hashing_due(&self) -> CoreResult<bool> {
        let missed = self.jobs.similar_missed.lock().clone();
        let Some((ended, missed)) = missed else {
            return Ok(true);
        };
        // One more than were missed: a shot among them that is new is enough.
        let unhashed = self
            .db
            .photos_unhashed(missed.len() + 1)
            .map_err(CoreError::from)?;
        Ok(similar_pass_due(
            ended.elapsed(),
            &missed,
            unhashed.iter().map(|photo| photo.uid.as_str()),
        ))
    }

    pub(crate) fn spawn_similar_hashing(&self) {
        if self.jobs.similar_hashing.swap(true, Ordering::SeqCst) {
            return;
        }
        let this = self.clone();
        let spawned = self.services.spawn_job("pdfs-similar", move || {
            if let Err(e) = this.hash_similar() {
                warn!(error = %e, "similar-photo hashing failed");
            }
            this.jobs.similar_hashing.store(false, Ordering::SeqCst);
        });
        if let Err(e) = spawned {
            warn!(error = %e, "could not start similar-photo hashing");
            self.jobs.similar_hashing.store(false, Ordering::SeqCst);
        }
    }

    /// Hash the look of every shot not hashed yet, a chunk at a time. Only
    /// thumbnails the server has are used: a photo without one is skipped
    /// rather than downloaded whole, and tried again on the next pass.
    pub(crate) fn hash_similar(&self) -> CoreResult<()> {
        let mut tried: HashSet<String> = HashSet::new();
        let mut hashed: HashSet<String> = HashSet::new();
        loop {
            if self.shutdown.is_stopping() {
                return Ok(());
            }
            // Shots tried this pass without a thumbnail are still unhashed and
            // come back first, so ask past them.
            let chunk: Vec<NodeUid> = self
                .db
                .photos_unhashed(tried.len() + SIMILAR_CHUNK)
                .map_err(CoreError::from)?
                .into_iter()
                .filter(|photo| tried.insert(photo.uid.clone()))
                .take(SIMILAR_CHUNK)
                .filter_map(|photo| parse_uid(&photo.uid))
                .collect();
            if chunk.is_empty() {
                tried.retain(|uid| !hashed.contains(uid));
                *self.jobs.similar_missed.lock() = Some((Instant::now(), tried));
                return Ok(());
            }
            let paths: Vec<(String, PathBuf)> = self
                .photo_thumbs_with(&chunk, false)
                .into_iter()
                .filter_map(|thumb| Some((thumb.uid, PathBuf::from(thumb.path?))))
                .collect();
            for (uid, hash) in similar_hashes(paths) {
                self.db
                    .photo_set_similar_hash(&uid, hash)
                    .map_err(CoreError::from)?;
                hashed.insert(uid);
            }
        }
    }

    /// Photos taken on today's date in earlier years, as wire items. Served
    /// from the stored timeline only: the strip is a nicety, not worth a wait
    /// on the network, and the timeline's own load keeps that store fresh.
    pub(crate) fn photos_on_this_day(
        &self,
        limit: usize,
        excluded: &str,
    ) -> CoreResult<Vec<PhotoItem>> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        let photos = self
            .db
            .photos_on_this_day_visible(now, limit, excluded)
            .map_err(CoreError::from)?;
        Ok(photos.into_iter().map(|p| self.photo_item(p)).collect())
    }

    /// Every file of one photo's group, in server order, as wire items. A photo
    /// the timeline does not hold comes back empty, which the lightbox reads as
    /// "nothing to switch between".
    pub(crate) fn photo_group(&self, uid: &str) -> CoreResult<Vec<PhotoItem>> {
        let members = self.db.photos_group(uid).map_err(CoreError::from)?;
        Ok(members
            .into_iter()
            .map(|photo| self.photo_item(photo))
            .collect())
    }

    /// Every uid asked for, plus the other files of any group they belong to,
    /// each once. A uid the timeline does not hold (an album photo on someone
    /// else's volume) is passed through unchanged.
    pub(crate) fn expand_photo_groups(&self, uids: &[NodeUid]) -> Vec<NodeUid> {
        let mut out: Vec<NodeUid> = Vec::with_capacity(uids.len());
        let mut seen: HashSet<String> = HashSet::new();
        for uid in uids {
            let members = self.db.photos_group(&uid.to_string()).unwrap_or_default();
            let mut group: Vec<NodeUid> = members
                .iter()
                .filter_map(|photo| parse_uid(&photo.uid))
                .collect();
            if group.is_empty() {
                group.push(uid.clone());
            }
            for member in group {
                if seen.insert(member.to_string()) {
                    out.push(member);
                }
            }
        }
        out
    }

    /// Commit the lightweight listing before resolving pending nodes. The
    /// feed generation fences both commits against events received in flight.
    pub(crate) async fn refresh_timeline(&self) -> CoreResult<bool> {
        let started = Instant::now();
        let generation = self
            .db
            .photo_projection_generation()
            .map_err(CoreError::from)?;
        let photos = self.photos_api();
        if self
            .db
            .state_i64(PHOTOS_SYNCED_MS)
            .map_err(CoreError::from)?
            .is_none()
        {
            let available = link::bounded(photos.get_photos_root())
                .await
                .map_err(|e| CoreError::from_api(&e, "photos root"))?
                .is_some();
            let items = if available {
                link::bounded_by(crate::BATCH_CALL_TIMEOUT, photos.enumerate_timeline())
                    .await
                    .map_err(|e| CoreError::from_api(&e, "timeline"))?
                    .into_iter()
                    .map(|item| db::TimelineRow::new(item.uid.to_string(), item.capture_time))
                    .collect()
            } else {
                Vec::new()
            };
            if !self
                .db
                .photos_replace_at(&items, generation, available, now_ms())
                .map_err(CoreError::from)?
            {
                return Err(CoreError::remote(
                    "Photos changed during the refresh. Try again shortly.",
                ));
            }
            if !available {
                return Ok(false);
            }
        } else if self
            .db
            .state_i64(PHOTOS_AVAILABLE)
            .map_err(CoreError::from)?
            == Some(0)
        {
            return Ok(false);
        }

        let pending = self.db.photos_pending().map_err(CoreError::from)?;
        let total = self.db.photos_count().map_err(CoreError::from)?;
        let skipped = total.saturating_sub(pending.len());
        let mut resolved = 0;
        // Only a library being read for the first time is worth a progress
        // bar. A change on Drive marks known photos stale, and reading those
        // again used to look like the whole library being mapped anew.
        let first_read = self
            .db
            .photos_never_resolved()
            .is_ok_and(|new| new > TIMELINE_ENRICH_CHUNK);
        let progress = ProgressGuard(&self.jobs.timeline_progress);
        let mut done = 0;
        while done < pending.len() {
            if self.shutdown.is_stopping() {
                break;
            }
            *progress.0.lock() = first_read.then_some((skipped + done, total));
            if first_read {
                // The map shows how far this has got, and what it has found.
                self.events.publish(&[Topic::Places]);
            }
            let size = self
                .jobs
                .timeline_chunk
                .load(Ordering::Relaxed)
                .clamp(TIMELINE_ENRICH_MIN_CHUNK, TIMELINE_ENRICH_CHUNK);
            let chunk = &pending[done..pending.len().min(done + size)];
            let uids: Vec<_> = chunk.iter().filter_map(|uid| parse_uid(uid)).collect();
            let asked = Instant::now();
            let nodes =
                match link::bounded_by(crate::BATCH_CALL_TIMEOUT, photos.enumerate_nodes(&uids))
                    .await
                {
                    Ok(nodes) => nodes,
                    // Unlocking each photo's keys and name is the slow part, and on
                    // a slow CPU a full chunk takes longer than the limit. Retry
                    // the same photos in a smaller chunk instead of failing the
                    // refresh, which would redo them all at the next poll (#347).
                    Err(e) if link::is_no_answer(&e) && size > TIMELINE_ENRICH_MIN_CHUNK => {
                        let smaller = (size / 2).max(TIMELINE_ENRICH_MIN_CHUNK);
                        self.jobs.timeline_chunk.store(smaller, Ordering::Relaxed);
                        warn!(
                            photos = size,
                            next = smaller,
                            "reading photo metadata ran out of time; asking for fewer at once"
                        );
                        continue;
                    }
                    Err(e) => return Err(CoreError::from_api(&e, "read photo metadata")),
                };
            if size < TIMELINE_ENRICH_CHUNK && asked.elapsed() < crate::BATCH_CALL_TIMEOUT / 4 {
                self.jobs
                    .timeline_chunk
                    .store((size * 2).min(TIMELINE_ENRICH_CHUNK), Ordering::Relaxed);
            }
            done += chunk.len();
            let rows: Vec<_> = nodes
                .into_iter()
                .filter_map(|node| {
                    let NodeKind::File { media_type, .. } = node.kind else {
                        return None;
                    };
                    if node.trashed {
                        return None;
                    }
                    let photo = node.photo.as_ref();
                    Some(db::TimelineRow {
                        name: Some(node.name),
                        media_type: Some(media_type),
                        favorite: Some(photo.is_some_and(|p| p.tags.contains(&PhotoTag::Favorite))),
                        content_hash: photo.and_then(|p| p.content_hash.clone()),
                        location: photo
                            .and_then(|p| p.location)
                            .map(|l| (l.latitude, l.longitude)),
                        main_uid: photo
                            .and_then(|p| p.main_photo_uid.as_ref())
                            .map(ToString::to_string),
                        resolved_at: Some(now_ms()),
                        ..db::TimelineRow::new(node.uid.to_string(), 0)
                    })
                })
                .collect();
            if !self
                .db
                .photos_resolve_at(generation, &rows)
                .map_err(CoreError::from)?
            {
                return Err(CoreError::remote(
                    "Photos changed during the refresh. Try again shortly.",
                ));
            }
            // A photo Drive names but gives nothing readable for would be asked
            // for again at every poll.
            let answered: HashSet<&str> = rows.iter().map(|row| row.uid.as_str()).collect();
            let unanswered: Vec<&str> = chunk
                .iter()
                .map(String::as_str)
                .filter(|uid| !answered.contains(uid))
                .collect();
            if !unanswered.is_empty() {
                debug!(
                    photos = unanswered.len(),
                    "photos without readable metadata"
                );
                if !self
                    .db
                    .photos_settle_at(generation, &unanswered, now_ms())
                    .map_err(CoreError::from)?
                {
                    return Err(CoreError::remote(
                        "Photos changed during the refresh. Try again shortly.",
                    ));
                }
            }
            resolved += rows.len();
        }
        info!(
            photos = total,
            resolved,
            wanted = pending.len(),
            skipped,
            elapsed_ms = started.elapsed().as_millis() as u64,
            "photos timeline refreshed"
        );
        Ok(true)
    }

    /// Refresh the timeline off the request path, so a stale page is still served
    /// at DB speed. At most one refresh runs at a time.
    /// Refresh the timeline and wait for it, sharing a refresh already under
    /// way instead of starting a second one beside it.
    ///
    /// The first request after an empty cache has nothing to serve until the
    /// fetch lands, so it waits. Two such requests (the gallery and its retry,
    /// or a background refresh started by an import) used to each fetch the
    /// whole library at once, sharing the session's rate limit and taking
    /// minutes. Returns whether the account has a photos library.
    pub(crate) fn refresh_timeline_joined(&self) -> CoreResult<bool> {
        if self.jobs.timeline_refreshing.swap(true, Ordering::SeqCst) {
            while self.jobs.timeline_refreshing.load(Ordering::SeqCst)
                && !self.shutdown.is_stopping()
            {
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
            // A refresh that landed stamped the timeline fresh. One that failed
            // did not, and the caller gets this refresh's own error instead of
            // an empty timeline.
            if self
                .db
                .state_i64(PHOTOS_SYNCED_MS)
                .map_err(CoreError::from)?
                .is_some()
                || self.jobs.timeline_refreshing.swap(true, Ordering::SeqCst)
            {
                return Ok(self.db.state_i64(PHOTOS_AVAILABLE).ok().flatten() != Some(0));
            }
        }
        let refreshed = self.rt.block_on(self.refresh_timeline());
        self.jobs.timeline_refreshing.store(false, Ordering::SeqCst);
        if refreshed.is_ok() {
            self.events.publish(&[Topic::Photos]);
        }
        refreshed
    }

    pub(crate) fn spawn_timeline_refresh(&self) {
        if self.jobs.timeline_refreshing.swap(true, Ordering::SeqCst) {
            return;
        }
        let this = self.clone();
        self.services
            .spawn_task_job(&self.rt, "pdfs-timeline-refresh", async move {
                let refreshed = this.refresh_timeline().await;
                this.jobs.timeline_refreshing.store(false, Ordering::SeqCst);
                // Only a refresh that landed: a front-end re-reading after a failed
                // one would find the timeline still stale and start another.
                match refreshed {
                    Ok(_) => {
                        *this.jobs.timeline_retry.lock() = (0, None);
                        if let Err(error) = this.adopt_gallery_locations() {
                            debug!(%error, "Proton Gallery's photo locations were not taken over");
                        }
                        this.events.publish(&[Topic::Photos]);
                    }
                    Err(e) => {
                        let pause = {
                            let mut retry = this.jobs.timeline_retry.lock();
                            let pause = timeline_retry_pause(retry.0);
                            *retry = (retry.0.saturating_add(1), Some(Instant::now() + pause));
                            pause
                        };
                        warn!(
                            error = %e,
                            retry_in_s = pause.as_secs(),
                            "background timeline refresh failed"
                        );
                    }
                }
            });
    }

    /// How far the running timeline refresh has got reading photo metadata, or
    /// `None` when no refresh is reading any.
    pub(crate) fn timeline_progress(&self) -> Option<MappingProgress> {
        self.jobs
            .timeline_progress
            .lock()
            .map(|(done, total)| MappingProgress { done, total })
    }

    /// Whether a timeline refresh is running. A front-end that asked for one
    /// watches this to know when the new timeline is worth re-reading.
    /// [`spawn_timeline_refresh`](Self::spawn_timeline_refresh) for the event
    /// loop, which asks every poll while photos still need metadata: after a
    /// failed refresh it waits out a pause that doubles with each failure.
    pub(crate) fn spawn_timeline_refresh_when_due(&self) {
        let due = self
            .jobs
            .timeline_retry
            .lock()
            .1
            .is_none_or(|at| Instant::now() >= at);
        if due {
            self.spawn_timeline_refresh();
        }
    }

    pub(crate) fn timeline_refreshing(&self) -> bool {
        self.jobs.timeline_refreshing.load(Ordering::SeqCst)
    }

    /// Download a photo's full content into the content cache, returning its
    /// on-disk path (served from cache when a fresh blob already exists).
    pub(crate) fn open_photo(&self, uid: &NodeUid) -> CoreResult<PathBuf> {
        let photos = self.photos_api();
        let node = self
            .rt
            .block_on(photos.get_node(uid))
            .map_err(|e| CoreError::from_api(&e, "photo node"))?
            .ok_or_else(|| CoreError::not_found("photo not found"))?;
        let (mtime, size) = (node.modification_time, node_size(&node));
        if let Some(p) = self.cache.cached_content_path(uid, mtime, size) {
            return Ok(p);
        }
        self.cache.store_written(uid, mtime, size, |file| {
            self.download_photo_tracked(&photos, uid, &node.name, size, file)
                .map_err(|e| CoreError::from_api(&e, "download photo"))
        })
    }
}

/// How long the photos a similar-photo pass found no thumbnail for are left
/// alone before another pass tries them again.
const SIMILAR_RETRY: Duration = Duration::from_secs(60);

/// Whether a similar-photo pass is worth starting `since` the last one ended,
/// which found no thumbnail for `missed`, with `unhashed` still to compare.
fn similar_pass_due<'a>(
    since: Duration,
    missed: &HashSet<String>,
    mut unhashed: impl Iterator<Item = &'a str>,
) -> bool {
    since >= SIMILAR_RETRY || unhashed.any(|uid| !missed.contains(uid))
}

/// The pause before the next background timeline refresh after `failures`
/// failed ones in a row: 30 s, doubling, at most [`TIMELINE_RETRY_MAX`].
fn timeline_retry_pause(failures: u32) -> Duration {
    Duration::from_secs(30)
        .saturating_mul(1u32 << failures.min(16))
        .min(TIMELINE_RETRY_MAX)
}

#[cfg(test)]
mod retry_tests {
    use super::*;

    #[test]
    fn a_photo_without_a_thumbnail_does_not_start_pass_after_pass() {
        let missed = HashSet::from(["a".to_string(), "b".to_string()]);
        let soon = Duration::from_secs(1);
        assert!(!similar_pass_due(soon, &missed, ["b", "a"].into_iter()));
        assert!(!similar_pass_due(soon, &missed, [].into_iter()));
        // A new photo, or a while later.
        assert!(similar_pass_due(soon, &missed, ["c", "a"].into_iter()));
        assert!(similar_pass_due(SIMILAR_RETRY, &missed, ["a"].into_iter()));
    }

    /// B347: a refresh that keeps failing is retried less and less often,
    /// instead of at every poll.
    #[test]
    fn failed_timeline_refreshes_back_off_to_half_an_hour() {
        assert_eq!(timeline_retry_pause(0), Duration::from_secs(30));
        assert_eq!(timeline_retry_pause(1), Duration::from_secs(60));
        assert_eq!(timeline_retry_pause(5), Duration::from_secs(960));
        assert_eq!(timeline_retry_pause(6), TIMELINE_RETRY_MAX);
        assert_eq!(timeline_retry_pause(u32::MAX), TIMELINE_RETRY_MAX);
    }
}
