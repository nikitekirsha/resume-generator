//! What the editor asks a session to do. An intent names a user action; the session turns it
//! into ops, applies them as one undo group and reports a [`Change`](crate::Change).

use rg_model::{
    Accent, DateInput, Density, FieldRef, FontChoice, ItemsDisplay, LangTag, LinkKind, NodeId, Op,
    PageSize, ParentRef, SectionKind, StyledText, ThemeRef,
};
use rg_theme::{SectionOverrides, ThemeCustomization};

use crate::section_form::SectionForm;

/// Whose text a [`Intent::SetText`] edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextTarget {
    /// The text shared by every version.
    Shared,
    /// The own text of the open version; other versions keep the shared text.
    OwnToVersion,
}

/// Which link of an entry a [`Intent::SetEntryLink`] edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkScope {
    /// The link every language shares, which the open language shows from then on.
    Shared,
    /// The own link of the open language; without one it shows the shared link.
    OwnToLanguage,
}

/// Where a new bullet goes relative to an existing one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BulletPlacement {
    /// Directly above the anchor.
    Before,
    /// Directly below the anchor.
    After,
}

/// Which end of an entry's dates is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DateField {
    /// The start.
    Start,
    /// The end, which can be the present.
    End,
}

/// A value typed into a contact.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContactValue {
    /// An email address.
    Email(String),
    /// A phone number in E.164 form and its region.
    Phone {
        /// The number.
        number: String,
        /// Region for formatting.
        region: Option<String>,
    },
    /// A link.
    Link {
        /// What it is.
        kind: LinkKind,
        /// The URL as typed.
        url: String,
    },
}

/// A contact to add.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NewContact {
    /// A place, written in the open language.
    Location(String),
    /// An email address.
    Email(String),
    /// A phone number.
    Phone {
        /// The number.
        number: String,
        /// Region for formatting.
        region: Option<String>,
    },
    /// A link.
    Link {
        /// What it is.
        kind: LinkKind,
        /// The URL.
        url: String,
    },
}

/// Content to add. Texts are written in the open language. New content is visible in the open
/// version only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NewContent {
    /// A section of this kind, without a custom title.
    Section {
        /// The kind.
        kind: SectionKind,
        /// Whether it holds one blank entry, skill group, language or item to type in, as a
        /// person adds it (a list then shows as bullets); an agent adds the section bare and
        /// fills it.
        with_blank: bool,
    },
    /// An empty entry (job, school, project) in a section of entries.
    Entry {
        /// The section.
        section: NodeId,
    },
    /// One bullet per text; several texts come from pasting several lines.
    Bullets {
        /// The entry.
        entry: NodeId,
        /// The texts, in order.
        texts: Vec<StyledText>,
    },
    /// A keyword of an entry.
    Keyword {
        /// The entry.
        entry: NodeId,
        /// The text.
        text: String,
    },
    /// A labelled group in a skills section.
    SkillGroup {
        /// The section.
        section: NodeId,
        /// The label.
        label: String,
    },
    /// A skill in a group.
    Skill {
        /// The group.
        group: NodeId,
        /// The name.
        name: String,
    },
    /// A spoken language in a languages section.
    LanguageItem {
        /// The section.
        section: NodeId,
        /// The language's name.
        language: String,
        /// The level.
        level: String,
    },
    /// An item of a list section.
    Item {
        /// The section.
        section: NodeId,
        /// The text.
        text: StyledText,
    },
    /// A contact.
    Contact(NewContact),
}

/// What a new version starts from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionStart {
    /// Everything ticked.
    Everything,
    /// The same entries, own texts and design as another version.
    Like(NodeId),
    /// Nothing ticked.
    Blank,
}

/// Design settings to change; `None` keeps the current value.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DesignPatch {
    /// Theme.
    pub theme: Option<ThemeRef>,
    /// Accent color.
    pub accent: Option<Accent>,
    /// Paper size.
    pub page: Option<PageSize>,
    /// Spacing density.
    pub density: Option<Density>,
    /// Font.
    pub font: Option<FontChoice>,
    /// Fit to one page.
    pub fit_to_one_page: Option<bool>,
    /// Whether the version shows the resume's photo.
    pub photo_visible: Option<bool>,
}

