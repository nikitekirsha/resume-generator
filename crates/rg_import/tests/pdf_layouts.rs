//! PDFs not written by this application: a standard font without a width table, text placed with
//! absolute positions, two columns.

mod common;

use common::{en, import_source};
use lopdf::content::{Content, Operation};
use lopdf::{Document, Object, Stream, dictionary};
use pretty_assertions::assert_eq;
use rg_import::ImportSource;
use rg_model::{Contact, SectionBody, SectionKind, validate};

/// One line of text: left edge, baseline from the bottom of the page, size, text in Latin-1.
struct Placed(f32, f32, f32, &'static str);

fn latin1(text: &str) -> Vec<u8> {
    text.chars()
        .map(|c| match c {
            '\u{2013}' => 0x96,
            c => u8::try_from(u32::from(c)).expect("Latin-1 text"),
        })
        .collect()
}

/// A one-page PDF in Helvetica with `WinAnsiEncoding` and no `Widths`, like many generators write.
fn pdf_of(lines: &[Placed]) -> Vec<u8> {
    let mut document = Document::with_version("1.5");
    let pages_id = document.new_object_id();
    let font_id = document.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
        "Encoding" => "WinAnsiEncoding",
    });
    let resources_id = document.add_object(dictionary! {
        "Font" => dictionary! { "F1" => font_id },
    });
    let mut operations = Vec::new();
    for Placed(x, y, size, text) in lines {
        operations.push(Operation::new("BT", vec![]));
        operations.push(Operation::new("Tf", vec!["F1".into(), (*size).into()]));
        operations.push(Operation::new("Td", vec![(*x).into(), (*y).into()]));
        operations.push(Operation::new(
            "Tj",
            vec![Object::string_literal(latin1(text))],
        ));
        operations.push(Operation::new("ET", vec![]));
    }
    let content_id = document.add_object(Stream::new(
        dictionary! {},
        Content { operations }.encode().unwrap(),
    ));
    let leaf_id = document.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "Contents" => content_id,
        "Resources" => resources_id,
        "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
    });
    document.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => vec![leaf_id.into()],
            "Count" => 1,
        }),
    );
    let catalog_id = document.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    document.trailer.set("Root", catalog_id);
    let mut bytes = Vec::new();
    document.save_to(&mut bytes).unwrap();
    bytes
}

#[test]
fn a_standard_font_without_widths_gives_words_accents_and_dates() {
    let pdf = pdf_of(&[
        Placed(56.0, 780.0, 22.0, "Jürgen Müller"),
        Placed(56.0, 760.0, 11.0, "Softwareentwickler"),
        Placed(56.0, 745.0, 9.0, "München, Deutschland | jm@example.de"),
        Placed(56.0, 710.0, 12.0, "Berufserfahrung"),
        Placed(56.0, 690.0, 10.0, "Entwickler, Beispiel GmbH"),
        Placed(430.0, 690.0, 10.0, "03/2019 – heute"),
        Placed(
            56.0,
            674.0,
            9.0,
            "- Aufbau der Datenplattform für die Abrechnung",
        ),
        Placed(56.0, 640.0, 12.0, "Ausbildung"),
        Placed(56.0, 620.0, 10.0, "BSc Informatik, TU München"),
        Placed(430.0, 620.0, 10.0, "2012 – 2016"),
    ]);
    let draft = import_source(ImportSource::Pdf(pdf));
    let resume = &draft.resume;
    assert_eq!(validate(resume), vec![]);
    assert_eq!(resume.languages.primary.as_str(), "de");
    let de = resume.languages.primary.clone();
    assert_eq!(resume.header.name.get(&de), Some("Jürgen Müller"));
    assert_eq!(resume.header.headline.get(&de), Some("Softwareentwickler"));
    assert!(
        resume
            .contacts
            .iter()
            .any(|c| matches!(c, Contact::Email { address, .. } if address == "jm@example.de"))
    );
    let kinds: Vec<_> = resume.sections.iter().map(|s| s.kind).collect();
    assert_eq!(kinds, [SectionKind::Experience, SectionKind::Education]);
    let SectionBody::Entries(jobs) = &resume.sections[0].body else {
        panic!("experience holds entries");
    };
    assert_eq!(jobs[0].title.get(&de), Some("Entwickler"));
    assert_eq!(jobs[0].organization.get(&de), Some("Beispiel GmbH"));
    assert_eq!(jobs[0].dates.end, rg_model::DateEnd::Present);
    assert_eq!(jobs[0].bullets.len(), 1);
    assert_eq!(draft.stats.pages, Some(1));
    assert!(!draft.stats.cut_short, "a resume is read whole");
}

