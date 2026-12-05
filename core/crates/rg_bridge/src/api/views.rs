//! Small mirrored views of the session, in the shape the interface draws them.

use rg_model::SectionKind;
use rg_session::{Change, Flush, Outline, SaveStatus, StatusBar};

use super::error::BridgeError;

/// A count as the interface reads it; saturates instead of wrapping.
pub(crate) fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// A revision or a time as a number Dart can hold on every platform.
pub(crate) fn number(n: u64) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

/// The laid-out document of the open version and the facts about it.
#[derive(Debug, Clone, PartialEq)]
pub struct PageSnapshot {
    /// The `rg_scene` document as JSON, the format `rg_page` reads: all pages.
    pub scene_json: String,
    /// Number of pages.
    pub pages: u32,
    /// Words of the content.
    pub words: u32,
    /// Whether "fit to one page" succeeded; `None` when it is off.
    pub fit: Option<bool>,
    /// How many fields have a word wider than their line.
    pub overflowing_fields: u32,
    /// The document revision the scene belongs to.
    pub document_revision: i64,
}

/// The kind of a section, which decides its icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectionKindView {
    /// Short prose about the person.
    Summary,
    /// Jobs.
    Experience,
    /// Schools and degrees.
    Education,
    /// Grouped skills.
    Skills,
    /// Spoken languages.
    Languages,
    /// Projects.
    Projects,
    /// Certifications.
    Certifications,
    /// Publications.
    Publications,
    /// Volunteering.
    Volunteering,
    /// Awards.
    Awards,
    /// A custom section of prose.
    TextBlock,
    /// A custom list of short items.
    ItemList,
}

impl From<SectionKindView> for SectionKind {
    fn from(kind: SectionKindView) -> Self {
        match kind {
            SectionKindView::Summary => Self::Summary,
            SectionKindView::Experience => Self::Experience,
            SectionKindView::Education => Self::Education,
            SectionKindView::Skills => Self::Skills,
            SectionKindView::Languages => Self::Languages,
            SectionKindView::Projects => Self::Projects,
            SectionKindView::Certifications => Self::Certifications,
            SectionKindView::Publications => Self::Publications,
            SectionKindView::Volunteering => Self::Volunteering,
            SectionKindView::Awards => Self::Awards,
            SectionKindView::TextBlock => Self::TextBlock,
            SectionKindView::ItemList => Self::ItemList,
        }
    }
}

impl From<SectionKind> for SectionKindView {
    fn from(kind: SectionKind) -> Self {
        match kind {
            SectionKind::Summary => Self::Summary,
            SectionKind::Experience => Self::Experience,
            SectionKind::Education => Self::Education,
            SectionKind::Skills => Self::Skills,
            SectionKind::Languages => Self::Languages,
            SectionKind::Projects => Self::Projects,
            SectionKind::Certifications => Self::Certifications,
            SectionKind::Publications => Self::Publications,
            SectionKind::Volunteering => Self::Volunteering,
            SectionKind::Awards => Self::Awards,
            SectionKind::TextBlock => Self::TextBlock,
            SectionKind::ItemList => Self::ItemList,
        }
    }
}

/// A section row of the outline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionRowView {
    /// The section's id.
    pub id: String,
    /// What it is.
    pub kind: SectionKindView,
    /// Its title in the open language.
    pub label: String,
    /// The number beside the title, when it has one.
    pub count: Option<u32>,
    /// Whether the open version hides it.
    pub hidden: bool,
}

/// A version row of the outline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionRowView {
    /// The version's id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its screening score, 0 to 100.
    pub score: u8,
    /// Whether it is the open version.
    pub open: bool,
}

/// The outline on the left of the editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutlineView {
    /// The name of the resume, as the library and the title bar show it.
    pub resume_name: String,
    /// How many contacts the resume has.
    pub contacts_count: u32,
    /// Whether the open version hides the contact block.
    pub contacts_hidden: bool,
    /// The sections in order.
    pub sections: Vec<SectionRowView>,
    /// The versions in order.
    pub versions: Vec<VersionRowView>,
}

impl From<Outline> for OutlineView {
    fn from(outline: Outline) -> Self {
        Self {
            resume_name: outline.resume_name,
            contacts_count: count(outline.contacts.count),
            contacts_hidden: outline.contacts.hidden,
            sections: outline
                .sections
                .into_iter()
                .map(|row| SectionRowView {
                    id: row.id.to_string(),
                    kind: row.kind.into(),
                    label: row.label,
                    count: row.count.map(count),
                    hidden: row.hidden,
                })
                .collect(),
            versions: outline
                .versions
                .into_iter()
                .map(|row| VersionRowView {
                    id: row.id.to_string(),
                    name: row.name,
                    score: row.score,
                    open: row.open,
                })
                .collect(),
        }
    }
}

/// Which save state the status bar shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveState {
    /// Saved, or waiting for a save that follows within a second.
    Saved,
    /// A save has been running for a while.
    Saving,
    /// A field holds a value that cannot be stored yet.
    Unsaved,
    /// The disk refused; `detail` says why.
    CouldNotSave,
    /// The file holds another copy.
    ChangedElsewhere,
}

/// The save status of the status bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveStatusView {
    /// Which state.
    pub state: SaveState,
    /// The reason, for `CouldNotSave`.
    pub detail: Option<String>,
}

