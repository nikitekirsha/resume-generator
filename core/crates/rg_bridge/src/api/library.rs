//! The data folder and its resumes.

use std::sync::{Arc, Mutex, MutexGuard};

use rg_mcp::AgentServer;
use rg_model::LangTag;
use rg_session::{
    LibraryFilter, LibraryItem, PendingItem, ResumeListing, Settings, SystemClock, Workspace,
};

use super::error::BridgeError;
use super::import::{ImportSourceKindView, review_summary};
use super::inspector::{ExportedFileView, ExportedPdfView};
use super::session::ResumeSession;
use super::settings::SettingsView;
use super::views::{count, parse_id};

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

/// One tile of the library: a resume that can be opened, an import waiting for review, or a
/// file that cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryEntry {
    /// The resume's id, or the draft's id for a pending import; a damaged file may not have a
    /// known one.
    pub id: Option<String>,
    /// Title in the library; the file name (or "Untitled import") for a pending import; the file
    /// name for a damaged file.
    pub name: String,
    /// File name inside the data folder; empty for a pending import.
    pub file: String,
    /// Whether the file cannot be opened.
    pub damaged: bool,
    /// When it was last saved (read, for a pending import), in milliseconds since 1970; 0 for
    /// a damaged file.
    pub modified_unix_ms: i64,
    /// The versions in order; empty for a damaged file and a pending import.
    pub versions: Vec<LibraryVersion>,
    /// Whether the resume is archived.
    pub archived: bool,
    /// When the resume was last opened, in milliseconds since 1970.
    pub last_opened_unix_ms: Option<i64>,
    /// How the resume came in, when known: "Imported from PDF".
    pub source: Option<ImportSourceKindView>,
    /// Whether this is an import waiting for review ("needs review").
    pub pending_import: bool,
    /// For a pending import, "6 sections, 2 need a look".
    pub review_summary: Option<String>,
    /// For a pending import, how many rows of the review need a look.
    pub review_to_check: Option<u32>,
    /// For a pending import whose files are damaged, what is wrong; it can only be discarded.
    pub problem: Option<String>,
}

impl LibraryEntry {
    fn blank(id: Option<String>, name: String) -> Self {
        Self {
            id,
            name,
            file: String::new(),
            damaged: false,
            modified_unix_ms: 0,
            versions: Vec::new(),
            archived: false,
            last_opened_unix_ms: None,
            source: None,
            pending_import: false,
            review_summary: None,
            review_to_check: None,
            problem: None,
        }
    }
}

impl From<ResumeListing> for LibraryEntry {
    fn from(resume: ResumeListing) -> Self {
        Self {
            file: resume.file,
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
            archived: resume.archived,
            last_opened_unix_ms: resume.last_opened.map(jiff::Timestamp::as_millisecond),
            source: resume.source.map(Into::into),
            ..Self::blank(Some(resume.id.to_string()), resume.name)
        }
    }
}

impl From<PendingItem> for LibraryEntry {
    fn from(item: PendingItem) -> Self {
        match item {
            PendingItem::Ready(listing) => Self {
                modified_unix_ms: listing.created.as_millisecond(),
                source: Some(listing.source.into()),
                pending_import: true,
                review_summary: Some(review_summary(listing.sections, listing.to_check)),
                review_to_check: Some(count(listing.to_check)),
                ..Self::blank(Some(listing.id.to_string()), listing.name)
            },
            PendingItem::Damaged { id, reason } => Self {
                damaged: true,
                pending_import: true,
                problem: Some(reason),
                ..Self::blank(Some(id.to_string()), rg_session::UNTITLED_IMPORT.to_owned())
            },
        }
    }
}

impl From<LibraryItem> for LibraryEntry {
    fn from(item: LibraryItem) -> Self {
        match item {
            LibraryItem::Resume(resume) => resume.into(),
            LibraryItem::Pending(pending) => pending.into(),
            LibraryItem::Damaged { file, id } => Self {
                file: file.clone(),
                damaged: true,
                ..Self::blank(id.map(|id| id.to_string()), file)
            },
        }
    }
}

/// A list of the library's sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryFilterView {
    /// "All resumes": not archived, newest first.
    All,
    /// "Recent": opened in the last 14 days, the most recently opened first.
    Recent,
    /// "Archived".
    Archived,
}

impl From<LibraryFilterView> for LibraryFilter {
    fn from(filter: LibraryFilterView) -> Self {
        match filter {
            LibraryFilterView::All => Self::All,
            LibraryFilterView::Recent => Self::Recent,
            LibraryFilterView::Archived => Self::Archived,
        }
    }
}

/// A list of the library with the numbers of the sidebar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryListing {
    /// The tiles.
    pub entries: Vec<LibraryEntry>,
    /// The number beside "All resumes".
    pub all_count: u32,
    /// The number beside "Archived".
    pub archived_count: u32,
}

