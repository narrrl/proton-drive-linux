//! Assertions, deterministic content and small filesystem helpers the cases share.

use std::fs::File;
use std::io::{self, Read, Write};
use std::os::unix::fs::{FileExt, OpenOptionsExt};
use std::path::Path;

use anyhow::{Result, bail};
use sha2::{Digest, Sha256};

pub const MIB: usize = 1024 * 1024;
/// Drive stores content in blocks of this size; the edges of one are where an
/// off-by-one in the upload or the read path shows.
pub const BLOCK: usize = 4 * MIB;

/// Fail the case with a message when `cond` does not hold.
#[macro_export]
macro_rules! check {
    ($cond:expr, $($fmt:tt)+) => {
        if !$cond {
            ::anyhow::bail!($($fmt)+);
        }
    };
}

/// A system call or I/O step, with the call and the source line in its error.
///
/// A bare `EIO` from a case with forty filesystem calls says nothing about
/// which one the mount refused.
#[macro_export]
macro_rules! sys {
    ($e:expr) => {
        ::anyhow::Context::with_context($e, || {
            format!("{} (at {}:{})", stringify!($e), file!(), line!())
        })
    };
}

/// The errno an I/O error carries, if any.
pub fn errno_of(error: &anyhow::Error) -> Option<i32> {
    error
        .chain()
        .find_map(|cause| cause.downcast_ref::<io::Error>())
        .and_then(io::Error::raw_os_error)
}

/// The symbolic name of an errno, such as `ENOENT`.
pub fn errno_name(code: i32) -> String {
    let name = match code {
        libc::EPERM => "EPERM",
        libc::ENOENT => "ENOENT",
        libc::EIO => "EIO",
        libc::ENXIO => "ENXIO",
        libc::EBADF => "EBADF",
        libc::EAGAIN => "EAGAIN",
        libc::EACCES => "EACCES",
        libc::EBUSY => "EBUSY",
        libc::EEXIST => "EEXIST",
        libc::EXDEV => "EXDEV",
        libc::ENODEV => "ENODEV",
        libc::ENOTDIR => "ENOTDIR",
        libc::EISDIR => "EISDIR",
        libc::EINVAL => "EINVAL",
        libc::EFBIG => "EFBIG",
        libc::ENOSPC => "ENOSPC",
        libc::ESPIPE => "ESPIPE",
        libc::EROFS => "EROFS",
        libc::EMLINK => "EMLINK",
        libc::ERANGE => "ERANGE",
        libc::ENAMETOOLONG => "ENAMETOOLONG",
        libc::ENOSYS => "ENOSYS",
        libc::ENOTEMPTY => "ENOTEMPTY",
        libc::ENODATA => "ENODATA",
        libc::ENOTTY => "ENOTTY",
        libc::EOPNOTSUPP => "EOPNOTSUPP",
        libc::ENOLCK => "ENOLCK",
        libc::ETIMEDOUT => "ETIMEDOUT",
        libc::ENOTCONN => "ENOTCONN",
        _ => return code.to_string(),
    };
    name.to_owned()
}

/// Errnos that mean "this filesystem does not offer that", as opposed to EIO
/// or a hang, which mean something is broken.
pub const CLEAN_UNSUPPORTED: &[i32] = &[
    libc::EPERM,
    libc::ENOSYS,
    libc::EOPNOTSUPP,
    libc::EACCES,
    libc::EINVAL,
    libc::ENOTTY,
];

/// `CLEAN_UNSUPPORTED` plus `extra`.
pub fn clean_and(extra: &[i32]) -> Vec<i32> {
    CLEAN_UNSUPPORTED.iter().chain(extra).copied().collect()
}

/// Demand that `operation` fails with one of `expected`.
pub fn expect_errno<T>(
    expected: &[i32],
    operation: impl FnOnce() -> io::Result<T>,
    description: &str,
) -> Result<()> {
    match operation() {
        Ok(_) => bail!("{description}: unexpectedly succeeded"),
        Err(error) => {
            let code = error.raw_os_error().unwrap_or(0);
            check!(
                expected.contains(&code),
                "{description}: {}, expected {}",
                errno_name(code),
                expected
                    .iter()
                    .map(|c| errno_name(*c))
                    .collect::<Vec<_>>()
                    .join(" or ")
            );
            Ok(())
        }
    }
}

/// Assert byte equality with a report that is actually diagnosable.
///
/// "wrong bytes" is useless in a log: a truncated upload, a zero-filled gap
/// and a wholly different revision all produce it. Say which one it was.
pub fn check_bytes(actual: &[u8], expected: &[u8], message: &str) -> Result<()> {
    if actual == expected {
        return Ok(());
    }
    let mut detail = format!(
        "{message}: got {} bytes, expected {}",
        actual.len(),
        expected.len()
    );
    if actual.len() == expected.len() {
        let offset = actual
            .iter()
            .zip(expected)
            .position(|(a, b)| a != b)
            .unwrap_or(0);
        let mut end = offset;
        while end < actual.len() && actual[end] != expected[end] {
            end += 1;
        }
        let zeros = actual[offset..end].iter().all(|b| *b == 0);
        let show = |bytes: &[u8]| {
            String::from_utf8_lossy(&bytes[offset..(offset + 16).min(bytes.len())]).into_owned()
        };
        detail += &format!(
            "; first difference at {offset} ({} bytes{}); got {:?} expected {:?}",
            end - offset,
            if zeros { ", all zero" } else { "" },
            show(actual),
            show(expected)
        );
    } else if expected.starts_with(actual) {
        detail += "; got a truncated prefix of the expected content";
    } else if actual.starts_with(expected) {
        detail += "; got the expected content plus trailing data";
    }
    bail!(detail)
}

