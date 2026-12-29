//! Sections and the content they hold.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::date::DateRange;
use crate::id::NodeId;
use crate::lang::LangTag;
use crate::text::Text;

/// What a section is for. Decides the default title and which body it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SectionKind {
    /// Short prose about the person.
    Summary,
    /// Jobs.
    Experience,
    /// Schools and degrees.
    Education,
    /// Grouped skills.
    Skills,
    /// Spoken languages with levels.
    Languages,
    /// Projects.
    Projects,
    /// Certifications.
    Certifications,
    /// Publications.
    Publications,
    /// Volunteering.
    Volunteering,
    /// Awards.
    Awards,
    /// A custom section of prose.
    TextBlock,
    /// A custom list of short items.
    ItemList,
}

/// Which variant of [`SectionBody`] a section holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyKind {
    /// [`SectionBody::Prose`].
    Prose,
    /// [`SectionBody::Entries`].
    Entries,
    /// [`SectionBody::SkillGroups`].
    SkillGroups,
    /// [`SectionBody::Languages`].
    Languages,
    /// [`SectionBody::Items`].
    Items,
}

impl SectionKind {
    /// The kind's name as files and agents write it: `experience`, `text_block`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Summary => "summary",
            Self::Experience => "experience",
            Self::Education => "education",
            Self::Skills => "skills",
            Self::Languages => "languages",
            Self::Projects => "projects",
            Self::Certifications => "certifications",
            Self::Publications => "publications",
            Self::Volunteering => "volunteering",
            Self::Awards => "awards",
            Self::TextBlock => "text_block",
            Self::ItemList => "item_list",
        }
    }

    /// Whether a resume may hold several sections of this kind: only the free ones, a text and
    /// a list, repeat; every other kind appears once.
    pub fn repeats(self) -> bool {
        matches!(self, Self::TextBlock | Self::ItemList)
    }

    /// The one body variant sections of this kind may hold.
    pub fn body_kind(self) -> BodyKind {
        match self {
            Self::Summary | Self::TextBlock => BodyKind::Prose,
            Self::Experience
            | Self::Education
            | Self::Projects
            | Self::Certifications
            | Self::Publications
            | Self::Volunteering
            | Self::Awards => BodyKind::Entries,
            Self::Skills => BodyKind::SkillGroups,
            Self::Languages => BodyKind::Languages,
            Self::ItemList => BodyKind::Items,
        }
    }
}

/// How the items of a section are laid out.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemsDisplay {
    /// Separated by dots on one line.
    #[default]
    InRow,
    /// One bullet each.
    AsBullets,
}

/// The "Section settings" popover of the editor.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SectionSettings {
    /// "Show the items": in a row or as bullets.
    #[serde(default)]
    pub items: ItemsDisplay,
    /// "Label before keywords": printed before the keywords of each entry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keywords_label: Option<Text>,
}

/// A top-level block of the resume. The order of sections is shared by all versions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Section {
    /// Id.
    pub id: NodeId,
    /// Kind.
    pub kind: SectionKind,
    /// Custom title; when absent the interface uses the localized name of the kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<Text>,
    /// Display settings.
    #[serde(default)]
    pub settings: SectionSettings,
    /// Content; the variant is fixed by `kind`.
    pub body: SectionBody,
}

/// The content of a section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "content", rename_all = "snake_case")]
pub enum SectionBody {
    /// Prose (summary, text block).
    Prose(Text),
    /// Dated entries (experience, education, projects and similar).
    Entries(Vec<Entry>),
    /// Skills in labelled groups.
    SkillGroups(Vec<SkillGroup>),
    /// Spoken languages.
    Languages(Vec<LanguageItem>),
    /// A plain list.
    Items(Vec<Item>),
}

impl SectionBody {
    /// Which variant this is.
    pub fn kind(&self) -> BodyKind {
        match self {
            Self::Prose(_) => BodyKind::Prose,
            Self::Entries(_) => BodyKind::Entries,
            Self::SkillGroups(_) => BodyKind::SkillGroups,
            Self::Languages(_) => BodyKind::Languages,
            Self::Items(_) => BodyKind::Items,
        }
    }
}

/// A job, a school, a project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    /// Id.
    pub id: NodeId,
    /// Position, degree or project name.
    pub title: Text,
    /// Employer, school or publisher.
    pub organization: Text,
    /// City or country.
    pub place: Text,
    /// Free description.
    pub description: Text,
    /// Start and end.
    #[serde(default)]
    pub dates: DateRange,
    /// Achievements.
    #[serde(default)]
    pub bullets: Vec<Bullet>,
    /// Tags.
    #[serde(default)]
    pub keywords: Vec<Keyword>,
    /// A link to the work, shared by every language.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    /// The own links of single languages, shown there in place of the shared one.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub own_links: BTreeMap<LangTag, String>,
}

impl Entry {
    /// The link shown in `lang`: its own, else the shared one.
    pub fn link_in(&self, lang: &LangTag) -> Option<&str> {
        self.own_links
            .get(lang)
            .or(self.link.as_ref())
            .map(String::as_str)
    }
}

/// One line of an entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bullet {
    /// Id.
    pub id: NodeId,
    /// Text.
    pub text: Text,
}

/// A tag of an entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Keyword {
    /// Id.
    pub id: NodeId,
    /// Text.
    pub text: Text,
}

/// A labelled group of skills.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkillGroup {
    /// Id.
    pub id: NodeId,
    /// Label, for example "Languages".
    pub label: Text,
    /// The skills of the group.
    pub skills: Vec<Skill>,
}

/// A skill tag.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Skill {
    /// Id.
    pub id: NodeId,
    /// Name.
    pub name: Text,
}

/// A spoken language and the level.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LanguageItem {
    /// Id.
    pub id: NodeId,
    /// Name of the language.
    pub language: Text,
    /// Proficiency, for example "fluent".
    pub level: Text,
}

/// An item of a plain list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    /// Id.
    pub id: NodeId,
    /// Text.
    pub text: Text,
}
