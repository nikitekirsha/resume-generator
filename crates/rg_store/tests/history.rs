//! Snapshots, restoring, retention.

mod common;

use std::fs;

use common::{env, path_of};
use pretty_assertions::assert_eq;
use rg_model::Text;
use rg_store::{HISTORY_RETENTION_DAYS, LibraryEntry, SnapshotId, SnapshotReason, StoreError};

fn headline(text: &str) -> Text {
    Text::of(&"en".parse().unwrap(), text)
}

#[test]
fn history_lists_newest_first_with_reason_detail_and_time() {
    let env = env();
    let loaded = env.with_fixture();
    let id = &loaded.resume.id;
    let export = env
        .store
        .snapshot(
            &loaded.resume,
            SnapshotReason::BeforeExport,
            Some("PDF, Senior".into()),
        )
        .unwrap();
    env.clock.advance_seconds(60);
    let agent = env
        .store
        .snapshot(
            &loaded.resume,
            SnapshotReason::AgentChanges,
            Some("5 of 6 changes from Claude Code".into()),
        )
        .unwrap();
    env.clock.advance_seconds(60);
    let marked = env
        .store
        .snapshot(&loaded.resume, SnapshotReason::Marked, None)
        .unwrap();

    let history = env.store.history(id).unwrap();
    let summary: Vec<_> = history
        .iter()
        .map(|h| (h.id.clone(), h.reason, h.detail.clone()))
        .collect();
    assert_eq!(
        summary,
        [
            (marked, SnapshotReason::Marked, None),
            (
                agent,
                SnapshotReason::AgentChanges,
                Some("5 of 6 changes from Claude Code".to_owned())
            ),
            (
                export,
                SnapshotReason::BeforeExport,
                Some("PDF, Senior".to_owned())
            ),
        ]
    );
    assert_eq!(history[0].created, "2026-11-21T12:02:00Z".parse().unwrap());
    assert_eq!(history[2].id.as_str(), "20261121T120000Z-before-export");
}

#[test]
fn a_snapshot_is_a_gzipped_json_file_next_to_a_sidecar() {
    let env = env();
    let loaded = env.with_fixture();
    env.store
        .snapshot(
            &loaded.resume,
            SnapshotReason::Marked,
            Some("Marked with ⌘S".into()),
        )
        .unwrap();
    let dir = format!("history/{}", loaded.resume.id);
    let files = env.files();
    assert!(
        files.contains(&format!("{dir}/20261121T120000Z-marked.json.gz")),
        "{files:?}"
    );
    assert!(files.contains(&format!("{dir}/20261121T120000Z-marked.meta.json")));
    let sidecar = fs::read_to_string(path_of(
        &env,
        &format!("{dir}/20261121T120000Z-marked.meta.json"),
    ))
    .unwrap();
    assert!(sidecar.contains("\"reason\": \"marked\"") && sidecar.contains("Marked with ⌘S"));
}

#[test]
fn snapshots_taken_in_the_same_second_do_not_overwrite_each_other() {
    let env = env();
    let loaded = env.with_fixture();
    let a = env
        .store
        .snapshot(&loaded.resume, SnapshotReason::Marked, None)
        .unwrap();
    let b = env
        .store
        .snapshot(&loaded.resume, SnapshotReason::Marked, None)
        .unwrap();
    assert_ne!(a, b);
    let history = env.store.history(&loaded.resume.id).unwrap();
    assert_eq!(history.iter().map(|h| &h.id).collect::<Vec<_>>(), [&b, &a]);
}

#[test]
fn a_snapshot_whose_sidecar_is_lost_is_still_listed_from_its_file_name() {
    let env = env();
    let loaded = env.with_fixture();
    let id = env
        .store
        .snapshot(
            &loaded.resume,
            SnapshotReason::BeforeRestore,
            Some("x".into()),
        )
        .unwrap();
    let sidecar = format!("history/{}/{id}.meta.json", loaded.resume.id);
    fs::remove_file(path_of(&env, &sidecar)).unwrap();
    let history = env.store.history(&loaded.resume.id).unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].reason, SnapshotReason::BeforeRestore);
    assert_eq!(history[0].detail, None);
    assert_eq!(history[0].created, "2026-11-21T12:00:00Z".parse().unwrap());
}

#[test]
fn a_resume_without_history_has_an_empty_one() {
    let env = env();
    assert_eq!(
        env.store.history(&common::another("x", 3).id).unwrap(),
        vec![]
    );
}

