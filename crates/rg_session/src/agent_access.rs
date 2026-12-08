//! How tools that work beside the editor (the agent server) reach resumes: through the editor's
//! open session when there is one, else through a session opened for the call, and on copies for
//! reading, checking and exporting a version the editor does not have open.

use rg_i18n::trf;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use rg_check::CheckReport;
use rg_export::{pdf, plain_text};
use rg_model::{LangTag, NodeId, Resume};
use rg_store::SnapshotReason;

use crate::error::{Result, SessionError};
use crate::export::{file_name, write_file};
use crate::pipeline::{EditorAids, check_version, layout_version};
use crate::proposals::Proposals;
use crate::save::Flush;
use crate::session::Session;
use crate::time::iso_date;
use crate::workspace::Workspace;

/// An open session that the editor and the agent server both reach.
pub type SharedSession = Arc<Mutex<Session>>;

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

    /// Whether the editor has this resume open.
    pub fn is_open(&self, id: &NodeId) -> bool {
        self.live_session(id).is_some()
    }

    /// Runs `work` on the resume's open session; a resume that is not open is opened for the call
    /// and saved afterwards. Saving a resume that was open is left to the editor's autosave.
    pub fn with_session<R>(
        &self,
        id: &NodeId,
        work: impl FnOnce(&mut Session) -> Result<R>,
    ) -> Result<R> {
        if let Some(shared) = self.live_session(id) {
            let mut session = shared.lock().unwrap_or_else(PoisonError::into_inner);
            return work(&mut session);
        }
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
        let layout = layout_version(
            &self.layouter,
            resume,
            version,
            lang,
            &EditorAids::default(),
        );
        Ok(check_version(
            resume,
            version,
            lang,
            self.clock.now(),
            &layout.report,
        ))
    }

    /// The plain text of `version` in `lang`: what a parser receives from the PDF.
    pub fn plain_text_copy(
        &self,
        resume: &Resume,
        version: &NodeId,
        lang: &LangTag,
    ) -> Result<String> {
        Self::checked_target(resume, version, lang)?;
        let layout = layout_version(
            &self.layouter,
            resume,
            version,
            lang,
            &EditorAids::default(),
        );
        Ok(plain_text(&layout.document))
    }

    /// Writes the PDF of `version` in `lang` into `folder` under the name the settings' template
    /// gives it and returns the path. Refused while the screening check has errors
    /// ([`SessionError::NotReady`]); keeps a "Before an export" snapshot like the editor does.
    pub fn export_pdf_copy(
        &self,
        resume: &Resume,
        version: &NodeId,
        lang: &LangTag,
        folder: &Path,
    ) -> Result<PathBuf> {
        Self::checked_target(resume, version, lang)?;
        let now = self.clock.now();
        let layout = layout_version(
            &self.layouter,
            resume,
            version,
            lang,
            &EditorAids::default(),
        );
        let report = check_version(resume, version, lang, now, &layout.report);
        if !report.errors.is_empty() {
            return Err(SessionError::NotReady(
                report.errors.iter().map(|f| f.title.clone()).collect(),
            ));
        }
        let version_name = resume
            .version(version)
            .map(|v| v.name.clone())
            .unwrap_or_default();
        self.store.snapshot(
            resume,
            SnapshotReason::BeforeExport,
            Some(trf("PDF, {version}", &[("version", &version_name)])),
        )?;
        let options = self.settings().export_options();
        let name = file_name(resume, &options, &version_name, lang, &iso_date(now));
        let bytes = pdf(&layout.document, &options.pdf_options())?;
        let path = folder.join(name);
        write_file(&path, &bytes)?;
        Ok(path)
    }
}
