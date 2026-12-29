//! Addressing nodes: kinds, locations in the tree, parents and subtrees.

use serde::{Deserialize, Serialize};

use crate::error::OpError;
use crate::field::{FieldKind, FieldRef};
use crate::id::{CONTACTS_ID, HEADER_ID, NodeId};
use crate::lang::LangTag;
use crate::resume::{Contact, Resume};
use crate::section::{
    Bullet, Entry, Item, Keyword, LanguageItem, Section, SectionBody, Skill, SkillGroup,
};
use crate::styled_text::StyledText;
use crate::text::Text;

/// What a node id refers to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NodeKind {
    /// The resume itself.
    Resume,
    /// The header (`header`).
    Header,
    /// The contact block (`contacts`).
    ContactList,
    /// A contact.
    Contact,
    /// A section.
    Section,
    /// An entry.
    Entry,
    /// A bullet.
    Bullet,
    /// A keyword.
    Keyword,
    /// A skill group.
    SkillGroup,
    /// A skill.
    Skill,
    /// A language item.
    LanguageItem,
    /// A list item.
    Item,
    /// A version.
    Version,
}

impl NodeKind {
    /// Lowercase name for messages.
    pub fn name(self) -> &'static str {
        match self {
            Self::Resume => "resume",
            Self::Header => "header",
            Self::ContactList => "contact block",
            Self::Contact => "contact",
            Self::Section => "section",
            Self::Entry => "entry",
            Self::Bullet => "bullet",
            Self::Keyword => "keyword",
            Self::SkillGroup => "skill group",
            Self::Skill => "skill",
            Self::LanguageItem => "language item",
            Self::Item => "item",
            Self::Version => "version",
        }
    }

    /// Whether a version can hide nodes of this kind.
    pub fn is_includable(self) -> bool {
        matches!(
            self,
            Self::Section
                | Self::Entry
                | Self::Bullet
                | Self::SkillGroup
                | Self::Contact
                | Self::ContactList
        )
    }
}

/// A list that holds child nodes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ParentRef {
    /// The contacts of the resume.
    Contacts,
    /// The sections of the resume.
    Sections,
    /// The entries, skill groups, language items or items of a section.
    SectionBody {
        /// The section.
        section: NodeId,
    },
    /// The bullets of an entry.
    EntryBullets {
        /// The entry.
        entry: NodeId,
    },
    /// The keywords of an entry.
    EntryKeywords {
        /// The entry.
        entry: NodeId,
    },
    /// The skills of a skill group.
    GroupSkills {
        /// The group.
        group: NodeId,
    },
}

/// A node together with everything inside it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "data", rename_all = "snake_case")]
pub enum NodeData {
    /// A contact.
    Contact(Contact),
    /// A section with its body.
    Section(Section),
    /// An entry with bullets and keywords.
    Entry(Entry),
    /// A bullet.
    Bullet(Bullet),
    /// A keyword.
    Keyword(Keyword),
    /// A skill group with its skills.
    SkillGroup(SkillGroup),
    /// A skill.
    Skill(Skill),
    /// A language item.
    LanguageItem(LanguageItem),
    /// A list item.
    Item(Item),
}

impl NodeData {
    /// The kind of node this is.
    pub fn kind(&self) -> NodeKind {
        match self {
            Self::Contact(_) => NodeKind::Contact,
            Self::Section(_) => NodeKind::Section,
            Self::Entry(_) => NodeKind::Entry,
            Self::Bullet(_) => NodeKind::Bullet,
            Self::Keyword(_) => NodeKind::Keyword,
            Self::SkillGroup(_) => NodeKind::SkillGroup,
            Self::Skill(_) => NodeKind::Skill,
            Self::LanguageItem(_) => NodeKind::LanguageItem,
            Self::Item(_) => NodeKind::Item,
        }
    }

