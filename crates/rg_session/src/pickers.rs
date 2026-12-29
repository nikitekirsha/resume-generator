//! What the pickers of the page need to know: the dates of an entry, a contact, the tags of a
//! line, the settings of a section.

use rg_model::resolve::{ResolvedBody, resolve};
use rg_model::{
    BodyKind, Contact, DateRange, FieldKind, FieldRef, ItemsDisplay, NodeId, NodeKind, ParentRef,
    SectionBody, SectionKind, StyledText,
};

use rg_theme::{EntryPart, EntryParts, EntryStyle};

use crate::change::Change;
use crate::edit::entry_of;
use crate::error::{Result, SessionError};
use crate::intent::{Intent, NewContent};
use crate::section_form::SectionForm;
use crate::session::Session;
use crate::tree::place_of;

/// A suggestion while a tag is typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TagSuggestion {
    /// A term of the vocabulary, spelled as the vocabulary spells it.
    Term(String),
    /// The text as typed, which the vocabulary does not have: "Add "py" as new".
    New(String),
}

impl TagSuggestion {
    /// The text the tag gets.
    pub fn text(&self) -> &str {
        match self {
            Self::Term(text) | Self::New(text) => text,
        }
    }
}

/// The links of an entry in one language.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EntryLink {
    /// The link every language shares.
    pub shared: Option<String>,
    /// The language's own link, shown in place of the shared one.
    pub own: Option<String>,
}

/// What a line of tags edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagKind {
    /// The skills of a group.
    Skills,
    /// The keywords of an entry.
    Keywords,
    /// The items of a list section.
    Items,
}

/// One tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    /// The node.
    pub id: NodeId,
    /// Its text as the open version shows it.
    pub text: String,
}

/// The popover a field is edited in rather than by typing on the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldPicker {
    /// The line of tags of this skill group, entry or list section; a group's label is edited
    /// at its top.
    Tags {
        /// The group, the entry or the section.
        owner: NodeId,
    },
    /// A language and its level.
    Language {
        /// The language item.
        item: NodeId,
    },
}

/// A line of tags: the skills of a group, the keywords of an entry, the items of a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagLine {
    /// The group, the entry or the section that holds the tags.
    pub owner: NodeId,
    /// What the tags are.
    pub kind: TagKind,
    /// The label before the tags: the group's label, the section's "Label before keywords".
    pub label: Option<String>,
    /// The tags in order.
    pub tags: Vec<Tag>,
}

/// How sections of one kind look: what the version's theme gives them, with what the kind
/// does differently laid over it.
#[derive(Debug, Clone, PartialEq)]
pub struct SectionLook {
    /// How its entries are set apart.
    pub entries: EntryStyle,
    /// The look of each part of its entries: the color, and the space above it.
    pub parts: EntryParts,
    /// The parts an entry of the section has, in the order they print: a part no entry has
    /// has nothing to set.
    pub present: Vec<EntryPart>,
    /// The space above the section, in points.
    pub gap_above: f32,
    /// Whether the kind does anything differently from the rest of the page.
    pub own: bool,
}

/// The settings of a section that the page offers.
#[derive(Debug, Clone, PartialEq)]
pub struct SectionInfo {
    /// What kind of section it is.
    pub kind: SectionKind,
    /// What its body holds.
    pub body: BodyKind,
    /// Whether items show in a row or as bullets (sections of items).
    pub items: ItemsDisplay,
    /// The label printed before the keywords of each entry (sections of entries), as shown.
    pub keywords_label: String,
    /// How a free section shows: a text, a bulleted list or a list in a row; `None` for the
    /// other sections.
    pub form: Option<SectionForm>,
    /// How sections of its kind look in the open version.
    pub look: SectionLook,
}

