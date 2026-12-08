//! The bundled resume fonts in the interface's text system.

use std::borrow::Cow;
use std::collections::HashMap;

use gpui_kit::{App, Font, FontFeatures, FontId, FontStyle, FontWeight, Global, px};
use rg_fonts::Family;

/// Why the resume fonts cannot be painted with the text system.
#[derive(Debug, thiserror::Error)]
pub enum FontError {
    /// The text system refused the font files.
    #[error("the resume fonts could not be loaded: {0}")]
    NotLoaded(String),
    /// The text system resolved a face to a font file other than the bundled one, so the glyph
    /// ids of a scene would name other glyphs.
    #[error("the text system chose another font for {0}")]
    OtherFace(String),
}

/// The text system's id of every bundled font file, by the id `rg_fonts` gives it.
pub struct PageFonts(HashMap<rg_fonts::FontId, FontId>);

impl Global for PageFonts {}

impl PageFonts {
    /// The text system's font for a bundled font file.
    pub fn get(&self, font: rg_fonts::FontId) -> Option<FontId> {
        self.0.get(&font).copied()
    }
}

/// Adds the bundled font files to the text system and checks that each face resolves to its own
/// file: the same units per em and the same advances as `rg_fonts` reads from it. Afterwards
/// pages can be painted.
pub fn register_fonts(cx: &mut App) -> Result<(), FontError> {
    let files = rg_fonts::fonts()
        .iter()
        .map(|data| Cow::Borrowed(data.bytes))
        .collect();
    cx.text_system()
        .add_fonts(files)
        .map_err(|error| FontError::NotLoaded(error.to_string()))?;
    let mut ids = HashMap::new();
    for data in rg_fonts::fonts() {
        let font = Font {
            family: data.family.name().into(),
            features: FontFeatures::default(),
            fallbacks: None,
            weight: FontWeight(f32::from(data.weight)),
            style: if data.italic {
                FontStyle::Italic
            } else {
                FontStyle::Normal
            },
        };
        let id = cx.text_system().resolve_font(&font);
        if !is_bundled_file(cx, id, data) {
            return Err(FontError::OtherFace(face_name(
                data.family,
                data.weight,
                data.italic,
            )));
        }
        ids.insert(data.id, id);
    }
    cx.set_global(PageFonts(ids));
    Ok(())
}

/// Letters whose advances tell font files apart.
const PROBE: &str = "AaWwgy0@";

fn is_bundled_file(cx: &App, id: FontId, data: &rg_fonts::FontData) -> bool {
    let text_system = cx.text_system();
    let units = text_system.units_per_em(id);
    if units != u32::from(rg_fonts::units_per_em(data.id)) {
        return false;
    }
    #[allow(clippy::cast_precision_loss)] // units per em are at most a few thousand
    let size = units as f32;
    PROBE.chars().all(|ch| {
        let Some(glyph) = rg_fonts::glyph_id(data.id, ch) else {
            return true;
        };
        // At a size of one em in pixels an advance in font units is an advance in pixels.
        let expected = rg_fonts::advance(data.id, glyph).unwrap_or_default();
        text_system
            .advance(id, px(size), ch)
            .is_ok_and(|advance| (f32::from(advance.width) - expected).abs() < 0.5)
    })
}

fn face_name(family: Family, weight: u16, italic: bool) -> String {
    format!(
        "{} {weight}{}",
        family.name(),
        if italic { " italic" } else { "" }
    )
}
