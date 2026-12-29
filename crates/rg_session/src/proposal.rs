//! Changes an agent proposes: the typed form agents send, and how each becomes ops.
//!
//! Every change is turned into ops with the editor's own rules (the same intents, so the same
//! validation) against a scratch copy of the document. A change that does not apply is rejected
//! with the reason and its index, and nothing of the proposal is kept.

use std::collections::HashMap;
use std::ops::RangeInclusive;

use rg_model::{
    Contact, DateEnd, DateError, DateInput, FieldKind, FieldRef, ItemsDisplay, LangTag, LinkKind,
    NodeId, NodeKind, Op, PartialDate, Resume, SectionBody, SectionKind, StyledText, TextScope,
    ThemeRef, VersionDesign, format_phone_international, is_email_address, is_web_address,
    parse_phone_input, resolve,
};
use rg_theme::{
    ENTRY_GAP_RANGE, EntryParts, HEADING_SIZE_RANGE, LINE_HEIGHT_RANGE, NAME_SIZE_RANGE,
    PART_GAP_RANGE, PartStyle, SECTION_GAP_RANGE, SIDE_MARGIN_RANGE, SectionOverrides,
    TEXT_SIZE_RANGE, TOP_MARGIN_RANGE, ThemeCustomization,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::agent_design::{
    read_accent, read_bullet, read_contacts, read_density, read_entries, read_font, read_header,
    read_heading, read_in_range, read_links, read_paper, read_part, read_part_color,
    read_separator, read_theme,
};
use crate::dates::{DateProblem, read_date};
use crate::design::{DesignChange, DesignSetting};
use crate::edit::{Context, Edit, entry_of, prepare};
use crate::error::{Result, SessionError};
use crate::ids::SharedIds;
use crate::intent::{
    ContactValue, DateField, DesignPatch, Intent, LinkScope, NewContact, NewContent, TextTarget,
    VersionStart,
};
use crate::marked_text::{text_from_marks, text_with_marks};
use crate::section_form::SectionForm;
use crate::tree::is_within;

/// One change an agent proposes: what it does, a short title and the reason the person reads in
/// the review.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ProposedChange {
    /// A short title of the change, shown in the review: "Lead with the result".
    pub title: String,
    /// Why the change is worth making, one sentence, shown in the review: "Added the -85%
    /// figure from your Northwind notes."
    pub reason: String,
    /// The language this change's texts are written in, such as `ru`, when it is not the
    /// proposal's: one proposal can write English and Russian side by side. The language must
    /// be one of the resume's, or be added by an earlier `add_language` change.
    #[serde(default)]
    pub language: Option<String>,
    /// A name for the node this change creates (an entry, a bullet, an item, a contact, a
    /// section or a version), so a later change of the same proposal can address it as
    /// `ref:<name>` before it has an id: `"ref": "job"`, then `"entry": "ref:job"`.
    #[serde(default, rename = "ref")]
    pub reference: Option<String>,
    /// What the change does.
    #[serde(flatten)]
    pub action: ChangeAction,
}

/// The fields of an entry a new entry starts with. Texts are written in the proposal's
/// language.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct EntryFields {
    /// The title: the job title, degree or project name.
    #[serde(default)]
    pub title: Option<String>,
    /// The organization: the employer, school or client.
    #[serde(default)]
    pub organization: Option<String>,
    /// The place.
    #[serde(default)]
    pub place: Option<String>,
    /// A short description; takes `**bold**` and `[words](address)`.
    #[serde(default)]
    pub description: Option<String>,
    /// The start date: "mar 2021", "2021-03" or "2021".
    #[serde(default)]
    pub start: Option<String>,
    /// The end date, or "present" for something still going.
    #[serde(default)]
    pub end: Option<String>,
    /// A link to the work: the project's page, the paper, the certificate.
    #[serde(default)]
    pub link: Option<String>,
}

/// The settings a `set_design` change sets; one left out stays as it is.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct DesignFields {
    /// The version, by id or `ref:`; the proposal's version when absent.
    #[serde(default)]
    pub version: Option<String>,
    /// A built-in theme id such as `standard`, `classic` or `compact`. Choosing a theme
    /// drops the adjustments of an earlier "Customize theme".
    #[serde(default)]
    pub theme: Option<String>,
    /// The accent: `default` (the theme's own), `violet`, `blue`, `teal`, `orange` or a
    /// color like `#7C3AED`.
    #[serde(default)]
    pub accent: Option<String>,
    /// The paper size: `a4` or `letter`.
    #[serde(default)]
    pub paper: Option<String>,
    /// `regular`, or `compact` for smaller type and tighter spacing.
    #[serde(default)]
    pub density: Option<String>,
    /// A font family such as `Inter` or `PT Serif` for every text, or `default` for the
    /// theme's own fonts.
    #[serde(default)]
    pub font: Option<String>,
    /// True to shrink spacing and type until the resume fits one page.
    #[serde(default)]
    pub fit_to_one_page: Option<bool>,
    /// Customize theme: the section heading style, `rule`, `caps`, `standard`, `chip`,
    /// `bar` or `centered`.
    #[serde(default)]
    pub heading: Option<String>,
    /// True to show the resume's photo in the version, false to hide it.
    #[serde(default)]
    pub photo: Option<bool>,
    /// Customize theme: where the header's text stands, `left` or `centered`.
    #[serde(default)]
    pub header: Option<String>,
    /// Customize theme: how the contacts are arranged, `row`, `lines` (one per line) or
    /// `columns` (two columns).
    #[serde(default)]
    pub contacts: Option<String>,
    /// Customize theme: what stands between contacts in a row, `dot`, `bar` or `bullet`.
    #[serde(default)]
    pub contact_separator: Option<String>,
    /// Customize theme: how link contacts print, `full` or `short` (no `https://`).
    #[serde(default)]
    pub links: Option<String>,
    /// Customize theme: how entries are set apart, `plain`, `timeline` or `cards`.
    #[serde(default)]
    pub entries: Option<String>,
    /// Customize theme: the gap between entries in points, 0 to 24.
    #[serde(default)]
    pub entry_gap: Option<f32>,
    /// Customize theme: a part of an entry to set apart, `title`, `place`, `description`,
    /// `bullets` or `keywords` (the line of tools under an entry), with `part_color`,
    /// `part_gap` or both.
    #[serde(default)]
    pub part: Option<String>,
    /// Customize theme: the color of `part`, `text`, `grey` or `accent`.
    #[serde(default)]
    pub part_color: Option<String>,
    /// Customize theme: the gap above `part` in points, 0 to 16; the title has the entry gap
    /// above it instead.
    #[serde(default)]
    pub part_gap: Option<f32>,
    /// Customize theme: the size of the body text in points, 7 to 12; the other texts but
    /// the name and the section titles move in proportion.
    #[serde(default)]
    pub text_size: Option<f32>,
    /// Customize theme: the size of the name in points, 14 to 36.
    #[serde(default)]
    pub name_size: Option<f32>,
    /// Customize theme: the size of section titles in points, 7 to 18.
    #[serde(default)]
    pub heading_size: Option<f32>,
    /// Customize theme: the left and right page margins in points, 18 to 72.
    #[serde(default)]
    pub side_margin: Option<f32>,
    /// Customize theme: the top page margin in points, 18 to 72.
    #[serde(default)]
    pub top_margin: Option<f32>,
    /// A section, by id or `ref:`: the change is then for sections of its kind only, and
    /// takes `entries`, `bullet`, `section_gap` (the gap above it), `entry_gap` and `part`
    /// with its color and gap.
    #[serde(default)]
    pub section: Option<String>,
    /// With `section`: true to make that kind of section follow the theme again.
    #[serde(default)]
    pub section_reset: bool,
    /// Customize theme: the bullet marker, `dot` or `dash`.
    #[serde(default)]
    pub bullet: Option<String>,
    /// Customize theme: the gap between sections in points, 0 to 40.
    #[serde(default)]
    pub section_gap: Option<f32>,
    /// Customize theme: the line height of bullets as a multiple of the font size, 1 to 2.
    #[serde(default)]
    pub line_height: Option<f32>,
}

