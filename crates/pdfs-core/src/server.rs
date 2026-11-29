//! Which Drive server a sign-in talks to.
//!
//! Proton's own API is the default. A self-hosted server that speaks the same
//! API (such as proton-drive-selfhosted) can be named instead, for a new
//! sign-in only: a stored session remembers the server it was made on and
//! always resumes there, so changing the setting never sends one server's
//! tokens to another.

use std::fmt;

use proton_sdk::config::DEFAULT_BASE_URL;

use crate::error::{Error, Result};

/// A server's API base URL, checked and written the way the SDK joins paths
/// onto it: `http` or `https`, a host, an optional path, one trailing slash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Server(String);

impl Server {
    /// Read a server address as a person types it.
    ///
    /// Empty, `proton` and Proton's own API address all mean the default and
    /// give `None`. Anything else must be an `http://` or `https://` URL with
    /// a host and no query, fragment or credentials.
    pub fn parse(input: &str) -> Result<Option<Self>> {
        let input = input.trim();
        if input.is_empty() || input.eq_ignore_ascii_case("proton") {
            return Ok(None);
        }
        let invalid = |why: &str| Error::Other(format!("not a server address ({why}): {input}"));
        let lower = input.to_ascii_lowercase();
        let rest_at = if lower.starts_with("https://") {
            "https://".len()
        } else if lower.starts_with("http://") {
            "http://".len()
        } else {
            return Err(invalid("it must start with https:// or http://"));
        };
        let rest = &input[rest_at..];
        if rest.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(invalid("it contains spaces"));
        }
        if rest.contains(['?', '#']) {
            return Err(invalid("it has a query or fragment"));
        }
        let host = rest.split('/').next().unwrap_or_default();
        if host.contains('@') {
            return Err(invalid("it has credentials in it"));
        }
        if host.is_empty() || host.starts_with(':') {
            return Err(invalid("it has no host"));
        }
        let url = format!("{}{}/", &lower[..rest_at], rest.trim_end_matches('/'));
        if url.eq_ignore_ascii_case(DEFAULT_BASE_URL) {
            return Ok(None);
        }
        Ok(Some(Self(url)))
    }

    /// The base URL to hand the SDK.
    pub fn base_url(&self) -> &str {
        &self.0
    }

    /// Whether requests to this server go unencrypted over the network: plain
    /// `http://` to anything but this machine. Drive content stays end-to-end
    /// encrypted either way, but the session's bearer tokens do not.
    pub fn is_plaintext(&self) -> bool {
        let Some(rest) = self.0.strip_prefix("http://") else {
            return false;
        };
        let authority = rest.split('/').next().unwrap_or_default();
        let host = match authority.strip_prefix('[') {
            Some(v6) => v6.split(']').next().unwrap_or_default(),
            None => authority.split(':').next().unwrap_or_default(),
        };
        let loopback = host.eq_ignore_ascii_case("localhost")
            || host
                .parse::<std::net::IpAddr>()
                .is_ok_and(|ip| ip.is_loopback());
        !loopback
    }
}

impl fmt::Display for Server {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(input: &str) -> Option<String> {
        Server::parse(input)
            .unwrap()
            .map(|s| s.base_url().to_owned())
    }

    #[test]
    fn empty_and_proton_mean_the_default() {
        assert_eq!(parsed(""), None);
        assert_eq!(parsed("  Proton "), None);
        assert_eq!(parsed(DEFAULT_BASE_URL), None);
        assert_eq!(parsed("https://drive-api.proton.me"), None);
    }

    #[test]
    fn addresses_get_one_trailing_slash_and_a_lowercase_scheme() {
        assert_eq!(
            parsed("HTTPS://drive.example.org").as_deref(),
            Some("https://drive.example.org/")
        );
        assert_eq!(
            parsed("http://127.0.0.1:8080//").as_deref(),
            Some("http://127.0.0.1:8080/")
        );
        assert_eq!(
            parsed("https://example.org/drive-api/").as_deref(),
            Some("https://example.org/drive-api/")
        );
    }

    #[test]
    fn malformed_addresses_are_refused() {
        for bad in [
            "drive.example.org",
            "ftp://example.org",
            "https://",
            "https://:8080",
            "https://user:pw@example.org",
            "https://example.org/?x=1",
            "https://example.org/#top",
            "https://exa mple.org",
        ] {
            assert!(Server::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn only_plain_http_off_this_machine_is_plaintext() {
        let server = |url: &str| Server::parse(url).unwrap().unwrap();
        assert!(server("http://192.168.1.5:8080").is_plaintext());
        assert!(server("http://nas.local").is_plaintext());
        assert!(!server("http://localhost:8080").is_plaintext());
        assert!(!server("http://127.0.0.1:8080").is_plaintext());
        assert!(!server("http://[::1]:8080").is_plaintext());
        assert!(!server("https://nas.local").is_plaintext());
    }
}
