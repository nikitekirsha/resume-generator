//! Imports that wait for review: reading, listing, settling doubts, creating, discarding.

mod common;

use std::fs;

use common::env;
use pretty_assertions::assert_eq;
use rg_model::{DateEnd, PartialDate, SectionBody, SourceKind};
use rg_session::{
    DoubtKind, ImportError, ImportProgress, ImportSource, ImportStep, LibraryItem, PendingItem,
    Resolution, SessionError, Settings, Workspace,
};
use rg_store::SystemClock;

/// A resume with a date written "02/21", which the importer is unsure about.
const TEXT: &str = "Alex Morgan
Senior Data Engineer
alex.morgan@example.com

SUMMARY
Data engineer with 8 years of experience.

EXPERIENCE
Senior Data Engineer, Northwind Logistics    Mar 2021 \u{2013} Present
- Designed the shipment-tracking warehouse

Data Engineer, Clinic Labs    Jun 2018 \u{2013} 02/21
- Built a streaming ingest

SKILLS
Python, SQL, Scala, Go, Spark, Flink, Kafka, dbt, Airflow, AWS, GCP, Terraform, Docker, Kubernetes

EDUCATION
BSc Computer Science, TU Berlin    2012 \u{2013} 2016";

fn read_text(env: &common::Env, name: Option<&str>) -> rg_session::PendingImport {
    env.workspace
        .read_import(ImportSource::Text(TEXT.to_owned()), name, &mut |_| {})
        .unwrap()
}

fn pending(env: &common::Env) -> Vec<PendingItem> {
    env.workspace.pending_imports().unwrap()
}

#[test]
fn reading_a_source_saves_a_pending_draft_and_reports_the_steps() {
    let env = env();
    let mut steps = Vec::new();
    let pending = env
        .workspace
        .read_import(
            ImportSource::Text(TEXT.to_owned()),
            Some("resume.txt"),
            &mut |progress| steps.push(progress),
        )
        .unwrap();

    assert_eq!(pending.file_name.as_deref(), Some("resume.txt"));
    assert_eq!(pending.source, SourceKind::Text);
    assert!(
        pending
            .draft
            .doubts()
            .any(|d| d.kind == DoubtKind::AmbiguousDate)
    );
    assert!(matches!(
        steps.first(),
        Some(ImportProgress::Started(ImportStep::ReadText))
    ));
    assert!(matches!(
        steps.last(),
        Some(ImportProgress::Finished {
            step: ImportStep::CheckContacts,
            ..
        })
    ));
    let folder = env.dir.path().join("imports").join(pending.id.as_str());
    assert!(folder.join("draft.json").is_file());
    assert!(folder.join("original.txt").is_file());
}

#[test]
fn a_pending_import_is_listed_after_the_resumes_with_its_name_and_what_needs_a_look() {
    let env = env();
    env.workspace
        .create_blank("Jane", &common::lang("en"))
        .unwrap();
    let named = read_text(&env, Some("alex.txt"));
    env.advance_ms(1000);
    let untitled = read_text(&env, None);

    let items = env.workspace.library().unwrap();
    assert!(matches!(&items[0], LibraryItem::Resume(_)));
    let (
        LibraryItem::Pending(PendingItem::Ready(newest)),
        LibraryItem::Pending(PendingItem::Ready(older)),
    ) = (&items[1], &items[2])
    else {
        panic!("{items:?}");
    };
    assert_eq!(newest.id, untitled.id);
    assert_eq!(newest.name, "Untitled import");
    assert_eq!(older.id, named.id);
    assert_eq!(older.name, "alex.txt");
    assert_eq!(older.source, SourceKind::Text);
    assert_eq!(older.sections, named.draft.stats.sections);
    assert_eq!(older.to_check, named.draft.rows_to_check());
    assert!(older.to_check > 0);
}

