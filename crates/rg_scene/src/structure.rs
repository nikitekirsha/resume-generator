//! The logical structure of a document.
//!
//! The tree gives the reading order and the role of every text run, independent of where the run
//! sits on the page. The PDF writer turns it into tags; plain-text export and the screening check
//! read it in order.

use serde::{Deserialize, Serialize};

/// The role of a structure node, after the PDF standard structure types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// The whole document; the root.
    Document,
    /// A group of related content: the header, one resume section, one entry.
    Section,
    /// The person's name.
    H1,
    /// A section heading.
    H2,
    /// An entry heading (title, organization, dates).
    H3,
    /// A paragraph or a single line of text.
    P,
    /// A list.
    List,
    /// A list item.
    ListItem,
    /// The label of a list item (the bullet).
    Label,
    /// The body of a list item.
    ListBody,
    /// Inline text inside another node, for example one contact on the contacts line.
    Span,
    /// A picture with a meaning of its own, the portrait; its alternative text is the image
    /// item's.
    Figure,
    /// Decoration that carries no content: rules, timeline dots, card fills, separators. Not
    /// read by assistive technology or text extraction.
    Artifact,
}

/// Points at one item of one page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ItemRef {
    /// Page index.
    pub page: u32,
    /// Item index within the page.
    pub item: u32,
}

/// One child of a structure node: an item the node shows, or a nested node.
///
/// Items and nodes are interleaved in reading order, so a node can show its own text, then a
/// child, then more of its own text (an entry heading: title, separator, organization, dates).
/// In JSON a child is `{"item": {"page": 0, "item": 3}}` or `{"node": {...}}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StructChild {
    /// An item of a page.
    Item(ItemRef),
    /// A nested node.
    Node(StructNode),
}

/// A node of the structure tree.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StructNode {
    /// What the node is.
    pub role: Role,
    /// Items and child nodes, in reading order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<StructChild>,
}

impl StructNode {
    /// A node with the given role and nothing in it.
    pub fn new(role: Role) -> Self {
        Self {
            role,
            children: Vec::new(),
        }
    }

    /// A node with the given role that shows `items` directly, in this order.
    #[cfg(test)]
    pub(crate) fn with_items(role: Role, items: impl IntoIterator<Item = ItemRef>) -> Self {
        Self {
            role,
            children: items.into_iter().map(StructChild::Item).collect(),
        }
    }

    /// Appends an item as the last child.
    #[cfg(test)]
    pub(crate) fn push_item(&mut self, item: ItemRef) {
        self.children.push(StructChild::Item(item));
    }

    /// Appends a nested node as the last child.
    pub fn push_node(&mut self, node: StructNode) {
        self.children.push(StructChild::Node(node));
    }

    /// The items this node shows directly (not those of its descendants), in reading order.
    pub fn own_items(&self) -> impl Iterator<Item = ItemRef> + '_ {
        self.children.iter().filter_map(|child| match child {
            StructChild::Item(item) => Some(*item),
            StructChild::Node(_) => None,
        })
    }

    /// The nested nodes, in reading order.
    pub fn child_nodes(&self) -> impl Iterator<Item = &StructNode> {
        self.children.iter().filter_map(|child| match child {
            StructChild::Item(_) => None,
            StructChild::Node(node) => Some(node),
        })
    }

    /// Visits this node and its descendant nodes depth-first, parents before children.
    pub fn walk<'a>(&'a self, visit: &mut impl FnMut(&'a StructNode)) {
        visit(self);
        for node in self.child_nodes() {
            node.walk(visit);
        }
    }

    /// Visits every item of this node and its descendants in reading order, with the node that
    /// shows it directly.
    pub fn walk_items<'a>(&'a self, visit: &mut impl FnMut(&'a StructNode, ItemRef)) {
        for child in &self.children {
            match child {
                StructChild::Item(item) => visit(self, *item),
                StructChild::Node(node) => node.walk_items(visit),
            }
        }
    }

    /// Every item referenced by this node and its descendants, in reading order.
    pub fn items(&self) -> Vec<ItemRef> {
        let mut out = Vec::new();
        self.walk_items(&mut |_, item| out.push(item));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(item: u32) -> ItemRef {
        ItemRef { page: 0, item }
    }

    fn heading() -> StructNode {
        let mut title = StructNode::new(Role::H3);
        title.push_item(at(0));
        title.push_node(StructNode::with_items(Role::Artifact, [at(1)]));
        title.push_item(at(2));
        title.push_node(StructNode::with_items(Role::Span, [at(3), at(4)]));
        title
    }

    #[test]
    fn items_come_in_reading_order_between_the_nodes_that_interleave_them() {
        assert_eq!(heading().items(), [at(0), at(1), at(2), at(3), at(4)]);
    }

    #[test]
    fn own_items_leave_out_the_items_of_nested_nodes() {
        assert_eq!(heading().own_items().collect::<Vec<_>>(), [at(0), at(2)]);
    }

    #[test]
    fn walking_items_names_the_node_that_shows_each() {
        let node = heading();
        let mut seen = Vec::new();
        node.walk_items(&mut |parent, item| seen.push((parent.role, item.item)));
        assert_eq!(
            seen,
            [
                (Role::H3, 0),
                (Role::Artifact, 1),
                (Role::H3, 2),
                (Role::Span, 3),
                (Role::Span, 4)
            ]
        );
    }

    #[test]
    fn a_structure_survives_a_json_round_trip_with_its_interleaving() {
        let node = heading();
        let json = serde_json::to_string(&node).unwrap();
        assert!(
            json.starts_with(r#"{"role":"h3","children":[{"item":{"page":0,"item":0}},{"node":"#)
        );
        assert_eq!(serde_json::from_str::<StructNode>(&json).unwrap(), node);
    }
}