    /// The id of the node.
    pub fn id(&self) -> &NodeId {
        match self {
            Self::Contact(c) => c.id(),
            Self::Section(s) => &s.id,
            Self::Entry(e) => &e.id,
            Self::Bullet(b) => &b.id,
            Self::Keyword(k) => &k.id,
            Self::SkillGroup(g) => &g.id,
            Self::Skill(s) => &s.id,
            Self::LanguageItem(i) => &i.id,
            Self::Item(i) => &i.id,
        }
    }

    /// The ids of the node and of everything inside it.
    pub fn ids(&self) -> Vec<NodeId> {
        let mut ids = vec![self.id().clone()];
        match self {
            Self::Section(section) => match &section.body {
                SectionBody::Prose(_) => {}
                SectionBody::Entries(entries) => {
                    for entry in entries {
                        ids.extend(Self::Entry(entry.clone()).ids());
                    }
                }
                SectionBody::SkillGroups(groups) => {
                    for group in groups {
                        ids.extend(Self::SkillGroup(group.clone()).ids());
                    }
                }
                SectionBody::Languages(items) => ids.extend(items.iter().map(|i| i.id.clone())),
                SectionBody::Items(items) => ids.extend(items.iter().map(|i| i.id.clone())),
            },
            Self::Entry(entry) => {
                ids.extend(entry.bullets.iter().map(|b| b.id.clone()));
                ids.extend(entry.keywords.iter().map(|k| k.id.clone()));
            }
            Self::SkillGroup(group) => ids.extend(group.skills.iter().map(|s| s.id.clone())),
            _ => {}
        }
        ids
    }
}

/// Position of a node in the document, by indices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Location {
    Resume,
    Header,
    ContactList,
    Contact(usize),
    Section(usize),
    Entry(usize, usize),
    Bullet(usize, usize, usize),
    Keyword(usize, usize, usize),
    Group(usize, usize),
    Skill(usize, usize, usize),
    Language(usize, usize),
    Item(usize, usize),
    Version(usize),
}

impl Location {
    pub(crate) fn kind(self) -> NodeKind {
        match self {
            Self::Resume => NodeKind::Resume,
            Self::Header => NodeKind::Header,
            Self::ContactList => NodeKind::ContactList,
            Self::Contact(_) => NodeKind::Contact,
            Self::Section(_) => NodeKind::Section,
            Self::Entry(..) => NodeKind::Entry,
            Self::Bullet(..) => NodeKind::Bullet,
            Self::Keyword(..) => NodeKind::Keyword,
            Self::Group(..) => NodeKind::SkillGroup,
            Self::Skill(..) => NodeKind::Skill,
            Self::Language(..) => NodeKind::LanguageItem,
            Self::Item(..) => NodeKind::Item,
            Self::Version(_) => NodeKind::Version,
        }
    }
}

/// Write access to a text that may be unset.
pub(crate) enum SlotMut<'a> {
    Required(&'a mut Text),
    Optional(&'a mut Option<Text>),
}

impl SlotMut<'_> {
    /// The text stored for `lang`, even an empty one.
    pub(crate) fn get_raw(&self, lang: &LangTag) -> Option<StyledText> {
        match self {
            Self::Required(text) => text.get_raw(lang),
            Self::Optional(text) => text.as_ref().and_then(|t| t.get_raw(lang)),
        }
        .cloned()
    }

    /// Sets or removes the text for `lang`. An optional text that loses its last language
    /// becomes unset again.
    pub(crate) fn set(&mut self, lang: &LangTag, value: Option<StyledText>) {
        match (self, value) {
            (Self::Required(text), Some(v)) => text.set(lang.clone(), v),
            (Self::Required(text), None) => {
                text.remove(lang);
            }
            (Self::Optional(text), Some(v)) => {
                text.get_or_insert_with(Text::new).set(lang.clone(), v);
            }
            (Self::Optional(text), None) => {
                if let Some(t) = text.as_mut() {
                    t.remove(lang);
                    if t.is_empty() {
                        **text = None;
                    }
                }
            }
        }
    }
}

