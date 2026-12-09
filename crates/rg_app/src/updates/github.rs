//! The releases of the application's GitHub repository, read over HTTPS.

use std::fs::File;
use std::io::{Read as _, Write as _};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use rg_update::{ReleaseAsset, ReleaseSource, UpdateError};
use ureq::Agent;
use ureq::tls::{TlsConfig, TlsProvider};

/// How long a request may wait for the server before it gives up.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
/// How long a request may wait for the next bytes before it gives up.
const READ_TIMEOUT: Duration = Duration::from_secs(30);

/// The releases of a GitHub repository.
pub struct GithubReleases {
    /// `owner/name`.
    repository: String,
    agent: Agent,
}

impl GithubReleases {
    /// The repository this build updates from: `UPDATE_FEED=owner/name` when it was built, the
    /// workspace's own repository for a release build without it; `None` for a debug build
    /// without it or when it was set to anything else (an empty value turns checks off).
    pub fn of_this_build() -> Option<Self> {
        let configured = option_env!("UPDATE_FEED");
        if cfg!(debug_assertions) && configured.is_none() {
            return None;
        }
        feed(configured, env!("CARGO_PKG_REPOSITORY")).map(Self::new)
    }

    fn new(repository: &str) -> Self {
        let agent = Agent::config_builder()
            .tls_config(tls())
            .https_only(true)
            .timeout_connect(Some(CONNECT_TIMEOUT))
            .timeout_per_read(Some(READ_TIMEOUT))
            .user_agent(concat!("resume-generator/", env!("CARGO_PKG_VERSION")))
            .build()
            .new_agent();
        Self {
            repository: repository.to_owned(),
            agent,
        }
    }

    fn get(&self, url: &str) -> Result<ureq::http::Response<ureq::Body>, ureq::Error> {
        self.agent
            .get(url)
            .header("Accept", "application/vnd.github+json")
            .call()
    }
}

/// Rustls on the ring provider, trusting the Mozilla roots ureq carries.
fn tls() -> TlsConfig {
    // ring has no post-quantum key exchange, which is why rustls marks its provider deprecated;
    // the other provider needs cmake and an assembler to build on every platform.
    #[allow(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    TlsConfig::builder()
        .provider(TlsProvider::Rustls)
        .unversioned_rustls_crypto_provider(Arc::new(provider))
        .build()
}

/// The repository to update from: `configured` when the build named one, otherwise the GitHub
/// repository at `manifest`, the address in the workspace manifest.
fn feed<'a>(configured: Option<&'a str>, manifest: &'a str) -> Option<&'a str> {
    let feed = configured.unwrap_or_else(|| {
        manifest
            .trim_end_matches('/')
            .strip_prefix("https://github.com/")
            .unwrap_or_default()
    });
    is_repository(feed).then_some(feed)
}

/// Whether `feed` names a repository: `owner/name`, each of letters, digits, `-`, `_` and `.`.
fn is_repository(feed: &str) -> bool {
    let part = |text: &str| {
        !text.is_empty()
            && text
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    feed.split_once('/')
        .is_some_and(|(owner, name)| part(owner) && part(name))
}

fn network(error: impl std::fmt::Display) -> UpdateError {
    UpdateError::Network(error.to_string())
}

impl ReleaseSource for GithubReleases {
    fn latest_release(&self) -> Result<Option<String>, UpdateError> {
        let url = format!(
            "https://api.github.com/repos/{}/releases/latest",
            self.repository
        );
        match self.get(&url) {
            Ok(mut response) => response
                .body_mut()
                .read_to_string()
                .map(Some)
                .map_err(network),
            Err(ureq::Error::StatusCode(404)) => Ok(None),
            Err(error) => Err(network(error)),
        }
    }

    fn text(&self, url: &str) -> Result<String, UpdateError> {
        self.get(url)
            .and_then(|mut response| response.body_mut().read_to_string())
            .map_err(network)
    }

    fn download(
        &self,
        asset: &ReleaseAsset,
        to: &Path,
        progress: &mut dyn FnMut(u64),
    ) -> Result<(), UpdateError> {
        let io = |source| UpdateError::Io {
            path: to.to_path_buf(),
            source,
        };
        let mut response = self.get(&asset.url).map_err(network)?;
        // One byte past the size lets a longer body show as too large rather than cut off.
        let limit = asset.size.saturating_add(1);
        let mut body = response.body_mut().with_config().limit(limit).reader();
        let mut file = File::create(to).map_err(io)?;
        let mut buffer = vec![0; 64 * 1024];
        let mut received = 0;
        loop {
            let read = body.read(&mut buffer).map_err(network)?;
            if read == 0 {
                break;
            }
            received += read as u64;
            if received > asset.size {
                return Err(UpdateError::TooLarge(asset.name.clone()));
            }
            file.write_all(&buffer[..read]).map_err(io)?;
            progress(received);
        }
        file.sync_all().map_err(io)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_owner_and_name_make_a_repository() {
        assert!(is_repository("someone/resume-generator.desktop"));
        assert!(!is_repository("someone"));
        assert!(!is_repository("someone/"));
        assert!(!is_repository("some one/app"));
        assert!(!is_repository("someone/app/releases"));
    }

    #[test]
    fn a_build_updates_from_its_own_repository_unless_it_names_another_or_none() {
        let manifest = "https://github.com/someone/resume-generator";
        assert_eq!(feed(None, manifest), Some("someone/resume-generator"));
        assert_eq!(feed(Some("other/fork"), manifest), Some("other/fork"));
        assert_eq!(feed(Some(""), manifest), None);
        assert_eq!(feed(None, "https://example.com/someone/app"), None);
    }
}
