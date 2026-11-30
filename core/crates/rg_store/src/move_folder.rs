//! Moving the data folder: copy, verify, then remove the old files.

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{Result, StoreError};
use crate::index::INDEX_FILE;
use crate::store::{ASSETS_DIR, HISTORY_DIR, IMPORTS_DIR, LIBRARY_STATE_FILE, Store, TRASH_DIR};
use crate::{LibraryEntry, SystemClock};

/// What [`move_data_folder`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveOutcome {
    /// Everything was copied and verified, and the old files were removed. Open the new folder.
    Moved {
        /// Files copied.
        files: usize,
    },
    /// The target already holds a library. Nothing was copied or removed; the caller can open
    /// that library instead.
    TargetHoldsLibrary {
        /// Resume files in it.
        resumes: usize,
    },
}

fn hidden(name: &str) -> bool {
    name.starts_with('.')
}

/// Moves the data folder `from` into the folder `to`.
///
/// When `to` has no files (it may not exist yet), every file of the store in `from` is copied
/// (the resume files, `index.json`, `library.json` and the assets, history, trash and imports
/// folders; hidden files and anything else, such as backups or the application's settings, stay), each copy is
/// compared byte for byte with its original, every resume is loaded from the copy, and only then
/// the old files are removed (and the old folder, if nothing else is left in it). When any check
/// fails, nothing is removed and [`StoreError::VerificationFailed`] is returned. When `to` holds
/// resumes it is left alone and [`MoveOutcome::TargetHoldsLibrary`] says so. A folder with other
/// files, the same folder, and nested folders are refused with [`StoreError::UnusableFolder`].
pub fn move_data_folder(from: &Path, to: &Path) -> Result<MoveOutcome> {
    fs::create_dir_all(to).map_err(StoreError::io(to))?;
    let source = fs::canonicalize(from).map_err(StoreError::io(from))?;
    let target = fs::canonicalize(to).map_err(StoreError::io(to))?;
    let refuse = |reason: &str| StoreError::UnusableFolder {
        path: target.clone(),
        reason: reason.to_owned(),
    };
    if source == target {
        return Err(refuse("this is the current data folder"));
    }
    if target.starts_with(&source) || source.starts_with(&target) {
        return Err(refuse("one folder is inside the other"));
    }
    let resumes = count_resume_files(&target)?;
    if resumes > 0 {
        return Ok(MoveOutcome::TargetHoldsLibrary { resumes });
    }
    if has_files(&target)? {
        return Err(refuse("the folder is not empty"));
    }

    let files = store_files(&source)?;
    for relative in &files {
        let to_path = target.join(relative);
        if let Some(parent) = to_path.parent() {
            fs::create_dir_all(parent).map_err(StoreError::io(parent))?;
        }
        fs::copy(source.join(relative), &to_path).map_err(StoreError::io(&to_path))?;
    }
    verify(&source, &target, &files)?;
    for relative in &files {
        let path = source.join(relative);
        fs::remove_file(&path).map_err(StoreError::io(&path))?;
    }
    remove_empty_dirs(&source);
    Ok(MoveOutcome::Moved { files: files.len() })
}

/// Every copy equals its original, and every resume of the original loads from the copy.
fn verify(source: &Path, target: &Path, files: &[PathBuf]) -> Result<()> {
    let failed = |file: &Path| StoreError::VerificationFailed {
        file: file.display().to_string(),
    };
    for relative in files {
        let original = fs::read(source.join(relative)).map_err(StoreError::io(source))?;
        let copy = fs::read(target.join(relative)).map_err(|_| failed(relative))?;
        if original != copy {
            return Err(failed(relative));
        }
    }
    let old = Store::open(source, SystemClock)?;
    let new = Store::open(target, SystemClock)?;
    for entry in old.list()? {
        if let LibraryEntry::Resume(summary) = entry {
            let copied = new
                .load(&summary.id)
                .map_err(|_| failed(Path::new(&summary.file)))?;
            if copied.file != summary.file {
                return Err(failed(Path::new(&summary.file)));
            }
        }
    }
    Ok(())
}

/// Resume files at the top of the folder: `*.json` other than the app's own files.
fn count_resume_files(dir: &Path) -> Result<usize> {
    let mut count = 0;
    for entry in fs::read_dir(dir).map_err(StoreError::io(dir))?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_json = Path::new(&name).extension().is_some_and(|e| e == "json");
        if is_json
            && !hidden(&name)
            && name != INDEX_FILE
            && name != LIBRARY_STATE_FILE
            && entry.file_type().is_ok_and(|t| t.is_file())
        {
            count += 1;
        }
    }
    Ok(count)
}

/// The files the store owns below `root`, relative to it.
fn store_files(root: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(root).map_err(StoreError::io(root))? {
        let entry = entry.map_err(StoreError::io(root))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let kind = entry.file_type().map_err(StoreError::io(&entry.path()))?;
        let is_json = Path::new(&name).extension().is_some_and(|e| e == "json");
        if kind.is_file() && is_json && !hidden(&name) {
            files.push(PathBuf::from(&name));
        } else if kind.is_dir()
            && [ASSETS_DIR, HISTORY_DIR, TRASH_DIR, IMPORTS_DIR].contains(&name.as_str())
        {
            list_files(root, Path::new(&name), &mut files)?;
        }
    }
    Ok(files)
}

/// Whether anything but folders and hidden files lies below `dir`.
fn has_files(dir: &Path) -> Result<bool> {
    let mut files = Vec::new();
    list_files(dir, Path::new(""), &mut files)?;
    Ok(!files.is_empty())
}

/// Files below `root/relative` as paths relative to `root`, without hidden files.
fn list_files(root: &Path, relative: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    let dir = root.join(relative);
    for entry in fs::read_dir(&dir).map_err(StoreError::io(&dir))? {
        let entry = entry.map_err(StoreError::io(&dir))?;
        let name = entry.file_name();
        if hidden(&name.to_string_lossy()) {
            continue;
        }
        let child = relative.join(&name);
        let kind = entry.file_type().map_err(StoreError::io(&entry.path()))?;
        if kind.is_dir() {
            list_files(root, &child, out)?;
        } else if kind.is_file() {
            out.push(child);
        }
    }
    Ok(())
}

/// Removes the folders below `dir` that are empty now, then `dir` itself when it is empty.
/// Folders that still hold something (hidden files, unknown files) stay.
fn remove_empty_dirs(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            remove_empty_dirs(&entry.path());
        }
    }
    // Not empty (hidden or unknown files stay) or already gone: both are fine.
    let _ = fs::remove_dir(dir);
}
