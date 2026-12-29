//! Every rule of the check fires on the input it is about and stays quiet otherwise.

use pretty_assertions::assert_eq;
use rg_model::{
    DateEnd, FieldKind, FieldRef, LinkKind, NodeId, NodeValue, Op, ParentRef, Photo, PhotoType,
    SectionKind, StyledText, TextScope, VersionPatch,
};

use crate::finding::{MissingContact, Rule, Target};
use crate::testing::{
    add_bullet, check_at_today, clear_text, de, edit, en, entry, error, hint, month, rules,
    section_id, senior, set_dates, set_english, skill_id, version_id, year,
};
use crate::{CheckReport, LayoutFacts, check_layout, score_for};

fn senior_report() -> CheckReport {
    let (resume, version) = senior();
    check_at_today(&resume, &version, &en())
}

fn contact_id(resume: &rg_model::Resume, wanted: impl Fn(&rg_model::Contact) -> bool) -> NodeId {
    resume
        .contacts
        .iter()
        .find(|c| wanted(c))
        .unwrap()
        .id()
        .clone()
}

fn remove_contact(resume: &mut rg_model::Resume, wanted: impl Fn(&rg_model::Contact) -> bool) {
    let node = contact_id(resume, wanted);
    edit(resume, Op::Remove { node });
}

fn is_email(c: &rg_model::Contact) -> bool {
    matches!(c, rg_model::Contact::Email { .. })
}

fn is_phone(c: &rg_model::Contact) -> bool {
    matches!(c, rg_model::Contact::Phone { .. })
}

fn is_link(c: &rg_model::Contact) -> bool {
    matches!(c, rg_model::Contact::Link { .. })
}

fn is_linkedin(c: &rg_model::Contact) -> bool {
    matches!(
        c,
        rg_model::Contact::Link {
            kind: LinkKind::LinkedIn,
            ..
        }
    )
}

// The sample resume

#[test]
fn the_senior_version_is_ready_and_scores_as_in_the_design() {
    let report = senior_report();
    assert!(report.ready);
    assert_eq!(report.errors, vec![]);
    assert_eq!(report.score, 92);
    assert_eq!(report.hints.len(), 2);
}

#[test]
fn the_senior_version_hints_at_bullets_without_numbers_and_skills_without_evidence() {
    let report = senior_report();
    assert_eq!(
        rules(&report.hints),
        [Rule::BulletsWithoutNumbers, Rule::SkillsOnlyInSkills]
    );
    let bullets = hint(&report, Rule::BulletsWithoutNumbers).unwrap();
    assert_eq!(bullets.title, "2 bullets have no numbers");
    assert_eq!(bullets.detail, "Results with figures read stronger.");
    assert_eq!(bullets.targets.len(), 2);
    let (resume, _) = senior();
    let scala = skill_id(&resume, "Scala");
    let skills = hint(&report, Rule::SkillsOnlyInSkills).unwrap();
    assert!(
        skills
            .targets
            .contains(&Target::Field(FieldRef::new(scala, FieldKind::Skill)))
    );
}

#[test]
fn the_senior_version_passes_as_in_the_design() {
    let titles: Vec<_> = senior_report()
        .passes
        .iter()
        .map(|f| f.title.clone())
        .collect();
    assert_eq!(
        titles,
        [
            "Text is selectable, single column",
            "Contacts found: email, phone, 2 links",
            "Dates are consistent, newest first",
        ]
    );
}

#[test]
fn a_single_unbacked_skill_reads_as_in_the_design() {
    let (mut resume, version) = senior();
    // Every skill but Scala gets a bullet that names it.
    let skills = [
        "Python",
        "SQL",
        "Go",
        "Spark",
        "Flink",
        "Kafka",
        "dbt",
        "Airflow",
        "Snowflake",
        "BigQuery",
        "AWS",
        "GCP",
        "Terraform",
        "Docker",
        "Kubernetes",
    ];
    add_bullet(&mut resume, "Northwind Logistics", &skills.join(", "));
    let report = check_at_today(&resume, &version, &en());
    let skills = hint(&report, Rule::SkillsOnlyInSkills).unwrap();
    assert_eq!(skills.title, "Scala is listed in Skills only");
    assert_eq!(skills.detail, "Back it with a bullet, or drop it.");
}

