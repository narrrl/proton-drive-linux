//! A secret held in the Linux kernel keyring, for as long as the user is logged in.
//!
//! This is where the key passphrases of a two-password account live by default:
//! the mailbox password is never stored, and the secrets derived from it are
//! kept in kernel memory — not on disk, not in the Secret Service — and vanish
//! when the user's last session ends or the machine reboots. Both the daemon and
//! `pdfs unlock` reach the same entry because it hangs off the *user* keyring.
//! It is also where session tokens wait while the Secret Service refuses them
//! ([`UNSAVED_TOKENS`]), so they outlive the process that holds them.
//!
//! Kernel keys are not paged to swap, are invisible to other users, and are
//! wiped by [`clear`] (`KEYCTL_REVOKE`), which makes them a better home than a
//! process's heap. Processes of the same user can still read them, exactly as
//! they could ptrace the daemon: this protects against disk, backup and other
//! users, not against code already running as you.
//!
//! The keyring may be unavailable (a container, a kernel built without
//! `CONFIG_KEYS`); every operation then reports it as an error and the caller
//! falls back to asking again, never to storing the secret somewhere weaker.

#[cfg(target_os = "linux")]
use std::ffi::CString;
use std::io;

use zeroize::Zeroizing;

/// One secret in the user keyring, by its description. Descriptions are
/// namespaced so they cannot collide with another program's keys, and carry
/// the [`crate::config::instance`] so a second instance keeps its own.
pub struct Key {
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    name: &'static str,
}

/// The account's key passphrases (see the module docs).
#[cfg(not(test))]
pub const PASSPHRASES: Key = Key {
    name: "pdfs:key-passphrases",
};
/// Tests must never touch a real unlock.
#[cfg(test)]
pub const PASSPHRASES: Key = Key {
    name: "pdfs:key-passphrases:test",
};

/// Session tokens the Secret Service refused to store, until it takes them.
/// A refresh token held only in a process's memory dies with the process.
#[cfg(not(test))]
pub const UNSAVED_TOKENS: Key = Key {
    name: "pdfs:unsaved-tokens",
};
#[cfg(test)]
pub const UNSAVED_TOKENS: Key = Key {
    name: "pdfs:unsaved-tokens:test",
};

#[cfg(target_os = "linux")]
const KEY_TYPE: &[u8] = b"user\0";

#[cfg(target_os = "linux")]
const KEY_SPEC_USER_KEYRING: i32 = -4;
#[cfg(target_os = "linux")]
const KEYCTL_REVOKE: libc::c_long = 3;
#[cfg(target_os = "linux")]
const KEYCTL_SETPERM: libc::c_long = 5;
#[cfg(target_os = "linux")]
const KEYCTL_SEARCH: libc::c_long = 10;
#[cfg(target_os = "linux")]
const KEYCTL_READ: libc::c_long = 11;

/// Possessor and owner may view, read, write, search, link and set attributes;
/// group and others get nothing.
///
/// A new key's default grants the owner only *view*, and read access to the
/// possessor. A process possesses the user keyring only when its session
/// keyring links to it, which a systemd user service or a container does not
/// guarantee — so with the default, the daemon could store a key it then
/// cannot read back. The owner is the same user that could ptrace the daemon
/// anyway, so granting it read access gives up nothing.
#[cfg(target_os = "linux")]
const PERM_OWNER_AND_POSSESSOR: u32 = 0x3f3f_0000;

#[cfg(target_os = "linux")]
fn last_error<T>() -> io::Result<T> {
    Err(io::Error::last_os_error())
}

