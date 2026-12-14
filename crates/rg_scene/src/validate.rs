//! Invariants every laid-out document satisfies.

use std::collections::BTreeSet;

use thiserror::Error;

use crate::Document;
use crate::item::{Item, Stroke};
use crate::structure::{ItemRef, Role};

/// A broken invariant of a [`Document`].
#[derive(Debug, Clone, PartialEq, Error)]
pub enum SceneError {
    /// The root of the structure tree is not a document node.
    #[error("the structure root is {0:?}, not a document")]
    RootNotDocument(Role),
    /// A structure node points at an item that does not exist.
    #[error("the structure points at page {} item {}, which does not exist", .0.page, .0.item)]
    DanglingRef(ItemRef),
    /// An item is referenced by more than one structure node.
    #[error("page {} item {} appears twice in the structure", .0.page, .0.item)]
    DuplicateRef(ItemRef),
    /// A text run is not in the structure, so it would be lost from PDF tags and text export.
    #[error("the text run at page {} item {} is not in the structure", .0.page, .0.item)]
    UntaggedText(ItemRef),
    /// A picture is not in the structure, so the tagged PDF would not describe it.
    #[error("the image at page {} item {} is not in the structure", .0.page, .0.item)]
    UntaggedImage(ItemRef),
    /// A geometric value is not finite or a size is negative.
    #[error("page {} item {} has an invalid geometry", .0.page, .0.item)]
    InvalidGeometry(ItemRef),
    /// A glyph's cluster lies outside its run text or not on a character boundary.
    #[error("page {} item {} has a glyph cluster outside its text", .0.page, .0.item)]
    InvalidCluster(ItemRef),
}

/// Checks the invariants: the structure root is a document, every structure reference points at
/// an existing item exactly once, every text run and picture is in the structure, geometry is
/// finite, a picture has a key, and glyph clusters lie on character boundaries of the run text.
pub fn validate(document: &Document) -> Result<(), SceneError> {
    if document.structure.role != Role::Document {
        return Err(SceneError::RootNotDocument(document.structure.role));
    }
    let mut referenced = BTreeSet::new();
    for item_ref in document.structure.items() {
        if lookup(document, item_ref).is_none() {
            return Err(SceneError::DanglingRef(item_ref));
        }
        if !referenced.insert(item_ref) {
            return Err(SceneError::DuplicateRef(item_ref));
        }
    }
    for (page_index, page) in document.pages.iter().enumerate() {
        for (item_index, item) in page.items.iter().enumerate() {
            let item_ref = ItemRef {
                page: index(page_index),
                item: index(item_index),
            };
            check_item(item, item_ref)?;
            if !referenced.contains(&item_ref) {
                match item {
                    Item::Text(_) => return Err(SceneError::UntaggedText(item_ref)),
                    Item::Image(_) => return Err(SceneError::UntaggedImage(item_ref)),
                    _ => {}
                }
            }
        }
    }
    Ok(())
}

/// The item an [`ItemRef`] points at.
pub(crate) fn lookup(document: &Document, item_ref: ItemRef) -> Option<&Item> {
    document
        .pages
        .get(item_ref.page as usize)?
        .items
        .get(item_ref.item as usize)
}

fn check_item(item: &Item, item_ref: ItemRef) -> Result<(), SceneError> {
    let finite = |values: &[f32]| values.iter().all(|v| v.is_finite());
    let geometry_ok = match item {
        Item::Text(run) => {
            for glyph in &run.glyphs {
                let start = glyph.cluster.start as usize;
                let end = glyph.cluster.end as usize;
                if start > end
                    || end > run.text.len()
                    || !run.text.is_char_boundary(start)
                    || !run.text.is_char_boundary(end)
                {
                    return Err(SceneError::InvalidCluster(item_ref));
                }
            }
            finite(&[
                run.size,
                run.origin.x,
                run.origin.y,
                run.ascent,
                run.descent,
            ]) && run.glyphs.iter().all(|g| finite(&[g.x, g.dy, g.advance]))
        }
        Item::Rect(rect) => {
            rect.rect.is_valid() && finite(&[rect.radius]) && stroke_ok(rect.stroke)
        }
        Item::Line(line) => {
            finite(&[line.from.x, line.from.y, line.to.x, line.to.y])
                && stroke_ok(Some(line.stroke))
        }
        Item::Ellipse(ellipse) => ellipse.rect.is_valid() && stroke_ok(ellipse.stroke),
        Item::Link(link) => link.rect.is_valid(),
        Item::Image(image) => {
            image.rect.is_valid()
                && finite(&[image.radius])
                && image.radius >= 0.0
                && !image.image.is_empty()
        }
    };
    if geometry_ok {
        Ok(())
    } else {
        Err(SceneError::InvalidGeometry(item_ref))
    }
}

