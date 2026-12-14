//! The workspace: the folder of resumes as the start screen sees it.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, RwLock};

use jiff::Timestamp;
use jiff::tz::TimeZone;
use rg_model::{IdSource, LangTag, NodeId, RandomIds, Resume, SourceKind, Text, Version, validate};
use rg_store::{
    Clock, HISTORY_RETENTION_DAYS, Loaded, SnapshotId, SnapshotInfo, Store, StoreStats,
    TRASH_RETENTION_DAYS,
};

use crate::error::{Result, SessionError};
use crate::examples::example_resumes;
use crate::history_list::{HistoryDay, history_days};
use crate::ids::SharedIds;
use crate::library_state::ResumeState;
use crate::pending::PendingItem;
use crate::pipeline::{
    EditorAids, SharedLayouter, check_version, layout_version, load_images, new_layouter,
};
use crate::session::{Session, Shared};
use crate::settings::Settings;
use crate::storage::Writes;
use crate::thumbnail::SharedThumbnails;
use crate::time::SharedClock;

/// The settings the workspace and its sessions read, shared so a change reaches every session.
pub(crate) type SharedSettings = Arc<RwLock<Settings>>;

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
    /// Whether the resume is archived.
    pub archived: bool,
    /// When the resume was last opened; `None` when it never was.
    pub last_opened: Option<Timestamp>,
    /// How the resume came in, when known ("Imported from PDF"): the kept original's kind, or
    /// what an import remembered.
    pub source: Option<SourceKind>,
    /// Whether an agent's proposal for the resume waits for review.
    pub proposal_waiting: bool,
}

/// One tile of the library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LibraryItem {
    /// A resume that can be opened.
    Resume(ResumeListing),
    /// An import waiting for review, or one whose files cannot be read.
    Pending(PendingItem),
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
    pub(crate) store: Arc<Store>,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) ids: SharedIds,
    pub(crate) layouter: SharedLayouter,
    pub(crate) settings: SharedSettings,
    /// Held while `library.json` is read, changed and written.
    pub(crate) state_lock: Arc<Mutex<()>>,
    pub(crate) thumbnails: SharedThumbnails,
    pub(crate) agents: crate::agent_access::AgentAccess,
    /// The gate of every write to the folder, which a restore or a move closes.
    pub(crate) writes: Arc<Writes>,
}

impl Workspace {
    /// Opens the data folder at `root`, creating it when missing. `clock` is the time of
    /// everything the core stamps: saves, snapshots, trash, file names.
    pub fn open(root: impl Into<PathBuf>, clock: impl Clock) -> Result<Self> {
        Self::open_with_shared_clock(root.into(), Arc::new(clock))
    }

    /// Opens the library found in the folder `root` with this workspace's clock and settings.
    /// Agents' proposals waiting here stay here: they are for this library's resumes.
    pub fn open_another(&self, root: impl Into<PathBuf>) -> Result<Self> {
        let other = Self::open_with_shared_clock(root.into(), Arc::clone(&self.clock))?;
        other.set_settings(&self.settings());
        Ok(other)
    }

    /// Opens this library at the folder `root` it moved to (see
    /// [`Workspace::move_data_folder`]), with this workspace's clock and settings and the
    /// agents' proposals waiting for review.
    pub fn open_moved(&self, root: impl Into<PathBuf>) -> Result<Self> {
        let moved = self.open_another(root)?;
        moved.agents.proposals.take_from(&self.agents.proposals);
        Ok(moved)
    }

    fn open_with_shared_clock(root: PathBuf, clock: Arc<dyn Clock>) -> Result<Self> {
        let store = Store::open(root, SharedClock(Arc::clone(&clock)))?;
        Ok(Self {
            store: Arc::new(store),
            clock,
            ids: SharedIds::new(RandomIds),
            layouter: new_layouter(),
            settings: SharedSettings::default(),
            state_lock: Arc::default(),
            thumbnails: SharedThumbnails::default(),
            agents: crate::agent_access::AgentAccess::default(),
            writes: Arc::default(),
        })
    }

