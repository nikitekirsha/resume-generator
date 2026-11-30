//! Each kind of source: a Word document, the `LinkedIn` archive, a PDF without text, a JSON backup.

mod common;

use std::io::{Cursor, Write};

use common::{en, import_source, options};
use pretty_assertions::assert_eq;
use rg_import::{DoubtKind, ImportError, ImportSource, import, original_text};
use rg_model::fixtures::alex_morgan;
use rg_model::{
    Contact, DateEnd, DateRange, LinkKind, PartialDate, SectionBody, SectionKind, SeededIds,
    SourceKind, validate,
};
use zip::write::SimpleFileOptions;

fn zip_of(files: &[(&str, &str)]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in files {
        writer
            .start_file(*name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(content.as_bytes()).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

const W: &str = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"";

fn styles_xml() -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<w:styles {W}>
  <w:style w:type="paragraph" w:styleId="Title"><w:name w:val="Title"/></w:style>
  <w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/></w:style>
  <w:style w:type="paragraph" w:styleId="Heading2"><w:name w:val="heading 2"/></w:style>
  <w:style w:type="paragraph" w:styleId="SectionTitle"><w:name w:val="Section Title"/><w:basedOn w:val="Heading1"/></w:style>
  <w:style w:type="paragraph" w:styleId="ListParagraph"><w:name w:val="List Paragraph"/></w:style>
</w:styles>"#
    )
}

fn paragraph(style: Option<&str>, numbered: bool, runs: &str) -> String {
    let style = style.map_or(String::new(), |s| format!(r#"<w:pStyle w:val="{s}"/>"#));
    let numbering = if numbered {
        r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr>"#
    } else {
        ""
    };
    format!("<w:p><w:pPr>{style}{numbering}</w:pPr>{runs}</w:p>")
}

fn run(text: &str) -> String {
    format!(r#"<w:r><w:t xml:space="preserve">{text}</w:t></w:r>"#)
}

fn docx() -> Vec<u8> {
    let body = [
        paragraph(Some("Title"), false, &run("Alex Morgan")),
        paragraph(None, false, &run("Senior Data Engineer")),
        paragraph(
            None,
            false,
            &run("Berlin, Germany | alex.morgan@example.com | +49 1512 3456789"),
        ),
        paragraph(Some("Heading1"), false, &run("Experience")),
        paragraph(
            Some("Heading2"),
            false,
            &format!(
                "{}<w:r><w:tab/></w:r>{}",
                run("Data Engineer, Clinic Labs"),
                run("Jun 2018 \u{2013} Feb 2021")
            ),
        ),
        paragraph(
            Some("ListParagraph"),
            true,
            &run("Built a streaming ingest &amp; reports"),
        ),
        paragraph(
            Some("ListParagraph"),
            true,
            &run("Reduced warehouse spend by 28%"),
        ),
        paragraph(Some("SectionTitle"), false, &run("Skills")),
        paragraph(None, false, &run("Languages: Python, SQL")),
        paragraph(Some("Heading1"), false, &run("Education")),
        paragraph(
            None,
            false,
            &run("BSc Computer Science, TU Berlin<w:br/>2012 \u{2013} 2016"),
        ),
    ]
    .concat();
    let document = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><w:document {W}><w:body>{body}</w:body></w:document>"#
    );
    zip_of(&[
        ("word/document.xml", &document),
        ("word/styles.xml", &styles_xml()),
    ])
}

#[test]
fn a_docx_imports_headings_lists_and_dates() {
    let draft = import_source(ImportSource::Docx(docx()));
    let resume = &draft.resume;
    assert_eq!(validate(resume), vec![]);
    assert_eq!(resume.header.name.get(&en()), Some("Alex Morgan"));
    assert_eq!(
        resume.header.headline.get(&en()),
        Some("Senior Data Engineer")
    );
    assert_eq!(resume.contacts.len(), 3);
    let kinds: Vec<_> = resume.sections.iter().map(|s| s.kind).collect();
    assert_eq!(
        kinds,
        [
            SectionKind::Experience,
            SectionKind::Skills,
            SectionKind::Education
        ]
    );
    let SectionBody::Entries(jobs) = &resume.sections[0].body else {
        panic!("experience holds entries");
    };
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].title.get(&en()), Some("Data Engineer"));
    assert_eq!(jobs[0].organization.get(&en()), Some("Clinic Labs"));
    assert_eq!(
        jobs[0].dates,
        DateRange {
            start: Some(PartialDate {
                year: 2018,
                month: Some(6)
            }),
            end: DateEnd::Date(PartialDate {
                year: 2021,
                month: Some(2)
            }),
        }
    );
    let bullets: Vec<_> = jobs[0]
        .bullets
        .iter()
        .map(|b| b.text.get(&en()).unwrap())
        .collect();
    assert_eq!(
        bullets,
        [
            "Built a streaming ingest & reports",
            "Reduced warehouse spend by 28%"
        ]
    );
    let SectionBody::Entries(schools) = &resume.sections[2].body else {
        panic!("education holds entries");
    };
    assert_eq!(schools[0].title.get(&en()), Some("BSc Computer Science"));
    assert_eq!(
        schools[0].dates.end,
        DateEnd::Date(PartialDate {
            year: 2016,
            month: None
        })
    );
    assert_eq!(draft.original.as_ref().unwrap().file_name, "original.docx");
}

#[test]
fn a_zip_that_is_not_a_document_is_an_error() {
    let result = import(
        ImportSource::Docx(zip_of(&[("readme.txt", "hello")])),
        &mut SeededIds::new(1),
        &options(),
    );
    assert!(matches!(result, Err(ImportError::InvalidDocx(_))));
    let result = import(
        ImportSource::Docx(b"not a zip".to_vec()),
        &mut SeededIds::new(1),
        &options(),
    );
    assert!(matches!(result, Err(ImportError::InvalidDocx(_))));
}

fn linkedin_zip() -> Vec<u8> {
    let profile = "First Name,Last Name,Maiden Name,Address,Birth Date,Headline,Summary,Industry,Zip Code,Geo Location,Twitter Handles,Websites,Instant Messengers\n\
Alex,Morgan,,,,Senior Data Engineer,Builds data platforms.,Technology,10115,\"Berlin, Berlin, Germany\",,\"[PERSONAL:https://alexmorgan.dev],[OTHER:github.com/amorgan]\",\n";
    let positions = "Company Name,Title,Description,Location,Started On,Finished On\n\
Northwind Logistics,Senior Data Engineer,\"Designed the warehouse.\n- Cut load time\n- Moved jobs to dbt\",\"Berlin, Germany\",Mar 2021,\n\
Clinic Labs,Data Engineer,Built a streaming ingest.,Remote,Jun 2018,Feb 2021\n";
    let education = "School Name,Start Date,End Date,Notes,Degree Name,Activities\n\
Technical University of Berlin,2012,2016,,BSc Computer Science,\n";
    let skills = "Name\nPython\nSQL\nScala\nGo\nSpark\nFlink\nKafka\ndbt\nAirflow\nAWS\n";
    zip_of(&[
        ("Basic_LinkedInDataExport/Profile.csv", profile),
        ("Basic_LinkedInDataExport/Positions.csv", positions),
        ("Basic_LinkedInDataExport/Education.csv", education),
        ("Basic_LinkedInDataExport/Skills.csv", skills),
        (
            "Basic_LinkedInDataExport/Connections.csv",
            "First Name,Last Name\nA,B\n",
        ),
    ])
}

#[test]
fn a_linkedin_archive_imports_profile_positions_education_and_skills() {
    let draft = import_source(ImportSource::LinkedInZip(linkedin_zip()));
    let resume = &draft.resume;
    assert_eq!(validate(resume), vec![]);
    assert_eq!(resume.header.name.get(&en()), Some("Alex Morgan"));
    assert_eq!(
        resume.header.headline.get(&en()),
        Some("Senior Data Engineer")
    );
    let kinds: Vec<_> = resume.sections.iter().map(|s| s.kind).collect();
    assert_eq!(
        kinds,
        [
            SectionKind::Summary,
            SectionKind::Experience,
            SectionKind::Education,
            SectionKind::Skills
        ]
    );
    assert!(resume.contacts.iter().any(|c| matches!(
        c,
        Contact::Location { text, .. } if text.get(&en()) == Some("Berlin, Germany")
    )));
    assert!(resume.contacts.iter().any(|c| matches!(
        c,
        Contact::Link { kind: LinkKind::GitHub, url, .. } if url == "github.com/amorgan"
    )));
    let SectionBody::Entries(jobs) = &resume.sections[1].body else {
        panic!("experience holds entries");
    };
    assert_eq!(jobs[0].organization.get(&en()), Some("Northwind Logistics"));
    assert_eq!(jobs[0].place.get(&en()), Some("Berlin, Germany"));
    assert_eq!(
        jobs[0].description.get(&en()),
        Some("Designed the warehouse.")
    );
    assert_eq!(jobs[0].bullets.len(), 2);
    assert_eq!(
        jobs[0].dates,
        DateRange {
            start: Some(PartialDate {
                year: 2021,
                month: Some(3)
            }),
            end: DateEnd::Present,
        }
    );
    assert_eq!(
        jobs[1].dates.end,
        DateEnd::Date(PartialDate {
            year: 2021,
            month: Some(2)
        })
    );
    let SectionBody::Entries(schools) = &resume.sections[2].body else {
        panic!("education holds entries");
    };
    assert_eq!(schools[0].title.get(&en()), Some("BSc Computer Science"));
    assert_eq!(
        schools[0].organization.get(&en()),
        Some("Technical University of Berlin")
    );
    let SectionBody::SkillGroups(groups) = &resume.sections[3].body else {
        panic!("skills hold groups");
    };
    assert_eq!(groups[0].skills.len(), 10);
    assert!(draft.doubts().any(|d| d.kind == DoubtKind::GroupedSkills));
    assert_eq!(
        draft.original.as_ref().unwrap().kind,
        SourceKind::LinkedInZip
    );
}

#[test]
fn a_zip_without_the_profile_files_is_not_a_linkedin_export() {
    let result = import(
        ImportSource::LinkedInZip(zip_of(&[("Connections.csv", "First Name\nA\n")])),
        &mut SeededIds::new(1),
        &options(),
    );
    assert!(matches!(result, Err(ImportError::InvalidLinkedIn(_))));
}

/// A one-page PDF that shows a single picture and no text.
fn scanned_pdf() -> Vec<u8> {
    use krilla::Document;
    use krilla::geom::Size;
    use krilla::image::Image;
    use krilla::page::PageSettings;
    let mut document = Document::new();
    let mut page = document.start_page_with(PageSettings::from_wh(595.0, 842.0).unwrap());
    let mut surface = page.surface();
    let pixels = vec![200u8; 4 * 8 * 8];
    surface.draw_image(
        Image::from_rgba8(pixels, 8, 8),
        Size::from_wh(595.0, 842.0).unwrap(),
    );
    surface.finish();
    page.finish();
    document.finish().unwrap()
}

#[test]
fn a_pdf_with_only_a_picture_has_no_text_layer() {
    let result = import(
        ImportSource::Pdf(scanned_pdf()),
        &mut SeededIds::new(1),
        &options(),
    );
    assert!(matches!(result, Err(ImportError::NoTextLayer)));
}

#[test]
fn a_file_that_is_not_a_pdf_is_an_invalid_pdf() {
    let result = import(
        ImportSource::Pdf(b"hello".to_vec()),
        &mut SeededIds::new(1),
        &options(),
    );
    assert!(matches!(result, Err(ImportError::InvalidPdf(_))));
}

#[test]
fn a_json_backup_goes_through_the_store_migration_and_keeps_its_ids() {
    let resume = alex_morgan();
    let json = resume.to_json_pretty().unwrap();
    let draft = import_source(ImportSource::Json(json.into_bytes()));
    assert_eq!(draft.resume, resume);
    assert_eq!(draft.doubts().count(), 0);
    assert!(draft.original.is_none());
    assert_eq!(draft.review.len(), 3 + resume.sections.len());
}

#[test]
fn a_json_backup_of_a_newer_schema_or_of_another_shape_is_refused() {
    let mut value: serde_json::Value =
        serde_json::from_str(&alex_morgan().to_json_pretty().unwrap()).unwrap();
    value["schema_version"] = serde_json::json!(99);
    let result = import(
        ImportSource::Json(value.to_string().into_bytes()),
        &mut SeededIds::new(1),
        &options(),
    );
    assert!(matches!(result, Err(ImportError::InvalidBackup(_))));
    let result = import(
        ImportSource::Json(b"{\"hello\": 1}".to_vec()),
        &mut SeededIds::new(1),
        &options(),
    );
    assert!(matches!(result, Err(ImportError::InvalidBackup(_))));
    let result = import(
        ImportSource::Json(b"nope".to_vec()),
        &mut SeededIds::new(1),
        &options(),
    );
    assert!(matches!(result, Err(ImportError::InvalidJson(_))));
}

#[test]
fn the_original_text_of_each_kind_of_source_is_what_was_read() {
    let now = options().now;
    let draft = import_source(ImportSource::Docx(docx()));
    let text = original_text(draft.original.as_ref().unwrap(), now).unwrap();
    assert!(text.lines().next().unwrap().contains("Alex Morgan"));
    assert!(text.contains("EXPERIENCE") || text.contains("Experience"));

    let draft = import_source(ImportSource::Text("Alex Morgan\nEXPERIENCE\n".to_owned()));
    let text = original_text(draft.original.as_ref().unwrap(), now).unwrap();
    assert_eq!(text, "Alex Morgan\nEXPERIENCE\n");

    let original = rg_import::OriginalFile {
        kind: SourceKind::Json,
        file_name: "original.json".to_owned(),
        bytes: Vec::new(),
    };
    assert_eq!(original_text(&original, now).unwrap(), "");
}
