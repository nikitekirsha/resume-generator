//! Restoring from a backup ZIP: resumes the library lacks are added, the others are replaced
//! after their current state has been kept.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path, PathBuf};

use rg_model::{NodeId, Resume, is_plain_file_name};
use zip::ZipArchive;

use crate::error::{Result, StoreError};
use crate::fsutil::write_atomic;
use crate::history::SnapshotReason;
use crate::index::INDEX_FILE;
use crate::revision::Revision;
use crate::scan::{ScanState, parse_resume};
use crate::store::{ASSETS_DIR, HISTORY_DIR, IMPORTS_DIR, LIBRARY_STATE_FILE, Store};

/// A resume a restore touched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoredResume {
    /// Resume id.
    pub id: NodeId,
    /// Title in the library.
    pub name: String,
}

/// What [`Store::restore_from_backup`] did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BackupRestore {
    /// Resumes the library did not have.
    pub added: Vec<RestoredResume>,
    /// Resumes whose current state was snapshotted and then replaced by the backup's.
    pub replaced: Vec<RestoredResume>,
    /// Resume files of the backup that cannot be read (damaged or from a newer version).
    pub unreadable: Vec<String>,
}

/// What a path inside the archive is.
enum Entry {
    /// `<file>.json` at the top level, other than the app's own files.
    Resume(String),
    /// `assets/<resume id>/<file>`.
    Asset(NodeId, String),
    /// `history/<resume id>/<file>`.
    History(NodeId, String),
    /// `imports/<draft id>/<file>`.
    Import(String, String),
    /// Anything else (the index, the library state, unknown files).
    Ignored,
}

fn classify(path: &Path) -> Entry {
    let parts: Vec<String> = path
        .components()
        .filter_map(|c| match c {
            Component::Normal(part) => Some(part.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    let plain = |name: &str| is_plain_file_name(name) && !name.starts_with('.');
    match parts.as_slice() {
        [file]
            if plain(file)
                && Path::new(file).extension().is_some_and(|e| e == "json")
                && file != INDEX_FILE
                && file != LIBRARY_STATE_FILE =>
        {
            Entry::Resume(file.clone())
        }
        [dir, owner, file] if plain(file) => match (dir.as_str(), NodeId::parse(owner)) {
            (ASSETS_DIR, Ok(id)) => Entry::Asset(id, file.clone()),
            (HISTORY_DIR, Ok(id)) => Entry::History(id, file.clone()),
            (IMPORTS_DIR, _) if plain(owner) => Entry::Import(owner.clone(), file.clone()),
            _ => Entry::Ignored,
        },
        _ => Entry::Ignored,
    }
}

fn zip_error(path: &Path, error: &dyn std::fmt::Display) -> StoreError {
    StoreError::Damaged {
        file: path.display().to_string(),
        reason: error.to_string(),
    }
}

impl Store {
    /// Restores the resumes of a backup made by [`Store::backup_to`]. A resume the library does
    /// not have is added with its assets and history. A resume the library has is replaced when
    /// the backup's file differs, and only after its current state went to the history as
    /// [`SnapshotReason::BeforeRestore`] (the bytes of a damaged file are kept next to the
    /// history). Pending imports the folder lacks come back too. Resume files that cannot be read
    /// are listed, not fatal.
    pub fn restore_from_backup(&self, zip_path: &Path) -> Result<BackupRestore> {
        let file = File::open(zip_path).map_err(StoreError::io(zip_path))?;
        let mut archive = ZipArchive::new(file).map_err(|e| zip_error(zip_path, &e))?;
        let mut entries = Vec::new();
        for index in 0..archive.len() {
            let item = archive
                .by_index(index)
                .map_err(|e| zip_error(zip_path, &e))?;
            if let (true, Some(name)) = (item.is_file(), item.enclosed_name()) {
                entries.push((index, classify(&name)));
            }
        }
        let mut read = |index: usize| -> Result<Vec<u8>> {
            let mut item = archive
                .by_index(index)
                .map_err(|e| zip_error(zip_path, &e))?;
            let mut bytes = Vec::new();
            item.read_to_end(&mut bytes)
                .map_err(StoreError::io(zip_path))?;
            Ok(bytes)
        };

        let mut current: BTreeMap<NodeId, Option<String>> = BTreeMap::new();
        for scanned in self.scan()? {
            match scanned.state {
                ScanState::Readable(resume) => {
                    current.insert(resume.id, Some(scanned.file));
                }
                ScanState::Damaged { id: Some(id) } => {
                    current.entry(id).or_insert(None);
                }
                ScanState::Damaged { id: None } => {}
            }
        }

        let drafts_before: BTreeSet<String> = fs::read_dir(self.root().join(IMPORTS_DIR))
            .map(|entries| {
                entries
                    .flatten()
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        let mut report = BackupRestore::default();
        let mut touched: BTreeMap<NodeId, bool> = BTreeMap::new();
        for (index, entry) in &entries {
            let Entry::Resume(file) = entry else { continue };
            let bytes = read(*index)?;
            let Ok(parsed) = parse_resume(file, &bytes) else {
                report.unreadable.push(file.clone());
                continue;
            };
            let restored = RestoredResume {
                id: parsed.resume.id.clone(),
                name: parsed.resume.name.clone(),
            };
            match current.get(&restored.id) {
                None => {
                    self.create(&parsed.resume)?;
                    touched.insert(restored.id.clone(), true);
                    report.added.push(restored);
                }
                Some(existing) => {
                    if self.replace_with(existing.as_deref(), &parsed.resume, &bytes)? {
                        touched.insert(restored.id.clone(), false);
                        report.replaced.push(restored);
                    }
                }
            }
        }

        for (index, entry) in &entries {
            match entry {
                Entry::Asset(id, name) if touched.contains_key(id) => {
                    self.put_asset(id, name, &read(*index)?)?;
                }
                Entry::History(id, name) if touched.get(id) == Some(&true) => {
                    let dir = self.root().join(HISTORY_DIR).join(id.as_str());
                    write_into(&dir, name, &read(*index)?)?;
                }
                Entry::Import(draft, name) if !drafts_before.contains(draft) => {
                    let dir = self.root().join(IMPORTS_DIR).join(draft);
                    write_into(&dir, name, &read(*index)?)?;
                }
                _ => {}
            }
        }
        Ok(report)
    }

    /// Replaces the file of an existing resume by the backup's version unless it is the same
    /// bytes. Returns whether anything changed.
    fn replace_with(&self, file: Option<&str>, backup: &Resume, bytes: &[u8]) -> Result<bool> {
        let Some(file) = file else {
            // The id is known but its file is damaged: keep the bytes, then write the backup's.
            let located = self.locate(&backup.id)?;
            self.keep_damaged_bytes(&backup.id, &located)?;
            self.write_resume(backup, Some(&located))?;
            return Ok(true);
        };
        let now = self.load_file(file)?;
        if now.revision == Revision::of(bytes) {
            return Ok(false);
        }
        self.snapshot(&now.resume, SnapshotReason::BeforeRestore, None)?;
        self.write_resume(backup, Some(file))?;
        Ok(true)
    }
}

fn write_into(dir: &Path, name: &str, bytes: &[u8]) -> Result<()> {
    fs::create_dir_all(dir).map_err(StoreError::io(dir))?;
    write_atomic(dir, name, bytes).map_err(StoreError::io(&PathBuf::from(dir).join(name)))
}
