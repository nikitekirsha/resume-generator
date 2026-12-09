//! The import review: the paste counter, the review with its
//! doubts, and what happens when a doubt is settled.

mod common;

use common::{en, import_source, options};
use pretty_assertions::assert_eq;
use rg_import::{
    DoubtKind, ImportError, ImportProgress, ImportSource, ImportStep, Resolution, ReviewSection,
    ReviewStatus, import, import_with_progress, recognize,
};
use rg_model::{
    Contact, DateEnd, DateRange, PartialDate, SectionBody, SectionKind, SeededIds, validate,
};

/// The text of the "Paste text" screen.
const PASTED: &str = "Alex Morgan
Senior Data Engineer
Berlin, Germany · alex.morgan@example.com · +49 1512 3456789

EXPERIENCE
Senior Data Engineer, Northwind Logistics    Mar 2021 – Present
- Designed the shipment-tracking warehouse used by operations and billing
- Moved 40 nightly jobs to dbt with data contracts
- Led a team of four

Data Engineer, Clinic Labs    Jun 2018 – Feb 2021
- Built a streaming ingest for clinic events (Kafka, Flink)

EDUCATION
BSc Computer Science, Technical University of Berlin    2012 – 2016";

/// The resume of the "Review" screen, with the end date of Clinic Labs as written in the scan,
/// 14 skills in one line and two lines that fit nowhere.
const SCANNED: &str = "Alex Morgan
Senior Data Engineer
Berlin, Germany · alex.morgan@example.com · +49 1512 3456789 · linkedin.com/in/alexmorgan · github.com/amorgan
Draft v2
Ref. 2231

SUMMARY
Data engineer with 8 years of experience building batch and streaming pipelines for logistics and healthcare.

EXPERIENCE
Senior Data Engineer, Northwind Logistics    Mar 2021 – Present
Berlin, Germany
- Designed the shipment-tracking warehouse used by operations and billing

Data Engineer, Clinic Labs    Jun 2018 – 02/21
Remote
- Built a streaming ingest for clinic events (Kafka, Flink)

Junior Data Analyst, Brightpath    Sep 2016 – May 2018
- Automated weekly reporting in Python

SKILLS
Python, SQL, Scala, Go, Spark, Flink, Kafka, dbt, Airflow, AWS, GCP, Terraform, Docker, Kubernetes

EDUCATION
BSc Computer Science, TU Berlin    2012 – 2016";

#[test]
fn the_pasted_text_of_the_design_recognizes_its_sections_and_two_jobs_and_counts_words() {
    let recognition = recognize(PASTED);
    assert_eq!(recognition.words, 70);
    // The pasted text has two headings, Experience and Education, and two jobs.
    assert_eq!(recognition.sections, 2);
    assert_eq!(recognition.jobs, 2);
}

#[test]
fn the_counter_recognizes_the_headings_and_jobs_of_the_review_text() {
    let recognition = recognize(SCANNED);
    assert_eq!(recognition.sections, 4);
    assert_eq!(recognition.jobs, 3);
    assert_eq!(recognize(""), rg_import::Recognition::default());
}

#[test]
fn the_pasted_text_imports_into_the_resume_it_describes() {
    let draft = import_source(ImportSource::Text(PASTED.to_owned()));
    let resume = &draft.resume;
    assert_eq!(validate(resume), vec![]);
    assert_eq!(resume.header.name.get(&en()), Some("Alex Morgan"));
    assert_eq!(
        resume.header.headline.get(&en()),
        Some("Senior Data Engineer")
    );
    assert_eq!(resume.contacts.len(), 3);
    assert!(resume.contacts.iter().any(|c| matches!(
        c,
        Contact::Phone { number, region, .. } if number == "+4915123456789" && region.as_deref() == Some("DE")
    )));
    assert_eq!(draft.notes, Vec::<String>::new());
    assert_eq!(draft.rows_to_check(), 0);
    let SectionBody::Entries(jobs) = &resume.sections[0].body else {
        panic!("experience holds entries");
    };
    assert_eq!(jobs.len(), 2);
    assert_eq!(jobs[0].bullets.len(), 3);
    assert_eq!(
        jobs[1].dates,
        DateRange {
            start: Some(PartialDate {
                year: 2018,
                month: Some(6)
            }),
            end: DateEnd::Date(PartialDate {
                year: 2021,
                month: Some(2)
            }),
        }
    );
}

