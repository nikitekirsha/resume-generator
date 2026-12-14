//! Files that belong to a resume: its photo and the kept original of an import.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::PathBuf;

use rg_model::{NodeId, is_photo_file_name, is_plain_file_name};

use crate::error::{Result, StoreError};
use crate::fsutil::{remove_file_if_exists, write_atomic};
use crate::store::{ASSETS_DIR, Store};

impl Store {
    fn assets_dir(&self, id: &NodeId) -> PathBuf {
        self.root().join(ASSETS_DIR).join(id.as_str())
    }

    fn asset_file(&self, id: &NodeId, name: &str) -> Result<PathBuf> {
        if !is_plain_file_name(name) {
            return Err(StoreError::InvalidName(name.to_owned()));
        }
        Ok(self.assets_dir(id).join(name))
    }

    /// Stores (or replaces) the file `name` in the asset folder of a resume.
    pub fn put_asset(&self, id: &NodeId, name: &str, bytes: &[u8]) -> Result<()> {
        let path = self.asset_file(id, name)?;
        let dir = self.assets_dir(id);
        fs::create_dir_all(&dir).map_err(StoreError::io(&dir))?;
        write_atomic(&dir, name, bytes).map_err(StoreError::io(&path))
    }

    /// Where the asset is on disk, for loading it. [`StoreError::AssetNotFound`] when absent.
    pub fn asset_path(&self, id: &NodeId, name: &str) -> Result<PathBuf> {
        let path = self.asset_file(id, name)?;
        if path.is_file() {
            Ok(path)
        } else {
            Err(StoreError::AssetNotFound {
                id: id.clone(),
                name: name.to_owned(),
            })
        }
    }

    /// Reads an asset. [`StoreError::AssetNotFound`] when absent.
    pub fn read_asset(&self, id: &NodeId, name: &str) -> Result<Vec<u8>> {
        let path = self.asset_path(id, name)?;
        fs::read(&path).map_err(StoreError::io(&path))
    }

    /// Deletes the photo files nothing needs any more. A photo is never deleted when it is
    /// replaced or removed, so undo, redo and restoring a saved state find it; here, for each
    /// resume whose asset folder holds a photo file its current file does not name, those that
    /// no history snapshot of the resume names either are deleted. A resume with no photo file,
    /// or only the one it shows, costs no snapshot reading. A resume, or a snapshot, that
    /// cannot be read keeps all its photos. Returns how many files were deleted.
    pub fn remove_unreferenced_photos(&self) -> Result<usize> {
        let root = self.root().join(ASSETS_DIR);
        let entries = match fs::read_dir(&root) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(0),
            Err(e) => return Err(StoreError::io(&root)(e)),
        };
        let mut removed = 0;
        for entry in entries.flatten() {
            let Ok(id) = NodeId::parse(&entry.file_name().to_string_lossy()) else {
                continue;
            };
            for name in self.unreferenced_photos(&id)? {
                self.remove_asset(&id, &name)?;
                removed += 1;
            }
        }
        Ok(removed)
    }

    /// The photo files of a resume that neither it nor its history names.
    fn unreferenced_photos(&self, id: &NodeId) -> Result<BTreeSet<String>> {
        let dir = self.assets_dir(id);
        let mut photos: BTreeSet<String> = fs::read_dir(&dir)
            .map_err(StoreError::io(&dir))?
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| is_photo_file_name(name))
            .collect();
        if photos.is_empty() {
            return Ok(photos);
        }
        let Ok(current) = self.load(id) else {
            return Ok(BTreeSet::new());
        };
        if let Some(photo) = &current.resume.header.photo {
            photos.remove(&photo.file);
        }
        if photos.is_empty() {
            return Ok(photos);
        }
        for snapshot in self.history(id)? {
            let Ok(saved) = self.read_snapshot(id, &snapshot.id) else {
                return Ok(BTreeSet::new());
            };
            if let Some(photo) = &saved.header.photo {
                photos.remove(&photo.file);
            }
            if photos.is_empty() {
                break;
            }
        }
        Ok(photos)
    }

    /// Deletes an asset; one that is not there is not an error. An empty asset folder is removed.
    pub fn remove_asset(&self, id: &NodeId, name: &str) -> Result<()> {
        let path = self.asset_file(id, name)?;
        remove_file_if_exists(&path).map_err(StoreError::io(&path))?;
        match fs::remove_dir(self.assets_dir(id)) {
            Err(e)
                if e.kind() != io::ErrorKind::NotFound
                    && e.kind() != io::ErrorKind::DirectoryNotEmpty =>
            {
                Err(StoreError::io(&self.assets_dir(id))(e))
            }
            _ => Ok(()),
        }
    }
}