#[test]
fn a_pending_import_is_not_a_resume() {
    let env = env();
    read_text(&env, None);
    let view = env
        .workspace
        .library_view(rg_session::LibraryFilter::All, "")
        .unwrap();
    assert_eq!((view.counts.all, view.counts.archived), (0, 0));
    assert_eq!(env.workspace.search("").unwrap(), vec![]);
    assert_eq!(env.workspace.stats().unwrap().resumes, 0);
    let recent = env
        .workspace
        .library_view(rg_session::LibraryFilter::Recent, "")
        .unwrap();
    assert_eq!(recent.items, vec![]);
}

#[test]
fn settling_a_doubt_is_saved_and_the_review_updates() {
    let env = env();
    let pending = read_text(&env, None);
    let doubt = pending
        .draft
        .doubts()
        .find(|d| d.kind == DoubtKind::AmbiguousDate)
        .unwrap()
        .clone();
    let Some(Resolution::SetDates { entry, mut dates }) = doubt.suggestion else {
        panic!("a suggestion");
    };
    dates.end = DateEnd::Date(PartialDate {
        year: 2020,
        month: Some(12),
    });

    let updated = env
        .workspace
        .resolve_doubt(
            &pending.id,
            doubt.id,
            Resolution::SetDates {
                entry: entry.clone(),
                dates,
            },
        )
        .unwrap();

    assert!(updated.draft.doubts().all(|d| d.id != doubt.id));
    let reloaded = env.workspace.pending_import(&pending.id).unwrap();
    assert_eq!(reloaded, updated);
    let end = reloaded
        .draft
        .resume
        .sections
        .iter()
        .find_map(|section| match &section.body {
            SectionBody::Entries(entries) => entries.iter().find(|e| e.id == entry),
            _ => None,
        })
        .unwrap()
        .dates
        .end;
    assert_eq!(
        end,
        DateEnd::Date(PartialDate {
            year: 2020,
            month: Some(12)
        })
    );
}

#[test]
fn dismissing_a_doubt_removes_it_without_changing_the_resume() {
    let env = env();
    let pending = read_text(&env, None);
    let doubt = pending
        .draft
        .doubts()
        .find(|d| d.kind == DoubtKind::GroupedSkills)
        .unwrap()
        .id;
    let updated = env
        .workspace
        .resolve_doubt(&pending.id, doubt, Resolution::Dismiss)
        .unwrap();
    assert!(updated.draft.doubts().all(|d| d.id != doubt));
    assert_eq!(updated.draft.resume, pending.draft.resume);
    assert!(matches!(
        env.workspace
            .resolve_doubt(&pending.id, doubt, Resolution::Dismiss),
        Err(SessionError::Resolve(_))
    ));
}

#[test]
fn creating_the_resume_takes_the_suggestions_of_the_doubts_left_and_removes_the_draft() {
    let env = env();
    let pending = read_text(&env, Some("alex.txt"));
    let id = env.workspace.create_from_import(&pending.id).unwrap();

    assert_eq!(pending_ids(&env), vec![]);
    assert!(
        !env.dir
            .path()
            .join("imports")
            .join(pending.id.as_str())
            .exists()
    );
    let session = env.workspace.open_session(&id).unwrap();
    let resume = session.resume();
    assert_eq!(resume.versions[0].name, "Main");
    assert_eq!(resume.source, None, "the original is not kept by default");
    let clinic_end = resume
        .sections
        .iter()
        .find_map(|section| match &section.body {
            SectionBody::Entries(entries) => entries
                .iter()
                .find(|e| e.organization.iter().any(|(_, t)| t == "Clinic Labs")),
            _ => None,
        })
        .unwrap()
        .dates
        .end;
    assert_eq!(
        clinic_end,
        DateEnd::Date(PartialDate {
            year: 2021,
            month: Some(2)
        }),
        "02/21 takes its suggestion, February 2021"
    );
}

fn pending_ids(env: &common::Env) -> Vec<rg_model::NodeId> {
    pending(env).iter().map(|item| item.id().clone()).collect()
}

