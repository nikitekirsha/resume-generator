//! Turning intents into ops: the rules of the editor, with no state of their own.

use std::borrow::Cow;
use std::collections::BTreeMap;

use rg_check::{fit_to_job, match_job};
use rg_i18n::{tr, trf, trn};
use rg_model::{BodyKind, CoalesceKey, ItemsDisplay, NodeKind};
use rg_model::{
    Bullet, Contact, DateEnd, DateInput, DateRange, Entry, FieldRef, IdSource, Item, Keyword,
    LangTag, LanguageItem, NodeData, NodeId, NodeValue, Op, ParentRef, Resume, Section,
    SectionBody, SectionKind, SectionSettings, Skill, SkillGroup, StyledText, Text, TextScope,
    VersionPatch, ops::insert_in_version,
};
use rg_store::SnapshotReason;

use crate::bullets;
use crate::dates::DateProblem;
use crate::error::{Result, SessionError};
use crate::intent::{
    ContactValue, DateField, DesignPatch, Intent, LinkScope, NewContact, NewContent, TextTarget,
};
use crate::job_actions;
use crate::tree::{Place, includable_ancestors, includable_kind, list_len, noun, place_of};
use crate::versions;

/// A snapshot of the state before the edit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SnapshotBefore {
    pub reason: SnapshotReason,
    pub detail: String,
}

/// One undo group, ready to apply.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Edit {
    pub label: String,
    pub ops: Vec<Op>,
    pub coalesce: Option<CoalesceKey>,
    pub created: Vec<NodeId>,
    pub affected: usize,
    pub open_version: Option<NodeId>,
    pub snapshot_before: Option<SnapshotBefore>,
}

impl Edit {
    pub(crate) fn new(label: impl Into<String>, ops: Vec<Op>) -> Self {
        Self {
            label: label.into(),
            affected: ops.len(),
            ops,
            coalesce: None,
            created: Vec::new(),
            open_version: None,
            snapshot_before: None,
        }
    }

    pub(crate) fn coalescing(mut self, key: CoalesceKey) -> Self {
        self.coalesce = Some(key);
        self
    }

    pub(crate) fn creating(mut self, ids: Vec<NodeId>) -> Self {
        self.created = ids;
        self
    }
}

/// The result of preparing an intent.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Prepared {
    /// The group to apply; `None` when the intent changes nothing.
    pub edit: Option<Edit>,
}

impl Prepared {
    pub(crate) fn unchanged() -> Self {
        Self::default()
    }

    pub(crate) fn of(edit: Edit) -> Self {
        Self { edit: Some(edit) }
    }
}

/// What preparing needs to know.
pub(crate) struct Context<'a> {
    pub resume: &'a Resume,
    pub version: &'a NodeId,
    pub lang: &'a LangTag,
    pub ids: &'a mut dyn IdSource,
}

