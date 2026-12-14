//! Version history: full snapshots of a resume, compressed, kept 90 days.
//!
//! A snapshot is `history/<resume id>/<UTC yyyymmddThhmmssZ>-<reason>.json.gz` (the resume's JSON,
//! gzip) next to `<same name>.meta.json` with the format version, the reason, the detail line and
//! the time. The file name alone is enough to list a snapshot, so a lost sidecar costs only the
//! detail.

use std::fmt;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use jiff::{SignedDuration, Timestamp};
use rg_model::{NodeId, Resume, is_plain_file_name};
use serde::{Deserialize, Serialize};

use crate::error::{Result, StoreError};
use crate::fsutil::{remove_dir_all_if_exists, remove_file_if_exists, write_atomic};
use crate::scan::parse_resume;
use crate::slug::first_free;
use crate::store::{HISTORY_DIR, Loaded, Store};
use crate::timestamp::{parse_snapshot_stamp, snapshot_stamp};

const SNAPSHOT_SUFFIX: &str = ".json.gz";
/// Suffix of the kept bytes of a damaged file that a restore replaced.
const DAMAGED_SUFFIX: &str = "-damaged.json";
const SIDECAR_SUFFIX: &str = ".meta.json";
/// The format of the sidecars written now. Sidecars without a version are of format 1.
const SIDECAR_VERSION: u32 = 1;

/// Why a snapshot was taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SnapshotReason {
    /// Before an export ("Before an export").
    BeforeExport,
    /// An agent's changes were accepted ("Agent changes accepted").
    AgentChanges,
    /// The user asked for it with ⌘S ("Saved").
    Marked,
    /// Before a state was restored ("Before restoring a state").
    BeforeRestore,
    /// The losing copy of a conflict ("Changed in another window").
    ChangedElsewhere,
    /// Kept on its own while the resume was edited, or as the editor closed it ("Autosaved").
    Autosaved,
}

impl SnapshotReason {
    const ALL: [Self; 6] = [
        Self::BeforeExport,
        Self::AgentChanges,
        Self::Marked,
        Self::BeforeRestore,
        Self::ChangedElsewhere,
        Self::Autosaved,
    ];

    /// The word used in file names.
    fn slug(self) -> &'static str {
        match self {
            Self::BeforeExport => "before-export",
            Self::AgentChanges => "agent-changes",
            Self::Marked => "marked",
            Self::BeforeRestore => "before-restore",
            Self::ChangedElsewhere => "changed-elsewhere",
            Self::Autosaved => "autosaved",
        }
    }
}

/// Names a snapshot of one resume: the file name without `.json.gz`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SnapshotId(String);

impl SnapshotId {
    /// Wraps a name taken from a listing; names that are not plain file names are refused when
    /// used, so an id from outside cannot point out of the history folder.
    pub fn new(name: impl Into<String>) -> Self {
        Self(name.into())
    }

    /// The name.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SnapshotId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// An entry of the version history dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotInfo {
    /// Name of the snapshot.
    pub id: SnapshotId,
    /// Why it was taken.
    pub reason: SnapshotReason,
    /// The line after the reason: "PDF, Senior", "Claude Code: 5 of 6 changes".
    pub detail: Option<String>,
    /// When it was taken.
    pub created: Timestamp,
    /// Size of the compressed file in bytes.
    pub size: u64,
}

#[derive(Serialize, Deserialize)]
struct Sidecar {
    #[serde(default = "first_sidecar_version")]
    version: u32,
    reason: SnapshotReason,
    detail: Option<String>,
    created: Timestamp,
}

fn first_sidecar_version() -> u32 {
    1
}

impl Store {
    fn history_dir(&self, id: &NodeId) -> PathBuf {
        self.root().join(HISTORY_DIR).join(id.as_str())
    }

    /// Stores the current state of `resume` as a snapshot. The resume need not be saved.
    pub fn snapshot(
        &self,
        resume: &Resume,
        reason: SnapshotReason,
        detail: Option<String>,
    ) -> Result<SnapshotId> {
        let dir = self.history_dir(&resume.id);
        fs::create_dir_all(&dir).map_err(StoreError::io(&dir))?;
        let created = self.clock.now();
        let base = format!("{}-{}", snapshot_stamp(created), reason.slug());
        let stem = first_free(&base, |stem| {
            dir.join(format!("{stem}{SNAPSHOT_SUFFIX}")).exists()
        });

        let json = resume.to_json_pretty()?;
        let compressed = gzip(json.as_bytes()).map_err(StoreError::io(&dir))?;
        let gz_name = format!("{stem}{SNAPSHOT_SUFFIX}");
        write_atomic(&dir, &gz_name, &compressed).map_err(StoreError::io(&dir.join(&gz_name)))?;

        let sidecar = serde_json::to_string_pretty(&Sidecar {
            version: SIDECAR_VERSION,
            reason,
            detail,
            created,
        })?;
        let meta_name = format!("{stem}{SIDECAR_SUFFIX}");
        write_atomic(&dir, &meta_name, sidecar.as_bytes())
            .map_err(StoreError::io(&dir.join(&meta_name)))?;
        Ok(SnapshotId(stem))
    }

