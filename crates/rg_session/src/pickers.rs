//! What the pickers of the page need to know: the dates of an entry, a contact, the tags of a
//! line, the settings of a section.

use rg_model::resolve::{ResolvedBody, resolve};
use rg_model::{
    BodyKind, Contact, DateRange, FieldKind, FieldRef, ItemsDisplay, NodeId, SectionBody,
    SectionKind,
};

use crate::edit::Draft;
use crate::error::{Result, SessionError};
use crate::session::Session;
use crate::tree::place_of;

/// The dates of an entry and the typed text that is not a date yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryDates {
    /// The dates stored in the document.
    pub dates: DateRange,
    /// What was typed for the start or the end and could not be stored, with the reason.
    pub drafts: Vec<Draft>,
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

/// The settings of a section that the page offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionInfo {
    /// What kind of section it is.
    pub kind: SectionKind,
    /// What its body holds.
    pub body: BodyKind,
    /// Whether items show in a row or as bullets (sections of items).
    pub items: ItemsDisplay,
    /// The label printed before the keywords of each entry (sections of entries), as shown.
    pub keywords_label: String,
}

impl Session {
    /// The dates of `entry` and the drafts that wait for a valid date.
    pub fn entry_dates(&self, entry: &NodeId) -> Result<EntryDates> {
        let found = self
            .resume
            .sections
            .iter()
            .filter_map(|section| match &section.body {
                SectionBody::Entries(entries) => Some(entries),
                _ => None,
            })
            .flatten()
            .find(|candidate| &candidate.id == entry)
            .ok_or_else(|| SessionError::NotApplicable(format!("{entry} is not an entry")))?;
        Ok(EntryDates {
            dates: found.dates,
            drafts: self
                .drafts
                .iter()
                .filter(|draft| &draft.node == entry)
                .cloned()
                .collect(),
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
                Some(text.text.clone()).filter(|text| !text.is_empty())
            };
            let tags = |items: &[rg_model::resolve::ResolvedItem]| {
                items
                    .iter()
                    .map(|item| Tag {
                        id: item.id.clone(),
                        text: item.text.text.clone(),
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
                                text: item.text.text.clone(),
                            })
                            .collect(),
                    });
                }
                _ => {}
            }
        }
        None
    }

    /// The settings of `section`.
    pub fn section_info(&self, section: &NodeId) -> Option<SectionInfo> {
        let found = self.resume.sections.iter().find(|s| &s.id == section)?;
        let field = FieldRef::new(section.clone(), FieldKind::KeywordsLabel);
        let keywords_label = resolve(&self.resume, &self.version, &self.lang)
            .texts()
            .into_iter()
            .find(|text| text.field == field)
            .map(|text| text.text.clone())
            .unwrap_or_default();
        Some(SectionInfo {
            kind: found.kind,
            body: found.kind.body_kind(),
            items: found.settings.items,
            keywords_label,
        })
    }
}
