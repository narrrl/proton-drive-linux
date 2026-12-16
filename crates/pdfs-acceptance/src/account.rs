//! The test accounts: their env files, two-factor codes, and `pdfs login`.
//!
//! An env file holds `username=`, `password=` and, for an account with
//! two-factor sign-in, `PROTON_TOTP_SECRET=`. Nothing here prints, logs or
//! writes any of them: they are typed into `pdfs login` over a pseudo-terminal,
//! with echo off, and the session stays in the instance's keyring entry so
//! later runs do not sign in again (Proton limits sign-ins).

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use sha1::{Digest, Sha1};

/// One test account, read from its env file.
pub struct Account {
    pub username: String,
    password: String,
    totp_secret: Option<String>,
}

impl std::fmt::Debug for Account {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never the password or the secret, not even in a debug print.
        f.debug_struct("Account")
            .field("username", &self.username)
            .finish_non_exhaustive()
    }
}

impl Account {
    pub fn from_env_file(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("reading the account file {}", path.display()))?;
        Self::parse(&text).with_context(|| format!("in {}", path.display()))
    }

    fn parse(text: &str) -> Result<Self> {
        let mut values = BTreeMap::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((key, value)) = line.split_once('=') {
                values.insert(key.trim().to_owned(), value.trim().to_owned());
            }
        }
        let mut take = |key: &str| values.remove(key).filter(|v| !v.is_empty());
        let Some(username) = take("username") else {
            bail!("no username=")
        };
        let Some(password) = take("password") else {
            bail!("no password=")
        };
        Ok(Self {
            username,
            password,
            totp_secret: take("PROTON_TOTP_SECRET"),
        })
    }

    /// Sign `instance` in, answering `pdfs login`'s prompts over a PTY.
    pub fn login(&self, pdfs: &Path, instance: &str) -> Result<()> {
        let (master, slave) = openpty()?;
        let slave_fd = slave.as_raw_fd();
        let mut command = Command::new(pdfs);
        command
            .args(["login", "--username", &self.username])
            .env(pdfs_core::config::INSTANCE_ENV, instance)
            .stdin(Stdio::from(slave.try_clone()?))
            .stdout(Stdio::from(slave.try_clone()?))
            .stderr(Stdio::from(slave.try_clone()?));
        // SAFETY: only async-signal-safe calls between fork and exec. The
        // terminal must be the controlling one: the password prompt reads
        // /dev/tty, not stdin.
        unsafe {
            command.pre_exec(move || {
                if libc::setsid() < 0 || libc::ioctl(slave_fd, libc::TIOCSCTTY, 0) < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let mut child = command.spawn().context("starting pdfs login")?;
        drop(slave);
        let mut master = File::from(master);
        let mut transcript = Vec::new();
        let mut answered_password = false;
        let mut answered_code = false;
        let deadline = Instant::now() + Duration::from_secs(180);
        let mut buffer = [0u8; 4096];
        while Instant::now() < deadline {
            if !readable(&master, Duration::from_secs(1)) {
                if child.try_wait()?.is_some() {
                    break;
                }
                continue;
            }
            let count = match master.read(&mut buffer) {
                Ok(0) | Err(_) => break,
                Ok(count) => count,
            };
            transcript.extend_from_slice(&buffer[..count]);
            let tail = String::from_utf8_lossy(&transcript[transcript.len().saturating_sub(200)..])
                .to_lowercase();
            if tail.contains("mailbox") {
                let _ = child.kill();
                bail!("two-password accounts are not supported");
            } else if tail.contains("captcha") {
                let _ = child.kill();
                bail!(
                    "Proton asks for a CAPTCHA; sign in once by hand with {}={instance} pdfs login",
                    pdfs_core::config::INSTANCE_ENV
                );
            } else if tail.contains("password:") && !answered_password {
                answered_password = true;
                master.write_all(self.password.as_bytes())?;
                master.write_all(b"\n")?;
            } else if tail.contains("2fa code:") && !answered_code {
                let Some(secret) = &self.totp_secret else {
                    let _ = child.kill();
                    bail!("the account asks for a 2FA code; add PROTON_TOTP_SECRET to its file");
                };
                answered_code = true;
                master.write_all(totp(secret, crate::util::now_secs())?.as_bytes())?;
                master.write_all(b"\n")?;
            }
        }
        let status = child.wait()?;
        if !status.success() {
            // The transcript holds only prompts and pdfs's own messages: the
            // password and the code are typed with echo off.
            let text = String::from_utf8_lossy(&transcript);
            let last = text.trim().lines().last().unwrap_or("").to_owned();
            bail!("pdfs login failed: {last}");
        }
        Ok(())
    }
}

fn openpty() -> Result<(OwnedFd, OwnedFd)> {
    let (mut master, mut slave) = (0, 0);
    // SAFETY: the out-pointers are live; null name, termios and winsize are allowed.
    let result = unsafe {
        libc::openpty(
            &mut master,
            &mut slave,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null(),
        )
    };
    if result != 0 {
        return Err(std::io::Error::last_os_error()).context("openpty");
    }
    // SAFETY: both fds were just opened and nothing else owns them.
    Ok(unsafe { (OwnedFd::from_raw_fd(master), OwnedFd::from_raw_fd(slave)) })
}

fn readable(file: &File, timeout: Duration) -> bool {
    let mut poll = libc::pollfd {
        fd: file.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: one live pollfd.
    unsafe { libc::poll(&mut poll, 1, timeout.as_millis() as i32) > 0 }
}

/// RFC 6238: SHA-1, 30-second steps, six digits.
pub fn totp(secret: &str, now: u64) -> Result<String> {
    let key = base32_decode(secret).context("PROTON_TOTP_SECRET is not base32")?;
    let digest = hmac_sha1(&key, &(now / 30).to_be_bytes());
    let offset = (digest[19] & 0x0f) as usize;
    let code =
        u32::from_be_bytes(digest[offset..offset + 4].try_into().expect("4 bytes")) & 0x7fff_ffff;
    Ok(format!("{:06}", code % 1_000_000))
}

fn base32_decode(text: &str) -> Option<Vec<u8>> {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let mut bits: u64 = 0;
    let mut count = 0;
    let mut out = Vec::new();
    for c in text.trim().trim_end_matches('=').bytes() {
        if c == b' ' {
            continue;
        }
        let value = ALPHABET.iter().position(|a| *a == c.to_ascii_uppercase())? as u64;
        bits = (bits << 5) | value;
        count += 5;
        if count >= 8 {
            count -= 8;
            out.push((bits >> count) as u8);
            bits &= (1 << count) - 1;
        }
    }
    Some(out)
}

fn hmac_sha1(key: &[u8], message: &[u8]) -> [u8; 20] {
    let mut block = [0u8; 64];
    if key.len() > 64 {
        block[..20].copy_from_slice(&Sha1::digest(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let pad = |byte: u8| block.map(|b| b ^ byte);
    let inner = Sha1::new()
        .chain_update(pad(0x36))
        .chain_update(message)
        .finalize();
    Sha1::new()
        .chain_update(pad(0x5c))
        .chain_update(inner)
        .finalize()
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn totp_matches_the_rfc_6238_test_vectors() {
        // RFC 6238 appendix B, SHA-1, secret "12345678901234567890", 6 digits.
        let secret = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";
        assert_eq!(totp(secret, 59).unwrap(), "287082");
        assert_eq!(totp(secret, 1_111_111_109).unwrap(), "081804");
        assert_eq!(totp(secret, 2_000_000_000).unwrap(), "279037");
    }

    #[test]
    fn an_env_file_needs_a_username_and_a_password() {
        let account = Account::parse("# test\nusername=a@b.c \npassword=p=w\n").unwrap();
        assert_eq!(account.username, "a@b.c");
        assert_eq!(account.password, "p=w");
        assert!(account.totp_secret.is_none());
        assert!(Account::parse("username=a\n").is_err());
    }

    #[test]
    fn a_debug_print_never_shows_the_password() {
        let account =
            Account::parse("username=a\npassword=hunter2\nPROTON_TOTP_SECRET=XYZ").unwrap();
        let shown = format!("{account:?}");
        assert!(
            !shown.contains("hunter2") && !shown.contains("XYZ"),
            "{shown}"
        );
    }
}
