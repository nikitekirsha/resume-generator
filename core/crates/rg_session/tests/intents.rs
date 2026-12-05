//! Every intent applies, is one undo group with the right label, and undo restores.

mod common;

use common::{content, env, job, lang, section_id, version_id};
use pretty_assertions::assert_eq;
use rg_model::{
    Accent, AccentName, Contact, DateEnd, FieldKind, FieldRef, ItemsDisplay, LinkKind, NodeId,
    PageSize, PartialDate, SectionBody, SectionKind, ThemeRef, resolve,
};
use rg_session::{
    ContactValue, DateField, DesignPatch, Intent, NewContact, NewContent, Session, SessionError,
    TextTarget, VersionStart,
};

fn bullet_field(session: &Session, organization: &str, index: usize) -> FieldRef {
    FieldRef::new(
        job(session.resume(), organization).bullets[index]
            .id
            .clone(),
        FieldKind::Bullet,
    )
}

fn set_text(session: &mut Session, field: &FieldRef, value: &str) -> rg_session::Change {
    session
        .apply(Intent::SetText {
            field: field.clone(),
            value: value.to_owned(),
            target: TextTarget::Shared,
        })
        .unwrap()
}

fn en_text(session: &Session, field: &FieldRef) -> Option<String> {
    session
        .resume()
        .texts()
        .into_iter()
        .find(|(f, _)| f == field)
        .and_then(|(_, t)| t.get(&lang("en")).map(str::to_owned))
}

/// Applies an intent, checks that it is one undo step named `label`, and that undo restores the
/// document exactly and redo applies it again.
fn applies_as_one_step(session: &mut Session, intent: Intent, label: &str) -> rg_session::Change {
    let before = content(session.resume());
    let change = session.apply(intent).unwrap();
    assert!(change.document_changed, "{label}");
    assert_eq!(change.label.as_deref(), Some(label));
    assert_eq!(session.undo_label(), Some(label));
    let after = content(session.resume());
    assert_ne!(after, before, "{label}");
    let undone = session.undo().unwrap();
    assert_eq!(undone.label.as_deref(), Some(label));
    assert_eq!(content(session.resume()), before, "undo of {label}");
    assert_eq!(session.redo_label(), Some(label));
    session.redo().unwrap();
    assert_eq!(content(session.resume()), after, "redo of {label}");
    change
}

#[test]
fn typing_in_one_field_is_one_undo_step_labelled_typing() {
    let env = env();
    let mut session = env.open_sample();
    let original = content(session.resume());
    let field = bullet_field(&session, "Clinic Labs", 0);
    for text in ["H", "Ha", "Hal", "Hall", "Hallo"] {
        let change = set_text(&mut session, &field, text);
        assert_eq!(change.label.as_deref(), Some("Typing"));
    }
    assert_eq!(en_text(&session, &field).as_deref(), Some("Hallo"));
    let change = session.undo().unwrap();
    assert_eq!(change.undo_label, None, "one step held all five edits");
    assert_eq!(content(session.resume()), original);
}

#[test]
fn typing_in_two_fields_makes_two_steps_and_undo_names_the_last() {
    let env = env();
    let mut session = env.open_sample();
    let first = bullet_field(&session, "Clinic Labs", 0);
    let second = bullet_field(&session, "Clinic Labs", 1);
    set_text(&mut session, &first, "A");
    let change = set_text(&mut session, &second, "B");
    assert_eq!(change.undo_label.as_deref(), Some("Typing"));
    assert_eq!(change.undo_tooltip().as_deref(), Some("Undo typing"));
    session.undo().unwrap();
    assert_eq!(en_text(&session, &first).as_deref(), Some("A"));
    assert!(session.can_undo());
}

#[test]
fn an_edit_between_two_bursts_in_one_field_splits_them() {
    let env = env();
    let mut session = env.open_sample();
    let field = bullet_field(&session, "Clinic Labs", 0);
    let other = bullet_field(&session, "Clinic Labs", 1);
    set_text(&mut session, &field, "A");
    set_text(&mut session, &other, "B");
    set_text(&mut session, &field, "AB");
    session.undo().unwrap();
    assert_eq!(en_text(&session, &field).as_deref(), Some("A"));
}

#[test]
fn setting_the_text_a_field_already_has_changes_nothing_and_adds_no_step() {
    let env = env();
    let mut session = env.open_sample();
    let field = bullet_field(&session, "Clinic Labs", 0);
    let current = en_text(&session, &field).unwrap();
    let change = set_text(&mut session, &field, &current);
    assert!(!change.document_changed);
    assert!(!session.can_undo());
    assert_eq!(session.document_revision(), 0);
}

