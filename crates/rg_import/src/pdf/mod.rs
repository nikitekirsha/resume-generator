//! Reading the text layer of a PDF.
//!
//! `lopdf` parses the file (cross-reference streams, object streams, filters, empty-password
//! encryption); [`interpret`] follows the content streams for glyph positions and `font` maps
//! character codes to Unicode through the font's own `ToUnicode` map or encoding; [`lines`] turns
//! glyphs into lines in reading order.

mod font;
mod interpret;
mod lines;

use lopdf::{Document, LoadOptions};

use crate::error::ImportError;
use crate::line::Line;

/// The lines of a PDF and how many pages it has.
pub(crate) struct PdfText {
    pub lines: Vec<Line>,
    pub pages: usize,
    /// The document was larger than reading allows, so the lines stop before its end.
    pub cut_short: bool,
}

/// Reads the text layer. A PDF whose pages show no text is a scan.
pub(crate) fn read(bytes: &[u8]) -> Result<PdfText, ImportError> {
    // Object streams are unpacked while the file loads, so they are bounded as content is.
    let options = LoadOptions {
        max_decompressed_size: Some(interpret::CONTENT_BYTES),
        ..LoadOptions::default()
    };
    let mut document = Document::load_mem_with_options(bytes, options)
        .map_err(|e| ImportError::InvalidPdf(e.to_string()))?;
    if document.is_encrypted() && document.decrypt("").is_err() {
        return Err(ImportError::EncryptedPdf);
    }
    let pages = document.get_pages();
    let mut lines: Vec<Line> = Vec::new();
    let mut has_text = false;
    let budget = interpret::Budget::of_document();
    for page in pages.values() {
        let glyphs = interpret::page_glyphs(&document, *page, &budget);
        has_text |= glyphs
            .iter()
            .any(|g| g.text.chars().any(char::is_alphanumeric));
        let mut page_lines = lines::page_lines(glyphs);
        if let Some(first) = page_lines.first_mut() {
            first.blank_before = true;
        }
        lines.extend(page_lines);
    }
    if !has_text {
        return Err(ImportError::NoTextLayer);
    }
    Ok(PdfText {
        lines,
        pages: pages.len(),
        cut_short: budget.ran_out(),
    })
}