/// What a change does. Node ids and field names are the ones `get_resume` lists; a node an
/// earlier change of the proposal creates is addressed as `ref:<name>`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ChangeAction {
    /// Replaces the text of one field. Every text `get_resume` lists names its `node` and
    /// `field`.
    SetField {
        /// The node that holds the field: a bullet, an entry, a section, `header`, a skill.
        node: String,
        /// The field of the node. `header`: `name`, `headline`. A section: `section_title`,
        /// and `prose` for a summary or a text block. An entry: `title`, `organization`,
        /// `place`, `description`, `link` (an address, or empty to remove it: written in the
        /// main language it is the link every language shares, in another language that
        /// language's own, and empty goes back to the shared one). A bullet: `bullet`. A keyword: `keyword`. A skill group: `group_label`. A skill: `skill`. A
        /// spoken language: `language`, `level`. A list item: `item`. A text contact: `text`.
        /// Dates have their own change, `set_dates`; the other contacts change with
        /// `set_contact`.
        field: String,
        /// The new text. `prose`, `description`, `bullet` and `item` take `**bold**` and
        /// `[words](address)` for a link, as `get_resume` shows them; the look of the other
        /// fields is the theme's.
        text: String,
        /// True to write the version's own text and leave the shared text (and the other
        /// versions) as they are; false changes the text of every version.
        #[serde(default)]
        own_to_version: bool,
        /// The version whose own text this is, by id or `ref:`, when it is not the proposal's
        /// version: one proposal can write a text for each version. Naming a version writes its
        /// own text, as `own_to_version` does.
        #[serde(default)]
        version: Option<String>,
    },
    /// Adds an entry (a job, a school, a project) to a section of entries.
    AddEntry {
        /// The section of entries.
        section: String,
        /// Where the entry goes, counted from 0; the end when absent.
        #[serde(default)]
        position: Option<usize>,
        /// What the entry starts with.
        #[serde(default)]
        fields: EntryFields,
        /// The bullets of the entry, in order; they take `**bold**` and `[words](address)`.
        #[serde(default)]
        bullets: Vec<String>,
    },
    /// Adds a bullet to an entry.
    AddBullet {
        /// The entry.
        entry: String,
        /// Where the bullet goes, counted from 0; the end when absent.
        #[serde(default)]
        position: Option<usize>,
        /// The text; takes `**bold**` and `[words](address)`.
        text: String,
    },
    /// Deletes a node (an entry, a bullet, a section, a skill, a contact) from every version.
    Remove {
        /// The node.
        node: String,
    },
    /// Moves a node within its list.
    Move {
        /// The node.
        node: String,
        /// The node it goes in front of; the end of the list when absent.
        #[serde(default)]
        before: Option<String>,
    },
    /// Hides a node in one version without deleting it.
    HideInVersion {
        /// The node.
        node: String,
        /// The version.
        version: String,
    },
    /// Shows a node a version hides.
    ShowInVersion {
        /// The node.
        node: String,
        /// The version.
        version: String,
    },
    /// Leaves a node out of one language of the resume, in every version: a phone number for
    /// one country, a profile nobody reads in another, a section a market does not expect.
    /// Two contacts of a kind, each shown in its own language, give each language its own.
    HideInLanguage {
        /// The node: a section, an entry, a bullet, a skill group, a contact or `contacts`.
        node: String,
        /// The language tag, such as `de`; the change's language when absent.
        #[serde(default)]
        tag: Option<String>,
    },
    /// Shows a node a language leaves out, with what it sits in.
    ShowInLanguage {
        /// The node.
        node: String,
        /// The language tag; the change's language when absent.
        #[serde(default)]
        tag: Option<String>,
    },
    /// Adds a version.
    CreateVersion {
        /// The version's name: "Platform, Stripe".
        name: String,
        /// What it starts from: `everything`, `blank` or the id of another version.
        #[serde(default = "everything")]
        from: String,
        /// The text of the job post the version is for.
        #[serde(default)]
        job_post: Option<String>,
    },
    /// Changes the design of a version as the Design tab does: any of its settings, and the
    /// adjustments of "Customize theme" (the header, the contacts, headings, entries, the
    /// keywords line, sizes and spacing), which apply to the theme the version has after this
    /// change. A setting left out stays. With `section`, the change is for sections of that
    /// kind only. `list_designs` lists every value with what it looks like.
    SetDesign(Box<DesignFields>),
    /// Adds a language to the resume: a translation of the same content. Until a text is
    /// written in it (with `set_field` and that change's `language`), the main language's text
    /// prints in its place.
    AddLanguage {
        /// The language tag, such as `ru` or `pt-BR`.
        tag: String,
    },
    /// Makes one of the resume's languages the main one.
    SetPrimaryLanguage {
        /// The language tag.
        tag: String,
    },
    /// Adds a contact to the header.
    AddContact {
        /// `email`, `phone`, `link` or `text` (any text, such as the city, written in the
        /// change's language).
        contact_type: String,
        /// The address, the number (with its country code, or read in `region`), the URL or
        /// the text.
        value: String,
        /// For a phone number without a country code, the ISO region it is read in, such as
        /// `DE`.
        #[serde(default)]
        region: Option<String>,
    },
    /// Adds a section, shown in the proposal's version. A resume has one section of each type
    /// at most, but any number of `text_block` and `item_list` sections.
    AddSection {
        /// `summary`, `experience`, `education`, `skills`, `languages`, `projects`,
        /// `certifications`, `publications`, `volunteering`, `awards`, `text_block` or
        /// `item_list`.
        section_type: String,
        /// A heading of its own; the default heading of its type in the resume's language when
        /// absent.
        #[serde(default)]
        section_title: Option<String>,
        /// Where the section goes among the sections, counted from 0; the end when absent.
        #[serde(default)]
        position: Option<usize>,
    },
    /// Sets the dates of an entry. A field that is absent stays; an empty one is cleared.
    SetDates {
        /// The entry.
        entry: String,
        /// The start: "mar 2021", "2021-03" or "2021".
        #[serde(default)]
        start: Option<String>,
        /// The end, or "present" for something still going.
        #[serde(default)]
        end: Option<String>,
    },
    /// Adds an item to a list. What it becomes depends on `parent`: a skill in a skill group,
    /// a new skill group (labelled `text`) in a skills section, a spoken language (with
    /// `level`) in a languages section, an item in a list section, a keyword of an entry.
    AddItem {
        /// The skill group, section or entry the item goes into.
        parent: String,
        /// The text: the skill, the group's label, the language, the item or the keyword. An
        /// item of a list section takes `**bold**` and `[words](address)`.
        text: String,
        /// For a spoken language, the level: "Native", "C1".
        #[serde(default)]
        level: Option<String>,
    },
    /// Renames the resume in the library.
    RenameResume {
        /// The new name.
        name: String,
    },
    /// Changes a contact as the contact popover does: its address, number or URL, or the text
    /// of a `text` contact in the change's language; with `contact_type`, it becomes a contact
    /// of that type at the same place, with a new id. `remove` deletes a contact.
    SetContact {
        /// The contact.
        contact: String,
        /// The new value: the address, the number (with its country code, or read in
        /// `region`), the URL or the text.
        value: String,
        /// `email`, `phone`, `link` or `text`, to change the type; the contact's own when
        /// absent.
        #[serde(default)]
        contact_type: Option<String>,
        /// For a phone number without a country code, the ISO region it is read in, such as
        /// `DE`.
        #[serde(default)]
        region: Option<String>,
    },
    /// Shows the items of a section of skills or a list section in a row or as bullets, as the
    /// section settings' "Show the items" does.
    SetSectionDisplay {
        /// The section.
        section: String,
        /// `row` or `bullets`; a text block or a list section also takes `text`, which makes
        /// each item a line of one text, as `row` or `bullets` makes each line of a text an
        /// item. Between a text and a list the section gets a new id, which the answer lists.
        display: String,
    },
    /// Gives texts a version rewrote for itself (`own_text: true` in `get_resume`) back to the
    /// text every version shares, as "Back to shared" does: the version then follows the
    /// shared text again. Without `node` it covers every own text of the version.
    UseSharedText {
        /// The version, by id or `ref:`; the proposal's version when absent.
        #[serde(default)]
        version: Option<String>,
        /// The node whose own texts go, with everything inside it (a section with its
        /// entries, an entry with its bullets); every own text of the version when absent.
        #[serde(default)]
        node: Option<String>,
        /// One field of `node`, by the name `get_resume` gives it; every field when absent.
        #[serde(default)]
        field: Option<String>,
        /// True to drop only the own texts that read exactly as the shared text does, which
        /// changes nothing on the page; false drops them all.
        #[serde(default)]
        only_identical: bool,
        /// True to cover every language of the resume; false only the change's language.
        #[serde(default)]
        all_languages: bool,
    },
    /// Renames a version.
    RenameVersion {
        /// The version, by id or `ref:`.
        version: String,
        /// The new name.
        name: String,
    },
    /// Deletes a version with what it hides and its own texts; the shared content stays. The
    /// last version and the proposal's own version cannot be deleted.
    RemoveVersion {
        /// The version, by id or `ref:`.
        version: String,
    },
    /// Moves a version in the list of versions.
    MoveVersion {
        /// The version, by id or `ref:`.
        version: String,
        /// The version it goes in front of; the end of the list when absent.
        #[serde(default)]
        before: Option<String>,
    },
    /// Sets the job post a version is written for, which the keyword match of
    /// `check_screening` reads; an empty text removes it.
    SetJobPost {
        /// The version, by id or `ref:`; the proposal's version when absent.
        #[serde(default)]
        version: Option<String>,
        /// The text of the job post.
        text: String,
    },
    /// Removes a language from the resume with every text written in it. The main language
    /// cannot be removed.
    RemoveLanguage {
        /// The language tag, such as `de`.
        tag: String,
    },
}

