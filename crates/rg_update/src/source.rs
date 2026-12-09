//! Where releases come from, and checking and downloading through it: the application gives the
//! network, tests give a recorded release.

use std::fs;
use std::path::{Path, PathBuf};

use crate::checksums::verify_file;
use crate::error::UpdateError;
use crate::platform::Platform;
use crate::release::{UpdateCheck, UpdateOffer, check};

/// The releases of the application and their files.
pub trait ReleaseSource: Send + Sync {
    /// The body of the latest release, as the release API answers; `None` when there is none
    /// yet.
    fn latest_release(&self) -> Result<Option<String>, UpdateError>;

    /// The text of the file at `url`.
    fn text(&self, url: &str) -> Result<String, UpdateError>;

    /// Writes the file at `url` to `to`, telling `progress` the bytes received so far.
    fn download(
        &self,
        url: &str,
        to: &Path,
        progress: &mut dyn FnMut(u64),
    ) -> Result<(), UpdateError>;
}

/// What a check found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Checked {
    /// No release was published yet.
    NoReleases,
    /// What the latest release means for the running version.
    Release(UpdateCheck),
}

/// Asks `source` for the latest release and compares it with the running `current` version.
pub fn check_source(
    source: &dyn ReleaseSource,
    current: &str,
    platform: Platform,
) -> Result<Checked, UpdateError> {
    match source.latest_release()? {
        None => Ok(Checked::NoReleases),
        Some(release) => check(current, &release, platform).map(Checked::Release),
    }
}

/// Downloads the package of `offer` into `folder` and verifies it against the release's
/// checksums; a package that does not match is deleted. Returns the verified package.
pub fn download_offer(
    source: &dyn ReleaseSource,
    offer: &UpdateOffer,
    folder: &Path,
    progress: &mut dyn FnMut(u64),
) -> Result<PathBuf, UpdateError> {
    let sums = source.text(&offer.checksums.url)?;
    fs::create_dir_all(folder).map_err(|source| UpdateError::Io {
        path: folder.to_path_buf(),
        source,
    })?;
    let path = folder.join(&offer.package.name);
    source.download(&offer.package.url, &path, progress)?;
    if let Err(error) = verify_file(&path, &sums, &offer.package.name) {
        let _ = fs::remove_file(&path);
        return Err(error);
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use sha2::{Digest as _, Sha256};

    use super::*;
    use crate::release::ReleaseAsset;

    const PACKAGE: &[u8] = b"the new version";

    struct Recorded {
        release: Option<String>,
        sums: String,
        downloads: Mutex<Vec<String>>,
    }

    impl ReleaseSource for Recorded {
        fn latest_release(&self) -> Result<Option<String>, UpdateError> {
            Ok(self.release.clone())
        }

        fn text(&self, _: &str) -> Result<String, UpdateError> {
            Ok(self.sums.clone())
        }

        fn download(
            &self,
            url: &str,
            to: &Path,
            progress: &mut dyn FnMut(u64),
        ) -> Result<(), UpdateError> {
            self.downloads.lock().unwrap().push(url.to_owned());
            fs::write(to, PACKAGE).unwrap();
            progress(PACKAGE.len() as u64);
            Ok(())
        }
    }

    fn asset(name: &str) -> ReleaseAsset {
        ReleaseAsset {
            name: name.to_owned(),
            url: format!("https://example.com/{name}"),
            size: 15,
        }
    }

    fn offer() -> UpdateOffer {
        UpdateOffer {
            version: "0.5.0".to_owned(),
            package: asset("Resume-Generator-0.5.0-macos.dmg"),
            checksums: asset("SHA256SUMS"),
        }
    }

    fn source(release: Option<&str>, sums: String) -> Recorded {
        Recorded {
            release: release.map(str::to_owned),
            sums,
            downloads: Mutex::default(),
        }
    }

    #[test]
    fn a_repository_without_releases_has_none() {
        let checked = check_source(&source(None, String::new()), "0.4.0", Platform::Macos);
        assert_eq!(checked.unwrap(), Checked::NoReleases);
    }

    #[test]
    fn the_latest_release_is_compared_with_the_running_version() {
        let release = r#"{"tag_name": "v0.4.0", "assets": []}"#;
        let checked = check_source(
            &source(Some(release), String::new()),
            "0.4.0",
            Platform::Macos,
        );
        assert_eq!(
            checked.unwrap(),
            Checked::Release(UpdateCheck::UpToDate {
                latest: "0.4.0".to_owned()
            })
        );
    }

    #[test]
    fn a_downloaded_package_that_matches_its_checksum_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let sum = Sha256::digest(PACKAGE)
            .iter()
            .fold(String::new(), |hex, byte| hex + &format!("{byte:02x}"));
        let sums = format!("{sum}  Resume-Generator-0.5.0-macos.dmg\n");
        let source = source(None, sums);
        let mut received = 0;
        let path =
            download_offer(&source, &offer(), dir.path(), &mut |bytes| received = bytes).unwrap();
        assert_eq!(fs::read(&path).unwrap(), PACKAGE);
        assert_eq!(received, 15);
    }

    #[test]
    fn a_downloaded_package_that_does_not_match_is_deleted() {
        let dir = tempfile::tempdir().unwrap();
        let sums = format!("{}  Resume-Generator-0.5.0-macos.dmg\n", "0".repeat(64));
        let source = source(None, sums);
        let result = download_offer(&source, &offer(), dir.path(), &mut |_| {});
        assert!(matches!(result, Err(UpdateError::Mismatch(_))));
        assert!(!dir.path().join("Resume-Generator-0.5.0-macos.dmg").exists());
    }
}
