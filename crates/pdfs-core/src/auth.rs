//! Login, session persistence, and Drive-client construction.
//!
//! A successful login is persisted to the OS keyring as a single JSON blob
//! holding the resumable session tokens, the account's key salts and — unless
//! the user chose otherwise — the per-key *passphrases* derived from the
//! mailbox password. The password itself is never stored: the passphrases are
//! what it exists to produce, and they are enough to rebuild the key chain on
//! resume. The daemon resumes from this blob with no interactive step; the
//! refresh token auto-renews via the HTTP client's 401 path, so no fresh 2FA is
//! required until the refresh token itself expires.
//!
//! # Two-password accounts
//!
//! An account with a separate mailbox password exists precisely so that no one
//! login holds the means to read the data. Storing that password in the keyring
//! would defeat it, so such an account is **locked by default**: its
//! passphrases are kept only in the kernel keyring ([`crate::kernelkey`]), for
//! the length of the user's session, and `pdfs unlock` (or the app) supplies
//! them again after each login. Storing them in the Secret Service as well is
//! an explicit opt-in ([`Mailbox::remember`]). Single-password accounts have no
//! such separation to protect and are stored, as they always were.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use keyring_core::Entry;
use proton_auth_rs::{KeyringStore, SecretStore};
use proton_drive_rs::{KeySalt, ProtonDriveClient};
use proton_sdk::account::KeyPassphrases;
use proton_sdk::api::{HumanVerification, HumanVerificationCredential};
use proton_sdk::cache::EncryptedCacheRepository;
use proton_sdk::config::ProtonClientConfiguration;
use proton_sdk::error::ProtonError;
use proton_sdk::http::Tokens;
use proton_sdk::login::{self, LoginError, Step};
use proton_sdk::session::{PasswordMode, ProtonApiSession, ResumeParameters};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::config::{APP_VERSION, AppDirs, USER_AGENT};
use crate::error::{Error, Result};
use crate::kernelkey;
use crate::server::{Connected, Resumed, Server};

/// How often a wrong mailbox password is asked for again before the login gives up.
const MAILBOX_ATTEMPTS: u32 = 3;

/// Domain-separation label for the key that encrypts the persistent entity cache.
const ENTITY_CACHE_PURPOSE: &[u8] = b"pdfs entity cache v1";

/// Fixed keyring account name for the single stored session blob.
const KEYRING_USER: &str = "session";

/// Everything needed to resume a session unattended, persisted to the keyring.
#[derive(Serialize, Deserialize, Clone)]
pub struct StoredSession {
    pub session_id: String,
    pub username: String,
    pub user_id: String,
    pub access_token: String,
    pub refresh_token: String,
    pub scopes: Vec<String>,
    /// `1` = single password, `2` = dual (Proton wire value).
    pub password_mode: u8,
    /// The mailbox password of a blob written by 3.0.x and earlier.
    ///
    /// Read only, to migrate: [`resume_client`] derives the passphrases from it
    /// once and writes the blob back without it. Never serialized again.
    #[serde(default, skip_serializing)]
    pub mailbox_password: String,
    /// The account's key salts, captured at login.
    ///
    /// `core/v4/keys/salts` requires the `locked` scope, which only the access
    /// token minted by a password login carries: once that token has been
    /// rotated through `auth/v4/refresh` (as it is on every daemon start after
    /// the first), the endpoint answers 403 and the key chain can no longer be
    /// unlocked. Salts only change when the password changes, so store them
    /// once and seed the Drive client with them on resume.
    ///
    /// Empty for blobs written before this field existed; [`resume_client`]
    /// then falls back to fetching (and, if the token is still scoped for it,
    /// backfilling) them.
    #[serde(default)]
    pub key_salts: Vec<KeySalt>,
    /// Per-key passphrases (key id → base64), when the user keeps them in the
    /// keyring: always for a single-password account, by opt-in for a
    /// two-password one. `None` means they are not stored here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_passphrases: Option<BTreeMap<String, String>>,
    /// The API base URL of the server this session was made on, for one that
    /// is not Proton's (see [`crate::server`]). `None` for Proton, and for
    /// every blob written before self-hosted servers could be named.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<String>,
    /// What the sign-in on [`Self::server`] trusted on first use, and how to
    /// reach it offline; opaque outside [`crate::server`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server_pin: Option<String>,
}

impl StoredSession {
    /// The server this session belongs to; `None` is Proton's.
    ///
    /// A value that does not read as a server address, or one this build
    /// cannot sign in to, is an error, never Proton: falling back would send
    /// this session's tokens to a server it was not made on.
    pub fn server(&self) -> Result<Option<Server>> {
        match &self.server {
            Some(url) => Server::parse(url),
            None => Ok(None),
        }
    }

    fn to_params(&self) -> ResumeParameters {
        ResumeParameters {
            session_id: self.session_id.clone().into(),
            username: self.username.clone(),
            user_id: self.user_id.clone().into(),
            access_token: self.access_token.clone(),
            refresh_token: self.refresh_token.clone(),
            scopes: self.scopes.clone(),
            is_waiting_for_second_factor_code: false,
            password_mode: match self.password_mode {
                1 => PasswordMode::Single,
                _ => PasswordMode::Dual,
            },
        }
    }
}

/// The SDK configuration for Proton, with the configured app version and
/// user agent.
fn base_config() -> ProtonClientConfiguration {
    let (app_version, user_agent) = match AppDirs::new() {
        Ok(dirs) => {
            let config = dirs.load_config();
            (
                config.resolved_app_version().to_string(),
                config.resolved_user_agent().to_string(),
            )
        }
        Err(_) => (APP_VERSION.to_string(), USER_AGENT.to_string()),
    };
    ProtonClientConfiguration::new(app_version).with_user_agent(user_agent)
}

/// The configuration for a fresh sign-in on `server`, `None` being Proton's,
/// and what to keep with the session. A server is asked who it is first.
async fn login_config(server: Option<&Server>) -> Result<Connected> {
    let Some(server) = server else {
        return Ok(Connected {
            config: base_config(),
            pin: None,
        });
    };
    server
        .connect(base_config(), earlier_pin(server).as_deref())
        .await
}

/// What a sign-in on `server` pinned before: from the pin book, which
/// outlives sign-outs, or else from a session on it saved before the book was
/// kept.
fn earlier_pin(server: &Server) -> Option<String> {
    #[cfg(feature = "axion")]
    if let Some(pin) = load_pins().and_then(|pins| server.pin_in(&pins)) {
        return Some(pin);
    }
    load()
        .ok()
        .filter(|stored| stored.server.as_deref() == Some(server.base_url()))
        .and_then(|stored| stored.server_pin)
}

/// Keyring account of the Axion pin book: what each server's first sign-in
/// trusted. It is not a secret, but it is kept with the session so nothing
/// that can only write files can swap it; and unlike the session, it stays
/// on [`logout`].
#[cfg(feature = "axion")]
const PINS_USER: &str = "axion-pins";

/// The saved pin book, if any.
#[cfg(feature = "axion")]
fn load_pins() -> Option<String> {
    match keyring().get(PINS_USER) {
        Ok(pins) => pins,
        Err(e) => {
            tracing::warn!(error = %e, "could not read the Axion pin book");
            None
        }
    }
}

/// Keep `pin`, from a successful sign-in, in the pin book.
#[cfg(feature = "axion")]
fn remember_pin(pin: &str) -> Result<()> {
    let pins = crate::axion::remember_pin(load_pins().as_deref(), pin)?;
    Ok(keyring().set(PINS_USER, &pins)?)
}

/// How `stored` reaches its server again, without contacting it.
fn resume_config(stored: &StoredSession) -> Result<Resumed> {
    match stored.server()? {
        None => Ok(Resumed {
            config: base_config(),
            public_link_base: None,
        }),
        Some(server) => server.resume(base_config(), stored.server_pin.as_deref()),
    }
}

/// Run `op` on the session's keyring entry.
fn with_keyring<T: Send + 'static>(
    op: impl Fn(&Entry) -> keyring_core::Result<T> + Send + 'static,
) -> Result<T> {
    Ok(keyring().with_entry(KEYRING_USER, op)?)
}

/// How long a keyring call waits for the user to answer the unlock prompt
/// before it fails as locked. Long enough to type a password.
#[cfg(not(test))]
const KEYRING_PROMPT_TIMEOUT: Duration = Duration::from_secs(60);