#[test]
fn the_draft_has_one_version_main_that_includes_everything_and_the_detected_language() {
    let draft = import_source(ImportSource::Text(PASTED.to_owned()));
    assert_eq!(draft.resume.versions.len(), 1);
    assert_eq!(draft.resume.versions[0].name, "Main");
    assert!(draft.resume.versions[0].excluded.is_empty());
    assert_eq!(draft.resume.languages.primary, en());
    let german = import_source(ImportSource::Text(
        "Anna Berg\n\nBerufserfahrung\nEntwicklerin, Firma    03/2019 – heute\n- Leitung eines Teams und Aufbau der Datenplattform für die Abrechnung".to_owned(),
    ));
    assert_eq!(german.resume.languages.primary.as_str(), "de");
    let russian = import_source(ImportSource::Text(
        "Иван Петров\n\nОпыт работы\nИнженер, Компания    мар 2019 – н. в.\n- Разработал платформу данных".to_owned(),
    ));
    assert_eq!(russian.resume.languages.primary.as_str(), "ru");
    let SectionBody::Entries(jobs) = &russian.resume.sections[0].body else {
        panic!("experience holds entries");
    };
    assert_eq!(jobs[0].dates.end, DateEnd::Present);
}

#[test]
fn an_end_date_written_02_21_gives_an_ambiguous_date_doubt_that_suggests_february_2021() {
    let draft = import_source(ImportSource::Text(SCANNED.to_owned()));
    let doubt = draft
        .doubts()
        .find(|d| d.kind == DoubtKind::AmbiguousDate)
        .expect("an ambiguous date");
    assert_eq!(doubt.message, "Clinic Labs: end date reads \"02/21\"");
    assert_eq!(
        doubt.detail,
        "Looks like June 2018 \u{2013} February 2021. Confirm or edit."
    );
    let Some(Resolution::SetDates { entry, dates }) = &doubt.suggestion else {
        panic!("a suggested date");
    };
    assert_eq!(
        dates.end,
        DateEnd::Date(PartialDate {
            year: 2021,
            month: Some(2)
        })
    );
    assert_eq!(doubt.target, rg_import::DoubtTarget::Node(entry.clone()));
}

#[test]
fn settling_the_date_doubt_with_an_edited_date_changes_the_entry_and_clears_the_row() {
    let mut draft = import_source(ImportSource::Text(SCANNED.to_owned()));
    let doubt = draft
        .doubts()
        .find(|d| d.kind == DoubtKind::AmbiguousDate)
        .unwrap()
        .clone();
    let Some(Resolution::SetDates { entry, mut dates }) = doubt.suggestion else {
        panic!("a suggested date");
    };
    dates.end = DateEnd::Date(PartialDate {
        year: 2021,
        month: Some(3),
    });
    let mut ids = SeededIds::new(9);
    draft
        .resolve(
            doubt.id,
            Resolution::SetDates {
                entry: entry.clone(),
                dates,
            },
            &mut ids,
        )
        .unwrap();
    assert!(draft.doubts().all(|d| d.kind != DoubtKind::AmbiguousDate));
    let SectionBody::Entries(jobs) = &draft.resume.sections[1].body else {
        panic!("experience holds entries");
    };
    let job = jobs.iter().find(|j| j.id == entry).unwrap();
    assert_eq!(
        job.dates.end,
        DateEnd::Date(PartialDate {
            year: 2021,
            month: Some(3)
        })
    );
    assert_eq!(validate(&draft.resume), vec![]);
    assert!(
        draft
            .resolve(doubt.id, Resolution::Dismiss, &mut ids)
            .is_err()
    );
}

