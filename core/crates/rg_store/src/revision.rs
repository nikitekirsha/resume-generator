//! Content hash of a resume file.

use std::fmt;
use std::str::FromStr;

/// Identifies the exact bytes of a resume file: its BLAKE3 hash. A save names the revision it was
/// based on, so a change made by someone else in between is detected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Revision(blake3::Hash);

impl Revision {
    /// The revision of a file with these bytes.
    pub fn of(bytes: &[u8]) -> Self {
        Self(blake3::hash(bytes))
    }
}

impl fmt::Display for Revision {
    /// Lowercase hex, 64 characters.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0.to_hex())
    }
}

impl FromStr for Revision {
    type Err = blake3::HexError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        blake3::Hash::from_hex(s).map(Self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_revision_is_the_same_for_the_same_bytes_and_survives_hex() {
        let a = Revision::of(b"{}\n");
        assert_eq!(a, Revision::of(b"{}\n"));
        assert_ne!(a, Revision::of(b"{ }\n"));
        assert_eq!(a.to_string().parse::<Revision>().unwrap(), a);
        assert_eq!(a.to_string().len(), 64);
    }
}
