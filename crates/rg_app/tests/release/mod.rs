//! Releases as the tests play them: a newer version than the running one, its package and its
//! checksums, without a network.

#![allow(dead_code)] // each test file uses a part of this

use std::path::Path;

use rg_update::{ReleaseAsset, ReleaseSource, UpdateError, package_name};
use sha2::{Digest as _, Sha256};

/// The version the recorded release offers.
pub const NEWER: &str = "9.0.0";
/// The package's bytes.
const PACKAGE: &[u8] = b"the newer version";

fn platform() -> rg_update::Platform {
    rg_update::Platform::from_system(std::env::consts::OS).expect("a packaged platform")
}

/// A repository whose latest release is newer than the running version.
pub struct Newer;

impl ReleaseSource for Newer {
    fn latest_release(&self) -> Result<Option<String>, UpdateError> {
        let package = package_name(platform(), NEWER);
        Ok(Some(
            serde_json::json!({
                "tag_name": format!("v{NEWER}"),
                "assets": [
                    {
                        "name": package,
                        "browser_download_url": format!("https://example.com/{package}"),
                        "size": PACKAGE.len(),
                    },
                    {
                        "name": "SHA256SUMS",
                        "browser_download_url": "https://example.com/SHA256SUMS",
                        "size": 100,
                    },
                ],
            })
            .to_string(),
        ))
    }

    fn text(&self, _: &str) -> Result<String, UpdateError> {
        let sum = Sha256::digest(PACKAGE)
            .iter()
            .fold(String::new(), |hex, byte| hex + &format!("{byte:02x}"));
        Ok(format!("{sum}  {}\n", package_name(platform(), NEWER)))
    }

    fn download(
        &self,
        _: &ReleaseAsset,
        to: &Path,
        progress: &mut dyn FnMut(u64),
    ) -> Result<(), UpdateError> {
        std::fs::write(to, PACKAGE).map_err(|source| UpdateError::Io {
            path: to.to_path_buf(),
            source,
        })?;
        progress(PACKAGE.len() as u64);
        Ok(())
    }
}
