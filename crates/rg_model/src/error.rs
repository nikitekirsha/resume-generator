//! Error types of the model.

use crate::field::FieldRef;
use crate::id::NodeId;
use crate::lang::LangTag;
use crate::node::NodeKind;

/// A string that is not a valid id, language tag, field reference or date.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    /// The node id is neither a well-known id nor 10 characters of the id alphabet.
    #[error("invalid node id {0:?}")]
    NodeId(String),
    /// The language tag is not a lowercase language with an optional region.
    #[error("invalid language tag {0:?}")]
    LangTag(String),
    /// The field reference is not of the form `<node>.<field>`.
    #[error("invalid field reference {0:?}")]
    FieldRef(String),
    /// The input is empty.
    #[error("the date is empty")]
    EmptyDate,
    /// The input matches none of the accepted date forms.
    #[error("{0:?} is not a date")]
    UnrecognizedDate(String),
    /// The month is not between 1 and 12 or not a month name.
    #[error("{0:?} is not a month")]
    InvalidMonth(String),
    /// The year is outside 1900..=2100.
    #[error("{0:?} is not a year between 1900 and 2100")]
    InvalidYear(String),
}

/// Why an op could not be applied. The document is unchanged when `apply` returns one.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum OpError {
    /// No node has this id.
    #[error("unknown node {0}")]
    UnknownNode(NodeId),
    /// No version has this id.
    #[error("unknown version {0}")]
    UnknownVersion(NodeId),
    /// The node has no such text field.
    #[error("{0} is not a text field of that node")]
    FieldMismatch(FieldRef),
    /// The text has bold parts or links and the field takes none.
    #[error("{0} takes no bold text and no links")]
    PlainField(FieldRef),
    /// The value does not fit the node it is set on.
    #[error("that value cannot be set on a {0}")]
    ValueMismatch(&'static str),
    /// The parent does not hold children of this kind.
    #[error("a {child} cannot be placed there")]
    ParentMismatch {
        /// Kind of the node that was offered.
        child: &'static str,
    },
    /// The node kind cannot be inserted, removed or moved as a node.
    #[error("a {0:?} cannot be removed or moved")]
    NotMovable(NodeKind),
    /// The node kind cannot be hidden in a version.
    #[error("a {0:?} cannot be hidden in a version")]
    NotIncludable(NodeKind),
    /// The index is past the end of the list.
    #[error("index {index} is out of range for a list of {len}")]
    IndexOutOfRange {
        /// Requested index.
        index: usize,
        /// Length of the list the node would go into.
        len: usize,
    },
    /// A node with this id already exists, or the new nodes repeat an id.
    #[error("id {0} is already used")]
    DuplicateId(NodeId),
    /// The language is not one of the resume's languages.
    #[error("language {0} is not a language of the resume")]
    UnknownLanguage(LangTag),
    /// The language is already one of the resume's languages.
    #[error("language {0} is already a language of the resume")]
    LanguageExists(LangTag),
    /// The primary language cannot be removed.
    #[error("the primary language {0} cannot be removed")]
    PrimaryLanguage(LangTag),
    /// The section body does not match the section kind.
    #[error("a section of that kind cannot hold that body")]
    BodyMismatch,
    /// The value is not storable.
    #[error("invalid value: {0}")]
    InvalidValue(String),
}
