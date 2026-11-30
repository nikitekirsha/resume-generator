//! Import: a PDF with a text layer, a Word document, pasted or dropped text, the `LinkedIn` "Get a
//! copy of your data" archive or a JSON backup becomes an [`ImportDraft`]: a valid resume, a
//! review with a summary and a status per part, and a list of doubts the user confirms before the
//! resume is created.
//!
//! ```text
//! ImportSource ──► lines (text, position, size, weight, style) ──► Parsed ──► ImportDraft
//!   Pdf             rg import::pdf   lopdf + glyph positions        parse      build: ids,
//!   Docx            docx             zip + quick-xml                           texts, doubts
//!   Text            lines_from_text
//!   LinkedInZip     linkedin         zip + csv ────────────────────► Parsed
//!   Json            rg_store::migrate ───────────────────────────────────────► Resume
//! ```
//!
//! Every text source goes through one parser: headings (English, German, Russian, with common
//! synonyms) split the lines into sections; the lines before the first heading are the name, the
//! headline and the contacts; each section is read by the parser of its kind (entries with dates,
//! skills, languages, lists, prose). Whatever fits nowhere is kept in [`ImportDraft::notes`].
//! Nothing is guessed silently: an uncertain reading (a date written `02/21`, a hundred skills in
//! one line, a job without dates) becomes a [`Doubt`] with a [`Resolution`] to confirm.
//!
//! Scanned PDFs have no text layer; OCR is not supported and [`import`] returns
//! [`ImportError::NoTextLayer`].

mod build;
mod docx;
mod draft;
mod error;
mod json;
mod language;
mod line;
mod linkedin;
mod parse;
mod pdf;
mod recognize;
mod resolve;
mod review;

use jiff::Timestamp;
use rg_model::{IdSource, LangTag, PartialDate, SourceKind};

pub use draft::{
    Doubt, DoubtId, DoubtKind, DoubtTarget, ImportDraft, ImportStats, OriginalFile, Resolution,
    ResolveError, ReviewItem, ReviewSection, ReviewStatus, SkillGrouping,
};
pub use error::ImportError;
pub use recognize::{Recognition, recognize};

use build::{BuildInput, build};
use language::{Lang, detect};
use line::{Line, lines_from_text};
use parse::model::Parsed;

/// What is imported. Bytes are the file as it is; text is what was pasted or dropped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportSource {
    /// A PDF with a text layer.
    Pdf(Vec<u8>),
    /// A Word document (`.docx`).
    Docx(Vec<u8>),
    /// Plain text.
    Text(String),
    /// The ZIP of `LinkedIn`'s "Get a copy of your data" (Profile, Positions, Education and Skills
    /// as CSV files).
    LinkedInZip(Vec<u8>),
    /// A JSON backup of a resume, any supported schema version.
    Json(Vec<u8>),
}

/// How an import is done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportOptions {
    /// The current time: stamps the resume and decides how two-digit years are read.
    pub now: Timestamp,
    /// The language of the resume; detected from the text (English, German or Russian) when
    /// absent.
    pub language: Option<LangTag>,
}

impl Default for ImportOptions {
    fn default() -> Self {
        Self {
            now: Timestamp::now(),
            language: None,
        }
    }
}

/// The steps of reading a source, in the order the interface lists them ("Read the text layer",
/// "Finding sections and dates", "Checking contacts and links").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportStep {
    /// Reading the file: the text layer of a PDF, the paragraphs of a document, the archive.
    ReadText,
    /// Finding sections, entries and dates.
    FindSectionsAndDates,
    /// Checking contacts and links, and collecting doubts.
    CheckContacts,
}

/// A step starting or ending.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportProgress {
    /// The step began.
    Started(ImportStep),
    /// The step is done. For [`ImportStep::ReadText`] of a PDF, `pages` is the page count.
    Finished {
        /// The step.
        step: ImportStep,
        /// Pages read, for a PDF.
        pages: Option<usize>,
    },
}

/// Reads a source into a draft. See [`import_with_progress`] to follow the steps.
pub fn import(
    source: ImportSource,
    ids: &mut impl IdSource,
    options: &ImportOptions,
) -> Result<ImportDraft, ImportError> {
    import_with_progress(source, ids, options, &mut |_| {})
}

