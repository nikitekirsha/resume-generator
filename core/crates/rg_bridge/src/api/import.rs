//! Importing a resume: reading a source, reviewing the draft, creating the resume.

use std::path::Path;

use rg_import::{
    Doubt, DoubtId, DoubtKind, DoubtTarget, ImportProgress, ImportSource, ImportStep, Resolution,
    ReviewItem, ReviewSection, ReviewStatus,
};
use rg_model::{DateEnd, DateInput, DateRange, PartialDate, SourceKind, parse_date};
use rg_session::PendingImport;

use super::error::BridgeError;
use super::library::Library;
use super::on_page::{DateEndView, PartialDateView};
use super::views::{SectionKindView, count, parse_id};
use crate::frb_generated::StreamSink;

/// What a resume was read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportSourceKindView {
    /// A PDF with a text layer.
    Pdf,
    /// A Word document.
    Docx,
    /// `LinkedIn`'s data archive.
    LinkedInZip,
    /// Pasted or dropped text.
    Text,
    /// A JSON backup.
    Json,
}

impl From<SourceKind> for ImportSourceKindView {
    fn from(kind: SourceKind) -> Self {
        match kind {
            SourceKind::Pdf => Self::Pdf,
            SourceKind::Docx => Self::Docx,
            SourceKind::LinkedInZip => Self::LinkedInZip,
            SourceKind::Text => Self::Text,
            SourceKind::Json => Self::Json,
        }
    }
}

/// The steps of reading, in the order the "Reading" screen lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportStepView {
    /// Reading the text of the file.
    ReadText,
    /// Finding sections and dates.
    FindSectionsAndDates,
    /// Checking contacts and links.
    CheckContacts,
}

impl From<ImportStep> for ImportStepView {
    fn from(step: ImportStep) -> Self {
        match step {
            ImportStep::ReadText => Self::ReadText,
            ImportStep::FindSectionsAndDates => Self::FindSectionsAndDates,
            ImportStep::CheckContacts => Self::CheckContacts,
        }
    }
}

/// A step starting or finishing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImportProgressView {
    /// The step.
    pub step: ImportStepView,
    /// `false` when the step started, `true` when it is done.
    pub finished: bool,
    /// Pages read, when the step is [`ImportStepView::ReadText`] of a PDF and it finished.
    pub pages: Option<u32>,
}

impl From<ImportProgress> for ImportProgressView {
    fn from(progress: ImportProgress) -> Self {
        match progress {
            ImportProgress::Started(step) => Self {
                step: step.into(),
                finished: false,
                pages: None,
            },
            ImportProgress::Finished { step, pages } => Self {
                step: step.into(),
                finished: true,
                pages: pages.map(count),
            },
        }
    }
}

/// One message of the stream that reads a source: a step starting or finishing, then either the
/// draft that was read or why it could not be. Exactly one field is set.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportEventView {
    /// A step of reading started or finished.
    pub progress: Option<ImportProgressView>,
    /// The draft, saved as a pending import; the last message of a successful read.
    pub finished: Option<PendingImportView>,
    /// Why the source could not be read; the last message of a failed read.
    pub failure: Option<BridgeError>,
}

impl ImportEventView {
    fn progress(progress: ImportProgressView) -> Self {
        Self {
            progress: Some(progress),
            finished: None,
            failure: None,
        }
    }

    fn outcome(outcome: Result<PendingImportView, BridgeError>) -> Self {
        match outcome {
            Ok(pending) => Self {
                progress: None,
                finished: Some(pending),
                failure: None,
            },
            Err(error) => Self {
                progress: None,
                finished: None,
                failure: Some(error),
            },
        }
    }
}

/// The dates of an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateRangeView {
    /// The start.
    pub start: Option<PartialDateView>,
    /// How the end is given.
    pub end_kind: DateEndView,
    /// The end date when `end_kind` is `Date`.
    pub end: Option<PartialDateView>,
}

/// The current month, which decides how a two-digit year is read.
fn today_month() -> PartialDate {
    let now = jiff::tz::TimeZone::UTC.to_datetime(jiff::Timestamp::now());
    PartialDate {
        year: u16::try_from(now.year()).unwrap_or(2026),
        month: u8::try_from(now.month()).ok(),
    }
}

fn date_of(view: PartialDateView) -> PartialDate {
    PartialDate {
        year: view.year,
        month: view.month,
    }
}

