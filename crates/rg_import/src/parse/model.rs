//! What the parsers read from text, before ids exist.

use rg_model::{DateRange, SectionKind};

use super::contacts::ParsedContact;
use super::dates::Ambiguity;

/// A resume as read from lines of text.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Parsed {
    pub name: String,
    pub headline: String,
    pub contacts: Vec<ParsedContact>,
    pub sections: Vec<ParsedSection>,
    pub notes: Vec<Note>,
}

/// A line that fits nowhere.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Note {
    pub text: String,
    /// The section it was found in; `None` for the header.
    pub section: Option<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ParsedSection {
    pub kind: SectionKind,
    /// The heading as written when it is not the default title of the kind.
    pub title: Option<String>,
    pub body: ParsedBody,
    /// The label before the keywords of the entries ("Stack").
    pub keywords_label: Option<String>,
    /// Items were written in one line, not as a list.
    pub items_in_row: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ParsedBody {
    Prose(String),
    Entries(Vec<ParsedEntry>),
    SkillGroups(Vec<ParsedGroup>),
    Languages(Vec<ParsedLanguage>),
    Items(Vec<String>),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct ParsedEntry {
    pub title: String,
    pub organization: String,
    pub place: String,
    pub description: String,
    pub dates: DateRange,
    pub ambiguities: Vec<Ambiguity>,
    pub bullets: Vec<String>,
    pub keywords: Vec<String>,
    pub link: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ParsedGroup {
    pub label: String,
    pub skills: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ParsedLanguage {
    pub language: String,
    pub level: String,
}
