//! Storage: backups, restoring, clearing the history, moving the data folder; thumbnails; new
//! resumes from the settings.

mod common;

use std::fs;

use common::{env, lang};
use pretty_assertions::assert_eq;
use rg_model::fixtures::alex_morgan;
use rg_model::{DateStyle, PageSize, ThemeRef};
use rg_session::{MoveOutcome, Settings};

fn backups_in(folder: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn a_backup_is_a_zip_named_with_the_date_and_holds_resumes_and_pending_imports_but_no_trash() {
    let env = env();
    env.workspace.create_from_draft(alex_morgan()).unwrap();
    let gone = env.workspace.create_blank("Gone", &lang("en")).unwrap();
    env.workspace.move_to_trash(&gone).unwrap();
    let pending = env
        .workspace
        .read_import(
            rg_session::ImportSource::Text("Jane Doe\nEngineer\n\nSKILLS\nRust, Go".to_owned()),
            None,
            &mut |_| {},
        )
        .unwrap();
    let folder = env.dir.path().join("Backups");

    let report = env
        .workspace
        .back_up_now(&folder, &jiff::tz::TimeZone::UTC)
        .unwrap();

    assert_eq!(
        report.path.file_name().unwrap().to_string_lossy(),
        "Resume Generator backup 2026-11-21 1200.zip"
    );
    assert_eq!(report.taken, env.now());
    assert_eq!(report.removed, 0);
    let archive = zip::ZipArchive::new(fs::File::open(&report.path).unwrap()).unwrap();
    let names: Vec<String> = archive
        .file_names()
        .map(|name| name.unwrap().into_owned())
        .collect();
    assert!(
        names.contains(&"data-engineer.json".to_owned()),
        "{names:?}"
    );
    assert!(
        names.contains(&format!("imports/{}/draft.json", pending.id)),
        "{names:?}"
    );
    assert!(
        !names
            .iter()
            .any(|n| n.starts_with("trash/") || n.contains("gone"))
    );
    assert_eq!(env.workspace.stats().unwrap().resumes, 1);
}

#[test]
fn only_the_newest_backups_the_settings_keep_stay_and_other_files_are_never_deleted() {
    let env = env();
    env.workspace.create_blank("Jane", &lang("en")).unwrap();
    let mut settings = Settings::default();
    settings.storage.keep_last = 10;
    env.workspace.set_settings(&settings);
    let folder = env.dir.path().join("Backups");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("notes.txt"), "mine").unwrap();
    fs::write(folder.join("Resume Generator backup.zip"), "not ours").unwrap();

    for _ in 0..12 {
        env.advance_ms(61_000);
        env.workspace
            .back_up_now(&folder, &jiff::tz::TimeZone::UTC)
            .unwrap();
    }

    let names = backups_in(&folder);
    let ours = names
        .iter()
        .filter(|n| n.starts_with("Resume Generator backup 2026"))
        .count();
    assert_eq!(ours, 10);
    assert!(names.contains(&"notes.txt".to_owned()));
    assert!(names.contains(&"Resume Generator backup.zip".to_owned()));
    assert!(
        !names.contains(&"Resume Generator backup 2026-11-21 1201.zip".to_owned()),
        "the oldest went: {names:?}"
    );
}

#[test]
fn restoring_a_backup_adds_what_is_missing_and_replaces_what_differs_keeping_the_old_state() {
    let env = env();
    let kept = env.workspace.create_blank("Kept", &lang("en")).unwrap();
    let changed = env.workspace.create_blank("Changed", &lang("en")).unwrap();
    let lost = env.workspace.create_blank("Lost", &lang("en")).unwrap();
    let folder = env.dir.path().join("Backups");
    let report = env
        .workspace
        .back_up_now(&folder, &jiff::tz::TimeZone::UTC)
        .unwrap();

    env.advance_ms(1000);
    env.workspace.rename(&changed, "Changed later").unwrap();
    env.workspace.move_to_trash(&lost).unwrap();
    env.advance_ms(40 * 86_400_000);
    env.workspace.clean_up().unwrap();

    let restored = env.workspace.restore_from_backup(&report.path).unwrap();

    let added: Vec<_> = restored.added.iter().map(|r| r.name.as_str()).collect();
    let replaced: Vec<_> = restored.replaced.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(added, ["Lost"]);
    assert_eq!(replaced, ["Changed"]);
    assert_eq!(
        env.workspace.open_session(&changed).unwrap().resume().name,
        "Changed"
    );
    let states = env.workspace.saved_states(&changed).unwrap();
    assert_eq!(states.len(), 1, "the state before the restore was kept");
    assert_eq!(
        env.workspace.open_session(&kept).unwrap().resume().name,
        "Kept"
    );
    assert!(env.workspace.open_session(&lost).is_ok());
}

#[test]
fn clearing_the_history_deletes_every_snapshot() {
    let env = env();
    let mut session = env.open_sample();
    let id = session.resume().id.clone();
    session.mark_state().unwrap();
    drop(session);
    assert!(env.workspace.stats().unwrap().snapshots >= 1);

    let removed = env.workspace.clear_history().unwrap();

    assert!(removed >= 1);
    assert_eq!(env.workspace.stats().unwrap().snapshots, 0);
    assert_eq!(env.workspace.saved_states(&id).unwrap(), vec![]);
    assert!(env.workspace.open_session(&id).is_ok());
}