impl From<DateRange> for DateRangeView {
    fn from(range: DateRange) -> Self {
        Self {
            start: range.start.map(Into::into),
            end_kind: match range.end {
                DateEnd::None => DateEndView::None,
                DateEnd::Date(_) => DateEndView::Date,
                DateEnd::Present => DateEndView::Present,
            },
            end: match range.end {
                DateEnd::Date(date) => Some(date.into()),
                _ => None,
            },
        }
    }
}

impl From<DateRangeView> for DateRange {
    fn from(view: DateRangeView) -> Self {
        Self {
            start: view.start.map(date_of),
            end: match (view.end_kind, view.end) {
                (DateEndView::Date, Some(date)) => DateEnd::Date(date_of(date)),
                (DateEndView::Present, _) => DateEnd::Present,
                _ => DateEnd::None,
            },
        }
    }
}

/// What kind of doubt it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DoubtKindView {
    /// A date that can be read two ways.
    AmbiguousDate,
    /// The end of a range was before its start; the dates were swapped.
    DatesOutOfOrder,
    /// A job or a school without dates.
    MissingDates,
    /// Many skills in one list.
    GroupedSkills,
    /// A line that fits nowhere.
    UnmatchedLine,
    /// No name was found.
    MissingName,
}

impl From<DoubtKind> for DoubtKindView {
    fn from(kind: DoubtKind) -> Self {
        match kind {
            DoubtKind::AmbiguousDate => Self::AmbiguousDate,
            DoubtKind::DatesOutOfOrder => Self::DatesOutOfOrder,
            DoubtKind::MissingDates => Self::MissingDates,
            DoubtKind::GroupedSkills => Self::GroupedSkills,
            DoubtKind::UnmatchedLine => Self::UnmatchedLine,
            DoubtKind::MissingName => Self::MissingName,
        }
    }
}

/// A group of skills the importer proposes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillGroupingView {
    /// The label of the group.
    pub label: String,
    /// Its skills.
    pub skills: Vec<String>,
}

/// Something the importer is not sure about.
#[derive(Debug, Clone, PartialEq)]
pub struct DoubtView {
    /// Identifies the doubt in its draft.
    pub id: u32,
    /// What kind it is.
    pub kind: DoubtKindView,
    /// The question: "Clinic Labs: end date reads “02/21”".
    pub message: String,
    /// What the importer did or proposes.
    pub detail: String,
    /// The entry or group the doubt is about, when it is about a node.
    pub node: Option<String>,
    /// The dates the importer proposes.
    pub suggested_dates: Option<DateRangeView>,
    /// The groups the importer proposes for a long list of skills.
    pub suggested_groups: Vec<SkillGroupingView>,
}

/// What a row of the review is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewRowKindView {
    /// The person's name.
    Name,
    /// The headline.
    Headline,
    /// The contacts.
    Contacts,
    /// A section; see `section_kind`.
    Section,
    /// Lines that fit nowhere.
    Notes,
}

/// One row of "Review what we found".
#[derive(Debug, Clone, PartialEq)]
pub struct ReviewRowView {
    /// What it is about.
    pub kind: ReviewRowKindView,
    /// The section's id, for a section.
    pub section_id: Option<String>,
    /// The section's kind, for a section.
    pub section_kind: Option<SectionKindView>,
    /// One line: "3 jobs".
    pub summary: String,
    /// Whether the row needs a look.
    pub needs_check: bool,
    /// The open doubts of the row.
    pub doubts: Vec<DoubtView>,
}

/// A draft waiting for review.
#[derive(Debug, Clone, PartialEq)]
pub struct PendingImportView {
    /// Identifies the draft.
    pub id: String,
    /// The file name, or "Untitled import".
    pub name: String,
    /// What it was read from.
    pub source: ImportSourceKindView,
    /// Sections found.
    pub sections: u32,
    /// Rows that need a look.
    pub to_check: u32,
    /// "6 sections, 2 need a look".
    pub summary: String,
    /// Pages of a PDF.
    pub pages: Option<u32>,
    /// Words read.
    pub words: u32,
    /// The rows of the review.
    pub rows: Vec<ReviewRowView>,
    /// Lines that fit nowhere.
    pub notes: Vec<String>,
}

/// What pasted text would be read as, so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecognitionView {
    /// Words in the text.
    pub words: u32,
    /// Sections found.
    pub sections: u32,
    /// Jobs found: entries of the experience sections.
    pub jobs: u32,
}

