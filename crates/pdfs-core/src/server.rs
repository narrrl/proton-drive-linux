//! Which Drive server a sign-in talks to.
//!
//! This build is a Proton app: it signs in to Proton, and [`Server`] has no
//! values at all unless it is built with the `axion` feature, which adds
//! Axion, a self-hosted server that speaks the Proton Drive API (see
//! [`crate::axion`]). A stored session remembers the server it was made on
//! and always resumes there; a build that cannot reach that server refuses
//! the session instead of sending its tokens to Proton.

use proton_sdk::config::ProtonClientConfiguration;

#[cfg(not(feature = "axion"))]
use crate::error::Result;

#[cfg(feature = "axion")]
pub use crate::axion::{HiddenAlbums, Server};

/// A server other than Proton's. This build has none: see the module docs.
#[cfg(not(feature = "axion"))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Server {}

/// A server's own hidden albums. This build has no server: see the module
/// docs.
#[cfg(not(feature = "axion"))]
#[derive(Debug)]
pub enum HiddenAlbums {}

#[cfg(not(feature = "axion"))]
impl HiddenAlbums {
    pub fn new(server: &Server, _session: &proton_sdk::session::ProtonApiSession) -> Self {
        match *server {}
    }

    pub async fn list(&self, _volume: &str) -> Result<Vec<String>> {
        match *self {}
    }

    pub async fn set(&self, _volume: &str, _album: &str, _hidden: bool) -> Result<()> {
        match *self {}
    }
}

/// What a fresh sign-in on a server leaves to keep with the session.
#[derive(Debug, Clone)]
pub struct Connected {
    pub config: ProtonClientConfiguration,
    /// Opaque to everything but [`Server::resume`]: what was trusted on
    /// first use, and how to reach the server offline.
    pub pin: Option<String>,
}

/// How a stored session reaches its server again.
#[derive(Debug, Clone)]
pub struct Resumed {
    pub config: ProtonClientConfiguration,
    /// Where the server serves public links; `None` keeps Proton's.
    pub public_link_base: Option<String>,
}

#[cfg(not(feature = "axion"))]
impl Server {
    /// Read a server address as a person types it: empty, `proton` and
    /// Proton's own addresses give `None`; anything else is refused.
    pub fn parse(input: &str) -> Result<Option<Self>> {
        let input = input.trim();
        if input.is_empty()
            || input.eq_ignore_ascii_case("proton")
            || proton_sdk::config::is_proton_url(input)
        {
            return Ok(None);
        }
        Err(crate::error::Error::Other(PROTON_ONLY.to_owned()))
    }

    pub fn base_url(&self) -> &str {
        match *self {}
    }

    pub fn is_plaintext(&self) -> bool {
        match *self {}
    }

    pub(crate) async fn connect(
        &self,
        _base: ProtonClientConfiguration,
        _pin: Option<&str>,
    ) -> Result<Connected> {
        match *self {}
    }

    pub(crate) fn resume(
        &self,
        _base: ProtonClientConfiguration,
        _pin: Option<&str>,
    ) -> Result<Resumed> {
        match *self {}
    }
}

#[cfg(not(feature = "axion"))]
impl std::fmt::Display for Server {
    fn fmt(&self, _: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {}
    }
}

/// Why this build refuses a server address or a session made on one.
#[cfg(not(feature = "axion"))]
pub const PROTON_ONLY: &str = "this build of Proton Drive for Linux signs in to Proton only; \
     a self-hosted server such as Axion needs the Axion build";

#[cfg(all(test, not(feature = "axion")))]
mod tests {
    use super::*;

    #[test]
    fn only_proton_is_a_server() {
        for proton in ["", "  ", "proton", "Proton", "https://drive-api.proton.me/"] {
            assert!(Server::parse(proton).unwrap().is_none(), "{proton}");
        }
        for other in ["https://drive.example.org", "http://127.0.0.1:8080"] {
            let error = Server::parse(other).unwrap_err().to_string();
            assert!(error.contains("Axion build"), "{error}");
        }
    }
}