#[test]
fn moving_the_data_folder_into_an_empty_one_keeps_everything_working() {
    let env = env();
    let id = env.workspace.create_from_draft(alex_morgan()).unwrap();
    let outside = tempfile::tempdir().unwrap();
    let target = outside.path().join("Elsewhere");

    let outcome = env.workspace.move_data_folder(&target).unwrap();

    assert!(matches!(outcome, MoveOutcome::Moved { .. }));
    let moved = rg_session::Workspace::open(&target, rg_session::SystemClock).unwrap();
    assert_eq!(
        moved.open_session(&id).unwrap().resume().name,
        "Data engineer"
    );
    assert!(!env.dir.path().join("data-engineer.json").exists());
}

#[test]
fn moving_onto_a_folder_with_a_library_does_not_copy_and_says_so() {
    let env = env();
    env.workspace.create_from_draft(alex_morgan()).unwrap();
    let outside = tempfile::tempdir().unwrap();
    let target = outside.path().join("Other");
    let other = rg_session::Workspace::open(&target, rg_session::SystemClock).unwrap();
    other.create_blank("Theirs", &lang("en")).unwrap();

    let outcome = env.workspace.move_data_folder(&target).unwrap();

    assert_eq!(outcome, MoveOutcome::TargetHoldsLibrary { resumes: 1 });
    assert!(env.dir.path().join("data-engineer.json").exists());
    assert_eq!(other.library().unwrap().len(), 1);
}

#[test]
fn a_blank_resume_takes_paper_theme_and_date_style_from_the_settings() {
    let env = env();
    let default_id = env.workspace.create_blank("Default", &lang("en")).unwrap();
    let default_design = env
        .workspace
        .open_session(&default_id)
        .unwrap()
        .resume()
        .versions[0]
        .design
        .clone();
    assert_eq!(default_design, rg_model::VersionDesign::default());

    let mut settings = Settings::default();
    settings.general.paper_size = PageSize::UsLetter;
    settings.general.theme_id = "timeline".to_owned();
    settings.general.date_style = DateStyle::LongMonth;
    env.workspace.set_settings(&settings);
    let id = env.workspace.create_blank("Custom", &lang("en")).unwrap();
    let opened = env.workspace.open_session(&id).unwrap();
    let design = &opened.resume().versions[0].design;
    assert_eq!(design.page, PageSize::UsLetter);
    assert_eq!(design.theme, ThemeRef::Builtin("timeline".to_owned()));
    assert_eq!(design.date_style(), DateStyle::LongMonth);
}

#[test]
fn a_session_exports_with_the_options_of_the_settings() {
    let env = env();
    let mut session = env.open_sample();
    assert_eq!(
        session.export_options(),
        rg_session::ExportOptions::default()
    );

    let mut settings = Settings::default();
    settings.export.file_name_template = "{name}_{language}.pdf".to_owned();
    settings.export.clickable_links = false;
    env.workspace.set_settings(&settings);

    let options = session.export_options();
    assert!(!options.clickable_links);
    assert_eq!(session.pdf_file_name(&options), "Alex Morgan_en.pdf");
    assert!(session.export_pdf(&options).is_ok());
}

#[test]
fn a_thumbnail_is_the_first_page_as_a_png_of_the_asked_width_and_changes_after_a_save() {
    let env = env();
    let mut session = env.open_sample();
    let id = session.resume().id.clone();
    let first = env.workspace.thumbnail(&id, 240).unwrap();
    assert_eq!(&first[..8], b"\x89PNG\r\n\x1a\n");
    let width = u32::from_be_bytes(first[16..20].try_into().unwrap());
    let height = u32::from_be_bytes(first[20..24].try_into().unwrap());
    assert_eq!(width, 240);
    assert!(height > width, "an A4 page is taller than wide: {height}");
    assert_eq!(env.workspace.thumbnail(&id, 240).unwrap(), first, "cached");
    let wider = env.workspace.thumbnail(&id, 480).unwrap();
    assert_eq!(u32::from_be_bytes(wider[16..20].try_into().unwrap()), 480);

    session
        .apply(rg_session::Intent::SetText {
            field: rg_model::FieldRef::new(rg_model::NodeId::header(), rg_model::FieldKind::Name),
            value: "Alexandra Morgan".to_owned(),
            target: rg_session::TextTarget::Shared,
        })
        .unwrap();
    env.advance_ms(2000);
    session.flush_if_due(env.now());
    assert_ne!(env.workspace.thumbnail(&id, 240).unwrap(), first);
}

#[test]
fn a_missing_resume_has_no_thumbnail() {
    let env = env();
    let id = rg_model::NodeId::parse("aaaaaaaaaa").unwrap();
    assert!(env.workspace.thumbnail(&id, 100).is_err());
}

#[test]
#[ignore = "a benchmark: run with --release -- --ignored --nocapture"]
fn thumbnail_speed() {
    let env = env();
    let id = env.workspace.create_from_draft(alex_morgan()).unwrap();
    let started = std::time::Instant::now();
    let png = env.workspace.thumbnail(&id, 240).unwrap();
    println!(
        "first thumbnail: {:?} ({} bytes)",
        started.elapsed(),
        png.len()
    );
    let started = std::time::Instant::now();
    env.workspace.thumbnail(&id, 240).unwrap();
    println!("cached thumbnail: {:?}", started.elapsed());
}
