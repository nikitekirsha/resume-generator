//! Mapping between page positions and text positions.
//!
//! Everything is derived from the text runs and their sources, so the screen needs no layout
//! knowledge to place a caret, select text or know what a click hits.

use crate::Document;
use crate::geometry::{Point, Rect};
use crate::item::{Item, SourceTarget, TextRun};

/// A position in the text of a source: a byte offset into the source text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextPosition {
    /// The field or value.
    pub target: SourceTarget,
    /// Byte offset into the source text.
    pub offset: u32,
}

/// The source position under `point` on page `page`, if the point lies on a text run with a
/// source. A point on the left half of a cluster maps before it, on the right half after it.
/// An empty run, the line an empty field keeps while it is edited, takes the whole line to its
/// right, since it has no width of its own to click. A placeholder run, the hint of an empty
/// field, is hit on its own text and maps to the start of the field everywhere.
pub fn hit_test(document: &Document, page: usize, point: Point) -> Option<TextPosition> {
    let page = document.pages.get(page)?;
    page.items.iter().find_map(|item| match item {
        Item::Text(run) if hit_area(run).contains(point) => {
            let source = run.source.as_ref()?;
            let inside = if source.placeholder {
                0
            } else {
                run_offset_at(run, point.x)
            };
            Some(TextPosition {
                target: source.target.clone(),
                offset: source.range.start + inside,
            })
        }
        _ => None,
    })
}

/// Like [`hit_test`], but a point beside the text on the line of a run still counts: it maps
/// to the start of the nearest run on that line when it is to the left of it, and to the end
/// when it is to the right. Clicking next to a line of text puts the caret in that line.
pub fn hit_test_on_line(document: &Document, page: usize, point: Point) -> Option<TextPosition> {
    if let Some(hit) = hit_test(document, page, point) {
        return Some(hit);
    }
    let page = document.pages.get(page)?;
    let gap = |bounds: &Rect| {
        (bounds.x - point.x)
            .max(point.x - (bounds.x + bounds.width))
            .max(0.0)
    };
    page.items
        .iter()
        .filter_map(|item| match item {
            Item::Text(run) if run.source.is_some() => Some(run),
            _ => None,
        })
        .filter(|run| {
            let bounds = run.bounds();
            point.y >= bounds.y && point.y <= bounds.y + bounds.height
        })
        .min_by(|a, b| gap(&a.bounds()).total_cmp(&gap(&b.bounds())))
        .and_then(|run| {
            let source = run.source.as_ref()?;
            let offset = if point.x <= run.bounds().x {
                source.range.start
            } else {
                source.range.end
            };
            Some(TextPosition {
                target: source.target.clone(),
                offset,
            })
        })
}

fn hit_area(run: &TextRun) -> Rect {
    let bounds = run.bounds();
    if run.text.is_empty() {
        Rect::new(bounds.x, bounds.y, f32::MAX / 2.0, bounds.height)
    } else {
        bounds
    }
}

/// The caret rectangle for `position`: page index and a zero-width rectangle spanning the line
/// box. At the boundary between two runs the earlier run wins.
pub fn caret(document: &Document, position: &TextPosition) -> Option<(usize, Rect)> {
    runs_of(document, &position.target).find_map(|(page, run)| {
        let source = run.source.as_ref()?;
        if position.offset < source.range.start || position.offset > source.range.end {
            return None;
        }
        let x = x_at_run_offset(run, position.offset - source.range.start);
        Some((
            page,
            Rect::new(x, run.origin.y - run.ascent, 0.0, run.ascent + run.descent),
        ))
    })
}

