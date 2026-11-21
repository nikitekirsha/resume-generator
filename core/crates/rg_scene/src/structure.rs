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

/// A node of the structure tree.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StructNode {
    /// What the node is.
    pub role: Role,
    /// The items this node shows directly, in reading order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub content: Vec<ItemRef>,
    /// Child nodes, in reading order. Content items come before children.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<StructNode>,
}

impl StructNode {
    /// A node with the given role and nothing in it.
    pub fn new(role: Role) -> Self {
        Self {
            role,
            content: Vec::new(),
            children: Vec::new(),
        }
    }

    /// Visits this node and its descendants depth-first in reading order.
    pub fn walk<'a>(&'a self, visit: &mut impl FnMut(&'a StructNode)) {
        visit(self);
        for child in &self.children {
            child.walk(visit);
        }
    }

    /// Every item referenced by this node and its descendants, in reading order.
    pub fn items(&self) -> Vec<ItemRef> {
        let mut out = Vec::new();
        self.walk(&mut |node| out.extend_from_slice(&node.content));
        out
    }
}