#[test]
fn fourteen_skills_in_one_line_give_a_grouped_skills_doubt_with_a_proposed_grouping() {
    let draft = import_source(ImportSource::Text(SCANNED.to_owned()));
    let doubt = draft
        .doubts()
        .find(|d| d.kind == DoubtKind::GroupedSkills)
        .expect("a grouping doubt");
    assert_eq!(doubt.message, "14 skills in one line. Group them?");
    let Some(Resolution::GroupSkills { groups, .. }) = &doubt.suggestion else {
        panic!("a proposed grouping");
    };
    let proposed: Vec<(&str, usize)> = groups
        .iter()
        .map(|g| (g.label.as_str(), g.skills.len()))
        .collect();
    assert_eq!(proposed, [("Languages", 4), ("Data", 5), ("Cloud", 5)]);
    assert_eq!(
        groups[2].skills,
        ["AWS", "GCP", "Terraform", "Docker", "Kubernetes"]
    );
}

#[test]
fn accepting_the_proposed_grouping_replaces_the_one_line_by_labelled_groups() {
    let mut draft = import_source(ImportSource::Text(SCANNED.to_owned()));
    let doubt = draft
        .doubts()
        .find(|d| d.kind == DoubtKind::GroupedSkills)
        .unwrap()
        .clone();
    let suggestion = doubt.suggestion.clone().expect("a suggestion");
    draft
        .resolve(doubt.id, suggestion, &mut SeededIds::new(3))
        .unwrap();
    let skills = draft
        .resume
        .sections
        .iter()
        .find(|s| s.kind == SectionKind::Skills)
        .unwrap();
    let SectionBody::SkillGroups(groups) = &skills.body else {
        panic!("skills hold groups");
    };
    let labels: Vec<_> = groups.iter().map(|g| g.label.get(&en()).unwrap()).collect();
    assert_eq!(labels, ["Languages", "Data", "Cloud"]);
    assert_eq!(validate(&draft.resume), vec![]);
    assert!(draft.doubts().all(|d| d.kind != DoubtKind::GroupedSkills));
}

#[test]
fn lines_that_fit_nowhere_become_notes_and_unmatched_line_doubts_that_do_not_make_a_row_check() {
    let draft = import_source(ImportSource::Text(SCANNED.to_owned()));
    assert_eq!(draft.notes, ["Draft v2", "Ref. 2231"]);
    let unmatched = draft
        .doubts()
        .filter(|d| d.kind == DoubtKind::UnmatchedLine)
        .count();
    assert_eq!(unmatched, 2);
    let notes_row = draft.review.last().unwrap();
    assert_eq!(notes_row.section, ReviewSection::Notes);
    assert_eq!(notes_row.summary, "2 unmatched lines will be kept as notes");
    assert_eq!(notes_row.status, ReviewStatus::Ok);
}

#[test]
fn a_note_can_be_kept_as_a_section_of_text() {
    let mut draft = import_source(ImportSource::Text(SCANNED.to_owned()));
    let doubt = draft
        .doubts()
        .find(|d| d.kind == DoubtKind::UnmatchedLine)
        .unwrap()
        .clone();
    draft
        .resolve(
            doubt.id,
            Resolution::KeepAsSection {
                note: "Draft v2".to_owned(),
                title: "Notes".to_owned(),
            },
            &mut SeededIds::new(4),
        )
        .unwrap();
    assert_eq!(draft.notes, ["Ref. 2231"]);
    assert_eq!(
        draft.resume.sections.last().unwrap().kind,
        SectionKind::TextBlock
    );
    assert_eq!(validate(&draft.resume), vec![]);
}

