//! What the daemon reports: status, locations, devices, diagnostics and the
//! content cache.

use super::*;

pub(super) fn cmd_devices(action: DeviceCmd) -> Result<()> {
    match action {
        DeviceCmd::List => {
            let response = control_request(CtlRequest::ListDevices)?;
            if emit_json(&response)? {
                return Ok(());
            }
            match response {
                CtlResponse::Devices { items } if items.is_empty() => println!("No devices."),
                CtlResponse::Devices { items } => {
                    for d in items {
                        let sync = last_synced(d.last_sync);
                        let tag = match (d.adopted, d.this_device) {
                            (true, _) => "  *adopted*",
                            (false, true) => "  *this machine*",
                            _ => "",
                        };
                        println!(
                            "{}  {}  (synced: {sync})  [{}]{tag}",
                            d.device_type, d.name, d.uid
                        );
                    }
                }
                CtlResponse::Error { message, kind } => bail!("{}", cli_error(kind, &message)),
                other => bail!("unexpected response: {other:?}"),
            }
        }
        DeviceCmd::Rename { uid, name } => {
            ok_or_bail(control_request(CtlRequest::RenameDevice { uid, name })?)?
        }
        DeviceCmd::Rm { uid } => ok_or_bail(control_request(CtlRequest::DeleteDevice { uid })?)?,
        DeviceCmd::Adopt { new: true, .. } => {
            ok_or_bail(control_request(CtlRequest::RegisterDevice)?)?
        }
        DeviceCmd::Adopt { uid, clear, .. } => {
            if uid.is_none() && !clear {
                bail!("give a device uid (see `pdfs devices list`), --clear or --new");
            }
            let uid = if clear { None } else { uid };
            ok_or_bail(control_request(CtlRequest::AdoptDevice { uid })?)?
        }
        DeviceCmd::Join { uid, yes } => {
            if !yes {
                println!(
                    "This computer syncs into that device alongside it. Its folders are kept\n\
                     in step on both computers: an edit or a deletion on one reaches the other.\n\
                     New synced folders here go under that device too. Folders already synced\n\
                     here stay where they are."
                );
                confirm("Sync with it?")?;
            }
            let response = control_request(CtlRequest::AdoptDevice { uid: Some(uid) })?;
            // A script gets the one reply and runs `sync restore` itself.
            if emit_json(&response)? {
                return Ok(());
            }
            ok_or_bail(response)?;
            // The device is this machine's now, so the plain restore offers its
            // folders.
            cmd_sync_restore(yes, None)?
        }
        DeviceCmd::Migrate { uid, yes } => {
            if !yes {
                println!(
                    "Every folder that device backs up moves into this computer's backup.\n\
                     The device stays registered, without those folders. Stop Proton Drive\n\
                     on that computer first, or it sees its folders disappear."
                );
                confirm("Move them here?")?;
            }
            let response = control_request(CtlRequest::MigrateDevice { uid })?;
            // A script gets the one reply and runs `sync restore` itself.
            if emit_json(&response)? {
                return Ok(());
            }
            ok_or_bail(response)?;
            // The folders are this device's now, so the plain restore offers them.
            cmd_sync_restore(yes, None)?
        }
    }
    Ok(())
}

