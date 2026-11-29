//! Why an import failed.

use rg_store::MigrateError;

/// A source that could not be turned into a resume.
#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    /// The PDF has pages but no text on them: it is a scan, and reading pictures (OCR) is not
    /// supported. The interface offers pasting the text instead.
    #[error("the PDF has no text layer: it looks like a scan")]
    NoTextLayer,
    /// The file is not a PDF this reader can open.
    #[error("the PDF cannot be read: {0}")]
    InvalidPdf(String),
    /// The PDF is protected with a password.
    #[error("the PDF is encrypted")]
    EncryptedPdf,
    /// The file is not a Word document this reader can open.
    #[error("the document cannot be read: {0}")]
    InvalidDocx(String),
    /// The ZIP is not a readable `LinkedIn` export or lacks the files that hold the profile.
    #[error("the LinkedIn archive cannot be read: {0}")]
    InvalidLinkedIn(String),
    /// The JSON is not a resume backup of a supported version.
    #[error("the backup cannot be read: {0}")]
    InvalidBackup(#[from] MigrateError),
    /// The JSON backup is not JSON.
    #[error("the backup is not valid JSON: {0}")]
    InvalidJson(#[from] serde_json::Error),
    /// The text holds nothing to build a resume from (no words).
    #[error("there is no text to read")]
    EmptyText,
}
