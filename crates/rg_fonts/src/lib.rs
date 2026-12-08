//! The fonts bundled with the application and everything the page pipeline needs to know about
//! them: a static registry, face matching, per-glyph fallback, glyph outlines and line metrics.
//!
//! All font files are embedded in the binary (`include_bytes!`); nothing is read from disk at run
//! time. Fonts are addressed by [`FontId`], a small integer whose numbering is part of the scene
//! format (see [`FontId`]). Families are Arimo, Gelasio, PT Sans, PT Serif and Cousine for the
//! resume, Inter for the interface and one theme (SIL OFL, licenses next to the files in `fonts/`).

mod fallback;
mod family;
mod matching;
mod outline;
mod registry;

pub use fallback::fallback_for;
pub use family::{Face, Family, FamilyClass};
pub use matching::match_face;
pub use outline::FontMetrics;
pub use outline::{GlyphId, PathCommand, advance, glyph_id, metrics, outline, units_per_em};
pub use registry::{FontData, FontId, UnknownFontId, find, font, fonts};
