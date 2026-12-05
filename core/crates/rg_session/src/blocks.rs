//! Where the blocks of the page are: sections, entries and bullets, so the editor can show
//! what is under the pointer and put its handles and toolbars next to it.

use std::collections::HashMap;

use rg_model::resolve::{ResolvedBody, ResolvedResume, resolve};
use rg_model::{BodyKind, NodeId};
use rg_scene::{Document, Item, Rect, SourceTarget};

use crate::session::Session;

/// What a block is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockKind {
    /// The contact line of the header.
    Contacts,
    /// A section with its title.
    Section,
    /// An entry of a section of entries.
    Entry,
    /// A bullet of an entry.
    Bullet,
}

/// A block on one page. A block that continues on the next page has a block there too.
#[derive(Debug, Clone, PartialEq)]
pub struct PageBlock {
    /// The node: `contacts`, a section, an entry or a bullet.
    pub node: NodeId,
    /// What it is.
    pub kind: BlockKind,
    /// The section the block belongs to (itself for a section; `contacts` for the contacts).
    pub section: NodeId,
    /// For a section, what its body holds.
    pub body: Option<BodyKind>,
    /// Zero-based page index.
    pub page: usize,
    /// The block across the whole width of the text column, in points.
    pub rect: Rect,
}

/// The blocks of the laid-out pages.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PageBlocks {
    /// Outer blocks before the blocks inside them, in reading order.
    pub blocks: Vec<PageBlock>,
    /// The left and right edge of the text column of each page, in points.
    pub columns: Vec<(f32, f32)>,
}

#[derive(Clone)]
struct Place {
    section: NodeId,
    entry: Option<NodeId>,
    bullet: Option<NodeId>,
}

impl Session {
    /// The blocks of the open version's pages, found from where the runs of each node are.
    pub fn page_blocks(&mut self) -> PageBlocks {
        let resolved = resolve(&self.resume, &self.version, &self.lang);
        let places = places(&resolved);
        blocks_of(&self.page().document, &resolved, &places)
    }
}

/// The blocks of a laid-out document with a way to find the block a node belongs to.
pub(crate) struct BlockMap {
    pub(crate) blocks: PageBlocks,
    places: HashMap<NodeId, Place>,
    contacts: Vec<NodeId>,
}

impl BlockMap {
    /// Finds the blocks of `document`, which was laid out from `resolved`.
    pub(crate) fn of(document: &Document, resolved: &ResolvedResume) -> Self {
        let places = places(resolved);
        Self {
            blocks: blocks_of(document, resolved, &places),
            places,
            contacts: resolved.contacts.iter().map(|c| c.id.clone()).collect(),
        }
    }

    /// The innermost block that shows `node`: its bullet, else its entry, else its section; the
    /// contact line for a contact. `None` for what has no block (the name, the headline).
    pub(crate) fn block_of(&self, node: &NodeId) -> Option<NodeId> {
        if self.contacts.contains(node) {
            return Some(NodeId::contacts());
        }
        let place = self.places.get(node)?;
        Some(
            place
                .bullet
                .clone()
                .or_else(|| place.entry.clone())
                .unwrap_or_else(|| place.section.clone()),
        )
    }
}

fn places(resolved: &ResolvedResume) -> HashMap<NodeId, Place> {
    let mut places = HashMap::new();
    for section in &resolved.sections {
        let in_section = |entry: Option<&NodeId>, bullet: Option<&NodeId>| Place {
            section: section.id.clone(),
            entry: entry.cloned(),
            bullet: bullet.cloned(),
        };
        places.insert(section.id.clone(), in_section(None, None));
        match &section.body {
            ResolvedBody::Prose(_) => {}
            ResolvedBody::Entries(entries) => {
                for entry in entries {
                    places.insert(entry.id.clone(), in_section(Some(&entry.id), None));
                    for bullet in &entry.bullets {
                        places.insert(
                            bullet.id.clone(),
                            in_section(Some(&entry.id), Some(&bullet.id)),
                        );
                    }
                    for keyword in &entry.keywords {
                        places.insert(keyword.id.clone(), in_section(Some(&entry.id), None));
                    }
                }
            }
            ResolvedBody::SkillGroups(groups) => {
                for group in groups {
                    places.insert(group.id.clone(), in_section(None, None));
                    for skill in &group.skills {
                        places.insert(skill.id.clone(), in_section(None, None));
                    }
                }
            }
            ResolvedBody::Languages(items) => {
                for item in items {
                    places.insert(item.id.clone(), in_section(None, None));
                }
            }
            ResolvedBody::Items(items) => {
                for item in items {
                    places.insert(item.id.clone(), in_section(None, None));
                }
            }
        }
    }
    places
}

