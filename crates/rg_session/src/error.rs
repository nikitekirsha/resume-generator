//! Errors of the session layer, as values. Their `Display` is English and plain, for agents and
//! logs; [`SessionError::message`] words a failure for the person, in the interface language.

use std::path::PathBuf;

use rg_i18n::{tr, trf};
use rg_import::ImportError;
use rg_model::{LangTag, NodeId, OpError, ParseError, SectionKind};
use rg_photo::PhotoError;
use rg_store::{FolderProblem, MigrateError, StoreError};

use crate::storage::StorageHold;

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
    #[error(
        "the resume already has a {} section; only text and list sections repeat",
        kind_tag(*.0)
    )]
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
    /// A picture cannot be the photo: not a JPEG, PNG or WebP file, HEIC, too large, damaged.
    #[error(transparent)]
    Photo(#[from] rg_photo::PhotoError),
    /// A restore or a move of the library runs, and the library takes no other change meanwhile.
    #[error("{}", match .0 {
        StorageHold::Restoring => "the library is being restored from a backup; try again when it is done",
        StorageHold::Moving => "the library is being moved to another folder; try again when it is done",
    })]
    LibraryBusy(StorageHold),
}

/// Result of the session layer.
pub type Result<T, E = SessionError> = std::result::Result<T, E>;

/// The kind as files and agents name it: `experience`, `text_block`.
fn kind_tag(kind: SectionKind) -> String {
    serde_json::to_value(kind)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default()
}

impl SessionError {
    /// The failure as the person reads it, in the interface language: what happened and, where
    /// they can do something about it, what. Failures that only a defect causes keep their
    /// English description.
    pub fn message(&self) -> String {
        match self {
            Self::Store(error) => store_message(error),
            Self::Import(error) => import_message(error),
            Self::Io { path, source } => trf(
                "Couldn't write {path}: {reason}",
                &[("path", &path.display()), ("reason", source)],
            ),
            Self::LastVersion => tr("A resume keeps at least one version.").into_owned(),
            Self::NoJobText => tr("Paste a job post for this version first.").into_owned(),
            Self::SectionExists(_) => tr(
                "The resume already has this section. Only text and list sections can be added more than once.",
            )
            .into_owned(),
            Self::NotReady(errors) => trf(
                "Fix what blocks the PDF first: {errors}",
                &[("errors", &errors.join("; "))],
            ),
            Self::RestoreMismatch => {
                tr("The saved state could not be restored exactly, so nothing changed.")
                    .into_owned()
            }
            Self::UnsupportedImport(name) => trf(
                "{name} cannot be imported. Use a PDF, DOCX, text or JSON file.",
                &[("name", name)],
            ),
            Self::DamagedImport { .. } => {
                tr("This import is damaged. You can only discard it.").into_owned()
            }
            Self::Export(rg_export::ExportError::Unprintable(characters)) => trf(
                "The PDF can't hold these characters: {characters}. Remove or replace them.",
                &[("characters", &characters_list(characters))],
            ),
            Self::ChangedAgain => tr(
                "The file changed elsewhere once more. Look at the new copy, then choose again.",
            )
            .into_owned(),
            Self::NoProposal => {
                tr("This proposal is no longer waiting: the agent withdrew or replaced it.")
                    .into_owned()
            }
            Self::Export(error) => {
                trf("The PDF could not be made: {reason}", &[("reason", error)])
            }
            Self::Zip(reason) => trf("Couldn't write the ZIP: {reason}", &[("reason", reason)]),
            Self::Dates(problem) => problem.message(),
            Self::Photo(problem) => photo_message(problem),
            Self::LibraryBusy(StorageHold::Restoring) => {
                tr("The library is being restored from a backup. Try again when it is done.")
                    .into_owned()
            }
            Self::LibraryBusy(StorageHold::Moving) => {
                tr("The library is being moved to another folder. Try again when it is done.")
                    .into_owned()
            }
            // Theme files are worded for the person already; the rest only a defect or an
            // agent's request causes.
            _ => self.to_string(),
        }
    }
}

/// Characters for a message, separated by spaces.
fn characters_list(characters: &[char]) -> String {
    characters
        .iter()
        .map(char::to_string)
        .collect::<Vec<_>>()
        .join(" ")
}

