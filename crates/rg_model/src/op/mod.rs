//! Ops: the only way documents change.

mod apply;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub use apply::{apply, apply_all};

use crate::date::DateRange;
use crate::field::FieldRef;
use crate::id::NodeId;
use crate::lang::LangTag;
use crate::node::{NodeData, ParentRef};
use crate::resume::{LinkKind, Photo};
use crate::section::ItemsDisplay;
use crate::styled_text::StyledText;
use crate::version::{Version, VersionPatch};

/// Whose text a `SetText` changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "version", rename_all = "snake_case")]
pub enum TextScope {
    /// The shared text.
    Shared,
    /// The own text of this version.
    Version(NodeId),
}

/// A non-text value of a node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum NodeValue {
    /// Entry: start and end.
    Dates(DateRange),
    /// Entry: the link every language shares.
    EntryLink(Option<String>),
    /// Entry: the own link of one language; `None` gives it the shared link again.
    OwnEntryLink {
        /// The language.
        lang: LangTag,
        /// The link.
        link: Option<String>,
    },
    /// Email contact: the address.
    EmailAddress(String),
    /// Phone contact: the number and region.
    PhoneNumber {
        /// Number in E.164 form.
        number: String,
        /// Region the number is formatted for.
        region: Option<String>,
    },
    /// Link contact: the kind and URL.
    LinkTarget {
        /// What the link is.
        kind: LinkKind,
        /// The URL.
        url: String,
    },
    /// Header: the photo.
    Photo(Option<Photo>),
    /// Section: how the items are shown.
    ItemsDisplay(ItemsDisplay),
    /// Resume: the library title. Set it on the resume's id.
    ResumeName(String),
    /// Resume: the exported languages. Set it on the resume's id.
    ExportedLanguages(BTreeSet<LangTag>),
}

/// A change of the document. Every op validates against the current document, applies, and
/// yields its inverse.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Op {
    /// Sets the text of `field` in `lang`, shared or as a version's own text. `None` removes the
    /// language (shared) or clears the override.
    SetText {
        /// The field.
        field: FieldRef,
        /// The language.
        lang: LangTag,
        /// Shared text or a version's own.
        scope: TextScope,
        /// The new text. Only a field that [may have styles](FieldKind::is_styled) takes them.
        value: Option<StyledText>,
    },
    /// Sets a non-text value.
    SetValue {
        /// The node.
        node: NodeId,
        /// The value.
        value: NodeValue,
    },
    /// Adds a node (with its subtree) to a list.
    Insert {
        /// Where children live.
        parent: ParentRef,
        /// Position in the list.
        index: usize,
        /// The node.
        node: NodeData,
    },
    /// Deletes a node and its children, and every reference to them in versions.
    Remove {
        /// The node.
        node: NodeId,
    },
    /// Moves a node to a position in a list of the same kind. `index` counts the list after the
    /// node has been taken out.
    Move {
        /// The node.
        node: NodeId,
        /// The target list.
        parent: ParentRef,
        /// Position in the target list.
        index: usize,
    },
    /// Hides or shows a node in a version.
    SetIncluded {
        /// The version.
        version: NodeId,
        /// The node.
        node: NodeId,
        /// Whether the node is shown.
        included: bool,
    },
    /// Leaves a node out of a language, in every version, or shows it there again.
    SetShownInLanguage {
        /// The language.
        lang: LangTag,
        /// The node.
        node: NodeId,
        /// Whether the language shows the node.
        shown: bool,
    },
    /// Changes the name, design or job of a version.
    SetVersion {
        /// The version.
        version: NodeId,
        /// The changes.
        patch: VersionPatch,
    },
    /// Adds a version.
    CreateVersion {
        /// The version.
        version: Version,
        /// Position in the list of versions.
        index: usize,
    },
    /// Deletes a version.
    RemoveVersion {
        /// The version.
        version: NodeId,
    },
    /// Moves a version to a position in the list of versions. `index` counts the list after the
    /// version has been taken out.
    MoveVersion {
        /// The version.
        version: NodeId,
        /// Position in the list of versions.
        index: usize,
    },
    /// Adds a language.
    AddLanguage {
        /// The language.
        lang: LangTag,
        /// Position among the other languages; the end when absent.
        index: Option<usize>,
    },
    /// Removes a language and all text written in it.
    RemoveLanguage {
        /// The language.
        lang: LangTag,
    },
    /// Makes another language the primary one; the old primary takes its place in the list.
    SetPrimaryLanguage {
        /// The new primary language.
        lang: LangTag,
    },
    /// Several ops applied as one, all or nothing. Inverses of ops that touch several parts of
    /// the document (removing a node also drops it from versions) are sequences.
    Sequence {
        /// The ops, in order.
        ops: Vec<Op>,
    },
}