pub(super) fn cmd_status() -> Result<()> {
    // `status` is the one query that merges two sources — the local keyring and
    // the daemon — so its JSON is composed here rather than being a daemon reply
    // passed through. A script asking for status wants both halves in one
    // object, including the "logged in but no daemon" case that has no reply at
    // all.
    if json_enabled() {
        let session = match auth::load() {
            Ok(s) => Some(s),
            Err(pdfs_core::Error::NotLoggedIn) => None,
            Err(e) => return Err(e.into()),
        };
        let mount = match control_request(CtlRequest::Status) {
            Ok(r @ CtlResponse::Status { .. }) => response_payload(&r)?,
            _ => serde_json::Value::Null,
        };
        let out = serde_json::json!({
            "logged_in": session.is_some(),
            "username": session.as_ref().map(|s| s.username.clone()),
            "user_id": session.as_ref().map(|s| s.user_id.clone()),
            "scopes": session.as_ref().map(|s| s.scopes.clone()),
            "server": session.as_ref().and_then(|s| s.server.clone()),
            "keys": session.as_ref().map(|_| key_state_name()),
            "mount": mount,
        });
        println!("{}", serde_json::to_string_pretty(&out)?);
        return Ok(());
    }

    match auth::load() {
        Ok(s) => {
            println!("Logged in as {} (user {})", s.username, s.user_id);
            if let Some(server) = &s.server {
                println!("Server: {server}");
            }
            println!("Scopes: {}", s.scopes.join(", "));
            match key_state_name() {
                "locked" => println!("Keys: locked — run `pdfs unlock`"),
                "session" => println!("Keys: unlocked for this login session"),
                _ => {}
            }
        }
        Err(pdfs_core::Error::NotLoggedIn) => {
            println!("Not logged in. Run `pdfs login`.");
            return Ok(());
        }
        Err(e) => return Err(e.into()),
    }
    // If a mount daemon is running, report live status from its control socket.
    match control_request(CtlRequest::Status) {
        Ok(CtlResponse::Status {
            mountpoint,
            pinned,
            online,
            pending_uploads,
            pending_changes,
            parked_uploads,
            failing_ops,
            failing_error,
            staged_bytes,
            staged_oldest_secs,
            paused,
            paused_until,
            session_expired,
            root_error,
            tokens_unsaved,
            version,
            ..
        }) => {
            let state = match (online, paused, &root_error) {
                _ if session_expired => ", session expired: run `pdfs login`".to_string(),
                (_, _, Some(error)) => format!(", My Files cannot be opened: {error}"),
                (_, true, None) => ", sync paused".to_string(),
                (false, false, None) => ", offline".to_string(),
                (true, false, None) => String::new(),
            };
            let queued = match pending_summary(pending_uploads, pending_changes) {
                Some(s) => format!(", {s}"),
                None => String::new(),
            };
            println!("Mounted at {mountpoint} ({pinned} pinned{state}{queued})");
            // Everything below is a queue that is not making progress on its
            // own. Printed only when it exists, because in the ordinary case
            // there is nothing to say.
            if staged_bytes > 0 {
                println!(
                    "Staged     {} not yet uploaded (oldest {})",
                    human_bytes(staged_bytes),
                    human_age(staged_oldest_secs),
                );
            }
            if let Some(until) = paused_until {
                let left = until.saturating_sub(unix_now()).max(0) as u64;
                println!("Paused     sync resumes in {}", human_age(left.max(1)));
            }
            if parked_uploads > 0 {
                println!("Parked     {parked_uploads} upload(s) waiting for a final filename");
            }
            if failing_ops > 0 {
                println!(
                    "Stuck      {failing_ops} queued operation(s) keep failing: {}",
                    failing_error.as_deref().unwrap_or("no error recorded"),
                );
            }
            if tokens_unsaved {
                println!(
                    "Keyring    refuses the refreshed sign-in; unlock it, or a reboot needs `pdfs login`"
                );
            }
            if daemon_outdated(&version) {
                println!("Daemon     {}", outdated_daemon_note(&version));
            }
        }
        Ok(other) => println!("Mount: unexpected response {other:?}"),
        Err(_) => println!("Mount: not running."),
    }
    Ok(())
}

/// What `pdfs status` and `pdfs diagnose` say about a daemon still running
/// an older release than this CLI.
pub(super) fn outdated_daemon_note(version: &str) -> String {
    let running = if version.is_empty() {
        "an older release".to_string()
    } else {
        version.to_string()
    };
    format!(
        "still runs {running}, this is {}; run `{}` to finish the update",
        env!("CARGO_PKG_VERSION"),
        pdfs_core::service::manager().restart_hint(),
    )
}

