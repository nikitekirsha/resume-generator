//! Glyph outlines for the Dart painter.

use rg_fonts::{FontId, PathCommand};

/// Which glyph of which bundled font to outline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlyphRequest {
    /// Font number as written in the scene.
    pub font_id: u32,
    /// Glyph index inside that font.
    pub glyph_id: u32,
}

/// The outline of one glyph in font units, y up, as flat arrays: `verbs[i]` says which drawing
/// command comes next and how many numbers of `points` it takes. See the `VERB_*` constants.
#[derive(Debug, Clone, PartialEq)]
pub struct GlyphOutline {
    /// Font number of the request.
    pub font_id: u32,
    /// Glyph index of the request.
    pub glyph_id: u32,
    /// Font units per em; 0 when the font number names no bundled font.
    pub units_per_em: u32,
    /// Drawing commands in order.
    pub verbs: Vec<u8>,
    /// Coordinates of the commands in order: x, y pairs.
    pub points: Vec<f32>,
}

/// Start a contour: 1 point.
pub const VERB_MOVE_TO: u8 = 0;
/// Straight line: 1 point.
pub const VERB_LINE_TO: u8 = 1;
/// Quadratic curve: control point and end point, 2 points.
pub const VERB_QUAD_TO: u8 = 2;
/// Cubic curve: two control points and end point, 3 points.
pub const VERB_CUBIC_TO: u8 = 3;
/// Close the contour: no points.
pub const VERB_CLOSE: u8 = 4;

/// The outlines of `requests`, in the same order. A glyph without contours (a space) or one the
/// font lacks has no verbs.
#[must_use]
pub fn glyph_outlines(requests: Vec<GlyphRequest>) -> Vec<GlyphOutline> {
    requests.into_iter().map(outline_of).collect()
}

fn outline_of(request: GlyphRequest) -> GlyphOutline {
    let font = u16::try_from(request.font_id)
        .ok()
        .and_then(FontId::from_raw);
    let mut outline = GlyphOutline {
        font_id: request.font_id,
        glyph_id: request.glyph_id,
        units_per_em: 0,
        verbs: Vec::new(),
        points: Vec::new(),
    };
    let Some(font) = font else {
        return outline;
    };
    outline.units_per_em = u32::from(rg_fonts::units_per_em(font));
    for command in rg_fonts::outline(font, request.glyph_id) {
        match command {
            PathCommand::MoveTo(x, y) => push(&mut outline, VERB_MOVE_TO, &[x, y]),
            PathCommand::LineTo(x, y) => push(&mut outline, VERB_LINE_TO, &[x, y]),
            PathCommand::QuadTo(cx, cy, x, y) => {
                push(&mut outline, VERB_QUAD_TO, &[cx, cy, x, y]);
            }
            PathCommand::CubicTo(c1x, c1y, c2x, c2y, x, y) => {
                push(&mut outline, VERB_CUBIC_TO, &[c1x, c1y, c2x, c2y, x, y]);
            }
            PathCommand::Close => push(&mut outline, VERB_CLOSE, &[]),
        }
    }
    outline
}

fn push(outline: &mut GlyphOutline, verb: u8, coordinates: &[f32]) {
    outline.verbs.push(verb);
    outline.points.extend_from_slice(coordinates);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn some_font() -> FontId {
        rg_fonts::fonts()[0].id
    }

    #[test]
    fn a_glyph_with_contours_comes_back_as_verbs_and_matching_points() {
        let font = some_font();
        let glyph = rg_fonts::glyph_id(font, 'A').expect("the font has an A");
        let [outline] = <[_; 1]>::try_from(glyph_outlines(vec![GlyphRequest {
            font_id: u32::from(u16::from(font)),
            glyph_id: glyph,
        }]))
        .expect("one outline per request");

        assert!(outline.units_per_em > 0);
        assert_ne!(outline.verbs.len(), 0);
        let expected: usize = outline
            .verbs
            .iter()
            .map(|verb| match *verb {
                VERB_MOVE_TO | VERB_LINE_TO => 2,
                VERB_QUAD_TO => 4,
                VERB_CUBIC_TO => 6,
                _ => 0,
            })
            .sum();
        assert_eq!(outline.points.len(), expected);
    }

    #[test]
    fn a_space_has_the_font_size_but_no_contours() {
        let font = some_font();
        let glyph = rg_fonts::glyph_id(font, ' ').expect("the font has a space");
        let outlines = glyph_outlines(vec![GlyphRequest {
            font_id: u32::from(u16::from(font)),
            glyph_id: glyph,
        }]);
        assert_eq!(outlines[0].verbs.len(), 0);
        assert!(outlines[0].units_per_em > 0);
    }

    #[test]
    fn an_unknown_font_gives_an_empty_outline_with_zero_units() {
        let outlines = glyph_outlines(vec![GlyphRequest {
            font_id: 60_000,
            glyph_id: 3,
        }]);
        assert_eq!(outlines[0].units_per_em, 0);
        assert_eq!(outlines[0].verbs.len(), 0);
        assert_eq!(outlines[0].font_id, 60_000);
    }

    #[test]
    fn outlines_keep_the_order_of_the_requests() {
        let font = u32::from(u16::from(some_font()));
        let outlines = glyph_outlines(
            (1..4)
                .map(|glyph_id| GlyphRequest {
                    font_id: font,
                    glyph_id,
                })
                .collect(),
        );
        let glyphs: Vec<u32> = outlines.iter().map(|o| o.glyph_id).collect();
        assert_eq!(glyphs, [1, 2, 3]);
    }
}
