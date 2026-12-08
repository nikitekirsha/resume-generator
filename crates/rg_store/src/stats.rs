//! Numbers for the Storage line of the settings.

use std::fs;
use std::path::Path;

use crate::error::{Result, StoreError};
use crate::scan::ScanState;
use crate::store::Store;

/// "3 resumes · 7 versions · 41 MB · 126 history snapshots".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StoreStats {
    /// Resume files that can be opened.
    pub resumes: usize,
    /// Versions in those resumes.
    pub versions: usize,
    /// Size of everything in the root (resumes, assets, history, trash, index), in bytes.
    pub bytes: u64,
    /// Snapshots in the history.
    pub snapshots: usize,
}

impl Store {
    /// Counts what the store holds.
    pub fn stats(&self) -> Result<StoreStats> {
        let mut stats = StoreStats {
            snapshots: self.count_snapshots()?,
            bytes: folder_size(self.root())?,
            ..StoreStats::default()
        };
        for scanned in self.scan()? {
            if let ScanState::Readable(resume) = scanned.state {
                stats.resumes += 1;
                stats.versions += resume.versions.len();
            }
        }
        Ok(stats)
    }
}

fn folder_size(dir: &Path) -> Result<u64> {
    let mut total = 0;
    for entry in fs::read_dir(dir).map_err(StoreError::io(dir))? {
        let entry = entry.map_err(StoreError::io(dir))?;
        let kind = entry.file_type().map_err(StoreError::io(&entry.path()))?;
        if kind.is_dir() {
            total += folder_size(&entry.path())?;
        } else if kind.is_file() {
            total += entry
                .metadata()
                .map_err(StoreError::io(&entry.path()))?
                .len();
        }
    }
    Ok(total)
}
