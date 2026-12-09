use std::path::PathBuf;

/// Why a release could not be used.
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
