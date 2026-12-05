//! Changes an agent proposes: the typed form agents send, and how each becomes ops.
//!
//! Every change is turned into ops with the editor's own rules (the same intents, so the same
//! validation) against a scratch copy of the document. A change that does not apply is rejected
//! with the reason and its index, and nothing of the proposal is kept.

use rg_model::{
    Accent, AccentName, FieldKind, FieldRef, LangTag, LinkKind, NodeId, Op, PartialDate, Resume,
    SectionBody, SectionKind, ThemeRef, is_email_address, is_web_address, parse_phone_input,
    resolve,
};
use rg_theme::{builtin, builtin_by_id};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::edit::{Context, DraftChange, Edit, prepare};
use crate::error::{Result, SessionError};
use crate::ids::SharedIds;
use crate::intent::{
    DateField, DesignPatch, Intent, NewContact, NewContent, TextTarget, VersionStart,
};

/// One change an agent proposes: what it does, a short title and the reason the person reads in
/// the review.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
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
    /// A short description.
    #[serde(default)]
    pub description: Option<String>,
    /// The start date: "mar 2021", "2021-03" or "2021".
    #[serde(default)]
    pub start: Option<String>,
    /// The end date, or "present" for something still going.
    #[serde(default)]
    pub end: Option<String>,
}

/// What a change does. Node ids and field names are the ones `get_resume` lists.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ChangeAction {
    /// Replaces the text of one field.
    SetField {
        /// The node that holds the field: a bullet, an entry, a section, `header`, a skill.
        node: String,
        /// The field of the node: `title`, `organization`, `place`, `description`, `bullet`,
        /// `headline`, `name`, `prose`, `skill`, `item` and so on.
        field: String,
        /// The new text.
        text: String,
        /// True to write the version's own text and leave the shared text (and the other
        /// versions) as they are; false changes the text of every version.
        #[serde(default)]
        own_to_version: bool,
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
        /// The bullets of the entry, in order.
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
        /// The text.
        text: String,
    },
    /// Deletes a node (an entry, a bullet, a section, a skill) from every version.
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
    /// Changes the theme of a version.
    SetTheme {
        /// The version.
        version: String,
        /// A built-in theme id such as `standard`, `classic` or `graphite`.
        theme: String,
        /// The accent: `default`, `violet`, `blue`, `teal`, `orange` or a color like `#7C3AED`.
        #[serde(default)]
        accent: Option<String>,
    },
    /// Adds a language to the resume: a translation of the same content. Until a text is
    /// written in it (with `set_field` and that change's `language`), the main language's text
    /// prints in its place.
    AddLanguage {
        /// The language tag, such as `ru` or `pt-BR`.
        language: String,
    },
    /// Makes one of the resume's languages the main one.
    SetPrimaryLanguage {
        /// The language tag.
        language: String,
    },
    /// Adds a contact to the header.
    AddContact {
        /// `email`, `phone`, `link` or `location`.
        contact_type: String,
        /// The address, the number (with its country code, or read in `region`), the URL or
        /// the place.
        value: String,
        /// For a phone number without a country code, the ISO region it is read in, such as
        /// `DE`.
        #[serde(default)]
        region: Option<String>,
    },
    /// Adds a section, shown in the proposal's version.
    AddSection {
        /// `summary`, `experience`, `education`, `skills`, `languages`, `projects`,
        /// `certifications`, `publications`, `volunteering`, `awards`, `text_block` or
        /// `item_list`.
        section_type: String,
        /// A title of its own; the default title of its type in the resume's language when
        /// absent.
        #[serde(default)]
        title: Option<String>,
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
        /// The text: the skill, the group's label, the language, the item or the keyword.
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
}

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
    /// A theme was changed.
    SetTheme,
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
            Self::SetTheme { .. } => ChangeKind::SetTheme,
            Self::AddLanguage { .. } => ChangeKind::AddLanguage,
            Self::SetPrimaryLanguage { .. } => ChangeKind::SetPrimaryLanguage,
            Self::AddContact { .. } => ChangeKind::AddContact,
            Self::AddSection { .. } => ChangeKind::AddSection,
            Self::SetDates { .. } => ChangeKind::SetDates,
            Self::AddItem { .. } => ChangeKind::AddItem,
            Self::RenameResume { .. } => ChangeKind::RenameResume,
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
            Self::SetTheme => "set_theme",
            Self::AddLanguage => "add_language",
            Self::SetPrimaryLanguage => "set_primary_language",
            Self::AddContact => "add_contact",
            Self::AddSection => "add_section",
            Self::SetDates => "set_dates",
            Self::AddItem => "add_item",
            Self::RenameResume => "rename_resume",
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
    /// The version the change is for: the proposal's, or the one a hide, show or theme change
    /// names.
    pub version: NodeId,
    /// The node the page shows the change at, when it has a block there.
    pub target: Option<NodeId>,
    /// The text before the change, where there is one.
    pub before: Option<String>,
    /// The text after the change, where there is one.
    pub after: Option<String>,
    /// The ops of the change, in order.
    pub ops: Vec<Op>,
}

