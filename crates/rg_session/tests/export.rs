//! Exports: PDF, ZIP, plain text, JSON; each keeps a snapshot first.

mod common;

use std::io::Read;

use common::env;
use pretty_assertions::assert_eq;
use rg_model::{FieldKind, FieldRef, NodeId, Resume};
use rg_session::{ExportOptions, Intent, Session, SessionError, TextTarget};
use rg_store::SnapshotReason;

fn snapshots(session: &Session) -> Vec<(SnapshotReason, Option<String>)> {
    session
        .history()
        .unwrap()
        .into_iter()
        .map(|s| (s.reason, s.detail))
        .collect()
}

fn pdf_pages(bytes: &[u8]) -> usize {
    assert!(bytes.starts_with(b"%PDF-"));
    lopdf::Document::load_mem(bytes).unwrap().get_pages().len()
}

fn remove_name(session: &mut Session) {
    session
        .apply(Intent::SetText {
            field: FieldRef::new(NodeId::header(), FieldKind::Name),
            value: String::new(),
            target: TextTarget::Shared,
        })
        .unwrap();
}

#[test]
fn a_pdf_of_the_open_version_is_a_valid_file_named_after_the_template() {
    let env = env();
    let mut session = env.open_sample();
    let file = session.export_pdf(&ExportOptions::default()).unwrap();
    assert_eq!(file.file_name, "Alex Morgan - Senior.pdf");
    assert_eq!(pdf_pages(&file.bytes), session.page().report.pages);
    let document = lopdf::Document::load_mem(&file.bytes).unwrap();
    assert!(document.catalog().unwrap().has(b"StructTreeRoot"), "tagged");
}

#[test]
fn a_snapshot_before_export_is_written_before_the_pdf() {
    let env = env();
    let mut session = env.open_sample();
    assert_eq!(snapshots(&session), vec![]);
    session.export_pdf(&ExportOptions::default()).unwrap();
    assert_eq!(
        snapshots(&session),
        vec![(SnapshotReason::BeforeExport, Some("PDF, Senior".into()))]
    );
}

#[test]
fn the_snapshot_holds_the_unsaved_state_at_the_moment_of_the_export() {
    let env = env();
    let mut session = env.open_sample();
    session
        .apply(Intent::RenameResume {
            name: "Not saved yet".into(),
        })
        .unwrap();
    session.export_pdf(&ExportOptions::default()).unwrap();
    let snapshot = session.history().unwrap().remove(0);
    let store = rg_store::Store::open(env.dir.path(), env.clock.clone()).unwrap();
    let kept = store
        .read_snapshot(&session.resume().id, &snapshot.id)
        .unwrap();
    assert_eq!(kept.name, "Not saved yet");
}

#[test]
fn a_pdf_is_refused_while_the_check_has_errors_and_no_snapshot_is_written() {
    let env = env();
    let mut session = env.open_sample();
    remove_name(&mut session);
    let error = session.export_pdf(&ExportOptions::default()).unwrap_err();
    let SessionError::NotReady(reasons) = error else {
        panic!("{error:?}");
    };
    assert_ne!(reasons.len(), 0);
    assert_eq!(snapshots(&session), vec![]);
}

#[test]
fn an_emoji_is_a_check_error_that_opens_its_field_and_blocks_the_pdf() {
    let env = env();
    let mut session = env.open_sample();
    let name = FieldRef::new(NodeId::header(), FieldKind::Name);
    session
        .apply(Intent::SetText {
            field: name.clone(),
            value: "Alex \u{1F600} Morgan".into(),
            target: TextTarget::Shared,
        })
        .unwrap();
    let check = session.check().clone();
    let finding = check
        .errors
        .iter()
        .find(|f| f.rule == rg_check::Rule::UnprintableCharacters)
        .expect("the emoji is an error");
    assert_eq!(finding.title, "1 character can't be printed: \u{1F600}");
    assert_eq!(finding.targets, [rg_check::Target::Field(name)]);
    assert!(!check.ready);
    let error = session.export_pdf(&ExportOptions::default()).unwrap_err();
    let SessionError::NotReady(reasons) = error else {
        panic!("{error:?}");
    };
    assert_eq!(reasons, ["1 character can't be printed: \u{1F600}"]);
}

