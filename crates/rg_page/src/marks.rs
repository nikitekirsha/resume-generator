//! What editing text adds over a page: the outline of the field being edited, the selection,
//! the underline of the text an input method composes and the caret.

use gpui_kit::{
    Bounds, Hsla, Pixels, Point, Window, fill, outline as stroke_outline, point, px, size,
};
use rg_scene::Rect;

use crate::field_text::{FieldOnPage, FieldText};

/// The width of the caret, in pixels.
const CARET_WIDTH: f32 = 1.5;
/// The width of the field's outline, in pixels.
const OUTLINE_WIDTH: f32 = 1.5;
/// The corner radius of the field's outline, in pixels.
const OUTLINE_RADIUS: f32 = 4.;
/// How much of the accent shows inside the field's outline.
const OUTLINE_FILL: f32 = 0.1;
/// How much of the accent shows over selected text.
const SELECTION_FILL: f32 = 0.35;
/// The thickness of the underline under composed text, in pixels.
const COMPOSING_THICKNESS: f32 = 1.5;
/// The room between the field's text and its outline, in points.
const OUTLINE_PADDING: f32 = 3.;

/// The marks of the field being edited, as rectangles in points on their pages.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TextMarks {
    /// The outline of the field, one rectangle per page it is on.
    pub outline: Vec<(usize, Rect)>,
    /// The selected text, one rectangle per line.
    pub selection: Vec<(usize, Rect)>,
    /// The text being composed, one rectangle per line.
    pub composing: Vec<(usize, Rect)>,
    /// The caret, while nothing is selected or composed.
    pub caret: Option<(usize, Rect)>,
}

impl TextMarks {
    /// The marks of `text` as `field` lays it out. With `column` (the left and right edge of
    /// the text column) the outline spans the column, as for a bullet or a paragraph.
    pub fn of(text: &FieldText, field: FieldOnPage<'_>, column: Option<(f32, f32)>) -> Self {
        let selection = text.selection();
        let composing = text.marked().filter(|marked| !marked.is_empty());
        let caret = field.caret(text.head());
        let lines = field.range(&(0..text.text().len()));
        let lines = if lines.is_empty() {
            caret.iter().copied().collect()
        } else {
            lines
        };
        Self {
            outline: outline(&lines, column),
            selection: if selection.is_empty() {
                Vec::new()
            } else {
                field.range(&selection)
            },
            composing: composing.map_or_else(Vec::new, |range| field.range(&range)),
            caret: caret.filter(|_| selection.is_empty() && text.marked().is_none()),
        }
    }
}

/// One rectangle per page around `lines`, a little larger than the text.
fn outline(lines: &[(usize, Rect)], column: Option<(f32, f32)>) -> Vec<(usize, Rect)> {
    let mut pages: Vec<(usize, Rect)> = Vec::new();
    for (page, line) in lines {
        match pages.iter_mut().find(|(on, _)| on == page) {
            Some((_, rect)) => *rect = union(rect, line),
            None => pages.push((*page, *line)),
        }
    }
    for (_, rect) in &mut pages {
        if let Some((left, right)) = column.filter(|(left, right)| right > left) {
            rect.x = left;
            rect.width = right - left;
        }
        *rect = Rect::new(
            rect.x - OUTLINE_PADDING,
            rect.y - OUTLINE_PADDING,
            rect.width + 2. * OUTLINE_PADDING,
            rect.height + 2. * OUTLINE_PADDING,
        );
    }
    pages
}

fn union(a: &Rect, b: &Rect) -> Rect {
    let x = a.x.min(b.x);
    let y = a.y.min(b.y);
    Rect::new(
        x,
        y,
        a.right().max(b.right()) - x,
        a.bottom().max(b.bottom()) - y,
    )
}

/// Paints the marks that fall on page `page`, whose top-left corner is at `origin`, `zoom`
/// pixels per point, in the `accent` color. The caret shows when `caret_shown` (it blinks).
pub fn paint_marks(
    marks: &TextMarks,
    page: usize,
    origin: Point<Pixels>,
    zoom: f32,
    accent: Hsla,
    caret_shown: bool,
    window: &mut Window,
) {
    let on_page = |rects: &[(usize, Rect)]| -> Vec<Bounds<Pixels>> {
        rects
            .iter()
            .filter(|(on, _)| *on == page)
            .map(|(_, rect)| scaled(rect, origin, zoom))
            .collect()
    };
    for bounds in on_page(&marks.outline) {
        let inset = px(OUTLINE_WIDTH / 2.);
        let bounds = Bounds::new(
            bounds.origin + point(inset, inset),
            size(
                bounds.size.width - inset * 2.,
                bounds.size.height - inset * 2.,
            ),
        );
        window.paint_quad(
            fill(bounds, accent.opacity(OUTLINE_FILL)).corner_radii(px(OUTLINE_RADIUS)),
        );
        window.paint_quad(
            stroke_outline(bounds, accent, gpui_kit::BorderStyle::Solid)
                .border_widths(px(OUTLINE_WIDTH))
                .corner_radii(px(OUTLINE_RADIUS)),
        );
    }
    for bounds in on_page(&marks.selection) {
        window.paint_quad(fill(bounds, accent.opacity(SELECTION_FILL)));
    }
    for bounds in on_page(&marks.composing) {
        let thickness = px(COMPOSING_THICKNESS);
        window.paint_quad(fill(
            Bounds::new(
                point(bounds.origin.x, bounds.bottom() - thickness),
                size(bounds.size.width, thickness),
            ),
            accent,
        ));
    }
    if caret_shown
        && let Some((on, rect)) = &marks.caret
        && *on == page
    {
        let bounds = scaled(rect, origin, zoom);
        window.paint_quad(fill(
            Bounds::new(
                point(bounds.origin.x - px(CARET_WIDTH / 2.), bounds.origin.y),
                size(px(CARET_WIDTH), bounds.size.height),
            ),
            accent,
        ));
    }
}

/// `rect` in points on a page at `origin`, `zoom` pixels per point.
pub fn scaled(rect: &Rect, origin: Point<Pixels>, zoom: f32) -> Bounds<Pixels> {
    Bounds::new(
        point(origin.x + px(rect.x * zoom), origin.y + px(rect.y * zoom)),
        size(px(rect.width * zoom), px(rect.height * zoom)),
    )
}
