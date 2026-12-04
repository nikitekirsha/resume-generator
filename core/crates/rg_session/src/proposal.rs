//! Changes an agent proposes: the typed form agents send, and how each becomes ops.
//!
//! Every change is turned into ops with the editor's own rules (the same intents, so the same
//! validation) against a scratch copy of the document. A change that does not apply is rejected
//! with the reason and its index, and nothing of the proposal is kept.

use rg_model::{
    Accent, AccentName, FieldRef, LangTag, NodeId, Op, PartialDate, Resume, ThemeRef, resolve,
};
use rg_theme::{builtin, builtin_by_id};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::edit::{Context, DraftChange, Edit, prepare};
use crate::error::{Result, SessionError};
use crate::ids::SharedIds;
use crate::intent::{DateField, DesignPatch, Intent, NewContent, TextTarget, VersionStart};

/// One change an agent proposes: what it does, a short title and the reason the person reads in
/// the review.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ProposedChange {
    /// A short title of the change, shown in the review: "Lead with the result".
    pub title: String,
    /// Why the change is worth making, one sentence, shown in the review: "Added the -85%
    /// figure from your Northwind notes."
    pub reason: String,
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

    #[allow(clippy::too_many_lines)] // one arm per kind of change, clearer unsplit
    fn plan_one(&mut self, change: ProposedChange) -> Result<PlannedChange> {
        let ProposedChange {
            title,
            reason,
            action,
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
        }
        Ok(planned)
    }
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
    use rg_model::SectionBody;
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