#[test]
fn other_versions_and_german_are_checked_for_their_own_content() {
    let (resume, _) = senior();
    let startup = version_id(&resume, "Startup");
    let report = check_at_today(&resume, &startup, &en());
    assert!(report.ready);
    let german = check_at_today(&resume, &version_id(&resume, "Senior"), &de());
    assert_eq!(
        hint(&german, Rule::UntranslatedTexts).unwrap().title,
        "2 texts are not translated to German"
    );
}

// Errors

#[test]
fn a_missing_name_is_an_error_that_blocks_export() {
    let (mut resume, version) = senior();
    clear_text(&mut resume, &NodeId::header(), FieldKind::Name);
    let report = check_at_today(&resume, &version, &en());
    let finding = error(&report, Rule::NoName).unwrap();
    assert_eq!(finding.title, "Add your name");
    assert_eq!(finding.detail, "The header has no name.");
    assert_eq!(
        finding.targets,
        [Target::Field(FieldRef::new(
            NodeId::header(),
            FieldKind::Name
        ))]
    );
    assert!(!report.ready);
    assert!(error(&senior_report(), Rule::NoName).is_none());
}

#[test]
fn a_name_made_of_spaces_is_no_name() {
    let (mut resume, version) = senior();
    set_english(&mut resume, &NodeId::header(), FieldKind::Name, "   ");
    assert!(error(&check_at_today(&resume, &version, &en()), Rule::NoName).is_some());
}

#[test]
fn a_version_without_sections_is_an_error_pointing_at_the_version() {
    let (mut resume, version) = senior();
    for section in resume.sections.clone() {
        edit(
            &mut resume,
            Op::SetIncluded {
                version: version.clone(),
                node: section.id,
                included: false,
            },
        );
    }
    let report = check_at_today(&resume, &version, &en());
    let finding = error(&report, Rule::NoSections).unwrap();
    assert_eq!(finding.title, "No sections in this version");
    assert_eq!(finding.detail, "Tick some in What's included.");
    assert_eq!(finding.targets, [Target::Node(version)]);
    assert!(error(&senior_report(), Rule::NoSections).is_none());
}

#[test]
fn an_email_that_cannot_be_an_address_is_an_error() {
    let (mut resume, version) = senior();
    let node = contact_id(&resume, is_email);
    edit(
        &mut resume,
        Op::SetValue {
            node: node.clone(),
            value: NodeValue::EmailAddress("alex@".into()),
        },
    );
    let report = check_at_today(&resume, &version, &en());
    let finding = error(&report, Rule::InvalidEmail).unwrap();
    assert_eq!(finding.targets, [Target::Node(node)]);
    assert!(
        hint(&report, Rule::NoEmail).is_none(),
        "an invalid email is not a missing one"
    );
}

#[test]
fn a_phone_number_that_does_not_parse_is_an_error() {
    let (mut resume, version) = senior();
    let node = contact_id(&resume, is_phone);
    edit(
        &mut resume,
        Op::SetValue {
            node,
            value: NodeValue::PhoneNumber {
                number: "+49".into(),
                region: Some("DE".into()),
            },
        },
    );
    let report = check_at_today(&resume, &version, &en());
    assert!(error(&report, Rule::InvalidPhone).is_some());
    assert!(hint(&report, Rule::PhoneWithoutCountryCode).is_none());
}

#[test]
fn contact_links_and_entry_links_must_be_web_addresses() {
    let (mut resume, _) = senior();
    let node = contact_id(&resume, is_linkedin);
    edit(
        &mut resume,
        Op::SetValue {
            node,
            value: NodeValue::LinkTarget {
                kind: LinkKind::LinkedIn,
                url: "linkedin".into(),
            },
        },
    );
    let northwind = entry(&resume, "Northwind Logistics").id.clone();
    edit(
        &mut resume,
        Op::SetValue {
            node: northwind.clone(),
            value: NodeValue::EntryLink(Some("not a link".into())),
        },
    );
    let report = check_at_today(&resume, &version_id(&resume, "Senior"), &en());
    let links: Vec<_> = report
        .errors
        .iter()
        .filter(|f| f.rule == Rule::InvalidLink)
        .collect();
    assert_eq!(links.len(), 2);
    assert!(
        links
            .iter()
            .any(|f| f.targets == [Target::Node(northwind.clone())])
    );
    assert_eq!(links[0].title, "Fix a link");
}