impl Resume {
    /// Finds a node by id.
    pub(crate) fn locate(&self, id: &NodeId) -> Option<Location> {
        match id.as_str() {
            HEADER_ID => return Some(Location::Header),
            CONTACTS_ID => return Some(Location::ContactList),
            _ => {}
        }
        if &self.id == id {
            return Some(Location::Resume);
        }
        if let Some(i) = self.contacts.iter().position(|c| c.id() == id) {
            return Some(Location::Contact(i));
        }
        if let Some(i) = self.versions.iter().position(|v| &v.id == id) {
            return Some(Location::Version(i));
        }
        for (s, section) in self.sections.iter().enumerate() {
            if &section.id == id {
                return Some(Location::Section(s));
            }
            match &section.body {
                SectionBody::Prose(_) => {}
                SectionBody::Entries(entries) => {
                    for (e, entry) in entries.iter().enumerate() {
                        if &entry.id == id {
                            return Some(Location::Entry(s, e));
                        }
                        if let Some(b) = entry.bullets.iter().position(|b| &b.id == id) {
                            return Some(Location::Bullet(s, e, b));
                        }
                        if let Some(k) = entry.keywords.iter().position(|k| &k.id == id) {
                            return Some(Location::Keyword(s, e, k));
                        }
                    }
                }
                SectionBody::SkillGroups(groups) => {
                    for (g, group) in groups.iter().enumerate() {
                        if &group.id == id {
                            return Some(Location::Group(s, g));
                        }
                        if let Some(k) = group.skills.iter().position(|k| &k.id == id) {
                            return Some(Location::Skill(s, g, k));
                        }
                    }
                }
                SectionBody::Languages(items) => {
                    if let Some(i) = items.iter().position(|i| &i.id == id) {
                        return Some(Location::Language(s, i));
                    }
                }
                SectionBody::Items(items) => {
                    if let Some(i) = items.iter().position(|i| &i.id == id) {
                        return Some(Location::Item(s, i));
                    }
                }
            }
        }
        None
    }