/// Turns `intent` into an undo group against the current document.
#[allow(clippy::too_many_lines)] // one match over the intents, clearer unsplit
pub(crate) fn prepare(cx: &mut Context<'_>, intent: Intent) -> Result<Prepared> {
    match intent {
        Intent::SetText {
            field,
            value,
            target,
        } => Ok(set_text(cx, field, value, target)),
        Intent::InsertBullet {
            anchor,
            placement,
            text,
        } => bullets::insert_next_to(cx, &anchor, placement, text),
        Intent::SplitBullet {
            bullet,
            before,
            after,
            target,
        } => bullets::split(cx, &bullet, before, after, target),
        Intent::PasteIntoBullet {
            bullet,
            before,
            pasted,
            after,
            target,
        } => bullets::paste(cx, &bullet, before, &pasted, &after, target),
        Intent::SetDate { entry, field, date } => set_date(cx, &entry, field, date),
        Intent::SetEntryLink { entry, link, scope } => set_entry_link(cx, &entry, link, scope),
        Intent::SetContact { contact, value } => set_contact(cx, &contact, value),
        Intent::ReplaceContact { contact, with } => replace_contact(cx, &contact, with),
        Intent::SetSectionForm { section, form } => {
            crate::section_form::set_form(cx, &section, form)
        }
        Intent::SetItemsDisplay { section, display } => {
            let current = cx
                .resume
                .sections
                .iter()
                .find(|s| s.id == section)
                .ok_or_else(|| SessionError::UnknownNode(section.clone()))?
                .settings
                .items;
            Ok(if current == display {
                Prepared::unchanged()
            } else {
                Prepared::of(Edit::new(
                    tr("Change item display"),
                    vec![Op::SetValue {
                        node: section,
                        value: NodeValue::ItemsDisplay(display),
                    }],
                ))
            })
        }
        Intent::RenameResume { name } => rename_resume(cx, &name),
        Intent::Insert { content, index } => insert(cx, content, index),
        Intent::Remove { node } => {
            let place =
                place_of(cx.resume, &node).ok_or(SessionError::UnknownNode(node.clone()))?;
            Ok(Prepared::of(Edit::new(
                trf("Delete {thing}", &[("thing", &noun(place.kind))]),
                vec![Op::Remove { node }],
            )))
        }
        Intent::Duplicate { node } => duplicate(cx, &node),
        Intent::MoveUp { node } => step(cx, node, false),
        Intent::MoveDown { node } => step(cx, node, true),
        Intent::MoveTo {
            node,
            parent,
            index,
        } => move_to(cx, node, parent, index),
        Intent::MoveBefore { node, before } => move_before(cx, node, before.as_ref()),
        Intent::SetIncluded { node, included } => set_included(cx, &node, included),
        Intent::SetShownInLanguage { node, lang, shown } => {
            set_shown_in_language(cx, &node, &lang, shown)
        }
        Intent::Reveal { node } => reveal(cx, &node),
        Intent::SetDesign(patch) => set_design(cx, &patch),
        Intent::FitToJob => fit(cx),
        Intent::ShowKeyword { keyword } => job_actions::show_keyword(cx, &keyword),
        Intent::CustomizeTheme(customization) => job_actions::customize_theme(cx, &customization),
        Intent::CustomizeSection { kind, look } => {
            job_actions::change_theme(cx, |theme| theme.with_section(kind.name(), look))
        }
        Intent::ResetSectionLook { kind } => {
            job_actions::change_theme(cx, |theme| theme.without_section(kind.name()))
        }
        Intent::ApplyProposal {
            ops,
            accepted,
            proposed,
            source,
        } => Ok(apply_proposal(ops, accepted, proposed, &source)),
        Intent::CreateVersion {
            name,
            start,
            job_text,
        } => versions::create(cx, &name, &start, job_text.as_deref()),
        Intent::DuplicateVersion { version } => versions::duplicate(cx, &version),
        Intent::RemoveVersion { version } => versions::remove(cx, version),
        Intent::MoveVersion { version, before } => {
            versions::move_before(cx, version, before.as_ref())
        }
        Intent::RenameVersion { version, name } => versions::rename(cx, version, &name),
        Intent::AddLanguage { lang } => Ok(Prepared::of(Edit::new(
            tr("Add language"),
            vec![Op::AddLanguage { lang, index: None }],
        ))),
        Intent::RemoveLanguage { lang } => Ok(Prepared::of(Edit::new(
            tr("Remove language"),
            vec![Op::RemoveLanguage { lang }],
        ))),
        Intent::SetPrimaryLanguage { lang } => Ok(if cx.resume.languages.primary == lang {
            Prepared::unchanged()
        } else {
            Prepared::of(Edit::new(
                tr("Change main language"),
                vec![Op::SetPrimaryLanguage { lang }],
            ))
        }),
        Intent::SetJobText { text } => versions::set_job_text(cx, &text),
        Intent::IgnoreKeyword { keyword, ignored } => {
            versions::ignore_keyword(cx, &keyword, ignored)
        }
    }
}

fn text_of(lang: &LangTag, value: impl Into<StyledText>) -> Text {
    let value = value.into();
    if value.is_empty() {
        Text::new()
    } else {
        Text::of(lang, value)
    }
}

/// The text of `field` in `lang` as stored, if any.
fn stored_text(
    resume: &Resume,
    field: &FieldRef,
    lang: &LangTag,
    scope: &TextScope,
) -> Option<StyledText> {
    match scope {
        TextScope::Shared => resume
            .texts()
            .into_iter()
            .find(|(f, _)| f == field)
            .and_then(|(_, text)| text.get_raw(lang).cloned()),
        TextScope::Version(id) => resume
            .version(id)?
            .overrides
            .get(field)?
            .get_raw(lang)
            .cloned(),
    }
}

