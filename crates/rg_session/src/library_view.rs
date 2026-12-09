//! The sidebar of the library: filters, counts and search; archiving and "last opened".

use std::collections::BTreeSet;

use jiff::{SignedDuration, Timestamp};
use rg_model::{NodeId, Resume, SectionBody, SourceKind};
use rg_store::{LibraryEntry, Loaded};

use crate::error::Result;
use crate::library_state::{LibraryState, ResumeState};
use crate::library_trash::TrashListing;
use crate::workspace::{LibraryItem, Workspace};

/// Days a resume counts as "Recent" after it was opened.
pub const RECENT_DAYS: i64 = 14;

/// A list of the sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryFilter {
    /// "All resumes": everything that is not archived, newest first, with pending imports.
    All,
    /// "Recent": not archived and opened in the last 14 days, the most recently opened first.
    Recent,
    /// "Archived".
    Archived,
    /// "Trash": deleted resumes, until they are put back or removed after 30 days.
    Trash,
}

/// The numbers beside "All resumes", "Archived" and "Trash".
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LibraryCounts {
    /// Resumes that are not archived (files that cannot be opened count; pending imports do not).
    pub all: usize,
    /// Archived resumes.
    pub archived: usize,
    /// Resumes in the trash.
    pub trashed: usize,
    /// Agents' proposals waiting for review.
    pub proposals: usize,
}

/// A list of the library with the sidebar's numbers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryView {
    /// What the list shows; nothing for the Trash.
    pub items: Vec<LibraryItem>,
    /// The Trash, the most recently deleted first; empty for the other lists.
    pub trash: Vec<TrashListing>,
    /// The numbers of the sidebar, independent of the filter and the search.
    pub counts: LibraryCounts,
}

/// Lower case without diacritics, so "Zürich" is found by "zurich" and "ÄRZTIN" by "ärztin".
fn fold(text: &str) -> String {
    deunicode::deunicode(text).to_lowercase()
}

/// The words of a search; a resume matches when each of them is somewhere in its text.
fn search_words(query: &str) -> Vec<String> {
    fold(query).split_whitespace().map(str::to_owned).collect()
}

/// Whether `resume` matches every word: its name, headline, version names, and entry titles and
/// organizations in any language.
fn matches(resume: &Resume, words: &[String]) -> bool {
    if words.is_empty() {
        return true;
    }
    let mut haystack = vec![resume.name.as_str()];
    haystack.extend(resume.header.headline.iter().map(|(_, text)| text));
    haystack.extend(resume.versions.iter().map(|v| v.name.as_str()));
    for section in &resume.sections {
        if let SectionBody::Entries(entries) = &section.body {
            for entry in entries {
                haystack.extend(entry.title.iter().map(|(_, text)| text));
                haystack.extend(entry.organization.iter().map(|(_, text)| text));
            }
        }
    }
    let haystack = fold(&haystack.join("\n"));
    words.iter().all(|word| haystack.contains(word))
}

fn is_recent(state: &ResumeState, now: Timestamp) -> bool {
    let cutoff = now
        .checked_sub(SignedDuration::from_hours(24 * RECENT_DAYS))
        .unwrap_or(Timestamp::MIN);
    state.last_opened.is_some_and(|opened| opened >= cutoff)
}

impl Workspace {
    /// The library as one of the sidebar's lists, narrowed by `query`: case and diacritics are
    /// ignored and every word must be found in the resume's name, headline, version names, or
    /// the titles and organizations of its entries in any language. An empty query shows the
    /// whole list. Files that cannot be opened and pending imports belong to "All resumes" and
    /// are shown while they match (a pending import by its name). The Trash lists the deleted
    /// resumes whose name matches.
    pub fn library_view(&self, filter: LibraryFilter, query: &str) -> Result<LibraryView> {
        self.gather(Some(filter), query)
    }

    /// The ids of the resumes (archived ones too) that match `query`, in library order. An empty
    /// query matches every resume.
    pub fn search(&self, query: &str) -> Result<Vec<NodeId>> {
        let words = search_words(query);
        let (readable, ..) = self.read_library()?;
        Ok(readable
            .into_iter()
            .filter(|(loaded, _)| matches(&loaded.resume, &words))
            .map(|(loaded, _)| loaded.resume.id)
            .collect())
    }

    /// Archives a resume or brings it back to "All resumes". An id the library does not know is
    /// dropped from the state the next time the library is read.
    pub fn set_archived(&self, id: &NodeId, archived: bool) -> Result<()> {
        self.update_state(id, |state| state.archived = archived)
    }

    /// Remembers that the resume was opened now. [`Workspace::open_session`] calls it.
    pub fn mark_opened(&self, id: &NodeId) -> Result<()> {
        let now = self.clock.now();
        self.update_state(id, |state| state.last_opened = Some(now))
    }

    pub(crate) fn update_state(
        &self,
        id: &NodeId,
        change: impl FnOnce(&mut ResumeState),
    ) -> Result<()> {
        let _writing = self.writes.enter()?;
        let _guard = self.lock_state();
        let mut state = LibraryState::read(self.root());
        let before = state.clone();
        state.update(id, change);
        if state == before {
            return Ok(());
        }
        state.write(self.root())
    }

    fn lock_state(&self) -> std::sync::MutexGuard<'_, ()> {
        self.state_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Drops the library state of resumes that are neither in the library nor in the trash.
    pub(crate) fn prune_state(&self, known: &BTreeSet<NodeId>) -> Result<()> {
        // Pruning is tidying: while the library is restored or moved it waits for the next read.
        let Ok(_writing) = self.writes.enter() else {
            return Ok(());
        };
        let _guard = self.lock_state();
        let mut state = LibraryState::read(self.root());
        if state.retain_known(known) {
            state.write(self.root())?;
        }
        Ok(())
    }

