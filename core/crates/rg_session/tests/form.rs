//! "Fill a form": the fields of a version in the order a form asks, and the plain text of all.

mod common;

use common::{env, lang};
use pretty_assertions::assert_eq;
use rg_model::fixtures::alex_morgan;
use rg_model::{Contact, DateEnd, DateRange, PartialDate, Resume, SectionBody, SectionKind, Text};
use rg_session::{FormField, FormFields, SessionError, form_fields};

fn fields_of(resume: &Resume, version: &str, language: &str) -> FormFields {
    form_fields(
        resume,
        &common::version_id(resume, version),
        &lang(language),
    )
}

fn row<'a>(fields: &'a [FormField], label: &str) -> &'a FormField {
    fields
        .iter()
        .find(|field| field.label == label)
        .unwrap_or_else(|| panic!("no {label} row in {fields:?}"))
}

fn labels(fields: &[FormField]) -> Vec<&str> {
    fields.iter().map(|field| field.label.as_str()).collect()
}

fn jobs_mut(resume: &mut Resume) -> &mut Vec<rg_model::Entry> {
    let section = resume
        .sections
        .iter_mut()
        .find(|section| section.kind == SectionKind::Experience)
        .unwrap();
    match &mut section.body {
        SectionBody::Entries(entries) => entries,
        _ => unreachable!(),
    }
}

#[test]
fn contact_fields_come_in_the_order_forms_ask_for_them() {
    let fields = fields_of(&alex_morgan(), "Senior", "en");
    assert_eq!(
        labels(&fields.contact),
        [
            "First name",
            "Last name",
            "Email",
            "Phone",
            "Country code",
            "City",
            "LinkedIn",
            "GitHub"
        ]
    );
}

#[test]
fn the_name_is_split_into_first_and_last_name() {
    let mut resume = alex_morgan();
    resume.header.name = Text::of(&lang("en"), "Mary Ann van Dyke");
    let fields = fields_of(&resume, "Senior", "en");
    assert_eq!(row(&fields.contact, "First name").value, "Mary Ann van");
    assert_eq!(row(&fields.contact, "Last name").value, "Dyke");

    resume.header.name = Text::of(&lang("en"), "Cher");
    let fields = fields_of(&resume, "Senior", "en");
    assert_eq!(row(&fields.contact, "First name").value, "Cher");
    assert_eq!(labels(&fields.contact)[1], "Email", "no last name row");
}

#[test]
fn email_phone_country_code_and_city_are_what_forms_want() {
    let fields = fields_of(&alex_morgan(), "Senior", "en");
    assert_eq!(
        row(&fields.contact, "Email").value,
        "alex.morgan@example.com"
    );
    assert_eq!(row(&fields.contact, "Phone").value, "+49 1512 3456789");
    assert_eq!(row(&fields.contact, "Country code").value, "+49");
    assert_eq!(row(&fields.contact, "City").value, "Berlin");
    assert_eq!(
        row(&fields.contact, "LinkedIn").value,
        "linkedin.com/in/alexmorgan"
    );
}

#[test]
fn the_city_follows_the_language() {
    let mut resume = alex_morgan();
    for contact in &mut resume.contacts {
        if let Contact::Location { text, .. } = contact {
            text.set(lang("de"), "München, Deutschland".to_owned());
        }
    }
    let fields = fields_of(&resume, "Senior", "de");
    assert_eq!(row(&fields.contact, "City").value, "München");
}

#[test]
fn a_resume_without_a_phone_has_neither_phone_nor_country_code() {
    let mut resume = alex_morgan();
    resume
        .contacts
        .retain(|contact| !matches!(contact, Contact::Phone { .. }));
    let fields = fields_of(&resume, "Senior", "en");
    assert_eq!(
        labels(&fields.contact),
        [
            "First name",
            "Last name",
            "Email",
            "City",
            "LinkedIn",
            "GitHub"
        ]
    );
}

#[test]
fn contacts_a_version_hides_are_not_listed() {
    let mut resume = alex_morgan();
    let email = resume
        .contacts
        .iter()
        .find(|contact| matches!(contact, Contact::Email { .. }))
        .unwrap()
        .id()
        .clone();
    resume.versions[0].excluded.insert(email);
    let fields = form_fields(&resume, &resume.versions[0].id, &lang("en"));
    assert!(!labels(&fields.contact).contains(&"Email"));
}