pub(crate) fn set_text(
    cx: &Context<'_>,
    field: FieldRef,
    value: StyledText,
    target: TextTarget,
) -> Prepared {
    let scope = match target {
        TextTarget::Shared => TextScope::Shared,
        TextTarget::OwnToVersion => TextScope::Version(cx.version.clone()),
    };
    let value = (!value.is_empty()).then_some(value);
    let stored = stored_text(cx.resume, &field, cx.lang, &scope);
    if stored == value {
        return Prepared::unchanged();
    }
    // The same words styled anew are a step of their own, not a part of the typing before it.
    let restyled = match (&stored, &value) {
        (Some(stored), Some(value)) if stored.as_str() == value.as_str() => {
            Some(if stored.links().eq(value.links()) {
                tr("Bold")
            } else {
                tr("Link")
            })
        }
        _ => None,
    };
    let key = CoalesceKey::for_text(&field, cx.lang, &scope);
    let op = Op::SetText {
        field,
        lang: cx.lang.clone(),
        scope,
        value,
    };
    Prepared::of(match restyled {
        Some(label) => Edit::new(label, vec![op]),
        None => Edit::new(tr("Typing"), vec![op]).coalescing(key),
    })
}

/// The entry `id` of `resume`.
pub(crate) fn entry_of<'a>(resume: &'a Resume, id: &NodeId) -> Result<&'a Entry> {
    resume
        .sections
        .iter()
        .filter_map(|s| match &s.body {
            SectionBody::Entries(entries) => Some(entries),
            _ => None,
        })
        .flatten()
        .find(|e| &e.id == id)
        .ok_or_else(|| SessionError::NotApplicable(format!("{id} is not an entry")))
}

fn set_date(
    cx: &Context<'_>,
    entry: &NodeId,
    field: DateField,
    date: Option<DateInput>,
) -> Result<Prepared> {
    let current = entry_of(cx.resume, entry)?.dates;
    let range = with_date(current, field, date)?;
    if range == current {
        return Ok(Prepared::unchanged());
    }
    Ok(Prepared::of(Edit::new(
        tr("Change dates"),
        vec![Op::SetValue {
            node: entry.clone(),
            value: NodeValue::Dates(range),
        }],
    )))
}

/// `range` with `field` set to `date`; the other end follows a date that would put the end
/// before the start. Only the end can be the present.
fn with_date(range: DateRange, field: DateField, date: Option<DateInput>) -> Result<DateRange> {
    let mut range = range;
    match (field, date) {
        (DateField::Start, None) => range.start = None,
        (DateField::Start, Some(DateInput::Date(start))) => {
            if let DateEnd::Date(end) = range.end
                && !start.is_not_after(&end)
            {
                range.end = DateEnd::Date(start);
            }
            range.start = Some(start);
        }
        (DateField::Start, Some(DateInput::Present)) => {
            return Err(SessionError::Dates(DateProblem::StartsNow));
        }
        (DateField::End, None) => range.end = DateEnd::None,
        (DateField::End, Some(DateInput::Date(end))) => {
            if range.start.is_some_and(|start| !start.is_not_after(&end)) {
                range.start = Some(end);
            }
            range.end = DateEnd::Date(end);
        }
        (DateField::End, Some(DateInput::Present)) => range.end = DateEnd::Present,
    }
    range
        .validate()
        .map_err(|_| SessionError::Dates(DateProblem::NotADate))?;
    Ok(range)
}

fn set_entry_link(
    cx: &Context<'_>,
    entry: &NodeId,
    link: Option<String>,
    scope: LinkScope,
) -> Result<Prepared> {
    let link = link.filter(|l| !l.is_empty());
    let stored = entry_of(cx.resume, entry)?;
    let own = match scope {
        LinkScope::Shared => None,
        LinkScope::OwnToLanguage => link.clone(),
    };
    let mut values = Vec::new();
    if stored.own_links.get(cx.lang) != own.as_ref() {
        values.push(NodeValue::OwnEntryLink {
            lang: cx.lang.clone(),
            link: own,
        });
    }
    if scope == LinkScope::Shared && stored.link != link {
        values.push(NodeValue::EntryLink(link));
    }
    if values.is_empty() {
        return Ok(Prepared::unchanged());
    }
    Ok(Prepared::of(Edit::new(
        tr("Change link"),
        values
            .into_iter()
            .map(|value| Op::SetValue {
                node: entry.clone(),
                value,
            })
            .collect(),
    )))
}

