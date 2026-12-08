//! Files, saving, conflicts, relinking and the library of `rg_store`.

mod common;

use std::fs;

use common::{FIXTURE_JSON, another, env, id_of, path_of};
use pretty_assertions::assert_eq;
use rg_model::fixtures::alex_morgan;
use rg_model::{Resume, SCHEMA_VERSION};
use rg_store::{LibraryEntry, RelinkMode, Revision, SnapshotReason, StoreError};

#[test]
fn opening_creates_the_folders_of_the_layout() {
    let env = env();
    for dir in ["assets", "history", "trash"] {
        assert!(env.root().join(dir).is_dir(), "{dir}");
    }
}

#[test]
fn a_created_resume_is_the_fixture_file_and_loads_back_equal() {
    let env = env();
    let loaded = env.with_fixture();
    assert_eq!(loaded.resume, alex_morgan());
    assert_eq!(loaded.file, "data-engineer.json");
    assert_eq!(loaded.issues, vec![]);
    let on_disk = fs::read_to_string(path_of(&env, "data-engineer.json")).unwrap();
    assert_eq!(on_disk, FIXTURE_JSON);
    assert_eq!(loaded.revision, Revision::of(FIXTURE_JSON.as_bytes()));
}

#[test]
fn creating_a_resume_twice_is_refused() {
    let env = env();
    env.with_fixture();
    assert!(matches!(
        env.store.create(&alex_morgan()),
        Err(StoreError::AlreadyExists(_))
    ));
}

#[test]
fn loading_an_unknown_id_says_so() {
    let env = env();
    let id = id_of(&alex_morgan());
    assert!(matches!(
        env.store.load(&id),
        Err(StoreError::UnknownResume(_))
    ));
}

#[test]
fn saving_stamps_modified_writes_the_file_and_returns_its_revision() {
    let env = env();
    let mut loaded = env.with_fixture();
    env.clock.advance_seconds(90);
    loaded.resume.header.headline =
        rg_model::Text::of(&"en".parse().unwrap(), "Staff Data Engineer");
    let revision = env.store.save(&mut loaded.resume, loaded.revision).unwrap();

    let now = env.store.load(&loaded.resume.id).unwrap();
    assert_eq!(now.revision, revision);
    assert_eq!(now.resume, loaded.resume);
    assert_eq!(now.resume.modified, "2026-11-21T12:01:30Z".parse().unwrap());
    assert_eq!(now.resume.created, alex_morgan().created);
}

#[test]
fn a_chain_of_saves_follows_the_returned_revisions() {
    let env = env();
    let mut loaded = env.with_fixture();
    let mut revision = loaded.revision;
    for step in 1..=3 {
        env.clock.advance_seconds(step);
        revision = env.store.save(&mut loaded.resume, revision).unwrap();
    }
    assert_eq!(
        env.store.load(&loaded.resume.id).unwrap().revision,
        revision
    );
}

#[test]
fn saving_leaves_no_temporary_files() {
    let env = env();
    let mut loaded = env.with_fixture();
    env.store.save(&mut loaded.resume, loaded.revision).unwrap();
    env.store
        .put_asset(&loaded.resume.id, "photo.jpg", b"jpeg")
        .unwrap();
    env.store
        .snapshot(&loaded.resume, SnapshotReason::Marked, None)
        .unwrap();
    let files = env.files();
    assert!(files.iter().all(|f| !f.contains(".tmp")), "{files:?}");
    assert!(files.contains(&"data-engineer.json".to_owned()));
}

