//! The autosave policy as a state machine driven by the caller's clock.
//!
//! A change makes the document dirty. A save is due when the last change is at least
//! [`IDLE_DELAY_MS`] old, or the first unsaved change is [`MAX_DELAY_MS`] old, so a change is on
//! disk within a second even while the user keeps typing. The machine never reads a clock: every
//! method takes the time it is told about, so tests move time by hand.

use jiff::Timestamp;

use crate::time::millis_between;

/// A save starts when nothing changed for this long.
pub const IDLE_DELAY_MS: i64 = 300;
/// A save starts when the oldest unsaved change is this old, whatever the user is doing.
pub const MAX_DELAY_MS: i64 = 1000;
/// "Saving..." is shown only when a save has been running for this long.
pub const SAVING_SHOWN_AFTER_MS: i64 = 400;

/// A summary of the copy that someone else wrote to the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskCopy {
    /// When the other copy was saved.
    pub modified: Timestamp,
    /// When this window's copy was last saved.
    pub mine_modified: Timestamp,
    /// How many things differ between the copy both started from and the other copy.
    pub disk_changes: usize,
    /// How many things differ between that copy and this window's.
    pub my_changes: usize,
}

/// The save status of the status bar, from the States board.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveStatus {
    /// "Saved on this Mac". Also the state while a change waits for its save: the write follows
    /// within a second.
    Saved,
    /// "Saving...": a save has been running for 400 ms.
    Saving,
    /// "Unsaved changes": a field holds a value that cannot be stored yet.
    Unsaved,
    /// "Could not save": the disk refused. The changes stay in the session; retry or choose
    /// another folder.
    CouldNotSave {
        /// What went wrong, for display.
        reason: String,
    },
    /// "Changed in another window": the file holds something else now; keep this copy or take
    /// the other one.
    ChangedElsewhere {
        /// The other copy.
        disk: DiskCopy,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Failure {
    reason: String,
    generation: u64,
}

/// Dirty tracking and timing of saves.
#[derive(Debug, Clone, Default)]
pub(crate) struct Autosave {
    generation: u64,
    saved: u64,
    first_unsaved: Option<Timestamp>,
    last_change: Option<Timestamp>,
    saving: Option<(Timestamp, u64)>,
    failure: Option<Failure>,
    conflict: Option<DiskCopy>,
}

impl Autosave {
    /// A clean state.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// The document changed at `now`.
    pub(crate) fn changed(&mut self, now: Timestamp) {
        self.generation += 1;
        self.first_unsaved.get_or_insert(now);
        self.last_change = Some(now);
    }

    /// Whether something is not on disk yet.
    pub(crate) fn is_dirty(&self) -> bool {
        self.generation > self.saved
    }

    /// Whether a save is running.
    pub(crate) fn is_saving(&self) -> bool {
        self.saving.is_some()
    }

    /// Whether the policy asks for a save at `now`. Nothing is due while a save runs, while the
    /// file is in conflict, or after a failure until something new changes.
    pub(crate) fn is_due(&self, now: Timestamp) -> bool {
        if !self.can_start() {
            return false;
        }
        if self
            .failure
            .as_ref()
            .is_some_and(|f| f.generation == self.generation)
        {
            return false;
        }
        let idle = self
            .last_change
            .is_some_and(|t| millis_between(t, now) >= IDLE_DELAY_MS);
        let overdue = self
            .first_unsaved
            .is_some_and(|t| millis_between(t, now) >= MAX_DELAY_MS);
        idle || overdue
    }

    fn can_start(&self) -> bool {
        self.is_dirty() && self.saving.is_none() && self.conflict.is_none()
    }

    /// Starts a save at `now` and returns the generation it covers; `None` when a save is not
    /// possible (clean, already running, in conflict) or, unless `force`, not due.
    pub(crate) fn begin(&mut self, now: Timestamp, force: bool) -> Option<u64> {
        let go = if force {
            self.can_start()
        } else {
            self.is_due(now)
        };
        go.then(|| {
            self.saving = Some((now, self.generation));
            self.generation
        })
    }

    /// The save of `generation` reached the disk at `now`.
    pub(crate) fn succeeded(&mut self, generation: u64, now: Timestamp) {
        self.saving = None;
        self.failure = None;
        self.saved = self.saved.max(generation);
        if self.is_dirty() {
            self.first_unsaved = Some(now);
        } else {
            self.first_unsaved = None;
            self.last_change = None;
        }
    }

    /// The save of `generation` failed.
    pub(crate) fn failed(&mut self, generation: u64, reason: String) {
        self.saving = None;
        self.failure = Some(Failure { reason, generation });
    }

    /// The file holds another copy; saving stops until the user chooses.
    pub(crate) fn conflicted(&mut self, disk: DiskCopy) {
        self.saving = None;
        self.conflict = Some(disk);
    }

    /// The conflict is resolved and everything up to now is on disk or replaced.
    pub(crate) fn resolved(&mut self) {
        self.conflict = None;
        self.failure = None;
        self.saving = None;
        self.saved = self.generation;
        self.first_unsaved = None;
        self.last_change = None;
    }

    /// Forgets all unsaved state: the document was just read from disk.
    pub(crate) fn reset(&mut self) {
        self.resolved();
    }

    /// The status for `now`. `has_drafts` says that a field holds a value that cannot be stored.
    pub(crate) fn status(&self, now: Timestamp, has_drafts: bool) -> SaveStatus {
        if let Some(disk) = &self.conflict {
            return SaveStatus::ChangedElsewhere { disk: disk.clone() };
        }
        if let Some(failure) = &self.failure {
            return SaveStatus::CouldNotSave {
                reason: failure.reason.clone(),
            };
        }
        if has_drafts {
            return SaveStatus::Unsaved;
        }
        match self.saving {
            Some((since, _)) if millis_between(since, now) >= SAVING_SHOWN_AFTER_MS => {
                SaveStatus::Saving
            }
            _ => SaveStatus::Saved,
        }
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;
    use crate::time::plus_millis;

    fn start() -> Timestamp {
        "2026-11-21T12:00:00Z".parse().unwrap()
    }

    #[test]
    fn a_clean_document_is_never_due() {
        let machine = Autosave::new();
        assert!(!machine.is_due(plus_millis(start(), 10_000)));
        assert_eq!(machine.status(start(), false), SaveStatus::Saved);
    }

    #[test]
    fn a_save_is_due_300_ms_after_the_last_change() {
        let mut machine = Autosave::new();
        machine.changed(start());
        assert!(!machine.is_due(plus_millis(start(), 299)));
        assert!(machine.is_due(plus_millis(start(), 300)));
    }

    #[test]
    fn continuous_typing_is_saved_one_second_after_the_first_change() {
        let mut machine = Autosave::new();
        for step in 0..10 {
            machine.changed(plus_millis(start(), step * 100));
        }
        assert!(!machine.is_due(plus_millis(start(), 999)));
        // The last change was 100 ms ago, so only the one-second limit makes it due.
        machine.changed(plus_millis(start(), 990));
        assert!(machine.is_due(plus_millis(start(), 1000)));
    }

    #[test]
    fn saving_is_shown_only_after_400_ms() {
        let mut machine = Autosave::new();
        machine.changed(start());
        let begin = plus_millis(start(), 300);
        let generation = machine.begin(begin, false).unwrap();
        assert!(machine.is_saving());
        assert_eq!(
            machine.status(plus_millis(begin, 399), false),
            SaveStatus::Saved
        );
        assert_eq!(
            machine.status(plus_millis(begin, 400), false),
            SaveStatus::Saving
        );
        machine.succeeded(generation, plus_millis(begin, 500));
        assert_eq!(
            machine.status(plus_millis(begin, 500), false),
            SaveStatus::Saved
        );
        assert!(!machine.is_dirty());
    }

    #[test]
    fn a_change_during_a_save_stays_dirty_and_is_saved_next() {
        let mut machine = Autosave::new();
        machine.changed(start());
        let begin = plus_millis(start(), 300);
        let generation = machine.begin(begin, false).unwrap();
        machine.changed(plus_millis(begin, 50));
        assert!(!machine.is_due(plus_millis(begin, 5000)), "a save runs");
        machine.succeeded(generation, plus_millis(begin, 100));
        assert!(machine.is_dirty());
        assert!(machine.is_due(plus_millis(begin, 400)));
    }

    #[test]
    fn a_failure_waits_for_a_new_change_or_a_forced_retry() {
        let mut machine = Autosave::new();
        machine.changed(start());
        let generation = machine.begin(plus_millis(start(), 300), false).unwrap();
        machine.failed(generation, "disk full".into());
        assert_eq!(
            machine.status(plus_millis(start(), 400), false),
            SaveStatus::CouldNotSave {
                reason: "disk full".into()
            }
        );
        assert!(!machine.is_due(plus_millis(start(), 60_000)));
        assert!(machine.begin(plus_millis(start(), 60_000), true).is_some());
        let again = machine.begin(plus_millis(start(), 60_001), true);
        assert_eq!(again, None, "a save is already running");
    }

    #[test]
    fn a_new_change_after_a_failure_makes_a_save_due_again() {
        let mut machine = Autosave::new();
        machine.changed(start());
        let generation = machine.begin(plus_millis(start(), 300), false).unwrap();
        machine.failed(generation, "disk full".into());
        machine.changed(plus_millis(start(), 1000));
        assert!(machine.is_due(plus_millis(start(), 1300)));
    }

    #[test]
    fn drafts_show_unsaved_and_a_conflict_stops_saving() {
        let mut machine = Autosave::new();
        assert_eq!(machine.status(start(), true), SaveStatus::Unsaved);
        machine.changed(start());
        let disk = DiskCopy {
            modified: start(),
            mine_modified: start(),
            disk_changes: 2,
            my_changes: 1,
        };
        machine.conflicted(disk.clone());
        assert_eq!(
            machine.status(start(), true),
            SaveStatus::ChangedElsewhere { disk }
        );
        assert!(!machine.is_due(plus_millis(start(), 10_000)));
        machine.resolved();
        assert_eq!(machine.status(start(), false), SaveStatus::Saved);
        assert!(!machine.is_dirty());
    }
}
