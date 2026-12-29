//! Addresses of text fields.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::error::ParseError;
use crate::id::NodeId;
use crate::node::NodeKind;

/// Which localized text of a node a [`FieldRef`] points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FieldKind {
    /// Header: the person's name.
    Name,
    /// Header: the headline under the name.
    Headline,
    /// Section: the custom title.
    SectionTitle,
    /// Section with a prose body: the text.
    Prose,
    /// Entry: the title.
    Title,
    /// Entry: the organization.
    Organization,
    /// Entry: the place.
    Place,
    /// Entry: the description.
    Description,
    /// Bullet: the text.
    Bullet,
    /// Keyword: the text.
    Keyword,
    /// Skill group: the label.
    GroupLabel,
    /// Skill: the name.
    Skill,
    /// Language item: the language name.
    Language,
    /// Language item: the proficiency level.
    Level,
    /// List item: the text.
    Item,
    /// Location contact: the text.
    Location,
    /// Section: the label printed before the keywords of each entry.
    KeywordsLabel,
}

impl FieldKind {
    const ALL: [(Self, &'static str); 17] = [
        (Self::Name, "name"),
        (Self::Headline, "headline"),
        (Self::SectionTitle, "section_title"),
        (Self::Prose, "prose"),
        (Self::Title, "title"),
        (Self::Organization, "organization"),
        (Self::Place, "place"),
        (Self::Description, "description"),
        (Self::Bullet, "bullet"),
        (Self::Keyword, "keyword"),
        (Self::GroupLabel, "group_label"),
        (Self::Skill, "skill"),
        (Self::Language, "language"),
        (Self::Level, "level"),
        (Self::Item, "item"),
        (Self::Location, "location"),
        (Self::KeywordsLabel, "keywords_label"),
    ];

    /// The `snake_case` name used in the file format.
    pub fn as_str(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(kind, _)| *kind == self)
            .map_or("", |(_, name)| name)
    }

    /// The text fields a node of `kind` has, in the order of the file format.
    pub fn of_node(kind: NodeKind) -> impl Iterator<Item = Self> {
        Self::ALL
            .into_iter()
            .map(|(field, _)| field)
            .filter(move |field| field.node_kind() == kind)
    }

    /// Whether the text may have bold parts and links: the fields that hold sentences. The look
    /// of the others is the theme's.
    pub fn is_styled(self) -> bool {
        matches!(
            self,
            Self::Prose | Self::Description | Self::Bullet | Self::Item
        )
    }

    /// The kind of node that has this field.
    pub fn node_kind(self) -> NodeKind {
        match self {
            Self::Name | Self::Headline => NodeKind::Header,
            Self::SectionTitle | Self::Prose | Self::KeywordsLabel => NodeKind::Section,
            Self::Title | Self::Organization | Self::Place | Self::Description => NodeKind::Entry,
            Self::Bullet => NodeKind::Bullet,
            Self::Keyword => NodeKind::Keyword,
            Self::GroupLabel => NodeKind::SkillGroup,
            Self::Skill => NodeKind::Skill,
            Self::Language | Self::Level => NodeKind::LanguageItem,
            Self::Item => NodeKind::Item,
            Self::Location => NodeKind::Contact,
        }
    }
}

impl FromStr for FieldKind {
    type Err = ParseError;
    fn from_str(s: &str) -> Result<Self, ParseError> {
        Self::ALL
            .iter()
            .find(|(_, name)| *name == s)
            .map(|(kind, _)| *kind)
            .ok_or_else(|| ParseError::FieldRef(s.to_owned()))
    }
}

/// A text field: a node and which of its texts. Written as `<node>.<field>` in files, so it can
/// be a JSON map key.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FieldRef {
    /// The node that holds the text.
    pub node: NodeId,
    /// Which text of the node.
    pub field: FieldKind,
}

impl FieldRef {
    /// A reference to `field` of `node`.
    pub fn new(node: NodeId, field: FieldKind) -> Self {
        Self { node, field }
    }
}

impl fmt::Display for FieldRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.node, self.field.as_str())
    }
}

impl FromStr for FieldRef {
    type Err = ParseError;
    fn from_str(s: &str) -> Result<Self, ParseError> {
        let (node, field) = s
            .split_once('.')
            .ok_or_else(|| ParseError::FieldRef(s.to_owned()))?;
        let node = NodeId::parse(node).map_err(|_| ParseError::FieldRef(s.to_owned()))?;
        let field = field
            .parse()
            .map_err(|_| ParseError::FieldRef(s.to_owned()))?;
        Ok(Self { node, field })
    }
}

impl Serialize for FieldRef {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for FieldRef {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_ref_is_written_as_node_dot_field() {
        let field = FieldRef::new(NodeId::parse("abcdefghij").unwrap(), FieldKind::GroupLabel);
        assert_eq!(field.to_string(), "abcdefghij.group_label");
        assert_eq!(
            serde_json::to_string(&field).unwrap(),
            "\"abcdefghij.group_label\""
        );
    }

    #[test]
    fn every_field_kind_round_trips_through_its_name() {
        for (kind, name) in FieldKind::ALL {
            assert_eq!(kind.as_str(), name);
            assert_eq!(name.parse::<FieldKind>(), Ok(kind));
        }
    }

    #[test]
    fn field_ref_parses_from_a_string_and_a_map_key() {
        let field: FieldRef = "header.headline".parse().unwrap();
        assert_eq!(field, FieldRef::new(NodeId::header(), FieldKind::Headline));
        let map: std::collections::BTreeMap<FieldRef, u8> =
            serde_json::from_str(r#"{"header.name": 1}"#).unwrap();
        assert_eq!(map[&FieldRef::new(NodeId::header(), FieldKind::Name)], 1);
    }

    #[test]
    fn malformed_field_refs_are_rejected() {
        for bad in [
            "",
            "header",
            "header.",
            "header.nope",
            "short.name",
            ".name",
            "header.name.x",
        ] {
            assert!(bad.parse::<FieldRef>().is_err(), "{bad}");
        }
    }
}
