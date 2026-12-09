//! The resume fonts in the interface's text system.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use gpui_kit::{App, Font, FontFeatures, FontId, FontStyle, FontWeight, Global, px};
use rg_fonts::{Family, PathCommand, SystemFace};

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

/// How the page draws the glyphs of a font.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageFont {
    /// With the text system, which has the same file under this id.
    Glyphs(FontId),
    /// As filled outlines read from the file: a font found on the system that the text system
    /// resolves to another face, so its glyph ids would name other glyphs.
    Outlines,
}

/// The text system's id of every bundled font file, by the id `rg_fonts` gives it, and of the
/// fonts found on the system, looked up when a page first shows them.
pub struct PageFonts {
    bundled: HashMap<rg_fonts::FontId, FontId>,
    system: Mutex<HashMap<rg_fonts::FontId, PageFont>>,
    outlines: Mutex<Outlines>,
}

/// Glyph outlines drawn so far, by font and glyph.
type Outlines = HashMap<(rg_fonts::FontId, u16), Arc<Vec<PathCommand>>>;

impl Global for PageFonts {}

impl PageFonts {
    /// How the page draws a font: a bundled file with the text system; a font found on the
    /// system with the text system when it resolves the same face, as outlines otherwise.
    pub fn get(&self, font: rg_fonts::FontId, cx: &App) -> PageFont {
        if let Some(id) = self.bundled.get(&font) {
            return PageFont::Glyphs(*id);
        }
        let mut system = self.system.lock().unwrap_or_else(PoisonError::into_inner);
        *system
            .entry(font)
            .or_insert_with(|| resolve_system_font(cx, font))
    }

    /// The outline of a glyph in font units, y up, kept for the next frame.
    pub fn outline(&self, font: rg_fonts::FontId, glyph: u16) -> Arc<Vec<PathCommand>> {
        let mut outlines = self.outlines.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(
            outlines
                .entry((font, glyph))
                .or_insert_with(|| Arc::new(rg_fonts::outline(font, u32::from(glyph)))),
        )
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
        let font = gpui_font(data.family.name(), data.weight, data.italic);
        let id = cx.text_system().resolve_font(&font);
        if !is_same_file(cx, id, data.id, BUNDLED_PROBE) {
            return Err(FontError::OtherFace(face_name(
                data.family,
                data.weight,
                data.italic,
            )));
        }
        ids.insert(data.id, id);
    }
    cx.set_global(PageFonts {
        bundled: ids,
        system: Mutex::new(HashMap::new()),
        outlines: Mutex::new(HashMap::new()),
    });
    Ok(())
}

/// The text system's font for a face found on the system, when it is the same file.
fn resolve_system_font(cx: &App, font: rg_fonts::FontId) -> PageFont {
    let Some(SystemFace {
        family,
        weight,
        italic,
    }) = rg_fonts::system_face(font)
    else {
        return PageFont::Outlines;
    };
    let id = cx
        .text_system()
        .resolve_font(&gpui_font(&family, weight, italic));
    if is_same_file(cx, id, font, SYSTEM_PROBE) {
        PageFont::Glyphs(id)
    } else {
        PageFont::Outlines
    }
}

fn gpui_font(family: &str, weight: u16, italic: bool) -> Font {
    Font {
        family: family.to_owned().into(),
        features: FontFeatures::default(),
        fallbacks: None,
        weight: FontWeight(f32::from(weight)),
        style: if italic {
            FontStyle::Italic
        } else {
            FontStyle::Normal
        },
    }
}

/// Letters whose advances tell the bundled files apart.
const BUNDLED_PROBE: &str = "AaWwgy0@";
/// Letters whose advances tell fonts of many scripts apart; a font is compared on those it has.
const SYSTEM_PROBE: &str =
    "AaWwgy0@\u{65E5}\u{672C}\u{3042}\u{30A2}\u{D55C}\u{0639}\u{0939}\u{05D0}";
/// The fewest probe letters a font found on the system must have to be compared.
const FEWEST_PROBES: usize = 2;

/// Whether the text system's `id` is the file `rg_fonts` calls `font`: the same units per em and
/// the same advances for the letters of `probe` the file has.
fn is_same_file(cx: &App, id: FontId, font: rg_fonts::FontId, probe: &str) -> bool {
    let text_system = cx.text_system();
    let units = text_system.units_per_em(id);
    if units != u32::from(rg_fonts::units_per_em(font)) {
        return false;
    }
    #[allow(clippy::cast_precision_loss)] // units per em are at most a few thousand
    let size = units as f32;
    let mut compared = 0;
    let same = probe.chars().all(|ch| {
        let Some(glyph) = rg_fonts::glyph_id(font, ch) else {
            return true;
        };
        compared += 1;
        // At a size of one em in pixels an advance in font units is an advance in pixels.
        let expected = rg_fonts::advance(font, glyph).unwrap_or_default();
        text_system
            .advance(id, px(size), ch)
            .is_ok_and(|advance| (f32::from(advance.width) - expected).abs() < 0.5)
    });
    same && (font.is_bundled() || compared >= FEWEST_PROBES)
}

fn face_name(family: Family, weight: u16, italic: bool) -> String {
    format!(
        "{} {weight}{}",
        family.name(),
        if italic { " italic" } else { "" }
    )
}