#[test]
fn a_broken_link_inside_a_text_is_an_error_on_its_field_and_a_good_one_is_not() {
    let (mut resume, version) = senior();
    let bullet = entry(&resume, "Northwind Logistics").bullets[0].id.clone();
    let field = FieldRef::new(bullet, FieldKind::Bullet);
    let linked = |address: &str| {
        let mut text = StyledText::from("Built the platform");
        text.set_link(&(10..18), Some(address));
        Op::SetText {
            field: field.clone(),
            lang: en(),
            scope: TextScope::Shared,
            value: Some(text),
        }
    };
    edit(&mut resume, linked("example.com/platform"));
    let report = check_at_today(&resume, &version, &en());
    assert!(error(&report, Rule::InvalidLink).is_none());

    edit(&mut resume, linked("not a link"));
    let report = check_at_today(&resume, &version, &en());
    let finding = error(&report, Rule::InvalidLink).expect("the address is broken");
    assert_eq!(finding.targets, [Target::Field(field)]);
}

#[test]
fn a_link_the_version_hides_is_not_checked() {
    let (mut resume, version) = senior();
    // The Projects section is hidden in Senior; give its entry a bad link.
    let project = entry(&resume, "Open source").id.clone();
    edit(
        &mut resume,
        Op::SetValue {
            node: project,
            value: NodeValue::EntryLink(Some("nope".into())),
        },
    );
    assert!(error(&check_at_today(&resume, &version, &en()), Rule::InvalidLink).is_none());
    let startup = version_id(&resume, "Startup");
    assert!(error(&check_at_today(&resume, &startup, &en()), Rule::InvalidLink).is_some());
}

#[test]
fn an_own_link_of_a_language_is_checked_in_that_language_only() {
    let (mut resume, version) = senior();
    let node = entry(&resume, "Northwind Logistics").id.clone();
    let de: rg_model::LangTag = "de".parse().unwrap();
    edit(
        &mut resume,
        Op::SetValue {
            node,
            value: NodeValue::OwnEntryLink {
                lang: de.clone(),
                link: Some("nope".into()),
            },
        },
    );
    assert!(error(&check_at_today(&resume, &version, &de), Rule::InvalidLink).is_some());
    assert!(error(&check_at_today(&resume, &version, &en()), Rule::InvalidLink).is_none());
}

#[test]
fn errors_do_not_depend_on_hints_and_each_one_is_listed() {
    let (mut resume, version) = senior();
    clear_text(&mut resume, &NodeId::header(), FieldKind::Name);
    let node = contact_id(&resume, is_email);
    edit(
        &mut resume,
        Op::SetValue {
            node,
            value: NodeValue::EmailAddress("x".into()),
        },
    );
    let report = check_at_today(&resume, &version, &en());
    assert_eq!(rules(&report.errors), [Rule::NoName, Rule::InvalidEmail]);
    assert_eq!(report.hints.len(), 2);
    assert!(report.score <= 54);
}

// Hints: contacts

#[test]
fn no_email_is_a_hint_with_the_designs_wording() {
    let (mut resume, version) = senior();
    remove_contact(&mut resume, is_email);
    let report = check_at_today(&resume, &version, &en());
    let finding = hint(&report, Rule::NoEmail).unwrap();
    assert_eq!(finding.title, "No email in the contacts");
    assert_eq!(finding.detail, "Screening tools file contacts from it.");
    assert_eq!(finding.targets, [Target::NewContact(MissingContact::Email)]);
    assert!(Rule::NoEmail.adds_missing());
    assert!(report.ready);
    assert!(hint(&senior_report(), Rule::NoEmail).is_none());
}

#[test]
fn hiding_the_contact_block_reads_as_no_contacts() {
    let (mut resume, version) = senior();
    edit(
        &mut resume,
        Op::SetIncluded {
            version: version.clone(),
            node: NodeId::contacts(),
            included: false,
        },
    );
    let report = check_at_today(&resume, &version, &en());
    assert!(hint(&report, Rule::NoEmail).is_some());
    assert!(hint(&report, Rule::NoProfileLink).is_some());
    assert!(!report.passes.iter().any(|f| f.rule == Rule::ContactsFound));
}

