//! Exports into the export folders: a resume's PDF and its JSON copy from the library, and the
//! PDF of what the editor shows or the ZIP of every version.

use std::path::PathBuf;

use rg_model::NodeId;

use crate::error::Result;
use crate::export::write_file;
use crate::session::Session;
use crate::workspace::Workspace;

/// The folder inside the data folder exports go to unless the settings name another.
pub const EXPORTS_FOLDER: &str = rg_store::EXPORTS_DIR;

impl Workspace {
    /// Where JSON copies go: `exports` in the data folder.
    pub fn exports_folder(&self) -> PathBuf {
        self.root().join(EXPORTS_FOLDER)
    }

    /// Where PDFs go: the folder "Save PDFs to" names, else the exports folder.
    pub fn pdf_folder(&self) -> PathBuf {
        self.settings()
            .export
            .pdf_folder
            .map_or_else(|| self.exports_folder(), PathBuf::from)
    }

    /// Writes the PDF of the resume's first version into [`Workspace::pdf_folder`] under the
    /// name the export template gives it and returns its path. Fails with
    /// [`SessionError::NotReady`](crate::SessionError::NotReady) while the check has errors.
    pub fn export_pdf(&self, id: &NodeId) -> Result<PathBuf> {
        self.export_open_pdf(&mut self.load_session(id)?)
    }

    /// Writes the PDF of the version and language open in `session` into
    /// [`Workspace::pdf_folder`] under the name the export template gives it and returns its
    /// path. Fails with [`SessionError::NotReady`](crate::SessionError::NotReady) while the
    /// check has errors.
    pub fn export_open_pdf(&self, session: &mut Session) -> Result<PathBuf> {
        let options = session.export_options();
        let path = self.pdf_folder().join(session.pdf_file_name(&options));
        session.export_pdf_to(&path, &options)?;
        Ok(path)
    }

    /// Writes the ZIP of every version of the resume open in `session`, one PDF per version and
    /// language, into [`Workspace::pdf_folder`] and returns its path. Fails with
    /// [`SessionError::NotReady`](crate::SessionError::NotReady) while any of them has check
    /// errors.
    pub fn export_open_zip(&self, session: &mut Session) -> Result<PathBuf> {
        let file = session.export_all_zip(&session.export_options())?;
        let path = self.pdf_folder().join(&file.file_name);
        write_file(&path, &file.bytes)?;
        Ok(path)
    }

    /// Writes a JSON copy of the whole resume, every version and language, into
    /// [`Workspace::exports_folder`] and returns its path.
    pub fn export_json(&self, id: &NodeId) -> Result<PathBuf> {
        let mut session = self.load_session(id)?;
        let path = self.exports_folder().join(session.json_file_name());
        session.export_json_to(&path)?;
        Ok(path)
    }
}

#[cfg(test)]
mod tests {
    use rg_model::fixtures::alex_morgan;
    use rg_store::TestClock;

    use super::*;

    fn workspace() -> (tempfile::TempDir, Workspace, NodeId) {
        let dir = tempfile::tempdir().unwrap();
        let clock = TestClock::new("2026-11-21T12:00:00Z".parse().unwrap());
        let workspace = Workspace::open(dir.path().join("data"), clock).unwrap();
        let id = workspace.create_from_draft(alex_morgan()).unwrap();
        (dir, workspace, id)
    }

    #[test]
    fn a_pdf_from_the_library_goes_to_the_exports_folder_of_the_data_folder() {
        let (dir, workspace, id) = workspace();
        let path = workspace.export_pdf(&id).unwrap();
        assert_eq!(
            path.parent().unwrap(),
            dir.path().join("data").join("exports")
        );
        assert!(std::fs::read(&path).unwrap().starts_with(b"%PDF"));
    }

    #[test]
    fn a_pdf_goes_to_the_folder_the_settings_name() {
        let (dir, workspace, id) = workspace();
        let mut settings = workspace.settings();
        settings.export.pdf_folder = Some(dir.path().join("pdfs").display().to_string());
        workspace.set_settings(&settings);
        let path = workspace.export_pdf(&id).unwrap();
        assert_eq!(path.parent().unwrap(), dir.path().join("pdfs"));
    }

    #[test]
    fn the_zip_of_every_version_goes_to_the_pdf_folder() {
        let (_dir, workspace, id) = workspace();
        let mut session = workspace.open_session(&id).unwrap();
        let path = workspace.export_open_zip(&mut session).unwrap();
        assert_eq!(path.parent().unwrap(), workspace.pdf_folder());
        assert!(std::fs::read(&path).unwrap().starts_with(b"PK"));
    }

    #[test]
    fn the_editors_pdf_is_named_after_the_open_version() {
        let (_dir, workspace, id) = workspace();
        let mut session = workspace.open_session(&id).unwrap();
        let name = session.pdf_file_name(&session.export_options());
        let path = workspace.export_open_pdf(&mut session).unwrap();
        assert_eq!(path, workspace.pdf_folder().join(name));
        assert!(std::fs::read(&path).unwrap().starts_with(b"%PDF"));
    }

    #[test]
    fn a_json_copy_holds_the_whole_resume() {
        let (_dir, workspace, id) = workspace();
        let path = workspace.export_json(&id).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(path.extension().is_some_and(|e| e == "json"));
        assert!(text.contains("Alex Morgan"));
    }
}
