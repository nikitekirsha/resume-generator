//! Invariants every laid-out document satisfies.

use std::collections::BTreeSet;

use thiserror::Error;

use crate::Document;
use crate::item::Item;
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
    /// A geometric value is not finite or a size is negative.
    #[error("page {} item {} has an invalid geometry", .0.page, .0.item)]
    InvalidGeometry(ItemRef),
    /// A glyph's cluster lies outside its run text or not on a character boundary.
    #[error("page {} item {} has a glyph cluster outside its text", .0.page, .0.item)]
    InvalidCluster(ItemRef),
}

/// Checks the invariants: the structure root is a document, every structure reference points at
/// an existing item exactly once, every text run is in the structure, geometry is finite and glyph
/// clusters lie on character boundaries of the run text.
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
            if matches!(item, Item::Text(_)) && !referenced.contains(&item_ref) {
                return Err(SceneError::UntaggedText(item_ref));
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
        Item::Rect(rect) => rect.rect.is_valid() && finite(&[rect.radius]),
        Item::Line(line) => finite(&[line.from.x, line.from.y, line.to.x, line.to.y]),
        Item::Ellipse(ellipse) => ellipse.rect.is_valid(),
        Item::Link(link) => link.rect.is_valid(),
    };
    if geometry_ok {
        Ok(())
    } else {
        Err(SceneError::InvalidGeometry(item_ref))
    }
}

fn index(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}