#[test]
fn a_phone_without_a_country_code_is_a_hint() {
    let (mut resume, version) = senior();
    let node = contact_id(&resume, is_phone);
    edit(
        &mut resume,
        Op::SetValue {
            node: node.clone(),
            value: NodeValue::PhoneNumber {
                number: "015123456789".into(),
                region: Some("DE".into()),
            },
        },
    );
    let report = check_at_today(&resume, &version, &en());
    let finding = hint(&report, Rule::PhoneWithoutCountryCode).unwrap();
    assert_eq!(finding.targets, [Target::Node(node)]);
    assert!(error(&report, Rule::InvalidPhone).is_none());
    assert!(hint(&senior_report(), Rule::PhoneWithoutCountryCode).is_none());
}

#[test]
fn any_profile_or_portfolio_link_satisfies_the_profile_hint() {
    let (mut resume, version) = senior();
    remove_contact(&mut resume, is_linkedin);
    let report = check_at_today(&resume, &version, &en());
    assert!(
        hint(&report, Rule::NoProfileLink).is_none(),
        "another link stands in for LinkedIn"
    );
}

#[test]
fn a_resume_without_any_link_gets_a_soft_profile_hint() {
    let (mut resume, version) = senior();
    while resume.contacts.iter().any(is_link) {
        remove_contact(&mut resume, is_link);
    }
    let report = check_at_today(&resume, &version, &en());
    let finding = hint(&report, Rule::NoProfileLink).unwrap();
    assert_eq!(finding.title, "No link to a profile or portfolio");
    assert_eq!(
        finding.targets,
        [Target::NewContact(MissingContact::ProfileLink)]
    );
    assert_eq!(Rule::NoProfileLink.weight(), 2);
    assert!(hint(&senior_report(), Rule::NoProfileLink).is_none());
}

#[test]
fn the_contacts_pass_lists_only_what_exists() {
    let (mut resume, version) = senior();
    remove_contact(&mut resume, is_phone);
    remove_contact(&mut resume, is_linkedin);
    let report = check_at_today(&resume, &version, &en());
    let pass = report
        .passes
        .iter()
        .find(|f| f.rule == Rule::ContactsFound)
        .unwrap();
    assert_eq!(pass.title, "Contacts found: email, 1 link");
}

// Hints: content

#[test]
fn a_missing_headline_is_a_hint_and_a_versions_own_headline_counts() {
    let (mut resume, version) = senior();
    clear_text(&mut resume, &NodeId::header(), FieldKind::Headline);
    let report = check_at_today(&resume, &version, &en());
    let finding = hint(&report, Rule::NoHeadline).unwrap();
    assert_eq!(
        finding.targets,
        [Target::Field(FieldRef::new(
            NodeId::header(),
            FieldKind::Headline
        ))]
    );
    edit(
        &mut resume,
        Op::SetText {
            field: FieldRef::new(NodeId::header(), FieldKind::Headline),
            lang: en(),
            scope: TextScope::Version(version.clone()),
            value: Some("Staff Data Engineer".into()),
        },
    );
    assert!(hint(&check_at_today(&resume, &version, &en()), Rule::NoHeadline).is_none());
}

#[test]
fn bullets_with_a_figure_are_not_counted_and_the_count_is_in_the_title() {
    let (mut resume, version) = senior();
    add_bullet(
        &mut resume,
        "Northwind Logistics",
        "Mentored three engineers",
    );
    add_bullet(&mut resume, "Northwind Logistics", "Mentored 3 engineers");
    let report = check_at_today(&resume, &version, &en());
    assert_eq!(
        hint(&report, Rule::BulletsWithoutNumbers).unwrap().title,
        "3 bullets have no numbers"
    );
}

#[test]
fn one_bullet_without_numbers_is_said_in_the_singular() {
    let (mut resume, version) = senior();
    for bullet in resume.sections.clone().iter().flat_map(|s| match &s.body {
        rg_model::SectionBody::Entries(entries) => {
            entries.iter().flat_map(|e| e.bullets.clone()).collect()
        }
        _ => vec![],
    }) {
        set_english(
            &mut resume,
            &bullet.id,
            FieldKind::Bullet,
            "Shipped 1 thing",
        );
    }
    add_bullet(&mut resume, "Clinic Labs", "Shipped a thing");
    let report = check_at_today(&resume, &version, &en());
    assert_eq!(
        hint(&report, Rule::BulletsWithoutNumbers).unwrap().title,
        "1 bullet has no numbers"
    );
}

