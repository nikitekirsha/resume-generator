//! The review of a pending import: settling what the importer was unsure about with its
//! suggestion, with dates as the person types them or with a name, and the page the resume
//! will have.

use rg_import::{DoubtId, DoubtTarget, ImportSource, Resolution};
use rg_model::{NodeId, SourceKind};
use rg_scene::{Images, Page};

use rg_i18n::{tr, trf, trn};

use crate::dates::read_dates;
use crate::error::{Result, SessionError};
use crate::pending::PendingImport;
use crate::pipeline::{EditorAids, layout_version};
use crate::time::today;
use crate::workspace::Workspace;

/// What pasted text would be read as so far, for the line under the paste box: "70 words · 2
/// sections and 2 jobs recognized so far".
pub fn recognition_summary(text: &str) -> String {
    let found = rg_import::recognize(text);
    if found.words == 0 {
        return tr("Paste or type the text of your resume").into_owned();
    }
    let words = trn(found.words as u64, "{count} word", "{count} words", &[]);
    let sections = trn(
        found.sections as u64,
        "{count} section",
        "{count} sections",
        &[],
    );
    let jobs = trn(found.jobs as u64, "{count} job", "{count} jobs", &[]);
    let parts = match (found.sections, found.jobs) {
        (0, 0) => return trf("{words} · nothing recognized yet", &[("words", &words)]),
        (0, _) => jobs,
        (_, 0) => sections,
        _ => trf(
            "{sections} and {jobs}",
            &[("sections", &sections), ("jobs", &jobs)],
        ),
    };
    trf(
        "{words} · {parts} recognized so far",
        &[("words", &words), ("parts", &parts)],
    )
}

impl Workspace {
    /// Reads pasted text into a pending import, like a text file without a name.
    pub fn read_pasted_import(
        &self,
        text: &str,
        progress: &mut dyn FnMut(rg_import::ImportProgress),
    ) -> Result<PendingImport> {
        self.read_import(ImportSource::Text(text.to_owned()), None, progress)
    }

    /// Takes what the importer proposes for a doubt (the dates it read, the groups it suggests);
    /// a doubt without a proposal is accepted as it is. Saves the draft and returns it.
    pub fn confirm_doubt(&self, id: &NodeId, doubt: DoubtId) -> Result<PendingImport> {
        let pending = self.pending_import(id)?;
        let resolution = Self::doubt(&pending, doubt)?
            .suggestion
            .clone()
            .unwrap_or(Resolution::Dismiss);
        self.resolve_doubt(id, doubt, resolution)
    }

    /// Settles a doubt about an entry's dates with a start and an end as typed ("Mar 2021",
    /// "3/21", "now"), read like the dates on the page against today. A text that is not a
    /// date, "now" as a start or an end before the start is [`SessionError::Dates`], and the
    /// doubt stays open.
    pub fn resolve_doubt_dates(
        &self,
        id: &NodeId,
        doubt: DoubtId,
        start: &str,
        end: &str,
    ) -> Result<PendingImport> {
        let dates = read_dates(start, end, today(self.clock.now()))?;
        let pending = self.pending_import(id)?;
        let DoubtTarget::Node(entry) = &Self::doubt(&pending, doubt)?.target else {
            return Err(SessionError::NotApplicable(
                "this doubt is not about the dates of an entry".to_owned(),
            ));
        };
        let resolution = Resolution::SetDates {
            entry: entry.clone(),
            dates,
        };
        self.resolve_doubt(id, doubt, resolution)
    }

    /// Settles a doubt about a missing text (the name) with `value`.
    pub fn resolve_doubt_text(
        &self,
        id: &NodeId,
        doubt: DoubtId,
        value: &str,
    ) -> Result<PendingImport> {
        let pending = self.pending_import(id)?;
        let DoubtTarget::Field(field) = &Self::doubt(&pending, doubt)?.target else {
            return Err(SessionError::NotApplicable(
                "this doubt is not about a text".to_owned(),
            ));
        };
        let resolution = Resolution::SetText {
            field: field.clone(),
            value: value.trim().to_owned(),
        };
        self.resolve_doubt(id, doubt, resolution)
    }

    /// Whether dates typed for a review would be read, and why not: the check the review runs
    /// while the person types, with today's date.
    pub fn check_typed_dates(&self, start: &str, end: &str) -> Result<(), crate::DateProblem> {
        read_dates(start, end, today(self.clock.now())).map(|_| ())
    }

