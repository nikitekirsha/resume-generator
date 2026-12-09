//! States of a resume the history keeps on their own while it is edited: one after every ten
//! minutes of editing, and one more as the editor closes it, each only when the resume changed
//! since the state kept last. Any state kept for another reason counts as kept.

use jiff::Timestamp;
use rg_model::Resume;
use rg_store::{SnapshotId, SnapshotReason};

use crate::error::Result;
use crate::session::Session;
use crate::time::millis_between;

/// How long a resume is edited before its state is kept on its own.
pub const AUTOSAVED_EVERY_MS: i64 = 10 * 60 * 1000;

/// What the history holds of the open resume.
#[derive(Debug, Clone)]
pub(crate) struct KeptStates {
    /// The content of the state kept last, or of the resume as it was opened.
    last: Resume,
    /// When the first change the history does not hold yet was made.
    unkept_since: Option<Timestamp>,
}

impl KeptStates {
    /// Nothing to keep yet: the history is taken to hold `opened`.
    pub(crate) fn new(opened: &Resume) -> Self {
        Self {
            last: opened.clone(),
            unkept_since: None,
        }
    }

    /// The resume changed at `now`.
    pub(crate) fn changed(&mut self, now: Timestamp) {
        self.unkept_since.get_or_insert(now);
    }

    /// The history holds `resume` now.
    pub(crate) fn kept(&mut self, resume: &Resume) {
        self.last = resume.clone();
        self.unkept_since = None;
    }

    /// Keeping the state failed at `now`: it is tried again after the next ten minutes.
    pub(crate) fn retry_from(&mut self, now: Timestamp) {
        self.unkept_since = Some(now);
    }

    /// Whether ten minutes of editing went by at `now` since the first change not kept.
    fn due(&self, now: Timestamp) -> bool {
        self.unkept_since
            .is_some_and(|since| millis_between(since, now) >= AUTOSAVED_EVERY_MS)
    }

    /// Whether `resume` changed since the state kept last, the time of its last save aside.
    fn differs(&self, resume: &Resume) -> bool {
        self.unkept_since.is_some()
            && *resume
                != Resume {
                    modified: resume.modified,
                    ..self.last.clone()
                }
    }
}

impl Session {
    /// Keeps the state in the history as "Autosaved" when the resume has been edited for ten
    /// minutes since the state kept last. Returns the state kept, if any. The editor's timer
    /// calls this.
    pub fn keep_state_if_due(&mut self, now: Timestamp) -> Result<Option<SnapshotId>> {
        if !self.kept_states.due(now) {
            return Ok(None);
        }
        let kept = self.keep_autosaved();
        if kept.is_err() {
            self.kept_states.retry_from(now);
        }
        kept
    }

    /// Keeps the state in the history as "Autosaved" as the editor closes the resume, when it
    /// changed since the state kept last.
    pub fn keep_state_on_close(&mut self) -> Result<Option<SnapshotId>> {
        self.keep_autosaved()
    }

    fn keep_autosaved(&mut self) -> Result<Option<SnapshotId>> {
        if !self.kept_states.differs(&self.resume) {
            if self.kept_states.unkept_since.is_some() {
                self.kept_states.kept(&self.resume);
            }
            return Ok(None);
        }
        let writes = std::sync::Arc::clone(&self.shared.writes);
        let _writing = writes.enter()?;
        let id = self
            .shared
            .store
            .snapshot(&self.resume, SnapshotReason::Autosaved, None)?;
        self.kept_states.kept(&self.resume);
        Ok(Some(id))
    }
}