#[test]
fn an_own_text_applies_to_the_open_version_only_and_empty_returns_to_the_shared_text() {
    let env = env();
    let mut session = env.open_sample();
    let senior = session.version().clone();
    let startup = version_id(session.resume(), "Startup");
    let field = bullet_field(&session, "Clinic Labs", 0);
    let shared = en_text(&session, &field).unwrap();
    let own = |session: &mut Session, value: &str| {
        session
            .apply(Intent::SetText {
                field: field.clone(),
                value: value.to_owned(),
                target: TextTarget::OwnToVersion,
            })
            .unwrap()
    };
    own(&mut session, "Own words");
    let text_in = |session: &Session, version: &NodeId| {
        let resolved = resolve(session.resume(), version, &lang("en"));
        let entry_texts: Vec<_> = resolved
            .texts()
            .into_iter()
            .map(|t| t.text.clone())
            .collect();
        entry_texts.contains(&"Own words".to_owned())
    };
    assert!(text_in(&session, &senior));
    assert!(!text_in(&session, &startup));
    assert_eq!(
        en_text(&session, &field),
        Some(shared.clone()),
        "shared text kept"
    );
    own(&mut session, "");
    assert_eq!(
        session.resume().versions[0].overrides,
        std::collections::BTreeMap::new()
    );
    assert!(!text_in(&session, &senior));
}

#[test]
fn a_typed_date_sets_the_start_of_an_entry() {
    let env = env();
    let mut session = env.open_sample();
    let entry = job(session.resume(), "Clinic Labs").id.clone();
    let change = applies_as_one_step(
        &mut session,
        Intent::SetDate {
            entry: entry.clone(),
            field: DateField::Start,
            text: "mar 2019".into(),
        },
        "Change dates",
    );
    assert!(change.layout_invalidated && change.check_invalidated);
    let dates = job(session.resume(), "Clinic Labs").dates;
    assert_eq!(
        dates.start,
        Some(PartialDate {
            year: 2019,
            month: Some(3)
        })
    );
    assert_eq!(session.drafts(), []);
}

#[test]
fn now_ends_a_range_as_present_and_empty_clears_it() {
    let env = env();
    let mut session = env.open_sample();
    let entry = job(session.resume(), "Clinic Labs").id.clone();
    let end = |session: &mut Session, text: &str| {
        session
            .apply(Intent::SetDate {
                entry: entry.clone(),
                field: DateField::End,
                text: text.to_owned(),
            })
            .unwrap()
    };
    end(&mut session, "now");
    assert_eq!(
        job(session.resume(), "Clinic Labs").dates.end,
        DateEnd::Present
    );
    end(&mut session, "");
    assert_eq!(
        job(session.resume(), "Clinic Labs").dates.end,
        DateEnd::None
    );
}

#[test]
fn a_value_that_is_not_a_date_stays_a_draft_and_the_document_is_untouched() {
    let env = env();
    let mut session = env.open_sample();
    let entry = job(session.resume(), "Clinic Labs").id.clone();
    let before = content(session.resume());
    let change = session
        .apply(Intent::SetDate {
            entry: entry.clone(),
            field: DateField::Start,
            text: "mar 2x".into(),
        })
        .unwrap();
    assert!(!change.document_changed);
    assert_eq!(content(session.resume()), before);
    assert!(!session.can_undo());
    let [draft] = session.drafts() else {
        panic!("{:?}", session.drafts());
    };
    assert_eq!(draft.text, "mar 2x");
    assert_eq!(draft.node, entry);
    assert_ne!(draft.reason, "");
}

#[test]
fn an_end_before_the_start_and_a_start_of_now_are_drafts_too() {
    let env = env();
    let mut session = env.open_sample();
    let entry = job(session.resume(), "Clinic Labs").id.clone();
    let mut set = |field, text: &str| {
        session
            .apply(Intent::SetDate {
                entry: entry.clone(),
                field,
                text: text.to_owned(),
            })
            .unwrap()
    };
    assert!(!set(DateField::End, "jan 2010").document_changed);
    assert!(!set(DateField::Start, "now").document_changed);
    assert_eq!(session.drafts().len(), 2);
}

#[test]
fn fixing_a_draft_applies_the_date_and_clears_the_draft() {
    let env = env();
    let mut session = env.open_sample();
    let entry = job(session.resume(), "Clinic Labs").id.clone();
    for (text, changed) in [("mar 2x", false), ("mar 2020", true)] {
        let change = session
            .apply(Intent::SetDate {
                entry: entry.clone(),
                field: DateField::Start,
                text: text.to_owned(),
            })
            .unwrap();
        assert_eq!(change.document_changed, changed, "{text}");
    }
    assert_eq!(session.drafts(), []);
}

#[test]
fn typing_an_email_is_one_step_and_a_value_of_the_wrong_kind_is_refused() {
    let env = env();
    let mut session = env.open_sample();
    let email = session
        .resume()
        .contacts
        .iter()
        .find(|c| matches!(c, Contact::Email { .. }))
        .unwrap()
        .id()
        .clone();
    let original = content(session.resume());
    for address in ["a@", "a@x", "a@x.io"] {
        let change = session
            .apply(Intent::SetContact {
                contact: email.clone(),
                value: ContactValue::Email(address.into()),
            })
            .unwrap();
        assert_eq!(change.label.as_deref(), Some("Edit contact"));
    }
    session.undo().unwrap();
    assert_eq!(content(session.resume()), original);
    let wrong = session.apply(Intent::SetContact {
        contact: email,
        value: ContactValue::Link {
            kind: LinkKind::Website,
            url: "x.io".into(),
        },
    });
    assert!(matches!(wrong, Err(SessionError::NotApplicable(_))));
}