#[test]
fn a_job_lists_title_company_dates_and_description() {
    let fields = fields_of(&alex_morgan(), "Senior", "en");
    assert_eq!(fields.jobs.len(), 2, "the Senior version hides one job");
    let job = &fields.jobs[0];
    assert_eq!(
        labels(job),
        ["Job title", "Company", "From", "To", "Description"]
    );
    assert_eq!(row(job, "Job title").value, "Senior Data Engineer");
    assert_eq!(row(job, "Company").value, "Northwind Logistics");
    assert_eq!(row(job, "From").value, "03 / 2021");
    assert_eq!(row(job, "To").value, "Present");
    let second = &fields.jobs[1];
    assert_eq!(row(second, "To").value, "02 / 2021");
}

#[test]
fn the_description_is_the_bullets_as_plain_lines() {
    let fields = fields_of(&alex_morgan(), "Senior", "en");
    let description = row(&fields.jobs[0], "Description");
    assert_eq!(description.display, "3 bullets, as plain lines");
    let lines: Vec<&str> = description.value.lines().collect();
    assert_eq!(lines.len(), 3);
    assert!(lines[1].starts_with("Moved 40 nightly jobs to dbt"));
    assert!(lines.iter().all(|line| !line.starts_with(['-', '•', '–'])));
}

#[test]
fn bullets_a_version_hides_are_not_in_the_description() {
    let fields = fields_of(&alex_morgan(), "Startup", "en");
    assert_eq!(
        row(&fields.jobs[0], "Description").display,
        "2 bullets, as plain lines"
    );
}

#[test]
fn a_single_bullet_is_counted_in_the_singular() {
    let mut resume = alex_morgan();
    jobs_mut(&mut resume)[0].bullets.truncate(1);
    let fields = fields_of(&resume, "Senior", "en");
    assert_eq!(
        row(&fields.jobs[0], "Description").display,
        "1 bullet, as plain lines"
    );
}

#[test]
fn a_job_without_an_end_date_has_no_to_row() {
    let mut resume = alex_morgan();
    jobs_mut(&mut resume)[0].dates = DateRange {
        start: Some(PartialDate {
            year: 2021,
            month: Some(3),
        }),
        end: DateEnd::None,
    };
    let fields = fields_of(&resume, "Senior", "en");
    assert_eq!(
        labels(&fields.jobs[0]),
        ["Job title", "Company", "From", "Description"]
    );
}

#[test]
fn a_description_text_comes_before_the_bullets() {
    let mut resume = alex_morgan();
    let job = &mut jobs_mut(&mut resume)[0];
    job.description = Text::of(&lang("en"), "Owned the data platform.\n\nOn call weekly.");
    let fields = fields_of(&resume, "Senior", "en");
    let description = row(&fields.jobs[0], "Description");
    assert_eq!(description.display, "5 lines, as plain lines");
    assert!(
        description
            .value
            .starts_with("Owned the data platform.\nOn call weekly.\nDesigned")
    );
}

#[test]
fn a_job_with_nothing_to_fill_is_left_out() {
    let mut resume = alex_morgan();
    let jobs = jobs_mut(&mut resume);
    let mut empty = jobs[0].clone();
    empty.title = Text::new();
    empty.organization = Text::new();
    empty.dates = DateRange::default();
    empty.bullets.clear();
    jobs.push(empty);
    let fields = fields_of(&resume, "Senior", "en");
    assert_eq!(fields.jobs.len(), 2);
}

#[test]
fn a_school_lists_degree_school_and_years() {
    let fields = fields_of(&alex_morgan(), "Senior", "en");
    assert_eq!(fields.schools.len(), 1);
    let school = &fields.schools[0];
    assert_eq!(labels(school), ["Degree", "School", "From", "To"]);
    assert_eq!(row(school, "Degree").value, "BSc Computer Science");
    assert_eq!(
        row(school, "School").value,
        "Technical University of Berlin"
    );
    assert_eq!(row(school, "From").value, "2012", "a year without a month");
    assert_eq!(row(school, "To").value, "2016");
}

#[test]
fn a_version_that_hides_education_has_no_schools() {
    let fields = fields_of(&alex_morgan(), "Startup", "en");
    assert_eq!(fields.schools.len(), 0);
}