fn set_contact(cx: &Context<'_>, contact: &NodeId, value: ContactValue) -> Result<Prepared> {
    let current = cx
        .resume
        .contacts
        .iter()
        .find(|c| c.id() == contact)
        .ok_or_else(|| SessionError::NotApplicable(format!("{contact} is not a contact")))?;
    let (unchanged, value) = match (current, value) {
        (Contact::Email { address, .. }, ContactValue::Email(new)) => {
            (*address == new, NodeValue::EmailAddress(new))
        }
        (
            Contact::Phone { number, region, .. },
            ContactValue::Phone {
                number: n,
                region: r,
            },
        ) => (
            *number == n && *region == r,
            NodeValue::PhoneNumber {
                number: n,
                region: r,
            },
        ),
        (Contact::Link { kind, url, .. }, ContactValue::Link { kind: k, url: u }) => (
            *kind == k && *url == u,
            NodeValue::LinkTarget { kind: k, url: u },
        ),
        _ => {
            return Err(SessionError::NotApplicable(
                "that value does not fit this kind of contact".to_owned(),
            ));
        }
    };
    if unchanged {
        return Ok(Prepared::unchanged());
    }
    Ok(Prepared::of(
        Edit::new(
            tr("Edit contact"),
            vec![Op::SetValue {
                node: contact.clone(),
                value,
            }],
        )
        .coalescing(CoalesceKey::new(format!("contact:{contact}"))),
    ))
}

fn replace_contact(cx: &mut Context<'_>, contact: &NodeId, with: NewContact) -> Result<Prepared> {
    let place = place_of(cx.resume, contact)
        .filter(|place| place.kind == NodeKind::Contact)
        .ok_or_else(|| SessionError::NotApplicable(format!("{contact} is not a contact")))?;
    let node = contact_node(cx, with);
    let created = vec![node.id().clone()];
    let ops = vec![
        Op::Remove {
            node: contact.clone(),
        },
        Op::Insert {
            parent: ParentRef::Contacts,
            index: place.index,
            node,
        },
    ];
    Ok(Prepared::of(
        Edit::new(tr("Change contact"), ops).creating(created),
    ))
}

fn rename_resume(cx: &Context<'_>, name: &str) -> Result<Prepared> {
    let name = name.trim();
    if name.is_empty() {
        return Err(SessionError::NotApplicable(
            tr("A resume needs a name").into_owned(),
        ));
    }
    if cx.resume.name == name {
        return Ok(Prepared::unchanged());
    }
    Ok(Prepared::of(
        Edit::new(
            tr("Rename resume"),
            vec![Op::SetValue {
                node: cx.resume.id.clone(),
                value: NodeValue::ResumeName(name.to_owned()),
            }],
        )
        .coalescing(CoalesceKey::new("rename-resume")),
    ))
}

/// The body of a new section of `kind`: an empty text, or with `with_blank` one empty entry,
/// skill group, language or item to start typing in, and nothing without.
fn new_body(cx: &mut Context<'_>, kind: SectionKind, with_blank: bool) -> SectionBody {
    match kind.body_kind() {
        BodyKind::Prose => SectionBody::Prose(Text::new()),
        BodyKind::Entries if !with_blank => SectionBody::Entries(Vec::new()),
        BodyKind::SkillGroups if !with_blank => SectionBody::SkillGroups(Vec::new()),
        BodyKind::Languages if !with_blank => SectionBody::Languages(Vec::new()),
        BodyKind::Items if !with_blank => SectionBody::Items(Vec::new()),
        BodyKind::Entries => SectionBody::Entries(vec![empty_entry(cx)]),
        BodyKind::SkillGroups => SectionBody::SkillGroups(vec![SkillGroup {
            id: cx.ids.next_id(),
            label: Text::new(),
            skills: Vec::new(),
        }]),
        BodyKind::Languages => SectionBody::Languages(vec![LanguageItem {
            id: cx.ids.next_id(),
            language: Text::new(),
            level: Text::new(),
        }]),
        BodyKind::Items => SectionBody::Items(vec![Item {
            id: cx.ids.next_id(),
            text: Text::new(),
        }]),
    }
}