    /// Every file of the data folder: the resumes that load with their file sizes, and the
    /// files that do not. Also prunes the library state.
    #[allow(clippy::type_complexity)]
    fn read_library(
        &self,
    ) -> Result<(
        Vec<(Loaded, u64)>,
        Vec<DamagedFile>,
        LibraryState,
        Vec<TrashListing>,
    )> {
        let mut readable = Vec::new();
        let mut damaged = Vec::new();
        for entry in self.store.list()? {
            match entry {
                LibraryEntry::Resume(summary) => match self.store.load(&summary.id) {
                    Ok(loaded) => readable.push((loaded, summary.size)),
                    Err(_) => damaged.push(DamagedFile {
                        file: summary.file,
                        id: Some(summary.id),
                    }),
                },
                LibraryEntry::Damaged { file, id } => damaged.push(DamagedFile { file, id }),
            }
        }
        let mut known: BTreeSet<NodeId> = readable
            .iter()
            .map(|(loaded, _)| loaded.resume.id.clone())
            .chain(damaged.iter().filter_map(|d| d.id.clone()))
            .collect();
        let trash = self.trash()?;
        known.extend(trash.iter().map(|t| t.id.clone()));
        self.prune_state(&known)?;
        readable.sort_by(|(a, _), (b, _)| {
            (b.resume.modified, &b.resume.id).cmp(&(a.resume.modified, &a.resume.id))
        });
        Ok((readable, damaged, LibraryState::read(self.root()), trash))
    }

    /// The items of the library for `filter` (everything when `None`) and `query`.
    pub(crate) fn gather(&self, filter: Option<LibraryFilter>, query: &str) -> Result<LibraryView> {
        let now = self.clock.now();
        let words = search_words(query);
        let (readable, damaged, state, trash) = self.read_library()?;
        // A proposal counts only while its resume is in the library.
        let in_library: BTreeSet<&NodeId> = readable
            .iter()
            .map(|(loaded, _)| &loaded.resume.id)
            .chain(damaged.iter().filter_map(|d| d.id.as_ref()))
            .collect();
        let waiting: Vec<NodeId> = self
            .pending_proposals()
            .into_iter()
            .map(|proposal| proposal.resume)
            .filter(|resume| in_library.contains(resume))
            .collect();
        let mut counts = LibraryCounts {
            trashed: trash.len(),
            proposals: waiting.len(),
            ..LibraryCounts::default()
        };
        let mut resumes = Vec::new();
        for (loaded, size) in &readable {
            let remembered = state.of(&loaded.resume.id);
            if remembered.archived {
                counts.archived += 1;
            } else {
                counts.all += 1;
            }
            let listed = match filter {
                None => true,
                Some(LibraryFilter::All) => !remembered.archived,
                Some(LibraryFilter::Recent) => !remembered.archived && is_recent(&remembered, now),
                Some(LibraryFilter::Archived) => remembered.archived,
                Some(LibraryFilter::Trash) => false,
            };
            if listed && matches(&loaded.resume, &words) {
                resumes.push((loaded, *size, remembered));
            }
        }
        if filter == Some(LibraryFilter::Recent) {
            resumes.sort_by(|(a, _, sa), (b, _, sb)| {
                (sb.last_opened, &b.resume.id).cmp(&(sa.last_opened, &a.resume.id))
            });
        }
        let mut items: Vec<LibraryItem> = resumes
            .into_iter()
            .map(|(loaded, size, remembered)| {
                let proposal_waiting = waiting.contains(&loaded.resume.id);
                LibraryItem::Resume(self.listing(loaded, size, now, &remembered, proposal_waiting))
            })
            .collect();

        let in_all = matches!(filter, None | Some(LibraryFilter::All));
        if in_all {
            items.extend(
                self.pending_imports()?
                    .into_iter()
                    .filter(|item| words.is_empty() || matches_pending(item, &words))
                    .map(LibraryItem::Pending),
            );
        }
        for file in damaged {
            let archived = file.id.as_ref().is_some_and(|id| state.of(id).archived);
            if archived {
                counts.archived += 1;
            } else {
                counts.all += 1;
            }
            let listed = match filter {
                None => true,
                Some(LibraryFilter::All) => !archived,
                Some(LibraryFilter::Archived) => archived,
                Some(LibraryFilter::Recent | LibraryFilter::Trash) => false,
            };
            if listed && words.is_empty() {
                items.push(LibraryItem::Damaged {
                    file: file.file,
                    id: file.id,
                });
            }
        }
        let trash = if filter == Some(LibraryFilter::Trash) {
            trash
                .into_iter()
                .filter(|trashed| {
                    let name = fold(&trashed.name);
                    words.iter().all(|word| name.contains(word))
                })
                .collect()
        } else {
            Vec::new()
        };
        Ok(LibraryView {
            items,
            trash,
            counts,
        })
    }

    pub(crate) fn source_of(resume: &Resume, remembered: &ResumeState) -> Option<SourceKind> {
        resume
            .source
            .as_ref()
            .map(|source| source.kind)
            .or(remembered.imported_from)
    }
}

/// A file of the data folder that cannot be opened.
pub(crate) struct DamagedFile {
    file: String,
    id: Option<NodeId>,
}

fn matches_pending(item: &crate::pending::PendingItem, words: &[String]) -> bool {
    let name = fold(&item.name());
    words.iter().all(|word| name.contains(word))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folding_ignores_case_and_diacritics() {
        assert_eq!(fold("Zürich ÄRZTIN"), "zurich arztin");
        assert_eq!(search_words("  Data   ENGINEER "), ["data", "engineer"]);
    }
}