/// Plans `changes` against `resume` for `version` in `lang`. All changes are applied to a scratch
/// copy in order, so a later change sees the earlier ones. The first change that does not apply
/// fails the whole list.
pub(crate) fn plan(
    resume: &Resume,
    version: &NodeId,
    lang: &LangTag,
    today: PartialDate,
    ids: SharedIds,
    changes: Vec<ProposedChange>,
) -> Result<Vec<PlannedChange>> {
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
    };
    changes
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
        .collect()
}

struct Planner {
    scratch: Resume,
    version: NodeId,
    lang: LangTag,
    today: PartialDate,
    ids: SharedIds,
}

fn node(text: &str) -> Result<NodeId> {
    Ok(NodeId::parse(text.trim())?)
}

impl Planner {
    /// Runs an intent as the editor would for `version` and keeps its ops on the scratch copy.
    fn run(&mut self, version: &NodeId, intent: Intent) -> Result<Edit> {
        let prepared = {
            let mut cx = Context {
                resume: &self.scratch,
                version,
                lang: &self.lang,
                today: self.today,
                ids: &mut self.ids,
            };
            prepare(&mut cx, intent)?
        };
        if let DraftChange::Set(draft) = prepared.draft {
            return Err(SessionError::NotApplicable(draft.reason));
        }
        let edit = prepared.edit.ok_or_else(|| {
            SessionError::NotApplicable("it would not change the resume".to_owned())
        })?;
        rg_model::apply_all(&mut self.scratch, edit.ops.clone())?;
        Ok(edit)
    }

    fn run_here(&mut self, intent: Intent) -> Result<Edit> {
        let version = self.version.clone();
        self.run(&version, intent)
    }

    fn text_of(&self, field: &FieldRef) -> Option<String> {
        resolve(&self.scratch, &self.version, &self.lang)
            .texts()
            .into_iter()
            .find(|text| &text.field == field)
            .map(|text| text.text.clone())
    }

    fn describe(&self, id: &NodeId) -> Option<String> {
        describe_node(&self.scratch, id, &self.lang)
    }