/// The process's keyring, connected on first use.
///
/// One connection for the whole process; when the Secret Service fails it
/// (a restarted provider forgets the session, `docs/BUGS.md` B285), the call
/// reconnects and is made once more. A changed session replaces its item
/// instead of editing it (B291). Both live in `proton-auth-rs`.
///
/// A locked keyring is unlocked with a prompt that gives up after
/// [`KEYRING_PROMPT_TIMEOUT`]. Without it, the prompt waited for an answer as
/// long as the process ran, and a daemon that found the keyring locked never
/// started, or never exited (B341).
/// Each call runs on its own thread and is given up 15 s after that, so a
/// provider that restarts locked while it is asked cannot hold the process
/// either (B344).
fn keyring() -> &'static KeyringStore {
    static STORE: std::sync::OnceLock<KeyringStore> = std::sync::OnceLock::new();
    STORE.get_or_init(|| {
        #[cfg(not(test))]
        {
            KeyringStore::new(crate::config::keyring_service())
                .prompt_timeout(KEYRING_PROMPT_TIMEOUT)
        }
        #[cfg(test)]
        {
            KeyringStore::with_connector(
                crate::config::KEYRING_SERVICE,
                Arc::new(tests::connect_keyring_store),
            )
            .replace_items(|| tests::MOCK_STORE.lock().is_none())
        }
    })
}

/// What the user answered when asked for the mailbox password.
pub struct Mailbox {
    pub password: Zeroizing<String>,
    /// Keep the derived passphrases in the keyring, so the daemon unlocks by
    /// itself after every login. Off by default: it trades the protection a
    /// separate mailbox password gives for convenience.
    pub remember: bool,
}

/// Where the passphrases that unlock this account's keys currently live.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyState {
    /// In the keyring, available after every login.
    Stored,
    /// In kernel memory for this login session only.
    Session,
    /// Nowhere: the mailbox password has to be entered (`pdfs unlock`).
    Locked,
}

/// Run an interactive SRP + (optional) 2FA login and persist the session.
///
/// `get_totp` is only invoked when the account requires a second factor, so
/// callers can defer prompting until it is actually needed. It may be called
/// more than once — [`login_interactive`] re-runs the whole login after human
/// verification, and a 2FA account needs a fresh code on that second attempt.
///
/// `get_mailbox` is only invoked for a two-password account. It receives the
/// number of earlier wrong answers (so a prompt can say "try again") and is
/// asked at most [`MAILBOX_ATTEMPTS`] times; an `Err` from it aborts the login.
///
/// A gated login fails with [`Error::HumanVerificationRequired`]; a front-end
/// that can present the challenge should use [`login_interactive`] instead.
///
/// `server` is the server to sign in to, `None` being Proton's; the stored
/// session keeps it, and every resume goes back there.
pub async fn login(
    server: Option<&Server>,
    username: &str,
    password: &str,
    get_totp: impl Fn() -> Result<String>,
    get_mailbox: impl Fn(u32) -> Result<Mailbox>,
) -> Result<()> {
    login_verified(server, username, password, None, get_totp, get_mailbox).await
}

/// [`login`], able to answer a human-verification gate rather than fail on it.
///
/// `get_hv` is invoked only when the API actually gates the login, mirroring how
/// `get_totp` is only invoked for accounts with a second factor: neither costs a
/// prompt the user did not need. It receives the challenge and returns the token
/// the user earned by solving it.
///
/// The retry lives here rather than in the front-ends because the recovery is
/// not a UI concern: the gated attempt burned its SRP handshake, so the login
/// has to start over with the credential attached, and every front-end would
/// otherwise have to know that. Gating the *retry* is not handled — a second
/// challenge in a row means the token was rejected, and looping on it would trap
/// the user in a CAPTCHA that never clears.
pub async fn login_interactive(
    server: Option<&Server>,
    username: &str,
    password: &str,
    get_totp: impl Fn() -> Result<String>,
    get_mailbox: impl Fn(u32) -> Result<Mailbox>,
    get_hv: impl FnOnce(HumanVerification) -> Result<HumanVerificationCredential>,
) -> Result<()> {
    match login_verified(server, username, password, None, &get_totp, &get_mailbox).await {
        Err(Error::HumanVerificationRequired(hv)) => {
            let credential = get_hv(*hv)?;
            login_verified(
                server,
                username,
                password,
                Some(&credential),
                &get_totp,
                &get_mailbox,
            )
            .await
        }
        other => other,
    }
}

/// Proton's verification page for the user's own browser, for a front-end that
/// cannot host it in a webview.
///
/// Unlike [`HumanVerification::verification_url`] this asks for the full page,
/// not the embedded one: a browser tab has no host to post the token to, so the
/// page has to tell the user they are done instead. Proton Mail Bridge opens the
/// same URL.
pub fn browser_verification_url(hv: &HumanVerification) -> String {
    let token: String = hv
        .token
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect();
    format!(
        "https://verify.proton.me/?methods={}&token={token}",
        hv.methods.join(","),
    )
}

/// The credential to retry with once the user has solved the challenge in
/// their browser.
///
/// The browser keeps the page's own token, so the retry carries the challenge
/// token instead: solving the page marks that token as verified on Proton's
/// side. The type is every offered method, as Proton Mail Bridge sends it, since
/// the user may have picked any of them on the page.
pub fn browser_verified(hv: &HumanVerification) -> HumanVerificationCredential {
    HumanVerificationCredential {
        token: hv.token.clone(),
        method: hv.methods.join(","),
    }
}

/// [`login`], replaying a human-verification token the user has already earned.
///
/// A gated login fails with [`Error::HumanVerificationRequired`] carrying the
/// challenge. The front-end presents it, collects the solved token, and calls
/// this. The login starts over from the SRP handshake rather than resuming: the
/// gated attempt never got a session, and its `srp_session` is spent.
pub async fn login_verified(
    server: Option<&Server>,
    username: &str,
    password: &str,
    verification: Option<&HumanVerificationCredential>,
    get_totp: impl Fn() -> Result<String>,
    get_mailbox: impl Fn(u32) -> Result<Mailbox>,
) -> Result<()> {
    // The sequence is `proton_sdk::login`, shared with the other Proton
    // apps. It reads the key salts before unlocking, while this access token
    // still has the `locked` scope: after its first refresh it never will
    // again, and without them no later resume can unlock the key chain. See
    // `StoredSession::key_salts`.
    let connected = login_config(server).await?;
    let mut step = login::begin(connected.config, username, password, verification)
        .await
        .map_err(|e| match (server, sign_in_error(e)) {
            // Only Proton's page answers Proton's challenge: never send
            // another server's token there.
            (Some(server), Error::HumanVerificationRequired(_)) => Error::Other(format!(
                "{server} asked for a human verification, which only Proton offers; \
                 check the server address"
            )),
            (_, e) => e,
        })?;
    let (unlocked, remember) = loop {
        step = match step {
            Step::SecondFactor(pending) => {
                let code = get_totp()?;
                pending.second_factor(&code).await.map_err(sign_in_error)?
            }
            // A single-password account's mailbox password is the login password.
            Step::Unlock(pending) => break (pending.unlock().await.map_err(sign_in_error)?, true),
            // A two-password one has a second secret the user must type, and it is
            // checked against the account now — a typo found at login is a retry,
            // found later it is a daemon that never mounts.
            Step::MailboxPassword(pending) => {
                let mut attempt = 0;
                break loop {
                    let mailbox = get_mailbox(attempt)?;
                    match pending.mailbox_password(&mailbox.password).await {
                        Ok(unlocked) => break (unlocked, mailbox.remember),
                        Err(LoginError::WrongMailboxPassword) if attempt + 1 < MAILBOX_ATTEMPTS => {
                            attempt += 1;
                        }
                        Err(e) => return Err(sign_in_error(e)),
                    }
                };
            }
        };
    };

    let tokens = unlocked.resume_parameters().await;
    register_refresh_handler(&unlocked.session, tokens.refresh_token.clone());
    let stored = StoredSession {
        session_id: tokens.session_id.as_str().to_owned(),
        username: tokens.username,
        user_id: tokens.user_id.as_str().to_owned(),
        access_token: tokens.access_token,
        refresh_token: tokens.refresh_token,
        scopes: tokens.scopes,
        password_mode: tokens.password_mode.to_wire() as u8,
        mailbox_password: String::new(),
        key_salts: unlocked.key_salts,
        key_passphrases: None,
        server: server.map(|server| server.base_url().to_owned()),
        server_pin: connected.pin.clone(),
    };
    keep_passphrases(stored, &unlocked.key_passphrases, remember)?;
    // The session keeps its pin too, so a book that cannot be written
    // costs nothing until the next logout.
    #[cfg(feature = "axion")]
    if let Some(pin) = &connected.pin
        && let Err(e) = remember_pin(pin)
    {
        tracing::warn!(error = %e, "could not keep the Axion server's pin across sign-outs");
    }
    Ok(())
}