    /// The snapshots of a resume, newest first. Works for a damaged or missing resume file: the
    /// history is keyed by the resume id.
    pub fn history(&self, id: &NodeId) -> Result<Vec<SnapshotInfo>> {
        let dir = self.history_dir(id);
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => {
                return Err(StoreError::Io {
                    path: dir,
                    source: e,
                });
            }
        };
        let mut infos = Vec::new();
        for entry in entries {
            let entry = entry.map_err(StoreError::io(&dir))?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(stem) = name.strip_suffix(SNAPSHOT_SUFFIX) else {
                continue;
            };
            let size = entry.metadata().map_err(StoreError::io(&dir))?.len();
            if let Some(info) = describe(&dir, stem, size) {
                infos.push(info);
            }
        }
        infos.sort_by(|a, b| (b.created, &b.id).cmp(&(a.created, &a.id)));
        Ok(infos)
    }

    /// Reads a snapshot as a resume.
    pub fn read_snapshot(&self, id: &NodeId, snapshot: &SnapshotId) -> Result<Resume> {
        if !is_plain_file_name(snapshot.as_str()) {
            return Err(StoreError::InvalidName(snapshot.to_string()));
        }
        let path = self
            .history_dir(id)
            .join(format!("{}{SNAPSHOT_SUFFIX}", snapshot.as_str()));
        let compressed = fs::read(&path).map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => StoreError::SnapshotNotFound(snapshot.clone()),
            _ => StoreError::Io {
                path: path.clone(),
                source: e,
            },
        })?;
        let label = format!("{HISTORY_DIR}/{id}/{snapshot}");
        let mut bytes = Vec::new();
        GzDecoder::new(compressed.as_slice())
            .read_to_end(&mut bytes)
            .map_err(|e| StoreError::Damaged {
                file: label.clone(),
                reason: e.to_string(),
            })?;
        parse_resume(&label, &bytes)
    }

    /// Makes a snapshot the current state. When the current file is readable its state is
    /// snapshotted first with [`SnapshotReason::BeforeRestore`]; a damaged or missing file is
    /// simply replaced (a missing one is written again under the name its title calls for).
    pub fn restore(&self, id: &NodeId, snapshot: &SnapshotId) -> Result<Loaded> {
        let mut restored = self.read_snapshot(id, snapshot)?;
        if restored.id != *id {
            return Err(StoreError::IdMismatch {
                expected: id.clone(),
                found: restored.id,
            });
        }
        let current = self.locate(id).ok();
        if let Some(file) = &current {
            match self.load_file(file) {
                Ok(now) => {
                    self.snapshot(&now.resume, SnapshotReason::BeforeRestore, None)?;
                }
                Err(StoreError::Damaged { .. }) => self.keep_damaged_bytes(id, file)?,
                Err(StoreError::NotFound { .. }) => {}
                Err(e) => return Err(e),
            }
        }
        let current = current.filter(|file| self.path(file).exists());
        let revision = self.write_stamped(&mut restored, current.as_deref())?;
        let file = self.locate(id)?;
        Ok(Loaded {
            resume: restored,
            revision,
            file,
        })
    }

    /// Keeps the bytes of a damaged resume file in its history folder as
    /// `<UTC stamp>-damaged.json` before a restore overwrites it. The copy is not a snapshot: it
    /// is not listed or restored, but nothing the user wrote is lost.
    pub(crate) fn keep_damaged_bytes(&self, id: &NodeId, file: &str) -> Result<()> {
        let bytes = self.read_file(file)?;
        let dir = self.history_dir(id);
        fs::create_dir_all(&dir).map_err(StoreError::io(&dir))?;
        let name = format!("{}{DAMAGED_SUFFIX}", snapshot_stamp(self.clock.now()));
        write_atomic(&dir, &name, &bytes).map_err(StoreError::io(&dir.join(&name)))
    }

    /// Deletes snapshots older than `older_than_days` days (see
    /// [`HISTORY_RETENTION_DAYS`](crate::HISTORY_RETENTION_DAYS)) of every resume, trashed ones
    /// included, then the photo files no resume and no remaining snapshot names
    /// ([`Store::remove_unreferenced_photos`]). Returns how many snapshots were deleted.
    pub fn prune_history(&self, older_than_days: u32) -> Result<usize> {
        let cutoff = self
            .clock
            .now()
            .checked_sub(SignedDuration::from_hours(24 * i64::from(older_than_days)))
            .unwrap_or(Timestamp::MIN);
        let mut removed = 0;
        for dir in self.history_dirs()? {
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            let mut stems = Vec::new();
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if let Some(stem) = name.strip_suffix(SNAPSHOT_SUFFIX) {
                    stems.push(stem.to_owned());
                } else if let Some(stamp) = name.strip_suffix(DAMAGED_SUFFIX)
                    && parse_snapshot_stamp(stamp).is_some_and(|created| created < cutoff)
                {
                    remove_file_if_exists(&entry.path()).map_err(StoreError::io(&entry.path()))?;
                }
            }
            for stem in stems {
                let created = describe(&dir, &stem, 0).map(|i| i.created);
                if created.is_some_and(|created| created < cutoff) {
                    remove_snapshot_files(&dir, &stem)?;
                    removed += 1;
                }
            }
            remove_orphan_sidecars(&dir)?;
            let _ = fs::remove_dir(&dir);
        }
        self.remove_unreferenced_photos()?;
        Ok(removed)
    }

    /// Deletes every snapshot of every resume ("Clear history"). Returns how many.
    pub fn clear_history(&self) -> Result<usize> {
        let count = self.count_snapshots()?;
        for dir in self.history_dirs()? {
            remove_dir_all_if_exists(&dir).map_err(StoreError::io(&dir))?;
        }
        Ok(count)
    }

    pub(crate) fn count_snapshots(&self) -> Result<usize> {
        let mut count = 0;
        for dir in self.history_dirs()? {
            if let Ok(entries) = fs::read_dir(&dir) {
                count += entries
                    .flatten()
                    .filter(|e| e.file_name().to_string_lossy().ends_with(SNAPSHOT_SUFFIX))
                    .count();
            }
        }
        Ok(count)
    }

    pub(crate) fn remove_history_of(&self, id: &NodeId) -> Result<()> {
        let dir = self.history_dir(id);
        remove_dir_all_if_exists(&dir).map_err(StoreError::io(&dir))
    }

    fn history_dirs(&self) -> Result<Vec<PathBuf>> {
        let root = self.root().join(HISTORY_DIR);
        let entries = match fs::read_dir(&root) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => {
                return Err(StoreError::Io {
                    path: root,
                    source: e,
                });
            }
        };
        Ok(entries
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .map(|e| e.path())
            .collect())
    }
}