#[cfg(unix)]
#[test]
fn a_failed_write_keeps_the_old_file_whole_and_leaves_nothing_behind() {
    use std::os::unix::fs::PermissionsExt;

    let env = env();
    let mut loaded = env.with_fixture();
    let before = fs::read(path_of(&env, "data-engineer.json")).unwrap();
    let modified_before = loaded.resume.modified;

    let root = env.root().to_owned();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o555)).unwrap();
    if fs::File::create(root.join("probe")).is_ok() {
        fs::remove_file(root.join("probe")).unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o755)).unwrap();
        eprintln!("skipped: this process ignores folder permissions (running as root)");
        return;
    }
    loaded.resume.name = "Renamed".into();
    let result = env.store.save(&mut loaded.resume, loaded.revision);
    fs::set_permissions(&root, fs::Permissions::from_mode(0o755)).unwrap();

    assert!(matches!(result, Err(StoreError::Io { .. })), "{result:?}");
    assert_eq!(
        fs::read(path_of(&env, "data-engineer.json")).unwrap(),
        before
    );
    assert_eq!(loaded.resume.modified, modified_before);
    assert!(env.files().iter().all(|f| !f.contains(".tmp")));
    assert_eq!(
        env.store.load(&loaded.resume.id).unwrap().revision,
        loaded.revision
    );
}

#[test]
fn renaming_a_resume_moves_its_file_and_the_index_at_the_next_save() {
    let env = env();
    let mut loaded = env.with_fixture();
    loaded.resume.name = "Platform engineer".into();
    env.store.save(&mut loaded.resume, loaded.revision).unwrap();

    let files = env.files();
    assert!(
        files.contains(&"platform-engineer.json".to_owned()),
        "{files:?}"
    );
    assert!(!files.contains(&"data-engineer.json".to_owned()));
    let index: serde_json::Value =
        serde_json::from_slice(&fs::read(path_of(&env, "index.json")).unwrap()).unwrap();
    assert_eq!(index[loaded.resume.id.as_str()], "platform-engineer.json");
    assert_eq!(
        env.store.load(&loaded.resume.id).unwrap().file,
        "platform-engineer.json"
    );
}

#[test]
fn resumes_with_the_same_name_get_numbered_files() {
    let env = env();
    for (n, seed) in [(1, 1), (2, 2), (3, 3)] {
        let resume = another("Data engineer", seed);
        env.store.create(&resume).unwrap();
        let file = env.store.load(&resume.id).unwrap().file;
        let expected = if n == 1 {
            "data-engineer.json".to_owned()
        } else {
            format!("data-engineer-{n}.json")
        };
        assert_eq!(file, expected);
    }
}

#[test]
fn a_numbered_file_is_kept_while_the_name_keeps_its_slug_and_renaming_into_a_taken_slug_numbers_again()
 {
    let env = env();
    let first = another("Data engineer", 1);
    let mut second = another("Data engineer", 2);
    env.store.create(&first).unwrap();
    env.store.create(&second).unwrap();

    let loaded = env.store.load(&second.id).unwrap();
    second.name = "Data Engineer!".into();
    env.store.save(&mut second, loaded.revision).unwrap();
    assert_eq!(
        env.store.load(&second.id).unwrap().file,
        "data-engineer-2.json"
    );

    let revision = env.store.load(&second.id).unwrap().revision;
    second.name = "Data".into();
    let revision = env.store.save(&mut second, revision).unwrap();
    assert_eq!(env.store.load(&second.id).unwrap().file, "data.json");
    let mut first_resume = env.store.load(&first.id).unwrap();
    first_resume.resume.name = "Data".into();
    env.store
        .save(&mut first_resume.resume, first_resume.revision)
        .unwrap();
    assert_eq!(env.store.load(&first.id).unwrap().file, "data-2.json");
    assert_eq!(env.store.load(&second.id).unwrap().revision, revision);
}

#[test]
fn a_name_that_slugs_to_the_index_file_gets_another_file_name() {
    let env = env();
    let resume = another("Index", 1);
    env.store.create(&resume).unwrap();
    assert_eq!(env.store.load(&resume.id).unwrap().file, "index-2.json");
}

