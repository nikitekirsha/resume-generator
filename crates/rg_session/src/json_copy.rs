//! JSON copies: opening one, as [`Workspace::export_json`] wrote it, as a resume of the library.

use std::path::Path;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use rg_i18n::tr;
use rg_model::{NodeId, Resume, take_photo_data, validate};
use rg_photo::NormalizedPhoto;
use rg_store::{MigrateError, StoreError, migrate};

use crate::error::{Result, SessionError};
use crate::workspace::Workspace;

/// Why a file does not open as a JSON copy of a resume. Its `Display` is English, for logs;
/// [`JsonCopyError::message`] words it for the person.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum JsonCopyError {
    /// The file is not JSON.
    #[error("the file is not JSON: {0}")]
    NotJson(String),
    /// A newer version of the application wrote the copy.
    #[error("the copy has schema version {found}, newer than the supported {supported}")]
    NewerVersion {
        /// Version in the copy.
        found: u32,
        /// Newest version this build reads.
        supported: u32,
    },
    /// The JSON is not a valid resume.
    #[error("the file is not a valid resume: {0}")]
    NotAResume(String),
    /// The library holds the resume the copy was made from.
    #[error("resume {0} is already in the library")]
    AlreadyInLibrary(NodeId),
}

impl JsonCopyError {
    /// The failure as the person reads it, in the interface language.
    pub fn message(&self) -> String {
        match self {
            Self::NotJson(_) => {
                tr("This file is not JSON. Choose a JSON copy saved from this app.")
            }
            Self::NewerVersion { .. } => tr(
                "This copy was written by a newer version of Resume Generator. Update the app to open it.",
            ),
            Self::NotAResume(_) => tr("This JSON file is not a resume saved from this app."),
            Self::AlreadyInLibrary(_) => {
                tr("The library already holds this resume, so nothing changed.")
            }
        }
        .into_owned()
    }
}

impl From<MigrateError> for JsonCopyError {
    fn from(error: MigrateError) -> Self {
        match error {
            MigrateError::UnsupportedVersion { found, supported } => {
                Self::NewerVersion { found, supported }
            }
            MigrateError::Invalid(reason) => Self::NotAResume(reason),
        }
    }
}

/// Reads a JSON copy of any supported schema version. The resume keeps its ids and its design.
///
/// The copy carries its photo in `header.photo.data`. The bytes are untrusted, so they go
/// through the same normalization as a picture the person chooses, and the header then names
/// the normalized file. A photo whose data is missing or is not a picture the photo accepts is
/// left out.
fn read(bytes: &[u8]) -> Result<(Resume, Option<NormalizedPhoto>), JsonCopyError> {
    let mut value: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|error| JsonCopyError::NotJson(error.to_string()))?;
    let data = take_photo_data(&mut value);
    let mut resume = migrate(value)?;
    if let Some(issue) = validate(&resume).first() {
        return Err(JsonCopyError::NotAResume(issue.to_string()));
    }
    let photo = resume
        .header
        .photo
        .as_ref()
        .and(data)
        .and_then(|data| STANDARD.decode(data.as_str()?).ok())
        .and_then(|picture| rg_photo::normalize(&picture).ok());
    resume.header.photo = photo.as_ref().map(NormalizedPhoto::reference);
    Ok((resume, photo))
}

impl Workspace {
    /// Adds the resume of the JSON copy at `path` to the library, with its photo, its design and
    /// its ids, and returns its id. A file that is not such a copy, or a copy of a resume the
    /// library holds, is [`SessionError::JsonCopy`] and changes nothing.
    pub fn open_json_copy(&self, path: &Path) -> Result<NodeId> {
        let bytes = std::fs::read(path).map_err(|source| StoreError::Io {
            path: path.to_owned(),
            source,
        })?;
        let (resume, photo) = read(&bytes)?;
        let id = resume.id.clone();
        let _writing = self.writes.enter()?;
        // The library may hold this resume with this very photo: only a file put here is ever
        // taken back.
        let photo = photo.filter(|photo| self.store.asset_path(&id, &photo.file_name).is_err());
        if let Some(photo) = &photo {
            self.store.put_asset(&id, &photo.file_name, &photo.bytes)?;
        }
        self.create_from_draft(resume).map_err(|error| {
            if let Some(photo) = &photo {
                let _ = self.store.remove_asset(&id, &photo.file_name);
            }
            match error {
                SessionError::Store(StoreError::AlreadyExists(_)) => {
                    JsonCopyError::AlreadyInLibrary(id.clone()).into()
                }
                other => other,
            }
        })
    }
}