fn empty_entry(cx: &mut Context<'_>) -> Entry {
    Entry {
        id: cx.ids.next_id(),
        title: Text::new(),
        organization: Text::new(),
        place: Text::new(),
        description: Text::new(),
        dates: DateRange::default(),
        bullets: Vec::new(),
        keywords: Vec::new(),
        link: None,
        own_links: BTreeMap::new(),
    }
}

/// What a content request becomes: where it goes, what it adds and how the undo step is named.
struct Insertion {
    label: Cow<'static, str>,
    parent: ParentRef,
    nodes: Vec<NodeData>,
}

fn contact_node(cx: &mut Context<'_>, contact: NewContact) -> NodeData {
    let id = cx.ids.next_id();
    NodeData::Contact(match contact {
        NewContact::Location(text) => Contact::Location {
            id,
            text: text_of(cx.lang, text),
        },
        NewContact::Email(address) => Contact::Email { id, address },
        NewContact::Phone { number, region } => Contact::Phone { id, number, region },
        NewContact::Link { kind, url } => Contact::Link { id, kind, url },
    })
}

/// What `content` becomes. A section of a kind the resume already has is refused unless the
/// kind repeats.
fn insertion(cx: &mut Context<'_>, content: NewContent) -> Result<Insertion> {
    let lang = cx.lang.clone();
    let body = |section: NodeId| ParentRef::SectionBody { section };
    Ok(match content {
        NewContent::Section { kind, with_blank } => {
            if !kind.repeats() && cx.resume.sections.iter().any(|s| s.kind == kind) {
                return Err(SessionError::SectionExists(kind));
            }
            let id = cx.ids.next_id();
            let mut settings = SectionSettings::default();
            if with_blank && kind == SectionKind::ItemList {
                // "Add section" offers it as a bulleted list.
                settings.items = ItemsDisplay::AsBullets;
            }
            Insertion {
                label: tr("Add section"),
                parent: ParentRef::Sections,
                nodes: vec![NodeData::Section(Section {
                    id,
                    kind,
                    title: None,
                    settings,
                    body: new_body(cx, kind, with_blank),
                })],
            }
        }
        NewContent::Entry { section } => Insertion {
            label: tr("Add entry"),
            parent: body(section),
            nodes: vec![NodeData::Entry(empty_entry(cx))],
        },
        NewContent::Bullets { entry, texts } => Insertion {
            label: if texts.len() > 1 {
                tr("Add bullets")
            } else {
                tr("Add bullet")
            },
            parent: ParentRef::EntryBullets { entry },
            nodes: texts
                .iter()
                .map(|text| {
                    NodeData::Bullet(Bullet {
                        id: cx.ids.next_id(),
                        text: text_of(&lang, text.clone()),
                    })
                })
                .collect(),
        },
        NewContent::Keyword { entry, text } => Insertion {
            label: tr("Add keyword"),
            parent: ParentRef::EntryKeywords { entry },
            nodes: vec![NodeData::Keyword(Keyword {
                id: cx.ids.next_id(),
                text: text_of(&lang, text),
            })],
        },
        NewContent::SkillGroup { section, label } => Insertion {
            label: tr("Add skill group"),
            parent: body(section),
            nodes: vec![NodeData::SkillGroup(SkillGroup {
                id: cx.ids.next_id(),
                label: text_of(&lang, label),
                skills: Vec::new(),
            })],
        },
        NewContent::Skill { group, name } => Insertion {
            label: tr("Add skill"),
            parent: ParentRef::GroupSkills { group },
            nodes: vec![NodeData::Skill(Skill {
                id: cx.ids.next_id(),
                name: text_of(&lang, name),
            })],
        },
        NewContent::LanguageItem {
            section,
            language,
            level,
        } => Insertion {
            label: tr("Add language"),
            parent: body(section),
            nodes: vec![NodeData::LanguageItem(LanguageItem {
                id: cx.ids.next_id(),
                language: text_of(&lang, language),
                level: text_of(&lang, level),
            })],
        },
        NewContent::Item { section, text } => Insertion {
            label: tr("Add item"),
            parent: body(section),
            nodes: vec![NodeData::Item(Item {
                id: cx.ids.next_id(),
                text: text_of(&lang, text),
            })],
        },
        NewContent::Contact(contact) => Insertion {
            label: tr("Add contact"),
            parent: ParentRef::Contacts,
            nodes: vec![contact_node(cx, contact)],
        },
    })
}