#[cfg(target_os = "linux")]
fn find(description: &std::ffi::CStr) -> io::Result<Option<libc::c_long>> {
    // SAFETY: both strings are NUL-terminated and outlive the call.
    let id = unsafe {
        libc::syscall(
            libc::SYS_keyctl,
            KEYCTL_SEARCH,
            KEY_SPEC_USER_KEYRING,
            KEY_TYPE.as_ptr(),
            description.as_ptr(),
            0,
        )
    };
    if id >= 0 {
        return Ok(Some(id));
    }
    let err = io::Error::last_os_error();
    match err.raw_os_error() {
        // ENOKEY: not stored. EKEYREVOKED/EKEYEXPIRED: stored once, now gone.
        Some(libc::ENOKEY | libc::EKEYREVOKED | libc::EKEYEXPIRED) => Ok(None),
        _ => Err(err),
    }
}

/// Stop this process from being core-dumped or ptraced by an unprivileged
/// process of the same user, so the secrets in its memory stay out of crash
/// reports. Call once at start of a long-lived process that holds them.
#[cfg(target_os = "linux")]
pub fn forbid_dumps() {
    // SAFETY: `PR_SET_DUMPABLE` takes plain integers and only affects this process.
    let rc = unsafe { libc::prctl(libc::PR_SET_DUMPABLE, 0, 0, 0, 0) };
    if rc != 0 {
        tracing::warn!(error = %io::Error::last_os_error(), "could not mark the process non-dumpable");
    }
}

/// Keep this process's memory out of core dumps, without [`forbid_dumps`]'s
/// other effect: a non-dumpable process's `/proc` entries belong to root, so the
/// desktop portals cannot tell which app is asking. For the app, which needs
/// them. systemd-coredump honours the limit too and then stores no core.
#[cfg(target_os = "linux")]
pub fn forbid_core_files() {
    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // Only the soft limit, so a program the app starts can raise its own again.
    // SAFETY: both calls only access the plain struct, which outlives them.
    let failed = unsafe {
        libc::getrlimit(libc::RLIMIT_CORE, &mut limit) != 0 || {
            limit.rlim_cur = 0;
            libc::setrlimit(libc::RLIMIT_CORE, &limit) != 0
        }
    };
    if failed {
        tracing::warn!(error = %io::Error::last_os_error(), "could not turn core dumps off");
    }
}

#[cfg(target_os = "linux")]
impl Key {
    /// The key's description: its name, suffixed with the instance when one
    /// is set.
    fn description(&self) -> CString {
        CString::new(crate::config::instance_suffixed(self.name, ':'))
            .expect("key names and instance names hold no NUL")
    }

    /// Store `secret`, replacing any earlier one.
    pub fn store(&self, secret: &[u8]) -> io::Result<()> {
        // SAFETY: strings are NUL-terminated; the payload pointer/length pair
        // describes `secret`, which outlives the call.
        let description = self.description();
        let id = unsafe {
            libc::syscall(
                libc::SYS_add_key,
                KEY_TYPE.as_ptr(),
                description.as_ptr(),
                secret.as_ptr(),
                secret.len(),
                KEY_SPEC_USER_KEYRING,
            )
        };
        if id < 0 {
            return last_error();
        }
        // SAFETY: plain integer arguments.
        let rc = unsafe {
            libc::syscall(
                libc::SYS_keyctl,
                KEYCTL_SETPERM,
                id,
                PERM_OWNER_AND_POSSESSOR,
            )
        };
        if rc < 0 {
            // A key whose permissions are unknown is not one to leave behind.
            let err = io::Error::last_os_error();
            let _ = self.clear();
            return Err(err);
        }
        Ok(())
    }

