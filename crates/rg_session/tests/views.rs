//! Derived views: computed lazily, cached, recomputed after changes.

mod common;

use common::{env, job, lang, section_id, version_id};
use pretty_assertions::assert_eq;
use rg_check::Rule;
use rg_model::{
    Accent, AccentName, FieldKind, FieldRef, NodeId, NodeKind, PageSize, SectionKind, ThemeRef,
};
use rg_scene::Size;
use rg_session::{DesignPatch, Intent, NewContent, SaveStatus, TextTarget, VersionStart};

fn edit_bullet(session: &mut rg_session::Session, text: &str) {
    let bullet = job(session.resume(), "Clinic Labs").bullets[0].id.clone();
    session
        .apply(Intent::SetText {
            field: FieldRef::new(bullet, FieldKind::Bullet),
            value: text.into(),
            target: TextTarget::Shared,
        })
        .unwrap();
}

#[test]
fn reading_the_page_twice_lays_it_out_once() {
    let env = env();
    let mut session = env.open_sample();
    assert_eq!(
        session.compute_counts().layouts,
        0,
        "nothing is computed until asked"
    );
    let pages = session.page().report.pages;
    let again = session.page().report.pages;
    assert_eq!((pages, again), (1, 1));
    assert_eq!(session.compute_counts().layouts, 1);
}

#[test]
fn the_check_reuses_the_page_and_is_cached_too() {
    let env = env();
    let mut session = env.open_sample();
    let score = session.check().score;
    session.check();
    session.status_bar();
    session.plain_text();
    let counts = session.compute_counts();
    assert_eq!((counts.layouts, counts.checks), (1, 1));
    assert_eq!(session.status_bar().screening_score, score);
}

#[test]
fn a_change_makes_the_page_and_the_check_stale_and_the_next_read_computes_them_again() {
    let env = env();
    let mut session = env.open_sample();
    let before = session.plain_text();
    session.check();
    edit_bullet(&mut session, "A brand new first bullet");
    let after = session.plain_text();
    assert_ne!(before, after);
    assert!(after.contains("A brand new first bullet"));
    session.check();
    let counts = session.compute_counts();
    assert_eq!((counts.layouts, counts.checks), (2, 2));
}

#[test]
fn switching_version_or_language_lays_the_page_out_again() {
    let env = env();
    let mut session = env.open_sample();
    session.page();
    let startup = version_id(session.resume(), "Startup");
    session.select_version(&startup).unwrap();
    session.page();
    session.select_language(&lang("de")).unwrap();
    let german = session.page().document.lang.clone();
    assert_eq!(german, "de");
    assert_eq!(session.compute_counts().layouts, 3);
}

#[test]
fn the_design_of_the_version_reaches_the_page() {
    let env = env();
    let mut session = env.open_sample();
    let stripe = version_id(session.resume(), "Platform \u{b7} Stripe");
    session.select_version(&stripe).unwrap();
    assert_eq!(session.page().document.pages[0].size, Size::US_LETTER);
    let startup = version_id(session.resume(), "Startup");
    session.select_version(&startup).unwrap();
    assert_eq!(
        session.page().report.fit,
        Some(true),
        "fit to one page is on in Startup"
    );
    assert_eq!(session.page().document.pages[0].size, Size::A4);

    let senior = version_id(session.resume(), "Senior");
    session.select_version(&senior).unwrap();
    assert_eq!(session.page().report.fit, None);
    let plain = session.page().document.clone();
    for patch in [
        DesignPatch {
            accent: Some(Accent::Named(AccentName::Violet)),
            ..DesignPatch::default()
        },
        DesignPatch {
            page: Some(PageSize::UsLetter),
            ..DesignPatch::default()
        },
        DesignPatch {
            theme: Some(ThemeRef::Builtin("editorial".into())),
            ..DesignPatch::default()
        },
        DesignPatch {
            density: Some(rg_model::Density::Compact),
            ..DesignPatch::default()
        },
        DesignPatch {
            font: Some(rg_model::FontChoice::Family("Gelasio".into())),
            ..DesignPatch::default()
        },
    ] {
        session.apply(Intent::SetDesign(patch.clone())).unwrap();
        assert_ne!(session.page().document, plain, "{patch:?}");
        session.undo().unwrap();
        assert_eq!(session.page().document, plain, "undo of {patch:?}");
    }
}

