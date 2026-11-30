//! The store: open, load, create, save, conflicts, relink.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rg_model::{Issue, NodeId, Resume};

use crate::clock::Clock;
use crate::error::{Result, StoreError};
use crate::fsutil::{remove_file_if_exists, sync_dir, write_atomic};
use crate::history::SnapshotReason;
use crate::index::Index;
use crate::revision::Revision;
use crate::scan::{Parsed, parse_resume};
use crate::slug::{first_free, is_reserved, slugify, stem_belongs_to};

pub(crate) const ASSETS_DIR: &str = "assets";
pub(crate) const HISTORY_DIR: &str = "history";
pub(crate) const TRASH_DIR: &str = "trash";
/// The folder of pending imports: drafts waiting for the user's review. Written by the session
/// layer; the store only carries it along in backups and when the data folder moves.
pub const IMPORTS_DIR: &str = "imports";
/// The file of per-resume library state (archived, last opened). Written by the session layer; it
/// is not a resume, so scans skip it.
pub const LIBRARY_STATE_FILE: &str = "library.json";

/// A resume as read from disk.
#[derive(Debug, Clone, PartialEq)]
pub struct Loaded {
    /// The document, migrated to the current schema.
    pub resume: Resume,
    /// Revision of the file as read; pass it to [`Store::save`].
    pub revision: Revision,
    /// File name inside the root.
    pub file: String,
    /// Minor structural issues. The file is usable; the session can show them and the user can
    /// fix them. Issues that make a file unusable are reported as [`StoreError::Damaged`]:
    /// duplicate or reserved ids and section bodies that do not match their kind.
    pub issues: Vec<Issue>,
}

/// What [`Store::relink`] accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelinkMode {
    /// The file must hold the resume that went missing.
    SameResume,
    /// The file may hold any resume; the missing resume is replaced by it. History kept under the
    /// old id stays where it is and is no longer reachable from the library.
    AnyResume,
}

/// A folder of resumes. See the crate documentation for the layout.
pub struct Store {
    root: PathBuf,
    pub(crate) clock: Arc<dyn Clock>,
}

impl Store {
    /// Opens the store at `root`, creating the folder and its sub-folders when missing.
    pub fn open(root: impl Into<PathBuf>, clock: impl Clock) -> Result<Self> {
        let root = root.into();
        for dir in [
            root.clone(),
            root.join(ASSETS_DIR),
            root.join(HISTORY_DIR),
            root.join(TRASH_DIR),
        ] {
            fs::create_dir_all(&dir).map_err(StoreError::io(&dir))?;
        }
        Ok(Self {
            root,
            clock: Arc::new(clock),
        })
    }

    /// The data folder.
    pub fn root(&self) -> &Path {
        &self.root
    }

    pub(crate) fn path(&self, file: &str) -> PathBuf {
        self.root.join(file)
    }

    /// Reads a resume. A resume whose file is gone is [`StoreError::NotFound`] with the name it
    /// had; a file that cannot be used is [`StoreError::Damaged`].
    pub fn load(&self, id: &NodeId) -> Result<Loaded> {
        let file = self.locate(id)?;
        let loaded = self.load_file(&file)?;
        if loaded.resume.id != *id {
            return Err(StoreError::Damaged {
                file,
                reason: format!("the file holds resume {} instead", loaded.resume.id),
            });
        }
        Ok(loaded)
    }

    /// Writes a new resume as it is (`created` and `modified` are the caller's) under a file name
    /// derived from its name.
    pub fn create(&self, resume: &Resume) -> Result<Revision> {
        if let Some(file) = Index::read(&self.root).file_of(&resume.id)
            && self.path(file).exists()
        {
            return Err(StoreError::AlreadyExists(format!("resume {}", resume.id)));
        }
        self.write_resume(resume, None)
            .map(|(_, revision)| revision)
    }

    /// Stamps `modified` and writes the resume atomically. `expected` is the revision the caller
    /// last read or wrote. When the file holds something else now, nothing is written and
    /// [`StoreError::Conflict`] carries the disk copy. If the resume was renamed, the file moves
    /// to the new name (the new file is written before the old one is removed) and the index is
    /// updated. Two writers can still race between the check and the rename; the store is for
    /// one person's folder, not a database.
    pub fn save(&self, resume: &mut Resume, expected: Revision) -> Result<Revision> {
        let file = self.locate(&resume.id)?;
        let bytes = self.read_file(&file)?;
        let disk_revision = Revision::of(&bytes);
        if disk_revision != expected {
            let disk = parse_resume(&file, &bytes)?.resume;
            return Err(StoreError::Conflict {
                disk: Box::new(disk),
                disk_revision,
            });
        }
        self.write_stamped(resume, Some(&file))
    }

    /// Resolves a conflict in favour of the caller's copy: the copy on disk goes to history with
    /// [`SnapshotReason::ChangedElsewhere`] and `resume` is saved over it. `disk_revision` is the
    /// one the conflict reported; if the file changed yet again, that is a new conflict.
    pub fn resolve_conflict_keep_mine(
        &self,
        resume: &mut Resume,
        disk_revision: Revision,
    ) -> Result<Revision> {
        let disk = self.load_matching(&resume.id, disk_revision)?;
        self.snapshot(&disk.resume, SnapshotReason::ChangedElsewhere, None)?;
        self.save(resume, disk_revision)
    }

    /// Resolves a conflict in favour of the disk copy, which is returned; the caller's copy goes
    /// to history with [`SnapshotReason::ChangedElsewhere`].
    pub fn resolve_conflict_take_disk(
        &self,
        resume: &Resume,
        disk_revision: Revision,
    ) -> Result<Loaded> {
        let disk = self.load_matching(&resume.id, disk_revision)?;
        self.snapshot(resume, SnapshotReason::ChangedElsewhere, None)?;
        Ok(disk)
    }