    /// The settings this workspace works with: defaults for new resumes, import and backup
    /// choices, export options. They start as [`Settings::default`]; the caller loads the
    /// settings file and passes it to [`Workspace::set_settings`].
    pub fn settings(&self) -> Settings {
        self.settings
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Replaces the settings; open sessions see the new export options at their next export.
    pub fn set_settings(&self, settings: &Settings) {
        *self
            .settings
            .write()
            .unwrap_or_else(PoisonError::into_inner) = settings.normalized();
    }

    /// The same workspace with ids from `ids`; tests pass a seeded source.
    pub fn with_id_source(mut self, ids: impl IdSource + Send + 'static) -> Self {
        self.ids = SharedIds::new(ids);
        self
    }

    /// The time on the workspace's clock, which tests move by hand.
    pub fn now(&self) -> Timestamp {
        self.clock.now()
    }

    /// The data folder.
    pub fn root(&self) -> &Path {
        self.store.root()
    }

    /// Everything in the folder: the resumes, newest first, then the pending imports, then the
    /// files that cannot be used. Each version carries its screening score; scoring lays every
    /// version out, so call this off the interface thread for a large library. See
    /// [`Workspace::library_view`] for the sidebar's lists.
    pub fn library(&self) -> Result<Vec<LibraryItem>> {
        Ok(self.gather(None, "")?.items)
    }

    pub(crate) fn listing(
        &self,
        loaded: &Loaded,
        size: u64,
        now: Timestamp,
        remembered: &ResumeState,
        proposal_waiting: bool,
    ) -> ResumeListing {
        let resume = &loaded.resume;
        let lang = &resume.languages.primary;
        let images = load_images(&self.store, resume);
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
                    let layout = layout_version(
                        &self.layouter,
                        resume,
                        &version.id,
                        lang,
                        &EditorAids::default(),
                        &images,
                    );
                    let report = check_version(resume, &version.id, lang, now, &layout.report);
                    VersionListing {
                        id: version.id.clone(),
                        name: version.name.clone(),
                        score: report.score,
                    }
                })
                .collect(),
            archived: remembered.archived,
            last_opened: remembered.last_opened,
            source: Self::source_of(resume, remembered),
            proposal_waiting,
        }
    }

    pub(crate) fn next_id(&self) -> NodeId {
        self.ids.clone().next_id()
    }

    /// A new blank resume: the person's name, one language and one version, "Main". The
    /// library title is the name. Returns its id.
    pub fn create_blank(&self, name: &str, language: &LangTag) -> Result<NodeId> {
        let name = name.trim();
        let title = if name.is_empty() {
            rg_i18n::tr("Untitled resume").into_owned()
        } else {
            name.to_owned()
        };
        let mut resume = Resume::new(self.next_id(), &title, language.clone(), self.clock.now());
        if !name.is_empty() {
            resume.header.name = Text::of(language, name);
        }
        resume
            .versions
            .push(Version::new(self.next_id(), &rg_i18n::tr("Main")));
        self.settings().apply_new_resume_defaults(&mut resume);
        let _writing = self.writes.enter()?;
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
            draft
                .versions
                .push(Version::new(self.next_id(), &rg_i18n::tr("Main")));
        }
        let now = self.clock.now();
        draft.created = now;
        draft.modified = now;
        let _writing = self.writes.enter()?;
        self.store.create(&draft)?;
        Ok(draft.id)
    }

    /// Adds the example resumes when the library holds no resume, so a new library shows what the
    /// application does. Returns the ids of the examples, none when the library has resumes.
    pub fn add_examples_if_empty(&self) -> Result<Vec<NodeId>> {
        if !self.library()?.is_empty() {
            return Ok(Vec::new());
        }
        example_resumes()?
            .into_iter()
            .map(|mut example| {
                example.id = self.next_id();
                self.create_from_draft(example)
            })
            .collect()
    }

    /// Copies a resume as "<title> copy", with its photo and kept original. Returns the id of
    /// the copy.
    pub fn duplicate(&self, id: &NodeId) -> Result<NodeId> {
        let _writing = self.writes.enter()?;
        let source = self.store.load(id)?.resume;
        let mut copy = source.clone();
        copy.id = self.next_id();
        copy.name = rg_i18n::trf("{name} copy", &[("name", &source.name)]);
        copy.created = self.clock.now();
        copy.modified = copy.created;
        // A photo whose file is gone is left out of the copy, as every page leaves it out.
        if let Some(photo) = copy.header.photo.clone() {
            match self.store.read_asset(id, &photo.file) {
                Ok(bytes) => self.store.put_asset(&copy.id, &photo.file, &bytes)?,
                Err(_) => copy.header.photo = None,
            }
        }
        for file in copy.source.iter().map(|s| s.file.clone()) {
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
        let _writing = self.writes.enter()?;
        let mut loaded = self.store.load(id)?;
        name.clone_into(&mut loaded.resume.name);
        self.store.save(&mut loaded.resume, loaded.revision)?;
        Ok(())
    }

    /// Opens a resume. A file that is gone is `Store(NotFound)`; a damaged one is
    /// `Store(Damaged)`, whose saved states [`Workspace::saved_states`] lists.
    pub fn open_session(&self, id: &NodeId) -> Result<Session> {
        let session = self.load_session(id)?;
        // A resume that opens is worth more than a remembered time: a failed write is ignored.
        let _ = self.mark_opened(id);
        Ok(session)
    }

    /// Reads a resume into a session without remembering that it was opened: what a tool that
    /// works on a resume in the background (an agent) uses.
    pub(crate) fn load_session(&self, id: &NodeId) -> Result<Session> {
        let loaded = self.store.load(id)?;
        Ok(Session::new(
            Shared {
                store: Arc::clone(&self.store),
                clock: Arc::clone(&self.clock),
                ids: self.ids.clone(),
                layouter: Arc::clone(&self.layouter),
                settings: Arc::clone(&self.settings),
                writes: Arc::clone(&self.writes),
            },
            loaded,
        ))
    }

    /// The saved states of a resume, also of one that cannot be opened.
    pub fn saved_states(&self, id: &NodeId) -> Result<Vec<SnapshotInfo>> {
        Ok(self.store.history(id)?)
    }

    /// The saved states of a resume by day, as a list to restore one from shows them;
    /// `marked_with` names the keys of the command that marks a state.
    pub fn saved_state_days(
        &self,
        id: &NodeId,
        zone: &TimeZone,
        marked_with: &str,
    ) -> Result<Vec<HistoryDay>> {
        Ok(history_days(
            &self.saved_states(id)?,
            self.now(),
            zone,
            marked_with,
        ))
    }

    /// Replaces a damaged or missing resume file with a saved state. The damaged bytes are kept
    /// next to the history.
    pub fn restore_saved_state(&self, id: &NodeId, snapshot: &SnapshotId) -> Result<()> {
        let _writing = self.writes.enter()?;
        self.store.restore(id, snapshot)?;
        Ok(())
    }

    /// What the Storage line of the settings shows.
    pub fn stats(&self) -> Result<StoreStats> {
        Ok(self.store.stats()?)
    }

    /// Deletes history older than 90 days and trash older than 30. Run it when the app starts.
    pub fn clean_up(&self) -> Result<CleanUp> {
        let _writing = self.writes.enter()?;
        Ok(CleanUp {
            snapshots: self.store.prune_history(HISTORY_RETENTION_DAYS)?,
            trashed: self.store.purge_trash(TRASH_RETENTION_DAYS)?,
        })
    }
}
