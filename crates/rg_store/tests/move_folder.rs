//! Moving the data folder.

mod common;

use std::fs;

use common::env;
use rg_store::{MoveOutcome, StoreError, move_data_folder};

#[test]
fn an_empty_target_gets_everything_and_the_old_files_go() {
    let env = env();
    let sample = env.with_fixture().resume;
    env.store
        .put_asset(&sample.id, "photo.jpg", b"jpeg")
        .unwrap();
    env.store
        .snapshot(&sample, rg_store::SnapshotReason::Marked, None)
        .unwrap();
    let target = env.dir.path().join("New place");

    let outcome = move_data_folder(env.root(), &target).unwrap();

    assert!(matches!(outcome, MoveOutcome::Moved { files } if files >= 4));
    let moved = rg_store::Store::open(&target, env.clock.clone()).unwrap();
    assert_eq!(moved.load(&sample.id).unwrap().resume, sample);
    assert!(moved.asset_path(&sample.id, "photo.jpg").is_ok());
    assert_eq!(moved.history(&sample.id).unwrap().len(), 1);
    assert!(!env.root().exists(), "the empty old folder is removed too");
}

#[test]
fn a_target_that_holds_a_library_is_left_alone_and_so_is_the_source() {
    let env = env();
    env.with_fixture();
    let target = env.dir.path().join("Existing");
    let other = rg_store::Store::open(&target, env.clock.clone()).unwrap();
    other.create(&common::another("Backend", 2)).unwrap();

    let outcome = move_data_folder(env.root(), &target).unwrap();

    assert_eq!(outcome, MoveOutcome::TargetHoldsLibrary { resumes: 1 });
    assert!(env.root().join("data-engineer.json").exists());
    assert!(!target.join("data-engineer.json").exists());
}

#[test]
fn a_target_with_other_files_the_same_folder_and_nested_folders_are_refused() {
    let env = env();
    env.with_fixture();
    let busy = env.dir.path().join("Busy");
    fs::create_dir_all(&busy).unwrap();
    fs::write(busy.join("notes.txt"), "keep").unwrap();
    let inside = env.root().join("inside").join("deeper");
    for target in [busy, env.root().to_owned(), inside.clone()] {
        assert!(
            matches!(
                move_data_folder(env.root(), &target),
                Err(StoreError::UnusableFolder { .. })
            ),
            "{}",
            target.display()
        );
    }
    assert!(env.root().join("data-engineer.json").exists());
    assert!(
        !env.root().join("inside").exists(),
        "a refused folder is not made"
    );
}

#[test]
fn a_failed_copy_into_a_new_folder_removes_the_folder_again() {
    let env = env();
    env.with_fixture();
    fs::write(env.root().join("unreadable.json"), "{}").unwrap();
    let target = env.dir.path().join("New").join("place");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let file = env.root().join("unreadable.json");
        fs::set_permissions(&file, fs::Permissions::from_mode(0o000)).unwrap();
        assert!(move_data_folder(env.root(), &target).is_err());
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(!env.dir.path().join("New").exists());
    }
    let outcome = move_data_folder(env.root(), &target).unwrap();
    assert!(matches!(outcome, MoveOutcome::Moved { .. }));
    assert!(target.join("data-engineer.json").exists());
}

#[test]
fn files_the_store_does_not_own_stay_in_the_old_folder() {
    let env = env();
    env.with_fixture();
    fs::write(env.root().join(".settings.json"), "{}").unwrap();
    fs::create_dir_all(env.root().join("Backups")).unwrap();
    fs::write(env.root().join("Backups").join("backup.zip"), "zip").unwrap();
    let target = env.dir.path().join("New place");

    move_data_folder(env.root(), &target).unwrap();

    assert!(target.join("data-engineer.json").exists());
    assert!(!target.join(".settings.json").exists());
    assert!(!target.join("Backups").exists());
    assert!(env.root().join(".settings.json").exists());
    assert!(env.root().join("Backups").join("backup.zip").exists());
}

#[cfg(unix)]
#[test]
fn a_failed_copy_leaves_the_target_as_it_was_and_the_move_can_be_tried_again() {
    use std::os::unix::fs::PermissionsExt as _;
    let env = env();
    let sample = env.with_fixture().resume;
    env.store
        .put_asset(&sample.id, "photo.jpg", b"jpeg")
        .unwrap();
    let photo = env.store.asset_path(&sample.id, "photo.jpg").unwrap();
    fs::set_permissions(&photo, fs::Permissions::from_mode(0o000)).unwrap();
    let target = env.dir.path().join("New place");
    fs::create_dir_all(&target).unwrap();

    assert!(move_data_folder(env.root(), &target).is_err());
    assert_eq!(
        fs::read_dir(&target).unwrap().count(),
        0,
        "the target is empty again"
    );
    assert!(env.root().join("data-engineer.json").exists());

    fs::set_permissions(&photo, fs::Permissions::from_mode(0o644)).unwrap();
    let outcome = move_data_folder(env.root(), &target).unwrap();
    assert!(matches!(outcome, MoveOutcome::Moved { .. }));
    assert!(target.join("data-engineer.json").exists());
}