pub(super) fn cmd_locations() -> Result<()> {
    let response = control_request(CtlRequest::ListLocations)?;
    if emit_json(&response)? {
        return Ok(());
    }
    match response {
        CtlResponse::Locations { items } if items.is_empty() => {
            println!("No Proton Drive locations.");
        }
        CtlResponse::Locations { items } => {
            for location in items {
                let kind = match &location.kind {
                    MountKind::MyFiles => "My Files".to_string(),
                    MountKind::Device { sync_folder_id } => {
                        format!("Device folder {sync_folder_id}")
                    }
                    MountKind::Attached { sync_folder_id } => {
                        format!("My files mirror {sync_folder_id}")
                    }
                    MountKind::Shared { .. } => "Shared folder".to_string(),
                };
                let mode = match location.pending_mode {
                    Some(pending) => format!("{} -> {pending}", location.mode),
                    None => location.mode.to_string(),
                };
                let mounted = if location.mounted {
                    "mounted"
                } else {
                    "not mounted"
                };
                println!(
                    "{kind}: {} ({mode}, {}, {}, {mounted})",
                    location.local_path, location.access, location.state
                );
            }
        }
        CtlResponse::Error { message, kind } => bail!("{}", cli_error(kind, &message)),
        other => bail!("unexpected response: {other:?}"),
    }
    Ok(())
}

/// The sync engine's line in `pdfs diagnostics`: whether it runs, and which
/// folder's pass it is on.
pub(super) fn sync_engine_line(sync: &pdfs_core::control::SyncEngineState) -> String {
    let mut line = match (sync.running, sync.pass_folder) {
        (false, _) => "STOPPED; synced folders do not sync until the daemon restarts".to_string(),
        (true, None) => "idle".to_string(),
        (true, Some(folder)) => format!(
            "pass on folder {folder} for {}, last progress {} ago",
            human_secs(sync.pass_age_secs),
            human_secs(sync.pass_idle_secs),
        ),
    };
    if sync.panics > 0 {
        line.push_str(&format!("; {} pass(es) panicked", sync.panics));
    }
    line
}

/// One class of background step in `pdfs diagnostics`: `mirror: 8 running,
/// 3 waiting (oldest 2s); 120 admitted, waited 14s in total, 950ms at most`.
pub(super) fn admission_line(load: &pdfs_core::control::AdmissionLoad) -> String {
    let mut line = format!(
        "{}: {} running, {} waiting",
        load.class, load.running, load.waiting
    );
    if let Some(ms) = load.oldest_wait_ms {
        line.push_str(&format!(" (oldest {})", wait_ms(ms)));
    }
    line.push_str(&format!(
        "; {} admitted, waited {} in total, {} at most",
        load.admitted,
        wait_ms(load.waited_ms),
        wait_ms(load.longest_wait_ms),
    ));
    line
}

/// One mirror effect not settled yet in `pdfs diagnostics`:
/// `folder 3 upload docs/a.txt: retry, sent 2 times, 5m0s ago (timed out)`.
pub(super) fn effect_line(intent: &pdfs_core::control::EffectIntent) -> String {
    let times = if intent.attempts == 1 {
        "time"
    } else {
        "times"
    };
    let mut line = format!(
        "folder {} {} {}: {}, sent {} {times}, {} ago",
        intent.folder_id,
        intent.kind,
        intent.rel_path,
        intent.state,
        intent.attempts,
        human_secs(intent.age_secs),
    );
    if let Some(error) = &intent.last_error {
        line.push_str(&format!(" ({error})"));
    }
    line
}

/// How many lines of [`Diagnostics::thread_cpu`](pdfs_core::control::Diagnostics)
/// `pdfs diagnostics` prints: the busiest threads say where the CPU went.
const THREADS_SHOWN: usize = 12;

pub(super) fn thread_cpu_line(thread: &pdfs_core::control::ThreadCpu) -> String {
    let count = if thread.threads > 1 {
        format!(" ({} threads)", thread.threads)
    } else {
        String::new()
    };
    format!(
        "{:<20} {:>9.1} s{count}",
        thread.name,
        thread.cpu_ms as f64 / 1000.0
    )
}

/// One line of [`Diagnostics::background_jobs`](pdfs_core::control::Diagnostics).
pub(super) fn background_job_line(job: &pdfs_core::control::BackgroundJob) -> String {
    let last = job
        .last_secs_ago
        .map(|secs| format!(", last {secs} s ago"))
        .unwrap_or_default();
    format!(
        "{:<20} {:>9.1} s CPU, {} runs, {} in all, {} at most{last}",
        job.name,
        job.cpu_ms as f64 / 1000.0,
        job.runs,
        wait_ms(job.wall_ms),
        wait_ms(job.longest_ms),
    )
}

