//! The autosave policy as a state machine driven by the caller's clock.
//!
//! A change makes the document dirty. A save is due when the last change is at least
//! [`IDLE_DELAY_MS`] old, or the first unsaved change is [`MAX_DELAY_MS`] old, so a change is on
//! disk within a second even while the user keeps typing. The machine never reads a clock: every
//! method takes the time it is told about, so tests move time by hand.

use jiff::Timestamp;
use jiff::tz::TimeZone;
use rg_i18n::{tr, trf, trn};

use crate::library_card::day_and_month;
use crate::time::millis_between;

/// A save starts when nothing changed for this long.
pub const IDLE_DELAY_MS: i64 = 300;
/// A save starts when the oldest unsaved change is this old, whatever the user is doing.
pub const MAX_DELAY_MS: i64 = 1000;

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

impl DiskCopy {
    /// What the question about the conflict says of the two copies: when the other one was
    /// saved and how much each one changed.
    pub fn explain(&self, now: Timestamp, zone: &TimeZone) -> String {
        let when = saved_when(self.modified, now, zone);
        let theirs = if self.disk_changes == 0 {
            trf(
                "The other copy was saved {when} with nothing changed in it.",
                &[("when", &when)],
            )
        } else {
            trn(
                self.disk_changes as u64,
                "The other copy was saved {when} with {count} change.",
                "The other copy was saved {when} with {count} changes.",
                &[("when", &when)],
            )
        };
        let mine = if self.my_changes == 0 {
            tr("This window has no changes of its own.").into_owned()
        } else {
            trn(
                self.my_changes as u64,
                "This window has {count} change of its own.",
                "This window has {count} changes of its own.",
                &[],
            )
        };
        format!("{theirs} {mine}")
    }
}

/// "today at 14:05", "yesterday at 9:30" or "on 12 Nov at 14:05", in `zone`.
fn saved_when(saved: Timestamp, now: Timestamp, zone: &TimeZone) -> String {
    let saved = saved.to_zoned_datetime(zone.clone());
    let today = now.to_zoned_datetime(zone.clone()).date();
    let time = saved.strftime("%H:%M").to_string();
    let day = saved.date();
    if day == today {
        trf("today at {time}", &[("time", &time)])
    } else if today.yesterday().ok() == Some(day) {
        trf("yesterday at {time}", &[("time", &time)])
    } else {
        let date = day_and_month(day, today);
        trf("on {date} at {time}", &[("date", &date), ("time", &time)])
    }
}