#[test]
fn an_entry_link_and_the_items_display_are_one_step_each() {
    let env = env();
    let mut session = env.open_sample();
    let entry = job(session.resume(), "Clinic Labs").id.clone();
    applies_as_one_step(
        &mut session,
        Intent::SetEntryLink {
            entry,
            link: Some("example.com/clinic".into()),
        },
        "Change link",
    );
    let section = section_id(session.resume(), SectionKind::Languages);
    applies_as_one_step(
        &mut session,
        Intent::SetItemsDisplay {
            section,
            display: ItemsDisplay::AsBullets,
        },
        "Change item display",
    );
}

#[test]
fn renaming_the_resume_is_one_step_and_an_empty_name_is_refused() {
    let env = env();
    let mut session = env.open_sample();
    let change = applies_as_one_step(
        &mut session,
        Intent::RenameResume {
            name: "Staff engineer".into(),
        },
        "Rename resume",
    );
    assert!(!change.layout_invalidated && !change.check_invalidated);
    assert!(matches!(
        session.apply(Intent::RenameResume { name: " ".into() }),
        Err(SessionError::NotApplicable(_))
    ));
}

#[test]
fn a_new_bullet_is_visible_in_the_open_version_only() {
    let env = env();
    let mut session = env.open_sample();
    let open = session.version().clone();
    let entry = job(session.resume(), "Clinic Labs").id.clone();
    let change = applies_as_one_step(
        &mut session,
        Intent::Insert {
            content: NewContent::Bullets {
                entry,
                texts: vec!["Added while Senior was open".into()],
            },
            index: Some(0),
        },
        "Add bullet",
    );
    let [id] = change.created.as_slice() else {
        panic!("{:?}", change.created);
    };
    for version in &session.resume().versions {
        assert_eq!(
            version.excluded.contains(id),
            version.id != open,
            "{}",
            version.name
        );
    }
    let field = FieldRef::new(id.clone(), FieldKind::Bullet);
    assert_eq!(
        en_text(&session, &field).as_deref(),
        Some("Added while Senior was open")
    );
}

#[test]
fn content_added_in_another_version_is_hidden_from_the_first() {
    let env = env();
    let mut session = env.open_sample();
    let stripe = version_id(session.resume(), "Platform \u{b7} Stripe");
    session.select_version(&stripe).unwrap();
    let section = section_id(session.resume(), SectionKind::Experience);
    let change = session
        .apply(Intent::Insert {
            content: NewContent::Entry { section },
            index: None,
        })
        .unwrap();
    let id = &change.created[0];
    let shown: Vec<_> = session
        .resume()
        .versions
        .iter()
        .filter(|v| !v.excluded.contains(id))
        .map(|v| v.name.as_str())
        .collect();
    assert_eq!(shown, ["Platform \u{b7} Stripe"]);
}

#[test]
fn pasting_several_lines_adds_one_bullet_each_in_one_undo_step() {
    let env = env();
    let mut session = env.open_sample();
    let entry = job(session.resume(), "Brightpath").id.clone();
    let change = applies_as_one_step(
        &mut session,
        Intent::Insert {
            content: NewContent::Bullets {
                entry,
                texts: vec!["One".into(), "Two".into(), "Three".into()],
            },
            index: None,
        },
        "Add bullets",
    );
    assert_eq!(change.created.len(), 3);
    let texts: Vec<_> = job(session.resume(), "Brightpath")
        .bullets
        .iter()
        .map(|b| b.text.get(&lang("en")).unwrap().to_owned())
        .collect();
    assert_eq!(&texts[1..], ["One", "Two", "Three"]);
}

#[test]
fn every_kind_of_content_can_be_added_as_one_step_and_is_undone_by_one_undo() {
    let env = env();
    let mut session = env.open_sample();
    let experience = section_id(session.resume(), SectionKind::Experience);
    let skills = section_id(session.resume(), SectionKind::Skills);
    let languages = section_id(session.resume(), SectionKind::Languages);
    let clinic = job(session.resume(), "Clinic Labs").id.clone();
    let group = match &session
        .resume()
        .sections
        .iter()
        .find(|s| s.id == skills)
        .unwrap()
        .body
    {
        SectionBody::SkillGroups(groups) => groups[0].id.clone(),
        _ => unreachable!(),
    };
    session
        .apply(Intent::Insert {
            content: NewContent::Section {
                kind: SectionKind::ItemList,
            },
            index: None,
        })
        .unwrap();
    let list = session.resume().sections.last().unwrap().id.clone();
    let cases = [
        (
            NewContent::Section {
                kind: SectionKind::Awards,
            },
            "Add section",
        ),
        (
            NewContent::Entry {
                section: experience,
            },
            "Add entry",
        ),
        (
            NewContent::Keyword {
                entry: clinic,
                text: "kafka".into(),
            },
            "Add keyword",
        ),
        (
            NewContent::SkillGroup {
                section: skills,
                label: "Tools".into(),
            },
            "Add skill group",
        ),
        (
            NewContent::Skill {
                group,
                name: "Rust".into(),
            },
            "Add skill",
        ),
        (
            NewContent::LanguageItem {
                section: languages,
                language: "French".into(),
                level: "basic".into(),
            },
            "Add language",
        ),
        (
            NewContent::Item {
                section: list,
                text: "Chess".into(),
            },
            "Add item",
        ),
        (
            NewContent::Contact(NewContact::Email("b@example.com".into())),
            "Add contact",
        ),
        (
            NewContent::Contact(NewContact::Location("Hamburg".into())),
            "Add contact",
        ),
    ];
    for (content, label) in cases {
        let change = applies_as_one_step(
            &mut session,
            Intent::Insert {
                content: content.clone(),
                index: None,
            },
            label,
        );
        assert_eq!(change.created.len(), 1, "{content:?}");
        assert_eq!(rg_model::validate(session.resume()), vec![], "{content:?}");
    }
}

