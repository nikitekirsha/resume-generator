//! What can go wrong while exporting.

use rg_scene::{FontId, ItemRef, SceneError};
use thiserror::Error;

/// A failure to write a document.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum ExportError {
    /// The document breaks a scene invariant, so its structure cannot be trusted.
    #[error("the document is not a valid scene: {0}")]
    Scene(#[from] SceneError),
    /// A page has no positive finite size.
    #[error("page {page} has no usable size")]
    PageSize {
        /// Page index.
        page: u32,
    },
    /// An item has geometry the PDF writer cannot express.
    #[error("page {} item {} has geometry the PDF cannot express", .0.page, .0.item)]
    Geometry(ItemRef),
    /// A font file could not be read for embedding.
    #[error("the font {0:?} could not be embedded")]
    Font(FontId),
    /// The text has characters no font draws (an emoji, a script no installed font has): they
    /// would be the missing-glyph box, which the PDF may not hold. Each character once.
    #[error("these characters cannot be printed: {}", .0.iter().collect::<String>())]
    Unprintable(Vec<char>),
    /// The PDF writer refused the document.
    #[error("the PDF writer failed: {0}")]
    Pdf(String),
}
