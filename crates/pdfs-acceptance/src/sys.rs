//! Thin wrappers over the system calls the contract needs and std does not offer.
//!
//! Each returns `io::Result` with the raw errno, because the contract is about
//! which errno a refusal carries.

use std::ffi::CString;
use std::fs::File;
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

pub const RENAME_NOREPLACE: u32 = 1;
pub const RENAME_EXCHANGE: u32 = 2;
pub const FALLOC_FL_KEEP_SIZE: i32 = 0x01;
pub const FALLOC_FL_PUNCH_HOLE: i32 = 0x02;

fn cpath(path: &Path) -> io::Result<CString> {
    CString::new(path.as_os_str().as_bytes())
        .map_err(|_| io::Error::from_raw_os_error(libc::EINVAL))
}

fn check(result: libc::c_int) -> io::Result<()> {
    if result == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

fn check_len(result: isize) -> io::Result<usize> {
    if result < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(result as usize)
    }
}

/// `open(2)` with raw flags and mode.
pub fn open(path: &Path, flags: i32, mode: u32) -> io::Result<File> {
    let c = cpath(path)?;
    // SAFETY: the path is NUL-terminated; the new fd is owned by the File.
    let fd = unsafe { libc::open(c.as_ptr(), flags | libc::O_CLOEXEC, mode) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `fd` was just opened and nothing else owns it.
    Ok(unsafe { <File as std::os::fd::FromRawFd>::from_raw_fd(fd) })
}

pub fn renameat2(old: &Path, new: &Path, flags: u32) -> io::Result<()> {
    let (old, new) = (cpath(old)?, cpath(new)?);
    // SAFETY: both paths are NUL-terminated and outlive the call.
    check(unsafe {
        libc::renameat2(
            libc::AT_FDCWD,
            old.as_ptr(),
            libc::AT_FDCWD,
            new.as_ptr(),
            flags,
        )
    })
}

pub fn fallocate(file: &File, mode: i32, offset: i64, len: i64) -> io::Result<()> {
    // SAFETY: a plain call on an owned fd.
    check(unsafe { libc::fallocate(file.as_raw_fd(), mode, offset, len) })
}

pub fn posix_fallocate(file: &File, offset: i64, len: i64) -> io::Result<()> {
    // SAFETY: a plain call on an owned fd. It returns the errno, not -1.
    match unsafe { libc::posix_fallocate(file.as_raw_fd(), offset, len) } {
        0 => Ok(()),
        code => Err(io::Error::from_raw_os_error(code)),
    }
}

pub fn fdatasync(file: &File) -> io::Result<()> {
    file.sync_data()
}

pub fn lseek(file: &File, offset: i64, whence: i32) -> io::Result<i64> {
    // SAFETY: a plain call on an owned fd.
    let result = unsafe { libc::lseek(file.as_raw_fd(), offset, whence) };
    if result < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(result)
    }
}

pub fn pwritev(file: &File, chunks: &[&[u8]], offset: i64) -> io::Result<usize> {
    let iov: Vec<libc::iovec> = chunks
        .iter()
        .map(|chunk| libc::iovec {
            iov_base: chunk.as_ptr() as *mut _,
            iov_len: chunk.len(),
        })
        .collect();
    // SAFETY: every iovec points into a live slice.
    check_len(unsafe { libc::pwritev(file.as_raw_fd(), iov.as_ptr(), iov.len() as i32, offset) })
}

pub fn preadv(file: &File, chunks: &mut [&mut [u8]], offset: i64) -> io::Result<usize> {
    let iov: Vec<libc::iovec> = chunks
        .iter_mut()
        .map(|chunk| libc::iovec {
            iov_base: chunk.as_mut_ptr().cast(),
            iov_len: chunk.len(),
        })
        .collect();
    // SAFETY: every iovec points into a live, writable slice.
    check_len(unsafe { libc::preadv(file.as_raw_fd(), iov.as_ptr(), iov.len() as i32, offset) })
}

pub fn sendfile(out: &File, input: &File, offset: &mut i64, count: usize) -> io::Result<usize> {
    // SAFETY: a plain call on owned fds; `offset` is a live i64.
    check_len(unsafe { libc::sendfile(out.as_raw_fd(), input.as_raw_fd(), offset, count) })
}

/// `copy_file_range` at explicit offsets; neither file's position moves.
pub fn copy_file_range(
    input: &File,
    offset_in: u64,
    out: &File,
    offset_out: u64,
    count: usize,
) -> io::Result<usize> {
    let mut a = offset_in as i64;
    let mut b = offset_out as i64;
    // SAFETY: plain call on owned fds with live offsets.
    check_len(unsafe {
        libc::copy_file_range(input.as_raw_fd(), &mut a, out.as_raw_fd(), &mut b, count, 0)
    })
}

/// `copy_file_range` from both files' positions, as `os.copy_file_range` does
/// without offsets.
pub fn copy_file_range_at_position(input: &File, out: &File, count: usize) -> io::Result<usize> {
    // SAFETY: null offsets mean "use and move the file positions".
    check_len(unsafe {
        libc::copy_file_range(
            input.as_raw_fd(),
            std::ptr::null_mut(),
            out.as_raw_fd(),
            std::ptr::null_mut(),
            count,
            0,
        )
    })
}

pub fn getxattr(path: &Path, name: &str) -> io::Result<Vec<u8>> {
    let size = getxattr_into(path, name, 0)?.1;
    let (data, _) = getxattr_into(path, name, size.max(1))?;
    Ok(data)
}