/// The save status the status bar shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveStatus {
    /// "Saved on this Mac". Also the state while a change waits for its save: the write follows
    /// within a second.
    Saved,
    /// "Could not save": the disk refused. The changes stay in the session; retry or choose
    /// another folder.
    CouldNotSave {
        /// What went wrong, for display.
        reason: String,
    },
    /// "Changed in another window": the file holds something else now; the person keeps this
    /// copy or takes the other one, and saving waits until they choose.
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

    /// Whether the policy asks for a save at `now`. Nothing is due while the file is in
    /// conflict, or after a failure until something new changes.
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
        self.is_dirty() && self.conflict.is_none()
    }

    /// Whether a save may start at `now`, and the generation it covers; `None` when a save is
    /// not possible (clean, in conflict) or, unless `force`, not due.
    pub(crate) fn begin(&self, now: Timestamp, force: bool) -> Option<u64> {
        let go = if force {
            self.can_start()
        } else {
            self.is_due(now)
        };
        go.then_some(self.generation)
    }

    /// The save of `generation` reached the disk at `now`.
    pub(crate) fn succeeded(&mut self, generation: u64, now: Timestamp) {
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
        self.failure = Some(Failure { reason, generation });
    }

    /// The file holds another copy; saving stops until the user chooses.
    pub(crate) fn conflicted(&mut self, disk: DiskCopy) {
        self.conflict = Some(disk);
    }

    /// The conflict is resolved and everything up to now is on disk or replaced.
    pub(crate) fn resolved(&mut self) {
        self.conflict = None;
        self.failure = None;
        self.saved = self.generation;
        self.first_unsaved = None;
        self.last_change = None;
    }

    /// Forgets all unsaved state: the document was just read from disk.
    pub(crate) fn reset(&mut self) {
        self.resolved();
    }

    /// The status as it is now.
    pub(crate) fn status(&self) -> SaveStatus {
        if let Some(disk) = &self.conflict {
            return SaveStatus::ChangedElsewhere { disk: disk.clone() };
        }
        match &self.failure {
            Some(failure) => SaveStatus::CouldNotSave {
                reason: failure.reason.clone(),
            },
            None => SaveStatus::Saved,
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
    fn the_conflict_question_says_when_the_other_copy_was_saved_and_what_each_changed() {
        let copy = DiskCopy {
            modified: "2026-11-21T09:05:00Z".parse().unwrap(),
            mine_modified: start(),
            disk_changes: 3,
            my_changes: 1,
        };
        assert_eq!(
            copy.explain(start(), &TimeZone::UTC),
            "The other copy was saved today at 09:05 with 3 changes. This window has 1 change of its own."
        );
        let older = DiskCopy {
            modified: "2026-11-02T18:00:00Z".parse().unwrap(),
            ..copy
        };
        assert!(
            older
                .explain(start(), &TimeZone::UTC)
                .starts_with("The other copy was saved on 2 Nov at 18:00")
        );
    }

    #[test]
    fn the_conflict_question_says_so_when_a_copy_changed_nothing() {
        let copy = DiskCopy {
            modified: "2026-11-21T09:05:00Z".parse().unwrap(),
            mine_modified: start(),
            disk_changes: 0,
            my_changes: 0,
        };
        assert_eq!(
            copy.explain(start(), &TimeZone::UTC),
            "The other copy was saved today at 09:05 with nothing changed in it. This window has no changes of its own."
        );
    }

    #[test]
    fn a_clean_document_is_never_due() {
        let machine = Autosave::new();
        assert!(!machine.is_due(plus_millis(start(), 10_000)));
        assert_eq!(machine.status(), SaveStatus::Saved);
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
    fn a_save_leaves_the_document_clean() {
        let mut machine = Autosave::new();
        machine.changed(start());
        let generation = machine.begin(plus_millis(start(), 300), false).unwrap();
        machine.succeeded(generation, plus_millis(start(), 310));
        assert_eq!(machine.status(), SaveStatus::Saved);
        assert!(!machine.is_dirty());
        assert!(!machine.is_due(plus_millis(start(), 10_000)));
    }

    #[test]
    fn a_failure_waits_for_a_new_change_or_a_forced_retry() {
        let mut machine = Autosave::new();
        machine.changed(start());
        let generation = machine.begin(plus_millis(start(), 300), false).unwrap();
        machine.failed(generation, "disk full".into());
        assert_eq!(
            machine.status(),
            SaveStatus::CouldNotSave {
                reason: "disk full".into()
            }
        );
        assert!(!machine.is_due(plus_millis(start(), 60_000)));
        assert!(machine.begin(plus_millis(start(), 60_000), true).is_some());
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
    fn a_conflict_stops_saving_until_it_is_resolved() {
        let mut machine = Autosave::new();
        machine.changed(start());
        let disk = DiskCopy {
            modified: start(),
            mine_modified: start(),
            disk_changes: 2,
            my_changes: 1,
        };
        machine.conflicted(disk.clone());
        assert_eq!(machine.status(), SaveStatus::ChangedElsewhere { disk });
        assert!(!machine.is_due(plus_millis(start(), 10_000)));
        machine.resolved();
        assert_eq!(machine.status(), SaveStatus::Saved);
        assert!(!machine.is_dirty());
    }
}