#[test]
fn a_write_by_another_tool_makes_the_next_save_a_conflict_and_writes_nothing() {
    let env = env();
    let mut loaded = env.with_fixture();
    let external = FIXTURE_JSON.replace("Senior Data Engineer", "Staff Data Engineer");
    fs::write(path_of(&env, "data-engineer.json"), &external).unwrap();

    loaded.resume.name = "Mine".into();
    let Err(StoreError::Conflict {
        disk,
        disk_revision,
    }) = env.store.save(&mut loaded.resume, loaded.revision)
    else {
        panic!("expected a conflict");
    };
    assert_eq!(disk.name, "Data engineer");
    assert_eq!(disk_revision, Revision::of(external.as_bytes()));
    assert_eq!(
        fs::read_to_string(path_of(&env, "data-engineer.json")).unwrap(),
        external
    );
    assert_eq!(env.files(), ["data-engineer.json", "index.json"]);
}

fn conflicted(env: &common::Env) -> (Resume, Revision, Resume) {
    let mut mine = env.with_fixture().resume;
    let expected = env.store.load(&mine.id).unwrap().revision;
    let external = FIXTURE_JSON.replace("Senior Data Engineer", "Staff Data Engineer");
    fs::write(path_of(env, "data-engineer.json"), external).unwrap();
    mine.name = "Mine".into();
    let Err(StoreError::Conflict {
        disk,
        disk_revision,
    }) = env.store.save(&mut mine, expected)
    else {
        panic!("expected a conflict");
    };
    (mine, disk_revision, *disk)
}

#[test]
fn keeping_my_copy_writes_it_and_sends_the_disk_copy_to_history() {
    let env = env();
    let (mut mine, disk_revision, disk) = conflicted(&env);
    env.clock.advance_seconds(5);
    env.store
        .resolve_conflict_keep_mine(&mut mine, disk_revision)
        .unwrap();

    let now = env.store.load(&mine.id).unwrap();
    assert_eq!(now.resume.name, "Mine");
    let history = env.store.history(&mine.id).unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].reason, SnapshotReason::ChangedElsewhere);
    assert_eq!(
        env.store.read_snapshot(&mine.id, &history[0].id).unwrap(),
        disk
    );
}

#[test]
fn taking_the_disk_copy_returns_it_and_sends_my_copy_to_history() {
    let env = env();
    let (mine, disk_revision, disk) = conflicted(&env);
    let loaded = env
        .store
        .resolve_conflict_take_disk(&mine, disk_revision)
        .unwrap();

    assert_eq!(loaded.resume, disk);
    assert_eq!(loaded.revision, disk_revision);
    let history = env.store.history(&mine.id).unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].reason, SnapshotReason::ChangedElsewhere);
    assert_eq!(
        env.store.read_snapshot(&mine.id, &history[0].id).unwrap(),
        mine
    );
    assert_eq!(env.store.load(&mine.id).unwrap().resume, disk);
}

#[test]
fn a_resolution_against_a_file_that_changed_again_is_a_new_conflict() {
    let env = env();
    let (mut mine, disk_revision, _) = conflicted(&env);
    fs::write(
        path_of(&env, "data-engineer.json"),
        FIXTURE_JSON.replace("Alex", "Alexa"),
    )
    .unwrap();
    let result = env
        .store
        .resolve_conflict_keep_mine(&mut mine, disk_revision);
    assert!(
        matches!(result, Err(StoreError::Conflict { .. })),
        "{result:?}"
    );
    assert_eq!(env.store.history(&mine.id).unwrap(), vec![]);
}

#[test]
fn the_library_lists_summaries_sorted_by_file_name() {
    let env = env();
    env.with_fixture();
    env.store.create(&another("Backend", 5)).unwrap();
    let entries = env.store.list().unwrap();
    let [LibraryEntry::Resume(backend), LibraryEntry::Resume(data)] = entries.as_slice() else {
        panic!("{entries:?}");
    };
    assert_eq!(backend.file, "backend.json");
    assert_eq!(data.name, "Data engineer");
    assert_eq!(data.versions, ["Senior", "Platform · Stripe", "Startup"]);
    assert_eq!(data.modified, alex_morgan().modified);
    assert_eq!(data.size, FIXTURE_JSON.len() as u64);
    assert_eq!(data.id, alex_morgan().id);
}

