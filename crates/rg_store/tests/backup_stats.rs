//! Backups and the numbers of the Storage line.

mod common;

use std::collections::BTreeSet;
use std::fs;
use std::io::Read;

use common::{another, env};
use jiff::tz::TimeZone;
use pretty_assertions::assert_eq;
use rg_store::{SnapshotReason, StoreStats, prune_backups};

fn names_in(zip_path: &std::path::Path) -> BTreeSet<String> {
    let archive = zip::ZipArchive::new(fs::File::open(zip_path).unwrap()).unwrap();
    archive
        .file_names()
        .map(|name| name.unwrap().into_owned())
        .collect()
}

#[test]
fn a_backup_zip_contains_every_resume_asset_and_snapshot_but_not_the_trash() {
    let env = env();
    let first = env.with_fixture().resume;
    let second = another("Backend", 2);
    env.store.create(&second).unwrap();
    let gone = another("Gone", 3);
    env.store.create(&gone).unwrap();
    env.store
        .put_asset(&first.id, "photo.jpg", b"jpeg")
        .unwrap();
    env.store
        .put_asset(&second.id, "original.pdf", b"%PDF")
        .unwrap();
    let snapshot = env
        .store
        .snapshot(&first, SnapshotReason::Marked, Some("x".into()))
        .unwrap();
    env.store.trash(&gone.id).unwrap();

    let target = env.dir.path().join("Backups");
    let path = env.store.backup_to(&target, &TimeZone::UTC).unwrap();
    assert_eq!(
        path.file_name().unwrap().to_string_lossy(),
        "Resume Generator backup 2026-11-21 1200.zip"
    );

    let expected: BTreeSet<String> = [
        "backend.json".to_owned(),
        "data-engineer.json".to_owned(),
        "index.json".to_owned(),
        format!("assets/{}/photo.jpg", first.id),
        format!("assets/{}/original.pdf", second.id),
        format!("history/{}/{snapshot}.json.gz", first.id),
        format!("history/{}/{snapshot}.meta.json", first.id),
    ]
    .into();
    assert_eq!(names_in(&path), expected);

    let mut archive = zip::ZipArchive::new(fs::File::open(&path).unwrap()).unwrap();
    let mut json = String::new();
    archive
        .by_name("data-engineer.json")
        .unwrap()
        .read_to_string(&mut json)
        .unwrap();
    assert_eq!(json, common::FIXTURE_JSON);
    assert!(
        fs::read_dir(&target).unwrap().all(|e| !e
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with('.'))
    );
}

#[test]
fn exports_are_not_packed_into_the_backup() {
    let env = env();
    env.with_fixture();
    let exports = env.root().join(rg_store::EXPORTS_DIR);
    fs::create_dir_all(&exports).unwrap();
    fs::write(exports.join("Alex Morgan.pdf"), "%PDF").unwrap();
    let path = env
        .store
        .backup_to(&env.dir.path().join("Backups"), &TimeZone::UTC)
        .unwrap();
    assert!(names_in(&path).iter().all(|n| !n.starts_with("exports/")));
}

#[test]
fn a_backup_folder_inside_the_data_folder_is_not_packed_into_the_backup() {
    let env = env();
    env.with_fixture();
    let target = env.root().join("backups");
    env.store.backup_to(&target, &TimeZone::UTC).unwrap();
    env.clock.advance_seconds(120);
    let second = env.store.backup_to(&target, &TimeZone::UTC).unwrap();
    assert!(names_in(&second).iter().all(|n| !n.starts_with("backups/")));
}

#[test]
fn pruning_backups_keeps_the_newest_ones_and_leaves_other_files_alone() {
    let env = env();
    env.with_fixture();
    let target = env.dir.path().join("Backups");
    let mut made = Vec::new();
    for _ in 0..4 {
        made.push(env.store.backup_to(&target, &TimeZone::UTC).unwrap());
        env.clock.advance_seconds(3600);
    }
    fs::write(target.join("notes.txt"), "mine").unwrap();
    fs::write(target.join("backup.zip"), "other").unwrap();

    assert_eq!(prune_backups(&target, 2).unwrap(), 2);
    assert_eq!(prune_backups(&target, 2).unwrap(), 0);
    let left: Vec<_> = made.iter().map(|p| p.exists()).collect();
    assert_eq!(left, [false, false, true, true]);
    assert!(target.join("notes.txt").exists() && target.join("backup.zip").exists());
    assert_eq!(prune_backups(&env.dir.path().join("none"), 1).unwrap(), 0);
}

#[test]
fn pruning_keeps_the_backups_written_last_when_the_clock_went_back() {
    let env = env();
    env.with_fixture();
    let target = env.dir.path().join("Backups");
    let written = std::time::SystemTime::now();
    let mut made = Vec::new();
    // Every backup is written an hour after the one before, while the clock in its name goes
    // back an hour: a trip west.
    for hour in 0..3 {
        let backup = env.store.backup_to(&target, &TimeZone::UTC).unwrap();
        let file = fs::File::options().write(true).open(&backup).unwrap();
        file.set_modified(written + std::time::Duration::from_secs(3600 * hour))
            .unwrap();
        made.push(backup);
        env.clock.advance_seconds(-3600);
    }

    assert_eq!(prune_backups(&target, 2).unwrap(), 1);
    let left: Vec<_> = made.iter().map(|p| p.exists()).collect();
    assert_eq!(left, [false, true, true]);
}

#[test]
fn stats_count_resumes_versions_bytes_and_snapshots() {
    let env = env();
    let first = env.with_fixture().resume;
    env.store.create(&another("Backend", 2)).unwrap();
    env.store
        .put_asset(&first.id, "photo.jpg", &[0; 1000])
        .unwrap();
    env.store
        .snapshot(&first, SnapshotReason::Marked, None)
        .unwrap();
    env.store
        .snapshot(&first, SnapshotReason::BeforeExport, None)
        .unwrap();
    fs::write(env.root().join("broken.json"), "x").unwrap();

    let stats = env.store.stats().unwrap();
    let on_disk: u64 = env
        .files()
        .iter()
        .map(|f| fs::metadata(env.root().join(f)).unwrap().len())
        .sum();
    assert_eq!(
        stats,
        StoreStats {
            resumes: 2,
            versions: 6,
            bytes: on_disk,
            snapshots: 2
        }
    );
    assert!(stats.bytes > 2 * common::FIXTURE_JSON.len() as u64 + 1000);
}