/// Counts what the importer would recognize in `text`, for the line under the paste box. Cheap
/// enough to call on every keystroke.
#[flutter_rust_bridge::frb(sync)]
pub fn recognize_import_text(text: String) -> RecognitionView {
    let found = rg_import::recognize(&text);
    RecognitionView {
        words: count(found.words),
        sections: count(found.sections),
        jobs: count(found.jobs),
    }
}

/// "6 sections, 2 need a look".
pub(crate) fn review_summary(sections: usize, to_check: usize) -> String {
    let sections_text = match sections {
        1 => "1 section".to_owned(),
        n => format!("{n} sections"),
    };
    match to_check {
        0 => sections_text,
        1 => format!("{sections_text}, 1 needs a look"),
        n => format!("{sections_text}, {n} need a look"),
    }
}

fn doubt_view(doubt: &Doubt) -> DoubtView {
    let (suggested_dates, suggested_groups) = match &doubt.suggestion {
        Some(Resolution::SetDates { dates, .. }) => (Some((*dates).into()), Vec::new()),
        Some(Resolution::GroupSkills { groups, .. }) => (
            None,
            groups
                .iter()
                .map(|group| SkillGroupingView {
                    label: group.label.clone(),
                    skills: group.skills.clone(),
                })
                .collect(),
        ),
        _ => (None, Vec::new()),
    };
    DoubtView {
        id: doubt.id.0,
        kind: doubt.kind.into(),
        message: doubt.message.clone(),
        detail: doubt.detail.clone(),
        node: match &doubt.target {
            DoubtTarget::Node(id) => Some(id.to_string()),
            _ => None,
        },
        suggested_dates,
        suggested_groups,
    }
}

fn row_view(item: &ReviewItem) -> ReviewRowView {
    let (kind, section_id, section_kind) = match &item.section {
        ReviewSection::Name => (ReviewRowKindView::Name, None, None),
        ReviewSection::Headline => (ReviewRowKindView::Headline, None, None),
        ReviewSection::Contacts => (ReviewRowKindView::Contacts, None, None),
        ReviewSection::Section { id, kind } => (
            ReviewRowKindView::Section,
            Some(id.to_string()),
            Some((*kind).into()),
        ),
        ReviewSection::Notes => (ReviewRowKindView::Notes, None, None),
    };
    ReviewRowView {
        kind,
        section_id,
        section_kind,
        summary: item.summary.clone(),
        needs_check: item.status == ReviewStatus::Check,
        doubts: item.doubts.iter().map(doubt_view).collect(),
    }
}

pub(crate) fn pending_view(pending: &PendingImport) -> PendingImportView {
    let draft = &pending.draft;
    let to_check = draft.rows_to_check();
    PendingImportView {
        id: pending.id.to_string(),
        name: pending
            .file_name
            .clone()
            .unwrap_or_else(|| rg_session::UNTITLED_IMPORT.to_owned()),
        source: pending.source.into(),
        sections: count(draft.stats.sections),
        to_check: count(to_check),
        summary: review_summary(draft.stats.sections, to_check),
        pages: draft.stats.pages.map(count),
        words: count(draft.stats.words),
        rows: draft.review.iter().map(row_view).collect(),
        notes: draft.notes.clone(),
    }
}

/// Reads the file at `path` as a source, by its extension.
fn read_source(path: &str) -> Result<(ImportSource, Option<String>), BridgeError> {
    let path = Path::new(path);
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned());
    let extension = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let bytes = std::fs::read(path)
        .map_err(|error| BridgeError::import_unreadable(format!("{}: {error}", path.display())))?;
    let source = match extension.as_str() {
        "pdf" => ImportSource::Pdf(bytes),
        "docx" => ImportSource::Docx(bytes),
        "zip" => ImportSource::LinkedInZip(bytes),
        "json" => ImportSource::Json(bytes),
        "txt" | "md" | "text" => ImportSource::Text(String::from_utf8_lossy(&bytes).into_owned()),
        _ => {
            return Err(BridgeError::import_unreadable(format!(
                "{}: this kind of file cannot be imported",
                file_name.unwrap_or_default()
            )));
        }
    };
    Ok((source, file_name))
}

