use semver::Version;
use serde::Deserialize;

use crate::CHECKSUMS_NAME;
use crate::error::UpdateError;
use crate::platform::{Platform, package_name};

/// A file attached to a release.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ReleaseAsset {
    /// The file name.
    pub name: String,
    /// Where to download it.
    #[serde(rename = "browser_download_url")]
    pub url: String,
    /// Its size in bytes.
    pub size: u64,
}

/// A newer release and the two files an update needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateOffer {
    /// The version, without a leading `v`.
    pub version: String,
    /// The package for the platform.
    pub package: ReleaseAsset,
    /// The `SHA256SUMS` file of the release.
    pub checksums: ReleaseAsset,
}

/// What a release means for the running version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateCheck {
    /// The release is the running version or older.
    UpToDate {
        /// The version of the release, without a leading `v`.
        latest: String,
    },
    /// The release is newer.
    Available(UpdateOffer),
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<ReleaseAsset>,
}

/// Parses `1.2.3` or `v1.2.3` (with an optional pre-release and build part).
fn parse_version(text: &str) -> Result<Version, UpdateError> {
    let trimmed = text.trim();
    Version::parse(trimmed.strip_prefix('v').unwrap_or(trimmed))
        .map_err(|_| UpdateError::InvalidVersion(text.to_owned()))
}

