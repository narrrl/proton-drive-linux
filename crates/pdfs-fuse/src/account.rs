//! What the account reports beside its volumes: that something was shared with
//! it, and that somebody it invited by email now has a Proton account.

use std::collections::BTreeSet;

use pdfs_core::error::session_revoked;
use pdfs_drive::is_network_error;
use proton_drive_rs::proton_sdk::ProtonError;

use super::*;

/// The shares whose external invitations wait to be turned into invitations of
/// a Proton account, one uid per line. Stored before the event's cursor moves,
/// so that a restart or a failed request loses none.
const CONVERTIBLE: &str = "convertible_invitations";

/// Serializes the read and write of [`CONVERTIBLE`] between the event tasks.
static CONVERTIBLE_LOCK: Mutex<()> = Mutex::new(());

/// How long to leave an invitation alone that could not be converted.
const CONVERT_RETRY: Duration = Duration::from_secs(60 * 60);

/// Give up on a share after this many tries. The invitee can still be invited
/// again by hand.
const CONVERT_TRIES: u32 = 24;

/// How often to read the account feed. Less often than a volume's: a new share
/// can wait a little, and most accounts see none for weeks.
const ACCOUNT_POLL_INTERVAL: Duration = Duration::from_secs(30);

/// How long the list of shared roots is trusted while the account feed is read:
/// the feed says when it changes, and this catches what the feed might miss.
const SHARED_LISTING_FED_TTL: Duration = Duration::from_secs(15 * 60);

/// Note the shares an event named for [`run_account_sync`].
pub(crate) fn remember_convertible(db: &Db, uids: &[NodeUid]) -> pdfs_core::Result<()> {
    if uids.is_empty() {
        return Ok(());
    }
    let _guard = CONVERTIBLE_LOCK.lock();
    let mut waiting = read_convertible(db)?;
    waiting.extend(uids.iter().map(NodeUid::to_string));
    write_convertible(db, &waiting)
}

fn forget_convertible(db: &Db, uid: &str) -> pdfs_core::Result<()> {
    let _guard = CONVERTIBLE_LOCK.lock();
    let mut waiting = read_convertible(db)?;
    waiting.remove(uid);
    write_convertible(db, &waiting)
}

fn read_convertible(db: &Db) -> pdfs_core::Result<BTreeSet<String>> {
    Ok(db
        .state_str(CONVERTIBLE)?
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect())
}

fn write_convertible(db: &Db, uids: &BTreeSet<String>) -> pdfs_core::Result<()> {
    if uids.is_empty() {
        return db.clear_state(CONVERTIBLE);
    }
    let lines: Vec<&str> = uids.iter().map(String::as_str).collect();
    db.set_state_str(CONVERTIBLE, &lines.join("\n"))
}

/// How long a listing under `key` stays fresh, with the account feed read
/// `feed_read` ago. Only the list of shared roots has a feed: what is inside a
/// shared folder lies on its owner's volume.
pub(crate) fn shared_listing_ttl(key: &str, feed_read: Option<Duration>) -> Duration {
    match feed_read {
        Some(age) if key == SHARED_WITH_ME_SYNCED_MS && age < 3 * ACCOUNT_POLL_INTERVAL => {
            SHARED_LISTING_FED_TTL
        }
        _ => SHARED_LISTING_TTL,
    }
}

/// Whether Proton refuses this feed to us for good, as opposed to being busy or
/// out of reach.
fn feed_refused(error: &ProtonError) -> bool {
    matches!(error, ProtonError::Api(api) if matches!(api.http_status, 400 | 403 | 404 | 422))
}

/// Follow the account's own event feed, and convert the external invitations
/// the volume feeds reported.
pub(super) async fn run_account_sync(core: Core) {
    let mut cursor: Option<DriveEventId> = None;
    let mut follow = true;
    let mut tries: HashMap<String, (u32, Instant)> = HashMap::new();
    loop {
        if follow {
            follow = read_account_feed(&core, &mut cursor).await;
        }
        convert_waiting(&core, &mut tries).await;
        core.next_poll(ACCOUNT_POLL_INTERVAL).await;
    }
}

/// One poll of the account feed. Returns whether to go on polling it.
async fn read_account_feed(core: &Core, cursor: &mut Option<DriveEventId>) -> bool {
    let events = match link::bounded(core.client.enumerate_account_events(cursor.as_ref())).await {
        Ok(events) => events,
        Err(error) if session_revoked(&error) => {
            core.mark_session_expired("poll account events", &error);
            return false;
        }
        Err(error) if feed_refused(&error) => {
            info!(%error, "no account event feed; the shared list is read again every minute");
            *core.shared.account_feed_read.lock() = None;
            return false;
        }
        Err(error) => {
            if !core.lost_link(&error, "poll account events") {
                debug!(%error, "account event poll failed; retrying after interval");
            }
            return true;
        }
    };
    // Without a cursor nothing says what changed before now, so the stored list
    // counts as old, too.
    let changed = cursor.is_none()
        || events
            .iter()
            .any(|event| matches!(event, DriveEvent::SharedWithMeUpdated { .. }));
    if changed {
        if let Err(error) = core.db.clear_state(SHARED_WITH_ME_SYNCED_MS) {
            warn!(%error, "marking the shared list as old failed; retrying");
            return true;
        }
        core.invalidate_shared_refreshes();
        relist_shared_roots(core).await;
        core.events.publish(&[Topic::Shares]);
    }
    *core.shared.account_feed_read.lock() = Some(Instant::now());
    if let Some(event) = events.last() {
        *cursor = Some(event.id().clone());
    }
    true
}