    /// Points a resume whose file went missing at a copy of the file elsewhere ("point the app at
    /// the file"): the file is validated, copied byte for byte into the root under a name derived
    /// from the resume's name, and indexed. Refused with [`StoreError::AlreadyExists`] while the
    /// resume still has a file in the root.
    pub fn relink(&self, id: &NodeId, path: &Path, mode: RelinkMode) -> Result<Loaded> {
        let file = self.locate(id)?;
        if self.path(&file).exists() {
            return Err(StoreError::AlreadyExists(file));
        }
        let bytes = fs::read(path).map_err(StoreError::io(path))?;
        let label = path.display().to_string();
        let Parsed { resume, issues } = parse_resume(&label, &bytes)?;
        if mode == RelinkMode::SameResume && resume.id != *id {
            return Err(StoreError::IdMismatch {
                expected: id.clone(),
                found: resume.id,
            });
        }
        let mut index = Index::read(&self.root);
        if resume.id != *id {
            if index
                .file_of(&resume.id)
                .is_some_and(|f| self.path(f).exists())
            {
                return Err(StoreError::AlreadyExists(format!("resume {}", resume.id)));
            }
            index.remove(id);
        }
        let target = self.free_file(&resume.name, &resume.id, &index);
        write_atomic(&self.root, &target, &bytes).map_err(StoreError::io(&self.path(&target)))?;
        index.set(resume.id.clone(), target.clone());
        index.write(&self.root)?;
        Ok(Loaded {
            revision: Revision::of(&bytes),
            resume,
            file: target,
            issues,
        })
    }

    /// The file name for a known resume. Looks at the index first and rescans the root when the
    /// index has no usable entry, which also finds files renamed outside the app. A resume whose
    /// file is gone keeps its indexed name so callers can report it as missing.
    pub(crate) fn locate(&self, id: &NodeId) -> Result<String> {
        let index = Index::read(&self.root);
        if let Some(file) = index.file_of(id)
            && self.path(file).exists()
        {
            return Ok(file.to_owned());
        }
        self.scan()?;
        Index::read(&self.root)
            .file_of(id)
            .map(str::to_owned)
            .ok_or_else(|| StoreError::UnknownResume(id.clone()))
    }

    pub(crate) fn read_file(&self, file: &str) -> Result<Vec<u8>> {
        fs::read(self.path(file)).map_err(|e| match e.kind() {
            io::ErrorKind::NotFound => StoreError::NotFound {
                file: file.to_owned(),
            },
            _ => StoreError::Io {
                path: self.path(file),
                source: e,
            },
        })
    }

    pub(crate) fn load_file(&self, file: &str) -> Result<Loaded> {
        let bytes = self.read_file(file)?;
        let Parsed { resume, issues } = parse_resume(file, &bytes)?;
        Ok(Loaded {
            resume,
            revision: Revision::of(&bytes),
            file: file.to_owned(),
            issues,
        })
    }

    /// The current disk copy, provided it is still the one the conflict reported.
    fn load_matching(&self, id: &NodeId, disk_revision: Revision) -> Result<Loaded> {
        let disk = self.load(id)?;
        if disk.revision != disk_revision {
            return Err(StoreError::Conflict {
                disk: Box::new(disk.resume),
                disk_revision: disk.revision,
            });
        }
        Ok(disk)
    }

    /// Stamps `modified` with the clock, writes, and leaves the stamp on `resume` only when the
    /// write succeeded.
    pub(crate) fn write_stamped(
        &self,
        resume: &mut Resume,
        current_file: Option<&str>,
    ) -> Result<Revision> {
        let previous = resume.modified;
        resume.modified = self.clock.now();
        match self.write_resume(resume, current_file) {
            Ok((_, revision)) => Ok(revision),
            Err(e) => {
                resume.modified = previous;
                Err(e)
            }
        }
    }

    /// Serializes and writes `resume` to the file its name calls for, removes `current_file` when
    /// that is another file, and updates the index. Returns the file name and the revision.
    pub(crate) fn write_resume(
        &self,
        resume: &Resume,
        current_file: Option<&str>,
    ) -> Result<(String, Revision)> {
        let mut json = resume.to_json_pretty()?;
        json.push('\n');
        let mut index = Index::read(&self.root);
        let target = match current_file {
            Some(current) if Self::keeps_file_name(resume, current) => current.to_owned(),
            _ => self.free_file(&resume.name, &resume.id, &index),
        };
        write_atomic(&self.root, &target, json.as_bytes())
            .map_err(StoreError::io(&self.path(&target)))?;
        if let Some(old) = current_file.filter(|old| *old != target) {
            remove_file_if_exists(&self.path(old)).map_err(StoreError::io(&self.path(old)))?;
            sync_dir(&self.root).map_err(StoreError::io(&self.root))?;
        }
        index.set(resume.id.clone(), target.clone());
        index.write(&self.root)?;
        Ok((target, Revision::of(json.as_bytes())))
    }

    /// Whether `file` is still a right name for the resume: its stem is the slug of the name,
    /// optionally with a collision counter.
    fn keeps_file_name(resume: &Resume, file: &str) -> bool {
        file.strip_suffix(".json")
            .is_some_and(|stem| stem_belongs_to(stem, &slugify(&resume.name)))
    }

    /// A file name for the resume that nothing else uses: `slug.json`, then `slug-2.json`, ...
    pub(crate) fn free_file(&self, name: &str, owner: &NodeId, index: &Index) -> String {
        let stem = first_free(&slugify(name), |stem| {
            let file = format!("{stem}.json");
            is_reserved(stem) || self.path(&file).exists() || index.claimed_by_other(&file, owner)
        });
        format!("{stem}.json")
    }
}
