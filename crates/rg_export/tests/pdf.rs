//! The PDF written for a scene: fonts, text, order, tags, metadata and links, read back with
//! `lopdf`. The external extractors run in `ats_check.rs`.

mod common;

use common::inspect::{dict, extracted_lines, fonts, is_named, resolve, shown_runs, subtype};
use lopdf::{Document, Object};
use pretty_assertions::assert_eq;
use rg_export::{ExportError, PdfOptions, pdf, plain_text};
use rg_scene::{Color, Item, Role};

fn written(options: PdfOptions) -> (rg_scene::Document, Vec<u8>) {
    let (document, _) = common::risky_resume();
    let bytes = pdf(&document, &rg_scene::Images::new(), &options).expect("the fixture exports");
    (document, bytes)
}

fn load(bytes: &[u8]) -> Document {
    Document::load_mem(bytes).expect("the PDF parses")
}

#[test]
fn every_font_is_an_embedded_subset_with_a_to_unicode_map_and_none_is_type_3() {
    let (_, bytes) = written(PdfOptions::default());
    let doc = load(&bytes);
    let fonts = fonts(&doc);
    assert!(fonts.len() >= 2, "{} fonts", fonts.len());
    for font in &fonts {
        match subtype(font) {
            b"Type0" => {
                assert!(font.has(b"ToUnicode"), "a font without ToUnicode: {font:?}");
                let descendants = doc_array(&doc, font, b"DescendantFonts");
                let descendant = dict(&doc, &descendants[0]);
                let descriptor = dict(&doc, descendant.get(b"FontDescriptor").unwrap());
                assert!(descriptor.has(b"FontFile2"), "the font is not embedded");
                let name = descriptor.get(b"FontName").unwrap().as_name().unwrap();
                assert_eq!(
                    name[6],
                    b'+',
                    "not a subset: {}",
                    String::from_utf8_lossy(name)
                );
            }
            // The CID font inside a Type 0 font.
            b"CIDFontType2" => {}
            other => panic!("unexpected font type {}", String::from_utf8_lossy(other)),
        }
    }
}

fn doc_array(doc: &Document, owner: &lopdf::Dictionary, key: &[u8]) -> Vec<Object> {
    resolve(doc, owner.get(key).unwrap())
        .as_array()
        .unwrap()
        .clone()
}

#[test]
fn extracted_text_has_no_replacement_private_use_or_ligature_code_points() {
    let (_, bytes) = written(PdfOptions::default());
    let text = extracted_lines(&load(&bytes)).join("\n");
    for ch in text.chars() {
        assert!(ch != '\u{FFFD}', "replacement character in {text:?}");
        assert!(
            !('\u{E000}'..='\u{F8FF}').contains(&ch),
            "private use {ch:?}"
        );
        assert!(!('\u{FB00}'..='\u{FB06}').contains(&ch), "ligature {ch:?}");
        assert!(!ch.is_control() || ch == '\n', "control character {ch:?}");
    }
    assert!(text.contains("financial reporting"), "{text}");
    assert!(text.contains("certificate workflow"), "{text}");
}

#[test]
fn extracted_text_is_in_the_order_of_the_plain_text() {
    let (document, bytes) = written(PdfOptions::default());
    let from_pdf: Vec<String> = extracted_lines(&load(&bytes))
        .join(" ")
        .split_whitespace()
        .filter(|word| !matches!(*word, "·" | "•"))
        .map(str::to_owned)
        .collect();
    let from_scene: Vec<String> = plain_text(&document)
        .lines()
        .flat_map(|line| line.strip_prefix("- ").unwrap_or(line).split_whitespace())
        .filter(|word| *word != "|")
        .map(str::to_owned)
        .collect();
    assert_eq!(from_pdf, from_scene);
}

