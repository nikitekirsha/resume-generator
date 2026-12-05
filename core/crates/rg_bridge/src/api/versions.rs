//! Versions, languages and the history of one open resume.

use std::collections::BTreeSet;

use rg_model::LangTag;
use rg_session::{DiffSummary, Intent, SnapshotInfo, SnapshotReason, VersionStart};

use super::error::BridgeError;
use super::session::ResumeSession;
use super::views::{ChangeView, count, parse_id};

/// What a new version starts from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionStartView {
    /// Everything ticked.
    Everything,
    /// The same entries, own texts and design as another version.
    Like,
    /// Nothing ticked.
    Blank,
}

/// A language of the resume as the languages dialog and the title bar menu list it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanguageRowView {
    /// The BCP 47 tag, for example `de`.
    pub tag: String,
    /// Whether it is the main language, which holds the original texts.
    pub primary: bool,
    /// Whether "Export all versions" includes it.
    pub exported: bool,
    /// How many texts of the open version it lacks; 0 for the main language.
    pub untranslated: u32,
}

/// A text the open language lacks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UntranslatedTextView {
    /// The field to translate, as `<node id>.<field>`.
    pub field: String,
    /// The text that prints in its place, in the main language.
    pub text: String,
}

/// Why a state was kept in the history.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapshotReasonView {
    /// Before an export.
    BeforeExport,
    /// Changes proposed by an agent were accepted.
    AgentChanges,
    /// The user marked it with the save shortcut.
    Marked,
    /// Before an earlier state was restored.
    BeforeRestore,
    /// The losing copy of a conflict.
    ChangedElsewhere,
}

impl From<SnapshotReason> for SnapshotReasonView {
    fn from(reason: SnapshotReason) -> Self {
        match reason {
            SnapshotReason::BeforeExport => Self::BeforeExport,
            SnapshotReason::AgentChanges => Self::AgentChanges,
            SnapshotReason::Marked => Self::Marked,
            SnapshotReason::BeforeRestore => Self::BeforeRestore,
            SnapshotReason::ChangedElsewhere => Self::ChangedElsewhere,
        }
    }
}

/// A saved state in the history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotView {
    /// Names the state for previews and restores.
    pub id: String,
    /// Why it was kept.
    pub reason: SnapshotReasonView,
    /// The line after the reason: "PDF, Senior".
    pub detail: Option<String>,
    /// When it was kept, in milliseconds since the Unix epoch (UTC).
    pub created_ms: i64,
}

impl From<SnapshotInfo> for SnapshotView {
    fn from(info: SnapshotInfo) -> Self {
        Self {
            id: info.id.to_string(),
            reason: info.reason.into(),
            detail: info.detail,
            created_ms: info.created.as_millisecond(),
        }
    }
}

/// What differs between a saved state and the document now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiffSummaryView {
    /// Bullets added, removed or reworded.
    pub bullets: u32,
    /// Entries added, removed or changed.
    pub entries: u32,
    /// Skills and skill groups added, removed or renamed.
    pub skills: u32,
    /// Sections added, removed or retitled.
    pub sections: u32,
    /// Other texts: name, headline, contacts, keywords, list items.
    pub texts: u32,
    /// Versions added, removed or changed.
    pub versions: u32,
    /// Languages added or removed.
    pub languages: u32,
}

impl From<DiffSummary> for DiffSummaryView {
    fn from(summary: DiffSummary) -> Self {
        Self {
            bullets: count(summary.bullets),
            entries: count(summary.entries),
            skills: count(summary.skills),
            sections: count(summary.sections),
            texts: count(summary.texts),
            versions: count(summary.versions),
            languages: count(summary.languages),
        }
    }
}

/// The first page of a saved state and what differs from now.
#[derive(Debug, Clone, PartialEq)]
pub struct StatePreviewView {
    /// An `rg_scene` document with the first page only, in the format `rg_page` reads.
    pub scene_json: String,
    /// What differs from the document now.
    pub differs: DiffSummaryView,
}

impl ResumeSession {
    /// Adds a version and opens it. `like` names the version to copy when `start` is `Like`;
    /// `job_text` is the job post, if any.
    pub fn create_version(
        &self,
        name: String,
        start: VersionStartView,
        like: Option<String>,
        job_text: Option<String>,
    ) -> Result<ChangeView, BridgeError> {
        let start = match (start, like) {
            (VersionStartView::Everything, _) => VersionStart::Everything,
            (VersionStartView::Blank, _) => VersionStart::Blank,
            (VersionStartView::Like, Some(source)) => VersionStart::Like(parse_id(&source)?),
            (VersionStartView::Like, None) => {
                return Err(BridgeError::invalid_argument(
                    "a version to copy is needed".to_owned(),
                ));
            }
        };
        self.apply(Intent::CreateVersion {
            name,
            start,
            job_text,
        })
    }