#[test]
fn hidden_bullets_are_not_counted() {
    let (mut resume, version) = senior();
    let id = add_bullet(&mut resume, "Clinic Labs", "A bullet without figures");
    let before = hint(
        &check_at_today(&resume, &version, &en()),
        Rule::BulletsWithoutNumbers,
    )
    .unwrap()
    .targets
    .len();
    edit(
        &mut resume,
        Op::SetIncluded {
            version: version.clone(),
            node: id,
            included: false,
        },
    );
    let after = hint(
        &check_at_today(&resume, &version, &en()),
        Rule::BulletsWithoutNumbers,
    )
    .unwrap()
    .targets
    .len();
    assert_eq!(before, after + 1);
}

#[test]
fn a_skill_named_by_an_alias_in_a_bullet_is_backed() {
    let (mut resume, version) = senior();
    add_bullet(&mut resume, "Northwind Logistics", "Ran 12 services on k8s");
    let report = check_at_today(&resume, &version, &en());
    let skills = hint(&report, Rule::SkillsOnlyInSkills).unwrap();
    let kubernetes = skill_id(&resume, "Kubernetes");
    assert!(
        !skills
            .targets
            .contains(&Target::Field(FieldRef::new(kubernetes, FieldKind::Skill)))
    );
}

#[test]
fn a_skill_backed_only_by_a_hidden_entry_is_still_unbacked_in_this_version() {
    let (mut resume, version) = senior();
    // Brightpath is hidden in Senior.
    add_bullet(&mut resume, "Brightpath", "Wrote Scala jobs for 3 reports");
    let report = check_at_today(&resume, &version, &en());
    let scala = skill_id(&resume, "Scala");
    assert!(
        hint(&report, Rule::SkillsOnlyInSkills)
            .unwrap()
            .targets
            .contains(&Target::Field(FieldRef::new(
                scala.clone(),
                FieldKind::Skill
            )))
    );
    let brightpath = entry(&resume, "Brightpath").id.clone();
    edit(
        &mut resume,
        Op::SetIncluded {
            version: version.clone(),
            node: brightpath,
            included: true,
        },
    );
    let report = check_at_today(&resume, &version, &en());
    assert!(
        !hint(&report, Rule::SkillsOnlyInSkills)
            .unwrap()
            .targets
            .contains(&Target::Field(FieldRef::new(scala, FieldKind::Skill)))
    );
}

#[test]
fn skills_are_not_reported_when_the_version_has_no_other_text() {
    let (mut resume, version) = senior();
    for section in resume.sections.clone() {
        if section.kind != SectionKind::Skills {
            edit(
                &mut resume,
                Op::SetIncluded {
                    version: version.clone(),
                    node: section.id,
                    included: false,
                },
            );
        }
    }
    clear_text(&mut resume, &NodeId::header(), FieldKind::Headline);
    assert!(
        hint(
            &check_at_today(&resume, &version, &en()),
            Rule::SkillsOnlyInSkills
        )
        .is_none()
    );
}

#[test]
fn a_very_long_bullet_is_a_hint() {
    let (mut resume, version) = senior();
    add_bullet(&mut resume, "Clinic Labs", &"word ".repeat(60));
    let report = check_at_today(&resume, &version, &en());
    assert_eq!(
        hint(&report, Rule::LongBullets).unwrap().title,
        "1 bullet is very long"
    );
    assert!(hint(&senior_report(), Rule::LongBullets).is_none());
}

#[test]
fn a_shown_photo_is_a_hint_and_a_hidden_one_is_not() {
    let (mut resume, version) = senior();
    edit(
        &mut resume,
        Op::SetValue {
            node: NodeId::header(),
            value: NodeValue::Photo(Some(Photo {
                file: "photo.jpg".into(),
                media_type: PhotoType::Jpeg,
            })),
        },
    );
    assert!(hint(&check_at_today(&resume, &version, &en()), Rule::PhotoShown).is_none());
    edit(
        &mut resume,
        Op::SetVersion {
            version: version.clone(),
            patch: VersionPatch {
                photo_visible: Some(true),
                ..VersionPatch::default()
            },
        },
    );
    let report = check_at_today(&resume, &version, &en());
    assert_eq!(
        hint(&report, Rule::PhotoShown).unwrap().title,
        "A photo is shown"
    );
}

