//! Storage: backups and their schedule, restoring, clearing the history, moving the data folder.

use std::path::{Path, PathBuf};

use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use rg_store::{BackupRestore, MoveOutcome, prune_backups};

use crate::error::Result;
use crate::settings::{BackupFrequency, Settings};
use crate::workspace::Workspace;

/// What [`Workspace::back_up_now`] made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupReport {
    /// The ZIP written.
    pub path: PathBuf,
    /// When the backup was made; the caller records it as `last_backup` in the settings.
    pub taken: Timestamp,
    /// Older backups deleted to keep the number the settings allow.
    pub removed: usize,
}

/// Whether an automatic backup is due: backing up automatically is on, and there is none yet or
/// the last one is a day (every day) or a week (every week) old.
pub fn backup_due(settings: &Settings, now: Timestamp) -> bool {
    let storage = &settings.storage;
    if !storage.back_up_automatically {
        return false;
    }
    let period = match storage.frequency {
        BackupFrequency::Daily => SignedDuration::from_hours(24),
        BackupFrequency::Weekly => SignedDuration::from_hours(24 * 7),
    };
    storage
        .last_backup
        .is_none_or(|last| now.duration_since(last) >= period)
}

impl Workspace {
    /// Writes `Resume Generator backup <date time>.zip`, the time as it reads in `zone`, into
    /// `folder`: every resume, asset, history snapshot and pending import, not the trash or the
    /// exports. Then only the newest backups the
    /// settings keep stay in the folder; only files named like backups are ever deleted.
    pub fn back_up_now(&self, folder: &Path, zone: &TimeZone) -> Result<BackupReport> {
        let path = self.store.backup_to(folder, zone)?;
        let keep = self.settings().storage.keep_last as usize;
        let removed = prune_backups(folder, keep)?;
        Ok(BackupReport {
            path,
            taken: self.clock.now(),
            removed,
        })
    }

    /// Restores a backup: resumes the library lacks are added, resumes it has are replaced only
    /// after their current state went to the history. The report names both groups.
    pub fn restore_from_backup(&self, zip: &Path) -> Result<BackupRestore> {
        Ok(self.store.restore_from_backup(zip)?)
    }

    /// Deletes every history snapshot of every resume ("Clear history"; the interface asks
    /// first). Returns how many.
    pub fn clear_history(&self) -> Result<usize> {
        Ok(self.store.clear_history()?)
    }

    /// Moves the data folder to `to`. An empty target gets a verified copy and the old files are
    /// removed; a target that already holds a library is left alone and reported, so the caller
    /// can open it. Open the workspace again at the new folder after a move: this one still
    /// points at the old place.
    pub fn move_data_folder(&self, to: &Path) -> Result<MoveOutcome> {
        Ok(rg_store::move_data_folder(self.root(), to)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    fn automatic(frequency: BackupFrequency, last: Option<&str>) -> Settings {
        let mut settings = Settings::default();
        settings.storage.back_up_automatically = true;
        settings.storage.frequency = frequency;
        settings.storage.last_backup = last.map(at);
        settings
    }

    #[test]
    fn nothing_is_due_while_automatic_backups_are_off() {
        let mut settings = automatic(BackupFrequency::Daily, None);
        settings.storage.back_up_automatically = false;
        assert!(!backup_due(&settings, at("2026-11-21T12:00:00Z")));
    }

    #[test]
    fn the_first_automatic_backup_is_due_at_once() {
        let settings = automatic(BackupFrequency::Weekly, None);
        assert!(backup_due(&settings, at("2026-11-21T12:00:00Z")));
    }

    #[test]
    fn a_daily_backup_is_due_a_day_after_the_last_one() {
        let settings = automatic(BackupFrequency::Daily, Some("2026-11-20T12:00:00Z"));
        assert!(!backup_due(&settings, at("2026-11-21T11:59:59Z")));
        assert!(backup_due(&settings, at("2026-11-21T12:00:00Z")));
    }

    #[test]
    fn a_moved_library_opens_at_its_new_folder_with_the_same_settings() {
        let dir = tempfile::tempdir().unwrap();
        let clock = rg_store::TestClock::new(at("2026-11-20T12:00:00Z"));
        let workspace = Workspace::open(dir.path().join("old"), clock).unwrap();
        let mut settings = Settings::default();
        settings.storage.keep_last = 100;
        workspace.set_settings(&settings);
        let language = rg_model::LangTag::parse("en").unwrap();
        workspace.create_blank("Moved", &language).unwrap();

        let to = dir.path().join("new");
        assert!(matches!(
            workspace.move_data_folder(&to).unwrap(),
            MoveOutcome::Moved { .. }
        ));
        let moved = workspace.open_another(&to).unwrap();

        assert_eq!(moved.root(), to.as_path());
        assert_eq!(moved.settings().storage.keep_last, 100);
        assert_eq!(moved.library().unwrap().len(), 1);
        assert_eq!(moved.now(), at("2026-11-20T12:00:00Z"));
    }

    #[test]
    fn a_weekly_backup_is_due_a_week_after_the_last_one() {
        let settings = automatic(BackupFrequency::Weekly, Some("2026-11-14T12:00:00Z"));
        assert!(!backup_due(&settings, at("2026-11-20T12:00:00Z")));
        assert!(backup_due(&settings, at("2026-11-21T12:00:00Z")));
    }
}
