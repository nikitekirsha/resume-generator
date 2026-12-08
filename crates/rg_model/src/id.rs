//! Node identifiers and their generators.

use std::fmt;
use std::str::FromStr;

use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};
use serde::{Deserialize, Serialize};

use crate::error::ParseError;

/// Id of the header, the target of the name and headline fields.
pub const HEADER_ID: &str = "header";
/// Id of the contact block, which a version can hide as a whole.
pub const CONTACTS_ID: &str = "contacts";

/// Length of a generated id.
pub const ID_LEN: usize = 10;
const ALPHABET: &[u8; 32] = b"abcdefghijkmnpqrstuvwxyz23456789";

/// Short random identifier of a node. Unique within a document and stable for its lifetime.
///
/// Generated ids are 10 characters of the lowercase base32 alphabet
/// `abcdefghijkmnpqrstuvwxyz23456789` (no `l`, `o`, `0`, `1`).
/// `header` and `contacts` are the only other valid ids.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct NodeId(String);

impl NodeId {
    /// Validates and wraps an id string.
    pub fn parse(s: &str) -> Result<Self, ParseError> {
        let generated = s.len() == ID_LEN && s.bytes().all(|b| ALPHABET.contains(&b));
        if generated || s == HEADER_ID || s == CONTACTS_ID {
            Ok(Self(s.to_owned()))
        } else {
            Err(ParseError::NodeId(s.to_owned()))
        }
    }

    /// The well-known id of the header.
    pub fn header() -> Self {
        Self(HEADER_ID.to_owned())
    }

    /// The well-known id of the contact block.
    pub fn contacts() -> Self {
        Self(CONTACTS_ID.to_owned())
    }

    /// Whether this is `header` or `contacts`; document nodes never use these ids.
    pub fn is_well_known(&self) -> bool {
        self.0 == HEADER_ID || self.0 == CONTACTS_ID
    }

    /// The id as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Debug for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "NodeId({})", self.0)
    }
}

impl FromStr for NodeId {
    type Err = ParseError;
    fn from_str(s: &str) -> Result<Self, ParseError> {
        Self::parse(s)
    }
}

impl TryFrom<String> for NodeId {
    type Error = ParseError;
    fn try_from(s: String) -> Result<Self, ParseError> {
        Self::parse(&s)
    }
}

impl From<NodeId> for String {
    fn from(id: NodeId) -> Self {
        id.0
    }
}

/// Produces fresh ids. Production code uses [`RandomIds`], tests use [`SeededIds`].
///
/// Sources do not check for collisions; `validate` reports duplicates.
pub trait IdSource {
    /// The next id.
    fn next_id(&mut self) -> NodeId;
}

fn generate(rng: &mut impl rand::Rng) -> NodeId {
    let id = (0..ID_LEN)
        .map(|_| char::from(ALPHABET[rng.random_range(0..ALPHABET.len())]))
        .collect();
    NodeId(id)
}

/// Ids from the operating system's random generator.
#[derive(Debug, Default, Clone, Copy)]
pub struct RandomIds;

impl IdSource for RandomIds {
    fn next_id(&mut self) -> NodeId {
        generate(&mut rand::rng())
    }
}

/// Deterministic ids from a seed, so tests and fixtures are reproducible.
#[derive(Debug)]
pub struct SeededIds(StdRng);

impl SeededIds {
    /// A source whose sequence depends only on `seed`.
    pub fn new(seed: u64) -> Self {
        Self(StdRng::seed_from_u64(seed))
    }
}

impl IdSource for SeededIds {
    fn next_id(&mut self) -> NodeId {
        generate(&mut self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_ids_use_the_alphabet_and_have_ten_characters() {
        let mut ids = RandomIds;
        for _ in 0..200 {
            let id = ids.next_id();
            assert_eq!(id.as_str().len(), ID_LEN);
            assert!(NodeId::parse(id.as_str()).is_ok());
        }
    }

    #[test]
    fn seeded_sources_with_the_same_seed_repeat_their_ids() {
        let mut a = SeededIds::new(5);
        let mut b = SeededIds::new(5);
        let mut c = SeededIds::new(6);
        assert_eq!(a.next_id(), b.next_id());
        assert_ne!(a.next_id(), c.next_id());
    }

    #[test]
    fn well_known_ids_parse_and_other_strings_do_not() {
        assert_eq!(NodeId::parse("header"), Ok(NodeId::header()));
        assert_eq!(NodeId::parse("contacts"), Ok(NodeId::contacts()));
        for bad in [
            "",
            "abc",
            "abcdefghi0",
            "ABCDEFGHIJ",
            "abcdefghijk",
            "abcdefghil",
        ] {
            assert!(NodeId::parse(bad).is_err(), "{bad}");
        }
    }
}
