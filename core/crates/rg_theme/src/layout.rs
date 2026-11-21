//! The layout switches of a theme.

use serde::{Deserialize, Serialize};

/// How a section title is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeadingStyle {
    /// The title with a thin rule filling the rest of the line.
    Rule,
    /// The title alone.
    Plain,
    /// The title with a thin bar to its left.
    Bar,
    /// The title in a filled pill.
    Chip,
    /// The title centered, a full-width rule below it.
    Centered,
}

/// Letter case applied to a text when it is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextCase {
    /// As the user wrote it.
    AsWritten,
    /// UPPER CASE.
    Upper,
    /// lower case.
    Lower,
}

/// How the name block at the top of the page is arranged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeaderLayout {
    /// Left aligned on the page.
    Left,
    /// Centered.
    Centered,
    /// Left aligned on a filled block with radius and padding.
    Block,
}

/// The rule that sets the header apart from the body.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeaderRule {
    /// No rule.
    None,
    /// A rule under the header.
    Bottom,
    /// A vertical bar at the left of the header.
    Left,
}

/// Where the dates of an entry are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DatesPosition {
    /// At the right edge of the title line.
    Right,
    /// In a column to the left of the entry, starting on the entry's second line: the dates'
    /// first line shares the baseline of the line below the title (the place, or the next line
    /// of the entry), and the title line has nothing to its left. Extractors read same-line text
    /// left to right, so dates beside the title would come before it.
    LeftBelowTitle,
}

/// How an entry is set apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryStyle {
    /// Nothing around the entry.
    Plain,
    /// A vertical line at the left with a dot at the entry's top; the first entry's dot is filled.
    Timeline,
    /// The entry on a filled rounded card.
    Card,
}

/// The marker in front of a bullet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BulletGlyph {
    /// A round dot, U+2022.
    Dot,
    /// An en dash, U+2013.
    Dash,
}

impl BulletGlyph {
    /// The character drawn.
    pub fn character(self) -> char {
        match self {
            Self::Dot => '\u{2022}',
            Self::Dash => '\u{2013}',
        }
    }
}

/// The choices that change how a page is built rather than how big or colored things are.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LayoutSwitches {
    /// How section titles look.
    pub heading_style: HeadingStyle,
    /// Letter case of section titles.
    pub heading_case: TextCase,
    /// Letter case of the name.
    pub name_case: TextCase,
    /// Letter case of the headline.
    pub headline_case: TextCase,
    /// How the header is arranged.
    pub header_layout: HeaderLayout,
    /// The rule that closes the header.
    pub header_rule: HeaderRule,
    /// Where dates go.
    pub dates: DatesPosition,
    /// How entries are set apart.
    pub entry_style: EntryStyle,
    /// The bullet marker.
    pub bullet: BulletGlyph,
    /// Text between contacts, spaces included.
    pub contact_separator: String,
    /// Text between languages, spaces included.
    pub language_separator: String,
    /// Text between a skill group's label and its skills, spaces included.
    pub skills_label_separator: String,
    /// Text between skills of a group.
    pub skills_item_separator: String,
}
