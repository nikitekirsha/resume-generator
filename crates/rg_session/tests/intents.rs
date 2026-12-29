//! Every intent applies, is one undo group with the right label, and undo restores.

mod common;

use common::{content, env, job, lang, section_id, version_id};
use pretty_assertions::assert_eq;
use rg_model::{
    Accent, AccentName, Contact, DateEnd, DateInput, FieldKind, FieldRef, ItemsDisplay, LinkKind,
    NodeId, PageSize, PartialDate, SectionBody, SectionKind, ThemeRef, resolve,
};
use rg_session::{
    ContactValue, DateField, DesignPatch, Intent, LinkScope, NewContact, NewContent, SectionForm,
    Session, SessionError, TextTarget, VersionStart,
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
            value: value.into(),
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

/// Whether applying `intent` leaves the document as it was, adding no undo step.
fn changes_nothing(session: &mut Session, intent: Intent) -> bool {
    let revision = session.document_revision();
    session.apply(intent).unwrap().document_revision == revision
}

/// Applies an intent, checks that it is one undo step named `label`, and that undo restores the
/// document exactly and redo applies it again.
fn applies_as_one_step(session: &mut Session, intent: Intent, label: &str) -> rg_session::Change {
    let before = content(session.resume());
    let change = session.apply(intent).unwrap();
    assert_eq!(session.undo_label(), Some(label));
    let after = content(session.resume());
    assert_ne!(after, before, "{label}");
    session.undo().unwrap();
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
        set_text(&mut session, &field, text);
        assert_eq!(session.undo_label(), Some("Typing"));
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
    assert_eq!(session.undo_tooltip(), "Undo typing");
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
    set_text(&mut session, &field, &current);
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
                value: value.into(),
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
        entry_texts.contains(&"Own words".into())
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

fn date(year: u16, month: Option<u8>) -> DateInput {
    DateInput::Date(PartialDate { year, month })
}

#[test]
fn a_picked_date_sets_the_start_of_an_entry() {
    let env = env();
    let mut session = env.open_sample();
    let entry = job(session.resume(), "Clinic Labs").id.clone();
    applies_as_one_step(
        &mut session,
        Intent::SetDate {
            entry: entry.clone(),
            field: DateField::Start,
            date: Some(date(2019, Some(3))),
        },
        "Change dates",
    );
    let dates = job(session.resume(), "Clinic Labs").dates;
    assert_eq!(
        dates.start,
        Some(PartialDate {
            year: 2019,
            month: Some(3)
        })
    );
}

#[test]
fn the_present_ends_a_range_and_none_clears_it() {
    let env = env();
    let mut session = env.open_sample();
    let entry = job(session.resume(), "Clinic Labs").id.clone();
    let end = |session: &mut Session, date: Option<DateInput>| {
        session
            .apply(Intent::SetDate {
                entry: entry.clone(),
                field: DateField::End,
                date,
            })
            .unwrap()
    };
    end(&mut session, Some(DateInput::Present));
    assert_eq!(
        job(session.resume(), "Clinic Labs").dates.end,
        DateEnd::Present
    );
    end(&mut session, None);
    assert_eq!(
        job(session.resume(), "Clinic Labs").dates.end,
        DateEnd::None
    );
}

#[test]
fn an_end_picked_before_the_start_takes_the_start_along_in_one_step() {
    let env = env();
    let mut session = env.open_sample();
    let entry = job(session.resume(), "Clinic Labs").id.clone();
    let mut set = |field, date| {
        session
            .apply(Intent::SetDate {
                entry: entry.clone(),
                field,
                date,
            })
            .unwrap();
    };
    set(DateField::Start, Some(date(2020, Some(5))));
    set(DateField::End, Some(date(2022, None)));
    set(DateField::End, Some(date(2018, Some(2))));
    let dates = job(session.resume(), "Clinic Labs").dates;
    assert_eq!(dates.start, Some(PartialDate::new(2018, Some(2)).unwrap()));
    assert_eq!(
        dates.end,
        DateEnd::Date(PartialDate::new(2018, Some(2)).unwrap())
    );
    session.undo().unwrap();
    let dates = job(session.resume(), "Clinic Labs").dates;
    assert_eq!(dates.start, Some(PartialDate::new(2020, Some(5)).unwrap()));
}

#[test]
fn a_start_picked_after_the_end_takes_the_end_along() {
    let env = env();
    let mut session = env.open_sample();
    let entry = job(session.resume(), "Clinic Labs").id.clone();
    let mut set = |field, date| {
        session
            .apply(Intent::SetDate {
                entry: entry.clone(),
                field,
                date,
            })
            .unwrap();
    };
    set(DateField::Start, Some(date(2015, None)));
    set(DateField::End, Some(date(2017, Some(6))));
    set(DateField::Start, Some(date(2019, Some(1))));
    let dates = job(session.resume(), "Clinic Labs").dates;
    assert_eq!(
        dates.end,
        DateEnd::Date(PartialDate::new(2019, Some(1)).unwrap())
    );
}

#[test]
fn the_present_cannot_start_a_range() {
    let env = env();
    let mut session = env.open_sample();
    let entry = job(session.resume(), "Clinic Labs").id.clone();
    let refused = session.apply(Intent::SetDate {
        entry,
        field: DateField::Start,
        date: Some(DateInput::Present),
    });
    assert!(matches!(
        refused,
        Err(SessionError::Dates(rg_session::DateProblem::StartsNow))
    ));
    assert!(!session.can_undo());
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
        session
            .apply(Intent::SetContact {
                contact: email.clone(),
                value: ContactValue::Email(address.into()),
            })
            .unwrap();
        assert_eq!(session.undo_label(), Some("Edit contact"));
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
            scope: LinkScope::Shared,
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
fn a_language_gets_its_own_link_of_an_entry_and_goes_back_to_the_shared_one() {
    let env = env();
    let mut session = env.open_sample();
    let entry = job(session.resume(), "Clinic Labs").id.clone();
    let set = |link: Option<&str>, scope| Intent::SetEntryLink {
        entry: entry.clone(),
        link: link.map(str::to_owned),
        scope,
    };
    let shown = |session: &Session, tag: &str| {
        job(session.resume(), "Clinic Labs")
            .link_in(&lang(tag))
            .map(str::to_owned)
    };
    session
        .apply(set(Some("example.com"), LinkScope::Shared))
        .unwrap();
    session.select_language(&lang("de")).unwrap();
    session
        .apply(set(Some("example.de"), LinkScope::OwnToLanguage))
        .unwrap();
    assert_eq!(shown(&session, "de").as_deref(), Some("example.de"));
    assert_eq!(shown(&session, "en").as_deref(), Some("example.com"));
    let link = session.entry_link(&entry).unwrap();
    assert_eq!(link.own.as_deref(), Some("example.de"));
    assert_eq!(link.shared.as_deref(), Some("example.com"));

    session.apply(set(None, LinkScope::OwnToLanguage)).unwrap();
    assert_eq!(shown(&session, "de").as_deref(), Some("example.com"));
    session.undo().unwrap();
    assert_eq!(shown(&session, "de").as_deref(), Some("example.de"));

    applies_as_one_step(
        &mut session,
        set(Some("example.org"), LinkScope::Shared),
        "Change link",
    );
    assert_eq!(shown(&session, "de").as_deref(), Some("example.org"));
    assert_eq!(shown(&session, "en").as_deref(), Some("example.org"));
}

#[test]
fn renaming_the_resume_is_one_step_and_an_empty_name_is_refused() {
    let env = env();
    let mut session = env.open_sample();
    applies_as_one_step(
        &mut session,
        Intent::RenameResume {
            name: "Staff engineer".into(),
        },
        "Rename resume",
    );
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
                with_blank: true,
            },
            index: None,
        })
        .unwrap();
    let list = session.resume().sections.last().unwrap().id.clone();
    let cases = [
        (
            NewContent::Section {
                kind: SectionKind::Awards,
                with_blank: true,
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
            text: "".into(),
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
        assert!(changes_nothing(&mut session, intent));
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
    assert!(changes_nothing(
        &mut session,
        Intent::SetIncluded {
            node: projects,
            included: false,
        }
    ));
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
    applies_as_one_step(
        &mut session,
        design(DesignPatch {
            theme: Some(ThemeRef::Builtin("minimal".into())),
            ..DesignPatch::default()
        }),
        "Change theme",
    );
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
    assert!(changes_nothing(
        &mut session,
        Intent::SetDesign(DesignPatch {
            page: Some(PageSize::A4),
            ..DesignPatch::default()
        })
    ));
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
    assert_eq!(session.undo_label(), Some("New version"));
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
    session.undo().unwrap();
    assert_eq!(session.version(), &first);
}

#[test]
fn a_version_can_be_duplicated_renamed_and_deleted_but_not_the_last_one() {
    let env = env();
    let mut session = env.open_sample();
    let senior = session.version().clone();
    session
        .apply(Intent::DuplicateVersion {
            version: senior.clone(),
        })
        .unwrap();
    assert_eq!(session.undo_label(), Some("Duplicate version"));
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

    session
        .apply(Intent::MoveVersion {
            version: original[2].clone(),
            before: Some(original[0].clone()),
        })
        .unwrap();
    assert_eq!(session.undo_label(), Some("Move version"));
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
    session
        .apply(Intent::RemoveLanguage { lang: lang("fr") })
        .unwrap();
    assert_eq!(session.undo_label(), Some("Remove language"));
    assert_eq!(session.language(), &lang("en"));
    session.undo().unwrap();
    assert!(session.resume().languages.contains(&lang("fr")));
    assert!(matches!(
        session.select_language(&lang("es")),
        Err(SessionError::UnknownLanguage(_))
    ));
}

#[test]
fn the_main_language_can_be_changed() {
    let env = env();
    let mut session = env.open_sample();
    applies_as_one_step(
        &mut session,
        Intent::SetPrimaryLanguage { lang: lang("de") },
        "Change main language",
    );
    assert!(changes_nothing(
        &mut session,
        Intent::SetPrimaryLanguage { lang: lang("de") }
    ));
}

#[test]
fn switching_version_or_language_changes_the_selection_but_not_the_document() {
    let env = env();
    let mut session = env.open_sample();
    let startup = version_id(session.resume(), "Startup");
    session.select_version(&startup).unwrap();
    assert_eq!(session.version(), &startup);
    session.select_version(&startup).unwrap();
    assert_eq!(session.version(), &startup);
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
        session
            .apply(Intent::SetJobText { text: text.into() })
            .unwrap();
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
    assert_ne!(
        content(session.resume()),
        before,
        "the post has keywords some bullets lack"
    );
    assert_eq!(session.undo_label(), Some("Fit to the job"));
    assert!(change.affected > 0);
    let hidden = |s: &Session| s.resume().version(&stripe).unwrap().excluded.len();
    assert!(hidden(&session) >= change.affected);
    session.undo().unwrap();
    assert_eq!(content(session.resume()), before);
    assert_eq!(session.undo_label(), None);
    assert_eq!(session.redo_label(), Some("Fit to the job"));
    // Applied again, nothing is left to untick.
    session.redo().unwrap();
    assert!(changes_nothing(&mut session, Intent::FitToJob));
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
    assert_eq!(session.undo_label(), Some("Claude Code: 5 of 6 changes"));
    assert_eq!(change.affected, 2);
    let states = session.history().unwrap();
    assert_eq!(states.len(), 1);
    assert_eq!(states[0].reason, rg_store::SnapshotReason::AgentChanges);
    assert_eq!(
        states[0].detail.as_deref(),
        Some("Claude Code: 5 of 6 changes")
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
    session.undo().unwrap();
    assert_eq!(session.redo_label(), Some("Delete entry"));
    assert_eq!(session.redo_tooltip(), "Redo delete entry");
    assert_eq!(session.undo_tooltip(), "Undo");
    session.redo().unwrap();
    assert_eq!(session.undo_tooltip(), "Undo delete entry");
    let revision = session.document_revision();
    let nothing = session.redo().unwrap();
    assert_eq!(nothing.document_revision, revision);
    assert_eq!(session.redo_label(), None);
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
    session.apply(Intent::Remove { node: skill_group }).unwrap();
    assert_eq!(session.undo_label(), Some("Delete skill group"));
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
    session.apply(Intent::Remove { node: language }).unwrap();
    assert_eq!(session.undo_label(), Some("Delete language"));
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
    applies_as_one_step(
        &mut session,
        Intent::ShowKeyword {
            keyword: keyword.clone(),
        },
        "Include keyword",
    );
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
    assert!(changes_nothing(
        &mut session,
        Intent::CustomizeTheme(ThemeCustomization {
            heading: Some(HeadingChoice::Chip),
            ..ThemeCustomization::default()
        })
    ));
}

#[test]
fn a_new_section_comes_with_one_empty_entry_in_one_undo_step() {
    let env = env();
    let mut session = env.open_sample();
    let before = content(session.resume());
    let projects = section_id(session.resume(), SectionKind::Projects);
    session.apply(Intent::Remove { node: projects }).unwrap();
    let removed = content(session.resume());
    let change = session
        .apply(Intent::Insert {
            content: NewContent::Section {
                kind: SectionKind::Projects,
                with_blank: true,
            },
            index: None,
        })
        .unwrap();
    let section = change.created[0].clone();
    let SectionBody::Entries(entries) = &session.resume().sections.last().unwrap().body else {
        panic!("projects hold entries");
    };
    assert_eq!(entries.len(), 1);
    assert_eq!(
        session.first_field(&section),
        Some(FieldRef::new(entries[0].id.clone(), FieldKind::Title)),
        "the caret goes to the title of the empty entry"
    );
    session.undo().unwrap();
    assert_eq!(content(session.resume()), removed);
    session.undo().unwrap();
    assert_eq!(content(session.resume()), before);
}

#[test]
fn a_new_skills_languages_or_list_section_holds_one_empty_group_language_or_item() {
    let env = env();
    let mut session = env.open_sample();
    for kind in [SectionKind::Skills, SectionKind::Languages] {
        let id = section_id(session.resume(), kind);
        session.apply(Intent::Remove { node: id }).unwrap();
    }
    for kind in [
        SectionKind::Skills,
        SectionKind::Languages,
        SectionKind::ItemList,
        SectionKind::TextBlock,
    ] {
        session
            .apply(Intent::Insert {
                content: NewContent::Section {
                    kind,
                    with_blank: true,
                },
                index: None,
            })
            .unwrap();
        let section = session.resume().sections.last().unwrap();
        let held = match &section.body {
            SectionBody::SkillGroups(groups) => groups.len(),
            SectionBody::Languages(items) => items.len(),
            SectionBody::Items(items) => items.len(),
            SectionBody::Prose(text) => usize::from(text.is_empty()),
            SectionBody::Entries(_) => 0,
        };
        assert_eq!(held, 1, "{kind:?}");
        let field = session.first_field(&section.id.clone()).unwrap();
        let expected = match kind {
            SectionKind::Skills => FieldKind::GroupLabel,
            SectionKind::Languages => FieldKind::Language,
            SectionKind::ItemList => FieldKind::Item,
            _ => FieldKind::Prose,
        };
        assert_eq!(field.field, expected);
    }
}

#[test]
fn a_second_section_of_a_kind_that_appears_once_is_refused_and_free_ones_repeat() {
    let env = env();
    let mut session = env.open_sample();
    let before = content(session.resume());
    let second = session.apply(Intent::Insert {
        content: NewContent::Section {
            kind: SectionKind::Projects,
            with_blank: true,
        },
        index: None,
    });
    assert!(matches!(
        second,
        Err(SessionError::SectionExists(SectionKind::Projects))
    ));
    assert_eq!(content(session.resume()), before);
    for _ in 0..2 {
        for kind in [SectionKind::TextBlock, SectionKind::ItemList] {
            session
                .apply(Intent::Insert {
                    content: NewContent::Section {
                        kind,
                        with_blank: true,
                    },
                    index: None,
                })
                .unwrap();
        }
    }
    let free = session
        .resume()
        .sections
        .iter()
        .filter(|s| s.kind.repeats())
        .count();
    assert_eq!(free, 4);
}

#[test]
fn undo_and_redo_reach_each_of_two_sections_of_the_same_kind_by_its_id() {
    let env = env();
    let mut resume = rg_model::fixtures::alex_morgan();
    let projects = resume
        .sections
        .iter()
        .find(|s| s.kind == SectionKind::Projects)
        .unwrap()
        .clone();
    let mut ids = rg_model::SeededIds::new(9);
    let mut copy = projects.clone();
    copy.id = rg_model::IdSource::next_id(&mut ids);
    if let SectionBody::Entries(entries) = &mut copy.body {
        for entry in entries {
            entry.id = rg_model::IdSource::next_id(&mut ids);
            for bullet in &mut entry.bullets {
                bullet.id = rg_model::IdSource::next_id(&mut ids);
            }
            for keyword in &mut entry.keywords {
                keyword.id = rg_model::IdSource::next_id(&mut ids);
            }
        }
    }
    let (first, second) = (projects.id.clone(), copy.id.clone());
    resume.sections.push(copy);
    let id = env.workspace.create_from_draft(resume).unwrap();
    let mut session = env.workspace.open_session(&id).unwrap();

    let start = content(session.resume());
    let title = FieldRef::new(second.clone(), FieldKind::SectionTitle);
    set_text(&mut session, &title, "Side projects");
    let titled = content(session.resume());
    session.add_to_section(&second, None).unwrap();
    let added = content(session.resume());
    session
        .apply(Intent::Remove {
            node: first.clone(),
        })
        .unwrap();
    session
        .apply(Intent::Remove {
            node: second.clone(),
        })
        .unwrap();

    session.undo().unwrap();
    assert!(session.resume().sections.iter().any(|s| s.id == second));
    assert!(!session.resume().sections.iter().any(|s| s.id == first));
    session.undo().unwrap();
    assert_eq!(content(session.resume()), added);
    session.undo().unwrap();
    assert_eq!(content(session.resume()), titled);
    session.undo().unwrap();
    assert_eq!(content(session.resume()), start);
    for _ in 0..2 {
        session.redo().unwrap();
    }
    assert_eq!(content(session.resume()), added);
}

fn free_section(session: &Session, kind: SectionKind) -> rg_model::Section {
    session
        .resume()
        .sections
        .iter()
        .rev()
        .find(|s| s.kind == kind)
        .unwrap()
        .clone()
}

#[test]
fn a_text_section_becomes_a_list_line_by_line_and_back_in_one_undo_step() {
    let env = env();
    let mut session = env.open_sample();
    session
        .apply(Intent::Insert {
            content: NewContent::Section {
                kind: SectionKind::TextBlock,
                with_blank: true,
            },
            index: Some(1),
        })
        .unwrap();
    let text = free_section(&session, SectionKind::TextBlock);
    set_text(
        &mut session,
        &FieldRef::new(text.id.clone(), FieldKind::SectionTitle),
        "Hobbies",
    );
    set_text(
        &mut session,
        &FieldRef::new(text.id.clone(), FieldKind::Prose),
        "• Chess\n\nHiking\nRowing",
    );
    let before = content(session.resume());
    let change = session
        .apply(Intent::SetSectionForm {
            section: text.id.clone(),
            form: SectionForm::BulletedList,
        })
        .unwrap();
    assert_eq!(session.undo_label(), Some("Change section form"));
    let list = free_section(&session, SectionKind::ItemList);
    assert_eq!(change.created, vec![list.id.clone()]);
    assert_eq!(
        session.resume().sections[1].id,
        list.id,
        "in the same place"
    );
    assert_eq!(
        list.title.as_ref().and_then(|t| t.get(&lang("en"))),
        Some("Hobbies")
    );
    assert_eq!(list.settings.items, ItemsDisplay::AsBullets);
    let SectionBody::Items(items) = &list.body else {
        panic!("a list holds items");
    };
    let texts: Vec<_> = items
        .iter()
        .map(|i| i.text.get(&lang("en")).unwrap())
        .collect();
    assert_eq!(texts, ["Chess", "Hiking", "Rowing"]);
    let hiding = |session: &Session, id: &NodeId| -> Vec<NodeId> {
        session
            .resume()
            .versions
            .iter()
            .filter(|v| v.excluded.contains(id))
            .map(|v| v.id.clone())
            .collect()
    };
    let hid_text = before
        .versions
        .iter()
        .filter(|v| v.excluded.contains(&text.id))
        .count();
    assert!(hid_text > 0);
    assert_eq!(
        hiding(&session, &list.id).len(),
        hid_text,
        "hidden where the text was hidden"
    );

    session
        .apply(Intent::SetSectionForm {
            section: list.id.clone(),
            form: SectionForm::ListInRow,
        })
        .unwrap();
    assert_eq!(
        free_section(&session, SectionKind::ItemList).settings.items,
        ItemsDisplay::InRow
    );
    session
        .apply(Intent::SetSectionForm {
            section: list.id.clone(),
            form: SectionForm::Text,
        })
        .unwrap();
    let back = free_section(&session, SectionKind::TextBlock);
    let SectionBody::Prose(prose) = &back.body else {
        panic!("a text holds prose");
    };
    assert_eq!(prose.get(&lang("en")), Some("Chess\nHiking\nRowing"));

    for _ in 0..3 {
        session.undo().unwrap();
    }
    assert_eq!(content(session.resume()), before);
}

#[test]
fn only_a_text_or_a_list_section_changes_its_form() {
    let env = env();
    let mut session = env.open_sample();
    let projects = section_id(session.resume(), SectionKind::Projects);
    let refused = session.apply(Intent::SetSectionForm {
        section: projects,
        form: SectionForm::Text,
    });
    assert!(matches!(refused, Err(SessionError::NotApplicable(_))));
}

#[test]
fn a_contact_left_out_of_a_language_shows_in_the_others_and_comes_back_with_its_block() {
    let env = env();
    let mut session = env.open_sample();
    let phone = session
        .resume()
        .contacts
        .iter()
        .find(|contact| matches!(contact, Contact::Phone { .. }))
        .unwrap()
        .id()
        .clone();
    let shown_in = |session: &Session, tag: &str| {
        resolve(session.resume(), session.version(), &lang(tag))
            .contacts
            .iter()
            .any(|contact| contact.id == phone)
    };
    applies_as_one_step(
        &mut session,
        Intent::SetShownInLanguage {
            node: phone.clone(),
            lang: lang("de"),
            shown: false,
        },
        "Hide contact",
    );
    assert!(shown_in(&session, "en"));
    assert!(!shown_in(&session, "de"));
    assert!(changes_nothing(
        &mut session,
        Intent::SetShownInLanguage {
            node: phone.clone(),
            lang: lang("de"),
            shown: false,
        }
    ));

    // The whole block is left out as well: showing the contact shows the block around it.
    session
        .apply(Intent::SetShownInLanguage {
            node: NodeId::contacts(),
            lang: lang("de"),
            shown: false,
        })
        .unwrap();
    session
        .apply(Intent::SetShownInLanguage {
            node: phone.clone(),
            lang: lang("de"),
            shown: true,
        })
        .unwrap();
    assert!(shown_in(&session, "de"));
    assert!(session.resume().languages.hidden.is_empty());

    let unknown = session.apply(Intent::SetShownInLanguage {
        node: phone,
        lang: lang("fr"),
        shown: false,
    });
    assert!(matches!(unknown, Err(SessionError::UnknownLanguage(_))));
}

#[test]
fn revealing_a_node_shows_it_in_the_open_version_and_language_as_one_step() {
    let env = env();
    let mut session = env.open_sample();
    let education = section_id(session.resume(), SectionKind::Education);
    let open = session.language().clone();
    for intent in [
        Intent::SetIncluded {
            node: education.clone(),
            included: false,
        },
        Intent::SetShownInLanguage {
            node: education.clone(),
            lang: open.clone(),
            shown: false,
        },
    ] {
        session.apply(intent).unwrap();
    }
    let on_page = |session: &Session| {
        resolve(session.resume(), session.version(), session.language())
            .sections
            .iter()
            .any(|section| section.id == education)
    };
    assert!(!on_page(&session));
    applies_as_one_step(
        &mut session,
        Intent::Reveal {
            node: education.clone(),
        },
        "Show section",
    );
    assert!(on_page(&session));
    assert!(changes_nothing(
        &mut session,
        Intent::Reveal { node: education }
    ));
}