#[test]
fn german_fields_use_the_german_texts_and_heute() {
    let fields = fields_of(&alex_morgan(), "Senior", "de");
    let job = &fields.jobs[0];
    assert_eq!(row(job, "To").value, "heute");
    assert_eq!(
        row(job, "Company").value,
        "Northwind Logistics",
        "falls back"
    );
    assert!(
        row(job, "Description")
            .value
            .starts_with("Data-Warehouse für die Sendungsverfolgung")
    );
    let school = &fields.schools[0];
    assert_eq!(row(school, "Degree").value, "BSc Informatik");
    assert_eq!(row(school, "School").value, "Technische Universität Berlin");
    assert_eq!(row(&fields.contact, "City").value, "Berlin");
}

#[test]
fn all_fields_as_text_have_a_block_per_group() {
    let text = fields_of(&alex_morgan(), "Senior", "en").text();
    let blocks: Vec<&str> = text.split("\n\n").collect();
    assert_eq!(blocks.len(), 4, "contact, two jobs and a school: {text}");
    assert!(blocks[0].starts_with("Contact\nFirst name: Alex\nLast name: Morgan\n"));
    assert!(blocks[0].contains("\nPhone: +49 1512 3456789\n"));
    assert!(blocks[1].starts_with("Experience 1 of 2\nJob title: Senior Data Engineer\n"));
    assert!(blocks[1].contains("\nDescription:\nDesigned the shipment-tracking"));
    assert!(blocks[2].starts_with("Experience 2 of 2\n"));
    assert!(blocks[3].starts_with("Education\nDegree: BSc Computer Science\n"));
}

#[test]
fn an_empty_resume_has_no_text() {
    assert_eq!(FormFields::default().text(), "");
}

#[test]
fn the_form_lists_the_first_version_in_the_primary_language_by_default() {
    let env = env();
    let id = env.workspace.create_from_draft(alex_morgan()).unwrap();
    let form = env.workspace.fill_form(&id).unwrap();
    assert_eq!(form.name(), "Data engineer");
    assert_eq!(form.primary_language(), &lang("en"));
    let by_default = form.fields(None, None).unwrap();
    let explicit = form
        .fields(Some(&form.versions()[0].id), Some(&lang("en")))
        .unwrap();
    assert_eq!(by_default, explicit);
}

#[test]
fn the_form_refuses_an_unknown_version_or_language() {
    let env = env();
    let id = env.workspace.create_from_draft(alex_morgan()).unwrap();
    let form = env.workspace.fill_form(&id).unwrap();
    let unknown = rg_model::IdSource::next_id(&mut rg_model::SeededIds::new(5));
    assert!(matches!(
        form.fields(Some(&unknown), None),
        Err(SessionError::UnknownVersion(_))
    ));
    assert!(matches!(
        form.fields(None, Some(&lang("fr"))),
        Err(SessionError::UnknownLanguage(_))
    ));
}

#[test]
fn the_form_notices_when_the_editor_saves_a_change() {
    let env = env();
    let id = env.workspace.create_from_draft(alex_morgan()).unwrap();
    let form = env.workspace.fill_form(&id).unwrap();
    assert!(env.workspace.fill_form_is_current(&form).unwrap());

    let mut session = env.workspace.open_session(&id).unwrap();
    session
        .apply(rg_session::Intent::SetText {
            field: rg_model::FieldRef::new(rg_model::NodeId::header(), rg_model::FieldKind::Name),
            value: "Alexandra Morgan".to_owned(),
            target: rg_session::TextTarget::Shared,
        })
        .unwrap();
    session.save_now(env.now());

    assert!(!env.workspace.fill_form_is_current(&form).unwrap());
    let fresh = env.workspace.fill_form(&id).unwrap();
    assert_eq!(
        row(&fresh.fields(None, None).unwrap().contact, "First name").value,
        "Alexandra"
    );
}

#[test]
fn reading_the_form_does_not_write_the_file() {
    let env = env();
    let id = env.workspace.create_from_draft(alex_morgan()).unwrap();
    let before: Vec<_> = std::fs::read_dir(env.dir.path())
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            (
                entry.file_name(),
                entry.metadata().unwrap().modified().unwrap(),
            )
        })
        .collect();
    let form = env.workspace.fill_form(&id).unwrap();
    form.fields(None, None).unwrap();
    env.workspace.fill_form_is_current(&form).unwrap();
    let mut after: Vec<_> = std::fs::read_dir(env.dir.path())
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            (
                entry.file_name(),
                entry.metadata().unwrap().modified().unwrap(),
            )
        })
        .collect();
    let mut before = before;
    before.sort();
    after.sort();
    assert_eq!(before, after);
}