#[test]
fn reading_a_snapshot_gives_the_resume_as_it_was() {
    let env = env();
    let mut loaded = env.with_fixture();
    let old = loaded.resume.clone();
    let id = env
        .store
        .snapshot(&old, SnapshotReason::Marked, None)
        .unwrap();
    loaded.resume.header.headline = headline("Changed");
    env.store.save(&mut loaded.resume, loaded.revision).unwrap();
    assert_eq!(env.store.read_snapshot(&old.id, &id).unwrap(), old);
    assert!(matches!(
        env.store
            .read_snapshot(&old.id, &SnapshotId::new("missing")),
        Err(StoreError::SnapshotNotFound(_))
    ));
    assert!(matches!(
        env.store
            .read_snapshot(&old.id, &SnapshotId::new("../../x")),
        Err(StoreError::InvalidName(_))
    ));
}

#[test]
fn restoring_snapshots_the_current_state_first_and_then_writes_the_old_one() {
    let env = env();
    let mut loaded = env.with_fixture();
    let old = loaded.resume.clone();
    let marked = env
        .store
        .snapshot(&old, SnapshotReason::Marked, None)
        .unwrap();
    env.clock.advance_seconds(30);
    loaded.resume.header.headline = headline("Changed");
    let revision = env.store.save(&mut loaded.resume, loaded.revision).unwrap();
    let changed = loaded.resume.clone();
    env.clock.advance_seconds(30);

    let restored = env.store.restore(&old.id, &marked).unwrap();
    assert_eq!(restored.resume.header, old.header);
    assert_ne!(restored.revision, revision);
    assert_eq!(env.store.load(&old.id).unwrap().resume, restored.resume);
    assert_eq!(
        restored.resume.modified,
        "2026-11-21T12:01:00Z".parse().unwrap()
    );

    let history = env.store.history(&old.id).unwrap();
    assert_eq!(history[0].reason, SnapshotReason::BeforeRestore);
    assert_eq!(
        env.store.read_snapshot(&old.id, &history[0].id).unwrap(),
        changed
    );
    assert_eq!(history[1].id, marked);
}

#[test]
fn restoring_over_a_damaged_file_keeps_its_bytes_beside_the_history() {
    let env = env();
    let loaded = env.with_fixture();
    let id = &loaded.resume.id;
    let marked = env
        .store
        .snapshot(&loaded.resume, SnapshotReason::Marked, None)
        .unwrap();
    env.store.list().unwrap();
    fs::write(path_of(&env, "data-engineer.json"), "{").unwrap();
    assert!(matches!(
        env.store.list().unwrap()[0],
        LibraryEntry::Damaged { .. }
    ));

    let restored = env.store.restore(id, &marked).unwrap();
    assert_eq!(restored.file, "data-engineer.json");
    assert_eq!(
        env.store.load(id).unwrap().resume.header,
        loaded.resume.header
    );
    assert_eq!(env.store.history(id).unwrap().len(), 1);
    let kept: Vec<_> = fs::read_dir(env.root().join("history").join(id.as_str()))
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with("-damaged.json"))
        .collect();
    assert_eq!(kept.len(), 1);
    assert_eq!(fs::read(kept[0].path()).unwrap(), b"{");
}

#[test]
fn kept_bytes_of_a_damaged_file_expire_with_the_history() {
    let env = env();
    let loaded = env.with_fixture();
    let id = &loaded.resume.id;
    let marked = env
        .store
        .snapshot(&loaded.resume, SnapshotReason::Marked, None)
        .unwrap();
    env.store.list().unwrap();
    fs::write(path_of(&env, "data-engineer.json"), "{").unwrap();
    env.store.restore(id, &marked).unwrap();
    let kept = |env: &common::Env| {
        fs::read_dir(env.root().join("history").join(id.as_str())).map_or(0, |dir| {
            dir.flatten()
                .filter(|e| e.file_name().to_string_lossy().ends_with("-damaged.json"))
                .count()
        })
    };
    env.clock.advance_seconds(89 * 86_400);
    env.store
        .prune_history(rg_store::HISTORY_RETENTION_DAYS)
        .unwrap();
    assert_eq!(kept(&env), 1);
    env.clock.advance_seconds(2 * 86_400);
    env.store
        .prune_history(rg_store::HISTORY_RETENTION_DAYS)
        .unwrap();
    assert_eq!(kept(&env), 0);
}

