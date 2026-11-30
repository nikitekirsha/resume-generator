//! One open resume.

use std::sync::{Mutex, MutexGuard};

use std::path::Path;

use rg_model::{FieldRef, LangTag};
use rg_session::{Clock, ExportOptions, Intent, Session, SystemClock, TextTarget};

use super::error::BridgeError;
use super::inspector::{
    CheckReportView, DesignPatchView, DesignView, ExportedPdfView, IncludedTreeView,
    KeywordMatchView, LanguagesView, UntranslatedView, design_of, languages_of,
};
use super::views::{
    ChangeView, CheckSummary, FlushOutcome, OutlineView, PageSnapshot, SaveStatusView,
    StatusBarView, count, number, parse_id,
};

/// An open resume. Calls on one session run one at a time.
#[flutter_rust_bridge::frb(opaque)]
pub struct ResumeSession {
    inner: Mutex<Session>,
}

impl ResumeSession {
    pub(crate) fn new(session: Session) -> Self {
        Self {
            inner: Mutex::new(session),
        }
    }

    fn lock(&self) -> Result<MutexGuard<'_, Session>, BridgeError> {
        self.inner
            .lock()
            .map_err(|_| BridgeError::session_poisoned())
    }

    fn apply(&self, intent: Intent) -> Result<ChangeView, BridgeError> {
        Ok(self.lock()?.apply(intent)?.into())
    }

    /// The laid-out document of the open version with the facts about it.
    pub fn page(&self) -> Result<PageSnapshot, BridgeError> {
        let mut session = self.lock()?;
        let document_revision = number(session.document_revision());
        let layout = session.page();
        let scene_json = serde_json::to_string(&layout.document)
            .map_err(|error| BridgeError::core(error.to_string()))?;
        Ok(PageSnapshot {
            scene_json,
            pages: count(layout.report.pages),
            words: count(layout.report.words),
            fit: layout.report.fit,
            overflowing_fields: count(layout.report.overflowing_fields.len()),
            document_revision,
        })
    }

    /// The outline: contacts, sections and versions with their scores.
    pub fn outline(&self) -> Result<OutlineView, BridgeError> {
        Ok(self.lock()?.outline().into())
    }

    /// The status bar: save status, pages, words and screening score.
    pub fn status_bar(&self) -> Result<StatusBarView, BridgeError> {
        let mut session = self.lock()?;
        Ok(session.status_bar(SystemClock.now()).into())
    }

    /// The screening check of the open version in numbers.
    pub fn check_summary(&self) -> Result<CheckSummary, BridgeError> {
        let mut session = self.lock()?;
        let report = session.check();
        Ok(CheckSummary {
            score: report.score,
            ready: report.ready,
            errors: count(report.errors.len()),
            hints: count(report.hints.len()),
            passes: count(report.passes.len()),
        })
    }

    /// The screening check of the open version with its findings.
    pub fn check_report(&self) -> Result<CheckReportView, BridgeError> {
        let mut session = self.lock()?;
        Ok(CheckReportView::from(session.check()))
    }

    /// The design of the open version.
    pub fn design(&self) -> Result<DesignView, BridgeError> {
        Ok(design_of(&*self.lock()?))
    }

    /// Changes the design of the open version; the page is laid out again.
    pub fn set_design(&self, patch: DesignPatchView) -> Result<ChangeView, BridgeError> {
        self.apply(Intent::SetDesign(patch.into_patch()))
    }

    /// The languages of the resume and the open one.
    pub fn languages(&self) -> Result<LanguagesView, BridgeError> {
        Ok(languages_of(&*self.lock()?))
    }

    /// Switches the editing language.
    pub fn select_language(&self, language: String) -> Result<ChangeView, BridgeError> {
        let tag = LangTag::parse(&language)?;
        Ok(self.lock()?.select_language(&tag)?.into())
    }

    /// The texts the open language lacks; `None` for the main language and when nothing is missing.
    pub fn untranslated(&self) -> Result<Option<UntranslatedView>, BridgeError> {
        Ok(self.lock()?.untranslated().map(|missing| UntranslatedView {
            language: missing.language.as_str().to_owned(),
            count: count(missing.fields.len()),
        }))
    }

    /// The "Included in" tree of the open version, flattened.
    pub fn included_tree(&self) -> Result<IncludedTreeView, BridgeError> {
        Ok(self.lock()?.included_tree().into())
    }

    /// The job post of the open version; empty when there is none.
    pub fn job_text(&self) -> Result<String, BridgeError> {
        let session = self.lock()?;
        Ok(session
            .resume()
            .version(session.version())
            .and_then(|version| version.job.as_ref())
            .map(|job| job.text.clone())
            .unwrap_or_default())
    }

    /// Sets the job post of the open version; an empty text removes it. Typing is one undo step.
    pub fn set_job_text(&self, text: String) -> Result<ChangeView, BridgeError> {
        self.apply(Intent::SetJobText { text })
    }

    /// How the open version matches its job post; `None` when it has none.
    pub fn keyword_match(&self) -> Result<Option<KeywordMatchView>, BridgeError> {
        let mut session = self.lock()?;
        Ok(session.keyword_match().map(KeywordMatchView::from))
    }

    /// Writes the PDF of the open version into `folder` under the name the export template
    /// gives it. Fails with kind `NotReady` while the screening check has errors.
    pub fn export_pdf(&self, folder: String) -> Result<ExportedPdfView, BridgeError> {
        let options = ExportOptions::default();
        let mut session = self.lock()?;
        let file_name = session.pdf_file_name(&options);
        let path = Path::new(&folder).join(&file_name);
        session.export_pdf_to(&path, &options)?;
        Ok(ExportedPdfView {
            file_name,
            path: path.display().to_string(),
        })
    }

    /// Opens another version of the resume.
    pub fn select_version(&self, version_id: String) -> Result<ChangeView, BridgeError> {
        let version = parse_id(&version_id)?;
        Ok(self.lock()?.select_version(&version)?.into())
    }

    /// Sets a text shared by every version. `field` is a field reference as written in the
    /// scene's text sources (`<node id>.<field>`); typing in one field is one undo step.
    pub fn set_shared_text(&self, field: String, value: String) -> Result<ChangeView, BridgeError> {
        let field: FieldRef = field.parse()?;
        self.apply(Intent::SetText {
            field,
            value,
            target: TextTarget::Shared,
        })
    }

    /// Shows or hides a node in the open version.
    pub fn set_included(&self, node_id: String, included: bool) -> Result<ChangeView, BridgeError> {
        self.apply(Intent::SetIncluded {
            node: parse_id(&node_id)?,
            included,
        })
    }

    /// Moves a node one place up.
    pub fn move_up(&self, node_id: String) -> Result<ChangeView, BridgeError> {
        self.apply(Intent::MoveUp {
            node: parse_id(&node_id)?,
        })
    }

    /// Moves a node one place down.
    pub fn move_down(&self, node_id: String) -> Result<ChangeView, BridgeError> {
        self.apply(Intent::MoveDown {
            node: parse_id(&node_id)?,
        })
    }

    /// Reverts the last undo step.
    pub fn undo(&self) -> Result<ChangeView, BridgeError> {
        Ok(self.lock()?.undo()?.into())
    }

    /// Reapplies the last undone step.
    pub fn redo(&self) -> Result<ChangeView, BridgeError> {
        Ok(self.lock()?.redo()?.into())
    }

    /// Saves when the autosave policy says so. The app calls it about every 100 ms.
    pub fn flush_if_due(&self) -> Result<FlushOutcome, BridgeError> {
        Ok(self.lock()?.flush_if_due(SystemClock.now()).into())
    }

    /// The save status as the status bar shows it.
    pub fn save_status(&self) -> Result<SaveStatusView, BridgeError> {
        Ok(self.lock()?.save_status(SystemClock.now()).into())
    }
}