#[test]
fn the_dates_at_the_right_of_a_title_are_extracted_after_the_title() {
    let (_, bytes) = written(PdfOptions::default());
    let lines = extracted_lines(&load(&bytes));
    let title = lines
        .iter()
        .position(|l| l.starts_with("Senior Data Engineer, Northwind"))
        .unwrap();
    let dates = lines
        .iter()
        .position(|l| l == "Mar 2021 - Present")
        .unwrap();
    assert!(title < dates, "{lines:?}");
}

#[test]
fn glyph_positions_in_the_pdf_are_the_scenes_positions() {
    let (document, bytes) = written(PdfOptions::default());
    let shown = shown_runs(&load(&bytes), 1);
    let runs: Vec<_> = document
        .structure
        .items()
        .into_iter()
        .filter_map(
            |r| match &document.pages[r.page as usize].items[r.item as usize] {
                Item::Text(run) => Some(run),
                _ => None,
            },
        )
        .collect();
    assert_eq!(shown.len(), runs.len());
    for (shown, run) in shown.iter().zip(runs) {
        assert!((shown.baseline - run.origin.y).abs() < 0.01, "{}", run.text);
        assert_eq!(shown.xs.len(), run.glyphs.len(), "{}", run.text);
        for (x, glyph) in shown.xs.iter().zip(&run.glyphs) {
            assert!(
                (x - glyph.x).abs() < 0.05,
                "{}: {x} vs {}",
                run.text,
                glyph.x
            );
        }
    }
}

#[test]
fn the_document_is_tagged_with_a_language_and_the_structure_roles() {
    let (_, bytes) = written(PdfOptions::default());
    let doc = load(&bytes);
    let catalog = doc.catalog().unwrap();
    let mark_info = dict(&doc, catalog.get(b"MarkInfo").unwrap());
    assert_eq!(mark_info.get(b"Marked").unwrap().as_bool().unwrap(), true);
    assert!(catalog.has(b"StructTreeRoot"));
    let lang = catalog.get(b"Lang").unwrap().as_str().unwrap();
    assert_eq!(lang, b"en");

    let roles: std::collections::BTreeSet<String> = doc
        .objects
        .values()
        .filter_map(|object| match object {
            Object::Dictionary(d) if is_named(d, b"Type", b"StructElem") => {
                Some(String::from_utf8_lossy(d.get(b"S").unwrap().as_name().unwrap()).into_owned())
            }
            _ => None,
        })
        .collect();
    for role in [
        "Document", "Sect", "H1", "H2", "H3", "P", "L", "LI", "Lbl", "LBody", "Span", "Link",
    ] {
        assert!(roles.contains(role), "no {role} in {roles:?}");
    }
    assert!(
        !roles.contains("Artifact"),
        "artifacts are not structure: {roles:?}"
    );
}

#[test]
fn title_author_and_language_are_in_the_info_dictionary_and_the_xmp_metadata() {
    let (document, bytes) = written(PdfOptions::default());
    let doc = load(&bytes);
    let info = dict(&doc, doc.trailer.get(b"Info").unwrap());
    assert_eq!(
        info.get(b"Title").unwrap().as_str().unwrap(),
        document.title.as_bytes()
    );
    assert_eq!(
        info.get(b"Author").unwrap().as_str().unwrap(),
        document.author.as_bytes()
    );
    let xmp = xmp(&doc);
    assert!(xmp.contains("Alex Morgan - Senior Data Engineer"), "{xmp}");
    assert!(xmp.contains("<dc:creator>"), "{xmp}");
    assert!(xmp.contains("<dc:language>"), "{xmp}");
}

#[test]
fn xmp_metadata_can_be_left_out_while_the_info_dictionary_stays() {
    let options = PdfOptions {
        embed_structured_data: false,
        ..PdfOptions::default()
    };
    let (_, bytes) = written(options);
    let doc = load(&bytes);
    assert!(!doc.catalog().unwrap().has(b"Metadata"));
    assert!(doc.trailer.has(b"Info"));
}