#[test]
fn an_empty_section_is_a_hint_naming_it() {
    let (mut resume, version) = senior();
    let summary = section_id(&resume, SectionKind::Summary);
    clear_text(&mut resume, &summary, FieldKind::Prose);
    let report = check_at_today(&resume, &version, &en());
    let finding = hint(&report, Rule::EmptySection).unwrap();
    assert_eq!(finding.title, "Summary is empty");
    assert_eq!(finding.targets, [Target::Node(summary)]);
    assert!(hint(&senior_report(), Rule::EmptySection).is_none());
}

#[test]
fn a_section_whose_entries_are_all_hidden_is_empty() {
    let (mut resume, version) = senior();
    let education = entry(&resume, "Technical University of Berlin").id.clone();
    edit(
        &mut resume,
        Op::SetIncluded {
            version: version.clone(),
            node: education,
            included: false,
        },
    );
    let report = check_at_today(&resume, &version, &en());
    assert_eq!(
        hint(&report, Rule::EmptySection).unwrap().title,
        "Education is empty"
    );
}

#[test]
fn untranslated_texts_are_counted_in_the_language_being_checked_only() {
    let (resume, version) = senior();
    let german = check_at_today(&resume, &version, &de());
    let finding = hint(&german, Rule::UntranslatedTexts).unwrap();
    assert_eq!(finding.detail, "They print in English for now.");
    assert_eq!(finding.targets.len(), 2);
    assert!(
        hint(
            &check_at_today(&resume, &version, &en()),
            Rule::UntranslatedTexts
        )
        .is_none()
    );
}

// Hints: dates

#[test]
fn a_job_without_a_complete_date_range_is_a_hint() {
    let (mut resume, version) = senior();
    set_dates(
        &mut resume,
        "Clinic Labs",
        None,
        DateEnd::Date(month(2021, 2)),
    );
    let report = check_at_today(&resume, &version, &en());
    let finding = hint(&report, Rule::MissingDates).unwrap();
    assert_eq!(finding.title, "A job has no complete dates");
    set_dates(
        &mut resume,
        "Northwind Logistics",
        Some(month(2021, 3)),
        DateEnd::None,
    );
    let report = check_at_today(&resume, &version, &en());
    assert_eq!(
        hint(&report, Rule::MissingDates).unwrap().title,
        "2 jobs have no complete dates"
    );
    assert!(
        !report
            .passes
            .iter()
            .any(|f| f.rule == Rule::DatesConsistent)
    );
}

#[test]
fn education_without_an_end_date_is_not_a_missing_date() {
    let (mut resume, version) = senior();
    set_dates(
        &mut resume,
        "Technical University of Berlin",
        Some(year(2012)),
        DateEnd::None,
    );
    assert!(
        hint(
            &check_at_today(&resume, &version, &en()),
            Rule::MissingDates
        )
        .is_none()
    );
}

#[test]
fn a_section_that_mixes_months_and_years_is_a_hint_naming_the_odd_entry() {
    let (mut resume, version) = senior();
    set_dates(
        &mut resume,
        "Clinic Labs",
        Some(year(2018)),
        DateEnd::Date(month(2021, 2)),
    );
    let report = check_at_today(&resume, &version, &en());
    let finding = hint(&report, Rule::InconsistentDateFormats).unwrap();
    assert_eq!(
        finding.targets,
        [Target::Node(entry(&resume, "Clinic Labs").id.clone())]
    );
    // Years in Education and months in Experience are separate sections.
    assert!(hint(&senior_report(), Rule::InconsistentDateFormats).is_none());
}