    /// Plans `change` in its own language when it names one, else in the proposal's.
    fn plan_one(&mut self, mut change: ProposedChange) -> Result<PlannedChange> {
        let Some(tag) = change.language.take() else {
            return self.plan_action(change);
        };
        let lang = language(&tag)?;
        if !self.scratch.languages.contains(&lang) {
            return Err(SessionError::NotApplicable(format!(
                "the resume has no language {lang}; add it first with add_language"
            )));
        }
        let proposal_lang = std::mem::replace(&mut self.lang, lang);
        let planned = self.plan_action(change);
        self.lang = proposal_lang;
        planned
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
            ops: Vec::new(),
        };
        match action {
            ChangeAction::SetField {
                node: id,
                field,
                text,
                own_to_version,
            } => {
                let id = node(&id)?;
                let field: FieldRef = format!("{id}.{}", field.trim()).parse()?;
                planned.before = self.text_of(&field);
                let target = if own_to_version {
                    TextTarget::OwnToVersion
                } else {
                    TextTarget::Shared
                };
                let edit = self.run_here(Intent::SetText {
                    field,
                    value: text.clone(),
                    target,
                })?;
                planned.target = Some(id);
                planned.after = Some(text);
                planned.ops = edit.ops;
            }
            ChangeAction::AddEntry {
                section,
                position,
                fields,
                bullets,
            } => {
                let section = node(&section)?;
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
                            value: text.clone(),
                            target: TextTarget::Shared,
                        })?;
                        planned.ops.extend(edit.ops);
                    }
                }
                for (field, text) in [
                    (DateField::Start, &fields.start),
                    (DateField::End, &fields.end),
                ] {
                    if let Some(text) = text.as_ref().filter(|t| !t.trim().is_empty()) {
                        let edit = self.run_here(Intent::SetDate {
                            entry: entry.clone(),
                            field,
                            text: text.clone(),
                        })?;
                        planned.ops.extend(edit.ops);
                    }
                }
                let bullets: Vec<String> = bullets
                    .into_iter()
                    .filter(|b| !b.trim().is_empty())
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
                planned.target = Some(entry);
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
                let entry = node(&entry)?;
                let edit = self.run_here(Intent::Insert {
                    content: NewContent::Bullets {
                        entry,
                        texts: vec![text.clone()],
                    },
                    index: position,
                })?;
                planned.target = edit.created.first().cloned();
                planned.after = Some(text);
                planned.ops = edit.ops;
            }
            ChangeAction::Remove { node: id } => {
                let id = node(&id)?;
                planned.before = self.describe(&id);
                let edit = self.run_here(Intent::Remove { node: id.clone() })?;
                planned.target = Some(id);
                planned.ops = edit.ops;
            }
            ChangeAction::Move { node: id, before } => {
                let id = node(&id)?;
                let before = before.as_deref().map(node).transpose()?;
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
                let id = node(&id)?;
                let version = node_version(&self.scratch, &version)?;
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
            ChangeAction::CreateVersion {
                name,
                from,
                job_post,
            } => {
                let start = match from.trim() {
                    "" | "everything" => VersionStart::Everything,
                    "blank" => VersionStart::Blank,
                    other => VersionStart::Like(node_version(&self.scratch, other)?),
                };
                let edit = self.run_here(Intent::CreateVersion {
                    name: name.clone(),
                    start,
                    job_text: job_post.filter(|post| !post.trim().is_empty()),
                })?;
                planned.after = Some(name);
                planned.ops = edit.ops;
            }
            ChangeAction::SetTheme {
                version,
                theme,
                accent,
            } => {
                let version = node_version(&self.scratch, &version)?;
                let theme = theme.trim().to_lowercase();
                if builtin_by_id(&theme).is_none() {
                    let known: Vec<&str> = builtin().iter().map(|t| t.id.as_str()).collect();
                    return Err(SessionError::NotApplicable(format!(
                        "there is no theme {theme:?}; the themes are {}",
                        known.join(", ")
                    )));
                }
                let accent = accent.as_deref().map(parse_accent).transpose()?;
                let before = self
                    .scratch
                    .version(&version)
                    .and_then(|v| match &v.design.theme {
                        ThemeRef::Builtin(id) => Some(id.clone()),
                        ThemeRef::Custom(_) => None,
                    });
                let edit = self.run(
                    &version,
                    Intent::SetDesign(DesignPatch {
                        theme: Some(ThemeRef::Builtin(theme.clone())),
                        accent,
                        ..DesignPatch::default()
                    }),
                )?;
                planned.version = version;
                planned.before = before;
                planned.after = Some(theme);
                planned.ops = edit.ops;
            }
            ChangeAction::AddLanguage { language: tag } => {
                let lang = language(&tag)?;
                planned.after = Some(lang.to_string());
                planned.ops = self.run_here(Intent::AddLanguage { lang })?.ops;
            }
            ChangeAction::SetPrimaryLanguage { language: tag } => {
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
                planned.after = Some(value);
                planned.ops = edit.ops;
            }
            ChangeAction::AddSection {
                section_type,
                title: own_title,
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
                    content: NewContent::Section { kind },
                    index: position,
                })?;
                let section = edit.created.first().cloned().ok_or_else(|| {
                    SessionError::NotApplicable("the section was not created".to_owned())
                })?;
                planned.ops = edit.ops;
                if let Some(text) = own_title.filter(|t| !t.trim().is_empty()) {
                    let edit = self.run_here(Intent::SetText {
                        field: FieldRef::new(section.clone(), FieldKind::SectionTitle),
                        value: text.clone(),
                        target: TextTarget::Shared,
                    })?;
                    planned.ops.extend(edit.ops);
                    planned.after = Some(text);
                } else {
                    planned.after = Some(section_type);
                }
                planned.target = Some(section);
            }
            ChangeAction::SetDates { entry, start, end } => {
                let entry = node(&entry)?;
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
                let parent = node(&parent)?;
                let content = item_content(&self.scratch, parent, text.clone(), level)?;
                let edit = self.run_here(Intent::Insert {
                    content,
                    index: None,
                })?;
                planned.target = edit.created.first().cloned();
                planned.after = Some(text);
                planned.ops = edit.ops;
            }
            ChangeAction::RenameResume { name } => {
                planned.before = Some(self.scratch.name.clone());
                planned.after = Some(name.clone());
                planned.ops = self.run_here(Intent::RenameResume { name })?.ops;
            }
        }
        Ok(planned)
    }

    /// Sets the dates in order; when the first one alone would make the range invalid (a new
    /// start after the old end), the other goes first.
    fn set_dates(&mut self, entry: &NodeId, dates: &[(DateField, String)]) -> Result<Vec<Op>> {
        let run = |planner: &mut Self, order: &mut dyn Iterator<Item = &(DateField, String)>| {
            let mut ops = Vec::new();
            for (field, text) in order {
                let edit = planner.run_here(Intent::SetDate {
                    entry: entry.clone(),
                    field: *field,
                    text: text.clone(),
                })?;
                ops.extend(edit.ops);
            }
            Ok::<_, SessionError>(ops)
        };
        let before = self.scratch.clone();
        match run(self, &mut dates.iter()) {
            Ok(ops) => Ok(ops),
            Err(first_error) if dates.len() > 1 => {
                self.scratch = before;
                run(self, &mut dates.iter().rev()).map_err(|_| first_error)
            }
            Err(error) => Err(error),
        }
    }

    fn describe_dates(&self, entry: &NodeId) -> Option<String> {
        self.scratch
            .sections
            .iter()
            .find_map(|section| match &section.body {
                SectionBody::Entries(entries) => entries
                    .iter()
                    .find(|e| &e.id == entry)
                    .map(|e| format!("{:?}", e.dates)),
                _ => None,
            })
    }
}

