//! Reading the shape of a document: where a node sits, what holds it, what hides with it.

use std::borrow::Cow;

use rg_i18n::tr;
use rg_model::{NodeId, NodeKind, ParentRef, Resume, SectionBody};

/// Where a node sits in its list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Place {
    /// What kind of node it is.
    pub kind: NodeKind,
    /// The list it is in.
    pub parent: ParentRef,
    /// Its position there.
    pub index: usize,
    /// How many nodes the list holds.
    pub len: usize,
}

/// Finds a section, entry, bullet, keyword, skill group, skill, language item, item or contact.
pub(crate) fn place_of(resume: &Resume, id: &NodeId) -> Option<Place> {
    if let Some(index) = resume.contacts.iter().position(|c| c.id() == id) {
        return Some(Place {
            kind: NodeKind::Contact,
            parent: ParentRef::Contacts,
            index,
            len: resume.contacts.len(),
        });
    }
    if let Some(index) = resume.sections.iter().position(|s| &s.id == id) {
        return Some(Place {
            kind: NodeKind::Section,
            parent: ParentRef::Sections,
            index,
            len: resume.sections.len(),
        });
    }
    for section in &resume.sections {
        let in_body = |kind, index, len| Place {
            kind,
            parent: ParentRef::SectionBody {
                section: section.id.clone(),
            },
            index,
            len,
        };
        match &section.body {
            SectionBody::Prose(_) => {}
            SectionBody::Entries(entries) => {
                if let Some(index) = entries.iter().position(|e| &e.id == id) {
                    return Some(in_body(NodeKind::Entry, index, entries.len()));
                }
                for entry in entries {
                    if let Some(index) = entry.bullets.iter().position(|b| &b.id == id) {
                        return Some(Place {
                            kind: NodeKind::Bullet,
                            parent: ParentRef::EntryBullets {
                                entry: entry.id.clone(),
                            },
                            index,
                            len: entry.bullets.len(),
                        });
                    }
                    if let Some(index) = entry.keywords.iter().position(|k| &k.id == id) {
                        return Some(Place {
                            kind: NodeKind::Keyword,
                            parent: ParentRef::EntryKeywords {
                                entry: entry.id.clone(),
                            },
                            index,
                            len: entry.keywords.len(),
                        });
                    }
                }
            }
            SectionBody::SkillGroups(groups) => {
                if let Some(index) = groups.iter().position(|g| &g.id == id) {
                    return Some(in_body(NodeKind::SkillGroup, index, groups.len()));
                }
                for group in groups {
                    if let Some(index) = group.skills.iter().position(|s| &s.id == id) {
                        return Some(Place {
                            kind: NodeKind::Skill,
                            parent: ParentRef::GroupSkills {
                                group: group.id.clone(),
                            },
                            index,
                            len: group.skills.len(),
                        });
                    }
                }
            }
            SectionBody::Languages(items) => {
                if let Some(index) = items.iter().position(|i| &i.id == id) {
                    return Some(in_body(NodeKind::LanguageItem, index, items.len()));
                }
            }
            SectionBody::Items(items) => {
                if let Some(index) = items.iter().position(|i| &i.id == id) {
                    return Some(in_body(NodeKind::Item, index, items.len()));
                }
            }
        }
    }
    None
}

/// The node whose list holds `id`: the section of an entry, the entry of a bullet or a keyword,
/// the group of a skill, the contact block of a contact; `None` for a section and for what is
/// not in a list.
pub(crate) fn holder_of(resume: &Resume, id: &NodeId) -> Option<NodeId> {
    match place_of(resume, id)?.parent {
        ParentRef::SectionBody { section } => Some(section),
        ParentRef::EntryBullets { entry } | ParentRef::EntryKeywords { entry } => Some(entry),
        ParentRef::GroupSkills { group } => Some(group),
        ParentRef::Contacts => Some(NodeId::contacts()),
        ParentRef::Sections => None,
    }
}

/// Whether `id` is `outer` or sits inside it.
pub(crate) fn is_within(resume: &Resume, id: &NodeId, outer: &NodeId) -> bool {
    let mut node = Some(id.clone());
    while let Some(current) = node {
        if &current == outer {
            return true;
        }
        node = holder_of(resume, &current);
    }
    false
}