/// How many lines of [`Diagnostics::db_writer`](pdfs_core::control::Diagnostics)
/// `pdfs diagnostics` prints; `--json` has them all.
const DB_WRITER_SHOWN: usize = 12;

/// One place that takes the database's write connection, in `pdfs diagnostics`:
/// `ops.rs:629: 120 times, held 2s in total, 80ms at most; waited 4s, 1s at most`.
pub(super) fn db_writer_line(site: &pdfs_core::control::DbWriterSite) -> String {
    let mut line = format!(
        "{}: {} times, held {} in total, {} at most; waited {}, {} at most",
        site.site,
        site.count,
        wait_ms(site.held_ms),
        wait_ms(site.longest_hold_ms),
        wait_ms(site.waited_ms),
        wait_ms(site.longest_wait_ms),
    );
    if let Some(ms) = site.holding_ms {
        line.push_str(&format!(" (holding it for {})", wait_ms(ms)));
    }
    line
}

/// A wait, in ms below a second, where most admission waits fall.
fn wait_ms(ms: u64) -> String {
    if ms < 1000 {
        format!("{ms}ms")
    } else {
        human_secs(ms / 1000)
    }
}

pub(super) fn cmd_diagnostics() -> Result<()> {
    let response = control_request(CtlRequest::Diagnostics)?;
    if emit_json(&response)? {
        return Ok(());
    }
    match response {
        CtlResponse::Diagnostics { diagnostics: d } => {
            println!(
                "uptime {}  rss {}  pending ops {}",
                human_secs(d.uptime_secs),
                human_bytes(d.rss_bytes),
                d.pending_ops
                    .map_or_else(|| "unknown (database busy)".to_owned(), |n| n.to_string()),
            );
            println!(
                "control handlers {}/{}",
                d.control_handlers, d.control_handler_limit,
            );
            println!(
                "queued: meta {} (done {}), transfer {} (done {})",
                d.meta_queued, d.meta_completed, d.transfer_queued, d.transfer_completed,
            );
            println!("workers:");
            for worker in &d.workers {
                let what = if worker.busy {
                    worker.label.as_str()
                } else {
                    "idle"
                };
                println!(
                    "  {:<20} {:<12} {}",
                    worker.name,
                    what,
                    human_secs(worker.age_secs)
                );
            }
            if !d.services.is_empty() {
                let ended: Vec<&str> = d
                    .services
                    .iter()
                    .filter(|service| !service.running)
                    .map(|service| service.name.as_str())
                    .collect();
                if ended.is_empty() {
                    println!("services: {} running", d.services.len());
                } else {
                    println!(
                        "services: {} running, ended: {}",
                        d.services.len() - ended.len(),
                        ended.join(", ")
                    );
                }
            }
            if !d.jobs.is_empty() {
                let jobs: Vec<String> = d
                    .jobs
                    .iter()
                    .map(|job| format!("{} ({})", job.name, human_secs(job.age_secs)))
                    .collect();
                println!("jobs: {}", jobs.join(", "));
            }
            if let Some(sync) = &d.sync {
                println!("sync engine: {}", sync_engine_line(sync));
                for trace in &sync.traces {
                    let how = if trace.ended.is_empty() {
                        "running"
                    } else {
                        trace.ended.as_str()
                    };
                    println!(
                        "  folder {} pass ({how}, {}): {trace}",
                        trace.folder_id,
                        human_secs(trace.elapsed_ms / 1000),
                    );
                }
            }
            if !d.admission.is_empty() {
                println!("admission of background steps:");
                for load in &d.admission {
                    println!("  {}", admission_line(load));
                }
            }
            if !d.drive_calls.is_empty() {
                println!("calls to Drive since start:");
                for call in &d.drive_calls {
                    println!(
                        "  {:<38} {:>7} calls {:>5} failed  {:>9} ms total {:>7} ms longest",
                        call.call, call.count, call.errors, call.total_ms, call.longest_ms,
                    );
                }
            }
            if !d.fuse_jobs.is_empty() {
                println!("mount requests on the worker pool since start:");
                for job in &d.fuse_jobs {
                    println!(
                        "  {:<12} {:>7} times, served {:>6} in total, {:>6} at most; queued {:>6}, {:>6} at most",
                        job.label,
                        job.count,
                        wait_ms(job.served_ms),
                        wait_ms(job.longest_served_ms),
                        wait_ms(job.queued_ms),
                        wait_ms(job.longest_queued_ms),
                    );
                }
            }
            if !d.thread_cpu.is_empty() {
                println!("CPU time since start, by thread:");
                for thread in d.thread_cpu.iter().take(THREADS_SHOWN) {
                    println!("  {}", thread_cpu_line(thread));
                }
            }
            if !d.background_jobs.is_empty() {
                println!("background jobs since start, by CPU time:");
                for job in &d.background_jobs {
                    println!("  {}", background_job_line(job));
                }
            }
            if !d.db_writer.is_empty() {
                println!("database writes since start, by the line that took the connection:");
                for site in d.db_writer.iter().take(DB_WRITER_SHOWN) {
                    println!("  {}", db_writer_line(site));
                }
                if d.db_writer.len() > DB_WRITER_SHOWN {
                    println!("  and {} more", d.db_writer.len() - DB_WRITER_SHOWN);
                }
            }
            if d.upload_paths.iter().any(|stat| stat.count > 0) {
                println!("uploads since start, by path:");
                for stat in &d.upload_paths {
                    println!(
                        "  {:<38} {:>7} files {:>5} failed  {:>9} ms total {:>7} ms longest",
                        stat.path, stat.count, stat.errors, stat.total_ms, stat.longest_ms,
                    );
                }
            }
            match &d.effects {
                None => {}
                Some(effects) if effects.count == 0 => println!("sync effects not settled: none"),
                Some(effects) => {
                    println!("sync effects not settled: {} (oldest first)", effects.count);
                    for intent in &effects.oldest {
                        println!("  {}", effect_line(intent));
                    }
                    if effects.count > effects.oldest.len() {
                        println!("  and {} more", effects.count - effects.oldest.len());
                    }
                }
            }
            if d.inflight.is_empty() {
                println!("in-flight requests: none");
            } else {
                println!("in-flight requests (oldest first):");
                for request in &d.inflight {
                    println!("  {:<20} {}", request.kind, human_secs(request.age_secs));
                }
            }
        }
        CtlResponse::Error { message, kind } => bail!("{}", cli_error(kind, &message)),
        other => bail!("unexpected response: {other:?}"),
    }
    Ok(())
}

