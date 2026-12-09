//! The library: creating, listing, opening, duplicating, renaming, the trash.

mod common;

use std::fs;

use common::{env, lang};
use pretty_assertions::assert_eq;
use rg_model::fixtures::alex_morgan;
use rg_session::{LibraryFilter, LibraryItem, SessionError};
use rg_store::StoreError;

#[test]
fn a_blank_resume_has_the_name_the_language_and_one_version_called_main() {
    let env = env();
    let id = env.workspace.create_blank("Jane Doe", &lang("de")).unwrap();
    let session = env.workspace.open_session(&id).unwrap();
    let resume = session.resume();
    assert_eq!(resume.name, "Jane Doe");
    assert_eq!(resume.languages.primary, lang("de"));
    assert_eq!(resume.header.name.get(&lang("de")), Some("Jane Doe"));
    assert_eq!(resume.versions.len(), 1);
    assert_eq!(resume.versions[0].name, "Main");
    assert_eq!(session.version(), &resume.versions[0].id);
    assert_eq!(session.language(), &lang("de"));
    assert_eq!(resume.sections, vec![]);
}

#[test]
fn a_blank_resume_without_a_name_gets_a_placeholder_title() {
    let env = env();
    let id = env.workspace.create_blank("  ", &lang("en")).unwrap();
    let session = env.workspace.open_session(&id).unwrap();
    assert_eq!(session.resume().name, "Untitled resume");
    assert_eq!(session.resume().header.name, rg_model::Text::new());
}

#[test]
fn a_resume_from_an_import_draft_is_created_with_the_drafts_content() {
    let env = env();
    let mut draft = alex_morgan();
    draft.versions.clear();
    let id = env.workspace.create_from_draft(draft.clone()).unwrap();
    let session = env.workspace.open_session(&id).unwrap();
    assert_eq!(session.resume().sections, draft.sections);
    assert_eq!(
        session.resume().versions.len(),
        1,
        "a version Main is added"
    );
    assert_eq!(session.resume().versions[0].name, "Main");
}

#[test]
fn a_draft_that_is_not_a_valid_document_is_refused() {
    let env = env();
    let mut draft = alex_morgan();
    draft.versions[0]
        .excluded
        .insert("aaaaaaaaaa".parse().unwrap());
    assert!(matches!(
        env.workspace.create_from_draft(draft),
        Err(SessionError::InvalidResume(_))
    ));
    assert_eq!(env.workspace.library().unwrap(), vec![]);
}

#[test]
fn the_library_lists_resumes_newest_first_with_version_scores() {
    let env = env();
    let first = env.workspace.create_blank("Older", &lang("en")).unwrap();
    env.advance_ms(60_000);
    let sample = env.workspace.create_from_draft(alex_morgan()).unwrap();
    let items = env.workspace.library().unwrap();
    let [LibraryItem::Resume(newest), LibraryItem::Resume(older)] = items.as_slice() else {
        panic!("{items:?}");
    };
    assert_eq!(newest.id, sample);
    assert_eq!(older.id, first);
    assert_eq!(newest.name, "Data engineer");
    assert_eq!(newest.file, "data-engineer.json");
    let names: Vec<_> = newest.versions.iter().map(|v| v.name.as_str()).collect();
    assert_eq!(names, ["Senior", "Platform \u{b7} Stripe", "Startup"]);
    assert!(
        newest
            .versions
            .iter()
            .all(|v| v.score > 50 && v.score <= 100)
    );
    // A blank resume has no sections: the check has an error and the score is capped.
    assert!(older.versions[0].score < 60);
}

#[test]
fn a_score_in_the_library_is_the_score_the_editor_shows() {
    let env = env();
    let mut session = env.open_sample();
    let outline = session.outline();
    let LibraryItem::Resume(listing) = &env.workspace.library().unwrap()[0] else {
        panic!("not a resume");
    };
    for row in &outline.versions {
        let listed = listing.versions.iter().find(|v| v.id == row.id).unwrap();
        assert_eq!(listed.score, row.score, "{}", row.name);
    }
}

