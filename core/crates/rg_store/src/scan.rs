//! Reading the whole library from the root folder.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use jiff::Timestamp;
use rg_model::{Issue, NodeId, Resume, validate};
use serde_json::Value;

use crate::error::{Result, StoreError};
use crate::index::{INDEX_FILE, Index};
use crate::migrate::{MigrateError, migrate};
use crate::store::{LIBRARY_STATE_FILE, Store};

/// What the library shows for one readable resume.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResumeSummary {
    /// Resume id.
    pub id: NodeId,
    /// Title in the library.
    pub name: String,
    /// File name inside the root.
    pub file: String,
    /// Names of the versions, in order.
    pub versions: Vec<String>,
    /// When the resume was last saved.
    pub modified: Timestamp,
    /// Size of the file in bytes.
    pub size: u64,
}

/// One file of the library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LibraryEntry {
    /// A resume that can be opened.
    Resume(ResumeSummary),
    /// A file that cannot be used. `id` is known when the file still says it, or when the index
    /// remembers it; history can then be listed and a state restored.
    Damaged {
        /// File name inside the root.
        file: String,
        /// The resume the file belongs to, if known.
        id: Option<NodeId>,
    },
}

/// A resume file read and checked.
pub(crate) struct Parsed {
    pub(crate) resume: Resume,
    pub(crate) issues: Vec<Issue>,
}

/// Whether an issue makes the file unusable. The match is exhaustive on purpose: a new issue
/// kind in the model must be classified here.
///
/// Usable-with-issues: dangling references in versions, bad dates, unlisted languages, bad
/// accents, bad asset names. The session can show them and the user can fix them with ops.
/// Unusable: ids that are not unique or are reserved, and bodies that do not match their section
/// kind, because ops address nodes by id and layout trusts the body.
fn is_fatal(issue: &Issue) -> bool {
    match issue {
        Issue::UnsupportedSchemaVersion(_)
        | Issue::DuplicateId(_)
        | Issue::ReservedId(_)
        | Issue::BodyMismatch(_) => true,
        Issue::UnknownExcludedNode { .. }
        | Issue::NotExcludable { .. }
        | Issue::InvalidOverride { .. }
        | Issue::EmptyOverride { .. }
        | Issue::EmptyOptionalText(_)
        | Issue::TextInUnlistedLanguage { .. }
        | Issue::InvalidMonth(_)
        | Issue::DatesOutOfOrder(_)
        | Issue::DuplicateLanguage(_)
        | Issue::InvalidAssetName(_)
        | Issue::ExportedLanguageUnknown(_)
        | Issue::InvalidAccent { .. } => false,
    }
}

/// Parses, migrates and validates the bytes of a resume file. `file` only labels errors.
pub(crate) fn parse_resume(file: &str, bytes: &[u8]) -> Result<Parsed> {
    let damaged = |reason: String| StoreError::Damaged {
        file: file.to_owned(),
        reason,
    };
    let value: Value = serde_json::from_slice(bytes).map_err(|e| damaged(e.to_string()))?;
    let resume = migrate(value).map_err(|e| match e {
        MigrateError::UnsupportedVersion { found, supported } => StoreError::UnsupportedVersion {
            file: file.to_owned(),
            found,
            supported,
        },
        MigrateError::Invalid(reason) => damaged(reason),
    })?;
    let (fatal, issues): (Vec<_>, Vec<_>) = validate(&resume).into_iter().partition(is_fatal);
    if let Some(issue) = fatal.first() {
        return Err(damaged(issue.to_string()));
    }
    Ok(Parsed { resume, issues })
}

/// The `id` a JSON document claims, when it is JSON at all.
fn claimed_id(bytes: &[u8]) -> Option<NodeId> {
    let value: Value = serde_json::from_slice(bytes).ok()?;
    NodeId::parse(value.get("id")?.as_str()?).ok()
}

/// Reads one file of the root for a scan. A file that cannot be used keeps the id the file or
/// the old index gives for it.
fn read_scanned(path: &Path, file: &str, old: &Index) -> (u64, ScanState) {
    let Ok(bytes) = fs::read(path) else {
        let id = old.id_of_file(file).cloned();
        return (0, ScanState::Damaged { id });
    };
    let size = bytes.len() as u64;
    if let Ok(parsed) = parse_resume(file, &bytes) {
        return (size, ScanState::Readable(Box::new(parsed.resume)));
    }
    let id = claimed_id(&bytes).or_else(|| old.id_of_file(file).cloned());
    (size, ScanState::Damaged { id })
}

pub(crate) enum ScanState {
    Readable(Box<Resume>),
    Damaged { id: Option<NodeId> },
}

pub(crate) struct Scanned {
    pub(crate) file: String,
    pub(crate) size: u64,
    pub(crate) state: ScanState,
}

impl Store {
    /// Lists the library: every `*.json` file in the root, sorted by file name. Files that
    /// cannot be used appear as [`LibraryEntry::Damaged`], never as errors.
    pub fn list(&self) -> Result<Vec<LibraryEntry>> {
        Ok(self
            .scan()?
            .into_iter()
            .map(|scanned| match scanned.state {
                ScanState::Readable(resume) => LibraryEntry::Resume(ResumeSummary {
                    id: resume.id.clone(),
                    name: resume.name.clone(),
                    file: scanned.file,
                    versions: resume.versions.iter().map(|v| v.name.clone()).collect(),
                    modified: resume.modified,
                    size: scanned.size,
                }),
                ScanState::Damaged { id } => LibraryEntry::Damaged {
                    file: scanned.file,
                    id,
                },
            })
            .collect())
    }

    /// Reads every resume file and brings `index.json` up to date.
    pub(crate) fn scan(&self) -> Result<Vec<Scanned>> {
        let root = self.root();
        let old = Index::read(root);
        let mut names = Vec::new();
        for entry in fs::read_dir(root).map_err(StoreError::io(root))? {
            let entry = entry.map_err(StoreError::io(root))?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_resume_file = Path::new(&name)
                .extension()
                .is_some_and(|ext| ext == "json")
                && name != INDEX_FILE
                && name != LIBRARY_STATE_FILE
                && !name.starts_with('.')
                && entry.file_type().is_ok_and(|t| t.is_file());
            if is_resume_file {
                names.push(name);
            }
        }
        names.sort();

        let mut scanned = Vec::new();
        for file in names {
            let (size, state) = read_scanned(&root.join(&file), &file, &old);
            scanned.push(Scanned { file, size, state });
        }

        let mut index = old.clone();
        let mut readable_files: BTreeMap<&NodeId, Vec<&str>> = BTreeMap::new();
        for s in &scanned {
            if let ScanState::Readable(resume) = &s.state {
                readable_files.entry(&resume.id).or_default().push(&s.file);
            }
        }
        for (id, files) in &readable_files {
            let kept = old.file_of(id).filter(|f| files.contains(f));
            index.set((*id).clone(), (*kept.unwrap_or(files[0])).to_owned());
        }
        for s in &scanned {
            if let ScanState::Damaged { id: Some(id) } = &s.state
                && !readable_files.contains_key(id)
            {
                index.set(id.clone(), s.file.clone());
            }
        }
        if index != old {
            index.write(root)?;
        }
        Ok(scanned)
    }
}