/// Derive the key passphrases from `mailbox` and prove they unlock the account.
///
/// [`Error::WrongMailboxPassword`] means the account answered and the password
/// is wrong; any other error says nothing about the password (no network, an
/// API fault) and must not be reported as a typo.
async fn derive_verified(
    session: &ProtonApiSession,
    mailbox: &[u8],
    key_salts: Vec<KeySalt>,
) -> Result<KeyPassphrases> {
    let client = ProtonDriveClient::with_key_salts(session, mailbox.to_vec(), key_salts);
    client.account().unlock().await.map_err(|e| match e {
        ProtonError::KeysLocked => Error::WrongMailboxPassword,
        other => other.into(),
    })?;
    Ok(client.account().key_passphrases().await?)
}

/// Write `stored` with the passphrases in the place the user chose: the
/// keyring (`remember`) or kernel memory only. Whichever is not chosen is
/// cleared, so a revoked choice never leaves a copy behind.
///
/// The kernel entry is written first. If it cannot be (no keyring support), the
/// secret is *not* quietly stored somewhere weaker: the blob is written locked
/// and the error says so.
fn keep_passphrases(
    mut stored: StoredSession,
    passphrases: &KeyPassphrases,
    remember: bool,
) -> Result<()> {
    let outcome = if remember {
        stored.key_passphrases = Some(encode(passphrases));
        // Best-effort: a system without a kernel keyring has nothing to clear.
        let _ = kernelkey::PASSPHRASES.clear();
        Ok(())
    } else {
        stored.key_passphrases = None;
        kernelkey::PASSPHRASES.store(&encode_secret(passphrases)).map_err(|e| {
            Error::Other(format!(
                "the kernel keyring is unavailable, so the unlock cannot be kept for this session: {e}"
            ))
        })
    };
    write_stored(&stored)?;
    outcome
}

fn encode(passphrases: &KeyPassphrases) -> BTreeMap<String, String> {
    passphrases
        .iter()
        .map(|(id, secret)| (id.to_owned(), BASE64.encode(secret)))
        .collect()
}

fn decode(encoded: &BTreeMap<String, String>) -> Option<KeyPassphrases> {
    let mut passphrases = KeyPassphrases::new();
    for (id, secret) in encoded {
        passphrases.insert(id.clone(), BASE64.decode(secret).ok()?);
    }
    (!passphrases.is_empty()).then_some(passphrases)
}

/// The kernel-keyring payload: the same map as the blob's, as JSON.
fn encode_secret(passphrases: &KeyPassphrases) -> Zeroizing<Vec<u8>> {
    Zeroizing::new(serde_json::to_vec(&encode(passphrases)).unwrap_or_default())
}

fn decode_secret(secret: &[u8]) -> Option<KeyPassphrases> {
    decode(&serde_json::from_slice(secret).ok()?)
}

/// A failed sign-in step as this crate's error.
///
/// A blocked, refused or wrong-code attempt goes back to the Proton error it
/// came from, which is what the front-ends word themselves. Only a gate that
/// names a solvable method is a [`Error::HumanVerificationRequired`]: one that
/// offers only `email`/`sms` stays a plain API error, because sending the UI to
/// open a page it cannot complete reads as a hang rather than a refusal.
fn sign_in_error(e: LoginError) -> Error {
    match e {
        LoginError::HumanVerification(hv) => Error::HumanVerificationRequired(hv),
        LoginError::SecurityKeyOnly => Error::SecurityKeyOnly,
        LoginError::Blocked(api) | LoginError::Rejected(api) | LoginError::WrongCode(api) => {
            Error::Proton(ProtonError::Api(api))
        }
        LoginError::WrongMailboxPassword => Error::WrongMailboxPassword,
        LoginError::Proton(e) => e.into(),
        other => Error::Other(other.to_string()),
    }
}

/// Save `stored` to the keyring.
///
/// Save the session. An existing entry is replaced by a new item rather than
/// edited, because oo7 before 0.7.0 keeps an edit only in memory and a reboot
/// brings the spent refresh token back (`docs/BUGS.md` B291).
fn write_stored(stored: &StoredSession) -> Result<()> {
    let json = Zeroizing::new(serde_json::to_string(stored)?);
    Ok(keyring().set(KEYRING_USER, &json)?)
}

/// A short, one-way tag for a refresh token, for the log: enough to tell
/// whether the token a start finds is the one the last save wrote, and
/// nothing that helps anyone use it.
fn fingerprint(token: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(token.as_bytes())[..4]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Load the persisted session blob, or `Error::NotLoggedIn` if absent.
pub fn load() -> Result<StoredSession> {
    match with_keyring(|entry| entry.get_password()) {
        Ok(json) => Ok(serde_json::from_str(&json)?),
        Err(Error::Keyring(keyring_core::Error::NoEntry)) => Err(Error::NotLoggedIn),
        Err(e) => Err(e),
    }
}

/// Where the passphrases for the stored session live right now.
///
/// Reads the kernel keyring and the stored blob only; never the network.
pub fn key_state() -> Result<KeyState> {
    Ok(key_state_of(&load()?))
}

fn key_state_of(stored: &StoredSession) -> KeyState {
    match find_passphrases(stored) {
        Ok(Some((_, origin))) => origin,
        // A 3.0.x blob still holds its password; `resume_client` migrates it.
        _ if !stored.mailbox_password.is_empty() => KeyState::Stored,
        _ => KeyState::Locked,
    }
}

/// Whether the stored session can be resumed without asking the user:
/// `Ok` when it can, [`Error::NotLoggedIn`] or [`Error::Locked`] when not.
/// What the daemon waits on before it mounts.
pub fn ready() -> Result<()> {
    match key_state_of(&load()?) {
        KeyState::Locked => Err(Error::Locked),
        _ => Ok(()),
    }
}

/// The passphrases the stored session can use without being asked, and which
/// of the two places they came from. Prefers the keyring blob: it is what the
/// user opted into. A corrupt entry is treated as absent, so it reads as
/// locked instead of wedging the daemon.
fn find_passphrases(stored: &StoredSession) -> Result<Option<(KeyPassphrases, KeyState)>> {
    if let Some(found) = stored.key_passphrases.as_ref().and_then(decode) {
        return Ok(Some((found, KeyState::Stored)));
    }
    match kernelkey::PASSPHRASES.load() {
        Ok(Some(secret)) => Ok(decode_secret(&secret).map(|p| (p, KeyState::Session))),
        Ok(None) => Ok(None),
        // No keyring on this system: nothing was ever kept there.
        Err(e) => {
            tracing::debug!(error = %e, "kernel keyring not readable; treating the account as locked");
            Ok(None)
        }
    }
}

/// Supply the mailbox password of a locked account.
///
/// Verifies it against the account, then keeps the derived passphrases in
/// kernel memory for this login session — or, with `remember`, in the keyring.
/// A daemon waiting on [`Error::Locked`] picks them up on its next attempt.
///
/// Fails with [`Error::WrongMailboxPassword`] for a wrong password, which
/// changes nothing, and [`Error::ReloginRequired`] for a session that predates
/// stored key salts.
pub async fn unlock(mailbox: &str, remember: bool) -> Result<()> {
    let stored = load()?;
    if stored.key_salts.is_empty() {
        return Err(Error::ReloginRequired);
    }
    let mailbox = Zeroizing::new(mailbox.to_owned());
    let session = resume_stored(&stored)?;
    let passphrases =
        derive_verified(&session, mailbox.as_bytes(), stored.key_salts.clone()).await?;
    // Read again: verifying may have rotated the tokens, and the copy read
    // above would put the spent refresh token back.
    keep_passphrases(load()?, &passphrases, remember)
}

/// Drop the passphrases held in kernel memory, so the account is locked again
/// until [`unlock`]. With `forget`, also those in the keyring blob.
pub fn lock(forget: bool) -> Result<()> {
    kernelkey::PASSPHRASES.clear()?;
    if forget {
        let mut stored = load()?;
        if stored.key_passphrases.take().is_some() {
            write_stored(&stored)?;
        }
    }
    Ok(())
}

/// How long [`logout`] waits for Proton to end the session before it signs
/// out locally without.
const END_SESSION_TIMEOUT: Duration = Duration::from_secs(10);

/// End the stored session on Proton's side (`DELETE auth/v4`). Returns false
/// when there is none or Proton could not be reached in time.
///
/// Runs on a thread of its own, so it works the same whether the caller is
/// inside a tokio runtime or not.
fn end_server_session() -> bool {
    let Ok(stored) = load() else {
        return false;
    };
    let ended = std::thread::scope(|scope| {
        scope
            .spawn(|| -> std::result::Result<(), String> {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map_err(|e| e.to_string())?;
                rt.block_on(async {
                    let session = resume_stored(&stored).map_err(|e| e.to_string())?;
                    match tokio::time::timeout(END_SESSION_TIMEOUT, session.end()).await {
                        Ok(result) => result.map_err(|e| e.to_string()),
                        Err(_) => Err(format!(
                            "no answer within {}s",
                            END_SESSION_TIMEOUT.as_secs()
                        )),
                    }
                })
            })
            .join()
            .unwrap_or_else(|_| Err("the sign-out thread panicked".into()))
    });
    match ended {
        Ok(()) => true,
        Err(error) => {
            tracing::warn!(%error, "ending the session on Proton failed; signing out locally");
            false
        }
    }
}

/// End the session on Proton, then forget it here. Returns whether Proton
/// ended it: offline, the session stays valid on Proton's side until it
/// expires or is signed out from the account's security settings.
///
/// Before this, signing out only deleted the keyring entry. The tokens stayed
/// valid on Proton, so a copy of them taken from this machine still worked.
///
/// The local half is best effort; an absent entry is not an error.
pub fn logout() -> Result<bool> {
    let ended = end_server_session();
    // The persisted entity cache describes the account being logged out of. It
    // is encrypted under a key derived from that account's passphrases, but
    // leaving it behind would also mean the next account inherits a store it can
    // only ever read as misses. Best-effort: failing to remove a cache must not
    // block the logout.
    if let Ok(dirs) = AppDirs::new() {
        let path = dirs.state_dir().join("sdk_cache.db");
        if let Some(cache) = crate::sdkcache::SdkCache::opened()
            && let Err(e) = cache.clear_now()
        {
            tracing::warn!(error = %e, "clearing the SDK entity cache on logout failed");
        }
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
        }
    }
    if let Err(e) = kernelkey::PASSPHRASES.clear() {
        tracing::warn!(error = %e, "clearing the kernel-keyring unlock on logout failed");
    }
    let _ = kernelkey::UNSAVED_TOKENS.clear();
    forget_session()?;
    Ok(ended)
}

