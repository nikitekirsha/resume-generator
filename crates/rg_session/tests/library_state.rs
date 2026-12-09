//! What the library remembers about a resume: archived, last opened, how it came in; the
//! sidebar's lists, counts and search.

mod common;

use std::fs;

use common::{env, lang};
use pretty_assertions::assert_eq;
use rg_model::fixtures::alex_morgan;
use rg_model::{NodeId, SourceKind};
use rg_session::{LibraryFilter, LibraryItem, ResumeListing};

fn resumes(items: &[LibraryItem]) -> Vec<&ResumeListing> {
    items
        .iter()
        .filter_map(|item| match item {
            LibraryItem::Resume(listing) => Some(listing),
            _ => None,
        })
        .collect()
}

fn names(env: &common::Env, filter: LibraryFilter, query: &str) -> Vec<String> {
    let view = env.workspace.library_view(filter, query).unwrap();
    resumes(&view.items)
        .iter()
        .map(|listing| listing.name.clone())
        .collect()
}

fn blank(env: &common::Env, name: &str) -> NodeId {
    env.advance_ms(1000);
    env.workspace.create_blank(name, &lang("en")).unwrap()
}

#[test]
fn a_resume_nobody_touched_is_not_archived_and_was_never_opened() {
    let env = env();
    let id = blank(&env, "Jane");
    let items = env.workspace.library().unwrap();
    let listing = resumes(&items)[0];
    assert_eq!(listing.id, id);
    assert!(!listing.archived);
    assert_eq!(listing.last_opened, None);
    assert_eq!(listing.source, None);
}

#[test]
fn archiving_moves_a_resume_from_all_to_archived_and_back() {
    let env = env();
    let first = blank(&env, "First");
    blank(&env, "Second");
    env.workspace.set_archived(&first, true).unwrap();

    assert_eq!(names(&env, LibraryFilter::All, ""), ["Second"]);
    assert_eq!(names(&env, LibraryFilter::Archived, ""), ["First"]);
    let counts = env
        .workspace
        .library_view(LibraryFilter::All, "")
        .unwrap()
        .counts;
    assert_eq!((counts.all, counts.archived), (1, 1));
    let everything = env.workspace.library().unwrap();
    assert!(
        resumes(&everything)
            .iter()
            .any(|l| l.id == first && l.archived)
    );

    env.workspace.set_archived(&first, false).unwrap();
    assert_eq!(names(&env, LibraryFilter::All, ""), ["Second", "First"]);
    assert_eq!(
        names(&env, LibraryFilter::Archived, ""),
        Vec::<String>::new()
    );
}

#[test]
fn opening_a_resume_remembers_when_and_the_resume_file_is_untouched() {
    let env = env();
    let id = blank(&env, "Jane");
    let before = fs::read(env.dir.path().join("jane.json")).unwrap();
    let opened_at = env.advance_ms(5000);
    drop(env.workspace.open_session(&id).unwrap());
    let items = env.workspace.library().unwrap();
    assert_eq!(resumes(&items)[0].last_opened, Some(opened_at));
    assert_eq!(fs::read(env.dir.path().join("jane.json")).unwrap(), before);
}

#[test]
fn recent_lists_resumes_opened_in_the_last_14_days_most_recent_first() {
    let env = env();
    let old = blank(&env, "Old");
    let middle = blank(&env, "Middle");
    let newest = blank(&env, "Newest");
    let archived = blank(&env, "Archived");
    blank(&env, "Never opened");

    drop(env.workspace.open_session(&old).unwrap());
    env.clock.advance_seconds(10 * 86_400);
    drop(env.workspace.open_session(&newest).unwrap());
    env.clock.advance_seconds(60);
    drop(env.workspace.open_session(&middle).unwrap());
    drop(env.workspace.open_session(&archived).unwrap());
    env.workspace.set_archived(&archived, true).unwrap();
    assert_eq!(
        names(&env, LibraryFilter::Recent, ""),
        ["Middle", "Newest", "Old"]
    );

    env.clock.advance_seconds(5 * 86_400);
    assert_eq!(names(&env, LibraryFilter::Recent, ""), ["Middle", "Newest"]);
}

#[test]
fn the_library_state_file_is_not_a_resume() {
    let env = env();
    let id = blank(&env, "Library");
    env.workspace.set_archived(&id, true).unwrap();
    assert!(env.dir.path().join("library.json").exists());
    let items = env.workspace.library().unwrap();
    assert_eq!(items.len(), 1, "{items:?}");
    let LibraryItem::Resume(listed) = &items[0] else {
        panic!("{items:?}");
    };
    assert_eq!(
        listed.file, "library-2.json",
        "a resume called Library does not take the name of the state file"
    );
}