pub(super) fn cmd_cache(action: CacheCmd) -> Result<()> {
    match action {
        CacheCmd::Inspect { deep } => cmd_cache_inspect(deep),
        CacheCmd::Vacuum => match control_request(CtlRequest::CacheVacuum)? {
            CtlResponse::Ok { message } => {
                println!("{message}");
                Ok(())
            }
            CtlResponse::Error { message, kind } => bail!("{}", cli_error(kind, &message)),
            other => bail!("unexpected response: {other:?}"),
        },
        CacheCmd::Clear => match control_request(CtlRequest::PurgeCache)? {
            CtlResponse::Ok { message } => {
                println!("{message}");
                Ok(())
            }
            CtlResponse::Error { message, kind } => bail!("{}", cli_error(kind, &message)),
            other => bail!("unexpected response: {other:?}"),
        },
    }
}

/// Ask for a deep integrity check and wait for it to finish.
///
/// The daemon answers the request immediately and runs the check on a thread —
/// it holds the single database connection for as long as it takes, which would
/// otherwise stall the mount — so a caller that needs the verdict polls for it.
/// `pdfs doctor` is that caller: it is a diagnostic the user is watching, so
/// waiting is right, and the bound is generous enough for a large database
/// without hanging forever if the daemon never finishes.
pub(super) fn await_integrity_check() -> Result<CtlResponse> {
    const POLL: std::time::Duration = std::time::Duration::from_secs(1);
    const GIVE_UP_AFTER: std::time::Duration = std::time::Duration::from_secs(120);

    let started = std::time::Instant::now();
    loop {
        let response = control_request(CtlRequest::CacheInspect { deep: true })?;
        match &response {
            CtlResponse::CacheReport {
                integrity_running: true,
                integrity_checked: false,
                ..
            } if started.elapsed() < GIVE_UP_AFTER => std::thread::sleep(POLL),
            _ => return Ok(response),
        }
    }
}