#[test]
fn files_that_cannot_be_used_are_listed_as_damaged() {
    let env = env();
    env.workspace.create_from_draft(alex_morgan()).unwrap();
    fs::write(env.dir.path().join("broken.json"), "{ not json").unwrap();
    let items = env.workspace.library().unwrap();
    assert_eq!(items.len(), 2);
    assert!(matches!(&items[0], LibraryItem::Resume(_)));
    assert_eq!(
        items[1],
        LibraryItem::Damaged {
            file: "broken.json".into(),
            id: None
        }
    );
}

#[test]
fn opening_a_missing_or_damaged_file_says_which_it_is() {
    let env = env();
    let id = env.workspace.create_from_draft(alex_morgan()).unwrap();
    let path = env.dir.path().join("data-engineer.json");
    let original = fs::read_to_string(&path).unwrap();
    fs::write(&path, "{ not json").unwrap();
    assert!(matches!(
        env.workspace.open_session(&id),
        Err(SessionError::Store(StoreError::Damaged { .. }))
    ));
    fs::remove_file(&path).unwrap();
    assert!(matches!(
        env.workspace.open_session(&id),
        Err(SessionError::Store(StoreError::NotFound { .. }))
    ));
    fs::write(&path, original).unwrap();
    assert!(env.workspace.open_session(&id).is_ok());
}

#[test]
fn a_damaged_resume_can_be_brought_back_from_a_saved_state() {
    let env = env();
    let mut session = env.open_sample();
    let id = session.resume().id.clone();
    session.mark_state().unwrap();
    drop(session);
    fs::write(env.dir.path().join("data-engineer.json"), "{ not json").unwrap();
    let states = env.workspace.saved_states(&id).unwrap();
    assert_eq!(states.len(), 1);
    env.workspace
        .restore_saved_state(&id, &states[0].id)
        .unwrap();
    assert_eq!(
        env.workspace.open_session(&id).unwrap().resume().name,
        "Data engineer"
    );
}

#[test]
fn a_duplicate_is_a_copy_with_its_own_id_and_title() {
    let env = env();
    let id = env.workspace.create_from_draft(alex_morgan()).unwrap();
    env.advance_ms(1000);
    let copy_id = env.workspace.duplicate(&id).unwrap();
    assert_ne!(copy_id, id);
    let copy = env.workspace.open_session(&copy_id).unwrap();
    let original = env.workspace.open_session(&id).unwrap();
    assert_eq!(copy.resume().name, "Data engineer copy");
    assert_eq!(copy.resume().sections, original.resume().sections);
    assert_eq!(copy.resume().versions, original.resume().versions);
    assert_eq!(env.workspace.library().unwrap().len(), 2);
}

#[test]
fn renaming_changes_the_title_and_the_file_name() {
    let env = env();
    let id = env.workspace.create_from_draft(alex_morgan()).unwrap();
    env.workspace.rename(&id, "  Staff engineer ").unwrap();
    let session = env.workspace.open_session(&id).unwrap();
    assert_eq!(session.resume().name, "Staff engineer");
    let listed = env.workspace.library().unwrap();
    assert!(
        matches!(&listed[0], LibraryItem::Resume(resume) if resume.file == "staff-engineer.json"),
        "{listed:?}"
    );
    assert!(matches!(
        env.workspace.rename(&id, " "),
        Err(SessionError::NotApplicable(_))
    ));
}

#[test]
fn a_resume_in_the_trash_leaves_the_library_and_comes_back() {
    let env = env();
    let id = env.workspace.create_from_draft(alex_morgan()).unwrap();
    env.workspace.move_to_trash(&id).unwrap();
    assert_eq!(env.workspace.library().unwrap(), vec![]);
    let trash = env.workspace.trash().unwrap();
    assert_eq!(trash.len(), 1);
    assert_eq!(trash[0].name, "Data engineer");
    assert!(env.workspace.open_session(&id).is_err());
    env.workspace.restore_from_trash(&id).unwrap();
    assert_eq!(env.workspace.library().unwrap().len(), 1);
    assert_eq!(env.workspace.trash().unwrap(), vec![]);
}