/// How a change addresses a node an earlier change of the proposal created.
const REF_PREFIX: &str = "ref:";

fn everything() -> String {
    "everything".to_owned()
}

/// What a change does, for the review and the marks on the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    /// A text was replaced.
    SetField,
    /// An entry was added.
    AddEntry,
    /// A bullet was added.
    AddBullet,
    /// A node was deleted.
    Remove,
    /// A node was moved.
    Move,
    /// A node is hidden in a version.
    HideInVersion,
    /// A node is shown in a version.
    ShowInVersion,
    /// A version was added.
    CreateVersion,
    /// The design of a version was changed.
    SetDesign,
    /// A language was added.
    AddLanguage,
    /// The main language changed.
    SetPrimaryLanguage,
    /// A contact was added.
    AddContact,
    /// A section was added.
    AddSection,
    /// The dates of an entry changed.
    SetDates,
    /// A skill, group, language, list item or keyword was added.
    AddItem,
    /// The resume was renamed.
    RenameResume,
    /// A contact was changed.
    SetContact,
    /// A section shows its items in a row or as bullets.
    SetSectionDisplay,
    /// Own texts of a version went back to the shared text.
    UseSharedText,
    /// A version was renamed.
    RenameVersion,
    /// A version was deleted.
    RemoveVersion,
    /// A version was moved in the list.
    MoveVersion,
    /// The job post of a version changed.
    SetJobPost,
    /// A language was removed.
    RemoveLanguage,
    /// A node is left out of a language.
    HideInLanguage,
    /// A node is shown in a language again.
    ShowInLanguage,
}

impl ChangeAction {
    /// The kind, as the tool names it.
    pub fn kind(&self) -> ChangeKind {
        match self {
            Self::SetField { .. } => ChangeKind::SetField,
            Self::AddEntry { .. } => ChangeKind::AddEntry,
            Self::AddBullet { .. } => ChangeKind::AddBullet,
            Self::Remove { .. } => ChangeKind::Remove,
            Self::Move { .. } => ChangeKind::Move,
            Self::HideInVersion { .. } => ChangeKind::HideInVersion,
            Self::ShowInVersion { .. } => ChangeKind::ShowInVersion,
            Self::CreateVersion { .. } => ChangeKind::CreateVersion,
            Self::SetDesign(_) => ChangeKind::SetDesign,
            Self::AddLanguage { .. } => ChangeKind::AddLanguage,
            Self::SetPrimaryLanguage { .. } => ChangeKind::SetPrimaryLanguage,
            Self::AddContact { .. } => ChangeKind::AddContact,
            Self::AddSection { .. } => ChangeKind::AddSection,
            Self::SetDates { .. } => ChangeKind::SetDates,
            Self::AddItem { .. } => ChangeKind::AddItem,
            Self::RenameResume { .. } => ChangeKind::RenameResume,
            Self::SetContact { .. } => ChangeKind::SetContact,
            Self::SetSectionDisplay { .. } => ChangeKind::SetSectionDisplay,
            Self::UseSharedText { .. } => ChangeKind::UseSharedText,
            Self::RenameVersion { .. } => ChangeKind::RenameVersion,
            Self::RemoveVersion { .. } => ChangeKind::RemoveVersion,
            Self::MoveVersion { .. } => ChangeKind::MoveVersion,
            Self::SetJobPost { .. } => ChangeKind::SetJobPost,
            Self::RemoveLanguage { .. } => ChangeKind::RemoveLanguage,
            Self::HideInLanguage { .. } => ChangeKind::HideInLanguage,
            Self::ShowInLanguage { .. } => ChangeKind::ShowInLanguage,
        }
    }
}

impl ChangeKind {
    /// The name used in the tool and in readable errors: `set_field`.
    pub fn name(self) -> &'static str {
        match self {
            Self::SetField => "set_field",
            Self::AddEntry => "add_entry",
            Self::AddBullet => "add_bullet",
            Self::Remove => "remove",
            Self::Move => "move",
            Self::HideInVersion => "hide_in_version",
            Self::ShowInVersion => "show_in_version",
            Self::CreateVersion => "create_version",
            Self::SetDesign => "set_design",
            Self::AddLanguage => "add_language",
            Self::SetPrimaryLanguage => "set_primary_language",
            Self::AddContact => "add_contact",
            Self::AddSection => "add_section",
            Self::SetDates => "set_dates",
            Self::AddItem => "add_item",
            Self::RenameResume => "rename_resume",
            Self::SetContact => "set_contact",
            Self::SetSectionDisplay => "set_section_display",
            Self::UseSharedText => "use_shared_text",
            Self::RenameVersion => "rename_version",
            Self::RemoveVersion => "remove_version",
            Self::MoveVersion => "move_version",
            Self::SetJobPost => "set_job_post",
            Self::RemoveLanguage => "remove_language",
            Self::HideInLanguage => "hide_in_language",
            Self::ShowInLanguage => "show_in_language",
        }
    }
}

/// A change planned against the document: its ops and what the review shows of it.
#[derive(Debug, Clone, PartialEq)]
pub struct PlannedChange {
    /// What it does.
    pub kind: ChangeKind,
    /// The agent's title.
    pub title: String,
    /// The agent's reason.
    pub reason: String,
    /// The version the change is for: the proposal's, or the one a hide, show or design change
    /// names.
    pub version: NodeId,
    /// The node the page shows the change at, when it has a block there.
    pub target: Option<NodeId>,
    /// The text before the change, where there is one.
    pub before: Option<String>,
    /// The text after the change, where there is one.
    pub after: Option<String>,
    /// The node the change creates, when it creates one: the entry, bullet, item, contact,
    /// section or version. It exists once the change is applied.
    pub created: Option<NodeId>,
    /// The settings a design change sets, with the design before and after it.
    pub design: Option<DesignChange>,
    /// The ops of the change, in order.
    pub ops: Vec<Op>,
}

/// Plans `changes` against `resume` for `version` in `lang`. All changes are applied to a scratch
/// copy in order, so a later change sees the earlier ones. The first change that does not apply
/// fails the whole list. `refs` names nodes earlier changes created; the names the changes give
/// are added, and every name comes back with the plan.
pub(crate) fn plan(
    resume: &Resume,
    version: &NodeId,
    lang: &LangTag,
    today: PartialDate,
    ids: SharedIds,
    refs: HashMap<String, NodeId>,
    changes: Vec<ProposedChange>,
) -> Result<(Vec<PlannedChange>, HashMap<String, NodeId>)> {
    if resume.version(version).is_none() {
        return Err(SessionError::UnknownVersion(version.clone()));
    }
    if !resume.languages.contains(lang) {
        return Err(SessionError::UnknownLanguage(lang.clone()));
    }
    let mut planner = Planner {
        scratch: resume.clone(),
        version: version.clone(),
        lang: lang.clone(),
        today,
        ids,
        refs,
    };
    let list = changes
        .into_iter()
        .enumerate()
        .map(|(index, change)| {
            let kind = change.action.kind();
            planner
                .plan_one(change)
                .map_err(|error| SessionError::InvalidChange {
                    index,
                    kind: kind.name(),
                    reason: error.to_string(),
                })
        })
        .collect::<Result<Vec<_>>>()?;
    Ok((list, planner.refs))
}

struct Planner {
    scratch: Resume,
    version: NodeId,
    lang: LangTag,
    today: PartialDate,
    ids: SharedIds,
    /// The nodes earlier changes created, by the name each gave them.
    refs: HashMap<String, NodeId>,
}

/// What a change that only restates the resume is refused with.
const NOTHING_CHANGES: &str = "it would not change the resume: it already reads that way";

impl Planner {
    /// Runs an intent as the editor would for `version` and keeps its ops on the scratch copy;
    /// `None` when it would change nothing.
    fn try_run(&mut self, version: &NodeId, intent: Intent) -> Result<Option<Edit>> {
        let prepared = {
            let mut cx = Context {
                resume: &self.scratch,
                version,
                lang: &self.lang,
                ids: &mut self.ids,
            };
            prepare(&mut cx, intent)?
        };
        let Some(edit) = prepared.edit else {
            return Ok(None);
        };
        rg_model::apply_all(&mut self.scratch, edit.ops.clone())?;
        Ok(Some(edit))
    }