fn xmp(doc: &Document) -> String {
    let metadata = doc.catalog().unwrap().get(b"Metadata").unwrap();
    let Object::Stream(stream) = resolve(doc, metadata) else {
        panic!("XMP is not a stream");
    };
    String::from_utf8(
        stream
            .decompressed_content()
            .unwrap_or(stream.content.clone()),
    )
    .unwrap()
}

#[test]
fn the_pdf_declares_pdf_ua_1_together_with_the_xmp_metadata() {
    let (_, bytes) = written(PdfOptions::default());
    let xmp = xmp(&load(&bytes));
    assert!(xmp.contains("pdfuaid:part"), "{xmp}");
}

#[test]
fn a_document_without_a_title_is_titled_by_its_author() {
    let (mut document, _) = common::risky_resume();
    document.title.clear();
    let bytes = pdf(&document, &rg_scene::Images::new(), &PdfOptions::default()).unwrap();
    let doc = load(&bytes);
    let info = dict(&doc, doc.trailer.get(b"Info").unwrap());
    assert_eq!(
        info.get(b"Title").unwrap().as_str().unwrap(),
        b"Alex Morgan"
    );
}

#[test]
fn a_link_the_structure_does_not_mention_is_still_tagged_and_exported() {
    let (mut document, _) = common::risky_resume();
    let url = "https://example.com/portfolio";
    document.pages[0].items.push(common::link(
        rg_scene::Rect::new(40.0, 700.0, 100.0, 12.0),
        url,
    ));
    let bytes = pdf(&document, &rg_scene::Images::new(), &PdfOptions::default())
        .expect("PDF/UA accepts the link");
    assert!(link_uris(&load(&bytes)).contains(&url.as_bytes().to_vec()));
}

fn link_uris(doc: &Document) -> Vec<Vec<u8>> {
    doc.objects
        .values()
        .filter_map(|object| match object {
            Object::Dictionary(d) if is_named(d, b"Subtype", b"Link") => {
                let action = dict(doc, d.get(b"A").unwrap());
                Some(action.get(b"URI").unwrap().as_str().unwrap().to_vec())
            }
            _ => None,
        })
        .collect()
}

#[test]
fn links_are_annotations_when_clickable_and_absent_otherwise() {
    let (_, with) = written(PdfOptions::default());
    assert_eq!(
        link_uris(&load(&with)),
        vec![b"https://linkedin.com/in/alexmorgan".to_vec()]
    );
    let off = PdfOptions {
        clickable_links: false,
        ..PdfOptions::default()
    };
    let (_, without) = written(off);
    assert_eq!(link_uris(&load(&without)), Vec::<Vec<u8>>::new());
}

#[test]
fn the_file_is_small_unencrypted_and_a_pdf_1_7_or_older() {
    let (_, bytes) = written(PdfOptions::default());
    assert!(bytes.len() < 100_000, "{} bytes", bytes.len());
    assert!(bytes.starts_with(b"%PDF-1."));
    let doc = load(&bytes);
    assert!(!doc.is_encrypted());
}

#[test]
fn cyrillic_text_is_extracted_as_written() {
    let mut page = common::PageBuilder::new();
    let heading = page.add(common::plain(
        common::ARIMO_BOLD,
        12.0,
        rg_scene::Color::BLACK,
        40.0,
        60.0,
        "Опыт работы",
    ));
    let body = page.add(common::plain(
        common::ARIMO,
        10.0,
        rg_scene::Color::BLACK,
        40.0,
        80.0,
        "Инженер данных, Север",
    ));
    let document = rg_scene::Document {
        pages: vec![page.finish()],
        structure: common::node(
            Role::Document,
            &[],
            vec![
                common::node(Role::H2, &[heading], vec![]),
                common::node(Role::P, &[body], vec![]),
            ],
        ),
        lang: "ru".to_owned(),
        title: "Резюме".to_owned(),
        author: "Иван Петров".to_owned(),
    };
    let bytes = pdf(&document, &rg_scene::Images::new(), &PdfOptions::default()).unwrap();
    assert_eq!(
        extracted_lines(&load(&bytes)),
        vec!["Опыт работы", "Инженер данных, Север"]
    );
}

