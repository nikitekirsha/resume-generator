//! Backups: one ZIP with everything.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use jiff::tz::TimeZone;
use zip::CompressionMethod;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use crate::error::{Result, StoreError};
use crate::fsutil::{remove_file_if_exists, sync_dir};
use crate::store::{Store, TRASH_DIR};
use crate::timestamp::backup_stamp;

const NAME_PREFIX: &str = "Resume Generator backup ";
const NAME_SUFFIX: &str = ".zip";
/// The folder inside the data folder that exports go to unless the settings name another. The
/// files there are made from the resumes again at any time, so backups leave it out.
pub const EXPORTS_DIR: &str = "exports";

impl Store {
    /// Writes `Resume Generator backup <yyyy-mm-dd hhmm>.zip`, the time as it reads in `zone`,
    /// into `dir`, creating the folder when needed. The archive holds every resume file, the
    /// index, assets and history, with paths relative to the root; the trash and the exports are
    /// left out. A backup made in the same minute replaces the earlier one. Returns the path of
    /// the archive.
    pub fn backup_to(&self, dir: &Path, zone: &TimeZone) -> Result<PathBuf> {
        fs::create_dir_all(dir).map_err(StoreError::io(dir))?;
        let name = format!(
            "{NAME_PREFIX}{}{NAME_SUFFIX}",
            backup_stamp(self.clock.now(), zone)
        );
        let target = dir.join(&name);
        let partial = dir.join(format!(".{name}.part"));
        let result = self
            .write_archive(&partial, dir)
            .and_then(|()| fs::rename(&partial, &target).map_err(StoreError::io(&target)));
        if result.is_err() {
            let _ = remove_file_if_exists(&partial);
        }
        result?;
        sync_dir(dir).map_err(StoreError::io(dir))?;
        Ok(target)
    }

    fn write_archive(&self, path: &Path, backup_dir: &Path) -> Result<()> {
        let skip = fs::canonicalize(backup_dir).unwrap_or_else(|_| backup_dir.to_owned());
        let mut files = Vec::new();
        collect_files(self.root(), Path::new(""), &skip, &mut files)?;
        files.sort();

        let file = File::create(path).map_err(StoreError::io(path))?;
        let mut zip = ZipWriter::new(file);
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .unix_permissions(0o644);
        for relative in files {
            let archive_name = relative
                .components()
                .map(|c| c.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/");
            let source = self.root().join(&relative);
            zip.start_file(archive_name, options)
                .map_err(|e| zip_error(path, e))?;
            let mut input = File::open(&source).map_err(StoreError::io(&source))?;
            io::copy(&mut input, &mut zip).map_err(StoreError::io(path))?;
        }
        let file = zip.finish().map_err(|e| zip_error(path, e))?;
        file.sync_all().map_err(StoreError::io(path))
    }
}

fn zip_error(path: &Path, error: zip::result::ZipError) -> StoreError {
    StoreError::Io {
        path: path.to_owned(),
        source: io::Error::other(error),
    }
}

/// Files below `root/relative`, relative to `root`, without hidden and temporary files, the
/// trash, the exports and the folder the backup is written to.
fn collect_files(root: &Path, relative: &Path, skip: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    let dir = root.join(relative);
    for entry in fs::read_dir(&dir).map_err(StoreError::io(&dir))? {
        let entry = entry.map_err(StoreError::io(&dir))?;
        let name = entry.file_name();
        let lossy = name.to_string_lossy();
        let top = relative.as_os_str().is_empty();
        if lossy.starts_with('.') || (top && (lossy == TRASH_DIR || lossy == EXPORTS_DIR)) {
            continue;
        }
        let child = relative.join(&name);
        let kind = entry.file_type().map_err(StoreError::io(&entry.path()))?;
        if kind.is_dir() {
            if fs::canonicalize(entry.path()).is_ok_and(|p| p == skip) {
                continue;
            }
            collect_files(root, &child, skip, out)?;
        } else if kind.is_file() {
            out.push(child);
        }
    }
    Ok(())
}

/// Deletes all but the `keep` newest backups in `dir` and returns how many it deleted. Only
/// files named like [`Store::backup_to`] names them are considered; the newest is the one
/// written last. The time in a name is local time, which a clock change or a trip turns around,
/// so it only orders backups written at the same moment.
pub fn prune_backups(dir: &Path, keep: usize) -> Result<usize> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(0),
        Err(e) => return Err(StoreError::io(dir)(e)),
    };
    let mut backups: Vec<(SystemTime, PathBuf)> = entries
        .flatten()
        .filter(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.starts_with(NAME_PREFIX)
                && name.ends_with(NAME_SUFFIX)
                && e.file_type().is_ok_and(|t| t.is_file())
        })
        .map(|e| {
            let written = e
                .metadata()
                .and_then(|meta| meta.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH);
            (written, e.path())
        })
        .collect();
    backups.sort();
    let surplus = backups.len().saturating_sub(keep);
    for (_, path) in &backups[..surplus] {
        remove_file_if_exists(path).map_err(StoreError::io(path))?;
    }
    Ok(surplus)
}
