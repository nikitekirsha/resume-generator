//! The workspace: the folder of resumes as the start screen sees it.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use jiff::Timestamp;
use rg_model::{IdSource, LangTag, NodeId, RandomIds, Resume, Text, Version, validate};
use rg_store::{
    Clock, HISTORY_RETENTION_DAYS, LibraryEntry, Loaded, RelinkMode, SnapshotId, SnapshotInfo,
    Store, StoreStats, TRASH_RETENTION_DAYS, TrashedResume,
};

use crate::error::{Result, SessionError};
use crate::ids::SharedIds;
use crate::pipeline::{SharedLayouter, check_version, layout_version, new_layouter};
use crate::session::{Session, Shared};
use crate::time::SharedClock;

/// A version in the library: its name and screening score.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionListing {
    /// The version.
    pub id: NodeId,
    /// Its name.
    pub name: String,
    /// Its screening score in the main language, 0 to 100, as the editor shows it.
    pub score: u8,
}

/// A resume that can be opened, as the library lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResumeListing {
    /// Resume id.
    pub id: NodeId,
    /// Title in the library.
    pub name: String,
    /// File name inside the data folder.
    pub file: String,
    /// When it was last saved.
    pub modified: Timestamp,
    /// Size of the file in bytes.
    pub size: u64,
    /// The versions, in order.
    pub versions: Vec<VersionListing>,
}

/// One tile of the library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LibraryItem {
    /// A resume that can be opened.
    Resume(ResumeListing),
    /// A file that cannot be used. When `id` is known its history can be listed and a saved
    /// state restored with [`Workspace::restore_saved_state`].
    Damaged {
        /// File name inside the data folder.
        file: String,
        /// The resume the file belongs to, if known.
        id: Option<NodeId>,
    },
}

/// What [`Workspace::clean_up`] removed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CleanUp {
    /// History snapshots older than 90 days.
    pub snapshots: usize,
    /// Resumes in the trash for more than 30 days.
    pub trashed: usize,
}

/// The data folder with the resumes in it.
pub struct Workspace {
    store: Arc<Store>,
    clock: Arc<dyn Clock>,
    ids: SharedIds,
    layouter: SharedLayouter,
}

impl Workspace {
    /// Opens the data folder at `root`, creating it when missing. `clock` is the time of
    /// everything the core stamps: saves, snapshots, trash, file names.
    pub fn open(root: impl Into<PathBuf>, clock: impl Clock) -> Result<Self> {
        let clock: Arc<dyn Clock> = Arc::new(clock);
        let store = Store::open(root, SharedClock(Arc::clone(&clock)))?;
        Ok(Self {
            store: Arc::new(store),
            clock,
            ids: SharedIds::new(RandomIds),
            layouter: new_layouter(),
        })
    }

    /// The same workspace with ids from `ids`; tests pass a seeded source.
    pub fn with_id_source(mut self, ids: impl IdSource + Send + 'static) -> Self {
        self.ids = SharedIds::new(ids);
        self
    }

    /// The data folder.
    pub fn root(&self) -> &Path {
        self.store.root()
    }

    /// The resumes of the folder, newest first, then the files that cannot be used. Each
    /// version carries its screening score; scoring lays every version out, so call this off
    /// the interface thread for a large library.
    pub fn library(&self) -> Result<Vec<LibraryItem>> {
        let now = self.clock.now();
        let mut resumes = Vec::new();
        let mut damaged = Vec::new();
        for entry in self.store.list()? {
            match entry {
                LibraryEntry::Resume(summary) => match self.store.load(&summary.id) {
                    Ok(loaded) => resumes.push(self.listing(&loaded, summary.size, now)),
                    Err(_) => damaged.push(LibraryItem::Damaged {
                        file: summary.file,
                        id: Some(summary.id),
                    }),
                },
                LibraryEntry::Damaged { file, id } => {
                    damaged.push(LibraryItem::Damaged { file, id });
                }
            }
        }
        resumes.sort_by(|a, b| (b.modified, &b.id).cmp(&(a.modified, &a.id)));
        let mut items: Vec<LibraryItem> = resumes.into_iter().map(LibraryItem::Resume).collect();
        items.extend(damaged);
        Ok(items)
    }

    fn listing(&self, loaded: &Loaded, size: u64, now: Timestamp) -> ResumeListing {
        let resume = &loaded.resume;
        let lang = &resume.languages.primary;
        ResumeListing {
            id: resume.id.clone(),
            name: resume.name.clone(),
            file: loaded.file.clone(),
            modified: resume.modified,
            size,
            versions: resume
                .versions
                .iter()
                .map(|version| {
                    let layout = layout_version(&self.layouter, resume, &version.id, lang, None);
                    let report = check_version(resume, &version.id, lang, now, &layout.report);
                    VersionListing {
                        id: version.id.clone(),
                        name: version.name.clone(),
                        score: report.score,
                    }
                })
                .collect(),
        }
    }

    fn next_id(&self) -> NodeId {
        self.ids.clone().next_id()
    }