    /// The pages of the resume a pending import would make, laid out with the settings' paper,
    /// theme and date style as a new resume gets them (a restored backup keeps its own design).
    pub fn pending_import_pages(&self, pending: &PendingImport) -> Vec<Page> {
        let mut resume = pending.draft.resume.clone();
        if pending.source != SourceKind::Json {
            self.settings().apply_new_resume_defaults(&mut resume);
        }
        let Some(version) = resume.versions.first().map(|version| version.id.clone()) else {
            return Vec::new();
        };
        let lang = resume.languages.primary.clone();
        let mut images = Images::new();
        if let Some(photo) = &pending.draft.photo {
            images.insert_jpeg(photo.file_name.clone(), photo.bytes.clone());
        }
        layout_version(
            &self.layouter,
            &resume,
            &version,
            &lang,
            &EditorAids::default(),
            &images,
        )
        .document
        .pages
    }

    fn doubt(pending: &PendingImport, doubt: DoubtId) -> Result<&rg_import::Doubt> {
        pending
            .draft
            .doubts()
            .find(|open| open.id == doubt)
            .ok_or_else(|| {
                SessionError::NotApplicable(format!("there is no open doubt {}", doubt.0))
            })
    }
}

#[cfg(test)]
mod tests {
    use rg_import::DoubtKind;
    use rg_model::{DateEnd, PartialDate};
    use rg_store::TestClock;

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

    fn workspace() -> (tempfile::TempDir, Workspace) {
        let folder = tempfile::tempdir().unwrap();
        let clock = TestClock::new("2026-12-01T12:00:00Z".parse().unwrap());
        let workspace = Workspace::open(folder.path().join("data"), clock).unwrap();
        (folder, workspace)
    }

    fn date_doubt(pending: &PendingImport) -> DoubtId {
        pending
            .draft
            .doubts()
            .find(|doubt| doubt.kind == DoubtKind::AmbiguousDate)
            .expect("the two-digit year is doubted")
            .id
    }

    #[test]
    fn typed_dates_settle_a_doubt_about_dates() {
        let (_folder, workspace) = workspace();
        let pending = workspace.read_pasted_import(TEXT, &mut |_| {}).unwrap();
        let doubt = date_doubt(&pending);
        let settled = workspace
            .resolve_doubt_dates(&pending.id, doubt, "6/2018", "2/2021")
            .unwrap();
        assert!(settled.draft.doubts().all(|open| open.id != doubt));
        let entry = settled
            .draft
            .resume
            .sections
            .iter()
            .find_map(|section| match &section.body {
                rg_model::SectionBody::Entries(entries) => entries.get(1),
                _ => None,
            })
            .unwrap();
        assert_eq!(
            entry.dates.end,
            DateEnd::Date(PartialDate {
                year: 2021,
                month: Some(2)
            })
        );
    }

    #[test]
    fn dates_that_cannot_be_read_leave_the_doubt_open() {
        let (_folder, workspace) = workspace();
        let pending = workspace.read_pasted_import(TEXT, &mut |_| {}).unwrap();
        let doubt = date_doubt(&pending);
        let refused = workspace.resolve_doubt_dates(&pending.id, doubt, "now", "2021");
        assert!(matches!(
            refused,
            Err(SessionError::Dates(crate::DateProblem::StartsNow))
        ));
        let kept = workspace.pending_import(&pending.id).unwrap();
        assert!(kept.draft.doubts().any(|open| open.id == doubt));
    }

    #[test]
    fn confirming_a_doubt_takes_the_importers_suggestion() {
        let (_folder, workspace) = workspace();
        let pending = workspace.read_pasted_import(TEXT, &mut |_| {}).unwrap();
        let doubt = date_doubt(&pending);
        let settled = workspace.confirm_doubt(&pending.id, doubt).unwrap();
        assert!(settled.draft.doubts().all(|open| open.id != doubt));
    }

    #[test]
    fn pasted_text_says_what_it_would_be_read_as() {
        assert_eq!(
            recognition_summary(""),
            "Paste or type the text of your resume"
        );
        assert!(recognition_summary(TEXT).ends_with("recognized so far"));
    }

    #[test]
    fn the_page_of_an_import_shows_what_was_read() {
        let (_folder, workspace) = workspace();
        let pending = workspace.read_pasted_import(TEXT, &mut |_| {}).unwrap();
        assert_eq!(workspace.pending_import_pages(&pending).len(), 1);
    }
}
