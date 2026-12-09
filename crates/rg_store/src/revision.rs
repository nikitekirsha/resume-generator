//! Content hash of a resume file.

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_revision_is_the_same_for_the_same_bytes() {
        let a = Revision::of(b"{}\n");
        assert_eq!(a, Revision::of(b"{}\n"));
        assert_ne!(a, Revision::of(b"{ }\n"));
    }
}