#[test]
fn a_tab_or_a_control_character_in_a_text_prints_as_a_gap_or_nothing_and_the_pdf_is_written() {
    let env = env();
    let mut session = env.open_sample();
    session
        .apply(Intent::SetText {
            field: FieldRef::new(NodeId::header(), FieldKind::Name),
            value: "\u{FEFF}Alex\tMorgan\0".into(),
            target: TextTarget::Shared,
        })
        .unwrap();
    assert!(session.check().ready, "{:?}", session.check().errors);
    let file = session.export_pdf(&ExportOptions::default()).unwrap();
    assert_eq!(pdf_pages(&file.bytes), session.page().report.pages);
    assert!(session.plain_text().starts_with("Alex Morgan\n"));
}

#[test]
fn the_template_fills_in_language_and_date_and_is_made_safe() {
    let env = env();
    let mut session = env.open_sample();
    let options = ExportOptions {
        file_name_template: "{name}/{version} {language} {date}.pdf".into(),
        ..ExportOptions::default()
    };
    assert_eq!(
        session.pdf_file_name(&options),
        "Alex Morgan-Senior en 2026-11-21.pdf"
    );
    let senior = session.version().clone();
    session
        .apply(Intent::RenameVersion {
            version: senior,
            name: "Con: <Lead>".into(),
        })
        .unwrap();
    assert_eq!(
        session
            .export_pdf(&ExportOptions::default())
            .unwrap()
            .file_name,
        "Alex Morgan - Con- -Lead-.pdf"
    );
}

#[test]
fn links_and_structured_data_follow_the_options() {
    let env = env();
    let mut session = env.open_sample();
    let annotations = |bytes: &[u8]| -> usize {
        let document = lopdf::Document::load_mem(bytes).unwrap();
        document
            .get_pages()
            .values()
            .map(|id| document.get_page_annotations(*id).map_or(0, |a| a.len()))
            .sum()
    };
    let with = session.export_pdf(&ExportOptions::default()).unwrap();
    let without = session
        .export_pdf(&ExportOptions {
            clickable_links: false,
            embed_structured_data: false,
            ..ExportOptions::default()
        })
        .unwrap();
    assert!(annotations(&with.bytes) > 0);
    assert_eq!(annotations(&without.bytes), 0);
    let metadata = |bytes: &[u8]| {
        lopdf::Document::load_mem(bytes)
            .unwrap()
            .catalog()
            .unwrap()
            .has(b"Metadata")
    };
    assert!(metadata(&with.bytes));
    assert!(!metadata(&without.bytes));
}

#[test]
fn the_pdf_can_be_written_to_a_path_creating_the_folder() {
    let env = env();
    let mut session = env.open_sample();
    let path = env.dir.path().join("out").join("cv.pdf");
    session
        .export_pdf_to(&path, &ExportOptions::default())
        .unwrap();
    assert_eq!(pdf_pages(&std::fs::read(path).unwrap()), 1);
}

fn zip_names(bytes: &[u8]) -> Vec<String> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut names = Vec::new();
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        let mut head = [0_u8; 5];
        file.read_exact(&mut head).unwrap();
        let name = file.name().unwrap().into_owned();
        assert_eq!(&head, b"%PDF-", "{name}");
        names.push(name);
    }
    names.sort();
    names
}

