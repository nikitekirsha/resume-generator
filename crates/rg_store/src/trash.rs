//! The trash: deleted resumes kept for 30 days.
//!
//! `trash/<resume id>/` holds the resume's JSON under its file name, its `assets` folder and
//! `meta.json` (`deleted_at`, file name, resume name). History stays in `history/<id>/`.

use std::fs;
use std::io;
use std::path::PathBuf;

use jiff::{SignedDuration, Timestamp};
use rg_model::NodeId;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{Result, StoreError};
use crate::fsutil::{remove_dir_all_if_exists, sync_dir, write_atomic};
use crate::index::Index;
use crate::store::{ASSETS_DIR, Store, TRASH_DIR};

const META_FILE: &str = "meta.json";

/// A deleted resume, as the Trash lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrashedResume {
    /// Resume id.
    pub id: NodeId,
    /// Title the resume had.
    pub name: String,
    /// File name the resume had in the root.
    pub file: String,
    /// When it was moved to the trash.
    pub deleted_at: Timestamp,
}

#[derive(Serialize, Deserialize)]
struct Meta {
    deleted_at: Timestamp,
    file: String,
    name: String,
}

impl Store {
    fn trash_dir(&self, id: &NodeId) -> PathBuf {
        self.root().join(TRASH_DIR).join(id.as_str())
    }

    /// Moves a resume (its file and its assets) to the trash. Works for a damaged file too. An
    /// older trash entry of the same resume (one brought back by a backup, say) is replaced.
    /// When a step fails, the steps before it are undone: the resume stays in the library with
    /// its assets, and an older entry stays in the trash.
    pub fn trash(&self, id: &NodeId) -> Result<()> {
        let file = self.locate(id)?;
        let bytes = self.read_file(&file)?;
        let name = serde_json::from_slice::<Value>(&bytes)
            .ok()
            .and_then(|v| v.get("name")?.as_str().map(str::to_owned))
            .unwrap_or_else(|| file.trim_end_matches(".json").to_owned());

        let dir = self.trash_dir(id);
        // Hidden, so the trash does not list it while it waits.
        let older = self.root().join(TRASH_DIR).join(format!(".{id}.older"));
        remove_dir_all_if_exists(&older).map_err(StoreError::io(&older))?;
        let had_older = dir.exists();
        if had_older {
            fs::rename(&dir, &older).map_err(StoreError::io(&dir))?;
        }
        let meta = Meta {
            deleted_at: self.clock.now(),
            file: file.clone(),
            name,
        };
        if let Err(error) = self.move_into_trash(id, &file, &meta) {
            let _ = remove_dir_all_if_exists(&dir);
            if had_older {
                let _ = fs::rename(&older, &dir);
            }
            return Err(error);
        }
        if had_older {
            // The new entry is complete; an older one left behind is only taking space.
            let _ = remove_dir_all_if_exists(&older);
        }
        let mut index = Index::read(self.root());
        index.remove(id);
        index.write(self.root())
    }

    /// Makes the trash entry of `id` and moves the resume's assets and then its file into it.
    /// When moving the file fails, the assets go back.
    fn move_into_trash(&self, id: &NodeId, file: &str, meta: &Meta) -> Result<()> {
        let dir = self.trash_dir(id);
        fs::create_dir_all(&dir).map_err(StoreError::io(&dir))?;
        let meta = serde_json::to_string_pretty(meta)?;
        write_atomic(&dir, META_FILE, meta.as_bytes()).map_err(StoreError::io(&dir))?;
        let assets = self.root().join(ASSETS_DIR).join(id.as_str());
        let trashed_assets = dir.join(ASSETS_DIR);
        let moved_assets = assets.exists();
        if moved_assets {
            fs::rename(&assets, &trashed_assets).map_err(StoreError::io(&assets))?;
        }
        let source = self.path(file);
        if let Err(error) = fs::rename(&source, dir.join(file)) {
            if moved_assets {
                let _ = fs::rename(&trashed_assets, &assets);
            }
            return Err(StoreError::io(&source)(error));
        }
        sync_dir(self.root()).map_err(StoreError::io(self.root()))
    }

