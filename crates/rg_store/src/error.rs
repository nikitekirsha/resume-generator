//! Error type of the store.

use std::io;
use std::path::{Path, PathBuf};

use rg_model::NodeId;

use crate::history::SnapshotId;
use crate::revision::Revision;
use rg_model::Resume;

/// Result of a store operation.
pub type Result<T, E = StoreError> = std::result::Result<T, E>;

/// Why a store operation failed.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// The disk refused: full, not writable, vanished.
    #[error("{path}: {source}", path = path.display())]
    Io {
        /// File or folder the operation was on.
        path: PathBuf,
        /// The operating system's error.
        source: io::Error,
    },
    /// No resume with this id is known to the store.
    #[error("no resume {0}")]
    UnknownResume(NodeId),
    /// The resume is known but its file is gone: moved or deleted outside the app.
    #[error("{file} is missing")]
    NotFound {
        /// File name inside the root.
        file: String,
    },
    /// The file cannot be used: not JSON, not a resume, or structurally broken.
    #[error("{file} is damaged: {reason}")]
    Damaged {
        /// File name inside the root (or a path for files outside it).
        file: String,
        /// What is wrong, for display and logs.
        reason: String,
    },
    /// The file was written by a newer version of the application.
    #[error("{file} has schema version {found}; this version supports up to {supported}")]
    UnsupportedVersion {
        /// File name inside the root.
        file: String,
        /// Version the file declares.
        found: u32,
        /// Newest version this build reads.
        supported: u32,
    },
    /// The file changed since the caller read it; nothing was written.
    #[error("the file was changed elsewhere")]
    Conflict {
        /// What the file holds now.
        disk: Box<Resume>,
        /// Revision of what the file holds now.
        disk_revision: Revision,
    },
    /// Something is already there: a resume with this id, a file, a trash entry.
    #[error("{0} already exists")]
    AlreadyExists(String),
    /// The file holds a different resume than expected.
    #[error("expected resume {expected} but the file holds {found}")]
    IdMismatch {
        /// The id asked for.
        expected: NodeId,
        /// The id in the file.
        found: NodeId,
    },
    /// A name is not a plain file name (empty, a path, `..`).
    #[error("{0:?} is not a plain file name")]
    InvalidName(String),
    /// The resume has no asset with this name.
    #[error("resume {id} has no file {name:?}")]
    AssetNotFound {
        /// The resume.
        id: NodeId,
        /// The asset name.
        name: String,
    },
    /// The resume has no such snapshot.
    #[error("no snapshot {0}")]
    SnapshotNotFound(SnapshotId),
    /// The resume is not in the trash.
    #[error("resume {0} is not in the trash")]
    NotInTrash(NodeId),
    /// The folder cannot take the data: it is not empty, or it is inside the data folder or
    /// contains it.
    #[error("{path}: {reason}", path = path.display())]
    UnusableFolder {
        /// The folder.
        path: PathBuf,
        /// Why it cannot be used.
        reason: FolderProblem,
    },
    /// A copy does not match its original; nothing was removed.
    #[error("the copy of {file} does not match the original")]
    VerificationFailed {
        /// Path relative to the data folder.
        file: String,
    },
    /// A document could not be turned into JSON.
    #[error("cannot serialize the resume: {0}")]
    Serialize(#[from] serde_json::Error),
}

impl StoreError {
    /// A converter for `map_err` that records which path the I/O error is about.
    pub(crate) fn io(path: &Path) -> impl FnOnce(io::Error) -> Self {
        let path = path.to_owned();
        move |source| Self::Io { path, source }
    }
}

/// Why a folder cannot become the data folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FolderProblem {
    /// It is the data folder already.
    #[error("this is the current data folder")]
    Current,
    /// One of the two folders is inside the other.
    #[error("one folder is inside the other")]
    Nested,
    /// It holds files that are not a library.
    #[error("the folder is not empty")]
    NotEmpty,
}