#[test]
fn the_zip_holds_every_version_in_every_language_with_template_names() {
    let env = env();
    let mut session = env.open_sample();
    let options = ExportOptions {
        file_name_template: "{name} - {version} ({language}).pdf".into(),
        ..ExportOptions::default()
    };
    let zip = session.export_all_zip(&options).unwrap();
    assert_eq!(zip.file_name, "Data engineer - all versions.zip");
    assert_eq!(
        zip_names(&zip.bytes),
        [
            "Alex Morgan - Platform \u{b7} Stripe (de).pdf",
            "Alex Morgan - Platform \u{b7} Stripe (en).pdf",
            "Alex Morgan - Senior (de).pdf",
            "Alex Morgan - Senior (en).pdf",
            "Alex Morgan - Startup (de).pdf",
            "Alex Morgan - Startup (en).pdf",
        ]
    );
    assert_eq!(
        snapshots(&session),
        vec![(SnapshotReason::BeforeExport, Some("ZIP, 6 PDFs".into()))]
    );
}

#[test]
fn names_that_repeat_in_the_zip_get_a_counter() {
    let env = env();
    let mut session = env.open_sample();
    let zip = session.export_all_zip(&ExportOptions::default()).unwrap();
    let names = zip_names(&zip.bytes);
    assert_eq!(names.len(), 6);
    assert!(names.contains(&"Alex Morgan - Senior.pdf".to_owned()));
    assert!(names.contains(&"Alex Morgan - Senior (2).pdf".to_owned()));
}

#[test]
fn a_zip_is_refused_when_any_version_has_errors_and_it_says_which() {
    let env = env();
    let mut session = env.open_sample();
    session
        .apply(Intent::SetIncluded {
            node: NodeId::contacts(),
            included: false,
        })
        .unwrap();
    // Hide every section in Senior: a version without sections cannot be exported.
    let sections: Vec<_> = session
        .resume()
        .sections
        .iter()
        .map(|s| s.id.clone())
        .collect();
    for node in sections {
        session
            .apply(Intent::SetIncluded {
                node,
                included: false,
            })
            .unwrap();
    }
    let error = session
        .export_all_zip(&ExportOptions::default())
        .unwrap_err();
    let SessionError::NotReady(reasons) = error else {
        panic!("{error:?}");
    };
    assert!(
        reasons.iter().all(|r| r.starts_with("Senior (")),
        "{reasons:?}"
    );
    assert_eq!(snapshots(&session), vec![]);
}

#[test]
fn plain_text_is_what_a_parser_receives_in_reading_order() {
    let env = env();
    let mut session = env.open_sample();
    let text = session.plain_text();
    let mut lines = text.lines();
    assert_eq!(lines.next(), Some("Alex Morgan"));
    assert_eq!(lines.next(), Some("Senior Data Engineer"));
    let summary = text.find("Summary").unwrap();
    let experience = text.find("Experience").unwrap();
    assert!(summary < experience);
    assert!(text.contains("alex.morgan@example.com"));
    assert!(text.contains("- "), "bullets");
    assert_eq!(snapshots(&session), vec![], "reading it is not an export");
}

#[test]
fn the_json_copy_is_the_whole_resume_as_it_is_now() {
    let env = env();
    let mut session = env.open_sample();
    session
        .apply(Intent::RenameResume {
            name: "Copy me".into(),
        })
        .unwrap();
    let file = session.export_json().unwrap();
    assert_eq!(file.file_name, "Copy me.json");
    let text = String::from_utf8(file.bytes).unwrap();
    assert!(text.ends_with("}\n"));
    let read: Resume = serde_json::from_str(&text).unwrap();
    assert_eq!(read, *session.resume());
    assert_eq!(
        snapshots(&session),
        vec![(SnapshotReason::BeforeExport, Some("JSON".into()))]
    );
}

#[test]
fn exports_follow_the_open_language_for_the_name_and_the_pages() {
    let env = env();
    let mut session = env.open_sample();
    session.select_language(&"de".parse().unwrap()).unwrap();
    let options = ExportOptions {
        file_name_template: "{language}-{name}.pdf".into(),
        ..ExportOptions::default()
    };
    let file = session.export_pdf(&options).unwrap();
    assert_eq!(file.file_name, "de-Alex Morgan.pdf");
}
