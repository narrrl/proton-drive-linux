//! Axion: a self-hosted server that speaks the Proton Drive API. Only in
//! builds with the `axion` feature; a Proton build has none of this.
//!
//! Axion is not Proton. Its own API (`/axion/v1`) is reached through
//! axion-client, which also tells it apart from Proton before sign-in and
//! pins the key its SRP modulus is signed with on the first sign-in.

use std::fmt;

use axion_client::{AxionSession, Pinned, Pins, features};
use proton_sdk::config::ProtonClientConfiguration;
use proton_sdk::http::ApiHttpClient;
use proton_sdk::session::ProtonApiSession;
use tokio::sync::OnceCell;

use crate::error::{Error, Result};
use crate::server::{Connected, Resumed};

/// An Axion server's API base URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Server(axion_client::Server);

impl Server {
    /// Read a server address as a person types it. Empty, `proton` and
    /// Proton's own addresses give `None`.
    pub fn parse(input: &str) -> Result<Option<Self>> {
        axion_client::Server::parse(input)
            .map(|server| server.map(Self))
            .map_err(|e| Error::Other(e.to_string()))
    }

    /// The base URL to hand the SDK.
    pub fn base_url(&self) -> &str {
        self.0.base_url()
    }

    /// Whether requests to this server go unencrypted over the network:
    /// plain `http://` to anything but this machine.
    pub fn is_plaintext(&self) -> bool {
        self.0.is_plaintext()
    }

    /// Ask the server who it is and build the configuration for a fresh
    /// sign-in. `pin` is what was pinned on it before (see
    /// [`remember_pin`]): a changed modulus key is then refused.
    pub(crate) async fn connect(
        &self,
        base: ProtonClientConfiguration,
        pin: Option<&str>,
    ) -> Result<Connected> {
        let earlier = pin.and_then(|pin| Pinned::decode(pin).ok());
        let connection = axion_client::connect(&self.0, base, earlier.as_ref())
            .await
            .map_err(|e| match e {
                axion_client::Error::NotAxion(_) => Error::Other(format!(
                    "{} is not an Axion server; check the address",
                    self.0
                )),
                axion_client::Error::ModulusKeyChanged { .. } => Error::Other(format!(
                    "{} now signs in with a different key than before; \
                     ask its administrator before you trust it",
                    self.0
                )),
                other => Error::Other(format!("{} could not be reached: {other}", self.0)),
            })?;
        Ok(Connected {
            config: connection.config,
            pin: Some(connection.pinned.encode()),
        })
    }

    /// Rebuild a stored session's configuration without contacting the
    /// server. A session from before pins were kept trusts no extra key: it
    /// was made with Proton's modulus.
    pub(crate) fn resume(
        &self,
        base: ProtonClientConfiguration,
        pin: Option<&str>,
    ) -> Result<Resumed> {
        let resumed = axion_client::resume(&self.0, base, pin).map_err(|e| match e {
            axion_client::Error::PinMismatch => Error::Other(format!(
                "the stored session's pin is not for {}; sign in again",
                self.0
            )),
            other => Error::Other(format!("the stored session on {}: {other}", self.0)),
        })?;
        Ok(Resumed {
            config: resumed.config,
            public_link_base: Some(resumed.pinned.public_link_base),
        })
    }

    /// What `pins`, a saved pin book, holds for this server, as a pin for
    /// [`Self::connect`].
    pub(crate) fn pin_in(&self, pins: &str) -> Option<String> {
        Pins::decode(pins).get(&self.0).map(Pinned::encode)
    }
}

/// `pins`, a saved pin book (empty if none), with `pin` from a sign-in kept.
/// The book outlives sign-outs, so the key pinned at the first sign-in on a
/// server is checked again at the next one.
pub(crate) fn remember_pin(pins: Option<&str>, pin: &str) -> Result<String> {
    let pinned = Pinned::decode(pin).map_err(|e| Error::Other(e.to_string()))?;
    let mut book = pins.map(Pins::decode).unwrap_or_default();
    book.remember(pinned);
    Ok(book.encode())
}

/// Axion's hidden albums for a session on an Axion server: a hidden album
/// and its photos are missing from every Proton listing, so the gallery
/// asks here which albums are hidden, and hides or shows one here.
///
/// The server is asked what it offers on first use, not when this is made,
/// so opening the gallery works offline. A server without hidden albums
/// hides none, and refuses to hide one.
pub struct HiddenAlbums {
    http: ApiHttpClient,
    axion: OnceCell<Option<AxionSession>>,
}

impl HiddenAlbums {
    /// For `session`, made on `server`.
    pub fn new(server: &Server, session: &ProtonApiSession) -> Self {
        let _ = server;
        Self {
            http: session.http().clone(),
            axion: OnceCell::new(),
        }
    }

    async fn axion(&self) -> Result<Option<&AxionSession>> {
        let axion = self
            .axion
            .get_or_try_init(|| async {
                AxionSession::connect(&self.http)
                    .await
                    .map(|axion| axion.filter(|axion| axion.supports(features::HIDDEN_ALBUMS)))
            })
            .await
            .map_err(|e| Error::Other(format!("the server's hidden albums: {e}")))?;
        Ok(axion.as_ref())
    }

    /// The link IDs of the hidden albums of photos volume `volume`.
    pub async fn list(&self, volume: &str) -> Result<Vec<String>> {
        let Some(axion) = self.axion().await? else {
            return Ok(vec![]);
        };
        let albums = axion
            .hidden_albums(volume)
            .await
            .map_err(|e| Error::Other(format!("list hidden albums: {e}")))?;
        Ok(albums.into_iter().map(|album| album.link_id).collect())
    }

    /// Hide album `album` of photos volume `volume`, or show it again.
    pub async fn set(&self, volume: &str, album: &str, hidden: bool) -> Result<()> {
        let Some(axion) = self.axion().await? else {
            return Err(Error::Other(
                "this server cannot hide albums; update it".to_owned(),
            ));
        };
        axion
            .set_album_hidden(volume, album, hidden)
            .await
            .map_err(|e| Error::Other(format!("hide an album: {e}")))
    }
}

impl fmt::Debug for HiddenAlbums {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HiddenAlbums").finish_non_exhaustive()
    }
}

impl fmt::Display for Server {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> ProtonClientConfiguration {
        ProtonClientConfiguration::new("external-drive-pdfs@0.0.0")
    }

    #[test]
    fn proton_addresses_are_proton() {
        assert!(Server::parse("").unwrap().is_none());
        assert!(Server::parse("proton").unwrap().is_none());
        assert!(
            Server::parse("https://drive-api.proton.me/")
                .unwrap()
                .is_none()
        );
        assert!(Server::parse("ftp://nas.example").is_err());
    }

    #[test]
    fn a_session_from_before_pins_resumes_on_its_server_with_its_links() {
        let server = Server::parse("https://nas.example/api").unwrap().unwrap();
        let resumed = server.resume(base(), None).unwrap();
        assert_eq!(resumed.config.base_url, "https://nas.example/api/");
        assert!(resumed.config.verification_base.is_none());
        assert_eq!(
            resumed.public_link_base.as_deref(),
            Some("https://nas.example")
        );
    }

    #[test]
    fn a_pin_for_another_server_is_refused() {
        let server = Server::parse("https://nas.example/").unwrap().unwrap();
        let other = Pinned {
            server: "https://elsewhere.example/".into(),
            modulus_key: None,
            public_link_base: "https://elsewhere.example".into(),
        };
        assert!(server.resume(base(), Some(&other.encode())).is_err());
    }
}