#[test]
fn content_that_does_not_fit_the_place_is_refused_and_leaves_no_step() {
    let env = env();
    let mut session = env.open_sample();
    let skills = section_id(session.resume(), SectionKind::Skills);
    let summary = section_id(session.resume(), SectionKind::Summary);
    for content in [
        NewContent::Entry { section: skills },
        NewContent::Item {
            section: summary,
            text: String::new(),
        },
    ] {
        assert!(
            session
                .apply(Intent::Insert {
                    content,
                    index: None
                })
                .is_err()
        );
    }
    assert!(!session.can_undo());
}

#[test]
fn removing_a_node_deletes_it_from_every_version_and_undo_brings_it_back() {
    let env = env();
    let mut session = env.open_sample();
    let entry = job(session.resume(), "Brightpath").id.clone();
    applies_as_one_step(
        &mut session,
        Intent::Remove {
            node: entry.clone(),
        },
        "Delete entry",
    );
    assert!(
        session
            .resume()
            .versions
            .iter()
            .all(|v| !v.excluded.contains(&entry))
    );
    assert!(matches!(
        session.apply(Intent::Remove {
            node: NodeId::parse("aaaaaaaaaa").unwrap()
        }),
        Err(SessionError::UnknownNode(_))
    ));
}

#[test]
fn moving_up_down_and_to_an_index_reorders_with_a_label_per_kind() {
    let env = env();
    let mut session = env.open_sample();
    let education = section_id(session.resume(), SectionKind::Education);
    let order = |session: &Session| -> Vec<SectionKind> {
        session.resume().sections.iter().map(|s| s.kind).collect()
    };
    let first = order(&session);
    applies_as_one_step(
        &mut session,
        Intent::MoveUp {
            node: education.clone(),
        },
        "Move section",
    );
    assert_eq!(
        order(&session)
            .iter()
            .position(|k| *k == SectionKind::Education),
        Some(2)
    );
    applies_as_one_step(
        &mut session,
        Intent::MoveDown {
            node: education.clone(),
        },
        "Move section",
    );
    applies_as_one_step(
        &mut session,
        Intent::MoveTo {
            node: education,
            parent: None,
            index: 0,
        },
        "Move section",
    );
    assert_eq!(order(&session)[0], SectionKind::Education);
    assert_ne!(order(&session), first);
}

#[test]
fn moving_past_either_end_changes_nothing() {
    let env = env();
    let mut session = env.open_sample();
    let first = session.resume().sections[0].id.clone();
    let last = session.resume().sections.last().unwrap().id.clone();
    for intent in [
        Intent::MoveUp { node: first },
        Intent::MoveDown { node: last },
    ] {
        assert!(!session.apply(intent).unwrap().document_changed);
    }
    assert!(!session.can_undo());
}

#[test]
fn a_bullet_moves_to_another_entry_of_the_same_kind_of_list() {
    let env = env();
    let mut session = env.open_sample();
    let bullet = job(session.resume(), "Northwind Logistics").bullets[0]
        .id
        .clone();
    let target = job(session.resume(), "Clinic Labs").id.clone();
    applies_as_one_step(
        &mut session,
        Intent::MoveTo {
            node: bullet.clone(),
            parent: Some(rg_model::ParentRef::EntryBullets { entry: target }),
            index: 0,
        },
        "Move bullet",
    );
    assert_eq!(job(session.resume(), "Clinic Labs").bullets[0].id, bullet);
}

#[test]
fn hiding_and_showing_work_on_the_open_version_and_showing_reveals_what_holds_the_node() {
    let env = env();
    let mut session = env.open_sample();
    let open = session.version().clone();
    let projects = section_id(session.resume(), SectionKind::Projects);
    let entry = job(session.resume(), "Clinic Labs").id.clone();
    applies_as_one_step(
        &mut session,
        Intent::SetIncluded {
            node: entry.clone(),
            included: false,
        },
        "Hide entry",
    );
    // The Projects section is hidden in Senior; showing an entry inside it shows the section too.
    let project_entry = match &session
        .resume()
        .sections
        .iter()
        .find(|s| s.id == projects)
        .unwrap()
        .body
    {
        SectionBody::Entries(entries) => entries[0].id.clone(),
        _ => unreachable!(),
    };
    session
        .apply(Intent::SetIncluded {
            node: project_entry.clone(),
            included: true,
        })
        .unwrap();
    let excluded = &session.resume().version(&open).unwrap().excluded;
    assert!(!excluded.contains(&projects));
    assert!(!excluded.contains(&project_entry));
    session.undo().unwrap();
    assert!(
        session
            .resume()
            .version(&open)
            .unwrap()
            .excluded
            .contains(&projects)
    );
    let other = version_id(session.resume(), "Startup");
    assert!(
        !session
            .resume()
            .version(&other)
            .unwrap()
            .excluded
            .contains(&entry),
        "other versions are untouched"
    );
}