    /// The entries of every section, in document order.
    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.sections
            .iter()
            .filter_map(|section| match &section.body {
                SectionBody::Entries(entries) => Some(entries),
                _ => None,
            })
            .flatten()
    }

    pub(crate) fn entries_mut(&mut self, s: usize) -> Option<&mut Vec<Entry>> {
        match &mut self.sections.get_mut(s)?.body {
            SectionBody::Entries(entries) => Some(entries),
            _ => None,
        }
    }

    pub(crate) fn groups_mut(&mut self, s: usize) -> Option<&mut Vec<SkillGroup>> {
        match &mut self.sections.get_mut(s)?.body {
            SectionBody::SkillGroups(groups) => Some(groups),
            _ => None,
        }
    }

    fn language_items_mut(&mut self, s: usize) -> Option<&mut Vec<LanguageItem>> {
        match &mut self.sections.get_mut(s)?.body {
            SectionBody::Languages(items) => Some(items),
            _ => None,
        }
    }

    fn items_mut(&mut self, s: usize) -> Option<&mut Vec<Item>> {
        match &mut self.sections.get_mut(s)?.body {
            SectionBody::Items(items) => Some(items),
            _ => None,
        }
    }

    /// Whether the node at `location` has the text `field` (an unset optional text counts).
    pub(crate) fn has_text(&self, location: Location, field: FieldKind) -> bool {
        self.text_ref(location, field).is_some()
    }

    // Outer `None`: the node has no such field. Inner `None`: an optional text that is unset.
    #[allow(clippy::option_option)]
    fn text_ref(&self, location: Location, field: FieldKind) -> Option<Option<&Text>> {
        use FieldKind as F;
        use Location as L;
        let section_of = |s: usize| self.sections.get(s);
        let entry_of = |s: usize, e: usize| match &section_of(s)?.body {
            SectionBody::Entries(entries) => entries.get(e),
            _ => None,
        };
        Some(match (location, field) {
            (L::Header, F::Name) => Some(&self.header.name),
            (L::Header, F::Headline) => Some(&self.header.headline),
            (L::Contact(i), F::Location) => match self.contacts.get(i)? {
                Contact::Location { text, .. } => Some(text),
                _ => return None,
            },
            (L::Section(s), F::SectionTitle) => section_of(s)?.title.as_ref(),
            (L::Section(s), F::KeywordsLabel) => section_of(s)?.settings.keywords_label.as_ref(),
            (L::Section(s), F::Prose) => match &section_of(s)?.body {
                SectionBody::Prose(text) => Some(text),
                _ => return None,
            },
            (L::Entry(s, e), F::Title) => Some(&entry_of(s, e)?.title),
            (L::Entry(s, e), F::Organization) => Some(&entry_of(s, e)?.organization),
            (L::Entry(s, e), F::Place) => Some(&entry_of(s, e)?.place),
            (L::Entry(s, e), F::Description) => Some(&entry_of(s, e)?.description),
            (L::Bullet(s, e, b), F::Bullet) => Some(&entry_of(s, e)?.bullets.get(b)?.text),
            (L::Keyword(s, e, k), F::Keyword) => Some(&entry_of(s, e)?.keywords.get(k)?.text),
            (L::Group(s, g), F::GroupLabel) => match &section_of(s)?.body {
                SectionBody::SkillGroups(groups) => Some(&groups.get(g)?.label),
                _ => return None,
            },
            (L::Skill(s, g, k), F::Skill) => match &section_of(s)?.body {
                SectionBody::SkillGroups(groups) => Some(&groups.get(g)?.skills.get(k)?.name),
                _ => return None,
            },
            (L::Language(s, i), F::Language | F::Level) => match &section_of(s)?.body {
                SectionBody::Languages(items) => {
                    let item = items.get(i)?;
                    Some(if field == F::Language {
                        &item.language
                    } else {
                        &item.level
                    })
                }
                _ => return None,
            },
            (L::Item(s, i), F::Item) => match &section_of(s)?.body {
                SectionBody::Items(items) => Some(&items.get(i)?.text),
                _ => return None,
            },
            _ => return None,
        })
    }

    /// Mutable access to the text `field` of the node at `location`.
    pub(crate) fn slot_mut(&mut self, location: Location, field: FieldKind) -> Option<SlotMut<'_>> {
        use FieldKind as F;
        use Location as L;
        Some(match (location, field) {
            (L::Header, F::Name) => SlotMut::Required(&mut self.header.name),
            (L::Header, F::Headline) => SlotMut::Required(&mut self.header.headline),
            (L::Contact(i), F::Location) => match self.contacts.get_mut(i)? {
                Contact::Location { text, .. } => SlotMut::Required(text),
                _ => return None,
            },
            (L::Section(s), F::SectionTitle) => {
                SlotMut::Optional(&mut self.sections.get_mut(s)?.title)
            }
            (L::Section(s), F::KeywordsLabel) => {
                SlotMut::Optional(&mut self.sections.get_mut(s)?.settings.keywords_label)
            }
            (L::Section(s), F::Prose) => match &mut self.sections.get_mut(s)?.body {
                SectionBody::Prose(text) => SlotMut::Required(text),
                _ => return None,
            },
            (L::Entry(s, e), F::Title) => {
                SlotMut::Required(&mut self.entries_mut(s)?.get_mut(e)?.title)
            }
            (L::Entry(s, e), F::Organization) => {
                SlotMut::Required(&mut self.entries_mut(s)?.get_mut(e)?.organization)
            }
            (L::Entry(s, e), F::Place) => {
                SlotMut::Required(&mut self.entries_mut(s)?.get_mut(e)?.place)
            }
            (L::Entry(s, e), F::Description) => {
                SlotMut::Required(&mut self.entries_mut(s)?.get_mut(e)?.description)
            }
            (L::Bullet(s, e, b), F::Bullet) => {
                SlotMut::Required(&mut self.entries_mut(s)?.get_mut(e)?.bullets.get_mut(b)?.text)
            }
            (L::Keyword(s, e, k), F::Keyword) => {
                SlotMut::Required(&mut self.entries_mut(s)?.get_mut(e)?.keywords.get_mut(k)?.text)
            }
            (L::Group(s, g), F::GroupLabel) => {
                SlotMut::Required(&mut self.groups_mut(s)?.get_mut(g)?.label)
            }
            (L::Skill(s, g, k), F::Skill) => {
                SlotMut::Required(&mut self.groups_mut(s)?.get_mut(g)?.skills.get_mut(k)?.name)
            }
            (L::Language(s, i), F::Language) => {
                SlotMut::Required(&mut self.language_items_mut(s)?.get_mut(i)?.language)
            }
            (L::Language(s, i), F::Level) => {
                SlotMut::Required(&mut self.language_items_mut(s)?.get_mut(i)?.level)
            }
            (L::Item(s, i), F::Item) => SlotMut::Required(&mut self.items_mut(s)?.get_mut(i)?.text),
            _ => return None,
        })
    }

    /// Finds the node of a field and checks that the node has that text.
    pub(crate) fn locate_field(&self, field: &FieldRef) -> Result<Location, OpError> {
        let location = self
            .locate(&field.node)
            .ok_or_else(|| OpError::UnknownNode(field.node.clone()))?;
        if self.has_text(location, field.field) {
            Ok(location)
        } else {
            Err(OpError::FieldMismatch(field.clone()))
        }
    }

    /// The list a parent refers to: its length and the kind of node it accepts.
    pub(crate) fn list_info(&self, parent: &ParentRef) -> Result<(usize, NodeKind), OpError> {
        let mismatch = || OpError::ParentMismatch { child: "node" };
        let unknown = |id: &NodeId| OpError::UnknownNode(id.clone());
        match parent {
            ParentRef::Contacts => Ok((self.contacts.len(), NodeKind::Contact)),
            ParentRef::Sections => Ok((self.sections.len(), NodeKind::Section)),
            ParentRef::SectionBody { section } => match self.locate(section) {
                Some(Location::Section(s)) => Ok(match &self.sections[s].body {
                    SectionBody::Prose(_) => return Err(mismatch()),
                    SectionBody::Entries(v) => (v.len(), NodeKind::Entry),
                    SectionBody::SkillGroups(v) => (v.len(), NodeKind::SkillGroup),
                    SectionBody::Languages(v) => (v.len(), NodeKind::LanguageItem),
                    SectionBody::Items(v) => (v.len(), NodeKind::Item),
                }),
                Some(_) => Err(mismatch()),
                None => Err(unknown(section)),
            },
            ParentRef::EntryBullets { entry } | ParentRef::EntryKeywords { entry } => {
                match self.locate(entry) {
                    Some(Location::Entry(s, e)) => {
                        let entry = match &self.sections[s].body {
                            SectionBody::Entries(entries) => &entries[e],
                            _ => return Err(mismatch()),
                        };
                        Ok(if matches!(parent, ParentRef::EntryBullets { .. }) {
                            (entry.bullets.len(), NodeKind::Bullet)
                        } else {
                            (entry.keywords.len(), NodeKind::Keyword)
                        })
                    }
                    Some(_) => Err(mismatch()),
                    None => Err(unknown(entry)),
                }
            }
            ParentRef::GroupSkills { group } => match self.locate(group) {
                Some(Location::Group(s, g)) => match &self.sections[s].body {
                    SectionBody::SkillGroups(groups) => {
                        Ok((groups[g].skills.len(), NodeKind::Skill))
                    }
                    _ => Err(mismatch()),
                },
                Some(_) => Err(mismatch()),
                None => Err(unknown(group)),
            },
        }
    }

    /// The list a node sits in and its index there; `None` for nodes that are not list members
    /// (resume, header, contact block, versions).
    pub(crate) fn parent_of(&self, location: Location) -> Option<(ParentRef, usize)> {
        let section_id = |s: usize| self.sections[s].id.clone();
        let entry_id = |s: usize, e: usize| match &self.sections[s].body {
            SectionBody::Entries(entries) => Some(entries[e].id.clone()),
            _ => None,
        };
        Some(match location {
            Location::Contact(i) => (ParentRef::Contacts, i),
            Location::Section(i) => (ParentRef::Sections, i),
            Location::Entry(s, i)
            | Location::Group(s, i)
            | Location::Language(s, i)
            | Location::Item(s, i) => (
                ParentRef::SectionBody {
                    section: section_id(s),
                },
                i,
            ),
            Location::Bullet(s, e, b) => (
                ParentRef::EntryBullets {
                    entry: entry_id(s, e)?,
                },
                b,
            ),
            Location::Keyword(s, e, k) => (
                ParentRef::EntryKeywords {
                    entry: entry_id(s, e)?,
                },
                k,
            ),
            Location::Skill(s, g, k) => match &self.sections[s].body {
                SectionBody::SkillGroups(groups) => (
                    ParentRef::GroupSkills {
                        group: groups[g].id.clone(),
                    },
                    k,
                ),
                _ => return None,
            },
            Location::Resume | Location::Header | Location::ContactList | Location::Version(_) => {
                return None;
            }
        })
    }

    /// Removes the node at `location` and returns it. `None` (and no change) when the location
    /// is not a list member.
    pub(crate) fn take(&mut self, location: Location) -> Option<NodeData> {
        Some(match location {
            Location::Contact(i) => NodeData::Contact(self.contacts.remove(i)),
            Location::Section(s) => NodeData::Section(self.sections.remove(s)),
            Location::Entry(s, e) => NodeData::Entry(self.entries_mut(s)?.remove(e)),
            Location::Bullet(s, e, b) => {
                NodeData::Bullet(self.entries_mut(s)?.get_mut(e)?.bullets.remove(b))
            }
            Location::Keyword(s, e, k) => {
                NodeData::Keyword(self.entries_mut(s)?.get_mut(e)?.keywords.remove(k))
            }
            Location::Group(s, g) => NodeData::SkillGroup(self.groups_mut(s)?.remove(g)),
            Location::Skill(s, g, k) => {
                NodeData::Skill(self.groups_mut(s)?.get_mut(g)?.skills.remove(k))
            }
            Location::Language(s, i) => {
                NodeData::LanguageItem(self.language_items_mut(s)?.remove(i))
            }
            Location::Item(s, i) => NodeData::Item(self.items_mut(s)?.remove(i)),
            _ => return None,
        })
    }

    /// Inserts `data` into the list of `parent` at `index`. The caller has checked parent, kind
    /// and index with [`Resume::list_info`].
    pub(crate) fn put(&mut self, parent: &ParentRef, index: usize, data: NodeData) -> Option<()> {
        match (parent, data) {
            (ParentRef::Contacts, NodeData::Contact(c)) => self.contacts.insert(index, c),
            (ParentRef::Sections, NodeData::Section(s)) => self.sections.insert(index, s),
            (ParentRef::SectionBody { section }, data) => {
                let Location::Section(s) = self.locate(section)? else {
                    return None;
                };
                match data {
                    NodeData::Entry(e) => self.entries_mut(s)?.insert(index, e),
                    NodeData::SkillGroup(g) => self.groups_mut(s)?.insert(index, g),
                    NodeData::LanguageItem(i) => self.language_items_mut(s)?.insert(index, i),
                    NodeData::Item(i) => self.items_mut(s)?.insert(index, i),
                    _ => return None,
                }
            }
            (ParentRef::EntryBullets { entry }, NodeData::Bullet(b)) => {
                let Location::Entry(s, e) = self.locate(entry)? else {
                    return None;
                };
                self.entries_mut(s)?.get_mut(e)?.bullets.insert(index, b);
            }
            (ParentRef::EntryKeywords { entry }, NodeData::Keyword(k)) => {
                let Location::Entry(s, e) = self.locate(entry)? else {
                    return None;
                };
                self.entries_mut(s)?.get_mut(e)?.keywords.insert(index, k);
            }
            (ParentRef::GroupSkills { group }, NodeData::Skill(k)) => {
                let Location::Group(s, g) = self.locate(group)? else {
                    return None;
                };
                self.groups_mut(s)?.get_mut(g)?.skills.insert(index, k);
            }
            _ => return None,
        }
        Some(())
    }
}
