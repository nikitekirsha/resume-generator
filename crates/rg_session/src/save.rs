//! Writing the document: the autosave driver, conflicts and what to do about them.

use std::sync::Arc;

use jiff::Timestamp;
use rg_model::Resume;
use rg_store::{Revision, Store, StoreError};

use crate::autosave::DiskCopy;
use crate::change::Change;
use crate::diff::count_differences;
use crate::error::{Result, SessionError};
use crate::session::{Conflict, Session};

/// What a save attempt came to, for the timer that drives autosave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flush {
    /// Nothing was written: nothing changed, the changes are too new, a save is running or the
    /// file is in conflict.
    NotDue,
    /// The document is on disk.
    Saved,
    /// The disk refused; the status reads "Could not save" until a save succeeds.
    CouldNotSave,
    /// The file holds another copy; the status reads "Changed in another window".
    ChangedElsewhere,
}

/// What looking at the file on disk found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiskCheck {
    /// The file is the one this session last read or wrote.
    Unchanged,
    /// The file changed and this session had nothing unsaved, so the new copy was loaded. Undo
    /// history was cleared and every view is stale.
    Reloaded,
    /// The file changed and this session has unsaved changes; the user has to choose.
    Conflict,
}

/// A save that can run on another thread: the document as it was when the save began.
pub struct SaveJob {
    store: Arc<Store>,
    resume: Resume,
    expected: Revision,
    generation: u64,
}

enum Written {
    Saved {
        revision: Revision,
        resume: Box<Resume>,
    },
    Conflict {
        disk: Box<Resume>,
        revision: Revision,
    },
    Failed(String),
}

/// What a [`SaveJob`] did; give it back to [`Session::finish_save`].
pub struct SaveReport {
    generation: u64,
    written: Written,
}

impl SaveJob {
    /// Writes the file. Blocking; call it where blocking is fine.
    pub fn run(mut self) -> SaveReport {
        let written = match self.store.save(&mut self.resume, self.expected) {
            Ok(revision) => Written::Saved {
                revision,
                resume: Box::new(self.resume),
            },
            Err(StoreError::Conflict {
                disk,
                disk_revision,
            }) => Written::Conflict {
                disk,
                revision: disk_revision,
            },
            Err(error) => Written::Failed(error.to_string()),
        };
        SaveReport {
            generation: self.generation,
            written,
        }
    }
}

impl Session {
    /// Saves when the policy says so (the last change is 300 ms old, or the first unsaved one
    /// is a second old) and returns what happened. `now` comes from the clock the workspace
    /// was opened with. The caller's timer calls this about every 100 ms.
    pub fn flush_if_due(&mut self, now: Timestamp) -> Flush {
        match self.begin_save(now, false) {
            Some(job) => self.finish_save(job.run(), now),
            None => Flush::NotDue,
        }
    }

    /// Saves now whatever the timing says: ⌘S, closing the window, "Retry" after a failure.
    /// Does nothing while the file is in conflict or when nothing is unsaved.
    pub fn save_now(&mut self, now: Timestamp) -> Flush {
        match self.begin_save(now, true) {
            Some(job) => self.finish_save(job.run(), now),
            None => Flush::NotDue,
        }
    }

    /// Starts a save and returns the job to run, for callers that write on another thread.
    /// `force` ignores the timing. The status reads "Saving..." once the job has been out for
    /// 400 ms.
    pub fn begin_save(&mut self, now: Timestamp, force: bool) -> Option<SaveJob> {
        let generation = self.autosave.begin(now, force)?;
        Some(SaveJob {
            store: Arc::clone(&self.shared.store),
            resume: self.resume.clone(),
            expected: self.store_revision,
            generation,
        })
    }

    /// Takes the result of a [`SaveJob`] into the session.
    pub fn finish_save(&mut self, report: SaveReport, now: Timestamp) -> Flush {
        match report.written {
            Written::Saved { revision, resume } => {
                self.store_revision = revision;
                self.resume.modified = resume.modified;
                self.base = *resume;
                self.autosave.succeeded(report.generation, now);
                Flush::Saved
            }
            Written::Conflict { disk, revision } => {
                self.enter_conflict(&disk, revision);
                Flush::ChangedElsewhere
            }
            Written::Failed(reason) => {
                self.autosave.failed(report.generation, reason);
                Flush::CouldNotSave
            }
        }
    }