/// The parts some entry of `body` has; none for a section without entries.
fn parts_present(body: &SectionBody) -> Vec<EntryPart> {
    let SectionBody::Entries(entries) = body else {
        return Vec::new();
    };
    EntryPart::ALL
        .into_iter()
        .filter(|part| {
            entries.iter().any(|entry| match part {
                EntryPart::Title => true,
                EntryPart::Place => {
                    !entry.place.is_empty() || entry.link.is_some() || !entry.own_links.is_empty()
                }
                EntryPart::Description => !entry.description.is_empty(),
                EntryPart::Bullets => !entry.bullets.is_empty(),
                EntryPart::Keywords => !entry.keywords.is_empty(),
            })
        })
        .collect()
}

impl TagLine {
    /// The content a new tag `text` of this line is.
    pub fn content(&self, text: &str) -> NewContent {
        let text = text.to_owned();
        match self.kind {
            TagKind::Skills => NewContent::Skill {
                group: self.owner.clone(),
                name: text,
            },
            TagKind::Keywords => NewContent::Keyword {
                entry: self.owner.clone(),
                text,
            },
            TagKind::Items => NewContent::Item {
                section: self.owner.clone(),
                text: text.into(),
            },
        }
    }

    /// Whether the line has a tag that reads `text`, whatever the letter case.
    pub fn has(&self, text: &str) -> bool {
        let wanted = text.trim().to_lowercase();
        self.tags
            .iter()
            .any(|tag| tag.text.to_lowercase() == wanted)
    }

    /// What typing `typed` suggests: at most `limit` terms of the vocabulary that are not tags
    /// of the line yet (none when `vocabulary` is off), then the typed text itself when neither
    /// the terms nor the line have it.
    pub fn suggestions(&self, typed: &str, limit: usize, vocabulary: bool) -> Vec<TagSuggestion> {
        let typed = typed.trim();
        if typed.is_empty() {
            return Vec::new();
        }
        let mut found: Vec<TagSuggestion> = if vocabulary {
            rg_check::search_vocabulary(typed, limit)
                .into_iter()
                .filter(|term| !self.has(term.name))
                .map(|term| TagSuggestion::Term(term.name.to_owned()))
                .collect()
        } else {
            Vec::new()
        };
        let lower = typed.to_lowercase();
        let known = found
            .iter()
            .any(|suggestion| suggestion.text().to_lowercase() == lower);
        if !known && !self.has(typed) {
            found.push(TagSuggestion::New(typed.to_owned()));
        }
        found
    }
}

impl Session {
    /// Adds the tag `text` at the end of `line`; nothing happens when the line has it already
    /// or the text is blank. The change names the new tag.
    pub fn add_tag(&mut self, line: &TagLine, text: &str) -> Result<Option<Change>> {
        let text = text.trim();
        if text.is_empty() || line.has(text) {
            return Ok(None);
        }
        self.apply(Intent::Insert {
            content: line.content(text),
            index: None,
        })
        .map(Some)
    }

    /// Adds an empty entry, skill group, language or item to `section` right below its node
    /// `after` (at the end without one), whatever the section holds. The change names it.
    pub fn add_to_section(&mut self, section: &NodeId, after: Option<&NodeId>) -> Result<Change> {
        let body = self
            .section_info(section)
            .map(|info| info.body)
            .ok_or_else(|| SessionError::NotApplicable(format!("{section} is not a section")))?;
        let section = section.clone();
        let content = match body {
            BodyKind::Entries => NewContent::Entry { section },
            BodyKind::SkillGroups => NewContent::SkillGroup {
                section,
                label: String::new(),
            },
            BodyKind::Languages => NewContent::LanguageItem {
                section,
                language: String::new(),
                level: String::new(),
            },
            BodyKind::Items => NewContent::Item {
                section,
                text: StyledText::default(),
            },
            BodyKind::Prose => {
                return Err(SessionError::NotApplicable(
                    "a text section holds no entries".to_owned(),
                ));
            }
        };
        let index = after.and_then(|after| self.index_after(after));
        self.apply(Intent::Insert { content, index })
    }

