//! `index.json`: which file holds which resume.
//!
//! The index is a cache that scanning rebuilds, with one job a scan cannot do: a file too
//! damaged to say which resume it holds is still mapped to its id, so its history stays reachable.
//! Entries for files that have disappeared are kept so the store can report the resume as
//! missing (and point at its old location) instead of unknown.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use rg_model::NodeId;

use crate::error::{Result, StoreError};
use crate::fsutil::write_atomic;

pub(crate) const INDEX_FILE: &str = "index.json";

/// Resume id to file name inside the root.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Index(BTreeMap<NodeId, String>);

impl Index {
    /// Reads the index; a missing or unreadable one is empty and gets rebuilt by the next scan.
    pub(crate) fn read(root: &Path) -> Self {
        fs::read(root.join(INDEX_FILE))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .map(Self)
            .unwrap_or_default()
    }

    pub(crate) fn write(&self, root: &Path) -> Result<()> {
        let mut json = serde_json::to_string_pretty(&self.0)?;
        json.push('\n');
        write_atomic(root, INDEX_FILE, json.as_bytes())
            .map_err(StoreError::io(&root.join(INDEX_FILE)))
    }

    pub(crate) fn file_of(&self, id: &NodeId) -> Option<&str> {
        self.0.get(id).map(String::as_str)
    }

    pub(crate) fn id_of_file(&self, file: &str) -> Option<&NodeId> {
        self.0.iter().find(|(_, f)| *f == file).map(|(id, _)| id)
    }

    /// Whether another resume than `owner` has claimed `file`.
    pub(crate) fn claimed_by_other(&self, file: &str, owner: &NodeId) -> bool {
        self.id_of_file(file).is_some_and(|id| id != owner)
    }

    pub(crate) fn set(&mut self, id: NodeId, file: String) {
        self.0.insert(id, file);
    }

    pub(crate) fn remove(&mut self, id: &NodeId) {
        self.0.remove(id);
    }
}