#[cfg(test)]
mod tests {
    use super::super::error::BridgeErrorKind;
    use rg_model::{FieldKind, NodeId};

    use super::super::inspector::{AccentView, PageSizeView};
    use super::super::library::Library;
    use super::super::views::SaveState;
    use super::*;

    struct Fixture {
        folder: tempfile::TempDir,
        library: Library,
        session: ResumeSession,
    }

    fn fixture() -> Fixture {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let library = Library::open(folder.path().display().to_string()).expect("opens");
        let id = library
            .workspace
            .create_from_draft(rg_model::fixtures::alex_morgan())
            .expect("the sample is valid");
        let session = library.open_session(id.to_string()).expect("opens");
        Fixture {
            folder,
            library,
            session,
        }
    }

    fn section_ids(session: &ResumeSession) -> Vec<String> {
        session
            .outline()
            .expect("outline")
            .sections
            .into_iter()
            .map(|row| row.id)
            .collect()
    }

    #[test]
    fn the_page_is_scene_json_the_painter_can_read() {
        let page = fixture().session.page().expect("page");
        let scene: serde_json::Value = serde_json::from_str(&page.scene_json).expect("JSON");
        assert_eq!(
            scene["pages"].as_array().map(Vec::len),
            Some(page.pages as usize)
        );
        assert!(page.words > 0);
        assert!(page.scene_json.contains("Alex Morgan"));
    }

