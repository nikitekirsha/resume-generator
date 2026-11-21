//! Files that belong to a resume: its photo and the kept original of an import.

use std::fs;
use std::io;
use std::path::PathBuf;

use rg_model::{NodeId, is_plain_file_name};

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
