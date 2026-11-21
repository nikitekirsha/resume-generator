//! Output of a laid-out resume: PDF and plain text.
//!
//! Both read the same [`rg_scene::Document`] that the screen painter draws. The PDF keeps the
//! scene's glyph ids and positions (no text is shaped again), embeds font subsets with
//! `ToUnicode` maps, and carries tags built from the structure tree. The plain text is what a
//! parser receives from that PDF, in structure order.

mod error;
mod pdf;
mod text;

pub use error::ExportError;
pub use pdf::{PdfOptions, pdf};
pub use text::plain_text;