    /// Read the stored secret, or `None` when there is none.
    pub fn load(&self) -> io::Result<Option<Zeroizing<Vec<u8>>>> {
        let Some(id) = find(&self.description())? else {
            return Ok(None);
        };
        // Size first, then read; retry if the key was replaced in between.
        for _ in 0..3 {
            // SAFETY: a null buffer asks the kernel only for the payload length.
            let len = unsafe {
                libc::syscall(
                    libc::SYS_keyctl,
                    KEYCTL_READ,
                    id,
                    std::ptr::null_mut::<u8>(),
                    0usize,
                )
            };
            if len < 0 {
                return match io::Error::last_os_error().raw_os_error() {
                    Some(libc::ENOKEY | libc::EKEYREVOKED | libc::EKEYEXPIRED) => Ok(None),
                    _ => last_error(),
                };
            }
            let mut buf = Zeroizing::new(vec![0u8; len as usize]);
            // SAFETY: `buf` is `len` writable bytes.
            let read = unsafe {
                libc::syscall(
                    libc::SYS_keyctl,
                    KEYCTL_READ,
                    id,
                    buf.as_mut_ptr(),
                    buf.len(),
                )
            };
            if read < 0 {
                return last_error();
            }
            if read as usize <= buf.len() {
                buf.truncate(read as usize);
                return Ok(Some(buf));
            }
        }
        Err(io::Error::other("the key changed while it was being read"))
    }

    /// Remove the stored secret. Succeeds when there is none.
    pub fn clear(&self) -> io::Result<()> {
        let Some(id) = find(&self.description())? else {
            return Ok(());
        };
        // SAFETY: plain integer arguments.
        let rc = unsafe { libc::syscall(libc::SYS_keyctl, KEYCTL_REVOKE, id) };
        if rc < 0 {
            return match io::Error::last_os_error().raw_os_error() {
                Some(libc::ENOKEY | libc::EKEYREVOKED) => Ok(()),
                _ => last_error(),
            };
        }
        Ok(())
    }
}

/// Other platforms have no kernel keyring. Every operation reports it as
/// unsupported, and the caller asks again instead of storing the secret
/// somewhere weaker, as it does when Linux lacks `CONFIG_KEYS`.
#[cfg(not(target_os = "linux"))]
impl Key {
    pub fn store(&self, _secret: &[u8]) -> io::Result<()> {
        Err(unsupported())
    }

    pub fn load(&self) -> io::Result<Option<Zeroizing<Vec<u8>>>> {
        Err(unsupported())
    }

    pub fn clear(&self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(not(target_os = "linux"))]
fn unsupported() -> io::Error {
    io::Error::new(
        io::ErrorKind::Unsupported,
        "no kernel keyring on this platform",
    )
}

/// Core dumps are a Linux setting here; other platforms keep their default.
#[cfg(not(target_os = "linux"))]
pub fn forbid_dumps() {}

/// As [`forbid_dumps`].
#[cfg(not(target_os = "linux"))]
pub fn forbid_core_files() {}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    /// B433: the limit is off for this process, and a program it starts may
    /// still raise its own.
    #[test]
    fn the_core_limit_is_off_and_can_be_raised_by_a_child() {
        let limits = || {
            let mut limit = libc::rlimit {
                rlim_cur: 1,
                rlim_max: 1,
            };
            // SAFETY: only writes to the plain struct, which outlives the call.
            assert_eq!(unsafe { libc::getrlimit(libc::RLIMIT_CORE, &mut limit) }, 0);
            (limit.rlim_cur, limit.rlim_max)
        };
        let (_, hard) = limits();
        forbid_core_files();
        assert_eq!(limits(), (0, hard));
    }

    // The kernel keyring is process-wide state and a sandbox may not offer it,
    // so one test covers the whole round trip and skips when it is unavailable.
    #[test]
    fn stored_secret_round_trips_and_clears() {
        if PASSPHRASES.store(b"probe").is_err() {
            eprintln!("kernel keyring unavailable; skipping");
            return;
        }
        let saved = PASSPHRASES
            .load()
            .unwrap()
            .expect("stored secret is readable");
        assert_eq!(saved.as_slice(), b"probe");

        PASSPHRASES.store(b"replaced").unwrap();
        assert_eq!(PASSPHRASES.load().unwrap().unwrap().as_slice(), b"replaced");

        PASSPHRASES.clear().unwrap();
        assert!(PASSPHRASES.load().unwrap().is_none());
        PASSPHRASES.clear().unwrap();
    }
}