    /// Runs an intent like [`Self::try_run`]; one that would change nothing is refused.
    fn run(&mut self, version: &NodeId, intent: Intent) -> Result<Edit> {
        self.try_run(version, intent)?
            .ok_or_else(|| SessionError::NotApplicable(NOTHING_CHANGES.to_owned()))
    }

    /// The design `version` has on the scratch copy.
    fn design_of(&self, version: &NodeId) -> VersionDesign {
        self.scratch
            .version(version)
            .map_or_default(|v| v.design.clone())
    }

    fn run_here(&mut self, intent: Intent) -> Result<Edit> {
        let version = self.version.clone();
        self.run(&version, intent)
    }

    fn text_of(&self, version: &NodeId, field: &FieldRef) -> Option<String> {
        resolve(&self.scratch, version, &self.lang)
            .texts()
            .into_iter()
            .find(|text| &text.field == field)
            .map(|text| text_with_marks(&text.text, field.field))
    }

    fn describe(&self, id: &NodeId) -> Option<String> {
        describe_node(&self.scratch, id, &self.lang)
    }

    /// The text field `name` of node `id`, by the names `get_resume` gives fields (a contact's
    /// text is `text`). A name the node has no field of is refused with the fields it has.
    fn field_named(&self, id: &NodeId, name: &str) -> Result<FieldRef> {
        let kind = if *id == NodeId::header() {
            NodeKind::Header
        } else {
            self.scratch
                .nodes()
                .into_iter()
                .find(|(node, _)| node == id)
                .map(|(_, kind)| kind)
                .ok_or_else(|| SessionError::UnknownNode(id.clone()))?
        };
        if let Some(field) = FieldKind::of_node(kind).find(|field| field_name(*field) == name) {
            return Ok(FieldRef::new(id.clone(), field));
        }
        let mut names: Vec<&str> = FieldKind::of_node(kind).map(field_name).collect();
        if kind == NodeKind::Entry {
            names.push("link");
        }
        Err(SessionError::NotApplicable(if names.is_empty() {
            format!("{id} is a {} and has no text to set", kind.name())
        } else {
            format!(
                "{id} is a {} and has no field {name:?}; its fields are {}",
                kind.name(),
                names.join(", ")
            )
        }))
    }

    /// The node `text` names: an id, or `ref:<name>` for a node an earlier change created.
    fn node(&self, text: &str) -> Result<NodeId> {
        let text = text.trim();
        match text.strip_prefix(REF_PREFIX) {
            Some(name) => self.refs.get(name.trim()).cloned().ok_or_else(|| {
                SessionError::NotApplicable(format!(
                    "no earlier change of this proposal has \"ref\": {:?}",
                    name.trim()
                ))
            }),
            None => Ok(NodeId::parse(text)?),
        }
    }

    /// The version `text` names, by id or by ref.
    fn version_of(&self, text: &str) -> Result<NodeId> {
        let id = self.node(text)?;
        self.scratch
            .version(&id)
            .map(|v| v.id.clone())
            .ok_or(SessionError::UnknownVersion(id))
    }

    /// Plans `change` in its own language when it names one, else in the proposal's, and keeps
    /// the node it creates under its ref.
    fn plan_one(&mut self, mut change: ProposedChange) -> Result<PlannedChange> {
        let reference = change.reference.take();
        let planned = match change.language.take() {
            None => self.plan_action(change)?,
            Some(tag) => {
                let lang = language(&tag)?;
                if !self.scratch.languages.contains(&lang) {
                    return Err(SessionError::NotApplicable(format!(
                        "the resume has no language {lang}; add it first with add_language"
                    )));
                }
                let proposal_lang = std::mem::replace(&mut self.lang, lang);
                let planned = self.plan_action(change);
                self.lang = proposal_lang;
                planned?
            }
        };
        if let Some(name) = reference {
            self.keep_ref(name.trim(), &planned)?;
        }
        Ok(planned)
    }

    fn keep_ref(&mut self, name: &str, planned: &PlannedChange) -> Result<()> {
        if name.is_empty() || name.starts_with(REF_PREFIX) {
            return Err(SessionError::NotApplicable(
                "a ref is a short name such as \"job\"".to_owned(),
            ));
        }
        if self.refs.contains_key(name) {
            return Err(SessionError::NotApplicable(format!(
                "an earlier change already has \"ref\": {name:?}"
            )));
        }
        let created = planned.created.clone().ok_or_else(|| {
            SessionError::NotApplicable(format!(
                "{} creates nothing a ref could name; add_entry, add_bullet, add_item, \
                 add_contact, add_section, create_version and set_contact with a new \
                 contact_type do",
                planned.kind.name()
            ))
        })?;
        self.refs.insert(name.to_owned(), created);
        Ok(())
    }