#[test]
fn a_resume_that_runs_to_three_pages_gets_the_page_count_hint_from_the_layout() {
    let env = env();
    let mut session = env.open_sample();
    assert!(
        session
            .check()
            .hints
            .iter()
            .all(|h| h.rule != Rule::TooManyPages)
    );
    let entry = job(session.resume(), "Northwind Logistics").id.clone();
    let texts = (0..160)
        .map(|n| {
            format!("Delivered result number {n} with measurable impact for the business").into()
        })
        .collect();
    session
        .apply(Intent::Insert {
            content: NewContent::Bullets { entry, texts },
            index: None,
        })
        .unwrap();
    assert!(session.page().report.pages > 2);
    assert!(
        session
            .check()
            .hints
            .iter()
            .any(|h| h.rule == Rule::TooManyPages)
    );
}

#[test]
fn the_keyword_match_exists_only_for_a_version_with_a_job_post_and_is_cached() {
    let env = env();
    let mut session = env.open_sample();
    assert!(session.keyword_match().is_none());
    assert_eq!(session.compute_counts().keyword_matches, 0);
    let stripe = version_id(session.resume(), "Platform \u{b7} Stripe");
    session.select_version(&stripe).unwrap();
    let matched = session.keyword_match().unwrap();
    assert!(matched.total() > 0);
    session.keyword_match();
    assert_eq!(session.compute_counts().keyword_matches, 1);
    session
        .apply(Intent::SetJobText {
            text: "Rust and Terraform".into(),
        })
        .unwrap();
    let matched = session.keyword_match().unwrap();
    let names: Vec<_> = matched
        .in_version
        .iter()
        .chain(&matched.missing)
        .map(|k| k.keyword.clone())
        .collect();
    assert!(names.contains(&"Terraform".to_owned()), "{names:?}");
    assert_eq!(session.compute_counts().keyword_matches, 2);
}

#[test]
fn the_outline_names_the_resume_also_after_a_rename_and_its_undo() {
    let env = env();
    let mut session = env.open_sample();
    let before = session.outline().resume_name;
    session
        .apply(Intent::RenameResume {
            name: "Platform roles".into(),
        })
        .unwrap();
    assert_eq!(session.outline().resume_name, "Platform roles");
    session.undo().unwrap();
    assert_eq!(session.outline().resume_name, before);
}

#[test]
fn the_outline_lists_sections_with_counts_hidden_marks_and_version_scores() {
    let env = env();
    let mut session = env.open_sample();
    let outline = session.outline();
    assert_eq!(outline.contacts.count, 5);
    assert!(!outline.contacts.hidden);
    let rows: Vec<_> = outline
        .sections
        .iter()
        .map(|r| (r.label.as_str(), r.kind, r.count, r.hidden))
        .collect();
    assert_eq!(
        rows,
        [
            ("Summary", SectionKind::Summary, None, false),
            ("Experience", SectionKind::Experience, Some(3), false),
            ("Skills", SectionKind::Skills, Some(16), false),
            ("Education", SectionKind::Education, Some(1), false),
            ("Languages", SectionKind::Languages, Some(3), false),
            ("Projects", SectionKind::Projects, Some(1), true),
        ]
    );
    let versions: Vec<_> = outline
        .versions
        .iter()
        .map(|v| (v.name.as_str(), v.open))
        .collect();
    assert_eq!(
        versions,
        [
            ("Senior", true),
            ("Platform \u{b7} Stripe", false),
            ("Startup", false)
        ]
    );
    assert!(
        outline
            .versions
            .iter()
            .all(|v| v.score > 0 && v.score <= 100)
    );
}

