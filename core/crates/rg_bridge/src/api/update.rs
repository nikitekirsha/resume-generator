//! Update checks: what a release means for this version and whether a downloaded package is the
//! one the release lists. The network is Dart's; the decisions are the core's (`rg_update`).

use std::path::Path;

use rg_update::{Platform, UpdateCheck};

use super::error::BridgeError;

/// A file of a release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseAssetView {
    /// The file name.
    pub name: String,
    /// Where to download it.
    pub url: String,
    /// Its size in bytes.
    pub size: u64,
}

impl From<rg_update::ReleaseAsset> for ReleaseAssetView {
    fn from(asset: rg_update::ReleaseAsset) -> Self {
        Self {
            name: asset.name,
            url: asset.url,
            size: asset.size,
        }
    }
}

/// A newer version and the two files installing it needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateOfferView {
    /// Its version, without a leading `v`.
    pub version: String,
    /// The package for this platform.
    pub package: ReleaseAssetView,
    /// The release's `SHA256SUMS`.
    pub checksums: ReleaseAssetView,
}

/// What the latest release means for the running version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateCheckView {
    /// The version of the latest release, without a leading `v`.
    pub latest_version: String,
    /// The update to install; `None` when the latest release is the running version or older.
    pub offer: Option<UpdateOfferView>,
}

/// Compares the running `current_version` with the body of the latest-release response
/// (`release_json`) for `system` (`macos`, `windows` or `linux`).
#[flutter_rust_bridge::frb(sync)]
pub fn check_for_update(
    current_version: String,
    release_json: String,
    system: String,
) -> Result<UpdateCheckView, BridgeError> {
    let platform = Platform::from_system(&system).ok_or_else(|| {
        BridgeError::invalid_argument(format!("no packages are built for {system}"))
    })?;
    Ok(
        match rg_update::check(&current_version, &release_json, platform)? {
            UpdateCheck::UpToDate { latest } => UpdateCheckView {
                latest_version: latest,
                offer: None,
            },
            UpdateCheck::Available(offer) => UpdateCheckView {
                latest_version: offer.version.clone(),
                offer: Some(UpdateOfferView {
                    version: offer.version,
                    package: offer.package.into(),
                    checksums: offer.checksums.into(),
                }),
            },
        },
    )
}

/// Checks that the file at `path` has the hash `checksums` (the text of `SHA256SUMS`) lists
/// for `package_name`. A file that does not match is never to be installed.
pub fn verify_update_package(
    path: String,
    checksums: String,
    package_name: String,
) -> Result<(), BridgeError> {
    rg_update::verify_file(Path::new(&path), &checksums, &package_name)?;
    Ok(())
}

impl From<rg_update::UpdateError> for BridgeError {
    fn from(error: rg_update::UpdateError) -> Self {
        Self::core(error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RELEASE: &str = include_str!("../../../rg_update/tests/fixtures/release-1.1.0.json");

    #[test]
    fn a_newer_release_is_offered_with_its_package_and_checksums() {
        let check =
            check_for_update("1.0.0".to_owned(), RELEASE.to_owned(), "linux".to_owned()).unwrap();
        let offer = check.offer.expect("an update is available");
        assert_eq!(offer.version, "1.1.0");
        assert_eq!(
            offer.package.name,
            "Resume-Generator-1.1.0-linux-x86_64.AppImage"
        );
        assert_eq!(offer.checksums.name, "SHA256SUMS");
    }

    #[test]
    fn the_running_version_is_up_to_date() {
        let check =
            check_for_update("1.1.0".to_owned(), RELEASE.to_owned(), "macos".to_owned()).unwrap();
        assert_eq!(check.latest_version, "1.1.0");
        assert_eq!(check.offer, None);
    }

    #[test]
    fn a_platform_without_packages_and_a_bad_release_are_errors() {
        assert!(
            check_for_update("1.0.0".to_owned(), RELEASE.to_owned(), "plan9".to_owned()).is_err()
        );
        let error =
            check_for_update("1.0.0".to_owned(), "{}".to_owned(), "macos".to_owned()).unwrap_err();
        assert!(error.message.contains("not readable"), "{}", error.message);
    }

    #[test]
    fn a_package_is_verified_against_the_checksums() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("package");
        std::fs::write(&path, b"package").unwrap();
        let sums = "bc4a71180870f7945155fbb02f4b0a2e3faa2a62d6d31b7039013055ed19869a  p.dmg\n";
        let path = path.display().to_string();
        verify_update_package(path.clone(), sums.to_owned(), "p.dmg".to_owned()).unwrap();
        let error = verify_update_package(path, sums.replace('b', "c"), "p.dmg".to_owned());
        assert!(error.unwrap_err().message.contains("does not match"));
    }
}