    #[test]
    fn the_status_bar_and_the_check_agree_on_the_score() {
        let fixture = fixture();
        let bar = fixture.session.status_bar().expect("status bar");
        let check = fixture.session.check_summary().expect("check");
        assert_eq!(bar.screening_score, check.score);
        assert_eq!(bar.save.state, SaveState::Saved);
        assert!(bar.pages >= 1);
    }

    #[test]
    fn moving_a_section_down_is_undone_and_redone_with_its_label() {
        let fixture = fixture();
        let before = section_ids(&fixture.session);
        let moved = fixture.session.move_down(before[0].clone()).expect("moves");
        assert!(moved.document_changed);
        assert_eq!(moved.undo_label.as_deref(), Some("Move section"));
        assert_ne!(section_ids(&fixture.session), before);

        let undone = fixture.session.undo().expect("undoes");
        assert_eq!(undone.redo_label.as_deref(), Some("Move section"));
        assert_eq!(section_ids(&fixture.session), before);

        fixture.session.redo().expect("redoes");
        assert_ne!(section_ids(&fixture.session), before);
    }

    #[test]
    fn hiding_a_section_marks_it_hidden_in_the_outline() {
        let fixture = fixture();
        let id = section_ids(&fixture.session)[0].clone();
        fixture
            .session
            .set_included(id.clone(), false)
            .expect("hides");
        let outline = fixture.session.outline().expect("outline");
        assert!(
            outline
                .sections
                .iter()
                .any(|row| row.id == id && row.hidden)
        );
    }

    #[test]
    fn shared_text_reaches_the_page_and_is_saved_by_the_timer() {
        let fixture = fixture();
        let field = FieldRef::new(NodeId::header(), FieldKind::Name).to_string();
        let change = fixture
            .session
            .set_shared_text(field, "Alexandra Morgan".to_owned())
            .expect("sets the name");
        assert!(change.document_changed);
        assert!(
            fixture
                .session
                .page()
                .expect("page")
                .scene_json
                .contains("Alexandra")
        );
        std::thread::sleep(std::time::Duration::from_millis(1100));
        assert_eq!(
            fixture.session.flush_if_due().expect("flushes"),
            FlushOutcome::Saved
        );
        assert_eq!(
            fixture.session.save_status().expect("status").state,
            SaveState::Saved
        );
        assert_eq!(
            fixture.session.flush_if_due().expect("flushes"),
            FlushOutcome::NotDue
        );
    }

    #[test]
    fn selecting_another_version_changes_the_open_row() {
        let fixture = fixture();
        let versions = fixture.session.outline().expect("outline").versions;
        let other = versions.iter().find(|row| !row.open).expect("two versions");
        let change = fixture
            .session
            .select_version(other.id.clone())
            .expect("selects");
        assert!(change.selection_changed);
        let open: Vec<String> = fixture
            .session
            .outline()
            .expect("outline")
            .versions
            .into_iter()
            .filter(|row| row.open)
            .map(|row| row.id)
            .collect();
        assert_eq!(open, vec![other.id.clone()]);
    }