#[test]
fn the_outline_lists_the_entries_of_a_section_with_the_hidden_ones_marked_and_counted() {
    let env = env();
    let mut session = env.open_sample();
    let experience = section_id(session.resume(), SectionKind::Experience);
    session
        .apply(Intent::Insert {
            content: NewContent::Entry {
                section: experience.clone(),
            },
            index: None,
        })
        .unwrap();
    let outline = session.outline();
    let row = outline
        .sections
        .iter()
        .find(|row| row.id == experience)
        .unwrap();
    let entries: Vec<_> = row
        .entries
        .iter()
        .map(|e| (e.label.as_str(), e.untitled, e.hidden))
        .collect();
    assert_eq!(
        entries,
        [
            ("Senior Data Engineer", false, false),
            ("Data Engineer", false, false),
            ("Junior Data Analyst", false, true),
            ("Role", true, false),
        ]
    );
    assert_eq!(row.hidden_entries(), 1);
    let skills = outline
        .sections
        .iter()
        .find(|row| row.kind == SectionKind::Skills)
        .unwrap();
    assert!(
        skills.entries.is_empty(),
        "only sections of entries list them"
    );
}

#[test]
fn the_outline_is_cached_per_revision_and_scores_follow_the_edits() {
    let env = env();
    let mut session = env.open_sample();
    session.outline();
    let first = session.compute_counts();
    session.outline();
    assert_eq!(session.compute_counts(), first);
    let senior = session.outline().versions[0].score;
    // Removing the name is an error: the score of the open version drops.
    session
        .apply(Intent::SetText {
            field: FieldRef::new(rg_model::NodeId::header(), FieldKind::Name),
            value: "".into(),
            target: TextTarget::Shared,
        })
        .unwrap();
    let outline = session.outline();
    assert!(outline.versions[0].score < senior);
    assert!(
        outline.versions.iter().all(|v| v.score < 60),
        "the name is shared by every version"
    );
    assert!(session.compute_counts().layouts > first.layouts);
}

#[test]
fn outline_rows_are_titled_in_the_open_language_with_a_fallback_to_the_main_one() {
    let env = env();
    let mut session = env.open_sample();
    session.select_language(&lang("de")).unwrap();
    let labels: Vec<_> = session
        .outline()
        .sections
        .into_iter()
        .map(|r| r.label)
        .collect();
    assert_eq!(
        labels,
        [
            "Profil",
            "Berufserfahrung",
            "Skills",
            "Ausbildung",
            "Sprachen",
            "Projekte"
        ]
    );
}

#[test]
fn a_section_without_a_title_is_called_by_the_name_of_its_kind() {
    let env = env();
    let mut session = env.open_sample();
    session
        .apply(Intent::Insert {
            content: NewContent::Section {
                kind: SectionKind::Certifications,
                with_blank: true,
            },
            index: None,
        })
        .unwrap();
    let row = session.outline().sections.pop().unwrap();
    assert_eq!(row.label, "Certifications");
    assert_eq!(row.count, Some(1), "a new section holds one empty entry");
    assert!(!row.hidden, "new content is visible in the open version");
}

#[test]
fn whats_included_counts_shown_of_total_and_marks_hidden_nodes() {
    let env = env();
    let session = env.open_sample();
    let tree = session.included_tree();
    assert_eq!(tree.version_name, "Senior");
    // 6 sections, 5 entries, 7 bullets and 3 skill groups; Senior hides the Brightpath entry
    // and its bullet and the Projects section with its entry and bullet.
    assert_eq!((tree.shown, tree.total), (16, 21));
    let experience = &tree.sections[1];
    assert_eq!(experience.label, "Experience");
    let entries: Vec<_> = experience
        .children
        .iter()
        .map(|e| (e.label.as_str(), e.ticked, e.shown))
        .collect();
    assert_eq!(
        entries,
        [
            ("Northwind Logistics", true, true),
            ("Clinic Labs", true, true),
            ("Brightpath", false, false)
        ]
    );
    assert!(
        experience.children[0]
            .children
            .iter()
            .all(|b| b.kind == NodeKind::Bullet)
    );
    let projects = &tree.sections[5];
    assert!(!projects.ticked);
    assert!(
        projects.children.iter().all(|e| e.ticked && !e.shown),
        "hidden with the section"
    );
    assert_eq!(tree.sections[2].children.len(), 3, "skill groups");
}

