//! Glyph lookup, outlines and line metrics, read from the font files with `skrifa`.

use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, MetadataProvider};

use crate::registry::{FontId, bundled};
use crate::system;

/// Glyph index inside a font file.
pub type GlyphId = u32;

/// One drawing command of a glyph outline, in font units with y pointing up as in the font.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathCommand {
    /// Start a contour.
    MoveTo(f32, f32),
    /// Straight line to a point.
    LineTo(f32, f32),
    /// Quadratic curve: control point, end point.
    QuadTo(f32, f32, f32, f32),
    /// Cubic curve: two control points, end point.
    CubicTo(f32, f32, f32, f32, f32, f32),
    /// Close the contour.
    Close,
}

/// Vertical metrics a layout needs, in font units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FontMetrics {
    /// Font units per em.
    pub units_per_em: u16,
    /// Distance from the baseline to the top of the line box; positive.
    pub ascent: f32,
    /// Distance from the baseline to the bottom of the line box; negative.
    pub descent: f32,
    /// Extra space the font recommends between lines; not negative.
    pub line_gap: f32,
    /// Height of a capital letter, when the font states it.
    pub cap_height: Option<f32>,
    /// Height of a lowercase x, when the font states it.
    pub x_height: Option<f32>,
    /// Position of the top of the underline relative to the baseline (negative is below).
    pub underline_position: f32,
    /// Thickness of the underline.
    pub underline_thickness: f32,
}

/// Runs `read` on the parsed font file with this id: a bundled file or a font found on the
/// system.
pub(crate) fn with_font<R>(id: FontId, read: impl FnOnce(&FontRef<'_>) -> Option<R>) -> Option<R> {
    if let Some(data) = bundled(id) {
        read(&FontRef::new(data.bytes).ok()?)
    } else {
        let bytes = system::bytes(id)?;
        let font = FontRef::new((*bytes).as_ref()).ok()?;
        read(&font)
    }
}

/// Font units per em of the file.
pub fn units_per_em(id: FontId) -> u16 {
    metrics(id).units_per_em
}

/// The vertical metrics of the file. The files are valid; if one were not, the result is all
/// zeros rather than a failure.
pub fn metrics(id: FontId) -> FontMetrics {
    with_font(id, |face| Some(face_metrics(face))).unwrap_or(FontMetrics {
        units_per_em: 0,
        ascent: 0.0,
        descent: 0.0,
        line_gap: 0.0,
        cap_height: None,
        x_height: None,
        underline_position: 0.0,
        underline_thickness: 0.0,
    })
}

fn face_metrics(face: &FontRef<'_>) -> FontMetrics {
    let m = face.metrics(Size::unscaled(), LocationRef::default());
    let underline = m.underline.unwrap_or(skrifa::metrics::Decoration {
        offset: -f32::from(m.units_per_em) * 0.1,
        thickness: f32::from(m.units_per_em) * 0.05,
    });
    FontMetrics {
        units_per_em: m.units_per_em,
        ascent: m.ascent,
        descent: m.descent,
        line_gap: m.leading,
        cap_height: m.cap_height,
        x_height: m.x_height,
        underline_position: underline.offset,
        underline_thickness: underline.thickness,
    }
}

/// The glyph the font's character map assigns to `ch`; `None` when the font lacks it.
pub fn glyph_id(id: FontId, ch: char) -> Option<GlyphId> {
    with_font(id, |face| mapped_glyph(face, ch))
}

/// The glyph `face` maps `ch` to, not counting `.notdef`.
pub(crate) fn mapped_glyph(face: &FontRef<'_>, ch: char) -> Option<GlyphId> {
    let glyph = face.charmap().map(ch)?;
    // Glyph 0 is .notdef: some fonts map unknown characters to it explicitly.
    (glyph.to_u32() != 0).then(|| glyph.to_u32())
}

/// The horizontal advance of a glyph in font units; `None` for a glyph id the font does not have.
pub fn advance(id: FontId, glyph: GlyphId) -> Option<f32> {
    with_font(id, |face| {
        face.glyph_metrics(Size::unscaled(), LocationRef::default())
            .advance_width(skrifa::GlyphId::new(glyph))
    })
}

struct Commands(Vec<PathCommand>);

impl OutlinePen for Commands {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.push(PathCommand::MoveTo(x, y));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.push(PathCommand::LineTo(x, y));
    }
    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        self.0.push(PathCommand::QuadTo(cx0, cy0, x, y));
    }
    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.0.push(PathCommand::CubicTo(cx0, cy0, cx1, cy1, x, y));
    }
    fn close(&mut self) {
        self.0.push(PathCommand::Close);
    }
}

/// The outline of a glyph in font units, y up. Empty for glyphs without contours (space) and for
/// glyph ids the font does not have.
pub fn outline(id: FontId, glyph: GlyphId) -> Vec<PathCommand> {
    with_font(id, |face| face_outline(face, glyph)).unwrap_or_default()
}

/// The outline of a glyph of `face`; `None` when the font has no outline for it in a format
/// that can be read (an empty outline, a space, is `Some`).
pub(crate) fn face_outline(face: &FontRef<'_>, glyph: GlyphId) -> Option<Vec<PathCommand>> {
    let shape = face.outline_glyphs().get(skrifa::GlyphId::new(glyph))?;
    let mut commands = Commands(Vec::new());
    let settings = DrawSettings::unhinted(Size::unscaled(), LocationRef::default());
    shape.draw(settings, &mut commands).ok()?;
    Some(commands.0)
}
