//! Restoring from a backup ZIP.

mod common;

use std::fs;

use common::{another, env};
use pretty_assertions::assert_eq;
use rg_store::{SnapshotReason, StoreError};

#[test]
fn a_resume_the_library_lacks_is_added_with_its_assets_and_history() {
    let env = env();
    let sample = env.with_fixture().resume;
    env.store
        .put_asset(&sample.id, "photo.jpg", b"jpeg")
        .unwrap();
    env.store
        .snapshot(&sample, SnapshotReason::Marked, None)
        .unwrap();
    let zip = env
        .store
        .backup_to(&env.dir.path().join("Backups"))
        .unwrap();

    let other = env.dir.path().join("Other");
    let fresh = rg_store::Store::open(&other, env.clock.clone()).unwrap();
    let report = fresh.restore_from_backup(&zip).unwrap();

    assert_eq!(report.added.len(), 1);
    assert_eq!(report.added[0].name, "Data engineer");
    assert_eq!(report.replaced, vec![]);
    assert_eq!(fresh.load(&sample.id).unwrap().resume.name, "Data engineer");
    assert!(fresh.asset_path(&sample.id, "photo.jpg").is_ok());
    assert_eq!(fresh.history(&sample.id).unwrap().len(), 1);
}

#[test]
fn a_resume_that_differs_is_replaced_after_its_current_state_is_kept() {
    let env = env();
    let mut sample = env.with_fixture();
    let zip = env
        .store
        .backup_to(&env.dir.path().join("Backups"))
        .unwrap();
    sample
        .resume
        .header
        .headline
        .set("en".parse().unwrap(), "Changed later".into());
    env.store.save(&mut sample.resume, sample.revision).unwrap();

    let report = env.store.restore_from_backup(&zip).unwrap();

    assert_eq!(report.replaced.len(), 1);
    assert_eq!(report.added, vec![]);
    let loaded = env.store.load(&sample.resume.id).unwrap().resume;
    assert_eq!(
        loaded.header.headline.get(&"en".parse().unwrap()),
        Some("Senior Data Engineer")
    );
    let history = env.store.history(&sample.resume.id).unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].reason, SnapshotReason::BeforeRestore);
    let kept = env
        .store
        .read_snapshot(&sample.resume.id, &history[0].id)
        .unwrap();
    assert_eq!(
        kept.header.headline.get(&"en".parse().unwrap()),
        Some("Changed later")
    );
}

#[test]
fn a_resume_that_is_the_same_is_left_alone() {
    let env = env();
    let sample = env.with_fixture().resume;
    let zip = env
        .store
        .backup_to(&env.dir.path().join("Backups"))
        .unwrap();
    let report = env.store.restore_from_backup(&zip).unwrap();
    assert_eq!((report.added.len(), report.replaced.len()), (0, 0));
    assert_eq!(env.store.history(&sample.id).unwrap(), vec![]);
}

#[test]
fn a_damaged_resume_in_the_backup_is_reported_and_the_rest_is_restored() {
    let env = env();
    env.with_fixture();
    let backend = another("Backend", 2);
    env.store.create(&backend).unwrap();
    fs::write(env.root().join("backend.json"), "{ not json").unwrap();
    let zip = env
        .store
        .backup_to(&env.dir.path().join("Backups"))
        .unwrap();
    let fresh = rg_store::Store::open(env.dir.path().join("Other"), env.clock.clone()).unwrap();
    let report = fresh.restore_from_backup(&zip).unwrap();
    assert_eq!(report.added.len(), 1);
    assert_eq!(report.unreadable, vec!["backend.json".to_owned()]);
}

#[test]
fn a_file_that_is_not_a_zip_is_damaged() {
    let env = env();
    let path = env.dir.path().join("fake.zip");
    fs::write(&path, "nope").unwrap();
    assert!(matches!(
        env.store.restore_from_backup(&path),
        Err(StoreError::Damaged { .. })
    ));
}

#[test]
fn pending_imports_come_back_unless_the_folder_has_them() {
    let env = env();
    let draft = env.root().join("imports").join("draftdraft");
    fs::create_dir_all(&draft).unwrap();
    fs::write(draft.join("draft.json"), "{}").unwrap();
    let zip = env
        .store
        .backup_to(&env.dir.path().join("Backups"))
        .unwrap();
    let fresh = rg_store::Store::open(env.dir.path().join("Other"), env.clock.clone()).unwrap();
    fresh.restore_from_backup(&zip).unwrap();
    assert_eq!(
        fs::read(fresh.root().join("imports/draftdraft/draft.json")).unwrap(),
        b"{}"
    );
    fs::write(fresh.root().join("imports/draftdraft/draft.json"), "mine").unwrap();
    fresh.restore_from_backup(&zip).unwrap();
    assert_eq!(
        fs::read(fresh.root().join("imports/draftdraft/draft.json")).unwrap(),
        b"mine"
    );
}
