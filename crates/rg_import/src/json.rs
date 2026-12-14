//! A JSON backup: any supported schema version, brought to the current one by `rg_store`.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use rg_model::{Resume, take_photo_data, validate};
use rg_store::{MigrateError, migrate};

use crate::draft::PhotoFile;
use crate::error::ImportError;

/// Reads a backup. The resume keeps its ids; a document that does not pass `rg_model::validate`
/// is refused.
///
/// A JSON copy carries its photo in `header.photo.data`. The bytes are untrusted, so they go
/// through the same normalization as a picture the person chooses, and the header then names
/// the normalized file. A photo whose data is missing or is not a picture the photo accepts is
/// left out: the resume is imported without it.
pub(crate) fn read(bytes: &[u8]) -> Result<(Resume, Option<PhotoFile>), ImportError> {
    let mut value: serde_json::Value = serde_json::from_slice(bytes)?;
    let data = take_photo_data(&mut value);
    let mut resume = migrate(value)?;
    let issues = validate(&resume);
    if let Some(first) = issues.first() {
        return Err(MigrateError::Invalid(first.to_string()).into());
    }
    let photo = resume
        .header
        .photo
        .as_ref()
        .and(data)
        .and_then(|data| STANDARD.decode(data.as_str()?).ok())
        .and_then(|picture| rg_photo::normalize(&picture).ok());
    resume.header.photo = photo.as_ref().map(rg_photo::NormalizedPhoto::reference);
    Ok((
        resume,
        photo.map(|photo| PhotoFile {
            file_name: photo.file_name,
            bytes: photo.bytes,
        }),
    ))
}