pub(crate) fn insert(
    cx: &mut Context<'_>,
    content: NewContent,
    index: Option<usize>,
) -> Result<Prepared> {
    let Insertion {
        label,
        parent,
        nodes,
    } = insertion(cx, content)?;
    let len = list_len(cx.resume, &parent).ok_or_else(|| {
        SessionError::NotApplicable("content cannot be added to that node".to_owned())
    })?;
    let first = index.unwrap_or(len);
    let created: Vec<NodeId> = nodes.iter().map(|n| n.id().clone()).collect();
    let mut ops = Vec::new();
    for (offset, node) in nodes.into_iter().enumerate() {
        ops.extend(insert_in_version(
            cx.resume,
            cx.version,
            parent.clone(),
            first + offset,
            node,
        ));
    }
    if ops.is_empty() {
        return Ok(Prepared::unchanged());
    }
    let mut edit = Edit::new(label, ops).creating(created);
    edit.affected = edit.created.len();
    Ok(Prepared::of(edit))
}

fn duplicate(cx: &mut Context<'_>, node: &NodeId) -> Result<Prepared> {
    let place = place_of(cx.resume, node).ok_or_else(|| SessionError::UnknownNode(node.clone()))?;
    let entry = entry_of(cx.resume, node)?.clone();
    let copy = Entry {
        id: cx.ids.next_id(),
        bullets: entry
            .bullets
            .iter()
            .map(|bullet| Bullet {
                id: cx.ids.next_id(),
                text: bullet.text.clone(),
            })
            .collect(),
        keywords: entry
            .keywords
            .iter()
            .map(|keyword| Keyword {
                id: cx.ids.next_id(),
                text: keyword.text.clone(),
            })
            .collect(),
        ..entry
    };
    let created = vec![copy.id.clone()];
    let ops = insert_in_version(
        cx.resume,
        cx.version,
        place.parent,
        place.index + 1,
        NodeData::Entry(copy),
    );
    Ok(Prepared::of(
        Edit::new(tr("Duplicate entry"), ops).creating(created),
    ))
}

fn step(cx: &Context<'_>, node: NodeId, down: bool) -> Result<Prepared> {
    let place = place_of(cx.resume, &node).ok_or(SessionError::UnknownNode(node.clone()))?;
    let Some(index) = neighbour_index(cx, &node, &place, down) else {
        return Ok(Prepared::unchanged());
    };
    Ok(Prepared::of(Edit::new(
        trf("Move {thing}", &[("thing", &noun(place.kind))]),
        vec![Op::Move {
            node,
            parent: place.parent,
            index,
        }],
    )))
}

/// The position `node` takes when it moves one place up or down. Bullets the open version does
/// not show are stepped over, so the move is visible on the page.
fn neighbour_index(cx: &Context<'_>, node: &NodeId, place: &Place, down: bool) -> Option<usize> {
    let hidden: Vec<NodeId> = if place.kind == NodeKind::Bullet {
        bullets::hidden_siblings(cx, node)
    } else {
        Vec::new()
    };
    let siblings = bullets::sibling_ids(cx.resume, &place.parent);
    let mut index = place.index;
    loop {
        index = if down {
            index.checked_add(1).filter(|next| *next < place.len)?
        } else {
            index.checked_sub(1)?
        };
        let skipped = siblings
            .as_ref()
            .and_then(|ids| ids.get(index))
            .is_some_and(|id| hidden.contains(id));
        if !skipped {
            return Some(index);
        }
    }
}