/// Delete the stored session. Nothing else in the keyring goes with it: the
/// Axion pin book stays, so the next sign-in checks the same key.
fn forget_session() -> Result<()> {
    match with_keyring(|entry| entry.delete_credential()) {
        Ok(()) | Err(Error::Keyring(keyring_core::Error::NoEntry)) => Ok(()),
        Err(e) => Err(e),
    }
}

/// Resume a persisted session and build an authenticated Drive client.
///
/// Returns `Error::NotLoggedIn` when no session has been saved and
/// [`Error::Locked`] when the account is waiting for its mailbox password. Tokens
/// the session rotates are written back to the keyring as they happen (see
/// [`register_refresh_handler`]); Proton refresh tokens are single-use, so a
/// refresh that is not written back would leave the keyring holding a stale
/// refresh token, and the next resume would fail with `InvalidRefreshToken`.
///
/// Makes no network call for an account whose passphrases are already known, so
/// a daemon starting offline can still mount from its cache.
pub async fn resume_client() -> Result<(ProtonDriveClient, ProtonApiSession)> {
    let stored = load()?;
    let session = resume_stored(&stored)?;

    let passphrases = match find_passphrases(&stored)? {
        Some((passphrases, _)) => passphrases,
        None if !stored.mailbox_password.is_empty() => migrate_legacy(&session, &stored).await?,
        None => return Err(Error::Locked),
    };

    let mut client = tune(
        ProtonDriveClient::with_key_passphrases(&session, passphrases.clone()),
        &passphrases,
    );
    // A server's public links are on its own origin, not drive.proton.me.
    if let Some(base) = resume_config(&stored)?.public_link_base {
        client = client.with_public_link_base(base);
    }
    Ok((client, session))
}

/// Resume `stored`, with the rotation the keyring refused last time put in
/// first, if there is one: Proton has spent the stored refresh token then,
/// and the kernel keyring holds the one that replaced it (B61).
fn resume_stored(stored: &StoredSession) -> Result<ProtonApiSession> {
    let unsaved = recover_unsaved(stored);
    let mut resumed = stored.clone();
    if let Some(tokens) = &unsaved {
        tracing::info!("resuming with session tokens the keyring refused last time");
        resumed.access_token = tokens.access_token.clone();
        resumed.refresh_token = tokens.refresh_token.clone();
    }
    tracing::info!(
        refresh = %fingerprint(&resumed.refresh_token),
        "resuming the stored session"
    );
    let session = ProtonApiSession::resume(resume_config(stored)?.config, resumed.to_params())?;
    let sink = register_refresh_handler(&session, stored.refresh_token.clone());
    if let Some(tokens) = unsaved {
        let _ = sink.rotated(tokens);
    }
    Ok(session)
}

/// The rotation the kernel keyring holds for `stored`, if it belongs there.
/// One that does not is from an older login, or was written since, and is
/// dropped.
fn recover_unsaved(stored: &StoredSession) -> Option<Tokens> {
    let kept = match kernelkey::UNSAVED_TOKENS.load() {
        Ok(kept) => kept?,
        Err(e) => {
            tracing::debug!(error = %e, "kernel keyring unavailable; no unsaved tokens to recover");
            return None;
        }
    };
    match serde_json::from_slice::<UnsavedRotation>(&kept) {
        Ok(unsaved) if unsaved.belongs_in(stored) => Some(Tokens {
            access_token: unsaved.access_token,
            refresh_token: unsaved.refresh_token,
        }),
        _ => {
            let _ = kernelkey::UNSAVED_TOKENS.clear();
            None
        }
    }
}

/// Turn a blob written by 3.0.x — which holds the mailbox password — into one
/// that holds passphrases, so the password stops being stored.
///
/// The old login saved whatever was typed as the mailbox password, which for a
/// two-password account is the *login* password and unlocks nothing. That is
/// checked here: a password the account rejects leaves the account locked (and
/// the stored copy gone) rather than failing every start forever.
async fn migrate_legacy(
    session: &ProtonApiSession,
    stored: &StoredSession,
) -> Result<KeyPassphrases> {
    let legacy = Zeroizing::new(stored.mailbox_password.clone());

    // Blobs from before key salts were persisted have none: fetch them once
    // more, which only works while the stored access token still carries the
    // `locked` scope. If it doesn't, the account must be logged into again — no
    // refresh can restore that scope.
    let key_salts = if stored.key_salts.is_empty() {
        ProtonDriveClient::new(session, Vec::new())
            .account()
            .key_salts()
            .await
            .map_err(|e| match &e {
                ProtonError::Api(api) if api.is_insufficient_scope() => Error::ReloginRequired,
                _ => e.into(),
            })?
    } else {
        stored.key_salts.clone()
    };

    let verified = derive_verified(session, legacy.as_bytes(), key_salts.clone()).await;
    // Read again: the calls above may have rotated the tokens, and `stored`
    // would put the spent refresh token back.
    let mut migrated = load()?;
    migrated.mailbox_password = String::new();
    migrated.key_salts = key_salts;

    match verified {
        Ok(passphrases) => {
            migrated.key_passphrases = Some(encode(&passphrases));
            write_stored(&migrated)?;
            tracing::info!(
                "migrated the stored session from a mailbox password to key passphrases"
            );
            Ok(passphrases)
        }
        Err(Error::WrongMailboxPassword) => {
            write_stored(&migrated)?;
            tracing::warn!(
                "the stored password does not unlock the account's keys; unlock required"
            );
            Err(Error::Locked)
        }
        Err(e) => Err(e),
    }
}

/// The client settings every front-end wants, applied wherever a
/// [`ProtonDriveClient`] is built for real work.
///
/// - **Telemetry** into `tracing`, so the SDK's own spans (transfers, block
///   storage, per-request timings) land in the daemon's log next to the
///   daemon's, instead of being dropped by the default no-op sink.
/// - **Small-file uploads**: a file that fits in one block is uploaded as a
///   single atomic request instead of the multi-step draft/block/commit dance.
///   The SDK makes this opt-in because it has no remote feature-flag provider;
///   the drain queue writes plenty of small files, and the shorter path is one
///   failure point per write instead of three.
/// - **A persistent entity cache** ([`crate::sdkcache`]), so a restart does not
///   re-fetch and re-decrypt the tree the previous run already walked. It is
///   wrapped in the SDK's [`EncryptedCacheRepository`] keyed by a secret derived
///   from the key passphrases, so the decrypted node names it holds are not
///   readable from the file alone — and a password change simply reads as a cold
///   cache, since the SDK treats an undecryptable entry as a miss and clears the
///   store.
///
///   Opening it is best-effort: a store this process cannot open costs cache
///   hits, not the session, so the client falls back to the SDK's in-memory
///   default.
fn tune(client: ProtonDriveClient, passphrases: &KeyPassphrases) -> ProtonDriveClient {
    let client = client
        .with_telemetry(crate::uploads::telemetry())
        .with_small_file_upload(true);
    match AppDirs::new().and_then(|dirs| crate::sdkcache::SdkCache::shared(&dirs)) {
        Ok(cache) => {
            let key = passphrases.derive_secret(ENTITY_CACHE_PURPOSE);
            client.with_entity_repository(EncryptedCacheRepository::shared(cache, key.to_vec()))
        }
        Err(e) => {
            tracing::warn!(error = %e, "persistent SDK entity cache unavailable; using memory");
            client
        }
    }
}

