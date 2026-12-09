//! Errors of the session layer, as values.

use std::path::PathBuf;

use rg_model::{LangTag, NodeId, OpError, ParseError, SectionKind};
use rg_store::StoreError;

/// Why an operation of the workspace or a session failed. User input never panics: a bad value
/// comes back as one of these and the document is unchanged.
#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    /// The store refused: missing, damaged or unreadable file, conflict, disk error. Opening a
    /// resume whose file is gone is `Store(StoreError::NotFound)`, a damaged one is
    /// `Store(StoreError::Damaged)`.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// An op was rejected by the model.
    #[error(transparent)]
    Op(#[from] OpError),
    /// A language tag was malformed.
    #[error(transparent)]
    Tag(#[from] ParseError),
    /// The resume has no version with this id.
    #[error("no version {0}")]
    UnknownVersion(NodeId),
    /// The resume has no node with this id.
    #[error("no node {0}")]
    UnknownNode(NodeId),
    /// The resume does not use this language.
    #[error("the resume has no language {0}")]
    UnknownLanguage(LangTag),
    /// A resume keeps at least one version.
    #[error("the last version cannot be removed")]
    LastVersion,
    /// The action needs a job post and the version has none.
    #[error("this version has no job post")]
    NoJobText,
    /// The intent does not fit the node it names (a bullet inserted into a skills section, a
    /// date set on a contact).
    #[error("{0}")]
    NotApplicable(String),
    /// A second section of a kind that appears once; only the free text and list repeat.
    #[error("the resume already has a {0:?} section; only text and list sections repeat")]
    SectionExists(SectionKind),
    /// The resume handed in (an import draft) is not a valid document.
    #[error("the resume is not valid: {0}")]
    InvalidResume(String),
    /// The resume has errors that block the PDF.
    #[error("not ready to export: {}", .0.join("; "))]
    NotReady(Vec<String>),
    /// The file changed on disk again while the conflict was being resolved.
    #[error("the file changed elsewhere once more; look at the new copy")]
    ChangedAgain,
    /// Restoring a state produced a document that is not the state; the restore is undone.
    #[error("the saved state could not be restored exactly")]
    RestoreMismatch,
    /// Laying out or writing a PDF failed.
    #[error(transparent)]
    Export(#[from] rg_export::ExportError),
    /// A saved theme of a version cannot be read.
    #[error("the custom theme is not valid: {0}")]
    Theme(String),
    /// Writing an exported file failed.
    #[error("{path}: {source}", path = path.display())]
    Io {
        /// The file or folder.
        path: PathBuf,
        /// The operating system's error.
        source: std::io::Error,
    },
    /// The ZIP could not be written.
    #[error("cannot write the ZIP: {0}")]
    Zip(String),
    /// The document could not be turned into JSON.
    #[error("cannot serialize the resume: {0}")]
    Json(#[from] serde_json::Error),
    /// A source could not be read into a draft: a scan without a text layer, an unreadable or
    /// unsupported file, a text without words.
    #[error(transparent)]
    Import(#[from] rg_import::ImportError),
    /// A doubt of a pending import could not be settled.
    #[error(transparent)]
    Resolve(#[from] rg_import::ResolveError),
    /// There is no pending import with this id.
    #[error("no pending import {0}")]
    UnknownImport(NodeId),
    /// A change of an agent's proposal does not apply; nothing of the proposal is kept.
    #[error("changes[{index}] ({kind}): {reason}")]
    InvalidChange {
        /// Position in the proposal, from 0.
        index: usize,
        /// The kind of change, as the tool names it.
        kind: &'static str,
        /// What is wrong.
        reason: String,
    },
    /// Agents may only read: the mode in Settings is "read-only".
    #[error("agents can only read resumes: the mode in Settings is read-only")]
    AgentsReadOnly,
    /// Another agent's proposal for the resume waits for review; the agent's name as the app
    /// shows it.
    #[error(
        "a proposal from {0} is waiting for the person to review it; one proposal waits per \
         resume, so ask the person to accept or reject it in the app, then propose again"
    )]
    ProposalWaiting(String),
    /// A theme file could not be written, read or understood; the text is for the person.
    #[error("{0}")]
    ThemeFile(String),
    /// The resume has no pending proposal.
    #[error("there is no proposal waiting for review")]
    NoProposal,
    /// The document changed so that a change of a proposal no longer applies.
    #[error("{0}")]
    StaleChange(String),
    /// A file of a kind the importer does not read, named by its file name.
    #[error("{0}: this kind of file cannot be imported")]
    UnsupportedImport(String),
    /// The files of a pending import cannot be read; it can still be discarded.
    #[error("the pending import {id} is damaged: {reason}")]
    DamagedImport {
        /// The draft.
        id: NodeId,
        /// What is wrong, for display and logs.
        reason: String,
    },
    /// Dates typed for an entry cannot be read.
    #[error(transparent)]
    Dates(#[from] crate::dates::DateProblem),
}

/// Result of the session layer.
pub type Result<T, E = SessionError> = std::result::Result<T, E>;
