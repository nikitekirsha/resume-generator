//! Scene → PDF with `krilla`.

mod outline;
mod paint;
mod tags;

use std::collections::HashMap;

use krilla::Document as PdfDocument;
use krilla::SerializeSettings;
use krilla::configure::{Accessibility, ConfigurationBuilder, ValidationError, Validators};
use krilla::error::KrillaError;
use krilla::metadata::Metadata;
use krilla::page::PageSettings;
use rg_scene::{Document, FontId, Images, Item, ItemRef, Role, StructChild, StructNode, validate};

use crate::error::ExportError;
use paint::Painter;

/// How the PDF is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PdfOptions {
    /// Write a link annotation for every link item. The visible URL text is in the page either
    /// way; annotations only make it clickable.
    pub clickable_links: bool,
    /// Write XMP metadata (`dc:title`, `dc:creator`, language) next to the info dictionary and
    /// declare and validate the file as PDF/UA-1. Screening systems read the text layer only,
    /// so nothing else is embedded: no JSON Resume
    /// attachment, no hidden fields.
    pub embed_structured_data: bool,
}

impl Default for PdfOptions {
    fn default() -> Self {
        Self {
            clickable_links: true,
            embed_structured_data: true,
        }
    }
}

/// Writes the document as a tagged PDF, with the pictures its image items name from `images`.
///
/// Pages are drawn in order. On each page the painted shapes (fills, rules, dots) come first, in
/// scene order, and the text runs follow in structure order, so the content stream reads in the
/// same order as the structure tree and plain extractors return the reading order. Shapes under the structure's artifact nodes, and shapes
/// the structure does not mention, are marked as artifacts. A picture is embedded as the JPEG
/// file it is, clipped to its rounded corners, and tagged as a figure with its alternative
/// text; one that `images` lacks or that is not a readable JPEG is left out.
pub fn pdf(
    document: &Document,
    images: &Images,
    options: &PdfOptions,
) -> Result<Vec<u8>, ExportError> {
    validate(document)?;

    let mut output = PdfDocument::new_with(serialize_settings(*options)?);
    let title = if document.title.trim().is_empty() {
        document.author.trim()
    } else {
        document.title.trim()
    };
    // PDF/UA requires a title, so an untitled document is titled by its author, then generically.
    let title = if title.is_empty() { "Resume" } else { title };
    output.set_metadata(
        Metadata::new()
            .title(title.to_owned())
            .authors(vec![document.author.clone()])
            .language(document.lang.clone())
            .creator("Resume Generator".to_owned()),
    );

    let owners = owners(&document.structure);
    let text_order = document.structure.items();
    let mut painter = Painter::new(options.clickable_links, images);

    for (page_index, page) in document.pages.iter().enumerate() {
        let page_number = u32::try_from(page_index).unwrap_or(u32::MAX);
        let settings = PageSettings::from_wh(page.size.width, page.size.height)
            .ok_or(ExportError::PageSize { page: page_number })?;
        let mut pdf_page = output.start_page_with(settings);
        painter.paint_page(
            &mut pdf_page,
            page_number,
            &page.items,
            &text_order,
            &owners,
        )?;
        pdf_page.finish();
    }

    output.set_outline(outline::outline(document));
    output.set_tag_tree(tags::tag_tree(document, painter.identifiers()));
    output.finish().map_err(|error| {
        let unprintable = match &error {
            KrillaError::Validation(errors) => missing_glyphs(errors),
            _ => Vec::new(),
        };
        if unprintable.is_empty() {
            ExportError::Pdf(error.to_string())
        } else {
            ExportError::Unprintable(unprintable)
        }
    })
}

/// The characters drawn with a font's missing-glyph box, each once, in the order the writer
/// met them.
fn missing_glyphs(errors: &[(ValidationError, Validators)]) -> Vec<char> {
    let mut characters = Vec::new();
    for (error, _) in errors {
        if let ValidationError::ContainsNotDefGlyph(_, _, text) = error {
            for ch in text.chars() {
                if !characters.contains(&ch) {
                    characters.push(ch);
                }
            }
        }
    }
    characters
}

/// Structured data means XMP metadata, and krilla only writes the PDF/UA identification (and
/// validates the file against PDF/UA-1) together with it, so both follow the option.
fn serialize_settings(options: PdfOptions) -> Result<SerializeSettings, ExportError> {
    let mut builder = ConfigurationBuilder::new();
    if options.embed_structured_data {
        builder = builder.with_accessibility_validator(Accessibility::UA1);
    }
    let configuration = builder
        .finish()
        .map_err(|error| ExportError::Pdf(format!("{error:?}")))?;
    Ok(SerializeSettings {
        xmp_metadata: options.embed_structured_data,
        configuration,
        ..SerializeSettings::default()
    })
}

/// For every item the structure mentions, whether it is real content (`true`) or sits under an
/// artifact node (`false`).
fn owners(root: &StructNode) -> HashMap<ItemRef, bool> {
    fn visit(node: &StructNode, artifact: bool, out: &mut HashMap<ItemRef, bool>) {
        let artifact = artifact || node.role == Role::Artifact;
        for child in &node.children {
            match child {
                StructChild::Item(item_ref) => {
                    out.insert(*item_ref, !artifact);
                }
                StructChild::Node(child) => visit(child, artifact, out),
            }
        }
    }
    let mut out = HashMap::new();
    visit(root, false, &mut out);
    out
}

/// Whether the item draws a shape or a picture rather than text or a link.
fn is_shape(item: &Item) -> bool {
    matches!(
        item,
        Item::Rect(_) | Item::Line(_) | Item::Ellipse(_) | Item::Image(_)
    )
}

pub(crate) fn font_error(font: FontId) -> ExportError {
    ExportError::Font(font)
}
