//! Reading older file formats.
//!
//! `schema_version` 1 is current. To change the format: bump `rg_model::SCHEMA_VERSION`, write
//! one function that turns a version N document into version N+1 (on the JSON value, before
//! typed parsing), and append it to [`MIGRATIONS`]. Nothing else changes.

use rg_model::{Resume, SCHEMA_VERSION};
use serde_json::Value;

/// Why a document could not be brought to the current format.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MigrateError {
    /// The document was written by a newer version of the application.
    #[error("schema version {found} is newer than the supported {supported}")]
    UnsupportedVersion {
        /// Version in the document.
        found: u32,
        /// Newest version this build reads.
        supported: u32,
    },
    /// The document is not a resume of any known version.
    #[error("{0}")]
    Invalid(String),
}

/// Turns a document of version N into one of version N+1.
pub(crate) type Migration = fn(Value) -> Result<Value, MigrateError>;

/// `MIGRATIONS[n - 1]` migrates version `n` to `n + 1`. Empty while version 1 is current.
pub(crate) const MIGRATIONS: &[Migration] = &[];

/// Brings a stored document of any supported version to the current [`Resume`]. A picture
/// embedded in `header.photo.data` (a JSON copy) is dropped; an importer takes it out first with
/// [`rg_model::take_photo_data`].
pub fn migrate(value: Value) -> Result<Resume, MigrateError> {
    migrate_with(value, SCHEMA_VERSION, MIGRATIONS)
}

/// [`migrate`] with the current version and the migration table passed in, so the dispatch can be
/// tested before a second version exists.
pub(crate) fn migrate_with(
    mut value: Value,
    current: u32,
    table: &[Migration],
) -> Result<Resume, MigrateError> {
    let found = schema_version(&value)?;
    if found > current {
        return Err(MigrateError::UnsupportedVersion {
            found,
            supported: current,
        });
    }
    for version in found..current {
        let step = usize::try_from(version - 1)
            .ok()
            .and_then(|i| table.get(i))
            .ok_or_else(|| MigrateError::Invalid(format!("no migration from version {version}")))?;
        value = step(value)?;
        value["schema_version"] = Value::from(version + 1);
    }
    // A JSON copy carries its photo inside; a file read as a resume never keeps those bytes.
    // The reference stays and finds the photo when its file is in the asset folder.
    rg_model::take_photo_data(&mut value);
    serde_json::from_value(value).map_err(|e| MigrateError::Invalid(e.to_string()))
}

fn schema_version(value: &Value) -> Result<u32, MigrateError> {
    let version = value
        .get("schema_version")
        .and_then(Value::as_u64)
        .and_then(|v| u32::try_from(v).ok())
        .ok_or_else(|| MigrateError::Invalid("schema_version is missing".to_owned()))?;
    if version == 0 {
        return Err(MigrateError::Invalid("schema_version is 0".to_owned()));
    }
    Ok(version)
}

#[cfg(test)]
mod tests {
    use rg_model::fixtures::alex_morgan;
    use serde_json::json;

    use super::*;

    fn document(version: u32) -> Value {
        let mut value = serde_json::to_value(alex_morgan()).unwrap();
        value["schema_version"] = json!(version);
        value
    }

    #[test]
    fn the_migration_table_leads_from_version_one_to_the_current_version() {
        assert_eq!(MIGRATIONS.len() + 1, SCHEMA_VERSION as usize);
    }

    #[test]
    fn the_current_version_is_read_as_it_is() {
        assert_eq!(migrate(document(SCHEMA_VERSION)).unwrap(), alex_morgan());
    }

    #[test]
    fn a_newer_version_than_supported_is_refused() {
        assert_eq!(
            migrate(document(SCHEMA_VERSION + 1)),
            Err(MigrateError::UnsupportedVersion {
                found: SCHEMA_VERSION + 1,
                supported: SCHEMA_VERSION
            })
        );
    }

    #[test]
    fn a_missing_or_zero_version_is_invalid() {
        let mut value = document(1);
        value.as_object_mut().unwrap().remove("schema_version");
        assert!(matches!(migrate(value), Err(MigrateError::Invalid(_))));
        assert!(matches!(
            migrate(document(0)),
            Err(MigrateError::Invalid(_))
        ));
        assert!(matches!(migrate(json!([1])), Err(MigrateError::Invalid(_))));
    }

    #[test]
    fn older_documents_run_through_every_later_migration_in_order() {
        #[allow(clippy::unnecessary_wraps)]
        fn rename_title(mut value: Value) -> Result<Value, MigrateError> {
            let name = value["title"].take();
            value["name"] = name;
            value.as_object_mut().unwrap().remove("title");
            Ok(value)
        }
        #[allow(clippy::unnecessary_wraps)]
        fn append_marker(mut value: Value) -> Result<Value, MigrateError> {
            let name = value["name"].as_str().unwrap_or_default().to_owned();
            value["name"] = json!(format!("{name} (v3)"));
            Ok(value)
        }
        let mut old = document(1);
        let name = old["name"].take();
        old["title"] = name;
        let resume = migrate_with(old, 3, &[rename_title, append_marker]).unwrap();
        assert_eq!(resume.name, "Data engineer (v3)");
        assert_eq!(resume.schema_version, 3);
    }

    #[test]
    fn a_gap_in_the_table_is_reported_instead_of_skipped() {
        assert!(matches!(
            migrate_with(document(1), 2, &[]),
            Err(MigrateError::Invalid(_))
        ));
    }

    #[test]
    fn an_older_document_that_does_not_fit_the_schema_is_invalid() {
        let mut value = document(1);
        value["surprise"] = json!(1);
        assert!(matches!(migrate(value), Err(MigrateError::Invalid(_))));
    }
}