#[test]
fn hiding_something_already_hidden_changes_nothing() {
    let env = env();
    let mut session = env.open_sample();
    let projects = section_id(session.resume(), SectionKind::Projects);
    let change = session
        .apply(Intent::SetIncluded {
            node: projects,
            included: false,
        })
        .unwrap();
    assert!(!change.document_changed);
    assert!(
        session
            .apply(Intent::SetIncluded {
                node: job(session.resume(), "Clinic Labs").bullets[0].id.clone(),
                included: false
            })
            .is_ok()
    );
    assert!(matches!(
        session.apply(Intent::SetIncluded {
            node: NodeId::header(),
            included: false
        }),
        Err(SessionError::NotApplicable(_))
    ));
}

#[test]
fn a_design_change_is_one_step_named_after_the_setting() {
    let env = env();
    let mut session = env.open_sample();
    let design = |patch: DesignPatch| Intent::SetDesign(patch);
    let change = applies_as_one_step(
        &mut session,
        design(DesignPatch {
            theme: Some(ThemeRef::Builtin("minimal".into())),
            ..DesignPatch::default()
        }),
        "Change theme",
    );
    assert!(change.layout_invalidated && change.check_invalidated);
    applies_as_one_step(
        &mut session,
        design(DesignPatch {
            page: Some(PageSize::UsLetter),
            ..DesignPatch::default()
        }),
        "Change page size",
    );
    applies_as_one_step(
        &mut session,
        design(DesignPatch {
            fit_to_one_page: Some(true),
            ..DesignPatch::default()
        }),
        "Fit to one page",
    );
    applies_as_one_step(
        &mut session,
        design(DesignPatch {
            density: Some(rg_model::Density::Compact),
            font: Some(rg_model::FontChoice::Family("PT Serif".into())),
            ..DesignPatch::default()
        }),
        "Change design",
    );
}

#[test]
fn dragging_through_accent_colors_is_one_step_and_an_unchanged_design_is_no_step() {
    let env = env();
    let mut session = env.open_sample();
    let original = content(session.resume());
    for accent in [AccentName::Blue, AccentName::Teal, AccentName::Orange] {
        session
            .apply(Intent::SetDesign(DesignPatch {
                accent: Some(Accent::Named(accent)),
                ..DesignPatch::default()
            }))
            .unwrap();
    }
    session.undo().unwrap();
    assert_eq!(content(session.resume()), original);
    let same = session
        .apply(Intent::SetDesign(DesignPatch {
            page: Some(PageSize::A4),
            ..DesignPatch::default()
        }))
        .unwrap();
    assert!(!same.document_changed);
    let bad = session.apply(Intent::SetDesign(DesignPatch {
        accent: Some(Accent::Custom("red".into())),
        ..DesignPatch::default()
    }));
    assert!(matches!(bad, Err(SessionError::Op(_))));
}

#[test]
fn a_new_version_from_everything_starts_with_every_node_shown_and_opens() {
    let env = env();
    let mut session = env.open_sample();
    let change = session
        .apply(Intent::CreateVersion {
            name: "Staff".into(),
            start: VersionStart::Everything,
            job_text: Some("  Staff Data Engineer. Rust and Kafka.  ".into()),
        })
        .unwrap();
    assert_eq!(change.label.as_deref(), Some("New version"));
    assert!(change.selection_changed);
    let new = session.resume().versions.last().unwrap();
    assert_eq!(session.version(), &new.id);
    assert_eq!(new.excluded, std::collections::BTreeSet::new());
    assert_eq!(
        new.job.as_ref().unwrap().text,
        "Staff Data Engineer. Rust and Kafka."
    );
    assert_eq!(change.created, vec![new.id.clone()]);
}

#[test]
fn a_new_version_like_another_copies_its_exclusions_texts_and_design_but_not_its_job() {
    let env = env();
    let mut session = env.open_sample();
    let stripe = version_id(session.resume(), "Platform \u{b7} Stripe");
    session
        .apply(Intent::CreateVersion {
            name: "Stripe 2".into(),
            start: VersionStart::Like(stripe.clone()),
            job_text: None,
        })
        .unwrap();
    let source = session.resume().version(&stripe).unwrap().clone();
    let copy = session.resume().versions.last().unwrap();
    assert_eq!(copy.excluded, source.excluded);
    assert_eq!(copy.overrides, source.overrides);
    assert_eq!(copy.design, source.design);
    assert!(copy.job.is_none());
}

#[test]
fn a_blank_version_shows_nothing_until_nodes_are_ticked() {
    let env = env();
    let mut session = env.open_sample();
    session
        .apply(Intent::CreateVersion {
            name: "Blank".into(),
            start: VersionStart::Blank,
            job_text: None,
        })
        .unwrap();
    let resolved = resolve(session.resume(), session.version(), &lang("en"));
    assert_eq!(resolved.sections, vec![]);
    assert_eq!(resolved.contacts, vec![]);
    let tree = session.included_tree();
    assert_eq!(tree.shown, 0);
    assert!(tree.total > 0);
    let clinic = job(session.resume(), "Clinic Labs").bullets[0].id.clone();
    session
        .apply(Intent::SetIncluded {
            node: clinic,
            included: true,
        })
        .unwrap();
    let tree = session.included_tree();
    assert_eq!(tree.shown, 3, "the section, the entry and the bullet");
}

