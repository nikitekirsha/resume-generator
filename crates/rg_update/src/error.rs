use std::path::PathBuf;

use rg_i18n::{tr, trf};

/// Why a release could not be used. Its `Display` is English, for logs;
/// [`UpdateError::message`] words it for the person.
#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    /// A version is not `major.minor.patch` (with an optional leading `v`).
    #[error("\"{0}\" is not a version number")]
    InvalidVersion(String),
    /// The response of the release API is not a release.
    #[error("The release information is not readable: {0}")]
    MalformedRelease(String),
    /// The release is a draft or a pre-release, which updates never offer.
    #[error("Release {0} is not a published release")]
    NotPublished(String),
    /// The release has no package for the platform.
    #[error("Version {version} has no package for {platform}")]
    MissingPackage {
        /// The version of the release.
        version: String,
        /// The platform's name.
        platform: &'static str,
    },
    /// The release has no checksum file, so its packages cannot be verified.
    #[error("Version {0} has no checksums, so its package cannot be verified")]
    MissingChecksums(String),
    /// An asset is not served over HTTPS.
    #[error("The download address of {0} is not secure")]
    InsecureAddress(String),
    /// The checksum file does not list the package.
    #[error("The checksums do not list {0}")]
    NotListed(String),
    /// More arrived than the release says the file has.
    #[error("{0} is larger than the release says")]
    TooLarge(String),
    /// The file's hash is not the listed one.
    #[error("{0} does not match its checksum")]
    Mismatch(String),
    /// The release server could not be reached or answered with an error.
    #[error("{0}")]
    Network(String),
    /// The downloaded file could not be read.
    #[error("{path}: {source}")]
    Io {
        /// The file.
        path: PathBuf,
        /// What went wrong.
        source: std::io::Error,
    },
}

impl UpdateError {
    /// The failure as the person reads it, in the interface language.
    pub fn message(&self) -> String {
        match self {
            Self::InvalidVersion(version) => {
                trf("\"{version}\" is not a version number.", &[("version", version)])
            }
            Self::MalformedRelease(_) => tr("The release information could not be read.").into_owned(),
            Self::NotPublished(version) => {
                trf("Version {version} is not published yet.", &[("version", version)])
            }
            Self::MissingPackage { version, .. } => trf(
                "Version {version} has no download for this computer.",
                &[("version", version)],
            ),
            Self::MissingChecksums(version) => trf(
                "Version {version} has no checksums, so its download cannot be checked.",
                &[("version", version)],
            ),
            Self::InsecureAddress(name) => trf(
                "{name} is not offered over a secure connection.",
                &[("name", name)],
            ),
            Self::NotListed(name) => trf("The checksums do not list {name}.", &[("name", name)]),
            Self::TooLarge(name) => {
                trf("{name} is larger than the release says.", &[("name", name)])
            }
            Self::Mismatch(name) => trf("{name} does not match its checksum.", &[("name", name)]),
            Self::Network(_) => tr(
                "The update server could not be reached. Check the internet connection and try again.",
            )
            .into_owned(),
            Self::Io { path, source } => trf(
                "Couldn't use {path}: {reason}",
                &[("path", &path.display()), ("reason", source)],
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_person_reads_an_update_failure_without_its_technical_detail() {
        let offline = UpdateError::Network("dns error: failed to lookup address".into());
        assert_eq!(
            offline.message(),
            "The update server could not be reached. Check the internet connection and try again."
        );
        let mismatch = UpdateError::Mismatch("app.dmg".into());
        assert_eq!(mismatch.message(), "app.dmg does not match its checksum.");
    }
}
