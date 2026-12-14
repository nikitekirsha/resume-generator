//! How tools that work beside the editor (the agent server) reach resumes: through the editor's
//! open session when there is one, else through a session opened for the call, and on copies for
//! reading, checking and exporting a version the editor does not have open.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use rg_check::CheckReport;
use rg_export::{pdf, plain_text};
use rg_model::{LangTag, NodeId, Resume};

use crate::error::{Result, SessionError};
use crate::export::file_name;
use crate::pipeline::{EditorAids, check_version, layout_version, load_images};
use crate::proposals::Proposals;
use crate::save::Flush;
use crate::session::Session;
use crate::time::iso_date;
use crate::workspace::Workspace;

/// An open session that the editor and the agent server both reach.
pub type SharedSession = Arc<Mutex<Session>>;

/// The narrowest and the widest page picture drawn for an agent, in pixels.
pub const PAGE_PICTURE_WIDTHS: (u32, u32) = (200, 1600);

/// A page of a version drawn for an agent to look at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PagePicture {
    /// The page as a PNG.
    pub png: Vec<u8>,
    /// How many pages the version prints on.
    pub pages: usize,
}

/// What a workspace keeps for agents: the sessions the editor has open and the proposals waiting
/// for review.
#[derive(Default)]
pub(crate) struct AgentAccess {
    open: Mutex<std::collections::HashMap<NodeId, Weak<Mutex<Session>>>>,
    pub(crate) proposals: Proposals,
}

impl Workspace {
    /// Opens a resume for editing and registers the session, so that changes agents make to the
    /// resume go through it. The registry holds the session weakly: it is open as long as the
    /// caller keeps the returned handle.
    pub fn open_shared_session(&self, id: &NodeId) -> Result<SharedSession> {
        let session = Arc::new(Mutex::new(self.open_session(id)?));
        let mut open = self
            .agents
            .open
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        open.retain(|_, weak| weak.strong_count() > 0);
        open.insert(id.clone(), Arc::downgrade(&session));
        Ok(session)
    }

    fn live_session(&self, id: &NodeId) -> Option<SharedSession> {
        self.agents
            .open
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(id)
            .and_then(Weak::upgrade)
    }

    /// Runs `work` on the resume's open session; a resume that is not open is opened for the call
    /// and saved afterwards. Saving a resume that was open is left to the editor's autosave.
    pub(crate) fn with_session<R>(
        &self,
        id: &NodeId,
        work: impl FnOnce(&mut Session) -> Result<R>,
    ) -> Result<R> {
        if let Some(shared) = self.live_session(id) {
            let mut session = shared.lock().unwrap_or_else(PoisonError::into_inner);
            return work(&mut session);
        }
        // Read, changed and saved as one write, so a restore or a move never comes between.
        let _writing = self.writes.enter()?;
        let mut session = self.load_session(id)?;
        let result = work(&mut session)?;
        match session.save_now(self.clock.now()) {
            Flush::Saved | Flush::NotDue => Ok(result),
            Flush::CouldNotSave | Flush::ChangedElsewhere => Err(SessionError::NotApplicable(
                "the change could not be saved".to_owned(),
            )),
        }
    }

    /// The resume as it is now, unsaved edits of the open session included.
    pub fn resume_copy(&self, id: &NodeId) -> Result<Resume> {
        if let Some(shared) = self.live_session(id) {
            let session = shared.lock().unwrap_or_else(PoisonError::into_inner);
            return Ok(session.resume().clone());
        }
        Ok(self.store.load(id)?.resume)
    }

    fn checked_target(resume: &Resume, version: &NodeId, lang: &LangTag) -> Result<()> {
        if resume.version(version).is_none() {
            return Err(SessionError::UnknownVersion(version.clone()));
        }
        if !resume.languages.contains(lang) {
            return Err(SessionError::UnknownLanguage(lang.clone()));
        }
        Ok(())
    }

    /// The screening check of `version` in `lang` of a copy of a resume, with the page facts the
    /// layout adds, without touching the version the editor has open.
    pub fn check_copy(
        &self,
        resume: &Resume,
        version: &NodeId,
        lang: &LangTag,
    ) -> Result<CheckReport> {
        Self::checked_target(resume, version, lang)?;
        let images = load_images(&self.store, resume);
        let layout = layout_version(
            &self.layouter,
            resume,
            version,
            lang,
            &EditorAids::default(),
            &images,
        );
        Ok(check_version(
            resume,
            version,
            lang,
            self.clock.now(),
            &layout.report,
        ))
    }