/// A dash pattern needs a positive, finite dash and gap, or the stroke would not paint.
fn stroke_ok(stroke: Option<Stroke>) -> bool {
    stroke.is_none_or(|stroke| {
        stroke
            .dash
            .is_none_or(|[on, off]| on.is_finite() && off.is_finite() && on > 0.0 && off > 0.0)
    })
}

fn index(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{Color, Point, Size};
    use crate::item::LineItem;
    use crate::structure::StructNode;
    use crate::{Page, Stroke};

    fn document_with_line(dash: Option<[f32; 2]>) -> Document {
        let line = Item::Line(LineItem {
            from: Point::new(0.0, 0.0),
            to: Point::new(10.0, 0.0),
            stroke: Stroke {
                dash,
                ..Stroke::solid(1.0, Color::BLACK)
            },
        });
        let mut structure = StructNode::new(Role::Document);
        structure.push_node(StructNode::with_items(
            Role::Artifact,
            [ItemRef { page: 0, item: 0 }],
        ));
        Document {
            pages: vec![Page {
                size: Size::A4,
                items: vec![line],
            }],
            structure,
            lang: "en".to_owned(),
            title: String::new(),
            author: String::new(),
        }
    }

    #[test]
    fn a_dash_pattern_needs_a_positive_dash_and_gap() {
        assert_eq!(validate(&document_with_line(None)), Ok(()));
        assert_eq!(validate(&document_with_line(Some([3.0, 2.0]))), Ok(()));
        for bad in [[0.0, 2.0], [3.0, -1.0], [f32::NAN, 2.0]] {
            assert_eq!(
                validate(&document_with_line(Some(bad))),
                Err(SceneError::InvalidGeometry(ItemRef { page: 0, item: 0 }))
            );
        }
    }

    fn document_with_image(radius: f32, tagged: bool) -> Document {
        let image = Item::Image(crate::ImageItem {
            rect: crate::Rect::new(10.0, 10.0, 60.0, 60.0),
            radius,
            image: "photo-0123abcd.jpg".to_owned(),
            alt: "Alex Morgan".to_owned(),
        });
        let mut structure = StructNode::new(Role::Document);
        if tagged {
            structure.push_node(StructNode::with_items(
                Role::Figure,
                [ItemRef { page: 0, item: 0 }],
            ));
        }
        Document {
            pages: vec![Page {
                size: Size::A4,
                items: vec![image],
            }],
            structure,
            lang: "en".to_owned(),
            title: String::new(),
            author: String::new(),
        }
    }

    #[test]
    fn a_picture_is_in_the_structure_and_has_a_radius_that_is_not_negative() {
        let at = ItemRef { page: 0, item: 0 };
        assert_eq!(validate(&document_with_image(30.0, true)), Ok(()));
        assert_eq!(
            validate(&document_with_image(30.0, false)),
            Err(SceneError::UntaggedImage(at))
        );
        assert_eq!(
            validate(&document_with_image(-1.0, true)),
            Err(SceneError::InvalidGeometry(at))
        );
        let mut nameless = document_with_image(0.0, true);
        if let Item::Image(image) = &mut nameless.pages[0].items[0] {
            image.image.clear();
        }
        assert_eq!(validate(&nameless), Err(SceneError::InvalidGeometry(at)));
    }

    #[test]
    fn an_item_named_twice_in_the_structure_is_refused() {
        let mut document = document_with_line(None);
        document.structure.push_node(StructNode::with_items(
            Role::Artifact,
            [ItemRef { page: 0, item: 0 }],
        ));
        assert_eq!(
            validate(&document),
            Err(SceneError::DuplicateRef(ItemRef { page: 0, item: 0 }))
        );
    }
}
