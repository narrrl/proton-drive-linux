//! The client side of the control channel on Windows: the host listens on a
//! named pipe ([`crate::config::AppDirs::control_socket`] names it), and a
//! round-trip is the same JSON line each way as over the Unix socket.
//!
//! A pipe opened as a file has no read timeout, so the round-trip runs on a
//! thread of its own and the caller waits for it only as long as it may.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::{Request, Response};
use crate::error::{Error, Result};

/// `ERROR_PIPE_BUSY`: every instance of the pipe is taken.
const PIPE_BUSY: i32 = 231;

/// How long a busy pipe is tried again before the host counts as stuck.
const BUSY_FOR: Duration = Duration::from_secs(2);

fn open(pipe: &Path) -> std::io::Result<std::fs::File> {
    let since = Instant::now();
    loop {
        match std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(pipe)
        {
            Err(e) if e.raw_os_error() == Some(PIPE_BUSY) && since.elapsed() < BUSY_FOR => {
                std::thread::sleep(Duration::from_millis(20));
            }
            other => return other,
        }
    }
}

fn round_trip(pipe: &Path, line: &[u8]) -> Result<Response> {
    let mut stream = open(pipe)?;
    stream.write_all(line)?;
    stream.flush()?;
    let mut reader = BufReader::new(stream);
    let mut resp = String::new();
    reader.read_line(&mut resp)?;
    Ok(serde_json::from_str(resp.trim())?)
}

/// Send one [`Request`] to the host listening on `pipe` and read its
/// [`Response`]; as on Unix.
pub fn send(pipe: &Path, req: &Request) -> Result<Response> {
    send_with_timeout(pipe, req, req.read_timeout())
}

/// [`send`] with a caller-chosen limit on how long the host may take.
pub fn send_with_timeout(pipe: &Path, req: &Request, timeout: Duration) -> Result<Response> {
    let mut line = serde_json::to_vec(req)?;
    line.push(b'\n');
    let pipe = pipe.to_path_buf();
    let (done, answer) = mpsc::sync_channel(1);
    std::thread::Builder::new()
        .name("control-pipe".into())
        .spawn(move || {
            let _ = done.send(round_trip(&pipe, &line));
        })?;
    match answer.recv_timeout(timeout) {
        Ok(result) => result,
        Err(_) => Err(Error::Io(std::io::Error::new(
            std::io::ErrorKind::TimedOut,
            "the host did not answer in time",
        ))),
    }
}
