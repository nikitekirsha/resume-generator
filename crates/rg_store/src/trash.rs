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
    /// its assets, and an older entry stays in the trash. A step that cannot be undone leaves
    /// the resume in the trash, never nowhere.
    pub fn trash(&self, id: &NodeId) -> Result<()> {
        let file = self.locate(id)?;
        let bytes = self.read_file(&file)?;
        let name = serde_json::from_slice::<Value>(&bytes)
            .ok()
            .and_then(|v| v.get("name")?.as_str().map(str::to_owned))
            .unwrap_or_else(|| file.trim_end_matches(".json").to_owned());

        let dir = self.trash_dir(id);
        let older = self.older_entry(id);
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
            // Only an entry that holds nothing of the resume any more is thrown away.
            if !dir.join(&file).exists() && !dir.join(ASSETS_DIR).exists() {
                let _ = remove_dir_all_if_exists(&dir);
                if had_older {
                    let _ = fs::rename(&older, &dir);
                }
            }
            return Err(error);
        }
        if had_older {
            // The new entry is complete; an older one left behind is only taking space.
            let _ = remove_dir_all_if_exists(&older);
        }
        // The resume is in the trash: an index that still names its file is only stale, and the
        // next scan corrects it.
        let mut index = Index::read(self.root());
        index.remove(id);
        let _ = index.write(self.root());
        Ok(())
    }

    /// Where [`Store::trash`] keeps the older trash entry of `id` while it makes a new one:
    /// hidden, so the trash does not list it while it waits.
    fn older_entry(&self, id: &NodeId) -> PathBuf {
        self.root().join(TRASH_DIR).join(format!(".{id}.older"))
    }

    /// Makes the trash entry of `id` and moves the resume's assets and then its file into it.
    /// When moving the file or making the move durable fails, what moved goes back.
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
        let trashed = dir.join(file);
        let moved = fs::rename(&source, &trashed)
            .map_err(StoreError::io(&source))
            .and_then(|()| sync_dir(self.root()).map_err(StoreError::io(self.root())));
        if let Err(error) = moved {
            if trashed.exists() {
                let _ = fs::rename(&trashed, &source);
            }
            if moved_assets {
                let _ = fs::rename(&trashed_assets, &assets);
            }
            return Err(error);
        }
        Ok(())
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
    /// derived from its title is used. Returns the file name. When a step fails, the steps
    /// before it are undone and the resume stays in the trash.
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
        let to = self.path(&file);
        fs::rename(&from, &to).map_err(StoreError::io(&from))?;
        let assets = dir.join(ASSETS_DIR);
        let moved_assets = assets.exists();
        if moved_assets && let Err(error) = fs::rename(&assets, &assets_back) {
            let _ = fs::rename(&to, &from);
            return Err(StoreError::io(&assets)(error));
        }
        // Without its meta file the entry is no longer in the trash; what is left of the folder
        // is only taking space.
        let meta_file = dir.join(META_FILE);
        let finished = sync_dir(self.root())
            .map_err(StoreError::io(self.root()))
            .and_then(|()| fs::remove_file(&meta_file).map_err(StoreError::io(&meta_file)));
        if let Err(error) = finished {
            if moved_assets {
                let _ = fs::rename(&assets_back, &assets);
            }
            let _ = fs::rename(&to, &from);
            return Err(error);
        }
        let _ = remove_dir_all_if_exists(&dir);
        // An index without the resume is only stale: the next lookup scans and finds it.
        index.set(id.clone(), file.clone());
        let _ = index.write(self.root());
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
    /// days (see [`TRASH_RETENTION_DAYS`](crate::TRASH_RETENTION_DAYS)), with their history, and
    /// what an interrupted move to the trash left behind. Returns how many resumes.
    pub fn purge_trash(&self, older_than_days: u32) -> Result<usize> {
        self.remove_older_entries()?;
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

    /// Removes the older entries [`Store::trash`] set aside and an interruption left behind.
    fn remove_older_entries(&self) -> Result<()> {
        let Ok(entries) = fs::read_dir(self.root().join(TRASH_DIR)) else {
            return Ok(());
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let left_behind = name
                .strip_prefix('.')
                .and_then(|rest| rest.strip_suffix(".older"))
                .is_some_and(|id| NodeId::parse(id).is_ok());
            if left_behind {
                let path = entry.path();
                remove_dir_all_if_exists(&path).map_err(StoreError::io(&path))?;
            }
        }
        Ok(())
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

#[cfg(test)]
mod tests {
    use std::path::Path;

    use rg_model::fixtures::alex_morgan;

    use super::*;
    use crate::fsutil::FAILING_SYNC;

    /// A store with the sample resume and a photo of it.
    fn library() -> (tempfile::TempDir, Store, NodeId) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().join("library"), crate::SystemClock).unwrap();
        let resume = alex_morgan();
        store.create(&resume).unwrap();
        store.put_asset(&resume.id, "photo.jpg", b"jpeg").unwrap();
        (dir, store, resume.id)
    }

    fn failing_sync_of(folder: Option<&Path>) {
        FAILING_SYNC.set(folder.map(Path::to_path_buf));
    }

    #[test]
    fn a_move_to_the_trash_that_cannot_be_made_durable_leaves_the_resume_in_the_library() {
        let (_dir, store, id) = library();
        failing_sync_of(Some(store.root()));
        let trashed = store.trash(&id);
        failing_sync_of(None);

        assert!(trashed.is_err());
        assert!(store.load(&id).is_ok());
        assert!(store.asset_path(&id, "photo.jpg").is_ok());
        assert_eq!(store.trashed().unwrap(), []);
        assert!(!store.trash_dir(&id).exists());
    }

    #[test]
    fn putting_back_that_cannot_be_made_durable_leaves_the_resume_in_the_trash() {
        let (_dir, store, id) = library();
        store.trash(&id).unwrap();
        failing_sync_of(Some(store.root()));
        let restored = store.restore_from_trash(&id);
        failing_sync_of(None);

        assert!(restored.is_err());
        assert_eq!(store.trashed().unwrap().len(), 1);
        assert_eq!(store.list().unwrap(), []);
        assert_eq!(store.restore_from_trash(&id).unwrap(), "data-engineer.json");
        assert!(store.asset_path(&id, "photo.jpg").is_ok());
    }

    #[test]
    fn an_older_entry_an_interruption_left_is_removed_with_the_expired_trash() {
        let (_dir, store, id) = library();
        let left = store.older_entry(&id);
        fs::create_dir_all(left.join(ASSETS_DIR)).unwrap();
        store.purge_trash(crate::TRASH_RETENTION_DAYS).unwrap();
        assert!(!left.exists());
    }
}