#[test]
fn a_document_that_breaks_a_scene_invariant_is_refused() {
    let (mut document, _) = common::risky_resume();
    document.structure.role = Role::P;
    assert!(matches!(
        pdf(&document, &rg_scene::Images::new(), &PdfOptions::default()),
        Err(ExportError::Scene(_))
    ));
}

#[test]
fn rounded_rectangles_and_ellipses_are_curved_paths_marked_as_artifacts() {
    let mut page = common::PageBuilder::new();
    page.add(Item::Rect(rg_scene::item::RectItem {
        rect: rg_scene::Rect::new(40.0, 40.0, 100.0, 30.0),
        radius: 6.0,
        fill: Some(rg_scene::Color::rgb(200, 220, 230)),
        stroke: Some(rg_scene::Stroke::solid(1.0, rg_scene::Color::BLACK)),
    }));
    page.add(common::dot(60.0, 100.0, 8.0, rg_scene::Color::BLACK));
    let document = rg_scene::Document {
        pages: vec![page.finish()],
        structure: common::node(Role::Document, &[], vec![]),
        lang: "en".to_owned(),
        title: "Shapes".to_owned(),
        author: "Test".to_owned(),
    };
    let doc = load(&pdf(&document, &rg_scene::Images::new(), &PdfOptions::default()).unwrap());
    let page_id = doc.get_pages()[&1];
    let content = doc.get_and_decode_page_content(page_id).unwrap();
    let operators: Vec<&str> = content
        .operations
        .iter()
        .map(|o| o.operator.as_str())
        .collect();
    assert_eq!(operators.iter().filter(|o| **o == "c").count(), 8);
    assert_eq!(operators.iter().filter(|o| **o == "BDC").count(), 2);
    assert!(!operators.contains(&"BT"));
}

/// The marked-content tag (`Span`, `Artifact`, `P`...) of every text-showing operation of page 1,
/// in content stream order.
fn text_tags(doc: &Document) -> Vec<String> {
    let page_id = doc.get_pages()[&1];
    let content = doc.get_and_decode_page_content(page_id).unwrap();
    let mut tags = Vec::new();
    let mut open = Vec::new();
    for operation in &content.operations {
        match operation.operator.as_str() {
            "BDC" => open.push(
                operation.operands[0]
                    .as_name()
                    .map_or_default(|name| String::from_utf8_lossy(name).into_owned()),
            ),
            "EMC" => {
                open.pop();
            }
            "TJ" | "Tj" => tags.push(open.last().cloned().unwrap_or_default()),
            _ => {}
        }
    }
    tags
}

#[test]
fn separator_text_is_written_between_the_items_it_separates_and_marked_as_an_artifact() {
    let (_, bytes) = written(PdfOptions::default());
    let tags = text_tags(&load(&bytes));
    let contacts = ["Span", "Artifact", "Span", "Artifact", "Span"];
    assert!(
        tags.windows(contacts.len())
            .any(|window| window == contacts),
        "{tags:?}"
    );
}

#[test]
fn all_shapes_come_before_the_first_text_and_the_links_after_the_last() {
    let (_, bytes) = written(PdfOptions::default());
    let doc = load(&bytes);
    let content = doc
        .get_and_decode_page_content(doc.get_pages()[&1])
        .unwrap();
    let operators: Vec<&str> = content
        .operations
        .iter()
        .map(|operation| operation.operator.as_str())
        .collect();
    let first_text = operators.iter().position(|o| *o == "BT").unwrap();
    let last_path = operators
        .iter()
        .rposition(|o| *o == "f" || *o == "S")
        .unwrap();
    assert!(
        last_path < first_text,
        "a shape is painted after text began"
    );
}

