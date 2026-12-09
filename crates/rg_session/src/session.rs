//! One open resume: the document, undo, the open version and language, and everything the
//! editor needs derived from them.

use rg_i18n::{tr, trf};
use std::sync::Arc;

use jiff::Timestamp;
use rg_model::{FieldRef, History, Issue, LangTag, NodeId, Op, Resume, apply_all};
use rg_store::{Clock, Loaded, Revision, SnapshotId, SnapshotInfo, SnapshotReason, Store};

use crate::autosave::{Autosave, SaveStatus};
use crate::change::{Change, tooltip};
use crate::edit::{self, Context, Draft, DraftChange, Edit};
use crate::error::{Result, SessionError};
use crate::ids::SharedIds;
use crate::intent::Intent;
use crate::pipeline::SharedLayouter;
use crate::restore::replace_content;
use crate::time::today;
use crate::views::ComputeCounts;

/// What a workspace hands to the sessions it opens.
#[derive(Clone)]
pub(crate) struct Shared {
    pub store: Arc<Store>,
    pub clock: Arc<dyn Clock>,
    pub ids: SharedIds,
    pub layouter: SharedLayouter,
    pub settings: crate::workspace::SharedSettings,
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
    pub(crate) file: String,
    pub(crate) issues: Vec<Issue>,
    pub(crate) version: NodeId,
    pub(crate) lang: LangTag,
    pub(crate) document_revision: u64,
    pub(crate) autosave: Autosave,
    pub(crate) drafts: Vec<Draft>,
    pub(crate) conflict: Option<Conflict>,
    pub(crate) views: crate::view_cache::Views,
    pub(crate) counts: ComputeCounts,
    pub(crate) editing: Option<FieldRef>,
    /// The editor's page shows hints for empty fields; set by the interface that edits.
    pub(crate) placeholders: bool,
}

impl Session {
    pub(crate) fn new(shared: Shared, loaded: Loaded) -> Self {
        let Loaded {
            resume,
            revision,
            file,
            issues,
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
            resume,
            history: History::new(),
            store_revision: revision,
            file,
            issues,
            version,
            document_revision: 0,
            autosave: Autosave::new(),
            drafts: Vec::new(),
            conflict: None,
            views: crate::view_cache::Views::default(),
            counts: ComputeCounts::default(),
            editing: None,
            placeholders: false,
        }
    }

    /// The document as it is now, saved or not.
    pub fn resume(&self) -> &Resume {
        &self.resume
    }

    /// The file name inside the data folder.
    pub fn file(&self) -> &str {
        &self.file
    }

    /// Minor problems found when the file was read; the file is usable and the user can fix them.
    pub fn issues(&self) -> &[Issue] {
        &self.issues
    }

    /// The open version.
    pub fn version(&self) -> &NodeId {
        &self.version
    }

    /// The open language.
    pub fn language(&self) -> &LangTag {
        &self.lang
    }

    /// Counts the changes of the document, undo and redo included.
    pub fn document_revision(&self) -> u64 {
        self.document_revision
    }

    /// The revision of the file this session last read or wrote.
    pub fn store_revision(&self) -> Revision {
        self.store_revision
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
        let moved = self.version != *version;
        self.version = version.clone();
        Ok(self.selection_change(moved))
    }

    /// Switches the editing language.
    pub fn select_language(&mut self, lang: &LangTag) -> Result<Change> {
        if !self.resume.languages.contains(lang) {
            return Err(SessionError::UnknownLanguage(lang.clone()));
        }
        let moved = self.lang != *lang;
        self.lang = lang.clone();
        Ok(self.selection_change(moved))
    }

    fn selection_change(&self, moved: bool) -> Change {
        Change {
            selection_changed: moved,
            layout_invalidated: moved,
            check_invalidated: moved,
            ..self.base_change(false, None)
        }
    }

    fn base_change(&self, document_changed: bool, label: Option<String>) -> Change {
        Change {
            document_revision: self.document_revision,
            document_changed,
            label,
            undo_label: self.history.undo_label().map(str::to_owned),
            redo_label: self.history.redo_label().map(str::to_owned),
            ..Change::default()
        }
    }

    /// Applies an intent of the editor as one undo step. An intent that changes nothing returns
    /// a [`Change`] with `document_changed` false and adds no step.
    pub fn apply(&mut self, intent: Intent) -> Result<Change> {
        let now = self.shared.clock.now();
        let prepared = {
            let mut cx = Context {
                resume: &self.resume,
                version: &self.version,
                lang: &self.lang,
                today: today(now),
                ids: &mut self.shared.ids,
            };
            edit::prepare(&mut cx, intent)?
        };
        self.update_drafts(prepared.draft);
        match prepared.edit {
            Some(edit) => self.commit(edit, now),
            None => Ok(self.base_change(false, None)),
        }
    }

    fn update_drafts(&mut self, change: DraftChange) {
        match change {
            DraftChange::Keep => {}
            DraftChange::Set(draft) => {
                self.drafts
                    .retain(|d| !(d.node == draft.node && d.field == draft.field));
                self.drafts.push(draft);
            }
            DraftChange::Clear(node, field) => {
                self.drafts
                    .retain(|d| !(d.node == node && d.field == field));
            }
        }
    }