/// Selection rectangles for the byte range `start..end` of `target`, one per run it touches.
pub fn selection(
    document: &Document,
    target: &SourceTarget,
    start: u32,
    end: u32,
) -> Vec<(usize, Rect)> {
    runs_of(document, target)
        .filter_map(|(page, run)| {
            let source = run.source.as_ref()?;
            let from = start.max(source.range.start);
            let to = end.min(source.range.end);
            if from >= to {
                return None;
            }
            let left = x_at_run_offset(run, from - source.range.start);
            let right = x_at_run_offset(run, to - source.range.start);
            Some((
                page,
                Rect::new(
                    left,
                    run.origin.y - run.ascent,
                    right - left,
                    run.ascent + run.descent,
                ),
            ))
        })
        .collect()
}

/// Every text run showing `target`, with its page index, in page and painting order.
pub fn runs_of<'a>(
    document: &'a Document,
    target: &'a SourceTarget,
) -> impl Iterator<Item = (usize, &'a TextRun)> + 'a {
    document
        .pages
        .iter()
        .enumerate()
        .flat_map(|(page, p)| p.items.iter().map(move |item| (page, item)))
        .filter_map(move |(page, item)| match item {
            Item::Text(run) if run.source.as_ref().is_some_and(|s| &s.target == target) => {
                Some((page, run))
            }
            _ => None,
        })
}

/// Byte offset into the run text nearest to `x`.
fn run_offset_at(run: &TextRun, x: f32) -> u32 {
    let mut offset = 0;
    for glyph in &run.glyphs {
        let middle = glyph.x + glyph.advance / 2.0;
        if x < middle {
            return glyph.cluster.start;
        }
        offset = glyph.cluster.end;
    }
    offset
}

/// The x of the caret before byte `offset` of the run text.
fn x_at_run_offset(run: &TextRun, offset: u32) -> f32 {
    for glyph in &run.glyphs {
        if offset <= glyph.cluster.start {
            return glyph.x;
        }
        if offset < glyph.cluster.end {
            // Inside a multi-character cluster (a ligature): split its advance evenly.
            return glyph.x
                + glyph.advance
                    * fraction(
                        offset - glyph.cluster.start,
                        glyph.cluster.end - glyph.cluster.start,
                    );
        }
    }
    run.origin.x + run.width()
}

/// `part / whole` for the byte lengths of one cluster, which are a few bytes long.
#[expect(
    clippy::cast_precision_loss,
    reason = "cluster lengths are a few bytes, far below f32 precision"
)]
fn fraction(part: u32, whole: u32) -> f32 {
    part as f32 / whole as f32
}

#[cfg(test)]
mod tests {
    use rg_model::{FieldKind, FieldRef, NodeId};

    use super::*;
    use crate::geometry::{Color, Size};
    use crate::item::{FontId, Glyph, TextSource};
    use crate::structure::{ItemRef, Role, StructNode};
    use crate::{Page, validate};

    fn field() -> SourceTarget {
        SourceTarget::Field {
            field: FieldRef::new(NodeId::header(), FieldKind::Name),
        }
    }

    /// "Alex" at x 100 with 10 pt advances, followed by "Morgan" in a second run on the next
    /// line; both show the name field "Alex Morgan" (the space ends the first run).
    fn document() -> Document {
        let run = |text: &str, x: f32, y: f32, range: std::ops::Range<u32>| TextRun {
            font: FontId::from_raw(0).unwrap(),
            size: 12.0,
            color: Color::BLACK,
            origin: Point::new(x, y),
            ascent: 10.0,
            descent: 3.0,
            text: text.to_owned(),
            glyphs: text
                .char_indices()
                .map(|(i, c)| {
                    let start = u16::try_from(i).unwrap();
                    let end = u16::try_from(i + c.len_utf8()).unwrap();
                    Glyph {
                        id: 1,
                        x: x + 10.0 * f32::from(start),
                        dy: 0.0,
                        advance: 10.0,
                        cluster: u32::from(start)..u32::from(end),
                    }
                })
                .collect(),
            source: Some(TextSource {
                target: field(),
                range,
                generated: false,
                placeholder: false,
            }),
        };
        let mut structure = StructNode::new(Role::Document);
        structure.push_node(StructNode::with_items(
            Role::H1,
            [ItemRef { page: 0, item: 0 }, ItemRef { page: 0, item: 1 }],
        ));
        Document {
            pages: vec![Page {
                size: Size::A4,
                items: vec![
                    Item::Text(run("Alex ", 100.0, 50.0, 0..5)),
                    Item::Text(run("Morgan", 100.0, 70.0, 5..11)),
                ],
            }],
            structure,
            lang: "en".to_owned(),
            title: "Alex Morgan".to_owned(),
            author: "Alex Morgan".to_owned(),
        }
    }

