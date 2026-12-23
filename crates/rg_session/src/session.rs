//! One open resume: the document, undo, the open version and language, and everything the
//! editor needs derived from them.

use rg_i18n::tr;
use std::sync::Arc;

use jiff::Timestamp;
use rg_model::{FieldRef, History, LangTag, NodeId, Op, Resume, apply_all};
use rg_store::{Clock, Loaded, Revision, SnapshotId, SnapshotInfo, SnapshotReason, Store};

use crate::autosave::{Autosave, SaveStatus};
use crate::change::{Change, tooltip};
use crate::edit::{self, Context, Edit};
use crate::error::{Result, SessionError};
use crate::ids::SharedIds;
use crate::intent::Intent;
use crate::kept_states::KeptStates;
use crate::pipeline::SharedLayouter;
use crate::restore::replace_content;
use crate::views::ComputeCounts;

/// What a workspace hands to the sessions it opens.
#[derive(Clone)]
pub(crate) struct Shared {
    pub store: Arc<Store>,
    pub clock: Arc<dyn Clock>,
    pub ids: SharedIds,
    pub layouter: SharedLayouter,
    pub settings: crate::workspace::SharedSettings,
    /// The workspace's gate of writes, which a restore or a move closes.
    pub writes: Arc<crate::storage::Writes>,
}

/// The file's revision that the conflict was reported for; resolving names it again.
pub(crate) struct Conflict {
    pub revision: Revision,
}

/// An open resume. All changes to the document go through [`Session::apply`], and every one is
/// an undo step with a label. Reads of derived data (`page`, `check`, `outline` and the others)
/// are cached per document revision, version and language.
pub struct Session {
    pub(crate) shared: Shared,
    pub(crate) resume: Resume,
    /// The copy last read from or written to disk, to count what changed.
    pub(crate) base: Resume,
    pub(crate) history: History,
    pub(crate) store_revision: Revision,
    pub(crate) version: NodeId,
    pub(crate) lang: LangTag,
    pub(crate) document_revision: u64,
    pub(crate) autosave: Autosave,
    /// What the version history holds of the resume, for the states it keeps on its own.
    pub(crate) kept_states: KeptStates,
    pub(crate) conflict: Option<Conflict>,
    pub(crate) views: crate::view_cache::Views,
    pub(crate) counts: ComputeCounts,
    pub(crate) editing: Option<FieldRef>,
    /// The editor's page shows hints for empty fields; set by the interface that edits.
    pub(crate) placeholders: bool,
    /// The photo's picture, read from the asset folder.
    pub(crate) photo_images: crate::photo::PhotoImages,
}

impl Session {
    pub(crate) fn new(shared: Shared, loaded: Loaded) -> Self {
        let Loaded {
            resume, revision, ..
        } = loaded;
        // A readable file without versions shows as a version that hides nothing.
        let version = resume
            .versions
            .first()
            .map_or_else(NodeId::header, |v| v.id.clone());
        Self {
            shared,
            lang: resume.languages.primary.clone(),
            base: resume.clone(),
            kept_states: KeptStates::new(&resume),
            resume,
            history: History::new(),
            store_revision: revision,
            version,
            document_revision: 0,
            autosave: Autosave::new(),
            conflict: None,
            views: crate::view_cache::Views::default(),
            counts: ComputeCounts::default(),
            editing: None,
            placeholders: false,
            photo_images: crate::photo::PhotoImages::default(),
        }
    }

    /// The document as it is now, saved or not.
    pub fn resume(&self) -> &Resume {
        &self.resume
    }

    /// The open version.
    pub fn version(&self) -> &NodeId {
        &self.version
    }

    /// The open language.
    pub fn language(&self) -> &LangTag {
        &self.lang
    }

    /// The open language when the resume is written in more than one, so that a language
    /// can leave something out that another shows; `None` for a resume in one language.
    pub fn language_to_hide_in(&self) -> Option<&LangTag> {
        (!self.resume.languages.others.is_empty()).then_some(&self.lang)
    }

    /// Counts the changes of the document, undo and redo included.
    pub fn document_revision(&self) -> u64 {
        self.document_revision
    }

    /// How often derived views were computed so far.
    pub fn compute_counts(&self) -> ComputeCounts {
        self.counts
    }

    /// Opens another version of the resume.
    pub fn select_version(&mut self, version: &NodeId) -> Result<Change> {
        if self.resume.version(version).is_none() {
            return Err(SessionError::UnknownVersion(version.clone()));
        }
        self.version = version.clone();
        Ok(self.unchanged())
    }

    /// Switches the editing language.
    pub fn select_language(&mut self, lang: &LangTag) -> Result<Change> {
        if !self.resume.languages.contains(lang) {
            return Err(SessionError::UnknownLanguage(lang.clone()));
        }
        self.lang = lang.clone();
        Ok(self.unchanged())
    }

    /// What an action that left the document as it was reports.
    pub(crate) fn unchanged(&self) -> Change {
        Change {
            document_revision: self.document_revision,
            undo_label: self.history.undo_label().map(str::to_owned),
            ..Change::default()
        }
    }

    /// Applies an intent of the editor as one undo step. An intent that changes nothing returns
    /// a [`Change`] with the same document revision and adds no step.
    pub fn apply(&mut self, intent: Intent) -> Result<Change> {
        let now = self.shared.clock.now();
        let prepared = {
            let mut cx = Context {
                resume: &self.resume,
                version: &self.version,
                lang: &self.lang,
                ids: &mut self.shared.ids,
            };
            edit::prepare(&mut cx, intent)?
        };
        match prepared.edit {
            Some(edit) => self.commit(edit, now),
            None => Ok(self.unchanged()),
        }
    }

