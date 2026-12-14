//! A resume with a photo: the PDF embeds the JPEG as it is, clipped to its shape, tags it as a
//! figure with alternative text, and reads the same text as without it.

mod common;

use common::inspect::{extracted_lines, is_named};
use lopdf::{Document, Object};
use pretty_assertions::assert_eq;
use rg_export::{PdfOptions, pdf, plain_text};
use rg_layout::{LayoutOptions, Layouter};
use rg_model::fixtures::alex_morgan;
use rg_model::{LangTag, PageSize, Photo, PhotoType, resolve};
use rg_scene::Images;
use rg_theme::builtin_by_id;

const PHOTO: &str = "photo-0123abcd.jpg";

fn jpeg() -> Vec<u8> {
    let shade = |v: u32| u8::try_from(v * 5).unwrap_or(u8::MAX);
    let picture = image::RgbImage::from_fn(48, 48, |x, y| image::Rgb([shade(x), shade(y), 90]));
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 85)
        .encode_image(&picture)
        .unwrap();
    out
}

/// The sample resume laid out in `theme`, with the photo shown or not.
fn laid_out(theme: &str, photo: bool) -> rg_scene::Document {
    let mut resume = alex_morgan();
    resume.header.photo = Some(Photo {
        file: PHOTO.to_owned(),
        media_type: PhotoType::Jpeg,
    });
    resume.versions[0].design.photo_visible = photo;
    let resolved = resolve(
        &resume,
        &resume.versions[0].id,
        &LangTag::parse("en").unwrap(),
    );
    Layouter::new()
        .layout(
            &resolved,
            builtin_by_id(theme).unwrap(),
            PageSize::A4,
            &LayoutOptions::for_resume(&resolved),
        )
        .document
}

fn images_with_photo() -> Images {
    let mut images = Images::new();
    images.insert_jpeg(PHOTO, jpeg());
    images
}

/// The streams of the images in the file.
fn image_streams(doc: &Document) -> Vec<&lopdf::Stream> {
    doc.objects
        .values()
        .filter_map(|object| match object {
            Object::Stream(stream) if is_named(&stream.dict, b"Subtype", b"Image") => Some(stream),
            _ => None,
        })
        .collect()
}

/// The structure elements with the role `role`.
fn struct_elements<'a>(doc: &'a Document, role: &[u8]) -> Vec<&'a lopdf::Dictionary> {
    doc.objects
        .values()
        .filter_map(|object| match object {
            Object::Dictionary(d)
                if is_named(d, b"Type", b"StructElem") && is_named(d, b"S", role) =>
            {
                Some(d)
            }
            _ => None,
        })
        .collect()
}

#[test]
fn the_photo_is_the_jpeg_itself_tagged_as_a_figure_with_the_name_as_its_text() {
    // Default options validate the file as PDF/UA-1, which needs the figure's alternative text.
    for theme in ["standard", "classic", "graphite"] {
        let document = laid_out(theme, true);
        let bytes = pdf(&document, &images_with_photo(), &PdfOptions::default()).unwrap();
        let doc = Document::load_mem(&bytes).unwrap();
        let streams = image_streams(&doc);
        assert_eq!(streams.len(), 1, "{theme}");
        assert!(
            is_named(&streams[0].dict, b"Filter", b"DCTDecode"),
            "{theme}"
        );
        assert_eq!(streams[0].content, jpeg(), "{theme}: embedded as it is");
        let figures = struct_elements(&doc, b"Figure");
        assert_eq!(figures.len(), 1, "{theme}");
        let alt = figures[0].get(b"Alt").unwrap().as_str().unwrap();
        assert_eq!(String::from_utf8_lossy(alt), "Alex Morgan");
    }
}

#[test]
fn the_photo_is_drawn_inside_a_clip_and_is_not_an_artifact() {
    let document = laid_out("standard", true);
    let doc =
        Document::load_mem(&pdf(&document, &images_with_photo(), &PdfOptions::default()).unwrap())
            .unwrap();
    let page_id = doc.get_pages()[&1];
    let content = doc.get_and_decode_page_content(page_id).unwrap();
    let operators: Vec<&str> = content
        .operations
        .iter()
        .map(|o| o.operator.as_str())
        .collect();
    let draw = operators
        .iter()
        .position(|o| *o == "Do")
        .expect("the image is drawn");
    assert!(
        operators[..draw].contains(&"W"),
        "a clip comes before the image"
    );
    let open = content.operations[..draw]
        .iter()
        .rev()
        .find(|o| o.operator == "BDC")
        .unwrap();
    assert_ne!(open.operands[0].as_name().unwrap(), b"Artifact");
}

#[test]
fn a_pdf_with_a_photo_reads_the_same_text_as_one_without() {
    let without = laid_out("standard", false);
    let with = laid_out("standard", true);
    assert_eq!(plain_text(&with), plain_text(&without));
    let read = |document: &rg_scene::Document, images: &Images| {
        let bytes = pdf(document, images, &PdfOptions::default()).unwrap();
        extracted_lines(&Document::load_mem(&bytes).unwrap()).join(" ")
    };
    let words = |text: String| {
        text.split_whitespace()
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        words(read(&with, &images_with_photo())),
        words(read(&without, &Images::new()))
    );
}

#[test]
fn a_photo_whose_picture_is_missing_or_broken_is_left_out_and_the_pdf_is_still_written() {
    let document = laid_out("standard", true);
    let mut broken = Images::new();
    broken.insert_jpeg(PHOTO, b"not a jpeg".to_vec());
    for images in [Images::new(), broken] {
        let bytes = pdf(&document, &images, &PdfOptions::default()).unwrap();
        let doc = Document::load_mem(&bytes).unwrap();
        assert_eq!(image_streams(&doc).len(), 0);
        assert_eq!(struct_elements(&doc, b"Figure").len(), 0);
    }
}