impl Library {
    /// Reads pasted text into a draft and saves it as a pending import. `events` receives the
    /// steps of reading (with the page count of a PDF) and ends with the draft or with the
    /// failure, whose kind is `ImportNoTextLayer` (a scan), `ImportUnreadable` or `ImportEmpty`.
    pub fn read_import_text(&self, text: String, events: StreamSink<ImportEventView>) {
        self.read_import_events(Ok((ImportSource::Text(text), None)), &mut |event| {
            let _ = events.add(event);
        });
    }

    /// Reads a file into a draft like [`Library::read_import_text`]; the kind of the file is
    /// taken from its extension (`.pdf`, `.docx`, `.zip` for a `LinkedIn` archive, `.json`,
    /// `.txt`).
    pub fn read_import_file(&self, path: String, events: StreamSink<ImportEventView>) {
        self.read_import_events(read_source(&path), &mut |event| {
            let _ = events.add(event);
        });
    }

    fn read_import_events(
        &self,
        source: Result<(ImportSource, Option<String>), BridgeError>,
        emit: &mut dyn FnMut(ImportEventView),
    ) {
        let outcome = source.and_then(|source| {
            self.read_import_with(source, &mut |step| {
                emit(ImportEventView::progress(step));
            })
        });
        emit(ImportEventView::outcome(outcome));
    }

    fn read_import_with(
        &self,
        (source, file_name): (ImportSource, Option<String>),
        progress: &mut dyn FnMut(ImportProgressView),
    ) -> Result<PendingImportView, BridgeError> {
        let pending = self
            .workspace
            .read_import(source, file_name.as_deref(), &mut |step| {
                progress(step.into());
            })?;
        Ok(pending_view(&pending))
    }

    /// The pending import for the review screen.
    pub fn pending_import(&self, id: String) -> Result<PendingImportView, BridgeError> {
        Ok(pending_view(
            &self.workspace.pending_import(&parse_id(&id)?)?,
        ))
    }

    /// The text of the file or the pasted text a pending import was read from, for the review's
    /// left side; empty when the source has no text (a JSON backup).
    pub fn pending_import_text(&self, id: String) -> Result<String, BridgeError> {
        let pending = self.workspace.pending_import(&parse_id(&id)?)?;
        let Some(original) = &pending.draft.original else {
            return Ok(String::new());
        };
        rg_import::original_text(original, jiff::Timestamp::now())
            .map_err(|error| BridgeError::core(error.to_string()))
    }

    /// Confirms what the importer proposes for a doubt (the dates it read, the groups it
    /// suggests); a doubt without a proposal is accepted as it is.
    pub fn confirm_doubt(&self, id: String, doubt: u32) -> Result<PendingImportView, BridgeError> {
        let id = parse_id(&id)?;
        let pending = self.workspace.pending_import(&id)?;
        let resolution = find_doubt(&pending, doubt)?
            .suggestion
            .clone()
            .unwrap_or(Resolution::Dismiss);
        self.settle(&id, doubt, resolution)
    }

    /// Settles a doubt about dates with dates the user edited.
    pub fn resolve_doubt_dates(
        &self,
        id: String,
        doubt: u32,
        dates: DateRangeView,
    ) -> Result<PendingImportView, BridgeError> {
        let id = parse_id(&id)?;
        let pending = self.workspace.pending_import(&id)?;
        let DoubtTarget::Node(entry) = &find_doubt(&pending, doubt)?.target else {
            return Err(BridgeError::invalid_argument(
                "this doubt is not about the dates of an entry".to_owned(),
            ));
        };
        let resolution = Resolution::SetDates {
            entry: entry.clone(),
            dates: dates.into(),
        };
        self.settle(&id, doubt, resolution)
    }

    /// Settles a doubt about dates with dates the user typed ("Mar 2021", "3/21", "now"); an empty
    /// text leaves that date out. A text that is not a date, or "now" as a start, is an invalid
    /// argument and the doubt stays open.
    pub fn resolve_doubt_dates_text(
        &self,
        id: String,
        doubt: u32,
        start: String,
        end: String,
    ) -> Result<PendingImportView, BridgeError> {
        let today = today_month();
        let start = match start.trim() {
            "" => None,
            text => match parse_date(text, today)? {
                DateInput::Date(date) => Some(date),
                DateInput::Present => {
                    return Err(BridgeError::invalid_argument(
                        "a job cannot start “now”; type the month and year".to_owned(),
                    ));
                }
            },
        };
        let end = match end.trim() {
            "" => DateEnd::None,
            text => match parse_date(text, today)? {
                DateInput::Date(date) => DateEnd::Date(date),
                DateInput::Present => DateEnd::Present,
            },
        };
        let view = DateRangeView::from(DateRange { start, end });
        self.resolve_doubt_dates(id, doubt, view)
    }