    /// Copies a version and opens the copy.
    pub fn duplicate_version(&self, version_id: String) -> Result<ChangeView, BridgeError> {
        self.apply(Intent::DuplicateVersion {
            version: parse_id(&version_id)?,
        })
    }

    /// Deletes a version; fails for the last one.
    pub fn remove_version(&self, version_id: String) -> Result<ChangeView, BridgeError> {
        self.apply(Intent::RemoveVersion {
            version: parse_id(&version_id)?,
        })
    }

    /// Moves a version in front of `before`, another version, or to the end of the list.
    pub fn move_version_before(
        &self,
        version_id: String,
        before: Option<String>,
    ) -> Result<ChangeView, BridgeError> {
        self.apply(Intent::MoveVersion {
            version: parse_id(&version_id)?,
            before: before.as_deref().map(parse_id).transpose()?,
        })
    }

    /// Renames a version.
    pub fn rename_version(
        &self,
        version_id: String,
        name: String,
    ) -> Result<ChangeView, BridgeError> {
        self.apply(Intent::RenameVersion {
            version: parse_id(&version_id)?,
            name,
        })
    }

    /// Renames the open resume; the name shows in the library and the title bar.
    pub fn rename_resume(&self, name: String) -> Result<ChangeView, BridgeError> {
        self.apply(Intent::RenameResume { name })
    }

    /// The languages of the resume with their status in the open version.
    pub fn language_rows(&self) -> Result<Vec<LanguageRowView>, BridgeError> {
        Ok(self
            .lock()?
            .language_statuses()
            .into_iter()
            .map(|status| LanguageRowView {
                tag: status.lang.as_str().to_owned(),
                primary: status.primary,
                exported: status.exported,
                untranslated: count(status.untranslated),
            })
            .collect())
    }

    /// Adds a language, a separate translation of the same resume.
    pub fn add_language(&self, language: String) -> Result<ChangeView, BridgeError> {
        self.apply(Intent::AddLanguage {
            lang: LangTag::parse(&language)?,
        })
    }

    /// Removes a language and everything written in it.
    pub fn remove_language(&self, language: String) -> Result<ChangeView, BridgeError> {
        self.apply(Intent::RemoveLanguage {
            lang: LangTag::parse(&language)?,
        })
    }

    /// Chooses the languages "Export all versions" includes.
    pub fn set_exported_languages(
        &self,
        languages: Vec<String>,
    ) -> Result<ChangeView, BridgeError> {
        let languages = languages
            .iter()
            .map(|tag| LangTag::parse(tag))
            .collect::<Result<BTreeSet<_>, _>>()?;
        self.apply(Intent::SetExportedLanguages { languages })
    }

    /// The texts the open language lacks, in reading order.
    pub fn untranslated_texts(&self) -> Result<Vec<UntranslatedTextView>, BridgeError> {
        Ok(self
            .lock()?
            .untranslated_texts()
            .into_iter()
            .map(|missing| UntranslatedTextView {
                field: missing.field.to_string(),
                text: missing.text,
            })
            .collect())
    }

    /// Keeps the current state in the history as "Saved · Marked with ⌘S".
    pub fn mark_state(&self) -> Result<(), BridgeError> {
        self.lock()?.mark_state()?;
        Ok(())
    }

    /// The saved states of the resume, newest first.
    pub fn history(&self) -> Result<Vec<SnapshotView>, BridgeError> {
        Ok(self
            .lock()?
            .history()?
            .into_iter()
            .map(SnapshotView::from)
            .collect())
    }

    /// The first page of a saved state and what differs from the document now.
    pub fn preview_state(&self, snapshot_id: String) -> Result<StatePreviewView, BridgeError> {
        let preview = self
            .lock()?
            .preview_state(&rg_session::SnapshotId::new(snapshot_id))?;
        let mut document = preview.layout.document;
        document.pages.truncate(1);
        let scene_json = serde_json::to_string(&document)
            .map_err(|error| BridgeError::core(error.to_string()))?;
        Ok(StatePreviewView {
            scene_json,
            differs: preview.differs.into(),
        })
    }

    /// Goes back to a saved state as one undo step; the current state is kept first.
    pub fn restore_state(&self, snapshot_id: String) -> Result<ChangeView, BridgeError> {
        Ok(self
            .lock()?
            .restore(&rg_session::SnapshotId::new(snapshot_id))?
            .into())
    }
}