    #[allow(clippy::too_many_lines)] // one arm per kind of change, clearer unsplit
    fn plan_action(&mut self, change: ProposedChange) -> Result<PlannedChange> {
        let ProposedChange {
            title,
            reason,
            action,
            ..
        } = change;
        if title.trim().is_empty() || reason.trim().is_empty() {
            return Err(SessionError::NotApplicable(
                "every change needs a title and a reason".to_owned(),
            ));
        }
        let kind = action.kind();
        let mut planned = PlannedChange {
            kind,
            title,
            reason,
            version: self.version.clone(),
            target: None,
            before: None,
            after: None,
            created: None,
            design: None,
            ops: Vec::new(),
        };
        match action {
            ChangeAction::SetField {
                node: id,
                field,
                text,
                own_to_version,
                version,
            } => {
                let id = self.node(&id)?;
                let field = field.trim();
                let version = version.as_deref().map(|v| self.version_of(v)).transpose()?;
                let own_to_version = own_to_version || version.is_some();
                let version = version.unwrap_or_else(|| self.version.clone());
                planned.version = version.clone();
                let edit = if field == "link" {
                    planned.before = self.link_of(&id)?;
                    let link = entry_link(&text)?;
                    let scope = self.link_scope(&id)?;
                    self.run_here(Intent::SetEntryLink {
                        entry: id.clone(),
                        link,
                        scope,
                    })
                } else {
                    let field = self.field_named(&id, field)?;
                    planned.before = self.text_of(&version, &field);
                    let target = if own_to_version {
                        TextTarget::OwnToVersion
                    } else {
                        TextTarget::Shared
                    };
                    let value = text_from_marks(&text, field.field);
                    self.run(
                        &version,
                        Intent::SetText {
                            field,
                            value,
                            target,
                        },
                    )
                };
                let edit = edit.map_err(|error| match error {
                    SessionError::NotApplicable(reason) if reason == NOTHING_CHANGES => {
                        SessionError::NotApplicable(format!(
                            "{field} of {id} already reads {text:?}; nothing to change"
                        ))
                    }
                    other => other,
                })?;
                planned.after = if field == "link" {
                    Some(self.link_of(&id)?.unwrap_or_default())
                } else {
                    Some(text)
                };
                planned.target = Some(id);
                planned.ops = edit.ops;
            }
            ChangeAction::AddEntry {
                section,
                position,
                fields,
                bullets,
            } => {
                let section = self.node(&section)?;
                let edit = self.run_here(Intent::Insert {
                    content: NewContent::Entry {
                        section: section.clone(),
                    },
                    index: position,
                })?;
                let entry = edit.created.first().cloned().ok_or_else(|| {
                    SessionError::NotApplicable("the entry was not created".to_owned())
                })?;
                planned.ops = edit.ops;
                planned.after = fields.title.clone().filter(|t| !t.trim().is_empty());
                let texts = [
                    (rg_model::FieldKind::Title, &fields.title),
                    (rg_model::FieldKind::Organization, &fields.organization),
                    (rg_model::FieldKind::Place, &fields.place),
                    (rg_model::FieldKind::Description, &fields.description),
                ];
                for (kind, text) in texts {
                    if let Some(text) = text.as_ref().filter(|t| !t.trim().is_empty()) {
                        let edit = self.run_here(Intent::SetText {
                            field: FieldRef::new(entry.clone(), kind),
                            value: text_from_marks(text, kind),
                            target: TextTarget::Shared,
                        })?;
                        planned.ops.extend(edit.ops);
                    }
                }
                let dates: Vec<(DateField, String)> = [
                    (DateField::Start, fields.start.clone()),
                    (DateField::End, fields.end.clone()),
                ]
                .into_iter()
                .filter_map(|(field, text)| {
                    text.filter(|t| !t.trim().is_empty()).map(|t| (field, t))
                })
                .collect();
                if !dates.is_empty() {
                    planned.ops.extend(self.set_dates(&entry, &dates)?);
                }
                if let Some(link) = fields
                    .link
                    .as_deref()
                    .map(entry_link)
                    .transpose()?
                    .flatten()
                {
                    let edit = self.run_here(Intent::SetEntryLink {
                        entry: entry.clone(),
                        link: Some(link),
                        scope: LinkScope::Shared,
                    })?;
                    planned.ops.extend(edit.ops);
                }
                let bullets: Vec<StyledText> = bullets
                    .iter()
                    .filter(|b| !b.trim().is_empty())
                    .map(|b| text_from_marks(b, FieldKind::Bullet))
                    .collect();
                if !bullets.is_empty() {
                    let edit = self.run_here(Intent::Insert {
                        content: NewContent::Bullets {
                            entry: entry.clone(),
                            texts: bullets,
                        },
                        index: None,
                    })?;
                    planned.ops.extend(edit.ops);
                }
                planned.target = Some(entry.clone());
                planned.created = Some(entry);
            }
            ChangeAction::AddBullet {
                entry,
                position,
                text,
            } => {
                if text.trim().is_empty() {
                    return Err(SessionError::NotApplicable(
                        "the bullet has no text".to_owned(),
                    ));
                }
                let entry = self.node(&entry)?;
                let edit = self.run_here(Intent::Insert {
                    content: NewContent::Bullets {
                        entry,
                        texts: vec![text_from_marks(&text, FieldKind::Bullet)],
                    },
                    index: position,
                })?;
                planned.target = edit.created.first().cloned();
                planned.created.clone_from(&planned.target);
                planned.after = Some(text);
                planned.ops = edit.ops;
            }
            ChangeAction::Remove { node: id } => {
                let id = self.node(&id)?;
                planned.before = self.describe(&id);
                let edit = self.run_here(Intent::Remove { node: id.clone() })?;
                planned.target = Some(id);
                planned.ops = edit.ops;
            }
            ChangeAction::Move { node: id, before } => {
                let id = self.node(&id)?;
                let before = before.as_deref().map(|b| self.node(b)).transpose()?;
                let edit = self.run_here(Intent::MoveBefore {
                    node: id.clone(),
                    before,
                })?;
                planned.before = self.describe(&id);
                planned.target = Some(id);
                planned.ops = edit.ops;
            }
            ChangeAction::HideInVersion { node: id, version }
            | ChangeAction::ShowInVersion { node: id, version } => {
                let included = kind == ChangeKind::ShowInVersion;
                let id = self.node(&id)?;
                let version = self.version_of(&version)?;
                planned.before = self.describe(&id);
                planned.version = version.clone();
                let edit = self.run(
                    &version,
                    Intent::SetIncluded {
                        node: id.clone(),
                        included,
                    },
                )?;
                planned.target = Some(id);
                planned.ops = edit.ops;
            }
            ChangeAction::HideInLanguage { node: id, tag }
            | ChangeAction::ShowInLanguage { node: id, tag } => {
                let shown = kind == ChangeKind::ShowInLanguage;
                let id = self.node(&id)?;
                let lang = match tag {
                    Some(tag) => language(&tag)?,
                    None => self.lang.clone(),
                };
                planned.before = self.describe(&id);
                planned.after = Some(lang.to_string());
                let edit = self.run_here(Intent::SetShownInLanguage {
                    node: id.clone(),
                    lang,
                    shown,
                })?;
                planned.target = Some(id);
                planned.ops = edit.ops;
            }
            ChangeAction::CreateVersion {
                name,
                from,
                job_post,
            } => {
                let start = match from.trim() {
                    "" | "everything" => VersionStart::Everything,
                    "blank" => VersionStart::Blank,
                    other => VersionStart::Like(self.version_of(other)?),
                };
                let edit = self.run_here(Intent::CreateVersion {
                    name: name.clone(),
                    start,
                    job_text: job_post.filter(|post| !post.trim().is_empty()),
                })?;
                planned.created = edit.open_version.clone();
                planned.after = Some(name);
                planned.ops = edit.ops;
            }
            ChangeAction::SetDesign(design) => {
                self.plan_design(&design, &mut planned)?;
            }
            ChangeAction::AddLanguage { tag } => {
                let lang = language(&tag)?;
                planned.after = Some(lang.to_string());
                planned.ops = self.run_here(Intent::AddLanguage { lang })?.ops;
            }
            ChangeAction::SetPrimaryLanguage { tag } => {
                let lang = language(&tag)?;
                planned.before = Some(self.scratch.languages.primary.to_string());
                planned.after = Some(lang.to_string());
                planned.ops = self.run_here(Intent::SetPrimaryLanguage { lang })?.ops;
            }
            ChangeAction::AddContact {
                contact_type,
                value,
                region,
            } => {
                let contact = new_contact(&contact_type, &value, region.as_deref())?;
                let edit = self.run_here(Intent::Insert {
                    content: NewContent::Contact(contact),
                    index: None,
                })?;
                planned.target = edit.created.first().cloned();
                planned.created.clone_from(&planned.target);
                planned.after = Some(value);
                planned.ops = edit.ops;
            }
            ChangeAction::AddSection {
                section_type,
                section_title: own_title,
                position,
            } => {
                let kind: SectionKind =
                    serde_json::from_value(serde_json::Value::String(section_type.clone()))
                        .map_err(|_| {
                            SessionError::NotApplicable(format!(
                                "{section_type:?} is not a section type; use summary, \
                                 experience, education, skills, languages, projects, \
                                 certifications, publications, volunteering, awards, \
                                 text_block or item_list"
                            ))
                        })?;
                let edit = self.run_here(Intent::Insert {
                    content: NewContent::Section {
                        kind,
                        with_blank: false,
                    },
                    index: position,
                })?;
                let section = edit.created.first().cloned().ok_or_else(|| {
                    SessionError::NotApplicable("the section was not created".to_owned())
                })?;
                planned.ops = edit.ops;
                if let Some(text) = own_title.filter(|t| !t.trim().is_empty()) {
                    let edit = self.run_here(Intent::SetText {
                        field: FieldRef::new(section.clone(), FieldKind::SectionTitle),
                        value: text.as_str().into(),
                        target: TextTarget::Shared,
                    })?;
                    planned.ops.extend(edit.ops);
                    planned.after = Some(text);
                } else {
                    let title = rg_layout::Language::from_tag(&self.lang).default_title(kind);
                    planned.after = Some(title.to_owned());
                }
                planned.target = Some(section.clone());
                planned.created = Some(section);
            }
            ChangeAction::SetDates { entry, start, end } => {
                let entry = self.node(&entry)?;
                let dates = [(DateField::Start, start), (DateField::End, end)];
                let dates: Vec<_> = dates
                    .into_iter()
                    .filter_map(|(field, text)| text.map(|text| (field, text)))
                    .collect();
                if dates.is_empty() {
                    return Err(SessionError::NotApplicable(
                        "give a start, an end or both".to_owned(),
                    ));
                }
                planned.before = self.describe_dates(&entry);
                planned.ops = self.set_dates(&entry, &dates)?;
                planned.after = self.describe_dates(&entry);
                planned.target = Some(entry);
            }
            ChangeAction::AddItem {
                parent,
                text,
                level,
            } => {
                if text.trim().is_empty() {
                    return Err(SessionError::NotApplicable(
                        "the item has no text".to_owned(),
                    ));
                }
                let parent = self.node(&parent)?;
                let content = item_content(&self.scratch, parent, text.clone(), level)?;
                let edit = self.run_here(Intent::Insert {
                    content,
                    index: None,
                })?;
                planned.target = edit.created.first().cloned();
                planned.created.clone_from(&planned.target);
                planned.after = Some(text);
                planned.ops = edit.ops;
            }
            ChangeAction::RenameResume { name } => {
                planned.before = Some(self.scratch.name.clone());
                planned.after = Some(name.clone());
                planned.ops = self.run_here(Intent::RenameResume { name })?.ops;
            }
            ChangeAction::SetContact {
                contact,
                value,
                contact_type,
                region,
            } => {
                let id = self.node(&contact)?;
                planned.before = self.describe(&id);
                let edit =
                    self.set_contact(&id, &value, contact_type.as_deref(), region.as_deref())?;
                planned.created = edit.created.first().cloned();
                let target = planned.created.clone().unwrap_or(id);
                // As the page prints it: a phone number formatted, not as the agent typed it.
                planned.after = self
                    .describe(&target)
                    .or_else(|| Some(value.trim().to_owned()));
                planned.target = Some(target);
                planned.ops = edit.ops;
            }
            ChangeAction::SetSectionDisplay { section, display } => {
                let id = self.node(&section)?;
                let (current, form) = self.section_form(&id, &display)?;
                planned.before = Some(form_name(current).to_owned());
                planned.after = Some(form_name(form).to_owned());
                let intent = match (current, form) {
                    (Shown::Items(_), Shown::Items(display)) => Intent::SetItemsDisplay {
                        section: id.clone(),
                        display,
                    },
                    (_, form) => Intent::SetSectionForm {
                        section: id.clone(),
                        form: form.section_form(),
                    },
                };
                let edit = self.run_here(intent)?;
                planned.created = edit.created.first().cloned();
                planned.target = Some(planned.created.clone().unwrap_or(id));
                planned.ops = edit.ops;
            }
            ChangeAction::UseSharedText {
                version,
                node,
                field,
                only_identical,
                all_languages,
            } => {
                let version = match version {
                    Some(text) => self.version_of(&text)?,
                    None => self.version.clone(),
                };
                let node = node.as_deref().map(|id| self.node(id)).transpose()?;
                let field = match (&node, field) {
                    (Some(id), Some(name)) => Some(self.field_named(id, name.trim())?),
                    (None, Some(_)) => {
                        return Err(SessionError::NotApplicable(
                            "a field needs the node that holds it".to_owned(),
                        ));
                    }
                    (_, None) => None,
                };
                let dropped = self.own_texts(
                    &version,
                    node.as_ref(),
                    field.as_ref(),
                    only_identical,
                    all_languages,
                );
                if dropped.is_empty() {
                    return Err(SessionError::NotApplicable(format!(
                        "version {version} has no own text there{}; get_resume marks own \
                         texts with own_text: true",
                        if only_identical {
                            " that reads as the shared text does"
                        } else {
                            ""
                        }
                    )));
                }
                if let [(only, lang, own)] = dropped.as_slice() {
                    planned.before = Some(text_with_marks(own, only.field));
                    planned.after = self
                        .scratch
                        .texts()
                        .into_iter()
                        .find(|(shared, _)| shared == only)
                        .and_then(|(_, text)| text.get_raw(lang))
                        .map(|text| text_with_marks(text, only.field));
                    planned.target = Some(only.node.clone());
                }
                let ops: Vec<Op> = dropped
                    .into_iter()
                    .map(|(field, lang, _)| Op::SetText {
                        field,
                        lang,
                        scope: TextScope::Version(version.clone()),
                        value: None,
                    })
                    .collect();
                rg_model::apply_all(&mut self.scratch, ops.clone())?;
                planned.version = version;
                planned.ops = ops;
            }
            ChangeAction::RenameVersion { version, name } => {
                let version = self.version_of(&version)?;
                planned.before = self.scratch.version(&version).map(|v| v.name.clone());
                planned.after = Some(name.trim().to_owned());
                planned.ops = self
                    .run_here(Intent::RenameVersion {
                        version: version.clone(),
                        name,
                    })?
                    .ops;
                planned.version = version;
            }
            ChangeAction::RemoveVersion { version } => {
                let version = self.version_of(&version)?;
                if version == self.version {
                    return Err(SessionError::NotApplicable(
                        "a proposal cannot delete its own version; send the proposal with \
                         another version_id"
                            .to_owned(),
                    ));
                }
                planned.before = self.scratch.version(&version).map(|v| v.name.clone());
                planned.ops = self.run_here(Intent::RemoveVersion { version })?.ops;
            }
            ChangeAction::MoveVersion { version, before } => {
                let version = self.version_of(&version)?;
                let before = before
                    .as_deref()
                    .map(|other| self.version_of(other))
                    .transpose()?;
                planned.before = self.scratch.version(&version).map(|v| v.name.clone());
                planned.ops = self.run_here(Intent::MoveVersion { version, before })?.ops;
            }
            ChangeAction::SetJobPost { version, text } => {
                let version = match version {
                    Some(text) => self.version_of(&text)?,
                    None => self.version.clone(),
                };
                let first_line = |text: &str| {
                    text.trim()
                        .lines()
                        .next()
                        .map(|line| line.trim().to_owned())
                        .filter(|line| !line.is_empty())
                };
                planned.before = self
                    .scratch
                    .version(&version)
                    .and_then(|v| v.job.as_ref())
                    .and_then(|job| first_line(&job.text));
                planned.after = first_line(&text);
                planned.ops = self.run(&version, Intent::SetJobText { text })?.ops;
                planned.version = version;
            }
            ChangeAction::RemoveLanguage { tag } => {
                let lang = language(&tag)?;
                if lang == self.lang {
                    return Err(SessionError::NotApplicable(format!(
                        "{lang} is the language this change is written in; send it in \
                         another language"
                    )));
                }
                planned.before = Some(lang.to_string());
                planned.ops = self.run_here(Intent::RemoveLanguage { lang })?.ops;
            }
        }
        Ok(planned)
    }