    /// Settles a doubt about a missing text (the name) with what the user typed.
    pub fn resolve_doubt_text(
        &self,
        id: String,
        doubt: u32,
        value: String,
    ) -> Result<PendingImportView, BridgeError> {
        let id = parse_id(&id)?;
        let pending = self.workspace.pending_import(&id)?;
        let DoubtTarget::Field(field) = &find_doubt(&pending, doubt)?.target else {
            return Err(BridgeError::invalid_argument(
                "this doubt is not about a text".to_owned(),
            ));
        };
        let resolution = Resolution::SetText {
            field: field.clone(),
            value,
        };
        self.settle(&id, doubt, resolution)
    }

    /// Accepts a doubt as it is: a proposed skill grouping is not applied, a date stays as read.
    pub fn dismiss_doubt(&self, id: String, doubt: u32) -> Result<PendingImportView, BridgeError> {
        let pending = self
            .workspace
            .dismiss_doubt(&parse_id(&id)?, DoubtId(doubt))?;
        Ok(pending_view(&pending))
    }

    /// Drops the `index`-th group the importer proposes for a long list of skills; its skills
    /// join a group called "Other", and dropping that one drops the whole proposal.
    pub fn remove_proposed_group(
        &self,
        id: String,
        doubt: u32,
        index: u32,
    ) -> Result<PendingImportView, BridgeError> {
        let pending = self.workspace.remove_proposed_group(
            &parse_id(&id)?,
            DoubtId(doubt),
            index as usize,
        )?;
        Ok(pending_view(&pending))
    }

    fn settle(
        &self,
        id: &rg_model::NodeId,
        doubt: u32,
        resolution: Resolution,
    ) -> Result<PendingImportView, BridgeError> {
        let pending = self
            .workspace
            .resolve_doubt(id, DoubtId(doubt), resolution)?;
        Ok(pending_view(&pending))
    }

    /// Creates the resume from a pending import (unsettled doubts take their suggestion) and
    /// removes the draft. Returns the new resume's id.
    pub fn create_from_import(&self, id: String) -> Result<String, BridgeError> {
        Ok(self
            .workspace
            .create_from_import(&parse_id(&id)?)?
            .to_string())
    }

    /// Throws a pending import away, a damaged one too.
    pub fn discard_import(&self, id: String) -> Result<(), BridgeError> {
        self.workspace.discard_import(&parse_id(&id)?)?;
        Ok(())
    }
}

fn find_doubt(pending: &PendingImport, doubt: u32) -> Result<&Doubt, BridgeError> {
    pending
        .draft
        .doubts()
        .find(|d| d.id == DoubtId(doubt))
        .ok_or_else(|| BridgeError::invalid_argument(format!("there is no open doubt {doubt}")))
}

#[cfg(test)]
mod tests {
    use super::super::error::BridgeErrorKind;
    use super::*;

    const TEXT: &str = "Alex Morgan
Senior Data Engineer
alex.morgan@example.com

EXPERIENCE
Senior Data Engineer, Northwind Logistics    Mar 2021 \u{2013} Present
- Designed the shipment-tracking warehouse

Data Engineer, Clinic Labs    Jun 2018 \u{2013} 02/21
- Built a streaming ingest

EDUCATION
BSc Computer Science, TU Berlin    2012 \u{2013} 2016";

    fn library() -> (tempfile::TempDir, Library) {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let library =
            Library::open(folder.path().join("data").display().to_string()).expect("opens");
        (folder, library)
    }

    fn read(library: &Library) -> (PendingImportView, Vec<ImportProgressView>) {
        let mut steps = Vec::new();
        let view = library
            .read_import_with((ImportSource::Text(TEXT.to_owned()), None), &mut |step| {
                steps.push(step);
            })
            .expect("reads");
        (view, steps)
    }

    #[test]
    fn the_review_summary_reads_like_the_design() {
        assert_eq!(review_summary(6, 2), "6 sections, 2 need a look");
        assert_eq!(review_summary(1, 1), "1 section, 1 needs a look");
        assert_eq!(review_summary(4, 0), "4 sections");
    }

