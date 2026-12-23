//! Language tags and the language configuration of a resume.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::error::ParseError;
use crate::id::NodeId;

/// A BCP 47 style tag: a lowercase language and an optional uppercase region (`en`, `pt-BR`).
///
/// Parsing accepts `-` or `_` and any letter case and normalizes the tag.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct LangTag(String);

impl LangTag {
    /// Validates and normalizes a tag.
    pub fn parse(s: &str) -> Result<Self, ParseError> {
        let fail = || ParseError::LangTag(s.to_owned());
        let mut parts = s.split(['-', '_']);
        let language = parts
            .next()
            .filter(|l| is_letters(l, 2..=3))
            .ok_or_else(fail)?;
        let mut tag = language.to_ascii_lowercase();
        if let Some(region) = parts.next() {
            if !is_letters(region, 2..=2) {
                return Err(fail());
            }
            tag.push('-');
            tag.push_str(&region.to_ascii_uppercase());
        }
        if parts.next().is_some() {
            return Err(fail());
        }
        Ok(Self(tag))
    }

    /// English, `en`: the language every fallback ends in.
    pub fn english() -> Self {
        Self("en".to_owned())
    }

    /// The tag as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn is_letters(s: &str, len: std::ops::RangeInclusive<usize>) -> bool {
    len.contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphabetic())
}

impl fmt::Display for LangTag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Debug for LangTag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "LangTag({})", self.0)
    }
}

impl FromStr for LangTag {
    type Err = ParseError;
    fn from_str(s: &str) -> Result<Self, ParseError> {
        Self::parse(s)
    }
}

impl TryFrom<String> for LangTag {
    type Error = ParseError;
    fn try_from(s: String) -> Result<Self, ParseError> {
        Self::parse(&s)
    }
}

impl From<LangTag> for String {
    fn from(tag: LangTag) -> Self {
        tag.0
    }
}

/// The languages of a resume: the primary one (the fallback for untranslated text), the other
/// editable ones, and which of them are exported.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Languages {
    /// Language every text is written in first; fallback for missing translations.
    pub primary: LangTag,
    /// Further languages, in the order the interface lists them.
    pub others: Vec<LangTag>,
    /// Languages included when exporting every version.
    pub exported: BTreeSet<LangTag>,
    /// What each language leaves out, whatever the version: sections, entries, bullets, skill
    /// groups, contacts and the contact block, by id. A phone number for one country or a
    /// profile nobody reads in another shows only where it belongs. A language that shows
    /// everything has no entry, so files written before this existed read unchanged.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub hidden: BTreeMap<LangTag, BTreeSet<NodeId>>,
}

impl Languages {
    /// Only a primary language, exported.
    pub fn new(primary: LangTag) -> Self {
        Self {
            exported: BTreeSet::from([primary.clone()]),
            primary,
            others: Vec::new(),
            hidden: BTreeMap::new(),
        }
    }

    /// Whether `lang` leaves `node` out. A node inside a hidden one is hidden with it, which
    /// the caller's walk of the document takes care of.
    pub fn hides(&self, lang: &LangTag, node: &NodeId) -> bool {
        self.hidden
            .get(lang)
            .is_some_and(|nodes| nodes.contains(node))
    }

    /// Whether `lang` is the primary language or one of the others.
    pub fn contains(&self, lang: &LangTag) -> bool {
        &self.primary == lang || self.others.contains(lang)
    }

    /// The primary language followed by the others.
    pub fn all(&self) -> impl Iterator<Item = &LangTag> {
        std::iter::once(&self.primary).chain(&self.others)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_are_normalized() {
        let cases = [
            ("en", "en"),
            ("DE", "de"),
            ("pt-br", "pt-BR"),
            ("pt_BR", "pt-BR"),
            ("fil", "fil"),
        ];
        for (input, expected) in cases {
            assert_eq!(LangTag::parse(input).unwrap().as_str(), expected, "{input}");
        }
    }

    #[test]
    fn malformed_tags_are_rejected() {
        for bad in [
            "", "e", "english", "en-", "en-USA", "en-US-x", "e1", "-US", "en--US",
        ] {
            assert!(LangTag::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn languages_list_primary_first() {
        let mut languages = Languages::new("en".parse().unwrap());
        languages.others.push("de".parse().unwrap());
        let all: Vec<_> = languages.all().map(LangTag::as_str).collect();
        assert_eq!(all, ["en", "de"]);
        assert!(languages.contains(&"de".parse().unwrap()));
        assert!(!languages.contains(&"fr".parse().unwrap()));
    }
}