    fn commit(&mut self, edit: Edit, now: Timestamp) -> Result<Change> {
        if let Some(before) = &edit.snapshot_before {
            // Prove the group applies before anything is written to the history.
            apply_all(&mut self.resume.clone(), edit.ops.clone())?;
            self.shared
                .store
                .snapshot(&self.resume, before.reason, Some(before.detail.clone()))?;
        }
        let touches = Touches::of(&edit.ops);
        self.history.apply_group(
            &mut self.resume,
            edit.label.clone(),
            edit.ops,
            edit.coalesce,
        )?;
        let mut selection_changed = false;
        if let Some(version) = edit.open_version {
            selection_changed = self.version != version;
            self.version = version;
        }
        selection_changed |= self.document_changed(now);
        Ok(Change {
            selection_changed,
            layout_invalidated: touches.layout || selection_changed,
            check_invalidated: touches.check || selection_changed,
            created: edit.created,
            affected: edit.affected,
            ..self.base_change(true, Some(edit.label))
        })
    }

    /// Bookkeeping after the document changed: the revision, the autosave clock, the open
    /// version and language when they vanished (undoing "New version"), drafts of nodes that
    /// are gone. Returns whether the open version or language changed.
    fn document_changed(&mut self, now: Timestamp) -> bool {
        self.document_revision += 1;
        self.autosave.changed(now);
        let mut moved = false;
        if self.resume.version(&self.version).is_none()
            && let Some(first) = self.resume.versions.first()
        {
            self.version = first.id.clone();
            moved = true;
        }
        if !self.resume.languages.contains(&self.lang) {
            self.lang = self.resume.languages.primary.clone();
            moved = true;
        }
        let known: std::collections::HashSet<NodeId> =
            self.resume.nodes().into_iter().map(|(id, _)| id).collect();
        self.drafts.retain(|d| known.contains(&d.node));
        moved
    }

    /// Reverts the last undo step. Does nothing when there is none.
    pub fn undo(&mut self) -> Result<Change> {
        let label = self.history.undo(&mut self.resume)?;
        Ok(self.after_history(label))
    }

    /// Reapplies the last undone step. Does nothing when there is none.
    pub fn redo(&mut self) -> Result<Change> {
        let label = self.history.redo(&mut self.resume)?;
        Ok(self.after_history(label))
    }

    fn after_history(&mut self, label: Option<String>) -> Change {
        let Some(label) = label else {
            return self.base_change(false, None);
        };
        let now = self.shared.clock.now();
        let selection_changed = self.document_changed(now);
        Change {
            selection_changed,
            layout_invalidated: true,
            check_invalidated: true,
            ..self.base_change(true, Some(label))
        }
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

    /// Values that cannot be stored yet, such as a date that is not a date. They live outside
    /// the document until the field holds a valid value; while there are any the save status
    /// is "Unsaved changes".
    pub fn drafts(&self) -> &[Draft] {
        &self.drafts
    }

    /// The save status for `now`.
    pub fn save_status(&self, now: Timestamp) -> SaveStatus {
        self.autosave.status(now, !self.drafts.is_empty())
    }

    /// ⌘S: keeps the current state in the history as "Saved · Marked with ⌘S".
    pub fn mark_state(&self) -> Result<SnapshotId> {
        Ok(self.shared.store.snapshot(
            &self.resume,
            SnapshotReason::Marked,
            Some(trf("Marked with {shortcut}", &[("shortcut", &"\u{2318}S")])),
        )?)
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
        self.shared
            .store
            .snapshot(&self.resume, SnapshotReason::BeforeRestore, None)?;
        let now = self.shared.clock.now();
        self.commit(Edit::new(tr("Restore state"), ops), now)
    }

    /// Applies ops outside the intents, as one undo step. For tools that build ops themselves.
    pub fn apply_ops(&mut self, label: &str, ops: Vec<Op>) -> Result<Change> {
        let now = self.shared.clock.now();
        self.commit(Edit::new(label, ops), now)
    }
}

/// Which derived data an edit can change.
struct Touches {
    layout: bool,
    check: bool,
}

impl Touches {
    fn of(ops: &[Op]) -> Self {
        let mut touches = Self {
            layout: false,
            check: false,
        };
        for op in ops {
            touches.add(op);
        }
        touches
    }

    fn add(&mut self, op: &Op) {
        use rg_model::NodeValue;
        match op {
            Op::SetValue {
                value: NodeValue::ResumeName(_) | NodeValue::ExportedLanguages(_),
                ..
            } => {}
            Op::SetVersion { patch, .. } => {
                self.check = true;
                self.layout |= patch.theme.is_some()
                    || patch.accent.is_some()
                    || patch.page.is_some()
                    || patch.density.is_some()
                    || patch.font.is_some()
                    || patch.fit_to_one_page.is_some()
                    || patch.photo_visible.is_some();
            }
            Op::Sequence { ops } => ops.iter().for_each(|op| self.add(op)),
            _ => {
                self.layout = true;
                self.check = true;
            }
        }
    }
}