#[test]
fn entries_not_in_reverse_chronological_order_are_a_hint() {
    let (mut resume, version) = senior();
    let section = section_id(&resume, SectionKind::Experience);
    let clinic = entry(&resume, "Clinic Labs").id.clone();
    edit(
        &mut resume,
        Op::Move {
            node: clinic.clone(),
            parent: ParentRef::SectionBody { section },
            index: 0,
        },
    );
    let report = check_at_today(&resume, &version, &en());
    let finding = hint(&report, Rule::NotNewestFirst).unwrap();
    assert_eq!(finding.title, "Experience is not newest first");
    assert_eq!(finding.targets.len(), 1);
    assert!(hint(&senior_report(), Rule::NotNewestFirst).is_none());
}

#[test]
fn a_running_job_that_started_earlier_still_goes_first() {
    let (mut resume, version) = senior();
    set_dates(
        &mut resume,
        "Northwind Logistics",
        Some(month(2015, 1)),
        DateEnd::Present,
    );
    set_dates(
        &mut resume,
        "Clinic Labs",
        Some(month(2018, 6)),
        DateEnd::Date(month(2019, 2)),
    );
    assert!(
        hint(
            &check_at_today(&resume, &version, &en()),
            Rule::NotNewestFirst
        )
        .is_none()
    );
}

#[test]
fn jobs_that_overlap_by_more_than_three_months_are_a_hint() {
    let (mut resume, version) = senior();
    set_dates(
        &mut resume,
        "Clinic Labs",
        Some(month(2018, 6)),
        DateEnd::Date(month(2021, 5)),
    );
    assert!(
        hint(
            &check_at_today(&resume, &version, &en()),
            Rule::OverlappingDates
        )
        .is_none(),
        "two months of handover is fine"
    );
    set_dates(
        &mut resume,
        "Clinic Labs",
        Some(month(2018, 6)),
        DateEnd::Date(month(2022, 6)),
    );
    let report = check_at_today(&resume, &version, &en());
    let finding = hint(&report, Rule::OverlappingDates).unwrap();
    assert_eq!(
        finding.title,
        "\"Northwind Logistics\" and \"Clinic Labs\" overlap"
    );
    assert_eq!(finding.targets.len(), 2);
}

#[test]
fn a_running_job_overlaps_until_today() {
    let (mut resume, version) = senior();
    set_dates(
        &mut resume,
        "Clinic Labs",
        Some(month(2018, 6)),
        DateEnd::Present,
    );
    assert!(
        hint(
            &check_at_today(&resume, &version, &en()),
            Rule::OverlappingDates
        )
        .is_some()
    );
}

#[test]
fn dates_in_the_future_are_a_hint_except_a_graduation() {
    let (mut resume, version) = senior();
    set_dates(
        &mut resume,
        "Technical University of Berlin",
        Some(year(2024)),
        DateEnd::Date(year(2030)),
    );
    assert!(hint(&check_at_today(&resume, &version, &en()), Rule::FutureDates).is_none());
    set_dates(
        &mut resume,
        "Clinic Labs",
        Some(month(2018, 6)),
        DateEnd::Date(month(2027, 1)),
    );
    let report = check_at_today(&resume, &version, &en());
    assert_eq!(
        hint(&report, Rule::FutureDates).unwrap().title,
        "1 entry has dates that lie in the future"
    );
    set_dates(
        &mut resume,
        "Clinic Labs",
        Some(month(2018, 6)),
        DateEnd::Date(year(2026)),
    );
    assert!(
        hint(&check_at_today(&resume, &version, &en()), Rule::FutureDates).is_none(),
        "this year is not the future"
    );
}

// Hints: layout

#[test]
fn more_than_two_pages_is_a_hint_added_from_the_layout() {
    let mut report = senior_report();
    check_layout(
        &mut report,
        &LayoutFacts {
            pages: 2,
            overflowing_fields: vec![],
            ..LayoutFacts::default()
        },
    );
    assert!(hint(&report, Rule::TooManyPages).is_none());
    check_layout(
        &mut report,
        &LayoutFacts {
            pages: 3,
            overflowing_fields: vec![],
            ..LayoutFacts::default()
        },
    );
    assert_eq!(
        hint(&report, Rule::TooManyPages).unwrap().title,
        "The resume runs to 3 pages"
    );
    assert_eq!(report.score, 86);
}