fn node_of(target: &SourceTarget) -> &NodeId {
    match target {
        SourceTarget::Field { field } => &field.node,
        SourceTarget::Value { node, .. } => node,
    }
}

fn union(into: &mut Rect, other: Rect) {
    let right = into.right().max(other.right());
    let bottom = into.bottom().max(other.bottom());
    into.x = into.x.min(other.x);
    into.y = into.y.min(other.y);
    into.width = right - into.x;
    into.height = bottom - into.y;
}

fn blocks_of(
    document: &Document,
    resolved: &ResolvedResume,
    places: &HashMap<NodeId, Place>,
) -> PageBlocks {
    let contacts = NodeId::contacts();
    let mut columns = Vec::new();
    // (page, node, kind, section) in first-seen order, with the rectangle around its runs.
    let mut found: Vec<(usize, NodeId, BlockKind, NodeId, Rect)> = Vec::new();
    let mut index: HashMap<(usize, NodeId), usize> = HashMap::new();
    let mut add = |page: usize, node: &NodeId, kind: BlockKind, section: &NodeId, rect: Rect| {
        if let Some(&at) = index.get(&(page, node.clone())) {
            union(&mut found[at].4, rect);
        } else {
            index.insert((page, node.clone()), found.len());
            found.push((page, node.clone(), kind, section.clone(), rect));
        }
    };
    for (page_index, page) in document.pages.iter().enumerate() {
        let (mut left, mut right) = (f32::MAX, f32::MIN);
        for item in &page.items {
            match item {
                Item::Text(run) => {
                    let bounds = run.bounds();
                    left = left.min(bounds.x);
                    right = right.max(bounds.right());
                    let Some(source) = &run.source else { continue };
                    let node = node_of(&source.target);
                    // The hint of an empty contact line names the contact block itself.
                    if node == &contacts
                        || resolved.contacts.iter().any(|contact| &contact.id == node)
                    {
                        add(
                            page_index,
                            &contacts,
                            BlockKind::Contacts,
                            &contacts,
                            bounds,
                        );
                        continue;
                    }
                    if let Some(place) = places.get(node) {
                        add(
                            page_index,
                            &place.section,
                            BlockKind::Section,
                            &place.section,
                            bounds,
                        );
                        if let Some(entry) = &place.entry {
                            add(page_index, entry, BlockKind::Entry, &place.section, bounds);
                        }
                        if let Some(bullet) = &place.bullet {
                            add(
                                page_index,
                                bullet,
                                BlockKind::Bullet,
                                &place.section,
                                bounds,
                            );
                        }
                    }
                }
                Item::Line(line) => {
                    left = left.min(line.from.x.min(line.to.x));
                    right = right.max(line.from.x.max(line.to.x));
                }
                _ => {}
            }
        }
        columns.push(if left < right {
            (left, right)
        } else {
            (0.0, 0.0)
        });
    }
    let bodies: HashMap<&NodeId, BodyKind> = resolved
        .sections
        .iter()
        .map(|section| (&section.id, body_kind(&section.body)))
        .collect();
    let blocks = found
        .into_iter()
        .map(|(page, node, kind, section, rect)| {
            let (left, right) = columns[page];
            PageBlock {
                body: (kind == BlockKind::Section)
                    .then(|| bodies.get(&node).copied())
                    .flatten(),
                rect: Rect::new(left, rect.y, right - left, rect.height),
                node,
                kind,
                section,
                page,
            }
        })
        .collect();
    PageBlocks { blocks, columns }
}

fn body_kind(body: &ResolvedBody) -> BodyKind {
    match body {
        ResolvedBody::Prose(_) => BodyKind::Prose,
        ResolvedBody::Entries(_) => BodyKind::Entries,
        ResolvedBody::SkillGroups(_) => BodyKind::SkillGroups,
        ResolvedBody::Languages(_) => BodyKind::Languages,
        ResolvedBody::Items(_) => BodyKind::Items,
    }
}