/// Write any rotation of the session's tokens that has not reached the keyring
/// yet. A best-effort last chance before the process exits.
///
/// Rotations are written as they happen (see [`register_refresh_handler`]), so
/// this usually has nothing to do. It never writes the session's current
/// tokens for their own sake: the blob may by now belong to a newer login, or
/// hold a newer rotation, and writing them would put a spent refresh token
/// over a live one.
pub fn persist(session: &ProtonApiSession) -> Result<()> {
    let sink = TOKEN_SINKS
        .lock()
        .get(session.session_id().as_str())
        .cloned();
    match sink {
        Some(sink) => sink.flush(),
        None => Ok(()),
    }
}

/// Whether the keyring holds a session newer than any this process runs on:
/// another login, or one of this process's sessions rotated by another
/// process (`pdfs unlock` resumes the same login and may refresh it).
///
/// The refresh token this process holds is spent then, and Proton refuses it
/// as if the session were gone. A daemon asks this before it reports the
/// session expired, and resumes the stored one instead.
pub fn stored_session_is_newer() -> bool {
    // Nothing to compare with, and no keyring to wake up for it.
    if TOKEN_SINKS.lock().is_empty() {
        return false;
    }
    let Ok(stored) = load() else {
        return false;
    };
    let sinks = TOKEN_SINKS.lock();
    match sinks.get(&stored.session_id) {
        Some(sink) => sink.state.lock().stored_refresh != stored.refresh_token,
        None => !sinks.is_empty(),
    }
}

/// Whether a session in this process holds refreshed tokens the keyring has
/// not taken yet. They are retried and kept in the kernel keyring meanwhile,
/// which a reboot clears, so the user is asked to unlock the keyring (B61).
pub fn tokens_unsaved() -> bool {
    TOKEN_SINKS
        .lock()
        .values()
        .any(|sink| sink.state.lock().unsaved.is_some())
}

/// Where each live session in this process writes its rotated tokens, by
/// session id, for [`persist`] to find.
static TOKEN_SINKS: parking_lot::Mutex<BTreeMap<String, Arc<TokenSink>>> =
    parking_lot::Mutex::new(BTreeMap::new());

/// One session's rotated tokens on their way to the keyring.
///
/// Proton refresh tokens are single-use, so a rotation has to reach the
/// keyring, and it must reach only the blob it belongs to. That is the blob of
/// this session id that still holds the refresh token this session last knew
/// it to hold. Anything else means the blob moved on without this session: a
/// new login, or another session on the same login (`pdfs unlock`) that
/// rotated first. Writing into it would replace a live refresh token with a
/// spent one, and the next start fails with `InvalidRefreshToken` (issue #35).
struct TokenSink {
    session_id: String,
    state: parking_lot::Mutex<SinkState>,
    /// Whether a thread is retrying a write the keyring refused.
    retrying: AtomicBool,
}

/// How long to wait before each new try at a write the keyring refused; the
/// last delay repeats until it succeeds. A locked or restarting keyring
/// usually comes back within seconds, and one that does not must not be asked
/// in a tight loop.
const KEYRING_RETRY: [Duration; 4] = [
    Duration::from_secs(1),
    Duration::from_secs(5),
    Duration::from_secs(30),
    Duration::from_secs(300),
];

struct SinkState {
    /// The refresh token the blob holds for this session, as far as this
    /// session knows: the one it started from, or the last one it wrote.
    stored_refresh: String,
    /// The latest rotation, until the keyring has taken it.
    unsaved: Option<Tokens>,
    /// Whether `unsaved` is also in [`kernelkey::UNSAVED_TOKENS`].
    kept: bool,
}

/// A rotation the keyring refused, as kept in the kernel keyring until it is
/// written: the tokens, and the blob they go into.
#[derive(Serialize, Deserialize)]
struct UnsavedRotation {
    session_id: String,
    /// The refresh token this rotation spent, which the blob still holds.
    spent: String,
    access_token: String,
    refresh_token: String,
}

impl UnsavedRotation {
    /// Whether `stored` is the blob this rotation was refused for, still
    /// holding the refresh token it spent.
    fn belongs_in(&self, stored: &StoredSession) -> bool {
        self.session_id == stored.session_id && self.spent == stored.refresh_token
    }
}

/// What became of a rotation offered to a stored blob.
#[derive(Debug, PartialEq, Eq)]
enum Rotation {
    /// The blob is this session's and took the tokens.
    Taken,
    /// The blob moved on without this session; it is left alone.
    MovedOn,
}

/// Put `tokens` into `stored` if it is still this session's blob: the same
/// session id, holding the refresh token this session last left in it, or
/// already holding this very rotation (another process wrote it first).
fn take_rotation(
    stored: &mut StoredSession,
    session_id: &str,
    stored_refresh: &str,
    tokens: &Tokens,
) -> Rotation {
    if stored.session_id != session_id
        || (stored.refresh_token != stored_refresh && stored.refresh_token != tokens.refresh_token)
    {
        return Rotation::MovedOn;
    }
    stored.access_token = tokens.access_token.clone();
    stored.refresh_token = tokens.refresh_token.clone();
    Rotation::Taken
}

impl TokenSink {
    fn new(session_id: &str, stored_refresh: String) -> Self {
        Self {
            session_id: session_id.to_owned(),
            state: parking_lot::Mutex::new(SinkState {
                stored_refresh,
                unsaved: None,
                kept: false,
            }),
            retrying: AtomicBool::new(false),
        }
    }

    /// Take a new rotation and try to write it. If the keyring refuses, keep
    /// trying in the background: until then the only live refresh token is in
    /// memory, and a stop that cannot write it either loses the session
    /// (`docs/BUGS.md` B61).
    fn rotated(self: &Arc<Self>, tokens: Tokens) -> Result<()> {
        self.state.lock().unsaved = Some(tokens);
        let written = self.flush();
        if let Err(e) = &written {
            tracing::error!(
                error = %e,
                "the keyring refused the refreshed session tokens; retrying"
            );
            self.keep_in_kernel();
            self.retry_in_background();
        }
        written
    }

    /// Keep the unsaved rotation in the kernel keyring too, so a process that
    /// dies before the retry lands does not take the only live refresh token
    /// with it. The next resume puts it back (see [`resume_stored`]).
    fn keep_in_kernel(&self) {
        let mut state = self.state.lock();
        let Some(tokens) = &state.unsaved else {
            return;
        };
        let unsaved = UnsavedRotation {
            session_id: self.session_id.clone(),
            spent: state.stored_refresh.clone(),
            access_token: tokens.access_token.clone(),
            refresh_token: tokens.refresh_token.clone(),
        };
        let Ok(json) = serde_json::to_vec(&unsaved).map(Zeroizing::new) else {
            return;
        };
        match kernelkey::UNSAVED_TOKENS.store(&json) {
            Ok(()) => state.kept = true,
            Err(e) => tracing::error!(
                error = %e,
                "the kernel keyring refused them too; if this process stops first, \
                 the next start needs `pdfs login`"
            ),
        }
    }

    /// Retry the unsaved rotation on [`KEYRING_RETRY`] until it is written or
    /// has nowhere left to go. One thread per sink; a newer rotation simply
    /// replaces what it is retrying.
    fn retry_in_background(self: &Arc<Self>) {
        if self.retrying.swap(true, Ordering::SeqCst) {
            return;
        }
        let sink = Arc::clone(self);
        let spawned = std::thread::Builder::new()
            .name("pdfs-keyring-retry".into())
            .spawn(move || {
                loop {
                    let delays = KEYRING_RETRY
                        .into_iter()
                        .chain(std::iter::repeat(KEYRING_RETRY[KEYRING_RETRY.len() - 1]));
                    for delay in delays {
                        std::thread::sleep(delay);
                        match sink.flush() {
                            Ok(()) => break,
                            Err(e) => tracing::debug!(error = %e, ?delay, "keyring still refuses"),
                        }
                    }
                    sink.retrying.store(false, Ordering::SeqCst);
                    // A rotation refused after the last try succeeded found
                    // this thread still running, and started none of its own.
                    if sink.state.lock().unsaved.is_none()
                        || sink.retrying.swap(true, Ordering::SeqCst)
                    {
                        return;
                    }
                }
            });
        if let Err(e) = spawned {
            self.retrying.store(false, Ordering::SeqCst);
            tracing::error!(error = %e, "could not start retrying the keyring write");
        }
    }

