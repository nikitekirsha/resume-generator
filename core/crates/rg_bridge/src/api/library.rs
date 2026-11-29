//! The data folder and its resumes.

use rg_session::{LibraryItem, SystemClock, Workspace};

use super::error::BridgeError;
use super::session::ResumeSession;
use super::views::parse_id;

/// A version of a resume in the library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryVersion {
    /// The version's id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its screening score, 0 to 100.
    pub score: u8,
}

/// One tile of the library: a resume that can be opened, or a file that cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryEntry {
    /// The resume's id; a damaged file may not have a known one.
    pub id: Option<String>,
    /// Title in the library; the file name for a damaged file.
    pub name: String,
    /// File name inside the data folder.
    pub file: String,
    /// Whether the file cannot be opened.
    pub damaged: bool,
    /// When it was last saved, in milliseconds since 1970; 0 for a damaged file.
    pub modified_unix_ms: i64,
    /// The versions in order; empty for a damaged file.
    pub versions: Vec<LibraryVersion>,
}

impl From<LibraryItem> for LibraryEntry {
    fn from(item: LibraryItem) -> Self {
        match item {
            LibraryItem::Resume(resume) => Self {
                id: Some(resume.id.to_string()),
                name: resume.name,
                file: resume.file,
                damaged: false,
                modified_unix_ms: resume.modified.as_millisecond(),
                versions: resume
                    .versions
                    .into_iter()
                    .map(|version| LibraryVersion {
                        id: version.id.to_string(),
                        name: version.name,
                        score: version.score,
                    })
                    .collect(),
            },
            LibraryItem::Damaged { file, id } => Self {
                id: id.map(|id| id.to_string()),
                name: file.clone(),
                file,
                damaged: true,
                modified_unix_ms: 0,
                versions: Vec::new(),
            },
        }
    }
}

/// The data folder with the resumes in it.
#[flutter_rust_bridge::frb(opaque)]
pub struct Library {
    pub(crate) workspace: Workspace,
}

impl Library {
    /// Opens the data folder at `folder`, creating it when missing.
    pub fn open(folder: String) -> Result<Library, BridgeError> {
        Ok(Self {
            workspace: Workspace::open(folder, SystemClock)?,
        })
    }

    /// The resumes of the folder, newest first, then the files that cannot be used.
    pub fn list(&self) -> Result<Vec<LibraryEntry>, BridgeError> {
        Ok(self
            .workspace
            .library()?
            .into_iter()
            .map(LibraryEntry::from)
            .collect())
    }

    /// Creates the sample resume when the library is empty and returns its id. Returns `None`
    /// when the library has resumes already, and always in a build without the `sample` feature.
    pub fn create_sample_if_empty(&self) -> Result<Option<String>, BridgeError> {
        #[cfg(feature = "sample")]
        {
            if self.workspace.library()?.is_empty() {
                let id = self
                    .workspace
                    .create_from_draft(rg_model::fixtures::alex_morgan())?;
                return Ok(Some(id.to_string()));
            }
        }
        Ok(None)
    }

    /// Opens a resume for editing.
    pub fn open_session(&self, resume_id: String) -> Result<ResumeSession, BridgeError> {
        let id = parse_id(&resume_id)?;
        Ok(ResumeSession::new(self.workspace.open_session(&id)?))
    }
}

#[cfg(test)]
mod tests {
    use super::super::error::BridgeErrorKind;
    use super::*;

    fn library_with_sample() -> (tempfile::TempDir, Library, String) {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let library = Library::open(folder.path().display().to_string()).expect("opens");
        let id = library
            .workspace
            .create_from_draft(rg_model::fixtures::alex_morgan())
            .expect("the sample is valid")
            .to_string();
        (folder, library, id)
    }

    #[test]
    fn an_empty_folder_lists_nothing() {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let library = Library::open(folder.path().display().to_string()).expect("opens");
        assert_eq!(library.list().expect("lists"), Vec::new());
    }

    #[test]
    fn a_resume_lists_with_its_versions_and_scores() {
        let (_folder, library, id) = library_with_sample();
        let entries = library.list().expect("lists");
        assert_eq!(entries.len(), 1);
        let entry = &entries[0];
        assert_eq!(entry.id.as_deref(), Some(id.as_str()));
        assert!(!entry.damaged);
        assert!(entry.modified_unix_ms > 0);
        assert!(entry.versions.len() >= 2);
        assert!(entry.versions.iter().all(|version| version.score <= 100));
    }

    #[test]
    fn a_damaged_file_lists_as_damaged_with_its_file_name() {
        let entry = LibraryEntry::from(LibraryItem::Damaged {
            file: "broken.json".to_owned(),
            id: None,
        });
        assert!(entry.damaged);
        assert_eq!(entry.name, "broken.json");
        assert_eq!(entry.id, None);
    }

    #[test]
    fn opening_with_a_malformed_id_is_an_invalid_argument() {
        let (_folder, library, _) = library_with_sample();
        assert!(matches!(
            library.open_session("???".to_owned()),
            Err(BridgeError {
                kind: BridgeErrorKind::InvalidArgument,
                ..
            })
        ));
    }

    #[cfg(feature = "sample")]
    #[test]
    fn the_sample_is_created_once_in_an_empty_library() {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let library = Library::open(folder.path().display().to_string()).expect("opens");
        assert!(library.create_sample_if_empty().expect("creates").is_some());
        assert_eq!(library.create_sample_if_empty().expect("checks"), None);
        assert_eq!(library.list().expect("lists").len(), 1);
    }

    #[cfg(not(feature = "sample"))]
    #[test]
    fn without_the_sample_feature_nothing_is_created() {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let library = Library::open(folder.path().display().to_string()).expect("opens");
        assert_eq!(library.create_sample_if_empty().expect("checks"), None);
        assert_eq!(library.list().expect("lists").len(), 0);
    }
}