#[test]
fn undoing_the_creation_of_the_open_version_opens_another_one() {
    let env = env();
    let mut session = env.open_sample();
    let first = session.version().clone();
    session
        .apply(Intent::CreateVersion {
            name: "Temp".into(),
            start: VersionStart::Everything,
            job_text: None,
        })
        .unwrap();
    assert_ne!(session.version(), &first);
    let change = session.undo().unwrap();
    assert!(change.selection_changed);
    assert_eq!(session.version(), &first);
}

#[test]
fn a_version_can_be_duplicated_renamed_and_deleted_but_not_the_last_one() {
    let env = env();
    let mut session = env.open_sample();
    let senior = session.version().clone();
    let change = session
        .apply(Intent::DuplicateVersion {
            version: senior.clone(),
        })
        .unwrap();
    assert_eq!(change.label.as_deref(), Some("Duplicate version"));
    let copy = session.resume().versions.last().unwrap().clone();
    assert_eq!(copy.name, "Senior copy");
    assert_eq!(session.version(), &copy.id);
    applies_as_one_step(
        &mut session,
        Intent::RenameVersion {
            version: copy.id.clone(),
            name: "Lead".into(),
        },
        "Rename version",
    );
    session
        .apply(Intent::RemoveVersion {
            version: copy.id.clone(),
        })
        .unwrap();
    assert!(session.resume().version(&copy.id).is_none());
    assert_ne!(session.version(), &copy.id, "a neighbour opens");
    let ids: Vec<_> = session
        .resume()
        .versions
        .iter()
        .map(|v| v.id.clone())
        .collect();
    for id in &ids[1..] {
        session
            .apply(Intent::RemoveVersion {
                version: id.clone(),
            })
            .unwrap();
    }
    assert!(matches!(
        session.apply(Intent::RemoveVersion {
            version: ids[0].clone()
        }),
        Err(SessionError::LastVersion)
    ));
    assert!(matches!(
        session.apply(Intent::RenameVersion {
            version: ids[0].clone(),
            name: " ".into()
        }),
        Err(SessionError::NotApplicable(_))
    ));
}

#[test]
fn a_version_moves_in_front_of_another_or_to_the_end_as_one_undo_step() {
    let env = env();
    let mut session = env.open_sample();
    let order = |session: &Session| -> Vec<_> {
        session
            .resume()
            .versions
            .iter()
            .map(|v| v.id.clone())
            .collect()
    };
    let original = order(&session);
    assert!(original.len() >= 3);

    let change = session
        .apply(Intent::MoveVersion {
            version: original[2].clone(),
            before: Some(original[0].clone()),
        })
        .unwrap();
    assert_eq!(change.label.as_deref(), Some("Move version"));
    assert_eq!(order(&session)[0], original[2]);
    assert_eq!(session.undo_label(), Some("Move version"));
    session.undo().unwrap();
    assert_eq!(order(&session), original);

    session
        .apply(Intent::MoveVersion {
            version: original[0].clone(),
            before: None,
        })
        .unwrap();
    assert_eq!(order(&session).last(), Some(&original[0]));
    session.undo().unwrap();

    session
        .apply(Intent::MoveVersion {
            version: original[0].clone(),
            before: Some(original[1].clone()),
        })
        .unwrap();
    assert_eq!(
        order(&session),
        original,
        "dropping in place changes nothing"
    );
}

#[test]
fn languages_are_added_removed_and_the_open_one_falls_back_to_the_main_language() {
    let env = env();
    let mut session = env.open_sample();
    applies_as_one_step(
        &mut session,
        Intent::AddLanguage { lang: lang("fr") },
        "Add language",
    );
    session.select_language(&lang("fr")).unwrap();
    let change = session
        .apply(Intent::RemoveLanguage { lang: lang("fr") })
        .unwrap();
    assert_eq!(change.label.as_deref(), Some("Remove language"));
    assert!(change.selection_changed);
    assert_eq!(session.language(), &lang("en"));
    session.undo().unwrap();
    assert!(session.resume().languages.contains(&lang("fr")));
    assert!(matches!(
        session.select_language(&lang("es")),
        Err(SessionError::UnknownLanguage(_))
    ));
}

#[test]
fn the_main_language_and_the_exported_languages_can_be_changed() {
    let env = env();
    let mut session = env.open_sample();
    applies_as_one_step(
        &mut session,
        Intent::SetExportedLanguages {
            languages: [lang("en")].into(),
        },
        "Change exported languages",
    );
    applies_as_one_step(
        &mut session,
        Intent::SetPrimaryLanguage { lang: lang("de") },
        "Change main language",
    );
    assert!(
        !session
            .apply(Intent::SetPrimaryLanguage { lang: lang("de") })
            .unwrap()
            .document_changed
    );
}