fn gzip(bytes: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(bytes)?;
    encoder.finish()
}

/// Reads the sidecar of a snapshot, falling back to what the file name says when it is lost,
/// unreadable or of a later format.
fn describe(dir: &Path, stem: &str, size: u64) -> Option<SnapshotInfo> {
    let sidecar = fs::read(dir.join(format!("{stem}{SIDECAR_SUFFIX}")))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Sidecar>(&bytes).ok())
        .filter(|sidecar| sidecar.version <= SIDECAR_VERSION);
    if let Some(sidecar) = sidecar {
        return Some(SnapshotInfo {
            id: SnapshotId(stem.to_owned()),
            reason: sidecar.reason,
            detail: sidecar.detail,
            created: sidecar.created,
            size,
        });
    }
    let (stamp, rest) = stem.split_once('-')?;
    let reason = SnapshotReason::ALL.into_iter().find(|r| {
        rest.strip_prefix(r.slug()).is_some_and(|tail| {
            tail.is_empty()
                || tail
                    .strip_prefix('-')
                    .is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()))
        })
    })?;
    Some(SnapshotInfo {
        id: SnapshotId(stem.to_owned()),
        reason,
        detail: None,
        created: parse_snapshot_stamp(stamp)?,
        size,
    })
}

fn remove_snapshot_files(dir: &Path, stem: &str) -> Result<()> {
    for name in [
        format!("{stem}{SNAPSHOT_SUFFIX}"),
        format!("{stem}{SIDECAR_SUFFIX}"),
    ] {
        let path = dir.join(name);
        remove_file_if_exists(&path).map_err(StoreError::io(&path))?;
    }
    Ok(())
}

fn remove_orphan_sidecars(dir: &Path) -> Result<()> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Ok(());
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if let Some(stem) = name.strip_suffix(SIDECAR_SUFFIX)
            && !dir.join(format!("{stem}{SNAPSHOT_SUFFIX}")).exists()
        {
            remove_file_if_exists(&entry.path()).map_err(StoreError::io(&entry.path()))?;
        }
    }
    Ok(())
}