#[test]
fn layout_hints_are_replaced_on_every_call_and_overflowing_fields_are_targets() {
    let mut report = senior_report();
    let field = FieldRef::new(NodeId::header(), FieldKind::Name);
    check_layout(
        &mut report,
        &LayoutFacts {
            pages: 4,
            overflowing_fields: vec![field.clone()],
            ..LayoutFacts::default()
        },
    );
    assert_eq!(report.hints.len(), 4);
    let overflow = hint(&report, Rule::OverflowingText).unwrap();
    assert_eq!(overflow.title, "1 text is wider than the page");
    assert_eq!(overflow.targets, [Target::Field(field)]);
    check_layout(&mut report, &LayoutFacts::default());
    assert_eq!(report, senior_report());
}

#[test]
fn characters_no_font_prints_are_an_error_that_names_them_and_opens_their_texts() {
    let mut report = senior_report();
    let field = FieldRef::new(NodeId::header(), FieldKind::Name);
    check_layout(
        &mut report,
        &LayoutFacts {
            pages: 1,
            unprintable_characters: vec!['\u{1F600}', '\u{1F680}'],
            unprintable_targets: vec![Target::Field(field.clone())],
            ..LayoutFacts::default()
        },
    );
    let finding = error(&report, Rule::UnprintableCharacters).unwrap();
    assert_eq!(
        finding.title,
        "2 characters can't be printed: \u{1F600} \u{1F680}"
    );
    assert_eq!(finding.targets, [Target::Field(field)]);
    assert!(!report.ready);
    check_layout(&mut report, &LayoutFacts::default());
    assert_eq!(report, senior_report());
}

#[test]
fn a_long_list_of_unprintable_characters_is_cut_short() {
    let mut report = senior_report();
    let characters: Vec<char> = ('\u{1F600}'..='\u{1F609}').collect();
    check_layout(
        &mut report,
        &LayoutFacts {
            pages: 1,
            unprintable_characters: characters,
            ..LayoutFacts::default()
        },
    );
    let title = &error(&report, Rule::UnprintableCharacters).unwrap().title;
    let listed = title
        .strip_prefix("10 characters can't be printed: ")
        .unwrap();
    // Eight characters, then an ellipsis.
    assert_eq!(listed.split(' ').count(), 9);
    assert!(listed.ends_with('\u{2026}'));
}

// Score

#[test]
fn more_errors_never_raise_the_score_of_a_real_version() {
    let (resume, _) = senior();
    for version in &resume.versions {
        for lang in [en(), de()] {
            let mut edited = resume.clone();
            let mut previous = check_at_today(&edited, &version.id, &lang).score;
            clear_text(&mut edited, &NodeId::header(), FieldKind::Name);
            let node = contact_id(&edited, is_email);
            for step in 0..3 {
                match step {
                    0 => {}
                    1 => edit(
                        &mut edited,
                        Op::SetValue {
                            node: node.clone(),
                            value: NodeValue::EmailAddress("x".into()),
                        },
                    ),
                    _ => edit(
                        &mut edited,
                        Op::SetIncluded {
                            version: version.id.clone(),
                            node: NodeId::contacts(),
                            included: false,
                        },
                    ),
                }
                let score = check_at_today(&edited, &version.id, &lang).score;
                if step < 2 {
                    assert!(score <= previous, "{} {lang} step {step}", version.name);
                }
                previous = score;
            }
        }
    }
}

#[test]
fn the_score_is_the_formula_applied_to_the_findings() {
    let (mut resume, version) = senior();
    remove_contact(&mut resume, is_email);
    let report = check_at_today(&resume, &version, &en());
    let weight: u32 = report.hints.iter().map(|f| f.rule.weight()).sum();
    assert_eq!(report.score, score_for(report.errors.len(), weight));
    assert_eq!(report.score, 82);
}

#[test]
fn the_check_is_deterministic_and_serializes() {
    let (resume, version) = senior();
    let first = check_at_today(&resume, &version, &en());
    assert_eq!(first, check_at_today(&resume, &version, &en()));
    let json = serde_json::to_value(&first).unwrap();
    assert_eq!(json["score"], 92);
    assert_eq!(json["hints"][0]["rule"], "bullets_without_numbers");
    assert!(json["hints"][0]["targets"][0]["field"].is_string());
}

#[test]
fn the_check_of_an_unknown_version_does_not_panic() {
    let (resume, _) = senior();
    let report = check_at_today(&resume, &crate::testing::new_id(), &en());
    assert!(report.ready);
}