#[test]
fn the_review_lists_name_headline_contacts_and_each_section_with_a_summary_and_a_status() {
    let draft = import_source(ImportSource::Text(SCANNED.to_owned()));
    let rows: Vec<(String, String, ReviewStatus)> = draft
        .review
        .iter()
        .map(|r| {
            let label = match &r.section {
                ReviewSection::Name => "name".to_owned(),
                ReviewSection::Headline => "headline".to_owned(),
                ReviewSection::Contacts => "contacts".to_owned(),
                ReviewSection::Section { kind, .. } => format!("{kind:?}"),
                ReviewSection::Notes => "notes".to_owned(),
            };
            (label, r.summary.clone(), r.status)
        })
        .collect();
    let ok = ReviewStatus::Ok;
    let check = ReviewStatus::Check;
    let expected = [
        ("name", "Alex Morgan", ok),
        ("headline", "Senior Data Engineer", ok),
        (
            "contacts",
            "email \u{b7} phone (formatted +49 1512 3456789) \u{b7} 2 links",
            ok,
        ),
        ("Summary", "16 words", ok),
        ("Experience", "3 jobs", check),
        ("Skills", "14 skills", check),
        (
            "Education",
            "BSc Computer Science \u{b7} TU Berlin \u{b7} 2012\u{2013}2016",
            ok,
        ),
        ("notes", "2 unmatched lines will be kept as notes", ok),
    ];
    let expected: Vec<_> = expected
        .iter()
        .map(|(a, b, c)| ((*a).to_owned(), (*b).to_owned(), *c))
        .collect();
    assert_eq!(rows, expected);
    assert_eq!(draft.rows_to_check(), 2);
}

#[test]
fn an_entry_without_dates_in_experience_is_a_missing_dates_doubt() {
    let draft = import_source(ImportSource::Text(
        "Alex Morgan\n\nEXPERIENCE\nData Engineer, Clinic Labs\n- Built things".to_owned(),
    ));
    let doubt = draft
        .doubts()
        .find(|d| d.kind == DoubtKind::MissingDates)
        .expect("a doubt");
    assert_eq!(doubt.message, "Clinic Labs: no dates found");
}

#[test]
fn dates_in_the_wrong_order_are_swapped_and_flagged() {
    let draft = import_source(ImportSource::Text(
        "Alex Morgan\n\nEXPERIENCE\nData Engineer, Clinic Labs    Feb 2021 – Jun 2018\n- Built things".to_owned(),
    ));
    assert_eq!(validate(&draft.resume), vec![]);
    let doubt = draft
        .doubts()
        .find(|d| d.kind == DoubtKind::DatesOutOfOrder)
        .expect("a doubt");
    assert!(doubt.detail.starts_with("Swapped to June 2018"));
}

#[test]
fn a_reversed_or_impossible_range_is_a_doubt_on_its_own_entry_and_stays_out_of_the_title() {
    for dates in ["2020 - 2019", "13/2020 - 02/1999"] {
        let draft = import_source(ImportSource::Text(format!(
            "Alex Morgan\n\nEXPERIENCE\nData Engineer, Clinic Labs    {dates}\n- Built things\n\n\
             Analyst, Brightpath    2016 - 2018\n- Wrote reports"
        )));
        let SectionBody::Entries(entries) = &draft.resume.sections[0].body else {
            panic!("experience holds entries");
        };
        assert_eq!(
            entries[0].title.get(&en()),
            Some("Data Engineer"),
            "{dates}"
        );
        assert_eq!(entries[0].organization.get(&en()), Some("Clinic Labs"));
        let doubts: Vec<_> = draft
            .doubts()
            .filter(|d| d.kind == DoubtKind::DatesOutOfOrder)
            .collect();
        assert_eq!(doubts.len(), 1, "{dates}");
        assert_eq!(
            doubts[0].target,
            rg_import::DoubtTarget::Node(entries[0].id.clone())
        );
    }
}

#[test]
fn a_text_without_a_name_has_a_missing_name_doubt_that_setting_the_name_settles() {
    let mut draft = import_source(ImportSource::Text(
        "EXPERIENCE\nEngineer, Org    2020 – 2021".to_owned(),
    ));
    let doubt = draft
        .doubts()
        .find(|d| d.kind == DoubtKind::MissingName)
        .expect("a doubt")
        .clone();
    let rg_import::DoubtTarget::Field(field) = doubt.target.clone() else {
        panic!("a field target");
    };
    draft
        .resolve(
            doubt.id,
            Resolution::SetText {
                field,
                value: "Alex Morgan".to_owned(),
            },
            &mut SeededIds::new(1),
        )
        .unwrap();
    assert_eq!(draft.resume.header.name.get(&en()), Some("Alex Morgan"));
}