/// Read the list of shared roots again where a mount shows it. Access is not
/// taken away meanwhile, as it is when a volume's feed loses track: Drive says
/// that the list changed, not that a role was lost, and refuses what is no
/// longer allowed. Nothing is read while nobody has opened the folder.
async fn relist_shared_roots(core: &Core) {
    let shown = {
        let st = core.state();
        st.by_uid
            .get(&shared_with_me_uid())
            .copied()
            .filter(|ino| st.children.contains_key(ino))
    };
    let Some(ino) = shown else { return };
    let worker = core.clone();
    let listed = tokio::task::spawn_blocking(move || worker.ensure_shared_children(ino)).await;
    if !matches!(listed, Ok(Ok(()))) {
        debug!("reading the shared list after a change failed; the next access reads it");
    }
}

async fn convert_waiting(core: &Core, tries: &mut HashMap<String, (u32, Instant)>) {
    let waiting = match read_convertible(&core.db) {
        Ok(waiting) => waiting,
        Err(error) => {
            warn!(%error, "reading the registered invitees failed");
            return;
        }
    };
    tries.retain(|uid, _| waiting.contains(uid));
    for uid in waiting {
        if tries
            .get(&uid)
            .is_some_and(|(_, due)| *due > Instant::now())
        {
            continue;
        }
        let Some(node) = parse_uid(&uid) else {
            let _ = forget_convertible(&core.db, &uid);
            continue;
        };
        let outcome = link::bounded(core.client.convert_external_invitations(&node)).await;
        let done = match &outcome {
            Ok(done) => {
                if !done.converted.is_empty() {
                    info!(
                        converted = done.converted.len(),
                        "invited people who joined Proton"
                    );
                    core.events.publish(&[Topic::Shares]);
                }
                done.left.is_empty()
            }
            Err(error) if is_network_error(error) => {
                core.lost_link(error, "convert external invitations");
                return;
            }
            Err(error) => {
                warn!(%error, "converting an external invitation failed");
                false
            }
        };
        let tried = tries.get(&uid).map_or(0, |(count, _)| *count) + 1;
        if done || tried >= CONVERT_TRIES {
            if !done {
                warn!("an external invitation could not be converted; giving up");
            }
            if let Err(error) = forget_convertible(&core.db, &uid) {
                warn!(%error, "forgetting a converted invitation failed");
            }
            tries.remove(&uid);
        } else {
            tries.insert(uid, (tried, Instant::now() + CONVERT_RETRY));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uid(link: &str) -> NodeUid {
        parse_uid(&format!("volume~{link}")).unwrap()
    }

    #[test]
    fn registered_invitees_are_kept_until_they_are_converted() {
        let db = Db::open(std::path::Path::new(":memory:")).unwrap();
        remember_convertible(&db, &[uid("b"), uid("a")]).unwrap();
        // The feed can report a share again.
        remember_convertible(&db, &[uid("a")]).unwrap();
        remember_convertible(&db, &[]).unwrap();
        let waiting = read_convertible(&db).unwrap();
        assert_eq!(
            waiting.into_iter().collect::<Vec<_>>(),
            [uid("a").to_string(), uid("b").to_string()]
        );

        forget_convertible(&db, &uid("a").to_string()).unwrap();
        forget_convertible(&db, &uid("b").to_string()).unwrap();
        assert!(read_convertible(&db).unwrap().is_empty());
        assert_eq!(db.state_str(CONVERTIBLE).unwrap(), None);
    }

    #[test]
    fn the_shared_list_is_trusted_longer_only_while_the_feed_is_read() {
        let key = SHARED_WITH_ME_SYNCED_MS;
        let fresh = Some(Duration::from_secs(1));
        assert_eq!(shared_listing_ttl(key, None), SHARED_LISTING_TTL);
        assert_eq!(shared_listing_ttl(key, fresh), SHARED_LISTING_FED_TTL);
        let old = Some(3 * ACCOUNT_POLL_INTERVAL);
        assert_eq!(shared_listing_ttl(key, old), SHARED_LISTING_TTL);
        // The feed says nothing about what is in a shared folder.
        let folder = Core::shared_folder_freshness_key(&uid("folder"));
        assert_eq!(shared_listing_ttl(&folder, fresh), SHARED_LISTING_TTL);
    }
}