#[test]
fn a_page_with_a_sidebar_is_read_column_by_column() {
    let mut lines = vec![
        Placed(56.0, 790.0, 22.0, "Alex Morgan"),
        Placed(56.0, 772.0, 11.0, "Senior Data Engineer"),
    ];
    // Left sidebar: skills. Right column: experience.
    let sidebar = [
        "Skills",
        "Python, SQL, Scala",
        "Spark, Flink, Kafka",
        "Languages",
        "English (fluent)",
        "German (native)",
        "Contact",
        "alex@example.com",
        "Berlin, Germany",
        "github.com/amorgan",
    ];
    for (i, text) in (0u8..).zip(sidebar.iter()) {
        lines.push(Placed(56.0, 700.0 - 16.0 * f32::from(i), 10.0, text));
    }
    let main = [
        "Experience",
        "Data Engineer, Clinic Labs",
        "Jun 2018 - Feb 2021",
        "- Built a streaming ingest for clinic events",
        "- Reduced warehouse spend by 28 percent",
        "Junior Analyst, Brightpath",
        "Sep 2016 - May 2018",
        "- Automated weekly reporting in Python",
        "Education",
        "BSc Computer Science, TU Berlin",
    ];
    for (i, text) in (0u8..).zip(main.iter()) {
        lines.push(Placed(250.0, 700.0 - 16.0 * f32::from(i), 10.0, text));
    }
    let draft = import_source(ImportSource::Pdf(pdf_of(&lines)));
    let resume = &draft.resume;
    assert_eq!(resume.header.name.get(&en()), Some("Alex Morgan"));
    let kinds: Vec<_> = resume.sections.iter().map(|s| s.kind).collect();
    assert_eq!(
        kinds,
        [
            SectionKind::Skills,
            SectionKind::Languages,
            SectionKind::Experience,
            SectionKind::Education
        ]
    );
    let SectionBody::Entries(jobs) = &resume.sections[2].body else {
        panic!("experience holds entries");
    };
    assert_eq!(jobs.len(), 2);
    assert_eq!(jobs[0].bullets.len(), 2);
}

#[test]
fn text_drawn_inside_a_form_xobject_is_read() {
    let mut document = Document::with_version("1.5");
    let pages_id = document.new_object_id();
    let font_id = document.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica",
        "Encoding" => "WinAnsiEncoding",
    });
    let text = |y: f32, s: &'static str| {
        vec![
            Operation::new("BT", vec![]),
            Operation::new("Tf", vec!["F1".into(), 12.into()]),
            Operation::new("Td", vec![56.into(), y.into()]),
            Operation::new("Tj", vec![Object::string_literal(s)]),
            Operation::new("ET", vec![]),
        ]
    };
    let operations: Vec<Operation> =
        [text(780.0, "Alex Morgan"), text(760.0, "Data Engineer")].concat();
    let mut form = Stream::new(
        dictionary! {
            "Type" => "XObject", "Subtype" => "Form",
            "BBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
            "Resources" => dictionary! { "Font" => dictionary! { "F1" => font_id } },
        },
        Content { operations }.encode().unwrap(),
    );
    form.allows_compression = false;
    let form_id = document.add_object(form);
    let content_id = document.add_object(Stream::new(
        dictionary! {},
        Content {
            operations: vec![Operation::new("Do", vec!["X1".into()])],
        }
        .encode()
        .unwrap(),
    ));
    let leaf_id = document.add_object(dictionary! {
        "Type" => "Page", "Parent" => pages_id, "Contents" => content_id,
        "Resources" => dictionary! { "XObject" => dictionary! { "X1" => form_id } },
        "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
    });
    document.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages", "Kids" => vec![leaf_id.into()], "Count" => 1,
        }),
    );
    let catalog_id = document.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    document.trailer.set("Root", catalog_id);
    let mut bytes = Vec::new();
    document.save_to(&mut bytes).unwrap();
    let draft = import_source(ImportSource::Pdf(bytes));
    assert_eq!(draft.resume.header.name.get(&en()), Some("Alex Morgan"));
    assert_eq!(
        draft.resume.header.headline.get(&en()),
        Some("Data Engineer")
    );
}