/// The nodes a version would have to show for `id` to be visible, outermost first: the section
/// and the entry around a bullet, the section around an entry or a skill group, the contact
/// block around a contact. Only nodes a version can hide are listed.
pub(crate) fn includable_ancestors(resume: &Resume, id: &NodeId) -> Vec<NodeId> {
    if resume.contacts.iter().any(|c| c.id() == id) {
        return vec![NodeId::contacts()];
    }
    for section in &resume.sections {
        match &section.body {
            SectionBody::Entries(entries) => {
                if entries.iter().any(|e| &e.id == id) {
                    return vec![section.id.clone()];
                }
                if let Some(entry) = entries
                    .iter()
                    .find(|e| e.bullets.iter().any(|b| &b.id == id))
                {
                    return vec![section.id.clone(), entry.id.clone()];
                }
            }
            SectionBody::SkillGroups(groups) if groups.iter().any(|g| &g.id == id) => {
                return vec![section.id.clone()];
            }
            _ => {}
        }
    }
    Vec::new()
}

/// Every node a version can hide, with the contact block: what a blank version excludes.
pub(crate) fn includable_nodes(resume: &Resume) -> Vec<NodeId> {
    let mut nodes: Vec<NodeId> = resume
        .nodes()
        .into_iter()
        .filter(|(_, kind)| kind.is_includable())
        .map(|(id, _)| id)
        .collect();
    nodes.push(NodeId::contacts());
    nodes
}

/// The word for a node kind in labels such as "Move section", in the interface language.
pub(crate) fn noun(kind: NodeKind) -> Cow<'static, str> {
    match kind {
        NodeKind::Resume => tr("resume"),
        NodeKind::Header => tr("header"),
        NodeKind::ContactList => tr("contact block"),
        NodeKind::Contact => tr("contact"),
        NodeKind::Section => tr("section"),
        NodeKind::Entry => tr("entry"),
        NodeKind::Bullet => tr("bullet"),
        NodeKind::Keyword => tr("keyword"),
        NodeKind::SkillGroup => tr("skill group"),
        NodeKind::Skill => tr("skill"),
        NodeKind::LanguageItem => tr("language"),
        NodeKind::Item => tr("item"),
        NodeKind::Version => tr("version"),
    }
}

/// How many nodes the list `parent` holds, or `None` when it does not exist.
pub(crate) fn list_len(resume: &Resume, parent: &ParentRef) -> Option<usize> {
    let entry_of = |id: &NodeId| {
        resume
            .sections
            .iter()
            .filter_map(|s| match &s.body {
                SectionBody::Entries(entries) => Some(entries),
                _ => None,
            })
            .flatten()
            .find(|e| &e.id == id)
    };
    match parent {
        ParentRef::Contacts => Some(resume.contacts.len()),
        ParentRef::Sections => Some(resume.sections.len()),
        ParentRef::SectionBody { section } => {
            let section = resume.sections.iter().find(|s| &s.id == section)?;
            Some(match &section.body {
                SectionBody::Prose(_) => return None,
                SectionBody::Entries(v) => v.len(),
                SectionBody::SkillGroups(v) => v.len(),
                SectionBody::Languages(v) => v.len(),
                SectionBody::Items(v) => v.len(),
            })
        }
        ParentRef::EntryBullets { entry } => entry_of(entry).map(|e| e.bullets.len()),
        ParentRef::EntryKeywords { entry } => entry_of(entry).map(|e| e.keywords.len()),
        ParentRef::GroupSkills { group } => resume
            .sections
            .iter()
            .filter_map(|s| match &s.body {
                SectionBody::SkillGroups(groups) => Some(groups),
                _ => None,
            })
            .flatten()
            .find(|g| &g.id == group)
            .map(|g| g.skills.len()),
    }
}

/// The kind of a node a version can hide, including the contact block.
pub(crate) fn includable_kind(resume: &Resume, id: &NodeId) -> Option<NodeKind> {
    if id.as_str() == rg_model::CONTACTS_ID {
        return Some(NodeKind::ContactList);
    }
    place_of(resume, id)
        .map(|place| place.kind)
        .filter(|kind| kind.is_includable())
}
