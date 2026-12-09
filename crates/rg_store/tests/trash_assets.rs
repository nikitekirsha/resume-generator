//! Trash and assets.

mod common;

use std::fs;

use common::{another, env, path_of};
use pretty_assertions::assert_eq;
use rg_model::NodeId;
use rg_store::{SnapshotReason, StoreError, TRASH_RETENTION_DAYS};

#[test]
fn trashing_moves_the_file_and_the_assets_into_a_folder_named_after_the_id() {
    let env = env();
    let id = env.with_fixture().resume.id;
    env.store.put_asset(&id, "photo.jpg", b"jpeg").unwrap();
    env.clock.advance_seconds(10);
    env.store.trash(&id).unwrap();

    let files = env.files();
    assert!(
        files.contains(&format!("trash/{id}/data-engineer.json")),
        "{files:?}"
    );
    assert!(files.contains(&format!("trash/{id}/assets/photo.jpg")));
    assert!(files.contains(&format!("trash/{id}/meta.json")));
    assert!(!files.contains(&"data-engineer.json".to_owned()));
    assert!(
        !files
            .iter()
            .any(|f| f.starts_with("assets/") && f.ends_with("photo.jpg"))
    );
    assert!(matches!(
        env.store.load(&id),
        Err(StoreError::UnknownResume(_))
    ));
    assert_eq!(env.store.list().unwrap(), []);

    let meta = fs::read_to_string(path_of(&env, &format!("trash/{id}/meta.json"))).unwrap();
    assert!(meta.contains("2026-11-21T12:00:10Z") && meta.contains("data-engineer.json"));
}

#[test]
fn the_trash_lists_newest_deletion_first_with_name_file_and_time() {
    let env = env();
    let first = env.with_fixture().resume;
    let second = another("Backend", 2);
    env.store.create(&second).unwrap();
    env.store.trash(&first.id).unwrap();
    env.clock.advance_seconds(60);
    env.store.trash(&second.id).unwrap();

    let trashed = env.store.trashed().unwrap();
    let summary: Vec<_> = trashed
        .iter()
        .map(|t| (&t.id, t.name.as_str(), t.file.as_str()))
        .collect();
    assert_eq!(
        summary,
        [
            (&second.id, "Backend", "backend.json"),
            (&first.id, "Data engineer", "data-engineer.json")
        ]
    );
    assert_eq!(
        trashed[1].deleted_at,
        "2026-11-21T12:00:00Z".parse().unwrap()
    );
}

#[test]
fn restoring_from_the_trash_puts_the_file_and_the_assets_back() {
    let env = env();
    let loaded = env.with_fixture();
    let id = loaded.resume.id.clone();
    env.store.put_asset(&id, "original.pdf", b"%PDF").unwrap();
    env.store.trash(&id).unwrap();

    assert_eq!(
        env.store.restore_from_trash(&id).unwrap(),
        "data-engineer.json"
    );
    assert_eq!(env.store.load(&id).unwrap().revision, loaded.revision);
    assert_eq!(
        fs::read(env.store.asset_path(&id, "original.pdf").unwrap()).unwrap(),
        b"%PDF"
    );
    assert_eq!(env.store.trashed().unwrap(), []);
    assert!(!env.root().join("trash").join(id.as_str()).exists());
}

#[test]
fn restoring_from_the_trash_picks_a_free_name_when_the_old_one_is_taken() {
    let env = env();
    let id = env.with_fixture().resume.id;
    env.store.trash(&id).unwrap();
    let newcomer = another("Data engineer", 2);
    env.store.create(&newcomer).unwrap();

    assert_eq!(
        env.store.restore_from_trash(&id).unwrap(),
        "data-engineer-2.json"
    );
    assert_eq!(env.store.load(&id).unwrap().file, "data-engineer-2.json");
    assert_eq!(
        env.store.load(&newcomer.id).unwrap().file,
        "data-engineer.json"
    );
}

#[test]
fn restoring_a_resume_that_is_not_in_the_trash_says_so() {
    let env = env();
    let id = env.with_fixture().resume.id;
    assert!(matches!(
        env.store.restore_from_trash(&id),
        Err(StoreError::NotInTrash(_))
    ));
}