pub(super) fn cmd_cache_inspect(deep: bool) -> Result<()> {
    let response = control_request(CtlRequest::CacheInspect { deep })?;
    if emit_json(&response)? {
        return Ok(());
    }
    match response {
        CtlResponse::CacheReport {
            schema_version,
            db_bytes,
            db_reclaimable_bytes,
            tables,
            cache_used,
            cache_budget,
            integrity_problems,
            integrity_checked,
            integrity_running,
        } => {
            println!(
                "Database   schema v{schema_version}, {}",
                human_bytes(db_bytes)
            );
            if db_reclaimable_bytes > 0 {
                println!(
                    "           {} reclaimable — run `pdfs cache vacuum`",
                    human_bytes(db_reclaimable_bytes)
                );
            }
            let budget = if cache_budget == 0 {
                "unlimited".to_string()
            } else {
                human_bytes(cache_budget)
            };
            println!("Content    {} cached of {budget}", human_bytes(cache_used));

            println!("\nRows");
            for (name, count) in tables {
                println!("  {name:<16} {count:>10}");
            }

            if integrity_checked {
                if integrity_problems.is_empty() {
                    println!("\nIntegrity  ok");
                } else {
                    println!("\nIntegrity  {} problem(s):", integrity_problems.len());
                    for problem in integrity_problems {
                        println!("  {problem}");
                    }
                }
            } else if integrity_running {
                // The daemon runs the check on a thread rather than holding its
                // only database connection for the length of it, so the answer
                // belongs to a later request.
                println!("\nIntegrity  checking in the background — run this again for the result");
            } else {
                println!("\nIntegrity  not checked (pass --deep)");
            }
            Ok(())
        }
        CtlResponse::Error { message, kind } => bail!("{}", cli_error(kind, &message)),
        other => bail!("unexpected response: {other:?}"),
    }
}

#[cfg(test)]
mod tests {
    use pdfs_core::control::{AdmissionLoad, DbWriterSite, EffectIntent};

    use super::{admission_line, db_writer_line, effect_line};

    #[test]
    fn a_db_writer_line_says_who_held_the_connection() {
        let site = DbWriterSite {
            site: "ops.rs:629".into(),
            count: 120,
            waited_ms: 4_000,
            longest_wait_ms: 1_200,
            held_ms: 2_500,
            longest_hold_ms: 80,
            holding_ms: None,
        };
        assert_eq!(
            db_writer_line(&site),
            "ops.rs:629: 120 times, held 2s in total, 80ms at most; waited 4s, 1s at most"
        );
        let holding = DbWriterSite {
            holding_ms: Some(19_000),
            ..site
        };
        assert!(db_writer_line(&holding).ends_with(" (holding it for 19s)"));
    }

    #[test]
    fn an_effect_line_says_what_waits_and_why() {
        let intent = EffectIntent {
            folder_id: 3,
            rel_path: "docs/a.txt".into(),
            kind: "upload".into(),
            state: "retry".into(),
            attempts: 2,
            age_secs: 300,
            last_error: Some("timed out".into()),
        };
        assert_eq!(
            effect_line(&intent),
            "folder 3 upload docs/a.txt: retry, sent 2 times, 5m0s ago (timed out)"
        );
        let sent = EffectIntent {
            state: "issued".into(),
            attempts: 1,
            last_error: None,
            ..intent
        };
        assert_eq!(
            effect_line(&sent),
            "folder 3 upload docs/a.txt: issued, sent 1 time, 5m0s ago"
        );
    }

    #[test]
    fn an_admission_line_says_who_waits_and_for_how_long() {
        let load = AdmissionLoad {
            class: "mirror".into(),
            running: 8,
            waiting: 3,
            oldest_wait_ms: Some(2_400),
            admitted: 120,
            waited_ms: 14_000,
            longest_wait_ms: 950,
        };
        assert_eq!(
            admission_line(&load),
            "mirror: 8 running, 3 waiting (oldest 2s); 120 admitted, waited 14s in total, 950ms at most"
        );
        let idle = AdmissionLoad {
            oldest_wait_ms: None,
            waiting: 0,
            running: 0,
            ..load
        };
        assert_eq!(
            admission_line(&idle),
            "mirror: 0 running, 0 waiting; 120 admitted, waited 14s in total, 950ms at most"
        );
    }
}