#[test]
fn restoring_a_resume_whose_file_is_gone_writes_it_again() {
    let env = env();
    let loaded = env.with_fixture();
    let marked = env
        .store
        .snapshot(&loaded.resume, SnapshotReason::Marked, None)
        .unwrap();
    fs::remove_file(path_of(&env, "data-engineer.json")).unwrap();
    let restored = env.store.restore(&loaded.resume.id, &marked).unwrap();
    assert_eq!(restored.file, "data-engineer.json");
    assert_eq!(env.store.history(&loaded.resume.id).unwrap().len(), 1);
}

#[test]
fn pruning_removes_snapshots_older_than_ninety_days_and_keeps_the_rest() {
    let env = env();
    let loaded = env.with_fixture();
    let id = &loaded.resume.id;
    let old = env
        .store
        .snapshot(&loaded.resume, SnapshotReason::Marked, None)
        .unwrap();
    env.clock.advance_seconds(86_400);
    let exactly_ninety = env
        .store
        .snapshot(&loaded.resume, SnapshotReason::Marked, None)
        .unwrap();
    env.clock.advance_seconds(50 * 86_400);
    let recent = env
        .store
        .snapshot(&loaded.resume, SnapshotReason::AgentChanges, None)
        .unwrap();

    env.clock.advance_seconds(40 * 86_400);
    // now: old is 91 days old, exactly_ninety is 90, recent is 40
    let removed = env.store.prune_history(HISTORY_RETENTION_DAYS).unwrap();
    assert_eq!(removed, 1);
    let left: Vec<_> = env
        .store
        .history(id)
        .unwrap()
        .into_iter()
        .map(|h| h.id)
        .collect();
    assert_eq!(left, [recent.clone(), exactly_ninety]);
    assert!(env.files().iter().all(|f| !f.contains(old.as_str())));

    env.clock.advance_seconds(86_400);
    assert_eq!(env.store.prune_history(HISTORY_RETENTION_DAYS).unwrap(), 1);
    assert_eq!(env.store.history(id).unwrap().len(), 1);
    env.clock.advance_seconds(60 * 86_400);
    assert_eq!(env.store.prune_history(HISTORY_RETENTION_DAYS).unwrap(), 1);
    assert!(!env.root().join("history").join(id.as_str()).exists());
}

#[test]
fn clearing_the_history_removes_every_snapshot_of_every_resume() {
    let env = env();
    let first = env.with_fixture().resume;
    let second = common::another("Other", 8);
    env.store.create(&second).unwrap();
    env.store
        .snapshot(&first, SnapshotReason::Marked, None)
        .unwrap();
    env.store
        .snapshot(&first, SnapshotReason::BeforeExport, None)
        .unwrap();
    env.store
        .snapshot(&second, SnapshotReason::Marked, None)
        .unwrap();

    assert_eq!(env.store.clear_history().unwrap(), 3);
    assert_eq!(env.store.history(&first.id).unwrap(), vec![]);
    assert_eq!(env.store.history(&second.id).unwrap(), vec![]);
    assert_eq!(env.store.stats().unwrap().snapshots, 0);
    assert!(env.root().join("history").is_dir());
}

#[test]
fn an_autosaved_state_is_listed_with_its_reason_and_a_versioned_sidecar() {
    let env = env();
    let loaded = env.with_fixture();
    let id = env
        .store
        .snapshot(&loaded.resume, SnapshotReason::Autosaved, None)
        .unwrap();
    assert_eq!(id.as_str(), "20261121T120000Z-autosaved");
    let sidecar = fs::read_to_string(path_of(
        &env,
        &format!("history/{}/{id}.meta.json", loaded.resume.id),
    ))
    .unwrap();
    assert!(
        sidecar.contains("\"version\": 1") && sidecar.contains("\"reason\": \"autosaved\""),
        "{sidecar}"
    );
    let history = env.store.history(&loaded.resume.id).unwrap();
    assert_eq!(history[0].reason, SnapshotReason::Autosaved);
}

