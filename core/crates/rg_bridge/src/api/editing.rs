//! Views for editing text on the page: hit results, rectangles and fields as the editor needs
//! them. Offsets are UTF-8 byte offsets into the text of the field, as in the scene.

use rg_model::NodeId;
use rg_scene::hit::TextPosition;
use rg_scene::{Rect, SourceTarget, ValueKind};
use rg_session::{BulletPlacement, EditableField};

use super::error::BridgeError;
use super::views::{count, parse_id};

/// The non-text values that appear as text on the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueKindView {
    /// The dates of an entry.
    Dates,
    /// An email contact.
    Email,
    /// A phone contact.
    Phone,
    /// A link.
    Link,
}

/// What a run on the page shows: a text field, or a value edited with a picker.
///
/// A text field has no `value` and `reference` is `<node id>.<field>`; a value has the kind and
/// `reference` is the node id. (A tagged union would need a Dart code generator for no gain.)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextTargetView {
    /// The field reference or the node id.
    pub reference: String,
    /// Which value of the node, or `None` for a text field.
    pub value: Option<ValueKindView>,
}

/// A position in the text of a target, found by clicking the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextHitView {
    /// Zero-based page index.
    pub page: u32,
    /// What was hit.
    pub target: TextTargetView,
    /// Byte offset into the target's text.
    pub offset: u32,
}

/// A rectangle in points from the top-left corner of a page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RectView {
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width; zero for a caret.
    pub width: f32,
    /// Height.
    pub height: f32,
}

/// A rectangle on one page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageRectView {
    /// Zero-based page index.
    pub page: u32,
    /// The rectangle.
    pub rect: RectView,
}

/// A text field as the page shows it and what editing it means.
// The flags are what the interface reads one by one; a state machine would only hide them.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditableFieldView {
    /// The field reference.
    pub field: String,
    /// The text the page shows.
    pub text: String,
    /// The text is the open version's own; edits go to it.
    pub own: bool,
    /// The text is the main language's because the open language has none.
    pub fallback: bool,
    /// The text is generated (a default section title).
    pub generated: bool,
    /// The field may hold line breaks.
    pub multiline: bool,
    /// For a bullet, the id of the bullet above it in the open version.
    pub previous_bullet: Option<String>,
    /// For a bullet, the id of the bullet below it in the open version.
    pub next_bullet: Option<String>,
}

/// Where a new bullet goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BulletPlacementView {
    /// Above the anchor.
    Before,
    /// Below the anchor.
    After,
}

impl From<BulletPlacementView> for BulletPlacement {
    fn from(view: BulletPlacementView) -> Self {
        match view {
            BulletPlacementView::Before => Self::Before,
            BulletPlacementView::After => Self::After,
        }
    }
}

impl From<ValueKind> for ValueKindView {
    fn from(kind: ValueKind) -> Self {
        match kind {
            ValueKind::Dates => Self::Dates,
            ValueKind::Email => Self::Email,
            ValueKind::Phone => Self::Phone,
            ValueKind::Link => Self::Link,
        }
    }
}

impl From<ValueKindView> for ValueKind {
    fn from(view: ValueKindView) -> Self {
        match view {
            ValueKindView::Dates => Self::Dates,
            ValueKindView::Email => Self::Email,
            ValueKindView::Phone => Self::Phone,
            ValueKindView::Link => Self::Link,
        }
    }
}

impl From<SourceTarget> for TextTargetView {
    fn from(target: SourceTarget) -> Self {
        match target {
            SourceTarget::Field { field } => Self {
                reference: field.to_string(),
                value: None,
            },
            SourceTarget::Value { node, value } => Self {
                reference: node.to_string(),
                value: Some(value.into()),
            },
        }
    }
}

impl TextTargetView {
    pub(crate) fn into_target(self) -> Result<SourceTarget, BridgeError> {
        Ok(match self.value {
            None => SourceTarget::Field {
                field: self.reference.parse()?,
            },
            Some(value) => SourceTarget::Value {
                node: parse_node(&self.reference)?,
                value: value.into(),
            },
        })
    }
}

fn parse_node(id: &str) -> Result<NodeId, BridgeError> {
    parse_id(id)
}

impl From<TextPosition> for TextTargetView {
    fn from(position: TextPosition) -> Self {
        position.target.into()
    }
}

impl From<Rect> for RectView {
    fn from(rect: Rect) -> Self {
        Self {
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: rect.height,
        }
    }
}

/// A rectangle found on page `page`.
pub(crate) fn on_page((page, rect): (usize, Rect)) -> PageRectView {
    PageRectView {
        page: count(page),
        rect: rect.into(),
    }
}

impl From<EditableField> for EditableFieldView {
    fn from(field: EditableField) -> Self {
        Self {
            field: field.field.to_string(),
            text: field.text,
            own: field.own,
            fallback: field.fallback,
            generated: field.generated,
            multiline: field.multiline,
            previous_bullet: field.previous_bullet.map(|id| id.to_string()),
            next_bullet: field.next_bullet.map(|id| id.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use rg_model::{FieldKind, FieldRef, NodeId};

    use super::*;

    #[test]
    fn a_field_target_travels_as_its_reference_and_back() {
        let field = FieldRef::new(NodeId::header(), FieldKind::Name);
        let target = SourceTarget::Field { field };
        let view = TextTargetView::from(target.clone());
        assert_eq!(view.reference, "header.name");
        assert_eq!(view.value, None);
        assert_eq!(view.into_target().expect("parses"), target);
    }

    #[test]
    fn a_value_target_keeps_its_node_and_kind() {
        let target = SourceTarget::Value {
            node: NodeId::contacts(),
            value: ValueKind::Phone,
        };
        let view = TextTargetView::from(target.clone());
        assert_eq!(view.into_target().expect("parses"), target);
    }

    #[test]
    fn a_malformed_target_is_an_invalid_argument() {
        let view = TextTargetView {
            reference: "no dot".to_owned(),
            value: None,
        };
        assert!(view.into_target().is_err());
    }
}
