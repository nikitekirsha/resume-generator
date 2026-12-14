//! The result of an import: a valid resume, what to review, and how to settle each doubt.

use rg_model::{
    DateRange, FieldRef, IdSource, NodeId, OpError, Resume, SectionBody, SectionKind, SourceFile,
    SourceKind,
};

use serde::{Deserialize, Serialize};

use crate::resolve;
use crate::review;

/// The kind of thing a row of the review is about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReviewSection {
    /// The person's name.
    Name,
    /// The headline.
    Headline,
    /// The contacts as a whole.
    Contacts,
    /// A section of the resume.
    Section {
        /// Its id in the resume.
        id: NodeId,
        /// Its kind.
        kind: SectionKind,
    },
    /// Lines that fit nowhere and are kept as notes.
    Notes,
}

/// Whether a row needs the user's attention.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReviewStatus {
    /// Read with confidence.
    Ok,
    /// At least one doubt asks for a look.
    Check,
}

/// One row of "Review what we found".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReviewItem {
    /// What the row is about.
    pub section: ReviewSection,
    /// One line: "3 jobs", "email · phone (formatted +49 1512 3456789) · 2 links".
    pub summary: String,
    /// [`ReviewStatus::Check`] when a doubt other than an unmatched line is open.
    pub status: ReviewStatus,
    /// The open doubts of the row.
    pub doubts: Vec<Doubt>,
}

/// Identifies a doubt within one draft.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DoubtId(pub u32);

/// What a doubt points at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DoubtTarget {
    /// The resume as a whole (a line that fits nowhere).
    Resume,
    /// A node: an entry, a skill group.
    Node(NodeId),
    /// A text field.
    Field(FieldRef),
}

/// What kind of doubt it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DoubtKind {
    /// A date written with a two-digit year or in a form that can be read two ways.
    AmbiguousDate,
    /// The end of a range was before its start; the dates were swapped.
    DatesOutOfOrder,
    /// A job or a school without dates.
    MissingDates,
    /// Many skills in one list without groups.
    GroupedSkills,
    /// A line that fits nowhere; it is kept as a note.
    UnmatchedLine,
    /// No name was found.
    MissingName,
}

/// The label of the group that takes the skills of a proposed group the user dropped.
pub const OTHER_SKILLS: &str = "Other";

/// A skill group proposed for a list of skills.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillGrouping {
    /// The label of the group.
    pub label: String,
    /// The skills in it, in their original order.
    pub skills: Vec<String>,
}

/// How a doubt is settled. A suggestion is a resolution the importer proposes; the user may
/// confirm it or pass an edited one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Resolution {
    /// Set the dates of an entry.
    SetDates {
        /// The entry.
        entry: NodeId,
        /// The dates.
        dates: DateRange,
    },
    /// Replace a skill group by labelled groups.
    GroupSkills {
        /// The group that holds all skills in one list.
        group: NodeId,
        /// The proposed groups.
        groups: Vec<SkillGrouping>,
    },
    /// Set a text in the primary language.
    SetText {
        /// The field.
        field: FieldRef,
        /// The new text.
        value: String,
    },
    /// Turn a note into a section of free text at the end of the resume.
    KeepAsSection {
        /// The note, exactly as in [`ImportDraft::notes`].
        note: String,
        /// The title of the new section.
        title: String,
    },
    /// Accept the doubt as it is.
    Dismiss,
}

/// Something the importer is not sure about.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Doubt {
    /// Identifies the doubt for [`ImportDraft::resolve`].
    pub id: DoubtId,
    /// What it points at.
    pub target: DoubtTarget,
    /// What kind it is.
    pub kind: DoubtKind,
    /// The question: "Clinic Labs: end date reads "02/21"".
    pub message: String,
    /// What the importer did or proposes: "Looks like February 2021. Confirm or edit."
    pub detail: String,
    /// The proposed answer, if there is one.
    pub suggestion: Option<Resolution>,
}

impl Doubt {
    /// Whether an open doubt of this kind makes its row "Check". Unmatched lines are only kept
    /// as notes.
    pub fn needs_check(&self) -> bool {
        self.kind != DoubtKind::UnmatchedLine
    }
}

/// Counts for the interface and for tests.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportStats {
    /// Pages of a PDF.
    pub pages: Option<usize>,
    /// Words of the source text.
    pub words: usize,
    /// Sections found.
    pub sections: usize,
    /// Entries (jobs, schools, projects) found.
    pub entries: usize,
    /// Bullets found.
    pub bullets: usize,
    /// Skills found.
    pub skills: usize,
    /// Contacts found.
    pub contacts: usize,
    /// The source was larger than reading allows, so the text stops before its end.
    #[serde(default)]
    pub cut_short: bool,
}

/// The file the resume was imported from, for the store to keep next to the resume.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OriginalFile {
    /// What the file is.
    pub kind: SourceKind,
    /// The name to store it under in the resume's asset folder (`original.pdf`).
    pub file_name: String,
    /// The bytes. Not part of the serialized form: a stored draft keeps them in a file of
    /// their own.
    #[serde(skip)]
    pub bytes: Vec<u8>,
}

/// The photo a JSON backup brought, normalized, for the store to keep next to the resume under
/// the name the resume's header gives it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhotoFile {
    /// The name in the resume's asset folder (`photo-<hash>.jpg`).
    pub file_name: String,
    /// The JPEG file. Not part of the serialized form: a stored draft keeps it in a file of its
    /// own.
    #[serde(skip)]
    pub bytes: Vec<u8>,
}