#[cfg(test)]
mod tests {
    use super::super::library::Library;
    use super::*;

    struct Fixture {
        _folder: tempfile::TempDir,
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
            _folder: folder,
            session,
        }
    }

    fn version_names(session: &ResumeSession) -> Vec<String> {
        session
            .outline()
            .expect("outline")
            .versions
            .into_iter()
            .map(|row| row.name)
            .collect()
    }

    #[test]
    fn a_blank_version_is_created_opened_renamed_and_removed() {
        let fixture = fixture();
        let session = &fixture.session;
        let before = version_names(session).len();

        let created = session
            .create_version(
                "Startup 2".to_owned(),
                VersionStartView::Blank,
                None,
                Some("We need Rust".to_owned()),
            )
            .expect("creates");
        assert!(created.selection_changed);
        let outline = session.outline().expect("outline");
        let row = outline.versions.iter().find(|row| row.open).expect("open");
        assert_eq!(row.name, "Startup 2");
        assert_eq!(outline.versions.len(), before + 1);
        assert_eq!(session.job_text().expect("job"), "We need Rust");

        session
            .rename_version(row.id.clone(), "Startup 3".to_owned())
            .expect("renames");
        assert!(version_names(session).contains(&"Startup 3".to_owned()));

        session.remove_version(row.id.clone()).expect("removes");
        assert_eq!(version_names(session).len(), before);
    }

    #[test]
    fn copying_a_version_needs_the_version_to_copy() {
        let error = fixture()
            .session
            .create_version("Copy".to_owned(), VersionStartView::Like, None, None)
            .expect_err("no source");
        assert_eq!(
            error.kind,
            super::super::error::BridgeErrorKind::InvalidArgument
        );
    }

    #[test]
    fn the_last_version_cannot_be_removed_and_the_error_says_why() {
        let fixture = fixture();
        let session = &fixture.session;
        let mut rows = session.outline().expect("outline").versions;
        let last = rows.pop().expect("a version");
        for row in rows {
            session.remove_version(row.id).expect("removes");
        }
        let error = session.remove_version(last.id).expect_err("refused");
        assert!(error.message.contains("last version"), "{}", error.message);
    }

    #[test]
    fn a_new_language_lacks_texts_until_they_are_translated_and_can_be_removed() {
        let fixture = fixture();
        let session = &fixture.session;
        session.add_language("fr".to_owned()).expect("adds");
        let rows = session.language_rows().expect("rows");
        let french = rows.iter().find(|row| row.tag == "fr").expect("French");
        assert!(french.untranslated > 0 && !french.primary && !french.exported);
        assert!(rows[0].primary && rows[0].exported);

        session.select_language("fr".to_owned()).expect("selects");
        let missing = session.untranslated_texts().expect("texts");
        assert_eq!(
            missing.len(),
            usize::try_from(french.untranslated).expect("fits")
        );

        session
            .set_exported_languages(vec!["en".to_owned(), "fr".to_owned()])
            .expect("exports");
        assert!(
            session
                .language_rows()
                .expect("rows")
                .iter()
                .all(|row| row.exported || row.tag == "de")
        );

        session.remove_language("fr".to_owned()).expect("removes");
        assert!(
            session
                .language_rows()
                .expect("rows")
                .iter()
                .all(|row| row.tag != "fr")
        );
    }

    #[test]
    fn a_marked_state_is_listed_previewed_and_restored_as_one_undo_step() {
        let fixture = fixture();
        let session = &fixture.session;
        session.mark_state().expect("marks");
        let history = session.history().expect("history");
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].reason, SnapshotReasonView::Marked);
        assert_eq!(history[0].detail.as_deref(), Some("Marked with \u{2318}S"));

        session
            .rename_version(
                session
                    .outline()
                    .expect("outline")
                    .versions
                    .iter()
                    .find(|row| row.open)
                    .expect("open")
                    .id
                    .clone(),
                "Changed".to_owned(),
            )
            .expect("renames");

        let preview = session
            .preview_state(history[0].id.clone())
            .expect("previews");
        assert_eq!(preview.differs.versions, 1);
        let scene: serde_json::Value = serde_json::from_str(&preview.scene_json).expect("JSON");
        assert_eq!(scene["pages"].as_array().map(Vec::len), Some(1));

        let restored = session
            .restore_state(history[0].id.clone())
            .expect("restores");
        assert_eq!(restored.undo_label.as_deref(), Some("Restore state"));
        assert!(!version_names(session).contains(&"Changed".to_owned()));
        assert_eq!(session.history().expect("history").len(), 2);

        session.undo().expect("undoes");
        assert!(version_names(session).contains(&"Changed".to_owned()));
    }
}