#[test]
fn reading_reports_its_steps_in_order() {
    let mut steps = Vec::new();
    import_with_progress(
        ImportSource::Text(PASTED.to_owned()),
        &mut SeededIds::new(1),
        &options(),
        &mut |progress| steps.push(progress),
    )
    .unwrap();
    let order: Vec<ImportStep> = steps
        .iter()
        .filter_map(|p| match p {
            ImportProgress::Started(step) => Some(*step),
            ImportProgress::Finished { .. } => None,
        })
        .collect();
    assert_eq!(
        order,
        [
            ImportStep::ReadText,
            ImportStep::FindSectionsAndDates,
            ImportStep::CheckContacts
        ]
    );
    assert_eq!(steps.len(), 6);
}

#[test]
fn the_original_is_returned_for_the_store_and_recorded_when_kept() {
    let mut draft = import_source(ImportSource::Text(PASTED.to_owned()));
    assert!(draft.resume.source.is_none());
    let original = draft.keep_original().expect("a file to keep").clone();
    assert_eq!(original.file_name, "original.txt");
    assert_eq!(original.bytes, PASTED.as_bytes());
    let source = draft.resume.source.as_ref().unwrap();
    assert_eq!(source.file, "original.txt");
    assert_eq!(source.kind, rg_model::SourceKind::Text);
    assert_eq!(validate(&draft.resume), vec![]);
}

#[test]
fn text_without_words_is_an_error() {
    let result = import(
        ImportSource::Text("  \n\n".to_owned()),
        &mut SeededIds::new(1),
        &options(),
    );
    assert!(matches!(result, Err(ImportError::EmptyText)));
}

/// Run with `cargo test --release -p rg_import --test design -- --ignored`: timing in a debug
/// build on a busy machine says nothing, so the budget is checked in release only.
#[test]
#[ignore = "benchmark: run in release with --ignored"]
fn benchmark_recognizing_the_review_text_takes_well_under_a_frame() {
    let started = std::time::Instant::now();
    for _ in 0..50 {
        let _ = recognize(SCANNED);
    }
    // 50 calls in well under a frame each (16 ms).
    assert!(started.elapsed() < std::time::Duration::from_millis(50 * 16));
}

#[test]
fn dropping_a_proposed_group_keeps_its_skills_in_another_group_until_the_proposal_is_gone() {
    let mut draft = import_source(ImportSource::Text(SCANNED.to_owned()));
    let doubt = draft
        .doubts()
        .find(|d| d.kind == DoubtKind::GroupedSkills)
        .unwrap()
        .id;
    let groups = |draft: &rg_import::ImportDraft| -> Vec<(String, usize)> {
        let doubt = draft.doubts().find(|d| d.id == doubt).unwrap();
        match &doubt.suggestion {
            Some(Resolution::GroupSkills { groups, .. }) => groups
                .iter()
                .map(|g| (g.label.clone(), g.skills.len()))
                .collect(),
            _ => Vec::new(),
        }
    };
    draft.remove_proposed_group(doubt, 2).unwrap();
    assert_eq!(
        groups(&draft),
        [
            ("Languages".into(), 4),
            ("Data".into(), 5),
            ("Other".into(), 5)
        ]
    );
    draft.remove_proposed_group(doubt, 0).unwrap();
    assert_eq!(groups(&draft), [("Data".into(), 5), ("Other".into(), 9)]);
    draft.remove_proposed_group(doubt, 1).unwrap();
    assert_eq!(groups(&draft), Vec::new());
    assert!(
        draft
            .doubts()
            .any(|d| d.id == doubt && d.suggestion.is_none())
    );
    assert_eq!(
        draft.remove_proposed_group(rg_import::DoubtId(9999), 0),
        Err(rg_import::ResolveError::UnknownDoubt(rg_import::DoubtId(
            9999
        )))
    );
}