    pub(crate) fn commit(&mut self, edit: Edit, now: Timestamp) -> Result<Change> {
        if let Some(before) = &edit.snapshot_before {
            // Prove the group applies before anything is written to the history.
            apply_all(&mut self.resume.clone(), edit.ops.clone())?;
            let _writing = self.shared.writes.enter()?;
            self.shared
                .store
                .snapshot(&self.resume, before.reason, Some(before.detail.clone()))?;
            self.kept_states.kept(&self.resume);
        }
        self.history
            .apply_group(&mut self.resume, edit.label, edit.ops, edit.coalesce)?;
        if let Some(version) = edit.open_version {
            self.version = version;
        }
        self.document_changed(now);
        Ok(Change {
            created: edit.created,
            affected: edit.affected,
            ..self.unchanged()
        })
    }

    /// Bookkeeping after the document changed: the revision, the autosave clock, the open
    /// version and language when they vanished (undoing "New version").
    fn document_changed(&mut self, now: Timestamp) {
        self.document_revision += 1;
        self.autosave.changed(now);
        self.kept_states.changed(now);
        if self.resume.version(&self.version).is_none()
            && let Some(first) = self.resume.versions.first()
        {
            self.version = first.id.clone();
        }
        if !self.resume.languages.contains(&self.lang) {
            self.lang = self.resume.languages.primary.clone();
        }
    }

    /// Reverts the last undo step. Does nothing when there is none.
    pub fn undo(&mut self) -> Result<Change> {
        let undone = self.history.undo(&mut self.resume)?.is_some();
        Ok(self.after_history(undone))
    }

    /// Reapplies the last undone step. Does nothing when there is none.
    pub fn redo(&mut self) -> Result<Change> {
        let redone = self.history.redo(&mut self.resume)?.is_some();
        Ok(self.after_history(redone))
    }

    /// What undo or redo did; `stepped` is whether there was a step to take.
    fn after_history(&mut self, stepped: bool) -> Change {
        if stepped {
            let now = self.shared.clock.now();
            self.document_changed(now);
        }
        self.unchanged()
    }

    /// Whether there is a step to undo.
    pub fn can_undo(&self) -> bool {
        self.history.undo_label().is_some()
    }

    /// Whether there is a step to redo.
    pub fn can_redo(&self) -> bool {
        self.history.redo_label().is_some()
    }

    /// The label of the step undo would revert: "Move section".
    pub fn undo_label(&self) -> Option<&str> {
        self.history.undo_label()
    }

    /// The label of the step redo would reapply.
    pub fn redo_label(&self) -> Option<&str> {
        self.history.redo_label()
    }

    /// The undo button's tooltip: "Undo move section", or "Undo" with nothing to undo.
    pub fn undo_tooltip(&self) -> String {
        self.undo_label().map_or_else(
            || tr("Undo").into_owned(),
            |label| tooltip(&tr("Undo {action}"), label),
        )
    }

    /// The redo button's tooltip: "Redo move section", or "Redo" with nothing to redo.
    pub fn redo_tooltip(&self) -> String {
        self.redo_label().map_or_else(
            || tr("Redo").into_owned(),
            |label| tooltip(&tr("Redo {action}"), label),
        )
    }

    /// The save status the status bar shows.
    pub fn save_status(&self) -> SaveStatus {
        self.autosave.status()
    }

    /// Keeps the current state in the history, marked by hand ("Saved · Marked with ⌘S").
    pub fn mark_state(&mut self) -> Result<SnapshotId> {
        let _writing = self.shared.writes.enter()?;
        let id = self
            .shared
            .store
            .snapshot(&self.resume, SnapshotReason::Marked, None)?;
        self.kept_states.kept(&self.resume);
        Ok(id)
    }

    /// The saved states of this resume, newest first.
    pub fn history(&self) -> Result<Vec<SnapshotInfo>> {
        Ok(self.shared.store.history(&self.resume.id)?)
    }

    /// Goes back to a saved state as one undo step. The current state is kept in the history
    /// first ("Before restoring a state"), so the restore can be undone here and later.
    pub fn restore(&mut self, snapshot: &SnapshotId) -> Result<Change> {
        let target = self.shared.store.read_snapshot(&self.resume.id, snapshot)?;
        if target.id != self.resume.id {
            return Err(SessionError::RestoreMismatch);
        }
        let ops = replace_content(&self.resume, &target);
        // Prove the restore before anything is written to the history.
        let mut trial = self.resume.clone();
        apply_all(&mut trial, ops.clone())?;
        let writing = self.shared.writes.enter()?;
        self.shared
            .store
            .snapshot(&self.resume, SnapshotReason::BeforeRestore, None)?;
        drop(writing);
        self.kept_states.kept(&self.resume);
        let now = self.shared.clock.now();
        self.commit(Edit::new(tr("Restore state"), ops), now)
    }

    /// Applies ops outside the intents, as one undo step. For tools that build ops themselves.
    pub(crate) fn apply_ops(&mut self, label: &str, ops: Vec<Op>) -> Result<Change> {
        let now = self.shared.clock.now();
        self.commit(Edit::new(label, ops), now)
    }
}