impl From<SaveStatus> for SaveStatusView {
    fn from(status: SaveStatus) -> Self {
        let (state, detail) = match status {
            SaveStatus::Saved => (SaveState::Saved, None),
            SaveStatus::Saving => (SaveState::Saving, None),
            SaveStatus::Unsaved => (SaveState::Unsaved, None),
            SaveStatus::CouldNotSave { reason } => (SaveState::CouldNotSave, Some(reason)),
            SaveStatus::ChangedElsewhere { .. } => (SaveState::ChangedElsewhere, None),
        };
        Self { state, detail }
    }
}

/// The status bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusBarView {
    /// Save status.
    pub save: SaveStatusView,
    /// Pages of the open version.
    pub pages: u32,
    /// Words of the open version.
    pub words: u32,
    /// Screening score of the open version, 0 to 100.
    pub screening_score: u8,
}

impl From<StatusBar> for StatusBarView {
    fn from(bar: StatusBar) -> Self {
        Self {
            save: bar.save.into(),
            pages: count(bar.pages),
            words: count(bar.words),
            screening_score: bar.screening_score,
        }
    }
}

/// The screening check in numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CheckSummary {
    /// 0 to 100.
    pub score: u8,
    /// Whether the PDF can be exported.
    pub ready: bool,
    /// Problems that block export.
    pub errors: u32,
    /// Things that could be better.
    pub hints: u32,
    /// Things that are fine.
    pub passes: u32,
}

/// What an edit, an undo or a version switch did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeView {
    /// The document revision after the action.
    pub document_revision: i64,
    /// Whether the document changed.
    pub document_changed: bool,
    /// Whether the open version or language changed.
    pub selection_changed: bool,
    /// Label of the undo step the action made, undid or redid.
    pub label: Option<String>,
    /// Label of the step undo would revert.
    pub undo_label: Option<String>,
    /// Label of the step redo would reapply.
    pub redo_label: Option<String>,
    /// Ids of the nodes the action created.
    pub created: Vec<String>,
}

impl From<Change> for ChangeView {
    fn from(change: Change) -> Self {
        Self {
            document_revision: number(change.document_revision),
            document_changed: change.document_changed,
            selection_changed: change.selection_changed,
            label: change.label,
            undo_label: change.undo_label,
            redo_label: change.redo_label,
            created: change.created.iter().map(ToString::to_string).collect(),
        }
    }
}

/// What undo and redo would do now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryLabelsView {
    /// Label of the step undo would revert.
    pub undo_label: Option<String>,
    /// Label of the step redo would reapply.
    pub redo_label: Option<String>,
}

/// What a save attempt came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlushOutcome {
    /// Nothing was written.
    NotDue,
    /// The document is on disk.
    Saved,
    /// The disk refused.
    CouldNotSave,
    /// The file holds another copy.
    ChangedElsewhere,
}

impl From<Flush> for FlushOutcome {
    fn from(flush: Flush) -> Self {
        match flush {
            Flush::NotDue => Self::NotDue,
            Flush::Saved => Self::Saved,
            Flush::CouldNotSave => Self::CouldNotSave,
            Flush::ChangedElsewhere => Self::ChangedElsewhere,
        }
    }
}

/// Parses an id sent by Dart.
pub(crate) fn parse_id(value: &str) -> Result<rg_model::NodeId, BridgeError> {
    Ok(rg_model::NodeId::parse(value)?)
}

#[cfg(test)]
mod tests {
    use super::super::error::BridgeErrorKind;
    use super::*;
    use rg_model::NodeId;

    #[test]
    fn counts_saturate_instead_of_wrapping() {
        assert_eq!(count(7), 7);
        assert_eq!(count(usize::MAX), u32::MAX);
        assert_eq!(number(u64::MAX), i64::MAX);
    }

    #[test]
    fn a_failed_save_carries_its_reason() {
        let view = SaveStatusView::from(SaveStatus::CouldNotSave {
            reason: "disk full".to_owned(),
        });
        assert_eq!(view.state, SaveState::CouldNotSave);
        assert_eq!(view.detail.as_deref(), Some("disk full"));
        assert_eq!(SaveStatusView::from(SaveStatus::Saved).detail, None);
    }

    #[test]
    fn every_flush_result_has_a_view() {
        assert_eq!(FlushOutcome::from(Flush::Saved), FlushOutcome::Saved);
        assert_eq!(FlushOutcome::from(Flush::NotDue), FlushOutcome::NotDue);
        assert_eq!(
            FlushOutcome::from(Flush::ChangedElsewhere),
            FlushOutcome::ChangedElsewhere
        );
        assert_eq!(
            FlushOutcome::from(Flush::CouldNotSave),
            FlushOutcome::CouldNotSave
        );
    }

    #[test]
    fn a_change_keeps_its_labels_and_created_ids() {
        let id = NodeId::contacts();
        let view = ChangeView::from(Change {
            document_revision: 4,
            document_changed: true,
            label: Some("Move section".to_owned()),
            undo_label: Some("Move section".to_owned()),
            created: vec![id.clone()],
            ..Change::default()
        });
        assert_eq!(view.document_revision, 4);
        assert_eq!(view.label.as_deref(), Some("Move section"));
        assert_eq!(view.redo_label, None);
        assert_eq!(view.created, vec![id.to_string()]);
    }

    #[test]
    fn a_malformed_id_is_an_invalid_argument() {
        assert!(matches!(
            parse_id("not an id!"),
            Err(BridgeError {
                kind: BridgeErrorKind::InvalidArgument,
                ..
            })
        ));
    }
}
