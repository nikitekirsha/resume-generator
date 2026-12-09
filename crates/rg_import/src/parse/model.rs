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

impl Parsed {
    /// Adds `section`, read with `notes`. A kind that appears once joins the section of its kind
    /// read earlier (a second "Projects" heading adds its projects to the first), and its notes
    /// follow it there.
    pub fn add_section(&mut self, section: ParsedSection, notes: Vec<Note>) {
        let read_at = self.sections.len();
        let earlier = (!section.kind.repeats())
            .then(|| self.sections.iter().position(|s| s.kind == section.kind))
            .flatten();
        let at = earlier.unwrap_or(read_at);
        self.notes.extend(notes.into_iter().map(|note| {
            Note {
                section: note
                    .section
                    .map(|index| if index == read_at { at } else { index }),
                ..note
            }
        }));
        match earlier {
            Some(index) => self.sections[index].join(section),
            None => self.sections.push(section),
        }
    }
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

impl ParsedSection {
    /// Takes in what `more`, a later section of the same kind, holds: its entries, groups,
    /// languages or items after these, its text in a paragraph of its own.
    fn join(&mut self, more: Self) {
        match (&mut self.body, more.body) {
            (ParsedBody::Prose(text), ParsedBody::Prose(more)) => {
                if text.is_empty() {
                    *text = more;
                } else if !more.is_empty() {
                    text.push_str("\n\n");
                    text.push_str(&more);
                }
            }
            (ParsedBody::Entries(entries), ParsedBody::Entries(more)) => entries.extend(more),
            (ParsedBody::SkillGroups(groups), ParsedBody::SkillGroups(more)) => {
                groups.extend(more);
            }
            (ParsedBody::Languages(items), ParsedBody::Languages(more)) => items.extend(more),
            (ParsedBody::Items(items), ParsedBody::Items(more)) => items.extend(more),
            _ => {}
        }
        if self.keywords_label.is_none() {
            self.keywords_label = more.keywords_label;
        }
    }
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