fn move_to(
    cx: &Context<'_>,
    node: NodeId,
    parent: Option<ParentRef>,
    index: usize,
) -> Result<Prepared> {
    let place = place_of(cx.resume, &node).ok_or(SessionError::UnknownNode(node.clone()))?;
    let parent = parent.unwrap_or_else(|| place.parent.clone());
    if parent == place.parent && index == place.index {
        return Ok(Prepared::unchanged());
    }
    Ok(Prepared::of(Edit::new(
        trf("Move {thing}", &[("thing", &noun(place.kind))]),
        vec![Op::Move {
            node,
            parent,
            index,
        }],
    )))
}

fn move_before(cx: &Context<'_>, node: NodeId, before: Option<&NodeId>) -> Result<Prepared> {
    let place = place_of(cx.resume, &node).ok_or(SessionError::UnknownNode(node.clone()))?;
    let index = match before {
        None => place.len - 1,
        Some(other) => {
            let target = place_of(cx.resume, other)
                .filter(|target| target.parent == place.parent)
                .ok_or_else(|| {
                    SessionError::NotApplicable(format!("{other} is not in the list of {node}"))
                })?;
            if place.index < target.index {
                target.index - 1
            } else {
                target.index
            }
        }
    };
    move_to(cx, node, None, index)
}

/// The kind of `node` when a version or a language can leave it out; refused otherwise with
/// what can be hidden.
fn hideable_kind(cx: &Context<'_>, node: &NodeId) -> Result<NodeKind> {
    includable_kind(cx.resume, node).ok_or_else(|| {
        let what = match place_of(cx.resume, node).map(|place| place.kind) {
            Some(NodeKind::Skill) => {
                "whole skill groups are hidden: hide the skill's group, or remove the skill"
            }
            _ => "sections, entries, bullets, skill groups and contacts can be hidden",
        };
        SessionError::NotApplicable(format!("{node} cannot be hidden on its own; {what}"))
    })
}

/// The ops that hide `node` in the open version, or show it there with what it sits in; none
/// when it already is so.
fn included_ops(cx: &Context<'_>, node: &NodeId, included: bool) -> Result<Vec<Op>> {
    let version = cx
        .resume
        .version(cx.version)
        .ok_or_else(|| SessionError::UnknownVersion(cx.version.clone()))?;
    let mut targets = Vec::new();
    if included {
        targets.extend(
            includable_ancestors(cx.resume, node)
                .into_iter()
                .filter(|id| version.excluded.contains(id)),
        );
    }
    targets.push(node.clone());
    Ok(targets
        .into_iter()
        .filter(|id| version.excluded.contains(id) == included)
        .map(|id| Op::SetIncluded {
            version: cx.version.clone(),
            node: id,
            included,
        })
        .collect())
}

/// The ops that leave `node` out of `lang`, or show it there with what it sits in; none when
/// it already is so.
fn shown_in_language_ops(
    cx: &Context<'_>,
    node: &NodeId,
    lang: &LangTag,
    shown: bool,
) -> Result<Vec<Op>> {
    let languages = &cx.resume.languages;
    if !languages.contains(lang) {
        return Err(SessionError::UnknownLanguage(lang.clone()));
    }
    let mut targets = Vec::new();
    if shown {
        targets.extend(includable_ancestors(cx.resume, node));
    }
    targets.push(node.clone());
    Ok(targets
        .into_iter()
        .filter(|id| languages.hides(lang, id) == shown)
        .map(|id| Op::SetShownInLanguage {
            lang: lang.clone(),
            node: id,
            shown,
        })
        .collect())
}

fn visibility_label(kind: NodeKind, shown: bool) -> String {
    let thing = noun(kind);
    if shown {
        trf("Show {thing}", &[("thing", &thing)])
    } else {
        trf("Hide {thing}", &[("thing", &thing)])
    }
}

pub(crate) fn set_included(cx: &Context<'_>, node: &NodeId, included: bool) -> Result<Prepared> {
    let kind = hideable_kind(cx, node)?;
    let ops = included_ops(cx, node, included)?;
    if ops.is_empty() {
        return Ok(Prepared::unchanged());
    }
    Ok(Prepared::of(Edit::new(
        visibility_label(kind, included),
        ops,
    )))
}