/// Like [`import`], and reports every step to `progress`.
///
/// The draft's resume is valid (`rg_model::validate`), written in one language (detected, or
/// `options.language`), and has one version, "Main", that includes everything. The original file
/// is in [`ImportDraft::original`]; call [`ImportDraft::keep_original`] if the user wants it kept.
pub fn import_with_progress(
    source: ImportSource,
    ids: &mut impl IdSource,
    options: &ImportOptions,
    progress: &mut dyn FnMut(ImportProgress),
) -> Result<ImportDraft, ImportError> {
    progress(ImportProgress::Started(ImportStep::ReadText));
    let (read, pages) = match source {
        ImportSource::Pdf(bytes) => {
            let text = pdf::read(&bytes)?;
            let original = original(SourceKind::Pdf, "original.pdf", bytes);
            (
                from_lines(&text.lines, original, options)?,
                Some(text.pages),
            )
        }
        ImportSource::Docx(bytes) => {
            let lines = docx::read(&bytes)?;
            let original = original(SourceKind::Docx, "original.docx", bytes);
            (from_lines(&lines, original, options)?, None)
        }
        ImportSource::Text(text) => {
            let original = original(SourceKind::Text, "original.txt", text.clone().into_bytes());
            (
                from_lines(&lines_from_text(&text), original, options)?,
                None,
            )
        }
        ImportSource::LinkedInZip(bytes) => {
            let export = linkedin::read(&bytes, today(options.now))?;
            let language = options
                .language
                .as_ref()
                .map_or_else(|| detect(&export.text), Lang::from_tag);
            let original = original(SourceKind::LinkedInZip, "original.zip", bytes);
            let read = Read {
                parsed: export.parsed,
                words: export.words,
                language,
                original,
            };
            (read, None)
        }
        ImportSource::Json(bytes) => {
            let resume = json::read(&bytes)?;
            progress(ImportProgress::Finished {
                step: ImportStep::ReadText,
                pages: None,
            });
            return Ok(ImportDraft::from_backup(resume));
        }
    };
    progress(ImportProgress::Finished {
        step: ImportStep::ReadText,
        pages,
    });
    progress(ImportProgress::Started(ImportStep::FindSectionsAndDates));
    progress(ImportProgress::Finished {
        step: ImportStep::FindSectionsAndDates,
        pages: None,
    });
    progress(ImportProgress::Started(ImportStep::CheckContacts));
    let draft = build(
        &read.parsed,
        BuildInput {
            language: read.language,
            now: options.now,
            words: read.words,
            pages,
            original: Some(read.original),
        },
        ids,
    );
    progress(ImportProgress::Finished {
        step: ImportStep::CheckContacts,
        pages: None,
    });
    Ok(draft)
}

/// The text of the file an import was read from, one line per line of the source: what the review
/// shows beside what was found. A JSON backup has no text and reads as an empty string.
pub fn original_text(original: &OriginalFile, now: Timestamp) -> Result<String, ImportError> {
    let join = |lines: Vec<Line>| {
        lines
            .into_iter()
            .map(|line| line.text.replace('\t', "    "))
            .collect::<Vec<_>>()
            .join("\n")
    };
    match original.kind {
        SourceKind::Pdf => Ok(join(pdf::read(&original.bytes)?.lines)),
        SourceKind::Docx => Ok(join(docx::read(&original.bytes)?)),
        SourceKind::Text => Ok(String::from_utf8_lossy(&original.bytes).into_owned()),
        SourceKind::LinkedInZip => Ok(linkedin::read(&original.bytes, today(now))?.text),
        SourceKind::Json => Ok(String::new()),
    }
}

/// A source read into a parsed resume.
struct Read {
    parsed: Parsed,
    words: usize,
    language: Lang,
    original: OriginalFile,
}

fn original(kind: SourceKind, file_name: &str, bytes: Vec<u8>) -> OriginalFile {
    OriginalFile {
        kind,
        file_name: file_name.to_owned(),
        bytes,
    }
}

/// The month the options' clock says, for two-digit years.
fn today(now: Timestamp) -> PartialDate {
    let date = jiff::tz::TimeZone::UTC.to_datetime(now);
    PartialDate {
        year: u16::try_from(date.year()).unwrap_or(2026),
        month: u8::try_from(date.month()).ok(),
    }
}

/// Parses lines of text: detects the language, then reads sections, entries and dates.
fn from_lines(
    lines: &[Line],
    original: OriginalFile,
    options: &ImportOptions,
) -> Result<Read, ImportError> {
    if lines.iter().all(|l| l.text.trim().is_empty()) {
        return Err(ImportError::EmptyText);
    }
    let all_text = lines
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let language = options
        .language
        .as_ref()
        .map_or_else(|| detect(&all_text), Lang::from_tag);
    let context = parse::Context {
        today: today(options.now),
        language,
    };
    Ok(Read {
        parsed: parse::parse(lines, context),
        words: rg_model::count_words(&all_text),
        language,
        original,
    })
}