#[test]
fn a_sidecar_written_before_sidecars_had_a_version_is_still_read() {
    let env = env();
    let loaded = env.with_fixture();
    let id = env
        .store
        .snapshot(&loaded.resume, SnapshotReason::Marked, None)
        .unwrap();
    let sidecar = format!("history/{}/{id}.meta.json", loaded.resume.id);
    fs::write(
        path_of(&env, &sidecar),
        r#"{ "reason": "agent_changes", "detail": "2 of 3 changes", "created": "2026-11-20T08:00:00Z" }"#,
    )
    .unwrap();
    let history = env.store.history(&loaded.resume.id).unwrap();
    assert_eq!(history[0].reason, SnapshotReason::AgentChanges);
    assert_eq!(history[0].detail.as_deref(), Some("2 of 3 changes"));
    assert_eq!(history[0].created, "2026-11-20T08:00:00Z".parse().unwrap());
}

#[test]
fn a_sidecar_of_a_later_format_gives_way_to_the_file_name() {
    let env = env();
    let loaded = env.with_fixture();
    let id = env
        .store
        .snapshot(&loaded.resume, SnapshotReason::Autosaved, Some("x".into()))
        .unwrap();
    let sidecar = format!("history/{}/{id}.meta.json", loaded.resume.id);
    fs::write(
        path_of(&env, &sidecar),
        r#"{ "version": 2, "reason": "marked", "detail": "y", "created": "2030-01-01T00:00:00Z" }"#,
    )
    .unwrap();
    let history = env.store.history(&loaded.resume.id).unwrap();
    assert_eq!(history[0].reason, SnapshotReason::Autosaved);
    assert_eq!(history[0].detail, None);
}

fn photo(file: &str) -> rg_model::Photo {
    rg_model::Photo {
        file: file.to_owned(),
        media_type: rg_model::PhotoType::Jpeg,
    }
}

#[test]
fn pruning_deletes_photo_files_that_neither_the_resume_nor_a_snapshot_names() {
    let env = env();
    let mut loaded = env.with_fixture();
    let id = loaded.resume.id.clone();
    for name in [
        "photo-0000000a.jpg",
        "photo-0000000b.jpg",
        "photo-0000000c.jpg",
        "original.pdf",
    ] {
        env.store.put_asset(&id, name, b"jpeg").unwrap();
    }
    // A snapshot names photo a, the file names photo c; nothing names photo b any more.
    loaded.resume.header.photo = Some(photo("photo-0000000a.jpg"));
    env.store
        .snapshot(&loaded.resume, SnapshotReason::Marked, None)
        .unwrap();
    loaded.resume.header.photo = Some(photo("photo-0000000c.jpg"));
    env.store.save(&mut loaded.resume, loaded.revision).unwrap();

    env.store.prune_history(HISTORY_RETENTION_DAYS).unwrap();
    let kept = |name: &str| env.store.asset_path(&id, name).is_ok();
    assert!(kept("photo-0000000a.jpg"), "a snapshot names it");
    assert!(!kept("photo-0000000b.jpg"));
    assert!(kept("photo-0000000c.jpg"), "the resume shows it");
    assert!(kept("original.pdf"), "a kept original is not a photo");

    // When the snapshot that named photo a is pruned, photo a goes too.
    env.clock.advance_seconds(91 * 86_400);
    env.store.prune_history(HISTORY_RETENTION_DAYS).unwrap();
    assert!(!kept("photo-0000000a.jpg"));
    assert!(kept("photo-0000000c.jpg"));
}

#[test]
fn photos_of_a_resume_that_cannot_be_read_are_kept() {
    let env = env();
    let loaded = env.with_fixture();
    let id = loaded.resume.id.clone();
    env.store
        .put_asset(&id, "photo-0000000b.jpg", b"jpeg")
        .unwrap();
    fs::write(path_of(&env, "data-engineer.json"), "{ damaged").unwrap();
    assert_eq!(env.store.remove_unreferenced_photos().unwrap(), 0);
    assert!(env.store.asset_path(&id, "photo-0000000b.jpg").is_ok());
}

#[test]
fn a_stored_file_with_an_embedded_picture_loads_without_the_bytes() {
    let env = env();
    let loaded = env.with_fixture();
    let path = path_of(&env, "data-engineer.json");
    let mut value: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    value["header"]["photo"] =
        serde_json::json!({"file": "photo-0000000b.jpg", "media_type": "jpeg", "data": "AAAA"});
    fs::write(&path, serde_json::to_vec_pretty(&value).unwrap()).unwrap();
    let again = env.store.load(&loaded.resume.id).unwrap();
    assert_eq!(again.resume.header.photo, Some(photo("photo-0000000b.jpg")));
}