    #[test]
    fn the_fixture_document_is_valid() {
        validate(&document()).unwrap();
    }

    #[test]
    fn a_click_maps_to_the_nearest_character_boundary() {
        let doc = document();
        let at = |x, y| hit_test(&doc, 0, Point::new(x, y)).map(|p| p.offset);
        assert_eq!(at(103.0, 45.0), Some(0));
        assert_eq!(at(107.0, 45.0), Some(1));
        assert_eq!(at(112.0, 70.0), Some(6));
        assert_eq!(at(400.0, 45.0), None);
    }

    #[test]
    fn an_empty_run_is_hit_anywhere_to_the_right_of_its_start() {
        let mut doc = document();
        let Item::Text(run) = &mut doc.pages[0].items[1] else {
            unreachable!()
        };
        run.text.clear();
        run.glyphs.clear();
        run.source.as_mut().unwrap().range = 5..5;
        let at = |x, y| hit_test(&doc, 0, Point::new(x, y)).map(|p| p.offset);
        assert_eq!(at(400.0, 70.0), Some(5));
        assert_eq!(at(99.0, 70.0), None);
    }

    #[test]
    fn a_point_beside_a_line_of_text_maps_to_the_nearest_end_of_it() {
        let doc = document();
        let at = |x, y| hit_test_on_line(&doc, 0, Point::new(x, y)).map(|p| p.offset);
        assert_eq!(at(400.0, 45.0), Some(5), "right of the first line: its end");
        assert_eq!(at(20.0, 45.0), Some(0), "left of the first line: its start");
        assert_eq!(at(400.0, 70.0), Some(11));
        assert_eq!(
            at(103.0, 45.0),
            Some(0),
            "on the text it is the same as a hit"
        );
        assert_eq!(at(400.0, 100.0), None, "between lines nothing is hit");
    }

    #[test]
    fn the_caret_sits_before_the_character_at_the_offset() {
        let doc = document();
        let caret_at = |offset| {
            caret(
                &doc,
                &TextPosition {
                    target: field(),
                    offset,
                },
            )
        };
        assert_eq!(caret_at(1), Some((0, Rect::new(110.0, 40.0, 0.0, 13.0))));
        assert_eq!(caret_at(7), Some((0, Rect::new(120.0, 60.0, 0.0, 13.0))));
        assert_eq!(caret_at(11), Some((0, Rect::new(160.0, 60.0, 0.0, 13.0))));
    }

    #[test]
    fn a_selection_across_lines_has_one_rectangle_per_run() {
        let doc = document();
        let rects = selection(&doc, &field(), 2, 7);
        assert_eq!(
            rects,
            vec![
                (0, Rect::new(120.0, 40.0, 30.0, 13.0)),
                (0, Rect::new(100.0, 60.0, 20.0, 13.0)),
            ]
        );
    }

    #[test]
    fn a_document_survives_a_json_round_trip() {
        let doc = document();
        let json = serde_json::to_string(&doc).unwrap();
        let back: Document = serde_json::from_str(&json).unwrap();
        assert_eq!(back, doc);
    }

    #[test]
    fn untagged_text_is_rejected() {
        let mut doc = document();
        doc.structure.children.clear();
        assert!(validate(&doc).is_err());
    }
}