#[test]
fn switching_version_or_language_changes_the_selection_but_not_the_document() {
    let env = env();
    let mut session = env.open_sample();
    let startup = version_id(session.resume(), "Startup");
    let change = session.select_version(&startup).unwrap();
    assert!(change.selection_changed && !change.document_changed);
    assert!(change.layout_invalidated);
    let again = session.select_version(&startup).unwrap();
    assert!(!again.selection_changed && !again.layout_invalidated);
    assert!(
        session
            .select_version(&NodeId::parse("aaaaaaaaaa").unwrap())
            .is_err()
    );
    assert_eq!(session.document_revision(), 0);
    assert!(!session.can_undo());
}

#[test]
fn a_job_post_is_set_typed_over_in_one_step_and_cleared_by_an_empty_text() {
    let env = env();
    let mut session = env.open_sample();
    let version = session.version().clone();
    let job_of = |session: &Session| session.resume().version(&version).unwrap().job.clone();
    for text in ["Kafka", "Kafka and Flink", "Kafka and Flink engineer"] {
        let change = session
            .apply(Intent::SetJobText { text: text.into() })
            .unwrap();
        assert!(
            !change.layout_invalidated,
            "a job post does not change the page"
        );
        assert!(change.check_invalidated);
    }
    assert_eq!(job_of(&session).unwrap().text, "Kafka and Flink engineer");
    session.undo().unwrap();
    assert!(job_of(&session).is_none(), "one step held the typing");
    session.redo().unwrap();
    session
        .apply(Intent::SetJobText { text: " ".into() })
        .unwrap();
    assert!(job_of(&session).is_none());
}

#[test]
fn ignoring_a_keyword_needs_a_job_post_and_is_undoable() {
    let env = env();
    let mut session = env.open_sample();
    let ignore = Intent::IgnoreKeyword {
        keyword: " Kafka ".into(),
        ignored: true,
    };
    assert!(matches!(
        session.apply(ignore.clone()),
        Err(SessionError::NoJobText)
    ));
    session
        .apply(Intent::SetJobText {
            text: "Kafka engineer".into(),
        })
        .unwrap();
    applies_as_one_step(&mut session, ignore, "Ignore keyword");
    let version = session.resume().version(session.version()).unwrap();
    assert!(
        version
            .job
            .as_ref()
            .unwrap()
            .ignored_keywords
            .contains("kafka")
    );
    assert!(
        session
            .keyword_match()
            .unwrap()
            .ignored
            .iter()
            .all(|k| k.keyword.to_lowercase() == "kafka")
    );
}

#[test]
fn fit_to_the_job_is_one_undo_group_named_after_it() {
    let env = env();
    let mut session = env.open_sample();
    assert!(matches!(
        session.apply(Intent::FitToJob),
        Err(SessionError::NoJobText)
    ));
    let stripe = version_id(session.resume(), "Platform \u{b7} Stripe");
    session.select_version(&stripe).unwrap();
    let before = content(session.resume());
    let change = session.apply(Intent::FitToJob).unwrap();
    assert!(
        change.document_changed,
        "the post has keywords some bullets lack"
    );
    assert_eq!(change.label.as_deref(), Some("Fit to the job"));
    assert!(change.affected > 0);
    let hidden = |s: &Session| s.resume().version(&stripe).unwrap().excluded.len();
    assert!(hidden(&session) >= change.affected);
    session.undo().unwrap();
    assert_eq!(content(session.resume()), before);
    assert_eq!(session.undo_label(), None);
    assert_eq!(session.redo_label(), Some("Fit to the job"));
    // Applied again, nothing is left to untick.
    session.redo().unwrap();
    assert!(!session.apply(Intent::FitToJob).unwrap().document_changed);
}

#[test]
fn an_agent_proposal_is_one_undo_group_and_one_agent_changes_snapshot() {
    let env = env();
    let mut session = env.open_sample();
    let before = content(session.resume());
    let bullet = bullet_field(&session, "Clinic Labs", 0);
    let ops = vec![
        rg_model::Op::SetText {
            field: bullet.clone(),
            lang: lang("en"),
            scope: rg_model::TextScope::Shared,
            value: Some("Rewritten by the agent".into()),
        },
        rg_model::Op::SetVersion {
            version: session.version().clone(),
            patch: rg_model::VersionPatch {
                name: Some("Senior (agent)".into()),
                ..rg_model::VersionPatch::default()
            },
        },
    ];
    let change = session
        .apply(Intent::ApplyProposal {
            ops,
            accepted: 5,
            proposed: 6,
            source: "Claude Code".into(),
        })
        .unwrap();
    assert_eq!(
        change.label.as_deref(),
        Some("5 of 6 changes from Claude Code")
    );
    assert_eq!(change.affected, 2);
    let states = session.history().unwrap();
    assert_eq!(states.len(), 1);
    assert_eq!(states[0].reason, rg_store::SnapshotReason::AgentChanges);
    assert_eq!(
        states[0].detail.as_deref(),
        Some("5 of 6 changes from Claude Code")
    );
    session.undo().unwrap();
    assert_eq!(content(session.resume()), before);
    assert_eq!(session.undo_label(), None, "a single undo step");
}