    #[test]
    fn reading_pasted_text_reports_the_three_steps_and_lists_a_pending_entry() {
        let (_folder, library) = library();
        let (view, steps) = read(&library);
        assert_eq!(view.name, "Untitled import");
        assert_eq!(view.source, ImportSourceKindView::Text);
        assert!(view.to_check >= 1);
        assert!(view.summary.contains("need a look") || view.summary.contains("needs a look"));
        let started: Vec<_> = steps
            .iter()
            .filter(|s| !s.finished)
            .map(|s| s.step)
            .collect();
        assert_eq!(
            started,
            [
                ImportStepView::ReadText,
                ImportStepView::FindSectionsAndDates,
                ImportStepView::CheckContacts
            ]
        );
        let entries = library.list().expect("lists");
        assert_eq!(entries.len(), 1);
        assert!(entries[0].pending_import);
        assert_eq!(entries[0].id.as_deref(), Some(view.id.as_str()));
        assert_eq!(
            entries[0].review_summary.as_deref(),
            Some(view.summary.as_str())
        );
    }

    #[test]
    fn reading_ends_with_the_draft_or_with_the_failure() {
        let (_folder, library) = library();
        let mut events = Vec::new();
        library.read_import_events(
            Ok((ImportSource::Text(TEXT.to_owned()), None)),
            &mut |event| {
                events.push(event);
            },
        );
        let last = events.pop().expect("an outcome");
        assert!(events.iter().all(|event| event.progress.is_some()));
        assert_eq!(events.len(), 6);
        let pending = last.finished.expect("the draft");
        assert!(last.failure.is_none());
        assert_eq!(
            library.pending_import_text(pending.id).expect("the text"),
            TEXT
        );

        let mut failed = Vec::new();
        library.read_import_events(
            Ok((ImportSource::Text("  ".to_owned()), None)),
            &mut |event| failed.push(event),
        );
        let failure = failed
            .last()
            .and_then(|event| event.failure.as_ref())
            .expect("a failure");
        assert_eq!(failure.kind, BridgeErrorKind::ImportEmpty);
        assert!(failed.last().expect("an event").finished.is_none());
    }

    #[test]
    fn pasted_text_is_counted_as_it_would_be_read() {
        let found = recognize_import_text(TEXT.to_owned());
        assert_eq!(found.sections, 2);
        assert_eq!(found.jobs, 2);
        assert!(found.words > 20);
        assert_eq!(
            recognize_import_text(String::new()),
            RecognitionView {
                words: 0,
                sections: 0,
                jobs: 0
            }
        );
    }

    #[test]
    fn a_date_doubt_is_confirmed_edited_or_dismissed_and_the_resume_is_created() {
        let (_folder, library) = library();
        let (view, _) = read(&library);
        let doubt = view
            .rows
            .iter()
            .flat_map(|row| &row.doubts)
            .find(|d| d.kind == DoubtKindView::AmbiguousDate)
            .expect("an ambiguous date")
            .clone();
        let suggested = doubt.suggested_dates.expect("a suggestion");
        assert_eq!(
            suggested.end,
            Some(PartialDateView {
                year: 2021,
                month: Some(2)
            })
        );
        assert_eq!(suggested.end_kind, DateEndView::Date);
        let edited = library
            .resolve_doubt_dates(
                view.id.clone(),
                doubt.id,
                DateRangeView {
                    start: Some(PartialDateView {
                        year: 2018,
                        month: Some(6),
                    }),
                    end_kind: DateEndView::Date,
                    end: Some(PartialDateView {
                        year: 2020,
                        month: Some(12),
                    }),
                },
            )
            .expect("resolves");
        assert!(
            edited
                .rows
                .iter()
                .flat_map(|row| &row.doubts)
                .all(|d| d.id != doubt.id)
        );
        let resume_id = library
            .create_from_import(view.id.clone())
            .expect("creates");
        let entries = library.list().expect("lists");
        assert_eq!(entries.len(), 1);
        assert!(!entries[0].pending_import);
        assert_eq!(entries[0].id.as_deref(), Some(resume_id.as_str()));
    }