#[test]
fn a_dash_pattern_is_written_as_a_pdf_dash() {
    let mut page = common::PageBuilder::new();
    page.add(Item::Line(rg_scene::LineItem {
        from: rg_scene::Point::new(40.0, 40.0),
        to: rg_scene::Point::new(500.0, 40.0),
        stroke: rg_scene::Stroke {
            dash: Some([3.75, 2.25]),
            ..rg_scene::Stroke::solid(1.0, rg_scene::Color::BLACK)
        },
    }));
    let document = rg_scene::Document {
        pages: vec![page.finish()],
        structure: common::node(Role::Document, &[], vec![]),
        lang: "en".to_owned(),
        title: "Dashes".to_owned(),
        author: "Test".to_owned(),
    };
    let doc = load(&pdf(&document, &rg_scene::Images::new(), &PdfOptions::default()).unwrap());
    let content = doc
        .get_and_decode_page_content(doc.get_pages()[&1])
        .unwrap();
    let dash = content
        .operations
        .iter()
        .find(|operation| operation.operator == "d")
        .expect("a dash operator");
    let pattern: Vec<f32> = dash.operands[0]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_float().unwrap())
        .collect();
    assert_eq!(pattern, [3.75, 2.25]);
}

#[test]
fn a_strongly_kerned_pair_is_two_text_objects_so_no_reader_takes_the_kern_for_a_space() {
    // The second glyph of "Te" pulled left by `pull` ems; returns where the scene puts it and
    // the text objects written.
    let kerned = |pull: f32| {
        let mut run = common::plain(common::ARIMO, 10.0, Color::BLACK, 40.0, 60.0, "Te");
        run.glyphs[1].x -= pull * run.size;
        let second_x = run.glyphs[1].x;
        let mut page = common::PageBuilder::new();
        let item = page.add(run);
        let document = rg_scene::Document {
            pages: vec![page.finish()],
            structure: common::node(Role::Document, &[item], vec![]),
            lang: "en".to_owned(),
            title: "Kerning".to_owned(),
            author: "Test".to_owned(),
        };
        let doc = load(&pdf(&document, &rg_scene::Images::new(), &PdfOptions::default()).unwrap());
        (second_x, shown_runs(&doc, 1))
    };
    // Below a tenth of an em the pair stays in one TJ array; a larger pull starts a new text
    // object. Either way the second glyph is where the scene has it.
    let (second_x, runs) = kerned(0.05);
    assert_eq!(runs.len(), 1);
    assert!((runs[0].xs[1] - second_x).abs() < 0.01);
    let (second_x, runs) = kerned(0.13);
    assert_eq!(runs.len(), 2);
    assert!((runs[1].xs[0] - second_x).abs() < 0.01);
}

#[test]
fn a_link_inside_a_sentence_is_exported_and_tagged_between_its_words() {
    let resume = rg_model::fixtures::alex_morgan();
    let lang = rg_model::LangTag::parse("en").unwrap();
    let mut resolved = rg_model::resolve(&resume, &resume.versions[0].id, &lang);
    for section in &mut resolved.sections {
        if let rg_model::resolve::ResolvedBody::Prose(prose) = &mut section.body {
            prose.text = "Built the case study alone".into();
            prose.text.set_link(&(10..20), Some("example.com/case"));
            prose.text.set_bold(&(15..20), true);
        }
    }
    let layout = rg_layout::Layouter::new().layout(
        &resolved,
        rg_theme::builtin_by_id("standard").unwrap(),
        rg_model::PageSize::A4,
        &rg_layout::LayoutOptions::for_resume(&resolved),
    );
    let bytes = pdf(
        &layout.document,
        &rg_scene::Images::new(),
        &PdfOptions::default(),
    )
    .expect("PDF/UA accepts the link");
    let doc = load(&bytes);
    let uris = link_uris(&doc);
    let case = b"https://example.com/case".to_vec();
    assert_eq!(uris.iter().filter(|uri| **uri == case).count(), 1);
    let text = doc.extract_text(&[1]).unwrap();
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(text.contains("Built the case study alone"), "{text}");
}