#[test]
fn a_proposal_that_does_not_apply_changes_nothing_and_writes_no_snapshot() {
    let env = env();
    let mut session = env.open_sample();
    let before = content(session.resume());
    let bad = rg_model::Op::Remove {
        node: NodeId::parse("aaaaaaaaaa").unwrap(),
    };
    let good = rg_model::Op::SetValue {
        node: session.resume().id.clone(),
        value: rg_model::NodeValue::ResumeName("X".into()),
    };
    let result = session.apply(Intent::ApplyProposal {
        ops: vec![good, bad],
        accepted: 2,
        proposed: 2,
        source: "Claude Code".into(),
    });
    assert!(matches!(result, Err(SessionError::Op(_))));
    assert_eq!(content(session.resume()), before);
    assert!(!session.can_undo());
    assert_eq!(session.history().unwrap(), vec![]);
}

#[test]
fn undo_and_redo_report_labels_and_tooltips() {
    let env = env();
    let mut session = env.open_sample();
    let entry = job(session.resume(), "Brightpath").id.clone();
    session.apply(Intent::Remove { node: entry }).unwrap();
    let undone = session.undo().unwrap();
    assert_eq!(undone.label.as_deref(), Some("Delete entry"));
    assert_eq!(undone.redo_tooltip().as_deref(), Some("Redo delete entry"));
    assert_eq!(undone.undo_tooltip(), None);
    let redone = session.redo().unwrap();
    assert_eq!(redone.undo_tooltip().as_deref(), Some("Undo delete entry"));
    let nothing = session.redo().unwrap();
    assert!(!nothing.document_changed);
    assert_eq!(nothing.label, None);
}

#[test]
fn the_kinds_the_editor_names_in_labels_are_spoken_as_words() {
    let env = env();
    let mut session = env.open_sample();
    let skill_group = match &session
        .resume()
        .sections
        .iter()
        .find(|s| s.kind == SectionKind::Skills)
        .unwrap()
        .body
    {
        SectionBody::SkillGroups(groups) => groups[0].id.clone(),
        _ => unreachable!(),
    };
    let change = session.apply(Intent::Remove { node: skill_group }).unwrap();
    assert_eq!(change.label.as_deref(), Some("Delete skill group"));
    let language = match &session
        .resume()
        .sections
        .iter()
        .find(|s| s.kind == SectionKind::Languages)
        .unwrap()
        .body
    {
        SectionBody::Languages(items) => items[0].id.clone(),
        _ => unreachable!(),
    };
    let change = session.apply(Intent::Remove { node: language }).unwrap();
    assert_eq!(change.label.as_deref(), Some("Delete language"));
}

#[test]
fn including_a_hidden_keyword_shows_what_carries_it_as_one_step() {
    let env = env();
    let mut session = env.open_sample();
    session
        .apply(Intent::CreateVersion {
            name: "Blank".into(),
            start: VersionStart::Blank,
            job_text: Some("Data engineer. You know Kafka, Airflow and Terraform.".into()),
        })
        .unwrap();
    let before = session.keyword_match().unwrap();
    assert_eq!(before.matched(), 0);
    let keyword = before.elsewhere[0].keyword.clone();
    let change = applies_as_one_step(
        &mut session,
        Intent::ShowKeyword {
            keyword: keyword.clone(),
        },
        "Include keyword",
    );
    assert!(change.check_invalidated);
    let after = session.keyword_match().unwrap();
    assert!(after.in_version.iter().any(|hit| hit.keyword == keyword));
    assert_eq!(after.matched(), 1);
    let missing = session.apply(Intent::ShowKeyword {
        keyword: "Unobtainium".into(),
    });
    assert!(matches!(missing, Err(SessionError::NotApplicable(_))));
}

#[test]
fn customizing_the_theme_stores_a_custom_theme_and_dragging_is_one_step() {
    use rg_theme::{HeadingChoice, HeadingStyle, ThemeCustomization};
    let env = env();
    let mut session = env.open_sample();
    let design = |s: &Session| s.resume().version(s.version()).unwrap().design.clone();
    let original = design(&session);
    let customize = |gap: f32| {
        Intent::CustomizeTheme(ThemeCustomization {
            section_gap: Some(gap),
            ..ThemeCustomization::default()
        })
    };
    session
        .apply(Intent::CustomizeTheme(ThemeCustomization {
            heading: Some(HeadingChoice::Chip),
            ..ThemeCustomization::default()
        }))
        .unwrap();
    let after = design(&session);
    assert!(matches!(after.theme, ThemeRef::Custom(_)));
    assert_eq!(
        rg_session::base_theme(&after).layout.heading_style,
        HeadingStyle::Chip
    );
    for gap in [20.0, 22.0, 24.0] {
        session.apply(customize(gap)).unwrap();
    }
    let theme = rg_session::base_theme(&design(&session));
    assert!((theme.tokens.spacing.section_gap - 24.0).abs() < 1e-4);
    assert_eq!(theme.layout.heading_style, HeadingStyle::Chip);
    assert_eq!(session.undo_label(), Some("Customize theme"));
    // The heading change and the three slider moves are the same burst of customizing.
    session.undo().unwrap();
    assert_eq!(design(&session), original);
    assert_eq!(session.undo_label(), None);
    session.redo().unwrap();
    let unchanged = session
        .apply(Intent::CustomizeTheme(ThemeCustomization {
            heading: Some(HeadingChoice::Chip),
            ..ThemeCustomization::default()
        }))
        .unwrap();
    assert!(!unchanged.document_changed);
}