    /// Plans a `set_design` change: the Design tab's settings, then the Customize panel's,
    /// or, with a section, what only sections of its kind do.
    fn plan_design(&mut self, design: &DesignFields, planned: &mut PlannedChange) -> Result<()> {
        let version = match &design.version {
            Some(text) => self.version_of(text)?,
            None => self.version.clone(),
        };
        let (patch, customization) = read_design(design)?;
        let settings = DesignSetting::set_by(&patch, &customization);
        let before = self.design_of(&version);
        let mut ops = Vec::new();
        let section = match &design.section {
            Some(text) => Some(self.section_kind(text)?),
            None if design.section_reset => {
                return Err(SessionError::NotApplicable(
                    "section_reset needs the section it is for".to_owned(),
                ));
            }
            None => None,
        };
        if let Some(kind) = section {
            let look = SectionOverrides {
                entries: customization.entries,
                bullet: customization.bullet,
                gap_above: customization.section_gap,
                entry_gap: customization.entry_gap,
                parts: customization.parts,
            };
            let for_page = ThemeCustomization {
                entries: None,
                bullet: None,
                section_gap: None,
                entry_gap: None,
                parts: EntryParts::default(),
                ..customization
            };
            if patch != DesignPatch::default() || for_page != ThemeCustomization::default() {
                return Err(SessionError::NotApplicable(
                    "with a section, set_design takes entries, bullet, section_gap, entry_gap \
                     and part with part_color and part_gap; send the page's settings in a \
                     change without section"
                        .to_owned(),
                ));
            }
            let intent = if design.section_reset {
                Intent::ResetSectionLook { kind }
            } else if look.is_empty() {
                return Err(SessionError::NotApplicable(
                    "set_design for a section needs at least one of entries, bullet, \
                     section_gap, entry_gap, part with part_color or part_gap, or \
                     section_reset"
                        .to_owned(),
                ));
            } else {
                Intent::CustomizeSection { kind, look }
            };
            if let Some(edit) = self.try_run(&version, intent)? {
                ops.extend(edit.ops);
            }
        } else {
            if settings.is_empty() {
                return Err(SessionError::NotApplicable(
                    "set_design needs at least one setting: theme, accent, paper, density, \
                     font, fit_to_one_page, photo, or one of Customize theme's (list_designs \
                     names them)"
                        .to_owned(),
                ));
            }
            if patch != DesignPatch::default()
                && let Some(edit) = self.try_run(&version, Intent::SetDesign(patch))?
            {
                ops.extend(edit.ops);
            }
            if customization != ThemeCustomization::default()
                && let Some(edit) = self.try_run(&version, Intent::CustomizeTheme(customization))?
            {
                ops.extend(edit.ops);
            }
        }
        if ops.is_empty() {
            return Err(SessionError::NotApplicable(NOTHING_CHANGES.to_owned()));
        }
        planned.design = Some(DesignChange {
            before,
            after: self.design_of(&version),
            settings,
            section: section.map(|kind| kind.name().to_owned()),
        });
        planned.version = version;
        planned.ops = ops;
        Ok(())
    }

    /// The kind of the section `text` names, by id or `ref:`.
    fn section_kind(&self, text: &str) -> Result<SectionKind> {
        let id = self.node(text)?;
        self.scratch
            .sections
            .iter()
            .find(|section| section.id == id)
            .map(|section| section.kind)
            .ok_or_else(|| SessionError::NotApplicable(format!("{id} is not a section")))
    }

