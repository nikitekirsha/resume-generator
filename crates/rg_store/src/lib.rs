//! Storage of resumes on disk.
//!
//! A [`Store`] owns one folder (the *root*) laid out as plain, documented files:
//!
//! ```text
//! <root>/
//!   <slug>.json                one file per resume, named after the resume ("data-engineer.json")
//!   assets/<resume id>/        the photo and the kept original ("photo.jpg", "original.pdf")
//!   history/<resume id>/       snapshots: <UTC yyyymmddThhmmssZ>-<reason>.json.gz and a
//!                              <same name>.meta.json sidecar with reason, detail and time
//!   trash/<resume id>/         a deleted resume: its json, its assets, meta.json
//!   index.json                 resume id -> file name; rebuilt by scanning the root
//!   library.json               archived and last opened per resume (written by the session layer)
//!   imports/<draft id>/        imports waiting for review (written by the session layer)
//!   exports/                   PDFs and JSON copies (written by the session layer; not backed up)
//! ```
//!
//! The store is stateless apart from the root and a [`Clock`]: every call reads the disk, so
//! several windows (or tools) can share a folder. Writes are atomic (temporary file, fsync,
//! rename). A save carries the [`Revision`] the caller last saw; if the file changed since, the
//! save is refused with [`StoreError::Conflict`] and nothing is written.
//!
//! [`AppFolders`] names the application's own folders: the default data folder, the settings file
//! and the backups.
//!
//! Autosave timing, file watching and the save status belong to the session layer, not here.

mod app_folders;
mod assets;
mod backup;
mod clock;
mod error;
mod fsutil;
mod history;
mod index;
mod migrate;
mod move_folder;
mod restore_backup;
mod revision;
mod scan;
mod slug;
mod stats;
mod store;
mod timestamp;
mod trash;

pub use app_folders::{
    APPLICATION_NAME, AppFolderError, AppFolders, Build, DEVELOPMENT_FOLDER, Environment,
    ReadVariable, SETTINGS_FILE,
};
pub use backup::{EXPORTS_DIR, prune_backups};
pub use clock::{Clock, SystemClock, TestClock};
pub use error::{FolderProblem, Result, StoreError};
pub use fsutil::write_atomic;
pub use history::{SnapshotId, SnapshotInfo, SnapshotReason};
pub use migrate::{MigrateError, migrate};
pub use move_folder::{MoveOutcome, move_data_folder};
pub use restore_backup::{BackupRestore, RestoredResume};
pub use revision::Revision;
pub use scan::{LibraryEntry, ResumeSummary};
pub use slug::slugify;
pub use stats::StoreStats;
pub use store::{IMPORTS_DIR, LIBRARY_STATE_FILE, Loaded, RelinkMode, Store};
pub use trash::TrashedResume;

/// Days a history snapshot is kept; pass to [`Store::prune_history`].
pub const HISTORY_RETENTION_DAYS: u32 = 90;
/// Days a deleted resume stays in the trash; pass to [`Store::purge_trash`].
pub const TRASH_RETENTION_DAYS: u32 = 30;
