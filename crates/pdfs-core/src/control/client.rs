//! The client side of the control socket: send one request, or follow the
//! daemon's events, over the Unix socket. Windows has `pipe.rs`.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use super::{Event, Feed, POLL_READ_TIMEOUT, Request, Response};
use crate::error::Result;

/// Cap on the *write* half of a round-trip. A crashed daemon can leave its
/// listening socket in the kernel (e.g. as a `<defunct>` zombie): `connect`
/// then succeeds but no one ever replies. A short write bound trips fast when
/// the daemon is wedged before it has read anything.
const WRITE_TIMEOUT: Duration = Duration::from_secs(2);

/// How long [`Subscription::next_event`] waits for a line before it gives the
/// daemon up as stuck: a few missed heartbeats.
const SUBSCRIBE_READ_TIMEOUT: Duration = Duration::from_secs(25);

/// Send one [`Request`] to the daemon listening on `socket` and read its
/// [`Response`]. Returns a crate [`crate::Error`] if no daemon is listening, and
/// one for which [`crate::Error::is_timeout`] holds if the daemon took longer
/// than [`Request::read_timeout`] to answer. A request that
/// [moves a whole file](Request::moves_a_whole_file) is waited for as long as
/// the daemon answers others.
///
/// Shared by the CLI and GUI so both speak the wire format identically.
pub fn send(socket: &Path, req: &Request) -> Result<Response> {
    send_within(socket, req, req.read_timeout(), POLL_READ_TIMEOUT)
}

/// [`send`] with its two limits: `limit` on the answer, and `probe` on the
/// question whether the daemon is still there.
pub(super) fn send_within(
    socket: &Path,
    req: &Request,
    limit: Duration,
    probe: Duration,
) -> Result<Response> {
    round_trip(socket, req, limit, || {
        req.moves_a_whole_file() && send_with_timeout(socket, &Request::Diagnostics, probe).is_ok()
    })
}

/// [`send`] with a caller-chosen limit on how long the daemon may take to
/// answer, which also bounds the write. For a caller that must never keep a
/// person waiting, such as shell completion, where a slow answer is worth less
/// than none.
pub fn send_with_timeout(socket: &Path, req: &Request, timeout: Duration) -> Result<Response> {
    round_trip(socket, req, timeout, || false)
}

/// One request and its answer. Each time `timeout` passes without one,
/// `keep_waiting` decides whether to wait as long again.
fn round_trip(
    socket: &Path,
    req: &Request,
    timeout: Duration,
    keep_waiting: impl Fn() -> bool,
) -> Result<Response> {
    let mut stream = UnixStream::connect(socket)?;
    stream.set_read_timeout(Some(timeout))?;
    stream.set_write_timeout(Some(timeout.min(WRITE_TIMEOUT)))?;
    let mut line = serde_json::to_vec(req)?;
    line.push(b'\n');
    stream.write_all(&line)?;
    stream.flush()?;
    let mut reader = BufReader::new(stream);
    // Bytes, since what arrived before a timeout stays in the buffer.
    let mut resp = Vec::new();
    while let Err(e) = reader.read_until(b'\n', &mut resp) {
        let e = crate::Error::Io(e);
        if !(e.is_timeout() && keep_waiting()) {
            return Err(e);
        }
    }
    Ok(serde_json::from_slice(resp.trim_ascii())?)
}

/// An open [`Request::Subscribe`] connection. See [`subscribe`].
pub struct Subscription {
    reader: BufReader<UnixStream>,
    line: String,
}

/// Start following the daemon listening on `socket`. Fails if no daemon is
/// listening. A daemon too old to know [`Request::Subscribe`] answers it with an
/// error, which the first [`Subscription::next_event`] returns as
/// [`crate::Error::Other`].
pub fn subscribe(socket: &Path) -> Result<Subscription> {
    let mut stream = UnixStream::connect(socket)?;
    stream.set_read_timeout(Some(SUBSCRIBE_READ_TIMEOUT))?;
    stream.set_write_timeout(Some(WRITE_TIMEOUT))?;
    let mut line = serde_json::to_vec(&Request::Subscribe)?;
    line.push(b'\n');
    stream.write_all(&line)?;
    stream.flush()?;
    Ok(Subscription {
        reader: BufReader::new(stream),
        line: String::new(),
    })
}

impl Subscription {
    /// Wait for the next event. `Ok(None)` means the daemon closed the
    /// connection; a timeout means it went [`SUBSCRIBE_READ_TIMEOUT`] without
    /// even a heartbeat. A line from a newer daemon that this client cannot
    /// read is skipped rather than ending the subscription.
    pub fn next_event(&mut self) -> Result<Option<Event>> {
        loop {
            self.line.clear();
            if self.reader.read_line(&mut self.line)? == 0 {
                return Ok(None);
            }
            let line = self.line.trim();
            if let Ok(event) = serde_json::from_str::<Event>(line) {
                return Ok(Some(event));
            }
            if let Ok(Response::Error { message, .. }) = serde_json::from_str::<Response>(line) {
                return Err(crate::Error::Other(message));
            }
        }
    }
}

/// How often [`follow`] polls a daemon that cannot push events.
const LEGACY_POLL: Duration = Duration::from_secs(3);

/// The longest [`follow`] waits between attempts to reach a daemon.
const RECONNECT_MAX: Duration = Duration::from_secs(5);

/// Follow the daemon on `socket` for as long as `on` returns true, across
/// daemon restarts. Blocks, so run it on a thread of its own.
///
/// A daemon that predates [`Request::Subscribe`] (still running after an
/// upgrade, until its service restarts) is polled for its status and transfers
/// instead, so a front-end sees the same events either way, only later.
pub fn follow(socket: &Path, mut on: impl FnMut(Feed) -> bool) {
    let mut connected = false;
    let mut backoff = Duration::from_secs(1);
    loop {
        let ended = match subscribe(socket) {
            Ok(mut subscription) => {
                let mut first = true;
                loop {
                    match subscription.next_event() {
                        Ok(Some(event)) => {
                            if first {
                                first = false;
                                connected = true;
                                backoff = Duration::from_secs(1);
                                if !on(Feed::Connected) {
                                    return;
                                }
                            }
                            if !on(Feed::Event(event)) {
                                return;
                            }
                        }
                        Ok(None) => break Ok(()),
                        Err(e) => break Err(e),
                    }
                }
            }
            Err(e) => Err(e),
        };
        if let Err(crate::Error::Other(_)) = ended {
            if !connected {
                connected = true;
                if !on(Feed::Connected) {
                    return;
                }
            }
            if !poll_legacy(socket, &mut on) {
                return;
            }
            std::thread::sleep(LEGACY_POLL);
            continue;
        }
        if connected {
            connected = false;
            if !on(Feed::Disconnected) {
                return;
            }
        }
        std::thread::sleep(backoff);
        backoff = (backoff * 2).min(RECONNECT_MAX);
    }
}

/// One round of [`follow`]'s fallback: the status and transfers a subscription
/// would have pushed. Returns what `on` returned.
fn poll_legacy(socket: &Path, on: &mut impl FnMut(Feed) -> bool) -> bool {
    match send(socket, &Request::Status) {
        Ok(status @ Response::Status { .. }) => {
            if !on(Feed::Event(Event::Status(Box::new(status)))) {
                return false;
            }
        }
        _ => return true,
    }
    if let Ok(Response::Transfers { items, jobs }) = send(socket, &Request::GetQueueStatus) {
        return on(Feed::Event(Event::Transfers { items, jobs }));
    }
    true
}