#[test]
fn a_new_resume_from_an_import_takes_paper_theme_and_date_style_from_the_settings() {
    let env = env();
    let mut settings = Settings::default();
    settings.general.paper_size = rg_model::PageSize::UsLetter;
    settings.general.theme_id = "graphite".to_owned();
    settings.general.date_style = rg_model::DateStyle::IsoNumeric;
    env.workspace.set_settings(&settings);
    let pending = read_text(&env, None);
    let id = env.workspace.create_from_import(&pending.id).unwrap();
    let session = env.workspace.open_session(&id).unwrap();
    let design = &session.resume().versions[0].design;
    assert_eq!(design.page, rg_model::PageSize::UsLetter);
    assert_eq!(
        design.theme,
        rg_model::ThemeRef::Builtin("graphite".to_owned())
    );
    assert_eq!(design.date_style(), rg_model::DateStyle::IsoNumeric);
}

#[test]
fn the_original_is_kept_next_to_the_resume_only_when_the_settings_say_so() {
    let env = env();
    let mut settings = Settings::default();
    settings.import.keep_original = true;
    env.workspace.set_settings(&settings);
    let pending = read_text(&env, None);
    let id = env.workspace.create_from_import(&pending.id).unwrap();
    let session = env.workspace.open_session(&id).unwrap();
    let source = session.resume().source.clone().unwrap();
    assert_eq!(source.kind, SourceKind::Text);
    let kept = env
        .dir
        .path()
        .join("assets")
        .join(id.as_str())
        .join(&source.file);
    assert_eq!(fs::read_to_string(kept).unwrap(), TEXT);
}

#[test]
fn discarding_removes_the_draft_and_an_unknown_one_is_an_error() {
    let env = env();
    let pending = read_text(&env, None);
    env.workspace.discard_import(&pending.id).unwrap();
    assert_eq!(pending_ids(&env), vec![]);
    assert!(matches!(
        env.workspace.discard_import(&pending.id),
        Err(SessionError::UnknownImport(_))
    ));
    assert!(matches!(
        env.workspace.pending_import(&pending.id),
        Err(SessionError::UnknownImport(_))
    ));
}

#[test]
fn a_draft_survives_closing_and_opening_the_workspace() {
    let env = env();
    let pending = read_text(&env, Some("alex.txt"));
    let doubt = pending.draft.doubts().next().unwrap().id;
    let settled = env
        .workspace
        .resolve_doubt(&pending.id, doubt, Resolution::Dismiss)
        .unwrap();
    drop(env.workspace);

    let reopened = Workspace::open(env.dir.path(), SystemClock).unwrap();
    let items = reopened.pending_imports().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].name(), "alex.txt");
    assert_eq!(reopened.pending_import(&pending.id).unwrap(), settled);
    let id = reopened.create_from_import(&pending.id).unwrap();
    assert_eq!(
        reopened.open_session(&id).unwrap().resume().versions.len(),
        1
    );
}

#[test]
fn a_damaged_draft_is_listed_as_damaged_and_the_library_still_loads() {
    let env = env();
    let good = read_text(&env, None);
    let bad = read_text(&env, Some("bad.txt"));
    fs::write(
        env.dir
            .path()
            .join("imports")
            .join(bad.id.as_str())
            .join("draft.json"),
        "{ broken",
    )
    .unwrap();
    env.workspace
        .create_blank("Jane", &common::lang("en"))
        .unwrap();

    let items = env.workspace.library().unwrap();
    assert_eq!(items.len(), 3);
    assert!(items.iter().any(|item| matches!(
        item,
        LibraryItem::Pending(PendingItem::Ready(listing)) if listing.id == good.id
    )));
    assert!(items.iter().any(|item| matches!(
        item,
        LibraryItem::Pending(PendingItem::Damaged { id, .. }) if *id == bad.id
    )));
    assert!(matches!(
        env.workspace.pending_import(&bad.id),
        Err(SessionError::DamagedImport { .. })
    ));
    env.workspace.discard_import(&bad.id).unwrap();
}