    /// Write the unsaved rotation, if there is one. A blob that moved on drops
    /// it. A missing blob is retried: some Secret Service providers also report
    /// locked or temporarily hidden items as absent. Never recreate it here.
    fn flush(&self) -> Result<()> {
        let mut state = self.state.lock();
        let Some(tokens) = state.unsaved.clone() else {
            return Ok(());
        };
        let mut stored = load()?;
        match take_rotation(
            &mut stored,
            &self.session_id,
            &state.stored_refresh,
            &tokens,
        ) {
            Rotation::Taken => {
                write_stored(&stored)?;
                tracing::info!(
                    refresh = %fingerprint(&tokens.refresh_token),
                    "successfully auto-persisted refreshed tokens in keyring"
                );
                state.stored_refresh = tokens.refresh_token;
            }
            Rotation::MovedOn => {
                tracing::info!(
                    "the stored session has moved on; not writing this session's tokens over it"
                );
            }
        }
        state.settle();
        Ok(())
    }
}

impl SinkState {
    /// The unsaved rotation has gone where it can: drop it, and its copy in
    /// the kernel keyring.
    fn settle(&mut self) {
        self.unsaved = None;
        if std::mem::take(&mut self.kept) {
            let _ = kernelkey::UNSAVED_TOKENS.clear();
        }
    }
}

/// Persist rotated tokens the moment the session obtains them.
///
/// `stored_refresh` is the refresh token the keyring holds for this session
/// now. The handler re-reads the stored blob instead of capturing one, so it
/// cannot write back a stale copy over a later unlock or lock, and it writes
/// only into a blob that is still this session's (see [`TokenSink`]), so it
/// cannot resurrect a logged-out session or overwrite a newer login.
fn register_refresh_handler(session: &ProtonApiSession, stored_refresh: String) -> Arc<TokenSink> {
    let session_id = session.session_id().as_str();
    let sink = Arc::new(TokenSink::new(session_id, stored_refresh));
    TOKEN_SINKS
        .lock()
        .insert(session_id.to_owned(), Arc::clone(&sink));
    let handler = Arc::clone(&sink);
    session.http().set_on_tokens_refreshed(move |tokens| {
        // A refusal is logged and retried by the sink itself.
        let _ = handler.rotated(tokens);
    });
    sink
}

#[cfg(test)]
mod tests {
    use super::*;

    fn passphrases() -> KeyPassphrases {
        let mut p = KeyPassphrases::new();
        p.insert("key-a", b"alpha".to_vec());
        p.insert("key-b", vec![0, 255, 7]);
        p
    }

