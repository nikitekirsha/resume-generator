//! Where the blocks of the page are: sections, entries and bullets, so the editor can show
//! what is under the pointer and put its handles and toolbars next to it.

use std::collections::HashMap;

use rg_layout::Layout;
use rg_model::resolve::{ResolvedBody, ResolvedResume, resolve};
use rg_model::{BodyKind, FieldRef, NodeId};
use rg_scene::{Document, Item, Point, Rect, SourceTarget};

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
        let layout = self.page();
        blocks_of(
            &layout.document,
            layout.report.text_column,
            &resolved,
            &places,
        )
    }

    /// Where `node` shows first, to point it out on the page: the block it belongs to, else
    /// the lines of its texts (the name, the headline). `None` when the page does not show it.
    pub fn place_on_page(&mut self, node: &NodeId) -> Option<(usize, Rect)> {
        let resolved = resolve(&self.resume, &self.version, &self.lang);
        let map = BlockMap::of(self.page(), &resolved);
        map.rects_of(node, None).into_iter().next()
    }
}

/// The blocks of a laid-out document with a way to find the block a node belongs to.
pub(crate) struct BlockMap {
    pub(crate) blocks: PageBlocks,
    places: HashMap<NodeId, Place>,
    contacts: Vec<NodeId>,
    /// The lines of the fields outside every block (the header's name and headline), per page.
    outside: Vec<(usize, FieldRef, Rect)>,
}

impl BlockMap {
    /// Finds the blocks of `layout`, which was laid out from `resolved`.
    pub(crate) fn of(layout: &Layout, resolved: &ResolvedResume) -> Self {
        let places = places(resolved);
        let contacts: Vec<NodeId> = resolved.contacts.iter().map(|c| c.id.clone()).collect();
        let document = &layout.document;
        let blocks = blocks_of(document, layout.report.text_column, resolved, &places);
        let mut outside: Vec<(usize, FieldRef, Rect)> = Vec::new();
        for (page, items) in document.pages.iter().enumerate() {
            for item in &items.items {
                let Item::Text(run) = item else { continue };
                let Some(SourceTarget::Field { field }) = run.source.as_ref().map(|s| &s.target)
                else {
                    continue;
                };
                if places.contains_key(&field.node)
                    || contacts.contains(&field.node)
                    || field.node == NodeId::contacts()
                {
                    continue;
                }
                match outside
                    .iter_mut()
                    .find(|(on, known, _)| *on == page && known == field)
                {
                    Some((_, _, rect)) => union(rect, run.bounds()),
                    None => outside.push((page, field.clone(), run.bounds())),
                }
            }
        }
        Self {
            blocks,
            places,
            contacts,
            outside,
        }
    }