/// A file's whole content, read unbuffered.
pub fn read(path: &Path) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    File::open(path)
        .and_then(|mut file| file.read_to_end(&mut data))
        .map_err(|error| anyhow::Error::new(error).context(format!("read {}", path.display())))?;
    Ok(data)
}

/// Like [`read`], but an `io::Result` for callers that probe.
pub fn read_io(path: &Path) -> io::Result<Vec<u8>> {
    let mut data = Vec::new();
    File::open(path)?.read_to_end(&mut data)?;
    Ok(data)
}

/// Write `data` to a new or truncated file and fsync it.
pub fn write_durable(path: &Path, data: &[u8]) -> Result<()> {
    let result = (|| {
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .mode(0o600)
            .open(path)?;
        file.write_all(data)?;
        file.sync_all()
    })();
    result.map_err(|error| anyhow::Error::new(error).context(format!("write {}", path.display())))
}

/// Write `data` at `offset` until all of it is written.
pub fn pwrite_all(file: &File, data: &[u8], offset: u64) -> io::Result<()> {
    file.write_all_at(data, offset)
}

/// Read up to `len` bytes at `offset`; shorter only at the end of the file.
pub fn pread(file: &File, len: usize, offset: u64) -> io::Result<Vec<u8>> {
    let mut buffer = vec![0; len];
    let mut filled = 0;
    while filled < len {
        let count = file.read_at(&mut buffer[filled..], offset + filled as u64)?;
        if count == 0 {
            break;
        }
        filled += count;
    }
    buffer.truncate(filled);
    Ok(buffer)
}

/// Deterministic bytes that differ at every offset, so a shift cannot hide.
pub fn pattern(size: usize, seed: &str) -> Vec<u8> {
    let key = Sha256::digest(seed.as_bytes());
    let mut out = Vec::with_capacity(size + 32);
    let mut counter: u64 = 0;
    while out.len() < size {
        let mut hasher = Sha256::new();
        hasher.update(key);
        hasher.update(counter.to_le_bytes());
        out.extend_from_slice(&hasher.finalize());
        counter += 1;
    }
    out.truncate(size);
    out
}

/// Fresh random bytes from the kernel.
pub fn random_bytes(size: usize) -> Vec<u8> {
    let mut out = vec![0u8; size];
    let mut filled = 0;
    while filled < size {
        // SAFETY: the pointer and length name the unfilled tail of `out`.
        let count = unsafe { libc::getrandom(out[filled..].as_mut_ptr().cast(), size - filled, 0) };
        if count > 0 {
            filled += count as usize;
        }
    }
    out
}

/// A random lowercase hex string of `len` characters, like a uuid's hex.
pub fn hex_id(len: usize) -> String {
    hex(&random_bytes(len.div_ceil(2)))[..len].to_owned()
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn sha256_hex(data: &[u8]) -> String {
    hex(&Sha256::digest(data))
}

/// `1.23s`, `4m05s` or `1h08m`.
pub fn duration(seconds: f64) -> String {
    if seconds < 60.0 {
        return format!("{seconds:.2}s");
    }
    let total = seconds.round() as u64;
    let (minutes, rest) = (total / 60, total % 60);
    if minutes < 60 {
        return format!("{minutes}m{rest:02}s");
    }
    format!("{}h{:02}m", minutes / 60, minutes % 60)
}

/// `1 queued op`, `2 queued ops`.
pub fn plural(count: usize, noun: &str) -> String {
    if count == 1 {
        format!("{count} {noun}")
    } else {
        format!("{count} {noun}s")
    }
}

/// Seconds since the epoch.
pub fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pattern_is_the_same_for_the_same_seed_and_differs_by_seed() {
        assert_eq!(pattern(1000, "a"), pattern(1000, "a"));
        assert_ne!(pattern(1000, "a"), pattern(1000, "b"));
        assert_eq!(pattern(33, "a")[..], pattern(1000, "a")[..33]);
    }

    #[test]
    fn a_byte_mismatch_says_where_and_how() {
        let error = check_bytes(b"abc\0\0f", b"abcdef", "x")
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("first difference at 3 (2 bytes, all zero)"),
            "{error}"
        );
        let error = check_bytes(b"ab", b"abcdef", "x").unwrap_err().to_string();
        assert!(error.contains("truncated prefix"), "{error}");
        assert!(check_bytes(b"same", b"same", "x").is_ok());
    }

    #[test]
    fn durations_read_like_the_python_runner_printed_them() {
        assert_eq!(duration(0.5), "0.50s");
        assert_eq!(duration(191.0), "3m11s");
        assert_eq!(duration(4080.0), "1h08m");
    }
}