/// `getxattr` into a buffer of exactly `size` bytes: `size` 0 asks for the
/// length. Returns the bytes and the length the call reported.
pub fn getxattr_into(path: &Path, name: &str, size: usize) -> io::Result<(Vec<u8>, usize)> {
    let (c, n) = (
        cpath(path)?,
        CString::new(name).expect("attribute names have no NUL"),
    );
    let mut buffer = vec![0u8; size];
    // SAFETY: the buffer is `size` bytes long, or null when `size` is 0.
    let len = check_len(unsafe {
        libc::getxattr(
            c.as_ptr(),
            n.as_ptr(),
            if size == 0 {
                std::ptr::null_mut()
            } else {
                buffer.as_mut_ptr().cast()
            },
            size,
        )
    })?;
    buffer.truncate(len.min(size));
    Ok((buffer, len))
}

pub fn setxattr(path: &Path, name: &str, value: &[u8]) -> io::Result<()> {
    let (c, n) = (
        cpath(path)?,
        CString::new(name).expect("attribute names have no NUL"),
    );
    // SAFETY: the value slice outlives the call.
    check(unsafe {
        libc::setxattr(
            c.as_ptr(),
            n.as_ptr(),
            value.as_ptr().cast(),
            value.len(),
            0,
        )
    })
}

pub fn listxattr(path: &Path) -> io::Result<Vec<String>> {
    let c = cpath(path)?;
    // SAFETY: a null buffer asks for the size.
    let size = check_len(unsafe { libc::listxattr(c.as_ptr(), std::ptr::null_mut(), 0) })?;
    if size == 0 {
        return Ok(Vec::new());
    }
    let mut buffer = vec![0u8; size];
    // SAFETY: the buffer is `size` bytes long.
    let len = check_len(unsafe { libc::listxattr(c.as_ptr(), buffer.as_mut_ptr().cast(), size) })?;
    Ok(buffer[..len]
        .split(|b| *b == 0)
        .filter(|name| !name.is_empty())
        .map(|name| String::from_utf8_lossy(name).into_owned())
        .collect())
}

pub fn mkfifo(path: &Path, mode: u32) -> io::Result<()> {
    let c = cpath(path)?;
    // SAFETY: the path is NUL-terminated.
    check(unsafe { libc::mkfifo(c.as_ptr(), mode) })
}

pub fn mknod(path: &Path, mode: u32, dev: u64) -> io::Result<()> {
    let c = cpath(path)?;
    // SAFETY: the path is NUL-terminated.
    check(unsafe { libc::mknod(c.as_ptr(), mode, dev) })
}

pub fn flock(file: &File, operation: i32) -> io::Result<()> {
    // SAFETY: a plain call on an owned fd.
    check(unsafe { libc::flock(file.as_raw_fd(), operation) })
}

/// A POSIX record lock over the whole file: `F_SETLK` with `kind`
/// (`F_WRLCK`, `F_RDLCK` or `F_UNLCK`).
pub fn posix_lock(file: &File, kind: i32) -> io::Result<()> {
    // SAFETY: a zeroed flock is a valid "whole file from offset 0" request.
    let mut lock: libc::flock = unsafe { std::mem::zeroed() };
    lock.l_type = kind as i16;
    lock.l_whence = libc::SEEK_SET as i16;
    // SAFETY: `lock` lives across the call.
    check(unsafe { libc::fcntl(file.as_raw_fd(), libc::F_SETLK, &lock) })
}

pub struct StatFs {
    pub bsize: u64,
    pub blocks: u64,
    pub bavail: u64,
    pub namemax: u64,
}

pub fn statvfs(path: &Path) -> io::Result<StatFs> {
    let c = cpath(path)?;
    // SAFETY: a zeroed statvfs is valid output space.
    let mut out: libc::statvfs = unsafe { std::mem::zeroed() };
    check(unsafe { libc::statvfs(c.as_ptr(), &mut out) })?;
    Ok(StatFs {
        bsize: out.f_bsize,
        blocks: out.f_blocks,
        bavail: out.f_bavail,
        namemax: out.f_namemax,
    })
}

/// A shared, writable mapping of the first `len` bytes of `file`.
pub struct Mapping {
    ptr: *mut u8,
    len: usize,
}

impl Mapping {
    pub fn shared(file: &File, len: usize) -> io::Result<Self> {
        // SAFETY: a fresh mapping of an owned fd; unmapped on drop.
        let ptr = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                len,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_SHARED,
                file.as_raw_fd(),
                0,
            )
        };
        if ptr == libc::MAP_FAILED {
            return Err(io::Error::last_os_error());
        }
        Ok(Self {
            ptr: ptr.cast(),
            len,
        })
    }

    pub fn as_mut(&mut self) -> &mut [u8] {
        // SAFETY: the mapping is `len` bytes and lives as long as `self`.
        unsafe { std::slice::from_raw_parts_mut(self.ptr, self.len) }
    }

    pub fn flush(&self) -> io::Result<()> {
        // SAFETY: the range is exactly the mapping.
        check(unsafe { libc::msync(self.ptr.cast(), self.len, libc::MS_SYNC) })
    }
}

impl Drop for Mapping {
    fn drop(&mut self) {
        // SAFETY: the range is exactly the mapping, unmapped once.
        unsafe {
            libc::munmap(self.ptr.cast(), self.len);
        }
    }
}

/// Whether `path` is a mount point: its device differs from its parent's.
pub fn is_mount(path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return false;
    };
    let parent = path.join("..");
    let Ok(up) = std::fs::metadata(&parent) else {
        return false;
    };
    meta.dev() != up.dev() || meta.ino() == up.ino()
}
