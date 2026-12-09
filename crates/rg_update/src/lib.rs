//! Update checks: the decisions the application makes about a release.
//!
//! The application reads the latest release of its GitHub repository and the files it names
//! through a [`ReleaseSource`]; this crate says what that release means for the running version
//! ([`check`]), which asset is the package of a platform ([`package_name`]) and whether a
//! downloaded file is the one the release's `SHA256SUMS` lists ([`verify_file`]). Nothing here
//! reads the network, so every behavior is tested with recorded releases.

mod checksums;
mod error;
mod platform;
mod release;
mod source;

pub use checksums::{expected_checksum, file_checksum, verify_file};
pub use error::UpdateError;
pub use platform::{Platform, package_name};
pub use release::{ReleaseAsset, UpdateCheck, UpdateOffer, check};
pub use source::{Checked, ReleaseSource, VerifiedPackage, check_source, download_offer};

/// The name of the release asset that lists the SHA-256 of every package.
pub const CHECKSUMS_NAME: &str = "SHA256SUMS";
