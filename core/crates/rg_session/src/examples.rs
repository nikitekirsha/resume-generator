//! The example resumes a new library starts with, so that a person who has just installed the
//! application sees what it does on filled-in resumes before writing their own.
//!
//! The documents are stored resumes (`example_resumes/*.json`) embedded in the binary and read
//! through the store's migrations like any file, so they stay readable when the schema moves on.
//! Their names start with "Example:" so the library tells them from the person's own.

use rg_model::Resume;

use crate::error::{Result, SessionError};

/// The documents, in the order the library adds them: an English resume with two versions for
/// different jobs, a German one translated to English, and a Spanish one.
const DOCUMENTS: [&str; 3] = [
    include_str!("../example_resumes/product-designer.json"),
    include_str!("../example_resumes/backend-engineer.json"),
    include_str!("../example_resumes/data-analyst.json"),
];

/// The example resumes as stored, ids and dates included; the caller gives each a new id.
pub(crate) fn example_resumes() -> Result<Vec<Resume>> {
    DOCUMENTS
        .iter()
        .map(|document| {
            let value = serde_json::from_str(document)
                .map_err(|error| SessionError::InvalidResume(error.to_string()))?;
            rg_store::migrate(value).map_err(|error| SessionError::InvalidResume(error.to_string()))
        })
        .collect()
}
