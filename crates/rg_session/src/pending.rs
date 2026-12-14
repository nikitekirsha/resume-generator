//! Pending imports: a source that was read into a draft the user has not confirmed yet.
//!
//! A draft is kept in `imports/<draft id>/` of the data folder: `draft.json` (the draft with its
//! doubts, the source kind, the file name and the time) and the original bytes beside it. It
//! is not a resume: the library lists it as "needs review" until [`Workspace::create_from_import`]
//! makes the resume or [`Workspace::discard_import`] throws the draft away. Closing the window
//! in between loses nothing.

use rg_i18n::{tr, trn};
use std::fs;
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use rg_import::{
    DoubtId, ImportDraft, ImportOptions, ImportProgress, ImportSource, Resolution,
    import_with_progress,
};
use rg_model::{NodeId, SourceKind, is_plain_file_name};
use rg_scene::Images;
use rg_store::IMPORTS_DIR;
use serde::{Deserialize, Serialize};

use crate::error::{Result, SessionError};
use crate::workspace::Workspace;

/// The extensions of the files that can be imported, in lower case.
pub const IMPORT_EXTENSIONS: [&str; 5] = ["pdf", "docx", "json", "txt", "md"];

/// The format version of `draft.json` this build writes.
const PENDING_VERSION: u32 = 1;
const DRAFT_FILE: &str = "draft.json";

/// The title of an import that came without a file name (pasted text), in the interface
/// language.
pub fn untitled_import() -> String {
    tr("Untitled import").into_owned()
}

#[derive(Serialize, Deserialize)]
struct PendingFile {
    pending_version: u32,
    file_name: Option<String>,
    source: SourceKind,
    created: Timestamp,
    draft: ImportDraft,
}

/// A draft waiting for review.
#[derive(Debug, Clone, PartialEq)]
pub struct PendingImport {
    /// Identifies the draft in the data folder.
    pub id: NodeId,
    /// The name of the file it was read from, when it was a file.
    pub file_name: Option<String>,
    /// What kind of source it was read from.
    pub source: SourceKind,
    /// When it was read.
    pub created: Timestamp,
    /// The draft with its review and open doubts.
    pub draft: ImportDraft,
}

impl PendingImport {
    /// The pictures the review's page shows: the photo the draft brought, when it has one.
    pub fn images(&self) -> Images {
        let mut images = Images::new();
        if let Some(photo) = &self.draft.photo {
            images.insert_jpeg(photo.file_name.clone(), photo.bytes.clone());
        }
        images
    }
}

/// A pending import as the library lists it ("Untitled import · needs review").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingListing {
    /// Identifies the draft.
    pub id: NodeId,
    /// The file name, or [`untitled_import`].
    pub name: String,
    /// What kind of source it was read from.
    pub source: SourceKind,
    /// When it was read.
    pub created: Timestamp,
    /// Sections found.
    pub sections: usize,
    /// Rows of the review that need a look.
    pub to_check: usize,
}

/// A pending import in the library: readable, or damaged on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PendingItem {
    /// A draft that can be reviewed.
    Ready(PendingListing),
    /// A draft whose files cannot be read; it can be discarded.
    Damaged {
        /// Identifies the draft.
        id: NodeId,
        /// What is wrong.
        reason: String,
    },
}

impl PendingItem {
    /// The draft's id.
    pub fn id(&self) -> &NodeId {
        match self {
            Self::Ready(listing) => &listing.id,
            Self::Damaged { id, .. } => id,
        }
    }

    /// The name the library shows.
    pub fn name(&self) -> String {
        match self {
            Self::Ready(listing) => listing.name.clone(),
            Self::Damaged { .. } => untitled_import(),
        }
    }
}

/// "6 sections, 2 need a look": what the library and the review say about a draft.
pub fn review_summary(sections: usize, to_check: usize) -> String {
    let sections_text = trn(sections as u64, "{count} section", "{count} sections", &[]);
    match to_check {
        0 => sections_text,
        n => trn(
            n as u64,
            "{sections}, {count} needs a look",
            "{sections}, {count} need a look",
            &[("sections", &sections_text)],
        ),
    }
}

fn source_kind(source: &ImportSource) -> SourceKind {
    match source {
        ImportSource::Pdf(_) => SourceKind::Pdf,
        ImportSource::Docx(_) => SourceKind::Docx,
        ImportSource::Text(_) => SourceKind::Text,
        ImportSource::Json(_) => SourceKind::Json,
    }
}

impl Workspace {
    fn draft_dir(&self, id: &NodeId) -> PathBuf {
        self.root().join(IMPORTS_DIR).join(id.as_str())
    }