/// A resume in the trash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrashedEntry {
    /// The resume's id.
    pub id: String,
    /// Title it had.
    pub name: String,
    /// When it was deleted, in milliseconds since 1970.
    pub deleted_unix_ms: i64,
}

/// The data folder with the resumes in it.
#[flutter_rust_bridge::frb(opaque)]
pub struct Library {
    pub(crate) workspace: Arc<Workspace>,
    agent_server: Mutex<Option<AgentServer>>,
}

impl Library {
    pub(crate) fn agent_server_slot(
        &self,
    ) -> Result<MutexGuard<'_, Option<AgentServer>>, BridgeError> {
        self.agent_server
            .lock()
            .map_err(|_| BridgeError::session_poisoned())
    }

    /// Opens the data folder at `folder`, creating it when missing.
    pub fn open(folder: String) -> Result<Library, BridgeError> {
        Ok(Self {
            workspace: Arc::new(Workspace::open(folder, SystemClock)?),
            agent_server: Mutex::new(None),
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

    /// A list of the sidebar narrowed by `query`: case and diacritics are ignored, and every word
    /// must be found in the name, headline, version names, or titles and organizations of
    /// the entries. An empty query shows the whole list. The counts do not depend on either.
    pub fn list_view(
        &self,
        filter: LibraryFilterView,
        query: String,
    ) -> Result<LibraryListing, BridgeError> {
        let view = self.workspace.library_view(filter.into(), &query)?;
        Ok(LibraryListing {
            entries: view.items.into_iter().map(LibraryEntry::from).collect(),
            all_count: count(view.counts.all),
            archived_count: count(view.counts.archived),
        })
    }

    /// Gives the library the settings: new resumes take their paper size, theme and date style,
    /// imports keep the original when asked, backups keep the number chosen, and sessions export
    /// with the export options. Call it after loading the settings and after each change.
    pub fn apply_settings(&self, settings: SettingsView) {
        self.workspace.set_settings(&Settings::from(settings));
    }

    /// A new blank resume with the person's name in `language` (a tag such as `en`); returns its
    /// id.
    pub fn create_blank(&self, name: String, language: String) -> Result<String, BridgeError> {
        let language: LangTag = language.parse()?;
        Ok(self.workspace.create_blank(&name, &language)?.to_string())
    }

    /// Copies a resume as "<title> copy"; returns the copy's id.
    pub fn duplicate(&self, resume_id: String) -> Result<String, BridgeError> {
        Ok(self
            .workspace
            .duplicate(&parse_id(&resume_id)?)?
            .to_string())
    }

    /// Renames a resume in the library. Do not rename one that is open.
    pub fn rename(&self, resume_id: String, name: String) -> Result<(), BridgeError> {
        Ok(self.workspace.rename(&parse_id(&resume_id)?, &name)?)
    }

    /// Archives a resume or brings it back to "All resumes".
    pub fn set_archived(&self, resume_id: String, archived: bool) -> Result<(), BridgeError> {
        Ok(self
            .workspace
            .set_archived(&parse_id(&resume_id)?, archived)?)
    }

    /// Moves a resume to the trash, where it stays 30 days.
    pub fn move_to_trash(&self, resume_id: String) -> Result<(), BridgeError> {
        Ok(self.workspace.move_to_trash(&parse_id(&resume_id)?)?)
    }

    /// The trash, newest first.
    pub fn trash(&self) -> Result<Vec<TrashedEntry>, BridgeError> {
        Ok(self
            .workspace
            .trash()?
            .into_iter()
            .map(|trashed| TrashedEntry {
                id: trashed.id.to_string(),
                name: trashed.name,
                deleted_unix_ms: trashed.deleted_at.as_millisecond(),
            })
            .collect())
    }

    /// Puts a resume back into the library.
    pub fn restore_from_trash(&self, resume_id: String) -> Result<(), BridgeError> {
        self.workspace.restore_from_trash(&parse_id(&resume_id)?)?;
        Ok(())
    }

    /// The first page of a resume as a PNG `width` pixels wide, for its tile. Cached until the
    /// resume is saved again.
    pub fn thumbnail(&self, resume_id: String, width: u32) -> Result<Vec<u8>, BridgeError> {
        Ok(self.workspace.thumbnail(&parse_id(&resume_id)?, width)?)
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

    /// Adds the example resumes when the library holds no resume, as the onboarding finishes.
    /// Returns their ids; none when the library has resumes already.
    pub fn add_examples_if_empty(&self) -> Result<Vec<String>, BridgeError> {
        Ok(self
            .workspace
            .add_examples_if_empty()?
            .iter()
            .map(ToString::to_string)
            .collect())
    }

    /// Writes the PDF of a resume's open version into `folder`, like the session's export. Fails
    /// with kind `NotReady` while the screening check has errors.
    pub fn export_pdf(
        &self,
        resume_id: String,
        folder: String,
    ) -> Result<ExportedPdfView, BridgeError> {
        self.open_session(resume_id)?.export_pdf(folder)
    }

    /// Writes a JSON copy of a resume, every version and language, into `folder`.
    pub fn export_json(
        &self,
        resume_id: String,
        folder: String,
    ) -> Result<ExportedFileView, BridgeError> {
        self.open_session(resume_id)?.export_json(folder)
    }

    /// Opens a resume for editing.
    pub fn open_session(&self, resume_id: String) -> Result<ResumeSession, BridgeError> {
        let id = parse_id(&resume_id)?;
        let session = self.workspace.open_shared_session(&id)?;
        // The page of the editor hints at every empty field; exports are laid out without.
        session
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .set_placeholders(true);
        Ok(ResumeSession::new(session))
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
    fn an_entry_carries_what_a_card_needs() {
        let (_folder, library, id) = library_with_sample();
        let entry = &library.list().expect("lists")[0];
        assert!(!entry.archived && !entry.pending_import);
        assert_eq!(entry.last_opened_unix_ms, None);
        assert_eq!(entry.source, None);
        assert_eq!(entry.review_summary, None);
        library.open_session(id.clone()).expect("opens");
        library.set_archived(id, true).expect("archives");
        let entry = &library.list().expect("lists")[0];
        assert!(entry.archived);
        assert!(entry.last_opened_unix_ms.is_some());
    }

    #[test]
    fn the_sidebar_lists_filter_search_and_count() {
        let (_folder, library, id) = library_with_sample();
        library
            .create_blank("Jane Doe".to_owned(), "en".to_owned())
            .expect("creates");
        library.set_archived(id, true).expect("archives");
        let all = library
            .list_view(LibraryFilterView::All, String::new())
            .expect("lists");
        assert_eq!((all.all_count, all.archived_count), (1, 1));
        assert_eq!(all.entries.len(), 1);
        assert_eq!(all.entries[0].name, "Jane Doe");
        let archived = library
            .list_view(LibraryFilterView::Archived, "NORTHWIND".to_owned())
            .expect("lists");
        assert_eq!(archived.entries.len(), 1);
        assert_eq!(archived.entries[0].name, "Data engineer");
        let none = library
            .list_view(LibraryFilterView::All, "zzz".to_owned())
            .expect("lists");
        assert_eq!(none.entries, Vec::new());
        assert_eq!(none.all_count, 1);
    }

    #[test]
    fn a_thumbnail_is_a_png() {
        let (_folder, library, id) = library_with_sample();
        let png = library.thumbnail(id, 200).expect("renders");
        assert_eq!(&png[..4], b"\x89PNG");
    }

    #[test]
    fn duplicating_renaming_and_trashing_go_through_the_library() {
        let (_folder, library, id) = library_with_sample();
        let copy = library.duplicate(id.clone()).expect("duplicates");
        library
            .rename(copy.clone(), "Other".to_owned())
            .expect("renames");
        library.move_to_trash(copy.clone()).expect("trashes");
        assert_eq!(library.list().expect("lists").len(), 1);
        assert_eq!(library.trash().expect("lists the trash")[0].name, "Other");
        library.restore_from_trash(copy).expect("restores");
        assert_eq!(library.list().expect("lists").len(), 2);
    }

    #[test]
    fn settings_reach_new_resumes_and_exports() {
        let (_folder, library, sample) = library_with_sample();
        let mut settings = super::super::settings::default_settings();
        settings.general.paper_size = super::super::inspector::PageSizeView::UsLetter;
        settings.export.file_name_template = "{name}.pdf".to_owned();
        library.apply_settings(settings);
        let id = library
            .create_blank("Jane Doe".to_owned(), "en".to_owned())
            .expect("creates");
        let session = library.open_session(id).expect("opens");
        assert_eq!(
            session.design().expect("design").page,
            super::super::inspector::PageSizeView::UsLetter
        );
        let folder = tempfile::tempdir().expect("a temporary folder");
        let pdf = library
            .open_session(sample)
            .expect("opens")
            .export_pdf(folder.path().display().to_string())
            .expect("exports");
        assert_eq!(pdf.file_name, "Alex Morgan.pdf");
    }

    #[test]
    fn a_resume_is_exported_from_the_library_as_pdf_and_as_json() {
        let (_folder, library, id) = library_with_sample();
        let out = tempfile::tempdir().expect("a temporary folder");
        let folder = out.path().join("exports").display().to_string();
        let pdf = library
            .export_pdf(id.clone(), folder.clone())
            .expect("exports the PDF");
        assert!(
            std::fs::read(&pdf.path)
                .expect("the file")
                .starts_with(b"%PDF")
        );
        let json = library.export_json(id, folder).expect("exports the JSON");
        assert_eq!(json.file_name, "Data engineer.json");
        let text = std::fs::read_to_string(&json.path).expect("the file");
        assert!(text.contains("Alex Morgan"));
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