    fn blob(extra: &str) -> String {
        format!(
            r#"{{"session_id":"s","username":"u","user_id":"i","access_token":"a",
            "refresh_token":"r","scopes":[],"password_mode":2{extra}}}"#
        )
    }

    fn challenge() -> HumanVerification {
        serde_json::from_str(
            r#"{"HumanVerificationToken":"ab+c/d=","HumanVerificationMethods":["captcha","email"]}"#,
        )
        .unwrap()
    }

    #[test]
    fn the_browser_gets_the_full_verification_page() {
        assert_eq!(
            browser_verification_url(&challenge()),
            "https://verify.proton.me/?methods=captcha,email&token=ab%2Bc%2Fd%3D"
        );
    }

    /// The browser keeps the page's token, so the retry replays the challenge
    /// itself, typed with every method the page offered.
    #[test]
    fn a_browser_verification_retries_with_the_challenge_token() {
        let credential = browser_verified(&challenge());
        assert_eq!(credential.token, "ab+c/d=");
        assert_eq!(credential.method, "captcha,email");
    }

    #[test]
    fn passphrases_survive_the_blob_encoding() {
        let decoded = decode(&encode(&passphrases())).expect("decodes");
        assert_eq!(decoded, passphrases());
    }

    #[test]
    fn passphrases_survive_the_kernel_payload_encoding() {
        let decoded = decode_secret(&encode_secret(&passphrases())).expect("decodes");
        assert_eq!(decoded, passphrases());
    }

    #[test]
    fn corrupt_or_empty_secrets_read_as_absent() {
        assert!(decode_secret(b"not json").is_none());
        assert!(decode(&BTreeMap::new()).is_none());
        assert!(decode(&BTreeMap::from([("k".into(), "!!!".into())])).is_none());
    }

    #[test]
    fn legacy_blob_is_read_but_its_password_is_never_written_back() {
        let stored: StoredSession =
            serde_json::from_str(&blob(r#","mailbox_password":"hunter2""#)).unwrap();
        assert_eq!(stored.mailbox_password, "hunter2");
        assert!(stored.key_passphrases.is_none());

        let written = serde_json::to_string(&stored).unwrap();
        assert!(!written.contains("hunter2"));
        assert!(!written.contains("mailbox_password"));
    }

    #[test]
    fn a_session_remembers_its_server_and_older_blobs_are_protons() {
        let proton: StoredSession = serde_json::from_str(&blob("")).unwrap();
        assert_eq!(proton.server().unwrap(), None);
        assert!(!serde_json::to_string(&proton).unwrap().contains("server"));
        let resumed = resume_config(&proton).unwrap();
        assert_eq!(resumed.config.base_url, base_config().base_url);
        assert!(resumed.public_link_base.is_none());

        // Never Proton's by default: that would hand these tokens to it.
        let broken: StoredSession =
            serde_json::from_str(&blob(r#","server":"not a url""#)).unwrap();
        assert!(broken.server().is_err());
        assert!(resume_config(&broken).is_err());
    }

    /// A session made on a server by the Axion build is refused by the
    /// Proton build, never resumed against Proton.
    #[cfg(not(feature = "axion"))]
    #[test]
    fn the_proton_build_refuses_a_session_on_another_server() {
        let own: StoredSession =
            serde_json::from_str(&blob(r#","server":"http://127.0.0.1:8080/""#)).unwrap();
        let error = resume_config(&own).unwrap_err().to_string();
        assert!(error.contains("Axion build"), "{error}");
    }

    #[cfg(feature = "axion")]
    #[test]
    fn the_axion_build_resumes_a_session_on_its_server() {
        let own: StoredSession =
            serde_json::from_str(&blob(r#","server":"http://127.0.0.1:8080/""#)).unwrap();
        let server = own.server().unwrap().expect("a server");
        assert_eq!(server.base_url(), "http://127.0.0.1:8080/");
        let written = serde_json::to_string(&own).unwrap();
        assert!(written.contains(r#""server":"http://127.0.0.1:8080/""#));
        let resumed = resume_config(&own).unwrap();
        assert_eq!(resumed.config.base_url, "http://127.0.0.1:8080/");
        assert!(resumed.config.verification_base.is_none());
        assert_eq!(
            resumed.public_link_base.as_deref(),
            Some("http://127.0.0.1:8080")
        );
    }

    /// Proton's public SRP modulus key, as a key a server pinned.
    #[cfg(feature = "axion")]
    const PINNED_KEY: &str = "-----BEGIN PGP PUBLIC KEY BLOCK-----

xjMEXAHLgxYJKwYBBAHaRw8BAQdAFurWXXwjTemqjD7CXjXVyKf0of7n9Ctm
L8v9enkzggHNEnByb3RvbkBzcnAubW9kdWx1c8J3BBAWCgApBQJcAcuDBgsJ
BwgDAgkQNQWFxOlRjyYEFQgKAgMWAgECGQECGwMCHgEAAPGRAP9sauJsW12U
MnTQUZpsbJb53d0Wv55mZIIiJL2XulpWPQD/V6NglBd96lZKBmInSXX/kXat
Sv+y0io+LR8i2+jV+AbOOARcAcuDEgorBgEEAZdVAQUBAQdAeJHUz1c9+KfE
kSIgcBRE3WuXC4oj5a2/U3oASExGDW4DAQgHwmEEGBYIABMFAlwBy4MJEDUF
hcTpUY8mAhsMAAD/XQD8DxNI6E78meodQI+wLsrKLeHn32iLvUqJbVDhfWSU
WO4BAMcm1u02t4VKw++ttECPt+HUgPUq5pqQWe5Q2cW4TMsE
=Y4Mw
-----END PGP PUBLIC KEY BLOCK-----";

    /// Logging out used to drop the only copy of a server's pin with the
    /// session, so the next sign-in trusted whatever key the server offered.
    #[cfg(feature = "axion")]
    #[test]
    fn a_pin_survives_logout_and_is_checked_at_the_next_login() {
        use axion_client::Pinned;

        let _turn = mock_keyring();
        let server = Server::parse("https://nas.example/").unwrap().unwrap();
        let pin = Pinned {
            server: server.base_url().to_owned(),
            modulus_key: Some(PINNED_KEY.to_owned()),
            public_link_base: "https://nas.example".into(),
        }
        .encode();
        // A sign-in keeps the pin with its session and in the book.
        let mut stored = stored_with("r");
        stored.server = Some(server.base_url().to_owned());
        stored.server_pin = Some(pin.clone());
        write_stored(&stored).unwrap();
        remember_pin(&pin).unwrap();
        // A later sign-in whose server offers no key keeps the first one.
        let keyless = Pinned {
            modulus_key: None,
            ..Pinned::decode(&pin).unwrap()
        };
        remember_pin(&keyless.encode()).unwrap();

        forget_session().unwrap();
        assert!(matches!(load(), Err(Error::NotLoggedIn)));

        let earlier = earlier_pin(&server).expect("the pin outlives the session");
        let fingerprint = Pinned::decode(&earlier).unwrap().fingerprint();
        assert!(fingerprint.is_some());
        assert_eq!(
            fingerprint,
            Pinned::decode(&pin).unwrap().fingerprint(),
            "the next sign-in checks the key pinned first"
        );
        let other = Server::parse("https://other.example/").unwrap().unwrap();
        assert!(earlier_pin(&other).is_none());
    }

    #[test]
    fn locked_blob_has_no_passphrases_field() {
        let stored: StoredSession = serde_json::from_str(&blob("")).unwrap();
        assert!(
            serde_json::to_string(&stored)
                .unwrap()
                .find("key_passphrases")
                .is_none()
        );
    }

    #[test]
    fn stored_passphrases_win_over_the_kernel_keyring() {
        let mut stored: StoredSession = serde_json::from_str(&blob("")).unwrap();
        stored.key_passphrases = Some(encode(&passphrases()));
        let (found, origin) = find_passphrases(&stored).unwrap().unwrap();
        assert_eq!(origin, KeyState::Stored);
        assert_eq!(found, passphrases());
    }

    fn tokens(access: &str, refresh: &str) -> Tokens {
        Tokens {
            access_token: access.into(),
            refresh_token: refresh.into(),
        }
    }

    #[test]
    fn own_session_tokens_are_written() {
        let mut stored: StoredSession = serde_json::from_str(&blob("")).unwrap();
        assert_eq!(
            take_rotation(&mut stored, "s", "r", &tokens("a2", "r2")),
            Rotation::Taken
        );
        assert_eq!(stored.access_token, "a2");
        assert_eq!(stored.refresh_token, "r2");
    }

    /// Issue #35: `pdfs login` stores a new session and restarts the daemon,
    /// and the old daemon's stop wrote its spent tokens into the new blob.
    #[test]
    fn tokens_of_another_session_are_not_written() {
        let mut stored: StoredSession = serde_json::from_str(&blob("")).unwrap();
        assert_eq!(
            take_rotation(&mut stored, "old", "r", &tokens("a2", "r2")),
            Rotation::MovedOn
        );
        assert_eq!(stored.refresh_token, "r");
    }

    /// `pdfs unlock` resumes a second session on the same login. Once it has
    /// rotated, the daemon's copy of the refresh token is spent.
    #[test]
    fn tokens_are_not_written_over_a_newer_rotation_of_the_same_session() {
        let mut stored: StoredSession = serde_json::from_str(&blob("")).unwrap();
        assert_eq!(
            take_rotation(&mut stored, "s", "spent", &tokens("a2", "r2")),
            Rotation::MovedOn
        );
        assert_eq!(stored.refresh_token, "r");
    }

    /// `pdfs unlock` wrote this very rotation first, from the same session.
    #[test]
    fn a_rotation_already_in_the_blob_is_taken() {
        let mut stored = stored_with("r2");
        assert_eq!(
            take_rotation(&mut stored, "s", "r", &tokens("a2", "r2")),
            Rotation::Taken
        );
    }

    /// The keyring is one store per process, so the tests that use it,
    /// through `keyring-core`'s in-memory store, take turns.
    fn mock_keyring() -> parking_lot::MutexGuard<'static, ()> {
        let turn = KEYRING.lock();
        let store: Arc<keyring_core::CredentialStore> = keyring_core::mock::Store::new().unwrap();
        *MOCK_STORE.lock() = Some(Arc::clone(&store));
        keyring_core::set_default_store(store);
        keyring().disconnect();
        turn
    }

    /// The tests' in-memory store when they set one, so a reconnect finds the
    /// same entries; the real Secret Service otherwise.
    pub(super) fn connect_keyring_store() -> keyring_core::Result<Arc<keyring_core::CredentialStore>>
    {
        KEYRING_CONNECTS.fetch_add(1, Ordering::SeqCst);
        match MOCK_STORE.lock().clone() {
            Some(store) => Ok(store),
            None => Ok(dbus_secret_service_keyring_store::Store::new()?),
        }
    }

    /// Run `op` on the entry `service`/`user` of the real Secret Service.
    fn with_keyring_entry<T: Send + 'static>(
        store: &KeyringStore,
        user: &str,
        op: impl Fn(&Entry) -> keyring_core::Result<T> + Send + 'static,
    ) -> Result<T> {
        Ok(store.with_entry(user, op)?)
    }

    static KEYRING: parking_lot::Mutex<()> = parking_lot::Mutex::new(());

    /// The in-memory store a reconnect hands out, so it finds the same
    /// entries; `None` connects to the real Secret Service.
    pub(super) static MOCK_STORE: parking_lot::Mutex<Option<Arc<keyring_core::CredentialStore>>> =
        parking_lot::Mutex::new(None);

    /// How many times a store was connected.
    pub(super) static KEYRING_CONNECTS: std::sync::atomic::AtomicUsize =
        std::sync::atomic::AtomicUsize::new(0);

    /// The session's entry, to make its next call fail.
    fn keyring_entry() -> Entry {
        Entry::new(crate::config::KEYRING_SERVICE, KEYRING_USER).unwrap()
    }

    /// Make the session entry's next call fail with `error`.
    fn fail_next(error: keyring_core::Error) {
        keyring_entry()
            .as_any()
            .downcast_ref::<keyring_core::mock::Cred>()
            .unwrap()
            .set_error(error);
    }

    fn no_session() -> keyring_core::Error {
        keyring_core::Error::PlatformFailure(
            std::io::Error::other("The session does not exist (NoSession)").into(),
        )
    }

    /// B285: a restarted Secret Service no longer knows the process's
    /// session, and every call on it failed until the process restarted.
    #[test]
    fn a_dropped_secret_service_session_is_reconnected_and_retried() {
        let _turn = mock_keyring();
        write_stored(&stored_with("r")).unwrap();
        let connects = KEYRING_CONNECTS.load(Ordering::SeqCst);

        fail_next(no_session());
        assert_eq!(load().unwrap().refresh_token, "r");
        assert_eq!(KEYRING_CONNECTS.load(Ordering::SeqCst), connects + 1);

        fail_next(no_session());
        write_stored(&stored_with("r2")).unwrap();
        assert_eq!(load().unwrap().refresh_token, "r2");
        assert_eq!(KEYRING_CONNECTS.load(Ordering::SeqCst), connects + 2);
    }

    #[test]
    fn a_rotation_lands_at_once_after_the_keyring_restarts() {
        let _turn = mock_keyring();
        write_stored(&stored_with("r")).unwrap();
        let sink = Arc::new(TokenSink::new("s", "r".into()));

        fail_next(no_session());
        sink.rotated(tokens("a2", "r2")).unwrap();
        assert_eq!(load().unwrap().refresh_token, "r2");
        assert!(sink.state.lock().unsaved.is_none());
    }

    /// A locked keyring or a dismissed prompt is no fault of the connection.
    #[test]
    fn a_locked_keyring_is_not_reconnected() {
        let _turn = mock_keyring();
        write_stored(&stored_with("r")).unwrap();
        let connects = KEYRING_CONNECTS.load(Ordering::SeqCst);

        fail_next(keyring_core::Error::NoStorageAccess(
            std::io::Error::other("locked").into(),
        ));
        assert!(matches!(
            load(),
            Err(Error::Keyring(keyring_core::Error::NoStorageAccess(_)))
        ));
        assert_eq!(KEYRING_CONNECTS.load(Ordering::SeqCst), connects);
        assert_eq!(load().unwrap().refresh_token, "r");
    }

    /// The real Secret Service, restarted between two calls on one store.
    ///
    /// Run inside a throwaway session bus, never against the desktop's
    /// keyring. With gnome-keyring:
    ///
    /// ```sh
    /// echo -n pw | gnome-keyring-daemon --unlock --components=secrets
    /// PDFS_SECRET_SERVICE_RESTART_TEST=1 \
    /// PDFS_RESTART_PROVIDER='echo -n pw | gnome-keyring-daemon --replace --unlock --components=secrets' \
    /// cargo test -p pdfs-core real_secret_service -- --ignored
    /// ```
    #[test]
    #[ignore = "needs a throwaway Secret Service; see the doc comment"]
    fn real_secret_service_survives_a_provider_restart() {
        if std::env::var_os("PDFS_SECRET_SERVICE_RESTART_TEST").is_none() {
            return;
        }
        let restart = std::env::var("PDFS_RESTART_PROVIDER").expect("PDFS_RESTART_PROVIDER");
        let _turn = KEYRING.lock();
        *MOCK_STORE.lock() = None;
        keyring_core::unset_default_store();
        let user = "restart";
        let service = &KeyringStore::with_connector("pdfs-test", Arc::new(connect_keyring_store));

        with_keyring_entry(service, user, |e| e.set_password("before")).unwrap();
        let status = std::process::Command::new("sh")
            .args(["-c", &restart])
            .status()
            .unwrap();
        assert!(status.success(), "restarting the provider failed");
        std::thread::sleep(Duration::from_secs(1));

        let connects = KEYRING_CONNECTS.load(Ordering::SeqCst);
        let read = with_keyring_entry(service, user, |e| e.get_password()).unwrap();
        assert_eq!(read, "before");
        assert_eq!(
            KEYRING_CONNECTS.load(Ordering::SeqCst),
            connects + 1,
            "the provider kept the old session, so nothing was tested"
        );
        with_keyring_entry(service, user, |e| e.set_password("after")).unwrap();
        let read = with_keyring_entry(service, user, |e| e.get_password()).unwrap();
        assert_eq!(read, "after");
        with_keyring_entry(service, user, |e| e.delete_credential()).unwrap();
        keyring_core::unset_default_store();
    }

    /// B291: every save after the first replaces the keyring item, so a
    /// provider that keeps an edited secret only in memory (oo7 before 0.7.0)
    /// still has the last one after a restart, and only one item is left.
    ///
    /// Run like [`real_secret_service_survives_a_provider_restart`], in a
    /// throwaway session bus only.
    #[test]
    #[ignore = "needs a throwaway Secret Service; see real_secret_service_survives_a_provider_restart"]
    fn real_secret_service_keeps_the_last_save_across_a_provider_restart() {
        if std::env::var_os("PDFS_SECRET_SERVICE_RESTART_TEST").is_none() {
            return;
        }
        let restart = std::env::var("PDFS_RESTART_PROVIDER").expect("PDFS_RESTART_PROVIDER");
        let _turn = KEYRING.lock();
        *MOCK_STORE.lock() = None;
        keyring_core::unset_default_store();
        keyring().disconnect();

        for refresh in ["r1", "r2", "r3"] {
            write_stored(&stored_with(refresh)).unwrap();
        }
        let status = std::process::Command::new("sh")
            .args(["-c", &restart])
            .status()
            .unwrap();
        assert!(status.success(), "restarting the provider failed");
        std::thread::sleep(Duration::from_secs(1));

        assert_eq!(load().unwrap().refresh_token, "r3");
        let ss =
            dbus_secret_service::SecretService::connect(dbus_secret_service::EncryptionType::Plain)
                .unwrap();
        let found = ss
            .search_items(std::collections::HashMap::from([
                ("service", crate::config::KEYRING_SERVICE),
                ("username", KEYRING_USER),
            ]))
            .unwrap();
        assert_eq!(found.unlocked.len() + found.locked.len(), 1);
        with_keyring(|e| e.delete_credential()).unwrap();
        keyring_core::unset_default_store();
    }

    fn stored_with(refresh: &str) -> StoredSession {
        serde_json::from_str(&blob("").replace(r#""r""#, &format!("{refresh:?}"))).unwrap()
    }

    #[test]
    fn a_sink_keeps_writing_its_own_rotations_and_stops_at_a_new_login() {
        let _turn = mock_keyring();
        write_stored(&stored_with("r")).unwrap();

        let sink = Arc::new(TokenSink::new("s", "r".into()));
        sink.rotated(tokens("a2", "r2")).unwrap();
        sink.rotated(tokens("a3", "r3")).unwrap();
        assert_eq!(load().unwrap().refresh_token, "r3");

        // A new login replaces the blob; the old session's next rotation, and
        // its stop, leave it alone.
        let mut login = stored_with("fresh");
        login.session_id = "new".into();
        write_stored(&login).unwrap();
        sink.rotated(tokens("a4", "r4")).unwrap();
        sink.flush().unwrap();
        let now = load().unwrap();
        assert_eq!(now.session_id, "new");
        assert_eq!(now.refresh_token, "fresh");
    }

    /// `pdfs unlock` rotated the daemon's session behind its back: the
    /// daemon's refresh token is spent, and the keyring holds the live one.
    #[test]
    fn a_session_rotated_by_another_process_is_newer_in_the_keyring() {
        let _turn = mock_keyring();
        write_stored(&stored_with("r")).unwrap();
        TOKEN_SINKS
            .lock()
            .insert("s".into(), Arc::new(TokenSink::new("s", "r".into())));
        assert!(!stored_session_is_newer());

        write_stored(&stored_with("r2")).unwrap();
        assert!(stored_session_is_newer());

        let mut login = stored_with("fresh");
        login.session_id = "new".into();
        write_stored(&login).unwrap();
        assert!(stored_session_is_newer());
        TOKEN_SINKS.lock().remove("s");
    }

    /// B61: a rotation the keyring refused lived only in memory.
    #[test]
    fn a_rotation_the_keyring_refused_is_written_once_it_takes_it() {
        let _turn = mock_keyring();
        write_stored(&stored_with("r")).unwrap();
        let sink = Arc::new(TokenSink::new("s", "r".into()));

        fail_next(keyring_core::Error::NoStorageAccess(
            std::io::Error::other("locked").into(),
        ));
        assert!(sink.rotated(tokens("a2", "r2")).is_err());
        // Until it is written, a stop does not lose it: the next resume finds
        // it in the kernel keyring, where one is offered.
        let kept = sink.state.lock().kept;
        if kept {
            assert_eq!(
                recover_unsaved(&stored_with("r")).unwrap().refresh_token,
                "r2"
            );
        }

        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while load().unwrap().refresh_token != "r2" {
            assert!(
                std::time::Instant::now() < deadline,
                "the retry never wrote the rotation"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(sink.state.lock().unsaved.is_none());
        if kept {
            assert!(kernelkey::UNSAVED_TOKENS.load().unwrap().is_none());
        }
    }

    /// oo7 0.7.0 reports a locked collection's items as absent (upstream #614).
    /// Treating that as logout loses the only live tokens (B284, issue #78).
    #[test]
    fn a_temporarily_missing_session_does_not_discard_a_rotation() {
        let _turn = mock_keyring();
        write_stored(&stored_with("r")).unwrap();
        let sink = Arc::new(TokenSink::new("s", "r".into()));
        fail_next(keyring_core::Error::NoEntry);

        assert!(sink.rotated(tokens("a2", "r2")).is_err());
        assert!(sink.state.lock().unsaved.is_some());
        assert_eq!(load().unwrap().refresh_token, "r");

        sink.flush().unwrap();
        assert_eq!(load().unwrap().refresh_token, "r2");
        assert!(sink.state.lock().unsaved.is_none());
    }

    #[test]
    fn retrying_a_missing_session_never_recreates_it_or_overwrites_a_new_login() {
        let _turn = mock_keyring();
        let sink = TokenSink::new("s", "r".into());
        sink.state.lock().unsaved = Some(tokens("a2", "r2"));

        assert!(matches!(sink.flush(), Err(Error::NotLoggedIn)));
        assert!(matches!(load(), Err(Error::NotLoggedIn)));
        assert!(sink.state.lock().unsaved.is_some());

        let mut login = stored_with("fresh");
        login.session_id = "new".into();
        write_stored(&login).unwrap();
        sink.flush().unwrap();
        assert!(sink.state.lock().unsaved.is_none());
        assert_eq!(load().unwrap().refresh_token, "fresh");
    }

    #[test]
    fn an_unsaved_rotation_goes_only_into_the_blob_it_was_refused_for() {
        let unsaved = UnsavedRotation {
            session_id: "s".into(),
            spent: "r".into(),
            access_token: "a2".into(),
            refresh_token: "r2".into(),
        };
        assert!(unsaved.belongs_in(&stored_with("r")));
        // Written since, by a retry or another process.
        assert!(!unsaved.belongs_in(&stored_with("r2")));
        let mut login = stored_with("r");
        login.session_id = "new".into();
        assert!(!unsaved.belongs_in(&login));
    }
}
