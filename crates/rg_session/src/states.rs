//! Looking at a saved state without opening it: its first page and what differs from now.

use rg_layout::Layout;
use rg_model::NodeId;
use rg_scene::Images;
use rg_store::SnapshotId;

use crate::diff::{DiffSummary, summarize};
use crate::error::{Result, SessionError};
use crate::pipeline::{EditorAids, layout_version, load_images};
use crate::session::Session;

/// A saved state as the history dialog previews it.
pub struct StatePreview {
    /// The state laid out like the open version in the open language (the first version and the
    /// main language when the state has no such version or language).
    pub layout: Layout,
    /// The pictures its pages show: the photo the state names, which may be one replaced since.
    pub images: Images,
    /// What differs from the document as it is now.
    pub differs: DiffSummary,
}

impl Session {
    /// Lays out a saved state and counts what differs from now, without changing anything.
    pub fn preview_state(&self, snapshot: &SnapshotId) -> Result<StatePreview> {
        let state = self.shared.store.read_snapshot(&self.resume.id, snapshot)?;
        if state.id != self.resume.id {
            return Err(SessionError::RestoreMismatch);
        }
        let version = if state.version(&self.version).is_some() {
            self.version.clone()
        } else {
            state
                .versions
                .first()
                .map_or_else(NodeId::header, |v| v.id.clone())
        };
        let lang = if state.languages.contains(&self.lang) {
            self.lang.clone()
        } else {
            state.languages.primary.clone()
        };
        let images = load_images(&self.shared.store, &state);
        Ok(StatePreview {
            layout: layout_version(
                &self.shared.layouter,
                &state,
                &version,
                &lang,
                &EditorAids::default(),
                &images,
            ),
            images,
            differs: summarize(&self.resume, &state),
        })
    }
}
