//! The releases of the application's GitHub repository, read over HTTPS.

use std::fs::File;
use std::io::{Read as _, Write as _};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use rg_update::{ReleaseSource, UpdateError};
use ureq::Agent;
use ureq::tls::{TlsConfig, TlsProvider};

/// How long a request may wait for the server before it gives up.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

/// The releases of a GitHub repository.
pub struct GithubReleases {
    /// `owner/name`.
    repository: String,
    agent: Agent,
}

impl GithubReleases {
    /// The repository this build was made to update from (`UPDATE_FEED=owner/name` when it was
    /// built); `None` for a build without one, which never checks.
    pub fn of_this_build() -> Option<Self> {
        option_env!("UPDATE_FEED")
            .filter(|feed| is_repository(feed))
            .map(Self::new)
    }

    fn new(repository: &str) -> Self {
        let agent = Agent::config_builder()
            .tls_config(tls())
            .timeout_connect(Some(CONNECT_TIMEOUT))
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
        url: &str,
        to: &Path,
        progress: &mut dyn FnMut(u64),
    ) -> Result<(), UpdateError> {
        let io = |source| UpdateError::Io {
            path: to.to_path_buf(),
            source,
        };
        let mut response = self.get(url).map_err(network)?;
        let mut body = response.body_mut().with_config().limit(u64::MAX).reader();
        let mut file = File::create(to).map_err(io)?;
        let mut buffer = vec![0; 64 * 1024];
        let mut received = 0;
        loop {
            let read = body.read(&mut buffer).map_err(network)?;
            if read == 0 {
                break;
            }
            file.write_all(&buffer[..read]).map_err(io)?;
            received += read as u64;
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
}