    fn enter_conflict(&mut self, disk: &Resume, revision: Revision) {
        let copy = DiskCopy {
            modified: disk.modified,
            mine_modified: self.resume.modified,
            disk_changes: count_differences(&self.base, disk),
            my_changes: count_differences(&self.base, &self.resume),
        };
        self.conflict = Some(Conflict { revision });
        self.autosave.conflicted(copy);
    }

    /// Looks at the file, for the file watcher. A changed file is loaded when the session has
    /// nothing unsaved and is a conflict when it has.
    pub fn check_disk(&mut self) -> Result<DiskCheck> {
        let loaded = self.shared.store.load(&self.resume.id)?;
        if loaded.revision == self.store_revision {
            return Ok(DiskCheck::Unchanged);
        }
        if self.autosave.is_dirty() || self.autosave.is_saving() || self.conflict.is_some() {
            self.enter_conflict(&loaded.resume, loaded.revision);
            return Ok(DiskCheck::Conflict);
        }
        self.replace_with(loaded.resume, loaded.revision, loaded.issues);
        Ok(DiskCheck::Reloaded)
    }

    /// "Keep this one": this window's copy overwrites the file; the other copy goes to the
    /// history as "Changed in another window".
    pub fn resolve_keep_mine(&mut self) -> Result<Change> {
        let conflict = self.conflict.take().ok_or(SessionError::NotApplicable(
            "the file has not changed elsewhere".to_owned(),
        ))?;
        match self
            .shared
            .store
            .resolve_conflict_keep_mine(&mut self.resume, conflict.revision)
        {
            Ok(revision) => {
                self.store_revision = revision;
                self.base = self.resume.clone();
                self.autosave.resolved();
                Ok(self.settled_change())
            }
            Err(StoreError::Conflict {
                disk,
                disk_revision,
            }) => {
                self.enter_conflict(&disk, disk_revision);
                Err(SessionError::ChangedAgain)
            }
            Err(error) => {
                self.conflict = Some(conflict);
                Err(error.into())
            }
        }
    }

    /// "Take the other copy": the file's content replaces this window's; this window's copy goes
    /// to the history. Undo history is cleared.
    pub fn resolve_take_disk(&mut self) -> Result<Change> {
        let conflict = self.conflict.take().ok_or(SessionError::NotApplicable(
            "the file has not changed elsewhere".to_owned(),
        ))?;
        match self
            .shared
            .store
            .resolve_conflict_take_disk(&self.resume, conflict.revision)
        {
            Ok(loaded) => {
                self.replace_with(loaded.resume, loaded.revision, loaded.issues);
                Ok(self.settled_change())
            }
            Err(StoreError::Conflict {
                disk,
                disk_revision,
            }) => {
                self.enter_conflict(&disk, disk_revision);
                Err(SessionError::ChangedAgain)
            }
            Err(error) => {
                self.conflict = Some(conflict);
                Err(error.into())
            }
        }
    }

    /// Makes `resume` the document: after loading the disk copy. Clears undo and
    /// keeps the open version and language when they still exist.
    fn replace_with(&mut self, resume: Resume, revision: Revision, issues: Vec<rg_model::Issue>) {
        self.resume = resume;
        self.base = self.resume.clone();
        self.store_revision = revision;
        self.issues = issues;
        self.history = rg_model::History::new();
        self.conflict = None;
        self.autosave.reset();
        self.kept_states.kept(&self.resume);
        self.document_revision += 1;
        if self.resume.version(&self.version).is_none() {
            self.version = self
                .resume
                .versions
                .first()
                .map_or_else(|| self.version.clone(), |v| v.id.clone());
        }
        if !self.resume.languages.contains(&self.lang) {
            self.lang = self.resume.languages.primary.clone();
        }
    }

    fn settled_change(&self) -> Change {
        Change {
            document_revision: self.document_revision,
            document_changed: true,
            selection_changed: true,
            layout_invalidated: true,
            check_invalidated: true,
            undo_label: self.undo_label().map(str::to_owned),
            redo_label: self.redo_label().map(str::to_owned),
            ..Change::default()
        }
    }
}