fn language(tag: &str) -> Result<LangTag> {
    tag.trim().parse().map_err(|_| {
        SessionError::NotApplicable(format!("{tag:?} is not a language tag such as en or pt-BR"))
    })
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
        "location" if !value.is_empty() => Ok(NewContact::Location(value.to_owned())),
        "location" => refuse("a place"),
        other => Err(SessionError::NotApplicable(format!(
            "{other:?} is not a contact type; use email, phone, link or location"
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
                    text,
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

fn node_version(resume: &Resume, text: &str) -> Result<NodeId> {
    let id = node(text)?;
    resume
        .version(&id)
        .map(|v| v.id.clone())
        .ok_or(SessionError::UnknownVersion(id))
}

fn parse_accent(text: &str) -> Result<Accent> {
    Ok(match text.trim().to_lowercase().as_str() {
        "default" | "theme" => Accent::ThemeDefault,
        "violet" => Accent::Named(AccentName::Violet),
        "blue" => Accent::Named(AccentName::Blue),
        "teal" => Accent::Named(AccentName::Teal),
        "orange" => Accent::Named(AccentName::Orange),
        hex if Accent::Custom(hex.to_owned()).is_valid() && hex.starts_with('#') => {
            Accent::Custom(hex.to_owned())
        }
        other => {
            return Err(SessionError::NotApplicable(format!(
                "{other:?} is not an accent; use default, violet, blue, teal, orange or #RRGGBB"
            )));
        }
    })
}

/// A short text that says what a node is: a bullet's text, an entry's title and organization.
pub(crate) fn describe_node(resume: &Resume, id: &NodeId, lang: &LangTag) -> Option<String> {
    let primary = &resume.languages.primary;
    let text = |t: &rg_model::Text| t.get_or_fallback(lang, primary).0.to_owned();
    for section in &resume.sections {
        if &section.id == id {
            return Some(
                section
                    .title
                    .as_ref()
                    .map(text)
                    .filter(|t| !t.is_empty())
                    .unwrap_or_else(|| format!("{:?} section", section.kind)),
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