    /// Reads a source into a draft, detecting its language, and saves the draft as a pending
    /// import before returning it. `file_name` is shown in the library. `progress` hears the
    /// steps of reading. Failures are [`SessionError::Import`] with the typed reason: no text
    /// layer, unreadable or unsupported file, empty text; nothing is saved then.
    pub fn read_import(
        &self,
        source: ImportSource,
        file_name: Option<&str>,
        progress: &mut dyn FnMut(ImportProgress),
    ) -> Result<PendingImport> {
        let kind = source_kind(&source);
        let options = ImportOptions {
            now: self.clock.now(),
            language: None,
        };
        let draft = import_with_progress(source, &mut self.ids.clone(), &options, progress)?;
        let pending = PendingImport {
            id: self.next_id(),
            file_name: file_name
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .map(str::to_owned),
            source: kind,
            created: self.clock.now(),
            draft,
        };
        self.save_pending(&pending)?;
        Ok(pending)
    }

    /// Reads the file at `path` like [`Workspace::read_import`], taking its kind from the
    /// extension: `.pdf`, `.docx`, `.json`, or text (`.txt`, `.md`). Another extension is
    /// [`SessionError::UnsupportedImport`].
    pub fn read_import_file(
        &self,
        path: &Path,
        progress: &mut dyn FnMut(ImportProgress),
    ) -> Result<PendingImport> {
        let file_name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned());
        let extension = path
            .extension()
            .map_or_default(|extension| extension.to_string_lossy().to_lowercase());
        if !IMPORT_EXTENSIONS.contains(&extension.as_str()) {
            return Err(SessionError::UnsupportedImport(
                file_name.unwrap_or_default(),
            ));
        }
        let bytes = fs::read(path).map_err(|source| SessionError::Io {
            path: path.to_owned(),
            source,
        })?;
        let source = match extension.as_str() {
            "pdf" => ImportSource::Pdf(bytes),
            "docx" => ImportSource::Docx(bytes),
            "json" => ImportSource::Json(bytes),
            _ => ImportSource::Text(String::from_utf8_lossy(&bytes).into_owned()),
        };
        self.read_import(source, file_name.as_deref(), progress)
    }

    /// The pending imports, newest first. A draft whose files cannot be read is listed as
    /// damaged, not as an error.
    pub fn pending_imports(&self) -> Result<Vec<PendingItem>> {
        let dir = self.root().join(IMPORTS_DIR);
        let Ok(entries) = fs::read_dir(&dir) else {
            return Ok(Vec::new());
        };
        let mut items = Vec::new();
        for entry in entries.flatten() {
            let Ok(id) = NodeId::parse(&entry.file_name().to_string_lossy()) else {
                continue;
            };
            if !entry.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            items.push(match self.load_pending(&id) {
                Ok(pending) => PendingItem::Ready(PendingListing {
                    name: pending.file_name.clone().unwrap_or_else(untitled_import),
                    sections: pending.draft.stats.sections,
                    to_check: pending.draft.rows_to_check(),
                    id,
                    source: pending.source,
                    created: pending.created,
                }),
                Err(error) => PendingItem::Damaged {
                    id,
                    reason: error.to_string(),
                },
            });
        }
        items.sort_by(|a, b| {
            let created = |item: &PendingItem| match item {
                PendingItem::Ready(listing) => listing.created,
                PendingItem::Damaged { .. } => Timestamp::MIN,
            };
            (created(b), b.id()).cmp(&(created(a), a.id()))
        });
        Ok(items)
    }

    /// The draft with this id, for the review.
    pub fn pending_import(&self, id: &NodeId) -> Result<PendingImport> {
        self.load_pending(id)
    }

    /// Settles a doubt of a pending import with `resolution` (a confirmed or edited suggestion)
    /// and saves the draft. Returns the draft as it is now.
    pub fn resolve_doubt(
        &self,
        id: &NodeId,
        doubt: DoubtId,
        resolution: Resolution,
    ) -> Result<PendingImport> {
        let mut pending = self.load_pending(id)?;
        pending
            .draft
            .resolve(doubt, resolution, &mut self.ids.clone())?;
        self.save_pending(&pending)?;
        Ok(pending)
    }

    /// Drops the `index`-th group proposed for a doubt about grouping skills and saves the draft.
    /// The skills of the dropped group join a group called "Other"; see
    /// [`rg_import::ImportDraft::remove_proposed_group`].
    pub fn remove_proposed_group(
        &self,
        id: &NodeId,
        doubt: DoubtId,
        index: usize,
    ) -> Result<PendingImport> {
        let mut pending = self.load_pending(id)?;
        pending.draft.remove_proposed_group(doubt, index)?;
        self.save_pending(&pending)?;
        Ok(pending)
    }

    /// Makes the resume from a pending import and deletes the draft. Doubts the user has not
    /// settled take their suggestion (or are accepted as they are when there is none). The new
    /// resume gets the paper size, theme and date style of the settings, except a restored JSON
    /// backup, which keeps its own design. The original file is kept next to the resume when the
    /// settings say so. Returns the new resume's id.
    pub fn create_from_import(&self, id: &NodeId) -> Result<NodeId> {
        let _writing = self.writes.enter()?;
        let mut pending = self.load_pending(id)?;
        let mut ids = self.ids.clone();
        let open: Vec<_> = pending
            .draft
            .doubts()
            .map(|doubt| (doubt.id, doubt.suggestion.clone()))
            .collect();
        for (doubt, suggestion) in open {
            let applied = suggestion.is_some_and(|resolution| {
                pending.draft.resolve(doubt, resolution, &mut ids).is_ok()
            });
            if !applied {
                pending
                    .draft
                    .resolve(doubt, Resolution::Dismiss, &mut ids)?;
            }
        }
        let settings = self.settings();
        let original = if settings.import.keep_original {
            pending.draft.keep_original().cloned()
        } else {
            None
        };
        let mut resume = pending.draft.resume.clone();
        if pending.source != SourceKind::Json {
            settings.apply_new_resume_defaults(&mut resume);
        }
        let resume_id = resume.id.clone();
        let assets: Vec<(&str, &[u8])> = original
            .iter()
            .map(|original| (original.file_name.as_str(), original.bytes.as_slice()))
            .chain(
                pending
                    .draft
                    .photo
                    .iter()
                    .map(|photo| (photo.file_name.as_str(), photo.bytes.as_slice())),
            )
            .collect();
        let remove_assets = || {
            for (name, _) in &assets {
                let _ = self.store.remove_asset(&resume_id, name);
            }
        };
        for (name, bytes) in &assets {
            if let Err(error) = self.store.put_asset(&resume_id, name, bytes) {
                remove_assets();
                return Err(error.into());
            }
        }
        if let Err(error) = self.create_from_draft(resume) {
            remove_assets();
            return Err(error);
        }
        self.update_state(&resume_id, |state| {
            state.imported_from = Some(pending.source);
        })?;
        self.discard_import(id)?;
        Ok(resume_id)
    }

    /// Throws a pending import away, a damaged one too.
    pub fn discard_import(&self, id: &NodeId) -> Result<()> {
        let _writing = self.writes.enter()?;
        let dir = self.draft_dir(id);
        if !dir.exists() {
            return Err(SessionError::UnknownImport(id.clone()));
        }
        fs::remove_dir_all(&dir).map_err(|source| SessionError::Io { path: dir, source })
    }

    fn save_pending(&self, pending: &PendingImport) -> Result<()> {
        let _writing = self.writes.enter()?;
        let dir = self.draft_dir(&pending.id);
        let io = |path: PathBuf| move |source| SessionError::Io { path, source };
        fs::create_dir_all(&dir).map_err(io(dir.clone()))?;
        if let Some(original) = &pending.draft.original {
            rg_store::write_atomic(&dir, &original.file_name, &original.bytes)
                .map_err(io(dir.join(&original.file_name)))?;
        }
        if let Some(photo) = &pending.draft.photo {
            rg_store::write_atomic(&dir, &photo.file_name, &photo.bytes)
                .map_err(io(dir.join(&photo.file_name)))?;
        }
        // The bytes are in their own file; `draft.json` keeps only what describes them.
        let file = PendingFile {
            pending_version: PENDING_VERSION,
            file_name: pending.file_name.clone(),
            source: pending.source,
            created: pending.created,
            draft: pending.draft.clone(),
        };
        let mut json = serde_json::to_string_pretty(&file)?;
        json.push('\n');
        rg_store::write_atomic(&dir, DRAFT_FILE, json.as_bytes()).map_err(io(dir.join(DRAFT_FILE)))
    }

    fn load_pending(&self, id: &NodeId) -> Result<PendingImport> {
        let dir = self.draft_dir(id);
        if !dir.is_dir() {
            return Err(SessionError::UnknownImport(id.clone()));
        }
        let damaged = |reason: String| SessionError::DamagedImport {
            id: id.clone(),
            reason,
        };
        let bytes = fs::read(dir.join(DRAFT_FILE)).map_err(|e| damaged(e.to_string()))?;
        let file: PendingFile =
            serde_json::from_slice(&bytes).map_err(|e| damaged(e.to_string()))?;
        if file.pending_version > PENDING_VERSION {
            return Err(damaged(format!(
                "it was saved by a newer version (format {})",
                file.pending_version
            )));
        }
        let mut draft = file.draft;
        if let Some(original) = &mut draft.original {
            if !is_plain_file_name(&original.file_name) {
                return Err(damaged("the original has an unusable name".to_owned()));
            }
            original.bytes = fs::read(dir.join(&original.file_name))
                .map_err(|e| damaged(format!("the original file: {e}")))?;
        }
        // A photo that cannot be read is left out: the draft makes a resume without it.
        let photo = draft.photo.take().and_then(|mut photo| {
            let named = is_plain_file_name(&photo.file_name)
                && draft.resume.header.photo.as_ref().map(|p| &p.file) == Some(&photo.file_name);
            photo.bytes = fs::read(dir.join(&photo.file_name))
                .ok()
                .filter(|_| named)?;
            rg_photo::is_usable_jpeg(&photo.bytes).then_some(photo)
        });
        if photo.is_none() {
            draft.resume.header.photo = None;
        }
        draft.photo = photo;
        Ok(PendingImport {
            id: id.clone(),
            file_name: file.file_name,
            source: file.source,
            created: file.created,
            draft,
        })
    }
}