#[test]
fn state_of_resumes_purged_from_the_trash_is_dropped_and_the_others_stay() {
    let env = env();
    let kept = blank(&env, "Kept");
    let trashed = blank(&env, "Trashed");
    let gone = blank(&env, "Gone");
    for id in [&kept, &trashed, &gone] {
        env.workspace.set_archived(id, true).unwrap();
    }
    env.workspace.move_to_trash(&trashed).unwrap();
    env.workspace.move_to_trash(&gone).unwrap();
    env.advance_ms(40 * 86_400_000);
    env.workspace.clean_up().unwrap();

    let items = env.workspace.library().unwrap();
    let listed: Vec<_> = resumes(&items).iter().map(|l| l.name.clone()).collect();
    assert_eq!(listed, ["Kept"]);
    let state = fs::read_to_string(env.dir.path().join("library.json")).unwrap();
    assert!(state.contains(kept.as_str()), "{state}");
    assert!(!state.contains(trashed.as_str()), "purged: {state}");
    assert!(!state.contains(gone.as_str()), "purged: {state}");
}

#[test]
fn restoring_from_the_trash_brings_the_archived_flag_back() {
    let env = env();
    let id = blank(&env, "Jane");
    env.workspace.set_archived(&id, true).unwrap();
    env.workspace.move_to_trash(&id).unwrap();
    assert_eq!(env.workspace.library().unwrap(), vec![]);
    env.workspace.restore_from_trash(&id).unwrap();
    assert_eq!(names(&env, LibraryFilter::Archived, ""), ["Jane"]);
}

#[test]
fn an_unreadable_state_file_is_the_same_as_none() {
    let env = env();
    let id = blank(&env, "Jane");
    fs::write(env.dir.path().join("library.json"), "{ nope").unwrap();
    let items = env.workspace.library().unwrap();
    assert_eq!(resumes(&items)[0].id, id);
    assert!(!resumes(&items)[0].archived);
}

#[test]
fn a_resume_made_from_an_import_remembers_what_it_came_from() {
    let env = env();
    let pending = env
        .workspace
        .read_import(
            rg_session::ImportSource::Text("Jane Doe\nEngineer\n\nSKILLS\nRust, Go".to_owned()),
            None,
            &mut |_| {},
        )
        .unwrap();
    let id = env.workspace.create_from_import(&pending.id).unwrap();
    let items = env.workspace.library().unwrap();
    let listing = resumes(&items).into_iter().find(|l| l.id == id).unwrap();
    assert_eq!(listing.source, Some(SourceKind::Text));
}

#[test]
fn search_ignores_case_and_diacritics_and_looks_in_names_headlines_versions_and_entries() {
    let env = env();
    env.workspace
        .create_blank("M\u{fc}ller Lebenslauf", &lang("de"))
        .unwrap();
    env.advance_ms(1000);
    let sample = env.workspace.create_from_draft(alex_morgan()).unwrap();

    assert_eq!(
        names(&env, LibraryFilter::All, "MULLER"),
        ["M\u{fc}ller Lebenslauf"]
    );
    assert_eq!(
        names(&env, LibraryFilter::All, "m\u{fc}ller"),
        ["M\u{fc}ller Lebenslauf"]
    );
    // the name of the resume
    assert_eq!(
        names(&env, LibraryFilter::All, "data engineer"),
        ["Data engineer"]
    );
    // an organization of an entry
    assert_eq!(
        names(&env, LibraryFilter::All, "northwind"),
        ["Data engineer"]
    );
    // a version name
    let session = env.workspace.open_session(&sample).unwrap();
    let version = session.resume().versions[1].name.clone();
    drop(session);
    assert_eq!(
        names(&env, LibraryFilter::All, &version.to_uppercase()),
        ["Data engineer"]
    );
    // every word must be found
    assert_eq!(
        names(&env, LibraryFilter::All, "northwind zzzz"),
        Vec::<String>::new()
    );
    assert_eq!(
        names(&env, LibraryFilter::All, "  "),
        ["Data engineer", "M\u{fc}ller Lebenslauf"]
    );
}

#[test]
fn search_finds_texts_in_any_language_and_keeps_the_library_order() {
    let env = env();
    let sample = env.workspace.create_from_draft(alex_morgan()).unwrap();
    env.advance_ms(1000);
    let blank = env
        .workspace
        .create_blank("Data notes", &lang("en"))
        .unwrap();
    // the headline in German, which the sample has as a translation
    let session = env.workspace.open_session(&sample).unwrap();
    let german = session
        .resume()
        .header
        .headline
        .get(&lang("de"))
        .map(str::to_owned)
        .expect("the sample has a German headline");
    drop(session);
    assert_eq!(env.workspace.search(&german).unwrap(), vec![sample.clone()]);
    assert_eq!(env.workspace.search("data").unwrap(), vec![blank, sample]);
    assert_eq!(env.workspace.search("").unwrap().len(), 2);
}

#[test]
fn counts_do_not_depend_on_the_filter_or_the_search() {
    let env = env();
    let archived = blank(&env, "A");
    blank(&env, "B");
    blank(&env, "C");
    env.workspace.set_archived(&archived, true).unwrap();
    for filter in [
        LibraryFilter::All,
        LibraryFilter::Recent,
        LibraryFilter::Archived,
    ] {
        let counts = env.workspace.library_view(filter, "b").unwrap().counts;
        assert_eq!((counts.all, counts.archived), (2, 1), "{filter:?}");
    }
}