    /// The own texts of `version` a `use_shared_text` change drops: each with its language
    /// and what it reads. `node` narrows them to a node and what is inside it, `field` to one
    /// field; `only_identical` keeps those that read as the shared text, and without
    /// `all_languages` only the planner's language counts.
    fn own_texts(
        &self,
        version: &NodeId,
        node: Option<&NodeId>,
        field: Option<&FieldRef>,
        only_identical: bool,
        all_languages: bool,
    ) -> Vec<(FieldRef, LangTag, StyledText)> {
        let Some(stored) = self.scratch.version(version) else {
            return Vec::new();
        };
        let shared = self.scratch.texts();
        let shared_text = |own: &FieldRef, lang: &LangTag| {
            shared
                .iter()
                .find(|(field, _)| field == own)
                .and_then(|(_, text)| text.get_raw(lang))
        };
        let mut found = Vec::new();
        for (own, text) in &stored.overrides {
            let covered = match (field, node) {
                (Some(field), _) => own == field,
                (None, Some(node)) => is_within(&self.scratch, &own.node, node),
                (None, None) => true,
            };
            if !covered {
                continue;
            }
            for (lang, value) in text.iter() {
                if !all_languages && lang != &self.lang {
                    continue;
                }
                if only_identical && shared_text(own, lang) != Some(value) {
                    continue;
                }
                found.push((own.clone(), lang.clone(), value.clone()));
            }
        }
        found
    }

    /// Changes contact `id` to `value`, of `contact_type` when one is named: the popover's
    /// value of the same type, its text for a text contact, or a contact of another type in
    /// its place.
    fn set_contact(
        &mut self,
        id: &NodeId,
        value: &str,
        contact_type: Option<&str>,
        region: Option<&str>,
    ) -> Result<Edit> {
        let stored = self
            .scratch
            .contacts
            .iter()
            .find(|contact| contact.id() == id)
            .cloned()
            .ok_or_else(|| SessionError::NotApplicable(format!("{id} is not a contact")))?;
        let own_type = contact_type_name(&stored);
        let wanted = contact_type.map_or(own_type, str::trim);
        if wanted != own_type {
            let with = new_contact(wanted, value, region)?;
            return self.run_here(Intent::ReplaceContact {
                contact: id.clone(),
                with,
            });
        }
        let intent = match new_contact(wanted, value, region)? {
            NewContact::Location(text) => Intent::SetText {
                field: FieldRef::new(id.clone(), FieldKind::Location),
                value: text.into(),
                target: TextTarget::Shared,
            },
            NewContact::Email(address) => Intent::SetContact {
                contact: id.clone(),
                value: ContactValue::Email(address),
            },
            NewContact::Phone { number, region } => Intent::SetContact {
                contact: id.clone(),
                value: ContactValue::Phone { number, region },
            },
            NewContact::Link { kind, url } => Intent::SetContact {
                contact: id.clone(),
                value: ContactValue::Link { kind, url },
            },
        };
        self.run_here(intent)
    }

    /// How section `id` shows now, and the form `text` names: a list of skills in a row or as
    /// bullets, a free text or list also as a text. Refused for a section that shows one way
    /// only, and for `text` on a section of skills.
    fn section_form(&self, id: &NodeId, text: &str) -> Result<(Shown, Shown)> {
        let section = self
            .scratch
            .sections
            .iter()
            .find(|section| &section.id == id)
            .ok_or_else(|| SessionError::NotApplicable(format!("{id} is not a section")))?;
        let free = SectionForm::of(section).is_some();
        let current = match &section.body {
            SectionBody::SkillGroups(_) | SectionBody::Items(_) => {
                Shown::Items(section.settings.items)
            }
            SectionBody::Prose(_) if free => Shown::Text,
            _ => {
                return Err(SessionError::NotApplicable(
                    "only a section of skills, a list section or a text block changes how it \
                     shows"
                        .to_owned(),
                ));
            }
        };
        let wanted = text.trim();
        let form = if wanted == TEXT_FORM && free {
            Shown::Text
        } else if let Some((_, display)) = DISPLAYS.iter().find(|(name, _)| *name == wanted) {
            Shown::Items(*display)
        } else {
            return Err(SessionError::NotApplicable(format!(
                "{text:?} is not a display of this section; use {}",
                if free {
                    "row, bullets or text"
                } else {
                    "row or bullets"
                }
            )));
        };
        Ok((current, form))
    }

    /// Sets the dates typed for `entry` ("mar 2021", "2021-03", "present"): every end given is
    /// read against today, the range they make must keep the end after the start, and the
    /// ends that differ from the stored ones are set.
    fn set_dates(&mut self, entry: &NodeId, dates: &[(DateField, String)]) -> Result<Vec<Op>> {
        let current = entry_of(&self.scratch, entry)?.dates;
        let mut wanted = current;
        let mut picked = Vec::new();
        for (field, text) in dates {
            let date = read_date(*field, text, self.today)?;
            match (field, date) {
                (DateField::Start, Some(DateInput::Date(start))) => wanted.start = Some(start),
                (DateField::Start, _) => wanted.start = None,
                (DateField::End, None) => wanted.end = DateEnd::None,
                (DateField::End, Some(DateInput::Date(end))) => wanted.end = DateEnd::Date(end),
                (DateField::End, Some(DateInput::Present)) => wanted.end = DateEnd::Present,
            }
            picked.push((*field, date));
        }
        wanted.validate().map_err(|error| match error {
            DateError::EndBeforeStart => DateProblem::EndBeforeStart,
            DateError::InvalidMonth => DateProblem::NotADate,
        })?;
        if wanted == current {
            return Err(SessionError::NotApplicable(NOTHING_CHANGES.to_owned()));
        }
        let mut ops = Vec::new();
        for (field, date) in picked {
            let changed = match field {
                DateField::Start => wanted.start != current.start,
                DateField::End => wanted.end != current.end,
            };
            if changed {
                let edit = self.run_here(Intent::SetDate {
                    entry: entry.clone(),
                    field,
                    date,
                })?;
                ops.extend(edit.ops);
            }
        }
        Ok(ops)
    }

    /// The link of an entry, which must be one, in the language of the change.
    fn link_of(&self, entry: &NodeId) -> Result<Option<String>> {
        let entry = entry_of(&self.scratch, entry)?;
        Ok(entry.link_in(&self.lang).map(str::to_owned))
    }

    /// Which link of an entry a change sets: the shared one in the main language, unless it has
    /// its own, and the own link of any other language.
    fn link_scope(&self, entry: &NodeId) -> Result<LinkScope> {
        let has_own = entry_of(&self.scratch, entry)?
            .own_links
            .contains_key(&self.lang);
        Ok(if has_own || self.lang != self.scratch.languages.primary {
            LinkScope::OwnToLanguage
        } else {
            LinkScope::Shared
        })
    }

    /// The dates of `entry` as the page of the proposal's version prints them, in the
    /// language of the change: "Mar 2021 – Present".
    fn describe_dates(&self, entry: &NodeId) -> Option<String> {
        let dates = entry_of(&self.scratch, entry).ok()?.dates;
        let style = self.design_of(&self.version).date_style();
        Some(rg_layout::Language::from_tag(&self.lang).format_range(&dates, style))
    }
}

/// The Design tab's settings and the Customize panel's choices a `set_design` change names,
/// each read by its name or checked against its range.
fn read_design(design: &DesignFields) -> Result<(DesignPatch, ThemeCustomization)> {
    let patch = DesignPatch {
        theme: design
            .theme
            .as_deref()
            .map(read_theme)
            .transpose()?
            .map(ThemeRef::Builtin),
        accent: design.accent.as_deref().map(read_accent).transpose()?,
        page: design.paper.as_deref().map(read_paper).transpose()?,
        density: design.density.as_deref().map(read_density).transpose()?,
        font: design.font.as_deref().map(read_font).transpose()?,
        fit_to_one_page: design.fit_to_one_page,
        photo_visible: design.photo,
    };
    let in_range = |name: &str, value: Option<f32>, range: &RangeInclusive<f32>| {
        value
            .map(|value| read_in_range(name, value, range))
            .transpose()
    };
    let parts = match (&design.part, &design.part_color, design.part_gap) {
        (None, None, None) => EntryParts::default(),
        (None, _, _) => {
            return Err(SessionError::NotApplicable(
                "part_color and part_gap need the part they are for".to_owned(),
            ));
        }
        (Some(_), None, None) => {
            return Err(SessionError::NotApplicable(
                "a part needs part_color, part_gap or both".to_owned(),
            ));
        }
        (Some(part), color, gap) => EntryParts::only(
            read_part(part)?,
            PartStyle {
                color: color.as_deref().map(read_part_color).transpose()?,
                gap_above: in_range("part_gap", gap, &PART_GAP_RANGE)?,
            },
        ),
    };
    let customization = ThemeCustomization {
        heading: design.heading.as_deref().map(read_heading).transpose()?,
        bullet: design.bullet.as_deref().map(read_bullet).transpose()?,
        section_gap: in_range("section_gap", design.section_gap, &SECTION_GAP_RANGE)?,
        line_height: in_range("line_height", design.line_height, &LINE_HEIGHT_RANGE)?,
        header: design.header.as_deref().map(read_header).transpose()?,
        contacts: design.contacts.as_deref().map(read_contacts).transpose()?,
        separator: design
            .contact_separator
            .as_deref()
            .map(read_separator)
            .transpose()?,
        links: design.links.as_deref().map(read_links).transpose()?,
        entries: design.entries.as_deref().map(read_entries).transpose()?,
        parts,
        entry_gap: in_range("entry_gap", design.entry_gap, &ENTRY_GAP_RANGE)?,
        text_size: in_range("text_size", design.text_size, &TEXT_SIZE_RANGE)?,
        name_size: in_range("name_size", design.name_size, &NAME_SIZE_RANGE)?,
        heading_size: in_range("heading_size", design.heading_size, &HEADING_SIZE_RANGE)?,
        side_margin: in_range("side_margin", design.side_margin, &SIDE_MARGIN_RANGE)?,
        top_margin: in_range("top_margin", design.top_margin, &TOP_MARGIN_RANGE)?,
    };
    Ok((patch, customization))
}