/// Why a resolution could not be applied.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ResolveError {
    /// No open doubt has this id.
    #[error("there is no open doubt {0:?}")]
    UnknownDoubt(DoubtId),
    /// The resume refused the change.
    #[error(transparent)]
    Op(#[from] OpError),
    /// The note is not among the notes of the draft.
    #[error("there is no such note")]
    UnknownNote,
}

/// A resume read from a source, with what to confirm before it is created.
///
/// `resume` is valid (`rg_model::validate` reports nothing) and has one version, "Main", that
/// includes everything. `review` lists the name, headline, contacts and every section with a
/// summary and a status; `notes` holds the lines that fit nowhere.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImportDraft {
    /// The resume.
    pub resume: Resume,
    /// The rows of the review, regenerated after every [`ImportDraft::resolve`].
    pub review: Vec<ReviewItem>,
    /// Lines that fit nowhere, in source order.
    pub notes: Vec<String>,
    /// Counts.
    pub stats: ImportStats,
    /// The source file, when there is one to keep.
    pub original: Option<OriginalFile>,
    /// The photo of a restored backup, which the resume's header names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub photo: Option<PhotoFile>,
    doubts: Vec<Doubt>,
}

impl ImportDraft {
    pub(crate) fn new(
        resume: Resume,
        notes: Vec<String>,
        doubts: Vec<Doubt>,
        stats: ImportStats,
        original: Option<OriginalFile>,
    ) -> Self {
        let mut draft = Self {
            resume,
            review: Vec::new(),
            notes,
            stats,
            original,
            photo: None,
            doubts,
        };
        draft.rebuild_review();
        draft
    }

    /// Every open doubt, in review order.
    pub fn doubts(&self) -> impl Iterator<Item = &Doubt> {
        self.review.iter().flat_map(|item| item.doubts.iter())
    }

    /// How many rows of the review need a look ("2 need a look").
    pub fn rows_to_check(&self) -> usize {
        self.review
            .iter()
            .filter(|item| item.status == ReviewStatus::Check)
            .count()
    }

    /// Records the original as the resume's source, so that saving the resume keeps it. Returns
    /// the file to write to the asset folder, or `None` when the source has no file (a JSON
    /// backup).
    pub fn keep_original(&mut self) -> Option<&OriginalFile> {
        let original = self.original.as_ref()?;
        self.resume.source = Some(SourceFile {
            file: original.file_name.clone(),
            kind: original.kind,
        });
        Some(original)
    }

    /// Settles a doubt: applies `resolution` to the resume (as ops, so ids stay valid) and
    /// removes the doubt. [`Resolution::Dismiss`] only removes it. The review is regenerated.
    pub fn resolve(
        &mut self,
        doubt: DoubtId,
        resolution: Resolution,
        ids: &mut impl IdSource,
    ) -> Result<(), ResolveError> {
        let position = self
            .doubts
            .iter()
            .position(|d| d.id == doubt)
            .ok_or(ResolveError::UnknownDoubt(doubt))?;
        resolve::apply_resolution(&mut self.resume, &mut self.notes, resolution, ids)?;
        self.doubts.remove(position);
        self.rebuild_review();
        Ok(())
    }

    /// Drops one of the groups proposed for a long list of skills, the `index`-th of the doubt's
    /// suggestion. Its skills are not lost: they join a group labelled [`OTHER_SKILLS`], added
    /// at the end of the proposal. Dropping that group, or the last group left, drops the whole
    /// proposal, and the skills stay in one list. The review is regenerated.
    pub fn remove_proposed_group(
        &mut self,
        doubt: DoubtId,
        index: usize,
    ) -> Result<(), ResolveError> {
        let doubt = self
            .doubts
            .iter_mut()
            .find(|d| d.id == doubt)
            .ok_or(ResolveError::UnknownDoubt(doubt))?;
        let Some(Resolution::GroupSkills { groups, .. }) = &mut doubt.suggestion else {
            return Ok(());
        };
        if index >= groups.len() {
            return Ok(());
        }
        let removed = groups.remove(index);
        if removed.label == OTHER_SKILLS {
            doubt.suggestion = None;
        } else if let Some(other) = groups.iter_mut().find(|g| g.label == OTHER_SKILLS) {
            other.skills.extend(removed.skills);
        } else if groups.is_empty() {
            doubt.suggestion = None;
        } else {
            groups.push(SkillGrouping {
                label: OTHER_SKILLS.to_owned(),
                skills: removed.skills,
            });
        }
        self.rebuild_review();
        Ok(())
    }

    fn rebuild_review(&mut self) {
        self.review = review::rows(&self.resume, &self.notes, &self.doubts);
    }
}

impl ImportDraft {
    /// A draft of a restored backup: nothing to review, nothing to doubt.
    pub(crate) fn from_backup(resume: Resume, photo: Option<PhotoFile>) -> Self {
        let mut stats = ImportStats {
            sections: resume.sections.len(),
            contacts: resume.contacts.len(),
            ..ImportStats::default()
        };
        for section in &resume.sections {
            match &section.body {
                SectionBody::Entries(entries) => {
                    stats.entries += entries.len();
                    stats.bullets += entries.iter().map(|e| e.bullets.len()).sum::<usize>();
                }
                SectionBody::SkillGroups(groups) => {
                    stats.skills += groups.iter().map(|g| g.skills.len()).sum::<usize>();
                }
                _ => {}
            }
        }
        let mut draft = Self::new(resume, Vec::new(), Vec::new(), stats, None);
        draft.photo = photo;
        draft
    }
}
