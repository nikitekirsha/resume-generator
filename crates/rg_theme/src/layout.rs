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

/// How the contacts of the header are arranged.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContactsLayout {
    /// One after another with a separator between them, on as many lines as they need.
    #[default]
    Row,
    /// One contact on each line.
    Lines,
    /// In two columns, read row by row.
    Columns,
}

/// How the address of a link contact is printed. The link itself always opens the whole
/// address.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkDisplay {
    /// As it is stored: `https://www.example.com/in/alex/`.
    #[default]
    Full,
    /// Without the scheme, a leading `www.` and a trailing slash: `example.com/in/alex`.
    Short,
}

/// A part of an entry that can be set apart from the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryPart {
    /// The title line: the title and the organization.
    Title,
    /// The line of the place and the entry's link.
    Place,
    /// The description.
    Description,
    /// The bullets.
    Bullets,
    /// The keywords line (the tools, the stack).
    Keywords,
}

impl EntryPart {
    /// Every part, in the order an entry prints them.
    pub const ALL: [Self; 5] = [
        Self::Title,
        Self::Place,
        Self::Description,
        Self::Bullets,
        Self::Keywords,
    ];
}

/// The color of a part of an entry, by the theme color it takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartColor {
    /// The body text color.
    Ink,
    /// The secondary text color.
    Muted,
    /// The accent.
    Accent,
}

/// How one part of an entry differs from what the theme gives it. `None` follows the theme.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartStyle {
    /// Its color.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<PartColor>,
    /// The space above it, in points. The title has none of its own: the gap between entries
    /// is above it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gap_above: Option<f32>,
}

impl PartStyle {
    fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// This style with every choice of `other` laid over it.
    fn merged(self, other: Self) -> Self {
        Self {
            color: other.color.or(self.color),
            gap_above: other.gap_above.or(self.gap_above),
        }
    }
}

/// How the parts of an entry differ from what the theme gives them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EntryParts {
    /// The title line.
    #[serde(default, skip_serializing_if = "PartStyle::is_empty")]
    pub title: PartStyle,
    /// The line of the place and the link.
    #[serde(default, skip_serializing_if = "PartStyle::is_empty")]
    pub place: PartStyle,
    /// The description.
    #[serde(default, skip_serializing_if = "PartStyle::is_empty")]
    pub description: PartStyle,
    /// The bullets.
    #[serde(default, skip_serializing_if = "PartStyle::is_empty")]
    pub bullets: PartStyle,
    /// The keywords line.
    #[serde(default, skip_serializing_if = "PartStyle::is_empty")]
    pub keywords: PartStyle,
}

impl EntryParts {
    /// The style of `part`.
    pub fn get(&self, part: EntryPart) -> PartStyle {
        match part {
            EntryPart::Title => self.title,
            EntryPart::Place => self.place,
            EntryPart::Description => self.description,
            EntryPart::Bullets => self.bullets,
            EntryPart::Keywords => self.keywords,
        }
    }

    /// The style of `part`, to change.
    pub fn get_mut(&mut self, part: EntryPart) -> &mut PartStyle {
        match part {
            EntryPart::Title => &mut self.title,
            EntryPart::Place => &mut self.place,
            EntryPart::Description => &mut self.description,
            EntryPart::Bullets => &mut self.bullets,
            EntryPart::Keywords => &mut self.keywords,
        }
    }

    /// Whether every part follows the theme.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// These styles with every choice of `other` laid over them.
    pub fn merged(mut self, other: Self) -> Self {
        for part in EntryPart::ALL {
            *self.get_mut(part) = self.get(part).merged(other.get(part));
        }
        self
    }

    /// Only the style of `part`.
    pub fn only(part: EntryPart, style: PartStyle) -> Self {
        let mut parts = Self::default();
        *parts.get_mut(part) = style;
        parts
    }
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
    /// How the contacts are arranged; a row when absent, as in files written before the
    /// choice existed.
    #[serde(default, skip_serializing_if = "is_default")]
    pub contacts: ContactsLayout,
    /// How the address of a link contact is printed; in full when absent.
    #[serde(default, skip_serializing_if = "is_default")]
    pub contact_links: LinkDisplay,
    /// How the parts of an entry differ from what the tokens give them: their colors and the
    /// space above them. Left out while every part follows the tokens.
    #[serde(default, skip_serializing_if = "EntryParts::is_empty")]
    pub parts: EntryParts,
}

/// Whether a value is its type's default, which theme files leave out: a file that does not
/// use a newer choice reads in an older version of the application too.
pub(crate) fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

/// What one kind of section does differently from the rest of the theme. Every field is
/// optional: `None` follows the theme.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SectionOverrides {
    /// How its entries are set apart.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entries: Option<EntryStyle>,
    /// Its bullet marker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bullet: Option<BulletGlyph>,
    /// The space above it, in points.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gap_above: Option<f32>,
    /// The space between its entries, in points.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry_gap: Option<f32>,
    /// How the parts of its entries differ from the theme's.
    #[serde(default, skip_serializing_if = "EntryParts::is_empty")]
    pub parts: EntryParts,
}

impl SectionOverrides {
    /// Whether the section follows the theme in everything.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// These overrides with every choice of `other` laid over them.
    pub fn merged(self, other: Self) -> Self {
        Self {
            entries: other.entries.or(self.entries),
            bullet: other.bullet.or(self.bullet),
            gap_above: other.gap_above.or(self.gap_above),
            entry_gap: other.entry_gap.or(self.entry_gap),
            parts: self.parts.merged(other.parts),
        }
    }
}
