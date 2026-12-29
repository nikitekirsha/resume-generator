//! The structure tree as PDF tags.

use std::collections::{HashMap, HashSet};
use std::num::NonZeroU16;

use krilla::tagging::{Identifier, ListNumbering, Node, Tag, TagGroup, TagKind, TagTree};
use rg_scene::{Document, Item, ItemRef, Role, StructChild, StructNode};

use crate::text::node_text;

/// Builds the tag tree in structure order. Artifact nodes are left out; their content was drawn
/// as artifacts and has no identifier.
pub(super) fn tag_tree(document: &Document, identifiers: &HashMap<ItemRef, Identifier>) -> TagTree {
    let mut tree = TagTree::new().with_lang(Some(document.lang.clone()));
    for node in nodes(document, &document.structure, identifiers) {
        tree.push(node);
    }
    // Links the structure does not mention still need a place in the tree; they go last.
    let mentioned: HashSet<ItemRef> = document.structure.items().into_iter().collect();
    for (page_index, page) in document.pages.iter().enumerate() {
        for (item_index, item) in page.items.iter().enumerate() {
            let item_ref = ItemRef {
                page: u32::try_from(page_index).unwrap_or(u32::MAX),
                item: u32::try_from(item_index).unwrap_or(u32::MAX),
            };
            if let (Item::Link(_), false, Some(annotation)) = (
                item,
                mentioned.contains(&item_ref),
                identifiers.get(&item_ref),
            ) {
                let mut group = TagGroup::new(Tag::Link);
                group.push(*annotation);
                tree.push(group);
            }
        }
    }
    tree
}

/// The tag-tree nodes for one structure node: for the document root and for roles that have no
/// tag of their own, the content and children are returned directly. Items and child nodes keep
/// their reading order.
fn nodes(
    document: &Document,
    node: &StructNode,
    identifiers: &HashMap<ItemRef, Identifier>,
) -> Vec<Node> {
    if node.role == Role::Artifact {
        return Vec::new();
    }
    let mut direct = Direct::new(document, node, identifiers);
    let mut children = Vec::new();
    for child in &node.children {
        match child {
            StructChild::Item(item_ref) => children.extend(direct.leaf(*item_ref)),
            StructChild::Node(child) => children.extend(nodes(document, child, identifiers)),
        }
    }
    match kind(document, node) {
        Some(kind) if !children.is_empty() => {
            vec![Node::Group(TagGroup::with_children(kind, children))]
        }
        Some(_) => Vec::new(),
        None => children,
    }
}

/// The items a node shows directly, turned into leaves. A link annotation and the text runs it
/// covers form one `Link` group, at the place of the first covered run, so assistive technology
/// reads the text as a link; a link that covers no run of the node is a group of its own.
struct Direct<'a> {
    document: &'a Document,
    identifiers: &'a HashMap<ItemRef, Identifier>,
    items: Vec<ItemRef>,
    links: Vec<(ItemRef, rg_scene::Rect)>,
    emitted: Vec<bool>,
}

impl<'a> Direct<'a> {
    fn new(
        document: &'a Document,
        node: &StructNode,
        identifiers: &'a HashMap<ItemRef, Identifier>,
    ) -> Self {
        let items: Vec<ItemRef> = node.own_items().collect();
        let links: Vec<(ItemRef, rg_scene::Rect)> = items
            .iter()
            .filter_map(|r| match item(document, *r)? {
                Item::Link(link) => Some((*r, link.rect)),
                _ => None,
            })
            .collect();
        Self {
            document,
            identifiers,
            items,
            emitted: vec![false; links.len()],
            links,
        }
    }

    /// The link that covers the text run, if any. The middle of the run decides: the runs and
    /// lines around a link touch its edges.
    fn covering(&self, run: ItemRef) -> Option<usize> {
        let Some(Item::Text(text)) = item(self.document, run) else {
            return None;
        };
        self.links
            .iter()
            .position(|(_, rect)| rect.contains(middle(&text.bounds())))
    }

    /// The leaves for one item: its own, or the `Link` group it belongs to the first time that
    /// group is met.
    fn leaf(&mut self, item_ref: ItemRef) -> Vec<Node> {
        let link = match item(self.document, item_ref) {
            Some(Item::Link(_)) => self.links.iter().position(|(r, _)| *r == item_ref),
            Some(Item::Text(_)) => self.covering(item_ref),
            _ => None,
        };
        match link {
            Some(index) if self.emitted[index] => Vec::new(),
            Some(index) => {
                self.emitted[index] = true;
                self.link_group(index)
            }
            None => self
                .identifiers
                .get(&item_ref)
                .map(|id| Node::Leaf(*id))
                .into_iter()
                .collect(),
        }
    }

    fn link_group(&self, index: usize) -> Vec<Node> {
        let covered = self
            .items
            .iter()
            .filter(|run| self.covering(**run) == Some(index))
            .filter_map(|run| self.identifiers.get(run))
            .map(|identifier| Node::Leaf(*identifier));
        // Without annotations (links switched off) the covered runs are plain content.
        match self.identifiers.get(&self.links[index].0) {
            Some(annotation) => {
                let mut group = TagGroup::new(Tag::Link);
                group.push(*annotation);
                for leaf in covered {
                    group.push(leaf);
                }
                vec![Node::Group(group)]
            }
            None => covered.collect(),
        }
    }
}

fn item(document: &Document, item_ref: ItemRef) -> Option<&Item> {
    document
        .pages
        .get(item_ref.page as usize)?
        .items
        .get(item_ref.item as usize)
}

fn middle(rect: &rg_scene::Rect) -> rg_scene::Point {
    rg_scene::Point::new(rect.x + rect.width / 2.0, rect.y + rect.height / 2.0)
}

fn kind(document: &Document, node: &StructNode) -> Option<TagKind> {
    Some(match node.role {
        Role::Document | Role::Artifact => return None,
        Role::Section => Tag::Section.into(),
        Role::H1 => heading(document, node, 1),
        Role::H2 => heading(document, node, 2),
        Role::H3 => heading(document, node, 3),
        Role::P => Tag::P.into(),
        Role::List => Tag::L(ListNumbering::None).into(),
        Role::ListItem => Tag::LI.into(),
        Role::Label => Tag::Lbl.into(),
        Role::ListBody => Tag::LBody.into(),
        Role::Span => Tag::Span.into(),
        Role::Figure => Tag::Figure(Some(figure_text(document, node))).into(),
    })
}

/// The alternative text of a figure: that of the pictures it shows.
fn figure_text(document: &Document, node: &StructNode) -> String {
    node.own_items()
        .filter_map(|item_ref| match item(document, item_ref)? {
            Item::Image(image) => Some(image.alt.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A heading tag; its title is the heading text, which accessibility checkers ask for.
fn heading(document: &Document, node: &StructNode, level: u16) -> TagKind {
    let level = NonZeroU16::new(level).unwrap_or(NonZeroU16::MIN);
    TagKind::Hn(Tag::Hn(level, Some(node_text(document, node))))
}