    /// How many pages `version` in `lang` of a copy of a resume prints on, with its design.
    pub fn pages_copy(&self, resume: &Resume, version: &NodeId, lang: &LangTag) -> Result<usize> {
        Self::checked_target(resume, version, lang)?;
        let images = load_images(&self.store, resume);
        let layout = layout_version(
            &self.layouter,
            resume,
            version,
            lang,
            &EditorAids::default(),
            &images,
        );
        Ok(layout.report.pages)
    }

    /// Page `page` (counted from 0) of `version` in `lang` as the PDF prints it, drawn on a
    /// white sheet as a PNG `width` pixels wide (limited to [`PAGE_PICTURE_WIDTHS`]). A page the
    /// version does not have is refused with the number it has.
    pub fn page_picture_copy(
        &self,
        resume: &Resume,
        version: &NodeId,
        lang: &LangTag,
        page: usize,
        width: u32,
    ) -> Result<PagePicture> {
        Self::checked_target(resume, version, lang)?;
        let images = load_images(&self.store, resume);
        let layout = layout_version(
            &self.layouter,
            resume,
            version,
            lang,
            &EditorAids::default(),
            &images,
        );
        let pages = layout.document.pages.len();
        let sheet = layout.document.pages.get(page).ok_or_else(|| {
            SessionError::NotApplicable(format!(
                "there is no page {}: the version prints on {pages}",
                page + 1
            ))
        })?;
        let width = width.clamp(PAGE_PICTURE_WIDTHS.0, PAGE_PICTURE_WIDTHS.1);
        #[allow(clippy::cast_precision_loss)] // a width of at most 1600 is exact in f32
        let scale = width as f32 / sheet.size.width;
        Ok(PagePicture {
            png: rg_raster::render_png(sheet, &images, scale)
                .map_err(|error| SessionError::NotApplicable(error.to_string()))?,
            pages,
        })
    }

    /// The plain text of `version` in `lang`: what a parser receives from the PDF.
    pub fn plain_text_copy(
        &self,
        resume: &Resume,
        version: &NodeId,
        lang: &LangTag,
    ) -> Result<String> {
        Self::checked_target(resume, version, lang)?;
        let images = load_images(&self.store, resume);
        let layout = layout_version(
            &self.layouter,
            resume,
            version,
            lang,
            &EditorAids::default(),
            &images,
        );
        Ok(plain_text(&layout.document))
    }

    /// Writes the PDF of `version` in `lang` into `folder` under the name the settings' template
    /// gives it and returns the path; when a file of that name is there, the PDF gets a free
    /// name beside it (" (2)") rather than replacing it. Refused while the screening check has
    /// errors ([`SessionError::NotReady`]). An export does not change the resume, so it keeps
    /// no snapshot in the history, and is allowed when agents may only read.
    pub fn export_pdf_copy(
        &self,
        resume: &Resume,
        version: &NodeId,
        lang: &LangTag,
        folder: &Path,
    ) -> Result<PathBuf> {
        Self::checked_target(resume, version, lang)?;
        let now = self.clock.now();
        let images = load_images(&self.store, resume);
        let layout = layout_version(
            &self.layouter,
            resume,
            version,
            lang,
            &EditorAids::default(),
            &images,
        );
        let report = check_version(resume, version, lang, now, &layout.report);
        if !report.errors.is_empty() {
            return Err(SessionError::NotReady(
                report.errors.iter().map(|f| f.title.clone()).collect(),
            ));
        }
        let version_name = resume.version(version).map_or_default(|v| v.name.clone());
        let options = self.settings().export_options();
        let name = file_name(resume, &options, &version_name, lang, &iso_date(now));
        let bytes = pdf(&layout.document, &images, &options.pdf_options())?;
        write_new_file(folder, &name, &bytes)
    }
}

/// Writes `bytes` into `folder` as a new file named `name`, or `name` with " (2)", " (3)"...
/// before its extension when that name is taken, and returns its path. The file is created
/// only if it does not exist, so nothing in the folder is replaced.
fn write_new_file(folder: &Path, name: &str, bytes: &[u8]) -> Result<PathBuf> {
    let io = |path: &Path, source| SessionError::Io {
        path: path.to_path_buf(),
        source,
    };
    std::fs::create_dir_all(folder).map_err(|source| io(folder, source))?;
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, extension)) => (stem, format!(".{extension}")),
        None => (name, String::new()),
    };
    let mut counter = 1;
    loop {
        let candidate = if counter == 1 {
            name.to_owned()
        } else {
            format!("{stem} ({counter}){extension}")
        };
        let path = folder.join(candidate);
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut file) => {
                file.write_all(bytes)
                    .and_then(|()| file.sync_all())
                    .map_err(|source| io(&path, source))?;
                return Ok(path);
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => counter += 1,
            Err(source) => return Err(io(&path, source)),
        }
    }
}