    /// Adds an empty bullet right below the bullet `bullet` in its entry.
    pub fn add_bullet_below(&mut self, bullet: &NodeId) -> Result<Change> {
        let place = place_of(&self.resume, bullet)
            .ok_or_else(|| SessionError::NotApplicable(format!("{bullet} is not a bullet")))?;
        let ParentRef::EntryBullets { entry } = place.parent else {
            return Err(SessionError::NotApplicable(format!(
                "{bullet} is not a bullet"
            )));
        };
        self.apply(Intent::Insert {
            content: NewContent::Bullets {
                entry,
                texts: vec![StyledText::default()],
            },
            index: Some(place.index + 1),
        })
    }

    /// The field a new node is edited in first: a bullet's text, an entry's title, a skill
    /// group's label, a language's name, an item's text, a text section's prose, and for
    /// another section the first field of what it holds first. `None` for anything else.
    pub fn first_field(&self, node: &NodeId) -> Option<FieldRef> {
        let kind = match place_of(&self.resume, node)?.kind {
            NodeKind::Bullet => FieldKind::Bullet,
            NodeKind::Entry => FieldKind::Title,
            NodeKind::SkillGroup => FieldKind::GroupLabel,
            NodeKind::LanguageItem => FieldKind::Language,
            NodeKind::Item => FieldKind::Item,
            NodeKind::Section => {
                let section = self.resume.sections.iter().find(|s| &s.id == node)?;
                let first = match &section.body {
                    SectionBody::Prose(_) => {
                        return Some(FieldRef::new(node.clone(), FieldKind::Prose));
                    }
                    SectionBody::Entries(entries) => entries.first().map(|e| &e.id),
                    SectionBody::SkillGroups(groups) => groups.first().map(|g| &g.id),
                    SectionBody::Languages(items) => items.first().map(|i| &i.id),
                    SectionBody::Items(items) => items.first().map(|i| &i.id),
                };
                return self.first_field(first?);
            }
            _ => return None,
        };
        Some(FieldRef::new(node.clone(), kind))
    }

    /// What a section or an entry is called where the person confirms deleting it: the
    /// section's title, the entry's title and organization joined by " · ". Empty when the
    /// entry has neither.
    pub fn block_name(&mut self, node: &NodeId) -> String {
        let kinds: &[FieldKind] = if self.section_info(node).is_some() {
            &[FieldKind::SectionTitle]
        } else {
            &[FieldKind::Title, FieldKind::Organization]
        };
        kinds
            .iter()
            .filter_map(|kind| self.editable_field(&FieldRef::new(node.clone(), *kind)))
            .map(|field| field.text.trim().to_owned())
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
    }

    /// Adds a section of `kind` right below the section `after`, or at the end without one,
    /// with one blank entry, group, language or item to type in.
    pub fn insert_section(&mut self, kind: SectionKind, after: Option<&NodeId>) -> Result<Change> {
        let index = after.and_then(|after| self.index_after(after));
        self.apply(Intent::Insert {
            content: NewContent::Section {
                kind,
                with_blank: true,
            },
            index,
        })
    }

    /// The dates of `entry`.
    pub fn entry_dates(&self, entry: &NodeId) -> Result<DateRange> {
        Ok(entry_of(&self.resume, entry)?.dates)
    }

    /// The links of `entry` as the open language has them.
    pub fn entry_link(&self, entry: &NodeId) -> Result<EntryLink> {
        let found = entry_of(&self.resume, entry)?;
        Ok(EntryLink {
            shared: found.link.clone(),
            own: found.own_links.get(self.language()).cloned(),
        })
    }

    /// Where a node added right below `node` goes in the list `node` is in: its position plus
    /// one. `None` when `node` is not in a list.
    pub fn index_after(&self, node: &NodeId) -> Option<usize> {
        place_of(&self.resume, node).map(|place| place.index + 1)
    }

    /// The contact `id`, if it exists.
    pub fn contact(&self, id: &NodeId) -> Option<Contact> {
        self.resume.contacts.iter().find(|c| c.id() == id).cloned()
    }

