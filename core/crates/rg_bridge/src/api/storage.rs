//! Storage: the numbers, backups, restoring, clearing the history, moving the data folder.

use std::path::Path;

use rg_session::MoveOutcome;

use super::error::BridgeError;
use super::library::Library;
use super::views::{count, number};

/// "3 resumes · 7 versions · 41 MB · 126 history snapshots".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StorageStatsView {
    /// Resumes that can be opened.
    pub resumes: u32,
    /// Versions in them.
    pub versions: u32,
    /// Size of everything in the data folder, in bytes.
    pub bytes: i64,
    /// History snapshots.
    pub snapshots: u32,
}

/// A backup that was written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupView {
    /// The ZIP file.
    pub path: String,
    /// When it was made, in milliseconds since 1970; store it as the settings' last backup.
    pub taken_unix_ms: i64,
    /// Older backups deleted to keep the number the settings allow.
    pub removed: u32,
}

/// A resume a restore touched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoredResumeView {
    /// The resume's id.
    pub id: String,
    /// Its title.
    pub name: String,
}

/// What restoring a backup did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreView {
    /// Resumes the library did not have.
    pub added: Vec<RestoredResumeView>,
    /// Resumes replaced by the backup's version; their previous state is in their history.
    pub replaced: Vec<RestoredResumeView>,
    /// Files of the backup that cannot be read.
    pub unreadable: Vec<String>,
}

/// What happened to the data folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MoveOutcomeView {
    /// Copied, verified, and the old files removed: open the library at the new folder.
    pub moved: bool,
    /// Files copied when `moved`.
    pub files: u32,
    /// When the folder already holds a library nothing was copied (`moved` is false) and this
    /// is how many resumes are in it; open it instead if the user wants it.
    pub resumes_in_target: u32,
}

fn restored(list: Vec<rg_session::RestoredResume>) -> Vec<RestoredResumeView> {
    list.into_iter()
        .map(|r| RestoredResumeView {
            id: r.id.to_string(),
            name: r.name,
        })
        .collect()
}

impl Library {
    /// The numbers of the Storage pane.
    pub fn storage_stats(&self) -> Result<StorageStatsView, BridgeError> {
        let stats = self.workspace.stats()?;
        Ok(StorageStatsView {
            resumes: count(stats.resumes),
            versions: count(stats.versions),
            bytes: number(stats.bytes),
            snapshots: count(stats.snapshots),
        })
    }

    /// Writes a backup ZIP into `folder` and keeps only as many backups as the settings allow.
    pub fn back_up_now(&self, folder: String) -> Result<BackupView, BridgeError> {
        let report = self.workspace.back_up_now(Path::new(&folder))?;
        Ok(BackupView {
            path: report.path.display().to_string(),
            taken_unix_ms: report.taken.as_millisecond(),
            removed: count(report.removed),
        })
    }

    /// Restores a backup: resumes the library lacks are added; resumes it has are replaced after
    /// their current state went to the history.
    pub fn restore_from_backup(&self, zip: String) -> Result<RestoreView, BridgeError> {
        let report = self.workspace.restore_from_backup(Path::new(&zip))?;
        Ok(RestoreView {
            added: restored(report.added),
            replaced: restored(report.replaced),
            unreadable: report.unreadable,
        })
    }

    /// Deletes every history snapshot of every resume; returns how many. The interface asks
    /// first.
    pub fn clear_history(&self) -> Result<u32, BridgeError> {
        Ok(count(self.workspace.clear_history()?))
    }

    /// Deletes history older than 90 days and trash older than 30. Run it when the app starts.
    pub fn clean_up(&self) -> Result<(), BridgeError> {
        self.workspace.clean_up()?;
        Ok(())
    }

    /// Moves the data folder to `folder`. After `Moved` open a library at the new folder; this
    /// one still points at the old place.
    pub fn move_data_folder(&self, folder: String) -> Result<MoveOutcomeView, BridgeError> {
        Ok(match self.workspace.move_data_folder(Path::new(&folder))? {
            MoveOutcome::Moved { files } => MoveOutcomeView {
                moved: true,
                files: count(files),
                resumes_in_target: 0,
            },
            MoveOutcome::TargetHoldsLibrary { resumes } => MoveOutcomeView {
                moved: false,
                files: 0,
                resumes_in_target: count(resumes),
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library_in(folder: &Path) -> Library {
        Library::open(folder.display().to_string()).expect("opens")
    }

    fn create(library: &Library, name: &str) -> String {
        library
            .create_blank(name.to_owned(), "en".to_owned())
            .expect("creates")
    }

    #[test]
    fn the_numbers_count_resumes_versions_and_size() {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let library = library_in(folder.path());
        create(&library, "One");
        create(&library, "Two");
        let stats = library.storage_stats().expect("counts");
        assert_eq!((stats.resumes, stats.versions, stats.snapshots), (2, 2, 0));
        assert!(stats.bytes > 0);
    }

    #[test]
    fn a_backup_restores_a_resume_that_was_trashed_and_purged_from_the_library() {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let library = library_in(&folder.path().join("data"));
        let id = create(&library, "Jane");
        let backup = library
            .back_up_now(folder.path().join("backups").display().to_string())
            .expect("backs up");
        assert!(backup.path.contains("Resume Generator backup"));

        let other = library_in(&folder.path().join("other"));
        let restored = other.restore_from_backup(backup.path).expect("restores");
        assert_eq!(restored.added.len(), 1);
        assert_eq!(restored.added[0].id, id);
        assert_eq!(restored.replaced, Vec::new());
        assert_eq!(other.list().expect("lists").len(), 1);
    }

    #[test]
    fn moving_the_data_folder_reports_what_happened() {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let library = library_in(&folder.path().join("data"));
        create(&library, "Jane");
        let target = folder.path().join("moved");
        let outcome = library
            .move_data_folder(target.display().to_string())
            .expect("moves");
        assert!(outcome.moved && outcome.files >= 1);
        let moved = library_in(&target);
        assert_eq!(moved.list().expect("lists").len(), 1);

        let again = moved
            .move_data_folder(folder.path().join("moved-again").display().to_string())
            .expect("moves again");
        assert!(again.moved);
        let busy = library_in(&folder.path().join("busy"));
        create(&busy, "Theirs");
        let outcome = library_in(&folder.path().join("moved-again"))
            .move_data_folder(folder.path().join("busy").display().to_string())
            .expect("reports");
        assert!(!outcome.moved);
        assert_eq!(outcome.resumes_in_target, 1);
    }

    #[test]
    fn clearing_the_history_reports_how_many_snapshots_went() {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let library = library_in(folder.path());
        assert_eq!(library.clear_history().expect("clears"), 0);
    }
}
