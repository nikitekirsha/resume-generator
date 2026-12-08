//! Bookmarks from the headings of the structure tree.

use krilla::destination::XyzDestination;
use krilla::geom::Point;
use krilla::outline::{Outline, OutlineNode};
use rg_scene::{Document, Item, ItemRef, Role, StructNode};

use crate::text::node_text;

/// One bookmark per H1 and H2 heading in reading order; H2 headings nest under the H1 before
/// them. Bookmarks help people navigate the PDF and are required for PDF/UA.
pub(super) fn outline(document: &Document) -> Outline {
    let mut headings = Vec::new();
    collect(document, &document.structure, &mut headings);
    let mut outline = Outline::new();
    let mut open: Option<OutlineNode> = None;
    for (role, node) in headings {
        match role {
            Role::H1 => {
                if let Some(done) = open.take() {
                    outline.push_child(done);
                }
                open = Some(node);
            }
            _ => match open.as_mut() {
                Some(parent) => parent.push_child(node),
                None => outline.push_child(node),
            },
        }
    }
    if let Some(done) = open {
        outline.push_child(done);
    }
    outline
}

fn collect(document: &Document, node: &StructNode, out: &mut Vec<(Role, OutlineNode)>) {
    if node.role == Role::Artifact {
        return;
    }
    if matches!(node.role, Role::H1 | Role::H2) {
        let text = node_text(document, node);
        if let Some(destination) = destination(document, node).filter(|_| !text.is_empty()) {
            out.push((node.role, OutlineNode::new(text, destination)));
        }
        return;
    }
    for child in node.child_nodes() {
        collect(document, child, out);
    }
}

/// The top-left of the first text run of the heading.
fn destination(document: &Document, node: &StructNode) -> Option<XyzDestination> {
    let first: ItemRef = node
        .items()
        .into_iter()
        .find(|item_ref| matches!(item(document, *item_ref), Some(Item::Text(_))))?;
    let Some(Item::Text(run)) = item(document, first) else {
        return None;
    };
    Some(XyzDestination::new(
        first.page as usize,
        Point::from_xy(run.origin.x, run.origin.y - run.ascent),
    ))
}

fn item(document: &Document, item_ref: ItemRef) -> Option<&Item> {
    document
        .pages
        .get(item_ref.page as usize)?
        .items
        .get(item_ref.item as usize)
}