#[test]
fn a_damaged_file_is_listed_as_damaged_and_its_history_stays_reachable_through_the_index() {
    let env = env();
    let loaded = env.with_fixture();
    let id = loaded.resume.id.clone();
    let snapshot = env
        .store
        .snapshot(
            &loaded.resume,
            SnapshotReason::Marked,
            Some("Marked with ⌘S".into()),
        )
        .unwrap();
    env.store.list().unwrap();
    fs::write(path_of(&env, "data-engineer.json"), "{ \"id\": ").unwrap();

    assert_eq!(
        env.store.list().unwrap(),
        [LibraryEntry::Damaged {
            file: "data-engineer.json".into(),
            id: Some(id.clone())
        }]
    );
    assert!(matches!(
        env.store.load(&id),
        Err(StoreError::Damaged { .. })
    ));
    let history = env.store.history(&id).unwrap();
    assert_eq!(
        history.iter().map(|h| &h.id).collect::<Vec<_>>(),
        [&snapshot]
    );
}

#[test]
fn a_damaged_file_that_names_its_resume_is_identified_without_the_index() {
    let env = env();
    let loaded = env.with_fixture();
    let broken = FIXTURE_JSON.replace("\"sections\": [", "\"sections\": 5, \"x\": [");
    fs::write(path_of(&env, "data-engineer.json"), broken).unwrap();
    fs::remove_file(path_of(&env, "index.json")).unwrap();
    assert_eq!(
        env.store.list().unwrap(),
        [LibraryEntry::Damaged {
            file: "data-engineer.json".into(),
            id: Some(loaded.resume.id)
        }]
    );
}

#[test]
fn a_damaged_file_with_no_readable_id_and_no_index_has_no_id() {
    let env = env();
    env.with_fixture();
    fs::write(path_of(&env, "data-engineer.json"), "garbage").unwrap();
    fs::remove_file(path_of(&env, "index.json")).unwrap();
    assert_eq!(
        env.store.list().unwrap(),
        [LibraryEntry::Damaged {
            file: "data-engineer.json".into(),
            id: None
        }]
    );
}

#[test]
fn a_resume_with_duplicate_ids_is_damaged_but_one_with_minor_issues_loads_with_them() {
    let env = env();
    let loaded = env.with_fixture();
    let id = loaded.resume.id.clone();

    let mut minor = loaded.resume.clone();
    minor.languages.exported.insert("fr".parse().unwrap());
    fs::write(
        path_of(&env, "data-engineer.json"),
        format!("{}\n", minor.to_json_pretty().unwrap()),
    )
    .unwrap();
    let opened = env.store.load(&id).unwrap();
    assert_eq!(opened.resume, minor);
    assert_eq!(opened.issues.len(), 1, "{:?}", opened.issues);

    let mut duplicate = loaded.resume.clone();
    duplicate.sections[1] = duplicate.sections[0].clone();
    fs::write(
        path_of(&env, "data-engineer.json"),
        duplicate.to_json_pretty().unwrap(),
    )
    .unwrap();
    let Err(StoreError::Damaged { reason, .. }) = env.store.load(&id) else {
        panic!("expected a damaged file");
    };
    assert!(reason.contains("more than once"), "{reason}");
}

#[test]
fn a_file_from_a_newer_version_is_reported_as_unsupported() {
    let env = env();
    let loaded = env.with_fixture();
    let newer = FIXTURE_JSON.replace("\"schema_version\": 1", "\"schema_version\": 2");
    fs::write(path_of(&env, "data-engineer.json"), newer).unwrap();
    let Err(StoreError::UnsupportedVersion {
        found, supported, ..
    }) = env.store.load(&loaded.resume.id)
    else {
        panic!("expected an unsupported version");
    };
    assert_eq!((found, supported), (2, SCHEMA_VERSION));
    assert!(matches!(
        env.store.list().unwrap()[0],
        LibraryEntry::Damaged { .. }
    ));
}