    /// The line of tags that holds `node` (a skill, a keyword, a list item) or that `node` owns
    /// (a skill group, an entry's keywords, a list section), as the open version shows it.
    pub fn tag_line(&self, node: &NodeId) -> Option<TagLine> {
        let resolved = resolve(&self.resume, &self.version, &self.lang);
        for section in &resolved.sections {
            let label = |text: &rg_model::resolve::ResolvedText| {
                Some(text.text.to_string()).filter(|text| !text.is_empty())
            };
            let tags = |items: &[rg_model::resolve::ResolvedItem]| {
                items
                    .iter()
                    .map(|item| Tag {
                        id: item.id.clone(),
                        text: item.text.text.to_string(),
                    })
                    .collect::<Vec<_>>()
            };
            match &section.body {
                ResolvedBody::SkillGroups(groups) => {
                    for group in groups {
                        if &group.id == node || group.skills.iter().any(|s| &s.id == node) {
                            return Some(TagLine {
                                owner: group.id.clone(),
                                kind: TagKind::Skills,
                                label: label(&group.label),
                                tags: tags(&group.skills),
                            });
                        }
                    }
                }
                ResolvedBody::Entries(entries) => {
                    for entry in entries {
                        if &entry.id == node || entry.keywords.iter().any(|k| &k.id == node) {
                            return Some(TagLine {
                                owner: entry.id.clone(),
                                kind: TagKind::Keywords,
                                label: section.keywords_label.as_ref().and_then(label),
                                tags: tags(&entry.keywords),
                            });
                        }
                    }
                }
                ResolvedBody::Items(items)
                    if &section.id == node || items.iter().any(|i| &i.id == node) =>
                {
                    return Some(TagLine {
                        owner: section.id.clone(),
                        kind: TagKind::Items,
                        label: None,
                        tags: items
                            .iter()
                            .map(|item| Tag {
                                id: item.id.clone(),
                                text: item.text.text.to_string(),
                            })
                            .collect(),
                    });
                }
                _ => {}
            }
        }
        None
    }

    /// The picker `field` is edited in: a skill group's label and skills, an entry's keywords,
    /// the items of a list shown in a row, a language and its level. `None` for a field typed
    /// on the page.
    pub fn field_picker(&self, field: &FieldRef) -> Option<FieldPicker> {
        match field.field {
            FieldKind::Language | FieldKind::Level => Some(FieldPicker::Language {
                item: field.node.clone(),
            }),
            FieldKind::Skill | FieldKind::GroupLabel | FieldKind::Keyword | FieldKind::Item => {
                let line = self.tag_line(&field.node)?;
                let in_row = line.kind != TagKind::Items
                    || self
                        .section_info(&line.owner)
                        .is_some_and(|info| info.items == ItemsDisplay::InRow);
                in_row.then_some(FieldPicker::Tags { owner: line.owner })
            }
            _ => None,
        }
    }

    /// Whether the resume holds the section, entry, bullet, tag, item, language or contact
    /// `node`.
    pub fn has_node(&self, node: &NodeId) -> bool {
        place_of(&self.resume, node).is_some()
    }

    /// The settings of `section`.
    pub fn section_info(&self, section: &NodeId) -> Option<SectionInfo> {
        let found = self.resume.sections.iter().find(|s| &s.id == section)?;
        let field = FieldRef::new(section.clone(), FieldKind::KeywordsLabel);
        let keywords_label = resolve(&self.resume, &self.version, &self.lang)
            .texts()
            .into_iter()
            .find(|text| text.field == field)
            .map_or_default(|text| text.text.to_string());
        let theme = self.open_theme();
        let own = theme.for_section(found.kind.name());
        Some(SectionInfo {
            kind: found.kind,
            body: found.kind.body_kind(),
            items: found.settings.items,
            keywords_label,
            form: SectionForm::of(found),
            look: SectionLook {
                entries: own.layout.entry_style,
                parts: own.parts(),
                gap_above: own.tokens.spacing.section_gap,
                own: !theme.section(found.kind.name()).is_empty(),
                present: parts_present(&found.body),
            },
        })
    }
}