#[test]
fn whats_included_follows_ticks() {
    let env = env();
    let mut session = env.open_sample();
    let projects = section_id(session.resume(), SectionKind::Projects);
    session
        .apply(Intent::SetIncluded {
            node: projects,
            included: true,
        })
        .unwrap();
    assert_eq!(session.included_tree().shown, 21 - 2);
}

#[test]
fn the_banner_lists_the_texts_the_open_language_lacks() {
    let env = env();
    let mut session = env.open_sample();
    assert_eq!(
        session.untranslated(),
        None,
        "the main language is complete by definition"
    );
    session.select_language(&lang("de")).unwrap();
    let banner = session.untranslated().unwrap();
    assert_eq!(banner.language, lang("de"));
    assert_eq!(
        banner.fields.len(),
        2,
        "the summary and the skills title; the organization is a name"
    );
    let summary = common::section_id(session.resume(), SectionKind::Summary);
    session
        .apply(Intent::SetText {
            field: FieldRef::new(summary, FieldKind::Prose),
            value: "Dateningenieur".into(),
            target: TextTarget::Shared,
        })
        .unwrap();
    assert_eq!(session.untranslated().unwrap().fields.len(), 1);
}

#[test]
fn the_banner_says_how_many_texts_are_not_translated_and_quotes_the_first_ones() {
    let env = env();
    let mut session = env.open_sample();
    assert_eq!(session.untranslated_message(), None);
    session.select_language(&lang("de")).unwrap();
    let message = session.untranslated_message().unwrap();
    let texts = session.untranslated_texts();
    assert!(
        message.starts_with(&format!("{} texts are not translated to ", texts.len())),
        "{message}"
    );
    assert!(message.contains(": \""), "{message}");
    assert!(
        message
            .split('"')
            .skip(1)
            .step_by(2)
            .all(|quoted| quoted.chars().count() <= 28),
        "{message}"
    );
}

#[test]
fn the_status_bar_has_save_status_pages_words_and_score() {
    let env = env();
    let mut session = env.open_sample();
    let bar = session.status_bar();
    assert_eq!(bar.save, SaveStatus::Saved);
    assert_eq!(bar.pages, 1);
    assert!(bar.words > 100, "{}", bar.words);
    assert_eq!(bar.screening_score, session.check().score);
    let before = bar.words;
    edit_bullet(
        &mut session,
        "Built a streaming ingest with Kafka and Flink for all clinic events across every region we serve",
    );
    assert_ne!(session.status_bar().words, before);
}

#[test]
fn a_new_blank_version_changes_the_outline_rows() {
    let env = env();
    let mut session = env.open_sample();
    session
        .apply(Intent::CreateVersion {
            name: "Blank".into(),
            start: VersionStart::Blank,
            job_text: None,
        })
        .unwrap();
    let outline = session.outline();
    assert_eq!(outline.versions.len(), 4);
    assert!(outline.versions[3].open);
    assert!(outline.sections.iter().all(|s| s.hidden));
    assert!(outline.contacts.hidden);
    assert!(
        outline.versions[3].score < 60,
        "a version without sections cannot be exported"
    );
}

#[test]
fn the_job_post_of_the_open_version_is_read_back() {
    let env = env();
    let mut session = env.open_sample();
    assert_eq!(session.job_text(), "");
    session
        .apply(Intent::SetJobText {
            text: "Rust and Terraform".into(),
        })
        .unwrap();
    assert_eq!(session.job_text(), "Rust and Terraform");
}

/// A finding of `rule` that points at `targets`.
fn finding(rule: Rule, targets: Vec<rg_session::Target>) -> rg_session::Finding {
    rg_session::Finding {
        rule,
        title: String::new(),
        detail: String::new(),
        targets,
    }
}

