//! Where releases come from, and checking and downloading through it: the application gives the
//! network, tests give a recorded release.

use std::fs;
use std::path::{Path, PathBuf};

use crate::checksums::{file_checksum, verify_file};
use crate::error::UpdateError;
use crate::platform::Platform;
use crate::release::{ReleaseAsset, UpdateCheck, UpdateOffer, check};

/// The releases of the application and their files.
pub trait ReleaseSource: Send + Sync {
    /// The body of the latest release, as the release API answers; `None` when there is none
    /// yet.
    fn latest_release(&self) -> Result<Option<String>, UpdateError>;

    /// The text of the file at `url`.
    fn text(&self, url: &str) -> Result<String, UpdateError>;

    /// Writes the file `asset` to `to`, telling `progress` the bytes received so far. A source
    /// stops with [`UpdateError::TooLarge`] once more arrives than the asset's size.
    fn download(
        &self,
        asset: &ReleaseAsset,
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

/// A downloaded package that matched the release's checksum.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedPackage {
    /// The package file.
    pub path: PathBuf,
    /// Its SHA-256, as the release lists it.
    checksum: String,
}

impl VerifiedPackage {
    /// Hashes the file again, for the moment right before it is installed: a package changed
    /// since it was verified is deleted and refused.
    pub fn verify_again(&self) -> Result<(), UpdateError> {
        if file_checksum(&self.path)? == self.checksum {
            return Ok(());
        }
        let _ = fs::remove_file(&self.path);
        let name = self.path.file_name().unwrap_or_default();
        Err(UpdateError::Mismatch(name.to_string_lossy().into_owned()))
    }
}

/// Downloads the package of `offer` into `folder`, made anew and private to this user, and
/// verifies it against the release's checksums; a package that does not match is deleted.
pub fn download_offer(
    source: &dyn ReleaseSource,
    offer: &UpdateOffer,
    folder: &Path,
    progress: &mut dyn FnMut(u64),
) -> Result<VerifiedPackage, UpdateError> {
    let sums = source.text(&offer.checksums.url)?;
    private_folder(folder)?;
    let path = folder.join(&offer.package.name);
    let downloaded = source
        .download(&offer.package, &path, progress)
        .and_then(|()| {
            let size = fs::metadata(&path).map_err(|source| UpdateError::Io {
                path: path.clone(),
                source,
            })?;
            if size.len() > offer.package.size {
                return Err(UpdateError::TooLarge(offer.package.name.clone()));
            }
            verify_file(&path, &sums, &offer.package.name)
        });
    match downloaded {
        Ok(checksum) => Ok(VerifiedPackage { path, checksum }),
        Err(error) => {
            let _ = fs::remove_file(&path);
            Err(error)
        }
    }
}

/// Makes `folder` anew, readable only by this user. What was there is removed first; a folder
/// that cannot be removed, or that appears again before it is made (another user's), is
/// refused rather than written into.
fn private_folder(folder: &Path) -> Result<(), UpdateError> {
    let io = |source| UpdateError::Io {
        path: folder.to_path_buf(),
        source,
    };
    match fs::symlink_metadata(folder) {
        Ok(found) if found.is_dir() => fs::remove_dir_all(folder).map_err(io)?,
        Ok(_) => fs::remove_file(folder).map_err(io)?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(io(error)),
    }
    if let Some(parent) = folder.parent() {
        fs::create_dir_all(parent).map_err(|source| UpdateError::Io {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    let builder = fs::DirBuilder::new();
    #[cfg(unix)]
    let builder = {
        let mut builder = builder;
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder
    };
    builder.create(folder).map_err(io)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use sha2::{Digest as _, Sha256};

    use super::*;

    const PACKAGE: &[u8] = b"the new version";

    struct Recorded {
        release: Option<String>,
        sums: String,
        package: Vec<u8>,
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
            asset: &ReleaseAsset,
            to: &Path,
            progress: &mut dyn FnMut(u64),
        ) -> Result<(), UpdateError> {
            self.downloads.lock().unwrap().push(asset.url.clone());
            fs::write(to, &self.package).unwrap();
            progress(self.package.len() as u64);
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
            package: PACKAGE.to_vec(),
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

    fn sums_of(package: &[u8]) -> String {
        let sum = Sha256::digest(package)
            .iter()
            .fold(String::new(), |hex, byte| hex + &format!("{byte:02x}"));
        format!("{sum}  Resume-Generator-0.5.0-macos.dmg\n")
    }

    #[test]
    fn a_downloaded_package_that_matches_its_checksum_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("update");
        let source = source(None, sums_of(PACKAGE));
        let mut received = 0;
        let package =
            download_offer(&source, &offer(), &folder, &mut |bytes| received = bytes).unwrap();
        assert_eq!(fs::read(&package.path).unwrap(), PACKAGE);
        assert_eq!(received, 15);
        package.verify_again().unwrap();
    }

    #[test]
    fn a_download_starts_in_a_new_folder_only_this_user_can_open() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("update");
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join("left over"), b"old").unwrap();
        let source = source(None, sums_of(PACKAGE));
        download_offer(&source, &offer(), &folder, &mut |_| {}).unwrap();
        assert!(!folder.join("left over").exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = fs::metadata(&folder).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o700);
        }
    }

    #[test]
    fn a_downloaded_package_that_does_not_match_is_deleted() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("update");
        let sums = format!("{}  Resume-Generator-0.5.0-macos.dmg\n", "0".repeat(64));
        let source = source(None, sums);
        let result = download_offer(&source, &offer(), &folder, &mut |_| {});
        assert!(matches!(result, Err(UpdateError::Mismatch(_))));
        assert!(!folder.join("Resume-Generator-0.5.0-macos.dmg").exists());
    }

    #[test]
    fn a_package_larger_than_the_release_says_is_refused_and_deleted() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("update");
        let larger = b"the new version, and more".to_vec();
        let mut source = source(None, sums_of(&larger));
        source.package = larger;
        let result = download_offer(&source, &offer(), &folder, &mut |_| {});
        assert!(matches!(result, Err(UpdateError::TooLarge(_))));
        assert!(!folder.join("Resume-Generator-0.5.0-macos.dmg").exists());
    }

    #[test]
    fn a_package_changed_after_its_download_is_refused_before_installing() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("update");
        let source = source(None, sums_of(PACKAGE));
        let package = download_offer(&source, &offer(), &folder, &mut |_| {}).unwrap();
        fs::write(&package.path, b"something else!").unwrap();
        assert!(matches!(
            package.verify_again(),
            Err(UpdateError::Mismatch(_))
        ));
        assert!(!package.path.exists());
    }
}