#[test]
fn purging_deletes_what_has_been_in_the_trash_longer_than_thirty_days_with_its_history() {
    let env = env();
    let old = env.with_fixture().resume;
    env.store
        .snapshot(&old, SnapshotReason::Marked, None)
        .unwrap();
    env.store.trash(&old.id).unwrap();
    env.clock.advance_seconds(10 * 86_400);
    let newer = another("Backend", 2);
    env.store.create(&newer).unwrap();
    env.store.trash(&newer.id).unwrap();

    env.clock.advance_seconds(20 * 86_400);
    assert_eq!(env.store.purge_trash(TRASH_RETENTION_DAYS).unwrap(), 0);
    env.clock.advance_seconds(1);
    assert_eq!(env.store.purge_trash(TRASH_RETENTION_DAYS).unwrap(), 1);
    let left: Vec<_> = env
        .store
        .trashed()
        .unwrap()
        .into_iter()
        .map(|t| t.id)
        .collect();
    assert_eq!(left, std::slice::from_ref(&newer.id));
    assert_eq!(env.store.history(&old.id).unwrap(), vec![]);

    env.clock.advance_seconds(10 * 86_400);
    assert_eq!(env.store.purge_trash(TRASH_RETENTION_DAYS).unwrap(), 1);
    assert_eq!(env.store.trashed().unwrap(), []);
}

#[test]
fn a_damaged_file_can_be_trashed_too() {
    let env = env();
    let id = env.with_fixture().resume.id;
    fs::write(path_of(&env, "data-engineer.json"), "{ broken").unwrap();
    env.store.list().unwrap();
    env.store.trash(&id).unwrap();
    assert_eq!(env.store.trashed().unwrap()[0].name, "data-engineer");
}

#[test]
fn assets_are_put_found_replaced_and_removed() {
    let env = env();
    let id = env.with_fixture().resume.id;
    assert!(matches!(
        env.store.asset_path(&id, "photo.jpg"),
        Err(StoreError::AssetNotFound { .. })
    ));
    env.store.put_asset(&id, "photo.jpg", b"one").unwrap();
    env.store.put_asset(&id, "photo.jpg", b"two").unwrap();
    let path = env.store.asset_path(&id, "photo.jpg").unwrap();
    assert_eq!(
        path,
        env.root()
            .join("assets")
            .join(id.as_str())
            .join("photo.jpg")
    );
    assert_eq!(fs::read(&path).unwrap(), b"two");

    env.store.remove_asset(&id, "photo.jpg").unwrap();
    env.store.remove_asset(&id, "photo.jpg").unwrap();
    assert!(!path.exists());
    assert!(!env.root().join("assets").join(id.as_str()).exists());
}

#[test]
fn asset_names_cannot_point_outside_the_asset_folder() {
    let env = env();
    let id: NodeId = env.with_fixture().resume.id;
    for name in ["", ".", "..", "../x.jpg", "a/b.jpg", "a\\b.jpg"] {
        assert!(
            matches!(
                env.store.put_asset(&id, name, b"x"),
                Err(StoreError::InvalidName(_))
            ),
            "{name:?}"
        );
        assert!(matches!(
            env.store.asset_path(&id, name),
            Err(StoreError::InvalidName(_))
        ));
        assert!(matches!(
            env.store.remove_asset(&id, name),
            Err(StoreError::InvalidName(_))
        ));
    }
}

#[test]
fn trashing_a_resume_again_replaces_its_older_trash_entry() {
    let env = env();
    let loaded = env.with_fixture();
    let id = loaded.resume.id.clone();
    let backup = env.dir.path().join("Backups");
    env.store
        .backup_to(&backup, &jiff::tz::TimeZone::UTC)
        .unwrap();
    env.store.trash(&id).unwrap();
    let zip = fs::read_dir(&backup)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    env.store.restore_from_backup(&zip).unwrap();
    env.clock.advance_seconds(60);

    env.store.trash(&id).unwrap();

    let trashed = env.store.trashed().unwrap();
    assert_eq!(trashed.len(), 1);
    assert_eq!(
        trashed[0].deleted_at,
        "2026-11-21T12:01:00Z".parse().unwrap()
    );
    assert_eq!(env.store.list().unwrap(), []);
    assert!(env.files().iter().all(|file| !file.contains(".older")));
}

#[cfg(unix)]
#[test]
fn a_failed_trash_leaves_the_resume_and_its_assets_in_the_library() {
    use std::os::unix::fs::PermissionsExt as _;
    let env = env();
    let id = env.with_fixture().resume.id;
    env.store.put_asset(&id, "photo.jpg", b"jpeg").unwrap();
    // The resume file cannot leave a folder that cannot be written.
    fs::set_permissions(env.root(), fs::Permissions::from_mode(0o555)).unwrap();
    let trashed = env.store.trash(&id);
    fs::set_permissions(env.root(), fs::Permissions::from_mode(0o755)).unwrap();

    assert!(trashed.is_err());
    assert!(env.store.load(&id).is_ok());
    assert!(env.store.asset_path(&id, "photo.jpg").is_ok());
    assert_eq!(env.store.trashed().unwrap(), []);
    env.store.trash(&id).unwrap();
    assert_eq!(env.store.trashed().unwrap().len(), 1);
}