fn store_message(error: &StoreError) -> String {
    match error {
        StoreError::Io { path, source } => trf(
            "Couldn't use {path}: {reason}",
            &[("path", &path.display()), ("reason", source)],
        ),
        StoreError::NotFound { file } => trf(
            "{file} is no longer in the data folder. It was moved or deleted outside the app.",
            &[("file", file)],
        ),
        StoreError::Damaged { file, .. } => {
            trf("{file} is damaged and cannot be opened.", &[("file", file)])
        }
        StoreError::UnsupportedVersion { file, .. } => trf(
            "{file} was written by a newer version of Resume Generator. Update the app to open it.",
            &[("file", file)],
        ),
        StoreError::Conflict { .. } => {
            tr("The file was changed outside the app. Open the resume again to see it.")
                .into_owned()
        }
        StoreError::UnusableFolder { reason, .. } => match reason {
            FolderProblem::Current => tr("This is the data folder already.").into_owned(),
            FolderProblem::Nested => {
                tr("Choose a folder that is not inside the data folder and does not contain it.")
                    .into_owned()
            }
            FolderProblem::NotEmpty => {
                tr("This folder holds other files. Choose an empty folder.").into_owned()
            }
        },
        StoreError::VerificationFailed { file } => trf(
            "The copy of {file} did not match the original, so nothing was moved.",
            &[("file", file)],
        ),
        StoreError::NotInTrash(_) => tr("This resume is no longer in the Trash.").into_owned(),
        StoreError::AlreadyExists(_) => {
            tr("The library already holds this resume, so nothing changed.").into_owned()
        }
        _ => error.to_string(),
    }
}

fn photo_message(problem: &PhotoError) -> String {
    match problem {
        PhotoError::FileTooLarge { .. } => {
            tr("This picture is too large. Choose one under 40 MB.").into_owned()
        }
        PhotoError::TooManyPixels => {
            tr("This picture has too many pixels. Choose a smaller one.").into_owned()
        }
        PhotoError::Heic => {
            tr("HEIC pictures can't be used. Save the picture as JPEG or PNG and choose it again.")
                .into_owned()
        }
        PhotoError::UnsupportedFormat => tr("Choose a JPEG, PNG or WebP picture.").into_owned(),
        PhotoError::Unreadable(_) => {
            tr("This picture can't be read. It may be damaged.").into_owned()
        }
        PhotoError::Encode(_) => problem.to_string(),
    }
}

fn import_message(error: &ImportError) -> String {
    match error {
        ImportError::NoTextLayer => {
            tr("This PDF has no text to read: every page is a picture. Export the original as a PDF with selectable text, or paste the text.").into_owned()
        }
        ImportError::InvalidPdf(_) => tr("This PDF cannot be read.").into_owned(),
        ImportError::EncryptedPdf => {
            tr("This PDF is protected with a password. Remove the password and try again.")
                .into_owned()
        }
        ImportError::InvalidDocx(_) => tr("This DOCX file cannot be read.").into_owned(),
        ImportError::InvalidBackup(MigrateError::UnsupportedVersion { .. }) => tr(
            "This backup was written by a newer version of Resume Generator. Update the app to import it.",
        )
        .into_owned(),
        ImportError::InvalidBackup(_) | ImportError::InvalidJson(_) => {
            tr("This file is not a resume backup.").into_owned()
        }
        ImportError::EmptyText => tr("There is no text to read.").into_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_the_person_can_act_on_says_what_to_do() {
        let folder = SessionError::Store(StoreError::UnusableFolder {
            path: PathBuf::from("/tmp/x"),
            reason: FolderProblem::NotEmpty,
        });
        assert_eq!(
            folder.message(),
            "This folder holds other files. Choose an empty folder."
        );
        assert_eq!(
            SessionError::Import(ImportError::EncryptedPdf).message(),
            "This PDF is protected with a password. Remove the password and try again."
        );
    }

    #[test]
    fn characters_the_pdf_cannot_hold_are_named_in_words() {
        let error = SessionError::Export(rg_export::ExportError::Unprintable(vec![
            '\u{1F600}',
            '\u{1F680}',
        ]));
        assert_eq!(
            error.message(),
            "The PDF can't hold these characters: \u{1F600} \u{1F680}. Remove or replace them."
        );
    }

    #[test]
    fn an_agent_reads_a_date_problem_in_english_and_the_person_reads_what_to_type() {
        let year = SessionError::Dates(crate::DateProblem::Year);
        assert_eq!(
            year.to_string(),
            "the year must have four digits, from 1900 to 2100"
        );
        assert_eq!(
            year.message(),
            "Type the year with four digits, from 1900 to 2100."
        );
    }

    #[test]
    fn failures_the_person_meets_without_a_defect_are_worded_for_them() {
        let worded = [
            SessionError::ChangedAgain,
            SessionError::NoProposal,
            SessionError::Store(StoreError::NotInTrash(NodeId::parse("abcdefghij").unwrap())),
            SessionError::Store(StoreError::AlreadyExists("assets of abcdefghij".into())),
            SessionError::Zip("disk full".into()),
        ];
        for error in worded {
            assert_ne!(error.message(), error.to_string());
        }
    }

    #[test]
    fn agents_read_a_section_kind_as_files_name_it() {
        let exists = SessionError::SectionExists(SectionKind::TextBlock);
        assert_eq!(
            exists.to_string(),
            "the resume already has a text_block section; only text and list sections repeat"
        );
    }
}