/// Compares the running `current` version with the release the API answered with
/// (`release_json` is the body of `GET /repos/<owner>/<repo>/releases/latest`).
///
/// A newer release is an [`UpdateCheck::Available`] with the package of `platform` and the
/// release's checksum file; both must exist, and be served over HTTPS, or the check fails: a
/// package that cannot be verified is never offered. A draft or a pre-release is refused.
pub fn check(
    current: &str,
    release_json: &str,
    platform: Platform,
) -> Result<UpdateCheck, UpdateError> {
    let current = parse_version(current)?;
    let release: Release = serde_json::from_str(release_json)
        .map_err(|error| UpdateError::MalformedRelease(error.to_string()))?;
    if release.draft || release.prerelease {
        return Err(UpdateError::NotPublished(release.tag_name));
    }
    let latest = parse_version(&release.tag_name)?;
    if latest <= current {
        return Ok(UpdateCheck::UpToDate {
            latest: latest.to_string(),
        });
    }
    let version = latest.to_string();
    let find = |name: &str| release.assets.iter().find(|asset| asset.name == name);
    let package = find(&package_name(platform, &version))
        .ok_or_else(|| UpdateError::MissingPackage {
            version: version.clone(),
            platform: platform.name(),
        })?
        .clone();
    let checksums = find(CHECKSUMS_NAME)
        .ok_or_else(|| UpdateError::MissingChecksums(version.clone()))?
        .clone();
    for asset in [&package, &checksums] {
        if !asset.url.starts_with("https://") {
            return Err(UpdateError::InsecureAddress(asset.name.clone()));
        }
    }
    Ok(UpdateCheck::Available(UpdateOffer {
        version,
        package,
        checksums,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    const RELEASE: &str = include_str!("../tests/fixtures/release-1.1.0.json");

    #[test]
    fn a_newer_release_offers_the_package_of_the_platform_and_the_checksums() {
        let UpdateCheck::Available(offer) = check("1.0.0", RELEASE, Platform::Macos).unwrap()
        else {
            panic!("an update is available");
        };
        assert_eq!(offer.version, "1.1.0");
        assert_eq!(offer.package.name, "Resume-Generator-1.1.0-macos.dmg");
        assert_eq!(
            offer.package.url,
            "https://github.com/example/resume-generator/releases/download/v1.1.0/Resume-Generator-1.1.0-macos.dmg"
        );
        assert_eq!(offer.package.size, 98_765_432);
        assert_eq!(offer.checksums.name, "SHA256SUMS");
    }

    #[test]
    fn each_platform_gets_its_own_package() {
        for (platform, name) in [
            (
                Platform::Windows,
                "Resume-Generator-1.1.0-windows-setup.exe",
            ),
            (
                Platform::Linux,
                "Resume-Generator-1.1.0-linux-x86_64.AppImage",
            ),
        ] {
            let UpdateCheck::Available(offer) = check("1.0.0", RELEASE, platform).unwrap() else {
                panic!("an update is available");
            };
            assert_eq!(offer.package.name, name);
        }
    }

    #[test]
    fn the_same_version_is_up_to_date() {
        assert_eq!(
            check("1.1.0", RELEASE, Platform::Macos).unwrap(),
            UpdateCheck::UpToDate {
                latest: "1.1.0".to_owned()
            }
        );
    }

    #[test]
    fn a_running_version_ahead_of_the_release_is_up_to_date() {
        assert!(matches!(
            check("1.2.0", RELEASE, Platform::Macos).unwrap(),
            UpdateCheck::UpToDate { .. }
        ));
        assert!(matches!(
            check("1.1.1-beta.1", RELEASE, Platform::Macos).unwrap(),
            UpdateCheck::UpToDate { .. }
        ));
    }

    #[test]
    fn versions_compare_by_number_not_by_text() {
        let release = RELEASE
            .replace("v1.1.0", "v1.10.0")
            .replace("1.1.0", "1.10.0");
        assert!(matches!(
            check("1.9.0", &release, Platform::Macos).unwrap(),
            UpdateCheck::Available(_)
        ));
    }

    #[test]
    fn a_pre_release_of_the_running_version_is_older_than_its_release() {
        assert!(matches!(
            check("1.1.0-rc.1", RELEASE, Platform::Macos).unwrap(),
            UpdateCheck::Available(_)
        ));
    }

    #[test]
    fn a_release_without_the_package_of_the_platform_is_an_error() {
        let release = RELEASE.replace("-macos.dmg", "-macos.zip");
        let error = check("1.0.0", &release, Platform::Macos).unwrap_err();
        assert_eq!(error.to_string(), "Version 1.1.0 has no package for macOS");
    }

    #[test]
    fn a_release_without_checksums_is_an_error() {
        let release = RELEASE.replace("\"SHA256SUMS\"", "\"notes.txt\"");
        let error = check("1.0.0", &release, Platform::Macos).unwrap_err();
        assert!(matches!(error, UpdateError::MissingChecksums(_)), "{error}");
    }

    #[test]
    fn an_asset_that_is_not_served_over_https_is_refused() {
        let release = RELEASE.replace("https://github.com", "http://github.com");
        let error = check("1.0.0", &release, Platform::Macos).unwrap_err();
        assert!(matches!(error, UpdateError::InsecureAddress(_)), "{error}");
    }

    #[test]
    fn drafts_and_pre_releases_are_never_offered() {
        for flag in ["draft", "prerelease"] {
            let release =
                RELEASE.replace(&format!("\"{flag}\": false"), &format!("\"{flag}\": true"));
            let error = check("1.0.0", &release, Platform::Macos).unwrap_err();
            assert!(
                matches!(error, UpdateError::NotPublished(_)),
                "{flag}: {error}"
            );
        }
    }

    #[test]
    fn what_is_not_a_release_or_a_version_is_an_error() {
        let not_found =
            r#"{"message": "Not Found", "documentation_url": "https://docs.github.com"}"#;
        assert!(matches!(
            check("1.0.0", not_found, Platform::Macos).unwrap_err(),
            UpdateError::MalformedRelease(_)
        ));
        assert!(matches!(
            check("1.0.0", "nonsense", Platform::Macos).unwrap_err(),
            UpdateError::MalformedRelease(_)
        ));
        assert!(matches!(
            check("one", RELEASE, Platform::Macos).unwrap_err(),
            UpdateError::InvalidVersion(_)
        ));
        let release = RELEASE.replace("v1.1.0\"", "nightly\"");
        assert!(matches!(
            check("1.0.0", &release, Platform::Macos).unwrap_err(),
            UpdateError::InvalidVersion(_)
        ));
    }
}
