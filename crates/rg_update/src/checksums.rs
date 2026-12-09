use std::fs::File;
use std::io::Read;
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::error::UpdateError;

/// The hash `file_name` has in the text of a `SHA256SUMS` file (`<hash>  <name>` per line, the
/// name optionally marked as binary with a leading `*`), in lower case.
pub fn expected_checksum(sums: &str, file_name: &str) -> Result<String, UpdateError> {
    sums.lines()
        .find_map(|line| {
            let (hash, name) = line.trim().split_once(char::is_whitespace)?;
            let name = name.trim_start().trim_start_matches('*');
            (name == file_name
                && hash.len() == 64
                && hash.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .then(|| hash.to_ascii_lowercase())
        })
        .ok_or_else(|| UpdateError::NotListed(file_name.to_owned()))
}

/// Checks that the file at `path` has the hash `sums` lists for `file_name`, and returns that
/// hash.
pub fn verify_file(path: &Path, sums: &str, file_name: &str) -> Result<String, UpdateError> {
    let expected = expected_checksum(sums, file_name)?;
    if file_checksum(path)? == expected {
        Ok(expected)
    } else {
        Err(UpdateError::Mismatch(file_name.to_owned()))
    }
}

/// The SHA-256 of the file at `path`, in lower-case hex.
pub fn file_checksum(path: &Path) -> Result<String, UpdateError> {
    let io = |source| UpdateError::Io {
        path: path.to_owned(),
        source,
    };
    let mut file = File::open(path).map_err(io)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 1 << 16];
    loop {
        let read = file.read(&mut buffer).map_err(io)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .fold(String::new(), |hex, byte| hex + &format!("{byte:02x}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    // SHA-256 of the bytes "package".
    const HASH: &str = "bc4a71180870f7945155fbb02f4b0a2e3faa2a62d6d31b7039013055ed19869a";

    fn sums() -> String {
        format!(
            "{}  other.dmg\n{HASH}  Resume-Generator-1.1.0-macos.dmg\n{}  *binary.exe\n",
            "0".repeat(64),
            "1".repeat(64)
        )
    }

    #[test]
    fn the_hash_of_a_listed_file_is_found_by_its_name() {
        assert_eq!(
            expected_checksum(&sums(), "Resume-Generator-1.1.0-macos.dmg").unwrap(),
            HASH
        );
        assert_eq!(
            expected_checksum(&sums(), "binary.exe").unwrap(),
            "1".repeat(64)
        );
    }

    #[test]
    fn a_file_the_sums_do_not_list_is_an_error() {
        assert!(matches!(
            expected_checksum(&sums(), "missing.dmg").unwrap_err(),
            UpdateError::NotListed(_)
        ));
        assert!(matches!(
            expected_checksum("nothash  a.dmg", "a.dmg").unwrap_err(),
            UpdateError::NotListed(_)
        ));
    }

    #[test]
    fn a_file_with_the_listed_hash_verifies() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("package");
        std::fs::write(&path, b"package").unwrap();
        assert_eq!(
            verify_file(&path, &sums(), "Resume-Generator-1.1.0-macos.dmg").unwrap(),
            HASH
        );
    }

    #[test]
    fn a_file_with_another_hash_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("package");
        std::fs::write(&path, b"package, changed").unwrap();
        assert!(matches!(
            verify_file(&path, &sums(), "Resume-Generator-1.1.0-macos.dmg").unwrap_err(),
            UpdateError::Mismatch(_)
        ));
    }

    #[test]
    fn a_missing_file_is_an_error() {
        let folder = tempfile::tempdir().unwrap();
        assert!(matches!(
            verify_file(
                &folder.path().join("gone"),
                &sums(),
                "Resume-Generator-1.1.0-macos.dmg"
            )
            .unwrap_err(),
            UpdateError::Io { .. }
        ));
    }
}
