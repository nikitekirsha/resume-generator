//! Mapping between page positions and text positions.
//!
//! Everything is derived from the text runs and their sources, so the screen needs no layout
//! knowledge to place a caret, select text or know what a click hits.

use crate::Document;
use crate::geometry::{Point, Rect};
use crate::item::{ImageItem, Item, SourceTarget, TextRun};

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

/// The picture under `point` on page `page`, the topmost when pictures overlap. A click on the
/// portrait selects it rather than placing a caret.
pub fn image_at(document: &Document, page: usize, point: Point) -> Option<&ImageItem> {
    document
        .pages
        .get(page)?
        .items
        .iter()
        .rev()
        .find_map(|item| match item {
            Item::Image(image) if image.rect.contains(point) => Some(image),
            _ => None,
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
/// box. At the boundary between two runs the earlier run wins, unless it ends with a line break:
/// the position after a break is at the start of the next line.
pub fn caret(document: &Document, position: &TextPosition) -> Option<(usize, Rect)> {
    let mut after_break = None;
    for (page, run) in runs_of(document, &position.target) {
        let Some(source) = run.source.as_ref() else {
            continue;
        };
        if position.offset < source.range.start || position.offset > source.range.end {
            continue;
        }
        let x = x_at_run_offset(run, position.offset - source.range.start);
        let rect = Rect::new(x, run.origin.y - run.ascent, 0.0, run.ascent + run.descent);
        let breaks_here = position.offset == source.range.end
            && source.range.start < source.range.end
            && run.text.ends_with('\n');
        if !breaks_here {
            return Some((page, rect));
        }
        after_break.get_or_insert((page, rect));
    }
    after_break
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

/// The lines of `target`: one rectangle per run that shows it, with its page index, in page
/// and painting order.
pub fn lines(document: &Document, target: &SourceTarget) -> Vec<(usize, Rect)> {
    runs_of(document, target)
        .map(|(page, run)| (page, run.bounds()))
        .collect()
}

/// The position in `target` nearest to `point` on page `page`: the position under it; beside
/// a line, the nearest end of that line; above the first line or on an earlier page, the
/// start; below the last line or on a later page, the end. `None` when the page does not show
/// `target`, or when the point lies between two of its lines.
pub fn offset_near(
    document: &Document,
    target: &SourceTarget,
    page: usize,
    point: Point,
) -> Option<u32> {
    if let Some(hit) = hit_test(document, page, point)
        && &hit.target == target
    {
        return Some(hit.offset);
    }
    let runs: Vec<(usize, &TextRun)> = runs_of(document, target).collect();
    let (start, end) = field_ends(&runs)?;
    let gap = |(on, run): &(usize, &TextRun)| {
        if *on != page {
            return f32::INFINITY;
        }
        let bounds = run.bounds();
        (bounds.y - point.y).max(point.y - bounds.bottom()).max(0.0)
    };
    let (nearest_page, nearest) = *runs.iter().min_by(|a, b| gap(a).total_cmp(&gap(b)))?;
    if nearest_page != page {
        let before = runs.first().is_some_and(|(first, _)| page < *first);
        return Some(if before { start } else { end });
    }
    let on_page = || {
        runs.iter()
            .filter(|(on, _)| *on == page)
            .map(|(_, run)| run)
    };
    if on_page().all(|run| point.y < run.bounds().y) {
        return Some(start);
    }
    if on_page().all(|run| point.y > run.bounds().bottom()) {
        return Some(end);
    }
    let bounds = nearest.bounds();
    let x = point.x.clamp(bounds.x + INSET, bounds.right() - INSET);
    let source = nearest.source.as_ref()?;
    Some(source.range.start + run_offset_at(nearest, x))
}

/// The start (`end` false) or the end of the line of `target` that holds `offset`; `None`
/// when the page does not show that position.
pub fn line_edge(
    document: &Document,
    target: &SourceTarget,
    offset: u32,
    end: bool,
) -> Option<u32> {
    let position = TextPosition {
        target: target.clone(),
        offset,
    };
    let (page, caret) = caret(document, &position)?;
    let middle = caret.y + caret.height / 2.0;
    runs_of(document, target)
        .filter(|(on, run)| {
            let bounds = run.bounds();
            *on == page && middle >= bounds.y && middle <= bounds.bottom()
        })
        .filter_map(|(_, run)| run.source.as_ref())
        .map(|source| {
            if end {
                source.range.end
            } else {
                source.range.start
            }
        })
        .reduce(|a, b| if end { a.max(b) } else { a.min(b) })
}

/// Where a caret goes when it moves one line down or up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineMove {
    /// The position on that line: the start of the field above its first line, the end below
    /// its last; `None` when the page does not tell.
    pub offset: Option<u32>,
    /// The x to keep for the next move.
    pub goal: f32,
}

/// The move of a caret at `offset` of `target` to the line below (`down`) or above, keeping
/// the x `goal` (its own x when `None`); `None` when the page does not show that position.
pub fn line_move(
    document: &Document,
    target: &SourceTarget,
    offset: u32,
    down: bool,
    goal: Option<f32>,
) -> Option<LineMove> {
    let position = TextPosition {
        target: target.clone(),
        offset,
    };
    let (page, rect) = caret(document, &position)?;
    let x = goal.unwrap_or(rect.x);
    let y = if down {
        rect.bottom() + rect.height / 2.0
    } else {
        rect.y - rect.height / 2.0
    };
    Some(LineMove {
        offset: offset_near(document, target, page, Point::new(x, y)),
        goal: x,
    })
}

/// How far inside a line's edge a point is taken to be on the line.
const INSET: f32 = 0.01;

/// The first and the last position of a field among its runs.
fn field_ends(runs: &[(usize, &TextRun)]) -> Option<(u32, u32)> {
    let sources = runs.iter().filter_map(|(_, run)| run.source.as_ref());
    let start = sources.clone().map(|source| source.range.start).min()?;
    let end = sources.map(|source| source.range.end).max()?;
    Some((start, end))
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
    fn a_point_on_a_picture_finds_the_picture_and_a_point_beside_it_does_not() {
        let mut doc = document();
        doc.pages[0].items.push(Item::Image(crate::ImageItem {
            rect: Rect::new(400.0, 40.0, 60.0, 60.0),
            radius: 30.0,
            image: "photo-0123abcd.jpg".to_owned(),
            alt: "Alex Morgan".to_owned(),
        }));
        let found = image_at(&doc, 0, Point::new(430.0, 70.0)).map(|image| image.image.as_str());
        assert_eq!(found, Some("photo-0123abcd.jpg"));
        assert!(image_at(&doc, 0, Point::new(300.0, 70.0)).is_none());
        assert!(image_at(&doc, 1, Point::new(430.0, 70.0)).is_none());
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
    fn a_point_off_the_text_maps_to_the_nearest_position_of_the_field() {
        let doc = document();
        let near = |page, x, y| offset_near(&doc, &field(), page, Point::new(x, y));
        assert_eq!(
            near(0, 112.0, 70.0),
            Some(6),
            "on the text: the position under it"
        );
        assert_eq!(near(0, 400.0, 45.0), Some(5), "beside a line: its end");
        assert_eq!(near(0, 20.0, 70.0), Some(5), "left of a line: its start");
        assert_eq!(near(0, 120.0, 10.0), Some(0), "above the field: its start");
        assert_eq!(near(0, 120.0, 300.0), Some(11), "below the field: its end");
        assert_eq!(near(1, 120.0, 10.0), Some(11), "a later page: the end");
    }

    #[test]
    fn a_line_starts_and_ends_where_its_run_does() {
        let doc = document();
        let edge = |offset, end| line_edge(&doc, &field(), offset, end);
        assert_eq!(edge(2, false), Some(0));
        assert_eq!(edge(2, true), Some(5));
        assert_eq!(edge(7, false), Some(5));
        assert_eq!(edge(7, true), Some(11));
        assert_eq!(lines(&doc, &field()).len(), 2);
    }

    #[test]
    fn moving_down_and_up_keeps_the_column() {
        let doc = document();
        let down = line_move(&doc, &field(), 2, true, None).unwrap();
        assert_eq!(
            down,
            LineMove {
                offset: Some(7),
                goal: 120.0
            }
        );
        let below = line_move(&doc, &field(), 7, true, Some(down.goal)).unwrap();
        assert_eq!(below.offset, Some(11), "below the last line: the end");
        let up = line_move(&doc, &field(), 7, false, Some(down.goal)).unwrap();
        assert_eq!(up.offset, Some(2));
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