    /// Whether the trash holds a resume with `id`.
    pub(crate) fn is_trashed(&self, id: &NodeId) -> bool {
        self.trash_dir(id).join(META_FILE).is_file()
    }

    /// The trash, newest deletion first. Folders without a readable `meta.json` are skipped.
    pub fn trashed(&self) -> Result<Vec<TrashedResume>> {
        let mut out: Vec<_> = self
            .trash_entries()?
            .into_iter()
            .map(|(id, meta)| TrashedResume {
                id,
                name: meta.name,
                file: meta.file,
                deleted_at: meta.deleted_at,
            })
            .collect();
        out.sort_by(|a, b| (b.deleted_at, &b.id).cmp(&(a.deleted_at, &a.id)));
        Ok(out)
    }

    /// Puts a resume back into the library. If its old file name is taken by now, a free name
    /// derived from its title is used. Returns the file name.
    pub fn restore_from_trash(&self, id: &NodeId) -> Result<String> {
        let dir = self.trash_dir(id);
        let meta: Meta = fs::read(dir.join(META_FILE))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .ok_or_else(|| StoreError::NotInTrash(id.clone()))?;
        let mut index = Index::read(self.root());
        let assets_back = self.root().join(ASSETS_DIR).join(id.as_str());
        if assets_back.exists() {
            return Err(StoreError::AlreadyExists(format!("assets of {id}")));
        }
        let file = if !self.path(&meta.file).exists() && !index.claimed_by_other(&meta.file, id) {
            meta.file.clone()
        } else {
            self.free_file(&meta.name, id, &index)
        };
        let from = dir.join(&meta.file);
        fs::rename(&from, self.path(&file)).map_err(StoreError::io(&from))?;
        let assets = dir.join(ASSETS_DIR);
        if assets.exists() {
            fs::rename(&assets, &assets_back).map_err(StoreError::io(&assets))?;
        }
        remove_dir_all_if_exists(&dir).map_err(StoreError::io(&dir))?;
        sync_dir(self.root()).map_err(StoreError::io(self.root()))?;
        index.set(id.clone(), file.clone());
        index.write(self.root())?;
        Ok(file)
    }

    /// Deletes a resume in the trash for good, with its history.
    pub fn delete_from_trash(&self, id: &NodeId) -> Result<()> {
        let dir = self.trash_dir(id);
        if !dir.join(META_FILE).is_file() {
            return Err(StoreError::NotInTrash(id.clone()));
        }
        remove_dir_all_if_exists(&dir).map_err(StoreError::io(&dir))?;
        self.remove_history_of(id)
    }

    /// Deletes for good the resumes that have been in the trash longer than `older_than_days`
    /// days (see [`TRASH_RETENTION_DAYS`](crate::TRASH_RETENTION_DAYS)), with their history.
    /// Returns how many.
    pub fn purge_trash(&self, older_than_days: u32) -> Result<usize> {
        let cutoff = self
            .clock
            .now()
            .checked_sub(SignedDuration::from_hours(24 * i64::from(older_than_days)))
            .unwrap_or(Timestamp::MIN);
        let mut purged = 0;
        for (id, meta) in self.trash_entries()? {
            if meta.deleted_at < cutoff {
                let dir = self.trash_dir(&id);
                remove_dir_all_if_exists(&dir).map_err(StoreError::io(&dir))?;
                self.remove_history_of(&id)?;
                purged += 1;
            }
        }
        Ok(purged)
    }

    fn trash_entries(&self) -> Result<Vec<(NodeId, Meta)>> {
        let root = self.root().join(TRASH_DIR);
        let entries = match fs::read_dir(&root) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => {
                return Err(StoreError::Io {
                    path: root,
                    source: e,
                });
            }
        };
        let mut out = Vec::new();
        for entry in entries.flatten() {
            let Ok(id) = NodeId::parse(&entry.file_name().to_string_lossy()) else {
                continue;
            };
            let meta = fs::read(entry.path().join(META_FILE))
                .ok()
                .and_then(|bytes| serde_json::from_slice::<Meta>(&bytes).ok());
            if let Some(meta) = meta {
                out.push((id, meta));
            }
        }
        Ok(out)
    }
}