/// An action of the editor, the outline or the inspector.
#[derive(Debug, Clone, PartialEq)]
pub enum Intent {
    /// Sets a text in the open language. Typing in one field is one undo step, and each change
    /// of its bold words and links is one. An empty value
    /// removes the text (for an own text: the version goes back to the shared one).
    SetText {
        /// The field.
        field: FieldRef,
        /// The new text.
        value: StyledText,
        /// Shared or the version's own.
        target: TextTarget,
    },
    /// Adds a bullet next to `anchor` in the same entry, with `text` (empty for a blank one).
    /// Return at the end of a bullet adds one after it; Return at the start of a bullet with
    /// text adds a blank one before it.
    InsertBullet {
        /// The bullet the new one goes next to.
        anchor: NodeId,
        /// Above or below the anchor.
        placement: BulletPlacement,
        /// The new bullet's text.
        text: StyledText,
    },
    /// Return inside a bullet: the bullet keeps `before` and a new bullet below it gets `after`.
    SplitBullet {
        /// The bullet.
        bullet: NodeId,
        /// The text that stays in the bullet.
        before: StyledText,
        /// The text that moves to the new bullet.
        after: StyledText,
        /// Shared or the version's own text for the bullet that stays.
        target: TextTarget,
    },
    /// Pastes text that may have several lines into a bullet: `pasted` goes between `before`
    /// and `after`, and each line after the first becomes a bullet of its own, in the same
    /// undo step. List markers and empty lines are dropped. The bullets created are reported
    /// in order; the last one ends with `after`.
    PasteIntoBullet {
        /// The bullet.
        bullet: NodeId,
        /// The text before the caret.
        before: StyledText,
        /// The text pasted.
        pasted: String,
        /// The text after the caret.
        after: StyledText,
        /// Shared or the version's own text for the bullet that stays.
        target: TextTarget,
    },
    /// Sets the start or the end of an entry's dates; `None` removes it, and only the end can
    /// be the present. A date that would put the end before the start takes the other end
    /// along, so every date picked is stored.
    SetDate {
        /// The entry.
        entry: NodeId,
        /// Start or end.
        field: DateField,
        /// The date picked.
        date: Option<DateInput>,
    },
    /// Sets the link of an entry.
    SetEntryLink {
        /// The entry.
        entry: NodeId,
        /// The link, or none.
        link: Option<String>,
        /// The shared link or the open language's own.
        scope: LinkScope,
    },
    /// Sets the value of an email, phone or link contact. Typing coalesces.
    SetContact {
        /// The contact.
        contact: NodeId,
        /// The value.
        value: ContactValue,
    },
    /// Turns a contact into another kind (email, phone, link) at the same place, as one undo
    /// step: "Email / Phone / Link" in the contact popover.
    ReplaceContact {
        /// The contact.
        contact: NodeId,
        /// What it becomes.
        with: NewContact,
    },
    /// Shows a free section as a text, a bulleted list or a list in a row; lines become items
    /// and items lines.
    SetSectionForm {
        /// The text or list section.
        section: NodeId,
        /// The form.
        form: SectionForm,
    },
    /// "Show the items": in a row or as bullets.
    SetItemsDisplay {
        /// The section.
        section: NodeId,
        /// How.
        display: ItemsDisplay,
    },
    /// Renames the resume in the library.
    RenameResume {
        /// The new title.
        name: String,
    },
    /// Adds content in the open version. `index` is the position in the list; `None` is the end.
    Insert {
        /// What.
        content: NewContent,
        /// Where.
        index: Option<usize>,
    },
    /// Deletes a node from every version.
    Remove {
        /// The node.
        node: NodeId,
    },
    /// Copies an entry with its bullets and keywords and puts the copy right below it, in the
    /// open version only. The change names the copy in `created`.
    Duplicate {
        /// The entry.
        node: NodeId,
    },
    /// Moves a node one place up.
    MoveUp {
        /// The node.
        node: NodeId,
    },
    /// Moves a node one place down.
    MoveDown {
        /// The node.
        node: NodeId,
    },
    /// Moves a node to a position, in its own list or in another list of the same kind.
    MoveTo {
        /// The node.
        node: NodeId,
        /// The target list; `None` keeps the node's list.
        parent: Option<ParentRef>,
        /// The position in the list after the node has been taken out.
        index: usize,
    },
    /// Moves a node in front of another node of the same list, or to the end of the list when
    /// `before` is `None`: dropping a block on the page. Nodes the open version hides count,
    /// so the block lands where the pointer was.
    MoveBefore {
        /// The node.
        node: NodeId,
        /// The node it goes in front of.
        before: Option<NodeId>,
    },
    /// Hides or shows a node in the open version. Showing a node also shows what it sits in.
    SetIncluded {
        /// The node.
        node: NodeId,
        /// Whether the open version shows it.
        included: bool,
    },
    /// Leaves a node out of a language, in every version, or shows it there again: a phone
    /// number for one country, a profile nobody reads in another. Showing a node also shows
    /// what it sits in.
    SetShownInLanguage {
        /// The node.
        node: NodeId,
        /// The language.
        lang: LangTag,
        /// Whether the language shows it.
        shown: bool,
    },
    /// Brings a node the page does not show back onto it: shown in the open version and in
    /// the open language, with what it sits in, as one step.
    Reveal {
        /// The node.
        node: NodeId,
    },
    /// Changes the design of the open version.
    SetDesign(DesignPatch),
    /// Adds a version and opens it.
    CreateVersion {
        /// Its name.
        name: String,
        /// What it starts from.
        start: VersionStart,
        /// The job post, optional.
        job_text: Option<String>,
    },
    /// Copies a version (entries, own texts, design, not the job) and opens the copy.
    DuplicateVersion {
        /// The version to copy.
        version: NodeId,
    },
    /// Deletes a version. The last one cannot be deleted.
    RemoveVersion {
        /// The version.
        version: NodeId,
    },
    /// Moves a version in front of `before`, another version, or to the end of the list.
    MoveVersion {
        /// The version.
        version: NodeId,
        /// The version it goes in front of; `None` puts it last.
        before: Option<NodeId>,
    },
    /// Renames a version.
    RenameVersion {
        /// The version.
        version: NodeId,
        /// The new name.
        name: String,
    },
    /// Adds a language (a separate translation of the same resume).
    AddLanguage {
        /// The language.
        lang: LangTag,
    },
    /// Removes a language and everything written in it.
    RemoveLanguage {
        /// The language.
        lang: LangTag,
    },
    /// Makes another language the main one.
    SetPrimaryLanguage {
        /// The language.
        lang: LangTag,
    },
    /// Sets the job post of the open version; an empty text removes it. Typing coalesces.
    SetJobText {
        /// The post.
        text: String,
    },
    /// Marks a keyword of the job post as not relevant, or counts it again.
    IgnoreKeyword {
        /// The keyword.
        keyword: String,
        /// Whether it is ignored.
        ignored: bool,
    },
    /// "Fit to the job": unticks the bullets without the job's keywords.
    FitToJob,
    /// "Include" on a keyword the job asks for that only hidden content has: shows the first
    /// hidden entry, bullet or skill group that carries it, with what it sits in.
    ShowKeyword {
        /// The keyword as the match lists it.
        keyword: String,
    },
    /// The Customize panel: applies the choices to the version's theme, which becomes a custom
    /// theme stored in the version. Dragging a slider coalesces into one step.
    CustomizeTheme(ThemeCustomization),
    /// The look of one kind of section, from its settings on the page: the choices are laid
    /// over what sections of that kind already do differently from the version's theme, which
    /// becomes a custom theme stored in the version.
    CustomizeSection {
        /// The kind of section.
        kind: SectionKind,
        /// What it does differently; `None` fields stay as they are.
        look: SectionOverrides,
    },
    /// Sections of one kind follow the version's theme in everything again.
    ResetSectionLook {
        /// The kind of section.
        kind: SectionKind,
    },
    /// Applies the ops of an accepted agent proposal as one undo step. The history keeps a
    /// snapshot of the state before it, "Claude Code: 5 of 6 changes".
    ApplyProposal {
        /// The accepted ops.
        ops: Vec<Op>,
        /// How many changes were accepted.
        accepted: usize,
        /// How many the agent proposed.
        proposed: usize,
        /// The agent's name.
        source: String,
    },
}