    /// Where a change to `field` of `node` shows across the text column, per page: the blocks
    /// of [`Self::block_of`], else the lines of `field` (of any field of `node` when `None`) for
    /// what has no block. Empty when it is not on the page.
    pub(crate) fn rects_of(&self, node: &NodeId, field: Option<&FieldRef>) -> Vec<(usize, Rect)> {
        if let Some(block) = self.block_of(node) {
            return self
                .blocks
                .blocks
                .iter()
                .filter(|b| b.node == block)
                .map(|b| (b.page, b.rect))
                .collect();
        }
        let mut lines: Vec<(usize, Rect)> = Vec::new();
        for (page, known, rect) in &self.outside {
            if &known.node != node || field.is_some_and(|field| field != known) {
                continue;
            }
            match lines.iter_mut().find(|(on, _)| on == page) {
                Some((_, into)) => union(into, *rect),
                None => lines.push((*page, *rect)),
            }
        }
        for (page, rect) in &mut lines {
            let (left, right) = self.blocks.columns[*page];
            *rect = Rect::new(left, rect.y, right - left, rect.height);
        }
        lines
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

/// Grows `into` to cover `other` too.
pub(crate) fn union(into: &mut Rect, other: Rect) {
    let right = into.right().max(other.right());
    let bottom = into.bottom().max(other.bottom());
    into.x = into.x.min(other.x);
    into.y = into.y.min(other.y);
    into.width = right - into.x;
    into.height = bottom - into.y;
}

fn blocks_of(
    document: &Document,
    column: (f32, f32),
    resolved: &ResolvedResume,
    places: &HashMap<NodeId, Place>,
) -> PageBlocks {
    let contacts = NodeId::contacts();
    let columns = vec![column; document.pages.len()];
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
        for item in &page.items {
            if let Item::Text(run) = item {
                let bounds = run.bounds();
                {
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
            }
        }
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

/// Where a dragged block lands: in front of a sibling, or after the last one.
#[derive(Debug, Clone, PartialEq)]
pub struct DropPlace {
    /// The sibling the block goes in front of; `None` puts it at the end of its list.
    pub before: Option<NodeId>,
    /// The page the drop line is on.
    pub page: usize,
    /// The drop line: the top edge of `before`, or the bottom edge of the last sibling, across
    /// the column; its height is zero.
    pub line: Rect,
}

impl PageBlock {
    /// How deep the block sits: a section, then an entry or the contact line, then a bullet.
    fn depth(&self) -> u8 {
        match self.kind {
            BlockKind::Section => 0,
            BlockKind::Contacts | BlockKind::Entry => 1,
            BlockKind::Bullet => 2,
        }
    }

    /// Whether `point` of page `page` is over the block or up to `reach` points left of it,
    /// where its handle is.
    fn holds(&self, page: usize, point: Point, reach: f32) -> bool {
        let rect = &self.rect;
        self.page == page
            && point.x >= rect.x - reach
            && point.x <= rect.right()
            && point.y >= rect.y
            && point.y <= rect.bottom()
    }
}

impl PageBlocks {
    /// The innermost block under `point` of page `page`; `reach` points left of the column
    /// still count, as the room of the block's handle.
    pub fn at(&self, page: usize, point: Point, reach: f32) -> Option<&PageBlock> {
        self.blocks
            .iter()
            .filter(|block| block.holds(page, point, reach))
            .fold(None, |found: Option<&PageBlock>, block| match found {
                Some(found) if found.depth() > block.depth() => Some(found),
                _ => Some(block),
            })
    }

    /// The block of `node` on the first page it is on.
    pub fn of(&self, node: &NodeId) -> Option<&PageBlock> {
        self.blocks.iter().find(|block| &block.node == node)
    }

    /// The block of `node` on page `page`.
    pub fn on_page(&self, node: &NodeId, page: usize) -> Option<&PageBlock> {
        self.blocks
            .iter()
            .find(|block| &block.node == node && block.page == page)
    }

    /// The entry that holds the bullet `bullet`, on the bullet's page.
    pub fn entry_of(&self, bullet: &PageBlock) -> Option<&PageBlock> {
        let middle = Point::new(
            bullet.rect.x + bullet.rect.width / 2.,
            bullet.rect.y + bullet.rect.height / 2.,
        );
        self.blocks.iter().find(|block| {
            block.kind == BlockKind::Entry
                && block.page == bullet.page
                && block.section == bullet.section
                && block.rect.contains(middle)
        })
    }

    /// The block the toolbar acts on while `block` is under the pointer: a bullet's entry (its
    /// section when it has none), the block itself otherwise. The contact line has no toolbar.
    pub fn target_of(&self, block: &PageBlock) -> Option<&PageBlock> {
        match block.kind {
            BlockKind::Bullet => self
                .entry_of(block)
                .or_else(|| self.on_page(&block.section, block.page)),
            BlockKind::Contacts => None,
            BlockKind::Section | BlockKind::Entry => {
                self.blocks.iter().find(|candidate| *candidate == block)
            }
        }
    }

    /// Whether `outer` is the entry or the section that `inner` sits in, on the same page.
    pub fn surrounds(&self, outer: &PageBlock, inner: &PageBlock) -> bool {
        if outer.page != inner.page || outer.node == inner.node {
            return false;
        }
        match outer.kind {
            BlockKind::Section => inner.section == outer.node,
            BlockKind::Entry => {
                inner.kind == BlockKind::Bullet
                    && self
                        .entry_of(inner)
                        .is_some_and(|entry| entry.node == outer.node)
            }
            BlockKind::Contacts | BlockKind::Bullet => false,
        }
    }

    /// The blocks in the same list as `block`: the sections, the entries of its section or the
    /// bullets of its entry; one per node, in reading order.
    pub fn siblings(&self, block: &PageBlock) -> Vec<&PageBlock> {
        let entry = (block.kind == BlockKind::Bullet)
            .then(|| self.entry_of(block).map(|entry| entry.node.clone()))
            .flatten();
        let mut seen: Vec<&NodeId> = Vec::new();
        self.blocks
            .iter()
            .filter(|other| {
                other.kind == block.kind
                    && (block.kind == BlockKind::Section || other.section == block.section)
                    && entry.as_ref().is_none_or(|entry| {
                        self.entry_of(other)
                            .is_some_and(|holder| &holder.node == entry)
                    })
            })
            .filter(|other| {
                let new = !seen.contains(&&other.node);
                if new {
                    seen.push(&other.node);
                }
                new
            })
            .collect()
    }

    /// Where `dragged` lands when the pointer is at height `y` of page `page`: in front of the
    /// first sibling whose middle is below the pointer, else after the last one. `None` when it
    /// has no siblings.
    pub fn drop_place(&self, dragged: &PageBlock, page: usize, y: f32) -> Option<DropPlace> {
        let siblings: Vec<&PageBlock> = self
            .siblings(dragged)
            .into_iter()
            .filter(|block| block.node != dragged.node)
            .collect();
        let below = siblings.iter().find(|sibling| {
            sibling.page > page
                || (sibling.page == page && sibling.rect.y + sibling.rect.height / 2. > y)
        });
        if let Some(before) = below {
            let rect = before.rect;
            return Some(DropPlace {
                before: Some(before.node.clone()),
                page: before.page,
                line: Rect::new(rect.x, rect.y, rect.width, 0.),
            });
        }
        let last = siblings.last()?;
        let rect = last.rect;
        Some(DropPlace {
            before: None,
            page: last.page,
            line: Rect::new(rect.x, rect.bottom(), rect.width, 0.),
        })
    }
}
