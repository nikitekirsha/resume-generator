//! The resume fonts and everything the page pipeline needs to know about them: a registry of
//! the bundled files, face matching, per-glyph fallback (to the bundled families, then to fonts
//! installed on the system), glyph outlines and line metrics.
//!
//! The bundled files are embedded in the binary (`include_bytes!`): Arimo, Gelasio, PT Sans,
//! PT Serif and Cousine for the resume, Inter for the interface and one theme (SIL OFL, licenses
//! next to the files in `fonts/`). Characters none of them has (Japanese, Chinese, Korean,
//! Arabic, Devanagari) are taken from fonts installed on the system, found when first needed.
//! Fonts are addressed by [`FontId`], a small integer whose numbering of the bundled files is
//! part of the scene format (see [`FontId`]).

mod fallback;
mod family;
mod matching;
mod outline;
mod registry;
mod script;
mod system;

pub use fallback::font_for;
pub use family::{Face, Family, FamilyClass};
pub use matching::match_face;
pub use outline::FontMetrics;
pub use outline::{GlyphId, PathCommand, advance, glyph_id, metrics, outline, units_per_em};
pub use registry::{FontBytes, FontData, FontId, UnknownFontId, bundled, find, font_bytes, fonts};
pub use script::{is_emoji, needs_glyph};
pub use system::{SystemFace, system_face};