    #[test]
    fn a_dropped_skill_group_changes_the_proposal_the_review_shows() {
        let (_folder, library) = library();
        let text = format!(
            "{TEXT}\n\nSKILLS\nPython, SQL, Scala, Go, Spark, Flink, Kafka, dbt, Airflow, \
             Snowflake, BigQuery, AWS, GCP, Terraform, Docker"
        );
        let mut events = Vec::new();
        library.read_import_events(Ok((ImportSource::Text(text), None)), &mut |event| {
            events.push(event);
        });
        let view = events
            .pop()
            .and_then(|event| event.finished)
            .expect("the draft");
        let doubt = view
            .rows
            .iter()
            .flat_map(|row| &row.doubts)
            .find(|d| d.kind == DoubtKindView::GroupedSkills)
            .expect("a grouping")
            .clone();
        let before = doubt.suggested_groups.len();
        assert!(before >= 2);
        let after = library
            .remove_proposed_group(view.id, doubt.id, 0)
            .expect("drops a group");
        let changed = after
            .rows
            .iter()
            .flat_map(|row| &row.doubts)
            .find(|d| d.id == doubt.id)
            .expect("still open");
        assert!(changed.suggested_groups.iter().any(|g| g.label == "Other"));
    }

    #[test]
    fn typed_dates_settle_a_date_doubt_and_a_typo_leaves_it_open() {
        let (_folder, library) = library();
        let (view, _) = read(&library);
        let doubt = view
            .rows
            .iter()
            .flat_map(|row| &row.doubts)
            .find(|d| d.kind == DoubtKindView::AmbiguousDate)
            .expect("an ambiguous date")
            .id;
        let typo = library
            .resolve_doubt_dates_text(
                view.id.clone(),
                doubt,
                "Jun 2018".to_owned(),
                "soon".to_owned(),
            )
            .expect_err("not a date");
        assert_eq!(typo.kind, BridgeErrorKind::InvalidArgument);
        let still_open = library.pending_import(view.id.clone()).expect("reads");
        assert!(
            still_open
                .rows
                .iter()
                .flat_map(|row| &row.doubts)
                .any(|d| d.id == doubt)
        );
        let settled = library
            .resolve_doubt_dates_text(view.id, doubt, "Jun 2018".to_owned(), "12/20".to_owned())
            .expect("resolves");
        assert!(
            settled
                .rows
                .iter()
                .flat_map(|row| &row.doubts)
                .all(|d| d.id != doubt)
        );
    }

    #[test]
    fn a_doubt_that_is_not_open_is_an_invalid_argument() {
        let (_folder, library) = library();
        let (view, _) = read(&library);
        let error = library
            .confirm_doubt(view.id, 9999)
            .expect_err("no such doubt");
        assert_eq!(error.kind, BridgeErrorKind::InvalidArgument);
    }

    #[test]
    fn discarding_removes_the_entry() {
        let (_folder, library) = library();
        let (view, _) = read(&library);
        library.discard_import(view.id).expect("discards");
        assert_eq!(library.list().expect("lists"), Vec::new());
    }

    #[test]
    fn unreadable_sources_come_back_as_typed_failures() {
        let (folder, library) = library();
        let empty =
            library.read_import_with((ImportSource::Text("  ".to_owned()), None), &mut |_| {});
        assert_eq!(empty.expect_err("empty").kind, BridgeErrorKind::ImportEmpty);

        let bogus = folder.path().join("resume.pdf");
        std::fs::write(&bogus, b"not a pdf").expect("writes");
        let unreadable = read_source(&bogus.display().to_string())
            .and_then(|source| library.read_import_with(source, &mut |_| {}));
        assert_eq!(
            unreadable.expect_err("not a pdf").kind,
            BridgeErrorKind::ImportUnreadable
        );

        let unsupported = folder.path().join("resume.png");
        std::fs::write(&unsupported, b"x").expect("writes");
        let kind = read_source(&unsupported.display().to_string())
            .expect_err("unsupported")
            .kind;
        assert_eq!(kind, BridgeErrorKind::ImportUnreadable);
        let missing = read_source(&folder.path().join("nope.pdf").display().to_string());
        assert_eq!(
            missing.expect_err("missing").kind,
            BridgeErrorKind::ImportUnreadable
        );
    }

    #[test]
    fn a_text_file_is_read_by_its_extension() {
        let (folder, library) = library();
        let path = folder.path().join("alex.txt");
        std::fs::write(&path, TEXT).expect("writes");
        let source = read_source(&path.display().to_string()).expect("a text file");
        let view = library
            .read_import_with(source, &mut |_| {})
            .expect("reads");
        assert_eq!(view.name, "alex.txt");
    }
}