#[test]
fn a_source_that_cannot_be_read_is_a_typed_error_and_saves_nothing() {
    let env = env();
    let read = |source| env.workspace.read_import(source, None, &mut |_| {});
    assert!(matches!(
        read(ImportSource::Text("   \n  ".to_owned())),
        Err(SessionError::Import(ImportError::EmptyText))
    ));
    assert!(matches!(
        read(ImportSource::Pdf(b"not a pdf".to_vec())),
        Err(SessionError::Import(ImportError::InvalidPdf(_)))
    ));
    assert!(matches!(
        read(ImportSource::Docx(b"not a document".to_vec())),
        Err(SessionError::Import(ImportError::InvalidDocx(_)))
    ));
    assert!(matches!(
        read(ImportSource::Pdf(pdf_without_text())),
        Err(SessionError::Import(ImportError::NoTextLayer))
    ));
    assert_eq!(pending_ids(&env), vec![]);
}

/// A one page PDF with nothing on the page: what a scan looks like to a text reader.
fn pdf_without_text() -> Vec<u8> {
    use lopdf::{Document, Object, Stream, dictionary};
    let mut document = Document::with_version("1.5");
    let pages = document.new_object_id();
    let content = document.add_object(Stream::new(dictionary! {}, Vec::new()));
    let page = document.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages,
        "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
        "Contents" => content,
    });
    document.objects.insert(
        pages,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => vec![page.into()],
            "Count" => 1,
        }),
    );
    let catalog = document.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages });
    document.trailer.set("Root", catalog);
    let mut bytes = Vec::new();
    document.save_to(&mut bytes).unwrap();
    bytes
}

#[test]
fn a_restored_json_backup_keeps_its_own_design() {
    let env = env();
    let mut settings = Settings::default();
    settings.general.paper_size = rg_model::PageSize::UsLetter;
    env.workspace.set_settings(&settings);
    let mut resume = rg_model::fixtures::alex_morgan();
    resume.versions[0].design.page = rg_model::PageSize::A4;
    let json = resume.to_json_pretty().unwrap();
    let pending = env
        .workspace
        .read_import(
            ImportSource::Json(json.into_bytes()),
            Some("backup.json"),
            &mut |_| {},
        )
        .unwrap();
    assert_eq!(pending.source, SourceKind::Json);
    let id = env.workspace.create_from_import(&pending.id).unwrap();
    let session = env.workspace.open_session(&id).unwrap();
    assert_eq!(
        session.resume().versions[0].design.page,
        rg_model::PageSize::A4
    );
}

#[test]
fn creating_from_a_draft_that_is_gone_is_an_unknown_import() {
    let env = env();
    let id = rg_model::NodeId::parse("aaaaaaaaaa").unwrap();
    assert!(matches!(
        env.workspace.create_from_import(&id),
        Err(SessionError::UnknownImport(_))
    ));
}

#[test]
fn a_file_is_read_by_its_extension_and_keeps_its_name() {
    let env = env();
    let path = env.workspace.root().join("Alex Morgan.TXT");
    fs::write(&path, TEXT).unwrap();

    let pending = env.workspace.read_import_file(&path, &mut |_| {}).unwrap();

    assert_eq!(pending.file_name.as_deref(), Some("Alex Morgan.TXT"));
    assert_eq!(pending.source, SourceKind::Text);
}

#[test]
fn a_file_of_another_kind_is_not_imported() {
    let env = env();
    let path = env.workspace.root().join("photo.png");
    fs::write(&path, [0u8; 4]).unwrap();

    let error = env
        .workspace
        .read_import_file(&path, &mut |_| {})
        .unwrap_err();

    assert!(matches!(error, SessionError::UnsupportedImport(name) if name == "photo.png"));
    assert_eq!(pending(&env), [] as [rg_session::PendingItem; 0]);
}