#[test]
fn the_trash_is_a_list_of_the_library_with_its_count_and_search() {
    let env = env();
    let id = env.workspace.create_from_draft(alex_morgan()).unwrap();
    env.workspace.create_blank("Jane", &lang("en")).unwrap();
    env.workspace.move_to_trash(&id).unwrap();

    let all = env.workspace.library_view(LibraryFilter::All, "").unwrap();
    assert_eq!(all.counts.trashed, 1);
    assert!(all.trash.is_empty(), "only the Trash lists deleted resumes");
    let trash = env
        .workspace
        .library_view(LibraryFilter::Trash, "")
        .unwrap();
    assert_eq!(trash.items, vec![]);
    assert_eq!(trash.trash.len(), 1);
    assert_eq!(trash.trash[0].id, id);
    assert_eq!(
        trash.trash[0].removed_at(),
        env.workspace.now() + jiff::SignedDuration::from_hours(24 * 30)
    );
    let found = env
        .workspace
        .library_view(LibraryFilter::Trash, "data")
        .unwrap();
    assert_eq!(found.trash.len(), 1);
    let missed = env
        .workspace
        .library_view(LibraryFilter::Trash, "jane")
        .unwrap();
    assert_eq!(missed.trash, vec![]);
}

#[test]
fn deleting_from_the_trash_removes_the_resume_and_its_history_for_good() {
    let env = env();
    let id = env.workspace.create_from_draft(alex_morgan()).unwrap();
    env.workspace
        .open_session(&id)
        .unwrap()
        .mark_state()
        .unwrap();
    env.workspace.move_to_trash(&id).unwrap();
    env.workspace.delete_from_trash(&id).unwrap();
    assert_eq!(env.workspace.trash().unwrap(), vec![]);
    assert_eq!(env.workspace.saved_states(&id).unwrap(), vec![]);
    assert!(env.workspace.restore_from_trash(&id).is_err());
    assert!(env.workspace.delete_from_trash(&id).is_err());
}

#[test]
fn storage_stats_count_resumes_versions_and_snapshots() {
    let env = env();
    let id = env.workspace.create_from_draft(alex_morgan()).unwrap();
    env.workspace.create_blank("Jane", &lang("en")).unwrap();
    env.workspace
        .open_session(&id)
        .unwrap()
        .mark_state()
        .unwrap();
    let stats = env.workspace.stats().unwrap();
    assert_eq!(stats.resumes, 2);
    assert_eq!(stats.versions, 4);
    assert_eq!(stats.snapshots, 1);
    assert!(stats.bytes > 0);
}

#[test]
fn clean_up_removes_old_snapshots_and_old_trash() {
    let env = env();
    let id = env.workspace.create_from_draft(alex_morgan()).unwrap();
    let blank = env.workspace.create_blank("Jane", &lang("en")).unwrap();
    env.workspace
        .open_session(&id)
        .unwrap()
        .mark_state()
        .unwrap();
    env.workspace.move_to_trash(&blank).unwrap();
    assert_eq!(
        env.workspace.clean_up().unwrap(),
        rg_session::CleanUp::default()
    );
    env.clock.advance_seconds(91 * 86_400);
    let cleaned = env.workspace.clean_up().unwrap();
    assert_eq!((cleaned.snapshots, cleaned.trashed), (1, 1));
}

#[test]
fn ids_of_new_resumes_come_from_the_injected_source() {
    let a = env();
    let b = env();
    assert_eq!(
        a.workspace.create_blank("Jane", &lang("en")).unwrap(),
        b.workspace.create_blank("Jane", &lang("en")).unwrap()
    );
}

#[test]
fn sessions_and_workspaces_can_move_to_another_thread() {
    fn is_send<T: Send>() {}
    is_send::<rg_session::Session>();
    is_send::<rg_session::Workspace>();
}
