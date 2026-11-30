//! `library.json`: what the library remembers about a resume that is not part of the resume.
//!
//! Archived and last opened live beside the resumes, not in them, so opening or archiving a
//! resume never changes its file or its history. A resume without an entry is "not archived,
//! never opened". Entries of resumes that no longer exist (not in the library and not in the
//! trash) are dropped when the library is read.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use jiff::Timestamp;
use rg_model::{NodeId, SourceKind};
use rg_store::LIBRARY_STATE_FILE;
use serde::{Deserialize, Serialize};

use crate::error::{Result, SessionError};

/// The format version this build writes.
const LIBRARY_STATE_VERSION: u32 = 1;

/// What is remembered about one resume.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct ResumeState {
    /// Hidden from "All resumes" and listed under "Archived".
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub archived: bool,
    /// When the resume was last opened.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_opened: Option<Timestamp>,
    /// What the resume was imported from; known even when the original file was not kept.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub imported_from: Option<SourceKind>,
}

impl ResumeState {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// The content of `library.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct LibraryState {
    pub library_version: u32,
    pub resumes: BTreeMap<NodeId, ResumeState>,
}

impl Default for LibraryState {
    fn default() -> Self {
        Self {
            library_version: LIBRARY_STATE_VERSION,
            resumes: BTreeMap::new(),
        }
    }
}

impl LibraryState {
    /// Reads the file; a missing or unreadable one is empty.
    pub(crate) fn read(root: &Path) -> Self {
        fs::read(root.join(LIBRARY_STATE_FILE))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub(crate) fn write(&self, root: &Path) -> Result<()> {
        let mut json = serde_json::to_string_pretty(self)?;
        json.push('\n');
        rg_store::write_atomic(root, LIBRARY_STATE_FILE, json.as_bytes()).map_err(|source| {
            SessionError::Io {
                path: root.join(LIBRARY_STATE_FILE),
                source,
            }
        })
    }

    /// What is remembered about `id`.
    pub(crate) fn of(&self, id: &NodeId) -> ResumeState {
        self.resumes.get(id).cloned().unwrap_or_default()
    }

    /// Changes the entry of `id`; an entry that says nothing is removed.
    pub(crate) fn update(&mut self, id: &NodeId, change: impl FnOnce(&mut ResumeState)) {
        let mut state = self.of(id);
        change(&mut state);
        if state.is_default() {
            self.resumes.remove(id);
        } else {
            self.resumes.insert(id.clone(), state);
        }
    }

    /// Drops the entries of ids not in `known`; returns whether anything was dropped.
    pub(crate) fn retain_known(&mut self, known: &BTreeSet<NodeId>) -> bool {
        let before = self.resumes.len();
        self.resumes.retain(|id, _| known.contains(id));
        self.resumes.len() != before
    }
}