fn set_shown_in_language(
    cx: &Context<'_>,
    node: &NodeId,
    lang: &LangTag,
    shown: bool,
) -> Result<Prepared> {
    let kind = hideable_kind(cx, node)?;
    let ops = shown_in_language_ops(cx, node, lang, shown)?;
    if ops.is_empty() {
        return Ok(Prepared::unchanged());
    }
    Ok(Prepared::of(Edit::new(visibility_label(kind, shown), ops)))
}

/// Shows `node` on the open page again: in the open version and in the open language.
fn reveal(cx: &Context<'_>, node: &NodeId) -> Result<Prepared> {
    let kind = hideable_kind(cx, node)?;
    let mut ops = included_ops(cx, node, true)?;
    ops.extend(shown_in_language_ops(cx, node, cx.lang, true)?);
    if ops.is_empty() {
        return Ok(Prepared::unchanged());
    }
    Ok(Prepared::of(Edit::new(visibility_label(kind, true), ops)))
}

fn set_design(cx: &Context<'_>, patch: &DesignPatch) -> Result<Prepared> {
    let version = cx
        .resume
        .version(cx.version)
        .ok_or_else(|| SessionError::UnknownVersion(cx.version.clone()))?;
    let design = &version.design;
    let mut changed: Vec<Cow<'static, str>> = Vec::new();
    let mut out = VersionPatch::default();
    macro_rules! field {
        ($name:ident, $label:expr) => {
            if let Some(value) = &patch.$name
                && *value != design.$name
            {
                out.$name = Some(value.clone());
                changed.push($label);
            }
        };
    }
    field!(theme, tr("Change theme"));
    field!(accent, tr("Change accent"));
    field!(page, tr("Change page size"));
    field!(density, tr("Change density"));
    field!(font, tr("Change font"));
    field!(fit_to_one_page, tr("Fit to one page"));
    if let Some(visible) = patch.photo_visible
        && visible != design.photo_visible
    {
        out.photo_visible = Some(visible);
        changed.push(if visible {
            tr("Show photo")
        } else {
            tr("Hide photo")
        });
    }
    let accent_only = changed.len() == 1 && out.accent.is_some();
    let label = match changed.as_slice() {
        [] => return Ok(Prepared::unchanged()),
        [one] => one.clone().into_owned(),
        _ => tr("Change design").into_owned(),
    };
    let mut edit = Edit::new(
        label,
        vec![Op::SetVersion {
            version: cx.version.clone(),
            patch: out,
        }],
    );
    if accent_only {
        edit = edit.coalescing(CoalesceKey::new(format!("accent:{}", cx.version)));
    }
    Ok(Prepared::of(edit))
}

fn fit(cx: &Context<'_>) -> Result<Prepared> {
    let job = cx
        .resume
        .version(cx.version)
        .ok_or_else(|| SessionError::UnknownVersion(cx.version.clone()))?
        .job
        .as_ref()
        .filter(|job| !job.text.trim().is_empty())
        .ok_or(SessionError::NoJobText)?;
    let matched = match_job(&job.text, cx.resume, cx.version, cx.lang);
    let ops = fit_to_job(cx.resume, cx.version, &matched);
    if ops.is_empty() {
        return Ok(Prepared::unchanged());
    }
    Ok(Prepared::of(Edit::new(tr("Fit to the job"), ops)))
}

fn apply_proposal(ops: Vec<Op>, accepted: usize, proposed: usize, source: &str) -> Prepared {
    if ops.is_empty() {
        return Prepared::unchanged();
    }
    let source = crate::agent_name(source);
    let detail = if accepted == proposed {
        trn(
            accepted as u64,
            "{source}: {count} change",
            "{source}: {count} changes",
            &[("source", &source)],
        )
    } else {
        trn(
            proposed as u64,
            "{source}: {accepted} of {count} change",
            "{source}: {accepted} of {count} changes",
            &[("source", &source), ("accepted", &accepted)],
        )
    };
    let mut edit = Edit::new(detail.clone(), ops);
    edit.snapshot_before = Some(SnapshotBefore {
        reason: SnapshotReason::AgentChanges,
        detail,
    });
    Prepared::of(edit)
}