    #[test]
    fn a_design_change_changes_the_page_and_is_read_back() {
        let fixture = fixture();
        let before = fixture.session.page().expect("page");
        let design = fixture.session.design().expect("design");
        assert_eq!(design.page, PageSizeView::A4);
        let change = fixture
            .session
            .set_design(DesignPatchView {
                page: Some(PageSizeView::UsLetter),
                theme_id: Some("classic".to_owned()),
                accent: Some(AccentView::Teal),
                ..DesignPatchView::default()
            })
            .expect("changes the design");
        assert!(change.document_changed);
        assert_eq!(change.undo_label.as_deref(), Some("Change design"));
        let after = fixture.session.design().expect("design");
        assert_eq!(after.page, PageSizeView::UsLetter);
        assert_eq!(after.theme_id.as_deref(), Some("classic"));
        assert_eq!(after.accent, AccentView::Teal);
        assert_ne!(
            before.scene_json,
            fixture.session.page().expect("page").scene_json
        );
    }

    #[test]
    fn the_languages_of_the_resume_are_listed_with_the_open_one() {
        let fixture = fixture();
        let languages = fixture.session.languages().expect("languages");
        assert_eq!(languages.current, languages.primary);
        assert!(languages.all.contains(&languages.primary));
        let unknown = fixture.session.select_language("xx".to_owned());
        assert!(unknown.is_err());
    }

    #[test]
    fn the_included_tree_follows_the_eye_of_a_section() {
        let fixture = fixture();
        let before = fixture.session.included_tree().expect("tree");
        assert!(before.total > 0 && before.shown <= before.total);
        let id = before
            .nodes
            .iter()
            .find(|node| node.depth == 0 && node.ticked)
            .expect("a section the version shows")
            .id
            .clone();
        fixture
            .session
            .set_included(id.clone(), false)
            .expect("hides");
        let after = fixture.session.included_tree().expect("tree");
        assert!(after.shown < before.shown);
        let row = after.nodes.iter().find(|node| node.id == id).expect("row");
        assert!(!row.ticked && row.depth == 0);
    }

    #[test]
    fn a_job_post_is_stored_and_matched_against_the_version() {
        let fixture = fixture();
        assert_eq!(fixture.session.job_text().expect("job"), "");
        assert_eq!(fixture.session.keyword_match().expect("match"), None);
        let change = fixture
            .session
            .set_job_text("Data Engineer. You will use Python, Spark and Kafka.".to_owned())
            .expect("sets the job");
        assert!(change.document_changed);
        assert!(fixture.session.job_text().expect("job").contains("Kafka"));
        let found = fixture
            .session
            .keyword_match()
            .expect("match")
            .expect("a match for a job post");
        assert!(found.total >= found.matched && found.total > 0);
    }

    #[test]
    fn the_check_report_lists_findings_with_the_score_of_the_status_bar() {
        let fixture = fixture();
        let report = fixture.session.check_report().expect("check");
        let bar = fixture.session.status_bar().expect("status");
        assert_eq!(report.score, bar.screening_score);
        assert!(report.ready && report.errors.is_empty());
        assert!(report.passes.len() > 1);
    }

    #[test]
    fn a_pdf_is_written_into_thefolder_under_the_template_name() {
        let fixture = fixture();
        let exports = fixture.folder.path().join("exports");
        let exported = fixture
            .session
            .export_pdf(exports.display().to_string())
            .expect("exports");
        assert!(
            Path::new(&exported.file_name)
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"))
        );
        let bytes = std::fs::read(&exported.path).expect("the file exists");
        assert!(bytes.starts_with(b"%PDF"));
    }

    #[test]
    fn a_pdf_is_refused_while_the_check_has_errors() {
        let fixture = fixture();
        let field = FieldRef::new(NodeId::header(), FieldKind::Name).to_string();
        fixture
            .session
            .set_shared_text(field, String::new())
            .expect("clears the name");
        let exports = fixture.folder.path().join("exports");
        let refused = fixture.session.export_pdf(exports.display().to_string());
        assert!(matches!(
            refused,
            Err(BridgeError {
                kind: BridgeErrorKind::NotReady,
                ..
            })
        ));
        assert!(!exports.exists());
    }

    #[test]
    fn a_malformed_field_reference_is_an_invalid_argument() {
        let fixture = fixture();
        let result = fixture
            .session
            .set_shared_text("no dot here".to_owned(), String::new());
        assert!(matches!(
            result,
            Err(BridgeError {
                kind: BridgeErrorKind::InvalidArgument,
                ..
            })
        ));
        drop(fixture.library);
    }
}
