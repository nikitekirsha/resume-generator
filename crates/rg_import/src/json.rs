//! A JSON backup: any supported schema version, brought to the current one by `rg_store`.

use rg_model::{Resume, validate};
use rg_store::{MigrateError, migrate};

use crate::error::ImportError;

/// Reads a backup. The resume keeps its ids; a document that does not pass `rg_model::validate`
/// is refused.
pub(crate) fn read(bytes: &[u8]) -> Result<Resume, ImportError> {
    let value: serde_json::Value = serde_json::from_slice(bytes)?;
    let resume = migrate(value)?;
    let issues = validate(&resume);
    if let Some(first) = issues.first() {
        return Err(MigrateError::Invalid(first.to_string()).into());
    }
    Ok(resume)
}
