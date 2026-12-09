//! Storage: backups and their schedule, restoring, clearing the history, moving the data folder,
//! and holding back every other write to the library while a restore or a move runs.

use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use rg_store::{BackupRestore, MoveOutcome, prune_backups};

use crate::error::{Result, SessionError};
use crate::settings::{BackupFrequency, Settings};
use crate::workspace::Workspace;

/// Storage work during which the library refuses every other write: what it would write could
/// be replaced by the restore, or left behind by the move.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageHold {
    /// A backup is being restored.
    Restoring,
    /// The library is moving to another folder, or moved away from this workspace's folder.
    Moving,
}

/// The gate every write to the library passes: open, or held by storage work.
#[derive(Default)]
pub(crate) struct Writes {
    state: Mutex<WriteState>,
    /// Signalled when the last write that was under way ends.
    idle: Condvar,
}

#[derive(Default)]
struct WriteState {
    held: Option<StorageHold>,
    /// Writes under way.
    writing: usize,
}

/// A write under way; the storage work that waits to start goes on once every one ended.
pub(crate) struct Writing<'a>(&'a Writes);

thread_local! {
    /// Writes under way on this thread: a write that is part of another one (an import that
    /// creates a resume) is let through, so storage work never finds it done by half.
    static WRITING_HERE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Storage work holding back every other write until it is dropped.
pub(crate) struct Holding<'a> {
    writes: &'a Writes,
    /// Whether the writes stay held after the work: the library left this workspace's folder.
    for_good: bool,
}

impl Writes {
    fn state(&self) -> MutexGuard<'_, WriteState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Starts a write, or refuses it while storage work holds the library.
    pub(crate) fn enter(&self) -> Result<Writing<'_>> {
        let mut state = self.state();
        if let Some(hold) = state.held
            && WRITING_HERE.get() == 0
        {
            return Err(SessionError::LibraryBusy(hold));
        }
        state.writing += 1;
        WRITING_HERE.set(WRITING_HERE.get() + 1);
        Ok(Writing(self))
    }

    /// Holds back every write from now on and waits for the writes under way to end. Refused
    /// while other storage work holds the library.
    pub(crate) fn hold(&self, hold: StorageHold) -> Result<Holding<'_>> {
        let mut state = self.state();
        if let Some(held) = state.held {
            return Err(SessionError::LibraryBusy(held));
        }
        state.held = Some(hold);
        while state.writing > 0 {
            state = self
                .idle
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
        Ok(Holding {
            writes: self,
            for_good: false,
        })
    }

    /// The storage work holding the library now, if any.
    pub(crate) fn held(&self) -> Option<StorageHold> {
        self.state().held
    }
}

impl Drop for Writing<'_> {
    fn drop(&mut self) {
        WRITING_HERE.set(WRITING_HERE.get().saturating_sub(1));
        let mut state = self.0.state();
        state.writing -= 1;
        if state.writing == 0 {
            self.0.idle.notify_all();
        }
    }
}

impl Holding<'_> {
    /// Keeps the writes held after the work: the library is no longer in this folder.
    fn for_good(mut self) {
        self.for_good = true;
    }
}

impl Drop for Holding<'_> {
    fn drop(&mut self) {
        if !self.for_good {
            self.writes.state().held = None;
        }
    }
}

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
    /// after their current state went to the history. The report names both groups. Every
    /// other write to the library is refused with [`SessionError::LibraryBusy`] meanwhile.
    pub fn restore_from_backup(&self, zip: &Path) -> Result<BackupRestore> {
        let _held = self.writes.hold(StorageHold::Restoring)?;
        Ok(self.store.restore_from_backup(zip)?)
    }

    /// Deletes every history snapshot of every resume ("Clear history"; the interface asks
    /// first). Returns how many.
    pub fn clear_history(&self) -> Result<usize> {
        let _writing = self.writes.enter()?;
        Ok(self.store.clear_history()?)
    }

    /// Moves the data folder to `to`. An empty target gets a verified copy and the old files are
    /// removed; a target that already holds a library is left alone and reported, so the caller
    /// can open it. Every other write to the library is refused with
    /// [`SessionError::LibraryBusy`] meanwhile, and for good once the library moved: open it at
    /// the new folder with [`Workspace::open_moved`].
    pub fn move_data_folder(&self, to: &Path) -> Result<MoveOutcome> {
        let held = self.writes.hold(StorageHold::Moving)?;
        let outcome = rg_store::move_data_folder(self.root(), to)?;
        if matches!(outcome, MoveOutcome::Moved { .. }) {
            held.for_good();
        }
        Ok(outcome)
    }

    /// The storage work that holds back writes to the library now, if any.
    pub fn storage_hold(&self) -> Option<StorageHold> {
        self.writes.held()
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
        let moved = workspace.open_moved(&to).unwrap();

        assert_eq!(moved.root(), to.as_path());
        assert_eq!(moved.settings().storage.keep_last, 100);
        assert_eq!(moved.library().unwrap().len(), 1);
        assert_eq!(moved.now(), at("2026-11-20T12:00:00Z"));
        assert!(matches!(
            workspace.create_blank("Left behind", &language),
            Err(SessionError::LibraryBusy(StorageHold::Moving))
        ));
        moved.create_blank("Here", &language).unwrap();
    }

    #[test]
    fn while_a_backup_is_restored_the_library_takes_no_other_change() {
        let dir = tempfile::tempdir().unwrap();
        let clock = rg_store::TestClock::new(at("2026-11-20T12:00:00Z"));
        let workspace = Workspace::open(dir.path().join("library"), clock).unwrap();
        let language = rg_model::LangTag::parse("en").unwrap();
        let id = workspace.create_blank("Kept", &language).unwrap();
        let mut session = workspace.open_session(&id).unwrap();

        let held = workspace.writes.hold(StorageHold::Restoring).unwrap();
        assert_eq!(workspace.storage_hold(), Some(StorageHold::Restoring));
        let refused = workspace.create_blank("New", &language).unwrap_err();
        assert_eq!(
            refused.message(),
            "The library is being restored from a backup. Try again when it is done."
        );
        assert!(workspace.rename(&id, "Renamed").is_err());
        assert!(workspace.set_archived(&id, true).is_err());
        assert!(workspace.move_to_trash(&id).is_err());
        assert!(
            workspace
                .move_data_folder(&dir.path().join("elsewhere"))
                .is_err()
        );
        session
            .apply(crate::Intent::RenameResume {
                name: "Edited".to_owned(),
            })
            .unwrap();
        assert_eq!(
            session.save_now(workspace.now()),
            crate::Flush::CouldNotSave
        );
        assert!(matches!(
            session.save_status(),
            crate::SaveStatus::CouldNotSave { reason } if reason == refused.message()
        ));
        assert_eq!(workspace.library().unwrap().len(), 1, "reading goes on");

        drop(held);
        assert_eq!(workspace.storage_hold(), None);
        assert_eq!(session.save_now(workspace.now()), crate::Flush::Saved);
        workspace.create_blank("New", &language).unwrap();
    }

    #[test]
    fn a_weekly_backup_is_due_a_week_after_the_last_one() {
        let settings = automatic(BackupFrequency::Weekly, Some("2026-11-14T12:00:00Z"));
        assert!(!backup_due(&settings, at("2026-11-20T12:00:00Z")));
        assert!(backup_due(&settings, at("2026-11-21T12:00:00Z")));
    }
}
