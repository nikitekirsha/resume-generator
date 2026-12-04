//! Pending imports: a source that was read into a draft the user has not confirmed yet.
//!
//! A draft is kept in `imports/<draft id>/` of the data folder: `draft.json` (the draft with its
//! doubts, the source kind, the file name and the time) and the original bytes beside it. It
//! is not a resume: the library lists it as "needs review" until [`Workspace::create_from_import`]
//! makes the resume or [`Workspace::discard_import`] throws the draft away. Closing the window
//! in between loses nothing.

use std::fs;
use std::path::PathBuf;

use jiff::Timestamp;
use rg_import::{
    DoubtId, ImportDraft, ImportOptions, ImportProgress, ImportSource, Resolution,
    import_with_progress,
};
use rg_model::{NodeId, SourceKind, is_plain_file_name};
use rg_store::IMPORTS_DIR;
use serde::{Deserialize, Serialize};

use crate::error::{Result, SessionError};
use crate::workspace::Workspace;

/// The format version of `draft.json` this build writes.
const PENDING_VERSION: u32 = 1;
const DRAFT_FILE: &str = "draft.json";

/// The title of an import that came without a file name (pasted text).
pub const UNTITLED_IMPORT: &str = "Untitled import";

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

/// A pending import as the library lists it ("Untitled import · needs review").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingListing {
    /// Identifies the draft.
    pub id: NodeId,
    /// The file name, or [`UNTITLED_IMPORT`].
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
            Self::Damaged { .. } => UNTITLED_IMPORT.to_owned(),
        }
    }
}

/// "6 sections, 2 need a look": what the library and the review say about a draft.
pub fn review_summary(sections: usize, to_check: usize) -> String {
    let sections_text = match sections {
        1 => "1 section".to_owned(),
        n => format!("{n} sections"),
    };
    match to_check {
        0 => sections_text,
        1 => format!("{sections_text}, 1 needs a look"),
        n => format!("{sections_text}, {n} need a look"),
    }
}

fn source_kind(source: &ImportSource) -> SourceKind {
    match source {
        ImportSource::Pdf(_) => SourceKind::Pdf,
        ImportSource::Docx(_) => SourceKind::Docx,
        ImportSource::Text(_) => SourceKind::Text,
        ImportSource::LinkedInZip(_) => SourceKind::LinkedInZip,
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
                    name: pending
                        .file_name
                        .clone()
                        .unwrap_or_else(|| UNTITLED_IMPORT.to_owned()),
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

    /// Accepts a doubt as it is (for example "keep the skills in one group") and saves the
    /// draft.
    pub fn dismiss_doubt(&self, id: &NodeId, doubt: DoubtId) -> Result<PendingImport> {
        self.resolve_doubt(id, doubt, Resolution::Dismiss)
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
        let mut resume = pending.draft.resume;
        if pending.source != SourceKind::Json {
            settings.apply_new_resume_defaults(&mut resume);
        }
        let resume_id = resume.id.clone();
        if let Some(original) = &original {
            self.store
                .put_asset(&resume_id, &original.file_name, &original.bytes)?;
        }
        if let Err(error) = self.create_from_draft(resume) {
            if let Some(original) = &original {
                let _ = self.store.remove_asset(&resume_id, &original.file_name);
            }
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
        let dir = self.draft_dir(id);
        if !dir.exists() {
            return Err(SessionError::UnknownImport(id.clone()));
        }
        fs::remove_dir_all(&dir).map_err(|source| SessionError::Io { path: dir, source })
    }

    fn save_pending(&self, pending: &PendingImport) -> Result<()> {
        let dir = self.draft_dir(&pending.id);
        let io = |path: PathBuf| move |source| SessionError::Io { path, source };
        fs::create_dir_all(&dir).map_err(io(dir.clone()))?;
        if let Some(original) = &pending.draft.original {
            rg_store::write_atomic(&dir, &original.file_name, &original.bytes)
                .map_err(io(dir.join(&original.file_name)))?;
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
        Ok(PendingImport {
            id: id.clone(),
            file_name: file.file_name,
            source: file.source,
            created: file.created,
            draft,
        })
    }
}
