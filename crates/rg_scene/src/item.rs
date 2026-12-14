//! What a page is made of.

use std::ops::Range;

use rg_model::{FieldRef, NodeId};
use serde::{Deserialize, Serialize};

use crate::geometry::{Color, Point, Rect};

/// A font, by the number `rg_fonts` gives it: a bundled file (numbered for good, part of the
/// scene format) or a font found on the system (numbered for the running process). A scene
/// naming an unknown font fails to load.
pub use rg_fonts::FontId;

/// One thing painted on a page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Item {
    /// Shaped text on one baseline in one font.
    Text(TextRun),
    /// A filled and/or stroked rectangle, optionally with rounded corners.
    Rect(RectItem),
    /// A straight line.
    Line(LineItem),
    /// A filled and/or stroked ellipse.
    Ellipse(EllipseItem),
    /// A clickable area that opens a URL. Paints nothing.
    Link(LinkItem),
    /// A picture, named by its key in the [`Images`](crate::Images) that come with the
    /// document; the scene holds no image bytes.
    Image(ImageItem),
}

/// Shaped text on one baseline in one font, size and color.
///
/// Positions are absolute page coordinates, so painting needs no layout knowledge. Each glyph
/// knows the bytes of [`TextRun::text`] it represents (its cluster), which gives selectable text
/// in the PDF and caret positions on screen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextRun {
    /// The font.
    pub font: FontId,
    /// Font size in points.
    pub size: f32,
    /// Fill color.
    pub color: Color,
    /// Start of the baseline.
    pub origin: Point,
    /// Distance from the baseline to the top of the line box, positive.
    pub ascent: f32,
    /// Distance from the baseline to the bottom of the line box, positive.
    pub descent: f32,
    /// The text the glyphs show, exactly as it reads (after case transforms).
    pub text: String,
    /// The glyphs in visual order.
    pub glyphs: Vec<Glyph>,
    /// Where the text comes from; `None` for decoration such as separators and bullets.
    pub source: Option<TextSource>,
}

impl TextRun {
    /// The horizontal extent of the run: from the origin to the end of the last glyph.
    pub fn width(&self) -> f32 {
        self.glyphs
            .iter()
            .map(|g| g.x + g.advance)
            .fold(self.origin.x, f32::max)
            - self.origin.x
    }

    /// The line box of the run.
    pub fn bounds(&self) -> Rect {
        Rect::new(
            self.origin.x,
            self.origin.y - self.ascent,
            self.width(),
            self.ascent + self.descent,
        )
    }
}

/// One positioned glyph of a [`TextRun`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Glyph {
    /// Glyph id in the font.
    pub id: u16,
    /// Absolute x of the glyph origin.
    pub x: f32,
    /// Vertical offset from the run's baseline (positive moves down), usually 0.
    pub dy: f32,
    /// Horizontal advance, letter spacing included.
    pub advance: f32,
    /// Byte range of [`TextRun::text`] this glyph shows. Glyphs of one cluster share it.
    pub cluster: Range<u32>,
}

/// Where the text of a run comes from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextSource {
    /// The field or value shown.
    pub target: SourceTarget,
    /// Byte range of the source text that this run shows. The run text equals that slice of
    /// the source, except for case transforms and generated text.
    pub range: Range<u32>,
    /// The text is not stored in the document but generated: a section's default title or a
    /// formatted date. Editing starts from the shown text.
    pub generated: bool,
    /// The run is the hint of a field that has no text, laid out for the editor only: its text
    /// is not the field's, `range` is empty and the exports never contain it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub placeholder: bool,
}

// The signature serde's `skip_serializing_if` asks for.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_false(value: &bool) -> bool {
    !*value
}

/// The editable thing a run shows.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SourceTarget {
    /// A localized text field.
    Field {
        /// The field.
        field: FieldRef,
    },
    /// A non-text value of a node, edited with a picker.
    Value {
        /// The node.
        node: NodeId,
        /// Which value.
        value: ValueKind,
    },
}

/// Non-text values that appear as text on the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValueKind {
    /// The dates of an entry.
    Dates,
    /// An email contact.
    Email,
    /// A phone contact.
    Phone,
    /// A link contact or an entry link.
    Link,
}

/// A rectangle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RectItem {
    /// The rectangle.
    pub rect: Rect,
    /// Corner radius; 0 for square corners.
    pub radius: f32,
    /// Fill, if any.
    pub fill: Option<Color>,
    /// Outline, if any, drawn inside the rectangle.
    pub stroke: Option<Stroke>,
}

/// A straight line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LineItem {
    /// Start.
    pub from: Point,
    /// End.
    pub to: Point,
    /// Width and color.
    pub stroke: Stroke,
}

/// An ellipse inscribed in a rectangle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EllipseItem {
    /// The bounding rectangle.
    pub rect: Rect,
    /// Fill, if any.
    pub fill: Option<Color>,
    /// Outline, if any, centered on the edge.
    pub stroke: Option<Stroke>,
}

/// A clickable area.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LinkItem {
    /// The area.
    pub rect: Rect,
    /// The target (`https://...`, `mailto:...`, `tel:...`).
    pub url: String,
}

/// A picture filling a rectangle, clipped to its rounded corners.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImageItem {
    /// The area the picture fills. The picture is square and so is the area the layout gives
    /// it; another shape stretches it.
    pub rect: Rect,
    /// Corner radius; half the side makes a circle, 0 square corners.
    pub radius: f32,
    /// The key of the picture in the document's [`Images`](crate::Images).
    pub image: String,
    /// What the picture shows, for assistive technology (the person's name for a portrait).
    pub alt: String,
}

/// Line width, color and optional dash pattern.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stroke {
    /// Width in points.
    pub width: f32,
    /// Color.
    pub color: Color,
    /// Dash pattern as the lengths of a dash and of the gap after it, in points; `None` for a
    /// solid stroke. The pattern starts at the start of the path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dash: Option<[f32; 2]>,
}

impl Stroke {
    /// A solid stroke.
    pub fn solid(width: f32, color: Color) -> Self {
        Self {
            width,
            color,
            dash: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::FontId;

    #[test]
    fn a_font_is_a_plain_number_in_a_scene_and_unknown_numbers_are_refused() {
        let id: FontId = serde_json::from_str("12").unwrap();
        assert_eq!(serde_json::to_string(&id).unwrap(), "12");
        assert!(serde_json::from_str::<FontId>("500").is_err());
    }
}