    /// A new blank resume: the person's name, one language and one version, "Main". The
    /// library title is the name. Returns its id.
    pub fn create_blank(&self, name: &str, language: &LangTag) -> Result<NodeId> {
        let name = name.trim();
        let title = if name.is_empty() {
            "Untitled resume"
        } else {
            name
        };
        let mut resume = Resume::new(self.next_id(), title, language.clone(), self.clock.now());
        if !name.is_empty() {
            resume.header.name = Text::of(language, name);
        }
        resume.versions.push(Version::new(self.next_id(), "Main"));
        self.store.create(&resume)?;
        Ok(resume.id)
    }

    /// A resume from an import draft. The draft must be a valid document; it gets one version
    /// "Main" if it has none, and its creation and modification time are now.
    pub fn create_from_draft(&self, mut draft: Resume) -> Result<NodeId> {
        if let Some(issue) = validate(&draft).first() {
            return Err(SessionError::InvalidResume(issue.to_string()));
        }
        if draft.versions.is_empty() {
            draft.versions.push(Version::new(self.next_id(), "Main"));
        }
        let now = self.clock.now();
        draft.created = now;
        draft.modified = now;
        self.store.create(&draft)?;
        Ok(draft.id)
    }

    /// Copies a resume as "<title> copy", with its photo and kept original. Returns the id of
    /// the copy.
    pub fn duplicate(&self, id: &NodeId) -> Result<NodeId> {
        let source = self.store.load(id)?.resume;
        let mut copy = source.clone();
        copy.id = self.next_id();
        copy.name = format!("{} copy", source.name);
        copy.created = self.clock.now();
        copy.modified = copy.created;
        let files = copy
            .header
            .photo
            .iter()
            .map(|p| p.file.clone())
            .chain(copy.source.iter().map(|s| s.file.clone()));
        for file in files {
            let path = self.store.asset_path(id, &file)?;
            let bytes = std::fs::read(&path).map_err(|source| SessionError::Io {
                path: path.clone(),
                source,
            })?;
            self.store.put_asset(&copy.id, &file, &bytes)?;
        }
        self.store.create(&copy)?;
        Ok(copy.id)
    }

    /// Renames a resume in the library; its file is renamed with it. Do not rename a resume
    /// that has an open session: use [`Intent::RenameResume`](crate::Intent) there.
    pub fn rename(&self, id: &NodeId, name: &str) -> Result<()> {
        let name = name.trim();
        if name.is_empty() {
            return Err(SessionError::NotApplicable(
                "A resume needs a name".to_owned(),
            ));
        }
        let mut loaded = self.store.load(id)?;
        name.clone_into(&mut loaded.resume.name);
        self.store.save(&mut loaded.resume, loaded.revision)?;
        Ok(())
    }

    /// Moves a resume to the trash, where it stays 30 days. Works for a damaged file too.
    pub fn move_to_trash(&self, id: &NodeId) -> Result<()> {
        Ok(self.store.trash(id)?)
    }

    /// The trash, newest first.
    pub fn trash(&self) -> Result<Vec<TrashedResume>> {
        Ok(self.store.trashed()?)
    }

    /// Puts a resume back into the library; returns its file name.
    pub fn restore_from_trash(&self, id: &NodeId) -> Result<String> {
        Ok(self.store.restore_from_trash(id)?)
    }

    /// Opens a resume. A file that is gone is `Store(NotFound)` ("This resume is no longer where
    /// it was"; see [`Workspace::relink`]); a damaged one is `Store(Damaged)` ("This resume can't
    /// be opened"; see [`Workspace::saved_states`]).
    pub fn open_session(&self, id: &NodeId) -> Result<Session> {
        let loaded = self.store.load(id)?;
        Ok(Session::new(
            Shared {
                store: Arc::clone(&self.store),
                clock: Arc::clone(&self.clock),
                ids: self.ids.clone(),
                layouter: Arc::clone(&self.layouter),
            },
            loaded,
        ))
    }

    /// The saved states of a resume, also of one that cannot be opened.
    pub fn saved_states(&self, id: &NodeId) -> Result<Vec<SnapshotInfo>> {
        Ok(self.store.history(id)?)
    }

    /// Replaces a damaged or missing resume file with a saved state. The damaged bytes are kept
    /// next to the history.
    pub fn restore_saved_state(&self, id: &NodeId, snapshot: &SnapshotId) -> Result<()> {
        self.store.restore(id, snapshot)?;
        Ok(())
    }

    /// Points a resume whose file went missing at a copy of the file elsewhere.
    pub fn relink(&self, id: &NodeId, path: &Path, mode: RelinkMode) -> Result<()> {
        self.store.relink(id, path, mode)?;
        Ok(())
    }

    /// What the Storage line of the settings shows.
    pub fn stats(&self) -> Result<StoreStats> {
        Ok(self.store.stats()?)
    }

    /// Deletes history older than 90 days and trash older than 30. Run it when the app starts.
    pub fn clean_up(&self) -> Result<CleanUp> {
        Ok(CleanUp {
            snapshots: self.store.prune_history(HISTORY_RETENTION_DAYS)?,
            trashed: self.store.purge_trash(TRASH_RETENTION_DAYS)?,
        })
    }
}