fn language(tag: &str) -> Result<LangTag> {
    tag.trim().parse().map_err(|_| {
        SessionError::NotApplicable(format!("{tag:?} is not a language tag such as en or pt-BR"))
    })
}

/// The link of an entry `text` gives: an address, or none when it is empty.
fn entry_link(text: &str) -> Result<Option<String>> {
    let text = text.trim();
    if text.is_empty() {
        Ok(None)
    } else if is_web_address(text) {
        Ok(Some(text.to_owned()))
    } else {
        Err(SessionError::NotApplicable(format!(
            "{text:?} is not a web address"
        )))
    }
}

/// What a text contact and its field are called in changes: the editor calls it text.
const CONTACT_TEXT: &str = "text";

/// A text field by the name changes and `get_resume` give it.
fn field_name(field: FieldKind) -> &'static str {
    match field {
        FieldKind::Location => CONTACT_TEXT,
        other => other.as_str(),
    }
}

/// The displays of a section's items by the names `set_section_display` takes.
const DISPLAYS: [(&str, ItemsDisplay); 2] = [
    ("row", ItemsDisplay::InRow),
    ("bullets", ItemsDisplay::AsBullets),
];

/// The name `set_section_display` gives a free section shown as one text.
const TEXT_FORM: &str = "text";

/// How a section shows what it holds, as `set_section_display` names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shown {
    /// Items in a row or as bullets.
    Items(ItemsDisplay),
    /// One text.
    Text,
}

impl Shown {
    fn section_form(self) -> SectionForm {
        match self {
            Self::Text => SectionForm::Text,
            Self::Items(ItemsDisplay::AsBullets) => SectionForm::BulletedList,
            Self::Items(ItemsDisplay::InRow) => SectionForm::ListInRow,
        }
    }
}

/// The name `set_section_display` gives a form.
fn form_name(form: Shown) -> &'static str {
    match form {
        Shown::Text => TEXT_FORM,
        Shown::Items(display) => DISPLAYS
            .iter()
            .find(|(_, known)| *known == display)
            .map_or("", |(name, _)| name),
    }
}

/// The type of a stored contact by the name changes give it.
fn contact_type_name(contact: &Contact) -> &'static str {
    match contact {
        Contact::Location { .. } => CONTACT_TEXT,
        Contact::Email { .. } => "email",
        Contact::Phone { .. } => "phone",
        Contact::Link { .. } => "link",
    }
}

/// The contact `contact_type` names, once `value` is one of that type.
fn new_contact(contact_type: &str, value: &str, region: Option<&str>) -> Result<NewContact> {
    let value = value.trim();
    let refuse = |what: &str| {
        Err(SessionError::NotApplicable(format!(
            "{value:?} is not {what}"
        )))
    };
    match contact_type.trim() {
        "email" if is_email_address(value) => Ok(NewContact::Email(value.to_owned())),
        "email" => refuse("an email address"),
        "phone" => match parse_phone_input(value, region) {
            rg_model::PhoneInput {
                number: Some(number),
                region,
                ..
            } => Ok(NewContact::Phone { number, region }),
            _ => refuse("a valid phone number; give it with its country code"),
        },
        "link" if is_web_address(value) => Ok(NewContact::Link {
            kind: LinkKind::of_url(value),
            url: value.to_owned(),
        }),
        "link" => refuse("a web address"),
        CONTACT_TEXT if !value.is_empty() => Ok(NewContact::Location(value.to_owned())),
        CONTACT_TEXT => refuse("a text"),
        other => Err(SessionError::NotApplicable(format!(
            "{other:?} is not a contact type; use email, phone, link or text"
        ))),
    }
}

/// What `text` becomes when added to `parent`: see [`ChangeAction::AddItem`].
fn item_content(
    resume: &Resume,
    parent: NodeId,
    text: String,
    level: Option<String>,
) -> Result<NewContent> {
    for section in &resume.sections {
        if section.id == parent {
            return match &section.body {
                SectionBody::SkillGroups(_) => Ok(NewContent::SkillGroup {
                    section: parent,
                    label: text,
                }),
                SectionBody::Languages(_) => Ok(NewContent::LanguageItem {
                    section: parent,
                    language: text,
                    level: level.unwrap_or_default(),
                }),
                SectionBody::Items(_) => Ok(NewContent::Item {
                    section: parent,
                    text: text_from_marks(&text, FieldKind::Item),
                }),
                SectionBody::Prose(_) | SectionBody::Entries(_) => {
                    Err(SessionError::NotApplicable(
                        "that section takes no items: use set_field for its text or add_entry"
                            .to_owned(),
                    ))
                }
            };
        }
        match &section.body {
            SectionBody::SkillGroups(groups) if groups.iter().any(|g| g.id == parent) => {
                return Ok(NewContent::Skill {
                    group: parent,
                    name: text,
                });
            }
            SectionBody::Entries(entries) if entries.iter().any(|e| e.id == parent) => {
                return Ok(NewContent::Keyword {
                    entry: parent,
                    text,
                });
            }
            _ => {}
        }
    }
    Err(SessionError::NotApplicable(format!(
        "{parent} is not a skill group, a section of skills, languages or items, or an entry"
    )))
}

/// A short text that says what a node is: a bullet's text, an entry's title and organization.
pub(crate) fn describe_node(resume: &Resume, id: &NodeId, lang: &LangTag) -> Option<String> {
    let primary = &resume.languages.primary;
    let text = |t: &rg_model::Text| t.get_or_fallback(lang, primary).0.to_owned();
    if let Some(contact) = resume.contacts.iter().find(|c| c.id() == id) {
        return Some(match contact {
            Contact::Location { text: place, .. } => text(place),
            Contact::Email { address, .. } => address.clone(),
            Contact::Phone { number, .. } => format_phone_international(number),
            Contact::Link { url, .. } => url.clone(),
        });
    }
    for section in &resume.sections {
        if &section.id == id {
            return Some(
                section
                    .title
                    .as_ref()
                    .map(text)
                    .filter(|t| !t.is_empty())
                    .unwrap_or_else(|| {
                        rg_layout::Language::from_tag(lang)
                            .default_title(section.kind)
                            .to_owned()
                    }),
            );
        }
        match &section.body {
            SectionBody::Prose(_) => {}
            SectionBody::Entries(entries) => {
                for entry in entries {
                    if &entry.id == id {
                        let title = text(&entry.title);
                        let organization = text(&entry.organization);
                        return Some(match (title.is_empty(), organization.is_empty()) {
                            (_, true) => title,
                            (true, false) => organization,
                            (false, false) => format!("{title}, {organization}"),
                        });
                    }
                    if let Some(bullet) = entry.bullets.iter().find(|b| &b.id == id) {
                        return Some(text(&bullet.text));
                    }
                    if let Some(keyword) = entry.keywords.iter().find(|k| &k.id == id) {
                        return Some(text(&keyword.text));
                    }
                }
            }
            SectionBody::SkillGroups(groups) => {
                for group in groups {
                    if &group.id == id {
                        return Some(text(&group.label));
                    }
                    if let Some(skill) = group.skills.iter().find(|s| &s.id == id) {
                        return Some(text(&skill.name));
                    }
                }
            }
            SectionBody::Languages(items) => {
                if let Some(item) = items.iter().find(|i| &i.id == id) {
                    return Some(text(&item.language));
                }
            }
            SectionBody::Items(items) => {
                if let Some(item) = items.iter().find(|i| &i.id == id) {
                    return Some(text(&item.text));
                }
            }
        }
    }
    None
}