#[test]
fn a_finding_about_something_missing_adds_it_and_one_about_something_there_opens_it() {
    use rg_session::{ContactInput, ContactKind, FindingStep, MissingContact, Target};
    let env = env();
    let session = env.open_sample();
    let step = |rule, target| session.finding_step(&finding(rule, vec![target]));

    assert_eq!(
        step(
            Rule::NoProfileLink,
            Target::NewContact(MissingContact::ProfileLink)
        ),
        Some(FindingStep::AddContact(ContactInput {
            kind: ContactKind::Link,
            value: String::new(),
            region: None,
        }))
    );
    assert!(matches!(
        step(Rule::NoEmail, Target::NewContact(MissingContact::Email)),
        Some(FindingStep::AddContact(ContactInput { kind: ContactKind::Email, value, .. }))
            if value.is_empty()
    ));
    let contact = session.resume().contacts[0].id().clone();
    assert_eq!(
        step(Rule::InvalidEmail, Target::Node(contact.clone())),
        Some(FindingStep::EditContact(contact))
    );
    let entry = job(session.resume(), "Clinic Labs").id.clone();
    assert_eq!(
        step(Rule::MissingDates, Target::Node(entry.clone())),
        Some(FindingStep::EditDates(entry.clone()))
    );
    assert_eq!(
        step(Rule::InvalidLink, Target::Node(entry.clone())),
        Some(FindingStep::EditEntryLink(entry.clone()))
    );
    assert!(
        matches!(step(Rule::NotNewestFirst, Target::Node(entry.clone())), Some(FindingStep::Edit(field)) if field.node == entry),
        "the order is fixed by moving the entry, which opens"
    );
    let experience = section_id(session.resume(), SectionKind::Experience);
    assert_eq!(
        step(Rule::EmptySection, Target::Node(experience.clone())),
        Some(FindingStep::AddTo(experience))
    );
    let summary = section_id(session.resume(), SectionKind::Summary);
    assert!(
        matches!(step(Rule::EmptySection, Target::Node(summary.clone())), Some(FindingStep::Edit(field)) if field.node == summary),
        "an empty text is filled in where it is"
    );
    let version = session.version().clone();
    assert_eq!(
        step(Rule::NoSections, Target::Node(version)),
        Some(FindingStep::ShowIncluded)
    );
    assert_eq!(
        session.finding_step(&finding(Rule::TooManyPages, Vec::new())),
        None
    );
    assert!(Rule::NoProfileLink.adds_missing() && Rule::EmptySection.adds_missing());
    assert!(!Rule::InvalidEmail.adds_missing() && !Rule::NotNewestFirst.adds_missing());
}

#[test]
fn open_on_a_finding_goes_to_its_field_or_the_first_field_of_its_node() {
    let env = env();
    let mut session = env.open_sample();
    let entry = job(session.resume(), "Clinic Labs");
    let bullet = FieldRef::new(entry.bullets[1].id.clone(), FieldKind::Bullet);
    let entry_id = entry.id.clone();
    assert_eq!(
        session.field_to_open(&rg_session::Target::Field(bullet.clone())),
        Some(bullet)
    );
    let first = session
        .field_to_open(&rg_session::Target::Node(entry_id.clone()))
        .expect("the entry shows a field");
    assert_eq!(first.node, entry_id, "the entry's own title comes first");
    let experience = section_id(session.resume(), SectionKind::Experience);
    let first_entry = match &session
        .resume()
        .sections
        .iter()
        .find(|section| section.id == experience)
        .unwrap()
        .body
    {
        rg_model::SectionBody::Entries(entries) => entries[0].id.clone(),
        _ => unreachable!("experience holds entries"),
    };
    let in_section = session
        .field_to_open(&rg_session::Target::Node(experience))
        .expect("the section shows fields");
    assert_eq!(in_section.node, first_entry, "its first entry comes first");
    assert!(session.place_on_page(&entry_id).is_some());
    assert!(
        session.place_on_page(&NodeId::header()).is_some(),
        "the name has lines, no block"
    );
}