#[test]
fn a_file_deleted_outside_the_app_is_reported_missing_under_its_old_name() {
    let env = env();
    let mut loaded = env.with_fixture();
    fs::remove_file(path_of(&env, "data-engineer.json")).unwrap();

    let Err(StoreError::NotFound { file }) = env.store.load(&loaded.resume.id) else {
        panic!("expected a missing file");
    };
    assert_eq!(file, "data-engineer.json");
    assert!(matches!(
        env.store.save(&mut loaded.resume, loaded.revision),
        Err(StoreError::NotFound { .. })
    ));
    assert_eq!(env.store.list().unwrap(), []);
}

#[test]
fn a_file_renamed_outside_the_app_is_found_again_by_scanning() {
    let env = env();
    let loaded = env.with_fixture();
    fs::rename(
        path_of(&env, "data-engineer.json"),
        path_of(&env, "my-cv.json"),
    )
    .unwrap();
    assert_eq!(
        env.store.load(&loaded.resume.id).unwrap().file,
        "my-cv.json"
    );
}

#[test]
fn a_missing_index_is_rebuilt_by_scanning() {
    let env = env();
    let loaded = env.with_fixture();
    fs::remove_file(path_of(&env, "index.json")).unwrap();
    assert_eq!(
        env.store.load(&loaded.resume.id).unwrap().resume,
        loaded.resume
    );
    assert!(path_of(&env, "index.json").is_file());
}

#[test]
fn relinking_copies_an_outside_file_into_the_store_for_a_missing_resume() {
    let env = env();
    let loaded = env.with_fixture();
    let outside = env.dir.path().join("somewhere").join("copy.json");
    fs::create_dir_all(outside.parent().unwrap()).unwrap();
    fs::write(&outside, FIXTURE_JSON).unwrap();
    fs::remove_file(path_of(&env, "data-engineer.json")).unwrap();

    let relinked = env
        .store
        .relink(&loaded.resume.id, &outside, RelinkMode::SameResume)
        .unwrap();
    assert_eq!(relinked.file, "data-engineer.json");
    assert_eq!(relinked.resume, loaded.resume);
    assert_eq!(
        fs::read_to_string(path_of(&env, "data-engineer.json")).unwrap(),
        FIXTURE_JSON
    );
    assert!(outside.is_file(), "the original stays where it was");
    assert_eq!(
        env.store.load(&loaded.resume.id).unwrap().revision,
        relinked.revision
    );
}

#[test]
fn relinking_a_file_of_another_resume_needs_the_explicit_mode() {
    let env = env();
    let loaded = env.with_fixture();
    let other = another("Other", 9);
    let outside = env.dir.path().join("other.json");
    fs::write(&outside, format!("{}\n", other.to_json_pretty().unwrap())).unwrap();
    fs::remove_file(path_of(&env, "data-engineer.json")).unwrap();

    let refused = env
        .store
        .relink(&loaded.resume.id, &outside, RelinkMode::SameResume);
    assert!(
        matches!(refused, Err(StoreError::IdMismatch { .. })),
        "{refused:?}"
    );
    assert!(!path_of(&env, "other.json").exists());

    let accepted = env
        .store
        .relink(&loaded.resume.id, &outside, RelinkMode::AnyResume)
        .unwrap();
    assert_eq!(accepted.resume.id, other.id);
    assert_eq!(accepted.file, "other.json");
    assert!(matches!(
        env.store.load(&loaded.resume.id),
        Err(StoreError::UnknownResume(_))
    ));
}

#[test]
fn relinking_refuses_broken_files_and_resumes_that_still_have_their_file() {
    let env = env();
    let loaded = env.with_fixture();
    let outside = env.dir.path().join("copy.json");
    fs::write(&outside, FIXTURE_JSON).unwrap();
    assert!(matches!(
        env.store
            .relink(&loaded.resume.id, &outside, RelinkMode::SameResume),
        Err(StoreError::AlreadyExists(_))
    ));

    fs::remove_file(path_of(&env, "data-engineer.json")).unwrap();
    fs::write(&outside, "not a resume").unwrap();
    assert!(matches!(
        env.store
            .relink(&loaded.resume.id, &outside, RelinkMode::SameResume),
        Err(StoreError::Damaged { .. })
    ));
    assert!(env.files().iter().all(|f| f == "index.json"));
}
