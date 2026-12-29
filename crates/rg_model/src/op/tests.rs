use std::collections::{BTreeMap, BTreeSet};

use pretty_assertions::assert_eq;

use super::*;
use crate::date::{DateEnd, PartialDate};
use crate::error::OpError;
use crate::field::FieldKind;
use crate::id::NodeId;
use crate::node::NodeKind;
use crate::resume::{Contact, LinkKind, Photo, PhotoType, Resume};
use crate::section::{
    Bullet, Entry, Item, Keyword, LanguageItem, Section, SectionBody, SectionKind, SectionSettings,
    Skill,
};
use crate::testing::{entries, fixture, job, lang, new_bullet, new_id, section, version_id};
use crate::text::Text;
use crate::validate::validate;
use crate::version::{Accent, Density, JobChange, JobTarget, Version, VersionPatch};

/// Applies `op` to the fixture, checks the result is valid and different, and that the inverse
/// restores the fixture exactly. Returns the changed document.
fn assert_inverts(op: Op) -> Resume {
    let original = fixture();
    let mut resume = original.clone();
    let inverse = apply(&mut resume, op).unwrap();
    assert_ne!(resume, original, "the op changed nothing");
    assert_eq!(validate(&resume), vec![]);
    let changed = resume.clone();
    apply(&mut resume, inverse).unwrap();
    assert_eq!(resume, original);
    changed
}

/// Checks that `op` is rejected with an error matching `expected` and leaves the fixture alone.
fn assert_rejected(op: Op, expected: impl Fn(&OpError) -> bool) {
    let original = fixture();
    let mut resume = original.clone();
    let error = apply(&mut resume, op).unwrap_err();
    assert!(expected(&error), "unexpected error: {error}");
    assert_eq!(resume, original);
}

fn set_text(node: &NodeId, field: FieldKind, language: &str, value: Option<&str>) -> Op {
    Op::SetText {
        field: FieldRef::new(node.clone(), field),
        lang: lang(language),
        scope: TextScope::Shared,
        value: value.map(Into::into),
    }
}

fn set_override(version: &NodeId, node: &NodeId, field: FieldKind, value: Option<&str>) -> Op {
    Op::SetText {
        field: FieldRef::new(node.clone(), field),
        lang: lang("en"),
        scope: TextScope::Version(version.clone()),
        value: value.map(Into::into),
    }
}

// SetText

#[test]
fn set_text_replaces_adds_and_removes_a_language_of_shared_text() {
    let resume = fixture();
    let bullet = job(&resume, "Clinic Labs").bullets[0].id.clone();
    let changed = assert_inverts(set_text(
        &bullet,
        FieldKind::Bullet,
        "en",
        Some("Rewrote it."),
    ));
    assert_eq!(
        job(&changed, "Clinic Labs").bullets[0]
            .text
            .get(&lang("en")),
        Some("Rewrote it.")
    );
    assert_inverts(set_text(&bullet, FieldKind::Bullet, "de", None));
    let summary = section(&resume, SectionKind::Summary).id.clone();
    let changed = assert_inverts(set_text(
        &summary,
        FieldKind::Prose,
        "de",
        Some("Zusammenfassung"),
    ));
    assert!(matches!(&section(&changed, SectionKind::Summary).body,
        SectionBody::Prose(t) if t.get(&lang("de")).is_some()));
}

#[test]
fn set_text_takes_styles_where_the_field_has_them_and_nowhere_else() {
    let clinic = job(&fixture(), "Clinic Labs").clone();
    let mut bold = StyledText::from("Rewrote it.");
    bold.set_bold(&(0..7), true);
    let styled = |node: &NodeId, kind| Op::SetText {
        field: FieldRef::new(node.clone(), kind),
        lang: lang("en"),
        scope: TextScope::Shared,
        value: Some(bold.clone()),
    };
    let changed = assert_inverts(styled(&clinic.bullets[0].id, FieldKind::Bullet));
    assert_eq!(
        job(&changed, "Clinic Labs").bullets[0]
            .text
            .get_raw(&lang("en")),
        Some(&bold)
    );
    assert_rejected(styled(&clinic.id, FieldKind::Title), |e| {
        matches!(e, OpError::PlainField(_))
    });
}

#[test]
fn set_text_on_an_unset_section_title_creates_it_and_the_inverse_unsets_it() {
    let mut resume = fixture();
    let id = section(&resume, SectionKind::Summary).id.clone();
    let summary = resume.sections.iter_mut().find(|s| s.id == id).unwrap();
    summary.title = None;
    let original = resume.clone();
    let inverse = apply(
        &mut resume,
        set_text(&id, FieldKind::SectionTitle, "en", Some("About")),
    )
    .unwrap();
    assert_eq!(
        resume.sections[0].title,
        Some(Text::of(&lang("en"), "About"))
    );
    apply(&mut resume, inverse).unwrap();
    assert_eq!(resume, original);
}

#[test]
fn set_text_with_a_version_scope_sets_and_clears_an_override() {
    let resume = fixture();
    let senior = version_id(&resume, "Senior");
    let entry = job(&resume, "Clinic Labs").id.clone();
    let field = FieldRef::new(entry.clone(), FieldKind::Title);
    let changed = assert_inverts(set_override(
        &senior,
        &entry,
        FieldKind::Title,
        Some("Lead"),
    ));
    assert_eq!(
        changed.version(&senior).unwrap().overrides[&field].get(&lang("en")),
        Some("Lead")
    );
    // Clearing the only language removes the override entry; the inverse brings it back.
    let platform = version_id(&resume, "Platform · Stripe");
    let header = NodeId::header();
    let cleared = assert_inverts(set_override(&platform, &header, FieldKind::Headline, None));
    assert!(
        !cleared
            .version(&platform)
            .unwrap()
            .overrides
            .contains_key(&FieldRef::new(header, FieldKind::Headline))
    );
}

#[test]
fn set_text_rejects_unknown_language_node_field_and_version() {
    let resume = fixture();
    let bullet = job(&resume, "Clinic Labs").bullets[0].id.clone();
    let entry = job(&resume, "Clinic Labs").id.clone();
    let senior = version_id(&resume, "Senior");
    assert_rejected(set_text(&bullet, FieldKind::Bullet, "fr", Some("x")), |e| {
        matches!(e, OpError::UnknownLanguage(_))
    });
    assert_rejected(
        set_text(&new_id(), FieldKind::Bullet, "en", Some("x")),
        |e| matches!(e, OpError::UnknownNode(_)),
    );
    assert_rejected(set_text(&entry, FieldKind::Bullet, "en", Some("x")), |e| {
        matches!(e, OpError::FieldMismatch(_))
    });
    assert_rejected(set_text(&entry, FieldKind::Prose, "en", Some("x")), |e| {
        matches!(e, OpError::FieldMismatch(_))
    });
    assert_rejected(
        set_override(&new_id(), &bullet, FieldKind::Bullet, Some("x")),
        |e| matches!(e, OpError::UnknownVersion(_)),
    );
    assert_rejected(
        set_override(&senior, &entry, FieldKind::Bullet, Some("x")),
        |e| matches!(e, OpError::FieldMismatch(_)),
    );
}

// SetValue

#[test]
fn set_value_changes_dates_link_contacts_photo_settings_name_and_exported_languages() {
    let resume = fixture();
    let clinic = job(&resume, "Clinic Labs").id.clone();
    let range = DateRange {
        start: Some(PartialDate {
            year: 2019,
            month: Some(1),
        }),
        end: DateEnd::Present,
    };
    let changed = assert_inverts(Op::SetValue {
        node: clinic.clone(),
        value: NodeValue::Dates(range),
    });
    assert_eq!(job(&changed, "Clinic Labs").dates, range);
    assert_inverts(Op::SetValue {
        node: clinic.clone(),
        value: NodeValue::EntryLink(Some("example.com".into())),
    });
    let changed = assert_inverts(Op::SetValue {
        node: clinic.clone(),
        value: NodeValue::OwnEntryLink {
            lang: lang("de"),
            link: Some("example.de".into()),
        },
    });
    let clinic = job(&changed, "Clinic Labs");
    assert_eq!(clinic.link_in(&lang("de")), Some("example.de"));
    assert_eq!(clinic.link_in(&lang("en")), clinic.link.as_deref());
    let ids: Vec<NodeId> = resume.contacts.iter().map(|c| c.id().clone()).collect();
    assert_inverts(Op::SetValue {
        node: ids[1].clone(),
        value: NodeValue::EmailAddress("a@b.c".into()),
    });
    assert_inverts(Op::SetValue {
        node: ids[2].clone(),
        value: NodeValue::PhoneNumber {
            number: "+442071234567".into(),
            region: None,
        },
    });
    let changed = assert_inverts(Op::SetValue {
        node: ids[4].clone(),
        value: NodeValue::LinkTarget {
            kind: LinkKind::Website,
            url: "alex.dev".into(),
        },
    });
    assert!(matches!(
        &changed.contacts[4],
        Contact::Link {
            kind: LinkKind::Website,
            ..
        }
    ));
    assert_inverts(Op::SetValue {
        node: NodeId::header(),
        value: NodeValue::Photo(Some(Photo {
            file: "photo.png".into(),
            media_type: PhotoType::Png,
        })),
    });
    assert_inverts(Op::SetValue {
        node: section(&resume, SectionKind::Skills).id.clone(),
        value: NodeValue::ItemsDisplay(ItemsDisplay::AsBullets),
    });
    assert_inverts(Op::SetValue {
        node: resume.id.clone(),
        value: NodeValue::ResumeName("New".into()),
    });
    let changed = assert_inverts(Op::SetValue {
        node: resume.id.clone(),
        value: NodeValue::ExportedLanguages(BTreeSet::from([lang("en")])),
    });
    assert_eq!(changed.languages.exported.len(), 1);
}

#[test]
fn set_value_rejects_wrong_node_invalid_dates_and_unknown_languages() {
    let resume = fixture();
    let clinic = job(&resume, "Clinic Labs").id.clone();
    let email = resume.contacts[1].id().clone();
    let bad_month = DateRange {
        start: Some(PartialDate {
            year: 2020,
            month: Some(13),
        }),
        end: DateEnd::None,
    };
    let backwards = DateRange {
        start: Some(PartialDate {
            year: 2020,
            month: Some(5),
        }),
        end: DateEnd::Date(PartialDate {
            year: 2019,
            month: None,
        }),
    };
    assert_rejected(
        Op::SetValue {
            node: clinic.clone(),
            value: NodeValue::Dates(bad_month),
        },
        |e| matches!(e, OpError::InvalidValue(_)),
    );
    assert_rejected(
        Op::SetValue {
            node: clinic.clone(),
            value: NodeValue::Dates(backwards),
        },
        |e| matches!(e, OpError::InvalidValue(_)),
    );
    assert_rejected(
        Op::SetValue {
            node: email,
            value: NodeValue::PhoneNumber {
                number: "1".into(),
                region: None,
            },
        },
        |e| matches!(e, OpError::ValueMismatch(_)),
    );
    assert_rejected(
        Op::SetValue {
            node: NodeId::header(),
            value: NodeValue::Photo(Some(Photo {
                file: "../photo.png".into(),
                media_type: PhotoType::Png,
            })),
        },
        |e| matches!(e, OpError::InvalidValue(_)),
    );
    assert_rejected(
        Op::SetValue {
            node: clinic,
            value: NodeValue::Photo(None),
        },
        |e| matches!(e, OpError::ValueMismatch(_)),
    );
    assert_rejected(
        Op::SetValue {
            node: new_id(),
            value: NodeValue::Photo(None),
        },
        |e| matches!(e, OpError::UnknownNode(_)),
    );
    assert_rejected(
        Op::SetValue {
            node: resume.id.clone(),
            value: NodeValue::ExportedLanguages(BTreeSet::from([lang("fr")])),
        },
        |e| matches!(e, OpError::UnknownLanguage(_)),
    );
}

// Insert

fn insert(parent: ParentRef, index: usize, node: NodeData) -> Op {
    Op::Insert {
        parent,
        index,
        node,
    }
}

fn new_entry() -> Entry {
    Entry {
        id: new_id(),
        title: Text::of(&lang("en"), "New"),
        organization: Text::new(),
        place: Text::new(),
        description: Text::new(),
        dates: DateRange::default(),
        bullets: Vec::new(),
        keywords: Vec::new(),
        link: None,
        own_links: BTreeMap::new(),
    }
}

#[test]
fn insert_adds_every_kind_of_node_at_the_given_position() {
    let resume = fixture();
    let experience = section(&resume, SectionKind::Experience).id.clone();
    let clinic = job(&resume, "Clinic Labs").id.clone();
    let groups = section(&resume, SectionKind::Skills);
    let group = match &groups.body {
        SectionBody::SkillGroups(g) => g[0].id.clone(),
        _ => unreachable!(),
    };
    let languages = section(&resume, SectionKind::Languages).id.clone();
    let mut ids = crate::id::SeededIds::new(5);
    let mut next = || crate::id::IdSource::next_id(&mut ids);

    let changed = assert_inverts(insert(
        ParentRef::EntryBullets {
            entry: clinic.clone(),
        },
        1,
        NodeData::Bullet(new_bullet("Middle")),
    ));
    assert_eq!(
        job(&changed, "Clinic Labs").bullets[1]
            .text
            .get(&lang("en")),
        Some("Middle")
    );
    assert_inverts(insert(
        ParentRef::EntryKeywords { entry: clinic },
        0,
        NodeData::Keyword(Keyword {
            id: next(),
            text: Text::new(),
        }),
    ));
    let changed = assert_inverts(insert(
        ParentRef::SectionBody {
            section: experience,
        },
        0,
        NodeData::Entry(new_entry()),
    ));
    assert_eq!(entries(&changed, SectionKind::Experience).len(), 4);
    assert_inverts(insert(
        ParentRef::GroupSkills { group },
        4,
        NodeData::Skill(Skill {
            id: next(),
            name: Text::new(),
        }),
    ));
    assert_inverts(insert(
        ParentRef::SectionBody { section: languages },
        3,
        NodeData::LanguageItem(LanguageItem {
            id: next(),
            language: Text::new(),
            level: Text::new(),
        }),
    ));
    assert_inverts(insert(
        ParentRef::Contacts,
        5,
        NodeData::Contact(Contact::Email {
            id: next(),
            address: "x@y.z".into(),
        }),
    ));
    let list = Section {
        id: next(),
        kind: SectionKind::ItemList,
        title: None,
        settings: SectionSettings::default(),
        body: SectionBody::Items(vec![Item {
            id: next(),
            text: Text::new(),
        }]),
    };
    let list_id = list.id.clone();
    let changed = assert_inverts(insert(ParentRef::Sections, 2, NodeData::Section(list)));
    let mut resume = changed;
    let item = Item {
        id: next(),
        text: Text::new(),
    };
    apply(
        &mut resume,
        insert(
            ParentRef::SectionBody { section: list_id },
            1,
            NodeData::Item(item),
        ),
    )
    .unwrap();
    assert_eq!(validate(&resume), vec![]);
}

#[test]
fn insert_rejects_wrong_parent_kinds_unknown_parents_and_bad_indices() {
    let resume = fixture();
    let clinic = job(&resume, "Clinic Labs");
    let summary = section(&resume, SectionKind::Summary).id.clone();
    let bullet_parent = ParentRef::EntryBullets {
        entry: clinic.id.clone(),
    };
    assert_rejected(
        insert(bullet_parent.clone(), 0, NodeData::Entry(new_entry())),
        |e| matches!(e, OpError::ParentMismatch { .. }),
    );
    assert_rejected(
        insert(
            ParentRef::SectionBody { section: summary },
            0,
            NodeData::Entry(new_entry()),
        ),
        |e| matches!(e, OpError::ParentMismatch { .. }),
    );
    assert_rejected(
        insert(
            ParentRef::SectionBody {
                section: clinic.id.clone(),
            },
            0,
            NodeData::Entry(new_entry()),
        ),
        |e| matches!(e, OpError::ParentMismatch { .. }),
    );
    assert_rejected(
        insert(
            ParentRef::EntryBullets { entry: new_id() },
            0,
            NodeData::Bullet(new_bullet("x")),
        ),
        |e| matches!(e, OpError::UnknownNode(_)),
    );
    assert_rejected(
        insert(bullet_parent.clone(), 3, NodeData::Bullet(new_bullet("x"))),
        |e| matches!(e, OpError::IndexOutOfRange { index: 3, len: 2 }),
    );
}

#[test]
fn insert_rejects_duplicate_and_reserved_ids_invalid_dates_and_body_mismatch() {
    let resume = fixture();
    let clinic = job(&resume, "Clinic Labs");
    let experience = section(&resume, SectionKind::Experience).clone();
    let bullet_parent = ParentRef::EntryBullets {
        entry: clinic.id.clone(),
    };
    let duplicate = NodeData::Bullet(Bullet {
        id: clinic.bullets[0].id.clone(),
        text: Text::new(),
    });
    assert_rejected(insert(bullet_parent.clone(), 0, duplicate), |e| {
        matches!(e, OpError::DuplicateId(_))
    });
    let mut twice = new_entry();
    twice.bullets = vec![Bullet {
        id: twice.id.clone(),
        text: Text::new(),
    }];
    assert_rejected(
        insert(
            ParentRef::Sections,
            0,
            NodeData::Section(Section {
                id: new_id(),
                kind: SectionKind::Experience,
                title: None,
                settings: SectionSettings::default(),
                body: SectionBody::Entries(vec![twice]),
            }),
        ),
        |e| matches!(e, OpError::DuplicateId(_)),
    );
    let reserved = NodeData::Bullet(Bullet {
        id: NodeId::header(),
        text: Text::new(),
    });
    assert_rejected(insert(bullet_parent, 0, reserved), |e| {
        matches!(e, OpError::DuplicateId(_))
    });
    let wrong_body = Section {
        id: new_id(),
        kind: SectionKind::Skills,
        title: None,
        settings: SectionSettings::default(),
        body: experience.body,
    };
    assert_rejected(
        insert(ParentRef::Sections, 0, NodeData::Section(wrong_body)),
        |e| matches!(e, OpError::BodyMismatch),
    );
    let mut bad_dates = new_entry();
    bad_dates.dates = DateRange {
        start: Some(PartialDate {
            year: 2020,
            month: Some(0),
        }),
        end: DateEnd::None,
    };
    assert_rejected(
        insert(
            ParentRef::SectionBody {
                section: experience.id,
            },
            0,
            NodeData::Entry(bad_dates),
        ),
        |e| matches!(e, OpError::InvalidValue(_)),
    );
}

// Remove

#[test]
fn remove_deletes_a_node_with_its_children_and_the_inverse_restores_it_in_place() {
    let resume = fixture();
    let clinic = job(&resume, "Clinic Labs").id.clone();
    let changed = assert_inverts(Op::Remove { node: clinic });
    assert_eq!(entries(&changed, SectionKind::Experience).len(), 2);
    assert_inverts(Op::Remove {
        node: resume.contacts[0].id().clone(),
    });
    assert_inverts(Op::Remove {
        node: job(&resume, "Clinic Labs").bullets[0].id.clone(),
    });
    assert_inverts(Op::Remove {
        node: section(&resume, SectionKind::Skills).id.clone(),
    });
}

#[test]
fn remove_drops_the_node_and_its_children_from_every_version_and_the_inverse_restores_them() {
    let mut resume = fixture();
    let senior = version_id(&resume, "Senior");
    let brightpath = job(&resume, "Brightpath").clone();
    let bullet = brightpath.bullets[0].id.clone();
    // Brightpath is hidden in Senior; give it an own text on the bullet in Startup too.
    let startup = version_id(&resume, "Startup");
    apply(
        &mut resume,
        set_override(&startup, &bullet, FieldKind::Bullet, Some("Short.")),
    )
    .unwrap();
    apply(
        &mut resume,
        Op::SetIncluded {
            version: senior.clone(),
            node: bullet.clone(),
            included: false,
        },
    )
    .unwrap();
    let before = resume.clone();

    let inverse = apply(
        &mut resume,
        Op::Remove {
            node: brightpath.id.clone(),
        },
    )
    .unwrap();
    for version in &resume.versions {
        assert!(
            !version.excluded.contains(&brightpath.id) && !version.excluded.contains(&bullet),
            "{}",
            version.name
        );
        assert!(version.overrides.keys().all(|f| f.node != bullet));
    }
    assert_eq!(validate(&resume), vec![]);
    apply(&mut resume, inverse).unwrap();
    assert_eq!(resume, before);
}

#[test]
fn remove_rejects_unknown_nodes_and_nodes_that_are_not_list_members() {
    let resume = fixture();
    assert_rejected(Op::Remove { node: new_id() }, |e| {
        matches!(e, OpError::UnknownNode(_))
    });
    for node in [
        NodeId::header(),
        NodeId::contacts(),
        resume.id.clone(),
        resume.versions[0].id.clone(),
    ] {
        assert_rejected(Op::Remove { node }, |e| matches!(e, OpError::NotMovable(_)));
    }
}

// Move

#[test]
fn move_reorders_within_a_list_and_between_lists_of_the_same_kind() {
    let resume = fixture();
    let northwind = job(&resume, "Northwind Logistics");
    let clinic = job(&resume, "Clinic Labs");
    let experience = section(&resume, SectionKind::Experience).id.clone();
    let education = section(&resume, SectionKind::Education).id.clone();

    let changed = assert_inverts(Op::Move {
        node: northwind.bullets[0].id.clone(),
        parent: ParentRef::EntryBullets {
            entry: northwind.id.clone(),
        },
        index: 2,
    });
    assert_eq!(
        job(&changed, "Northwind Logistics").bullets[2].id,
        northwind.bullets[0].id
    );

    let changed = assert_inverts(Op::Move {
        node: northwind.bullets[1].id.clone(),
        parent: ParentRef::EntryBullets {
            entry: clinic.id.clone(),
        },
        index: 0,
    });
    assert_eq!(
        job(&changed, "Clinic Labs").bullets[0].id,
        northwind.bullets[1].id
    );
    assert_eq!(job(&changed, "Northwind Logistics").bullets.len(), 2);

    let changed = assert_inverts(Op::Move {
        node: clinic.id.clone(),
        parent: ParentRef::SectionBody { section: education },
        index: 1,
    });
    assert_eq!(entries(&changed, SectionKind::Education)[1].id, clinic.id);

    assert_inverts(Op::Move {
        node: northwind.id.clone(),
        parent: ParentRef::SectionBody {
            section: experience,
        },
        index: 2,
    });
    assert_inverts(Op::Move {
        node: section(&resume, SectionKind::Education).id.clone(),
        parent: ParentRef::Sections,
        index: 0,
    });
    assert_inverts(Op::Move {
        node: resume.contacts[0].id().clone(),
        parent: ParentRef::Contacts,
        index: 4,
    });
}

#[test]
fn move_rejects_wrong_kinds_bad_indices_and_unknown_nodes() {
    let resume = fixture();
    let northwind = job(&resume, "Northwind Logistics");
    let bullet = northwind.bullets[0].id.clone();
    let own_bullets = ParentRef::EntryBullets {
        entry: northwind.id.clone(),
    };
    assert_rejected(
        Op::Move {
            node: bullet.clone(),
            parent: ParentRef::Sections,
            index: 0,
        },
        |e| matches!(e, OpError::ParentMismatch { .. }),
    );
    // The list has three bullets; after taking one out only two remain, so index 3 is too far.
    assert_rejected(
        Op::Move {
            node: bullet.clone(),
            parent: own_bullets,
            index: 3,
        },
        |e| matches!(e, OpError::IndexOutOfRange { index: 3, len: 2 }),
    );
    assert_rejected(
        Op::Move {
            node: new_id(),
            parent: ParentRef::Contacts,
            index: 0,
        },
        |e| matches!(e, OpError::UnknownNode(_)),
    );
    assert_rejected(
        Op::Move {
            node: NodeId::header(),
            parent: ParentRef::Sections,
            index: 0,
        },
        |e| matches!(e, OpError::NotMovable(_)),
    );
    let education = section(&resume, SectionKind::Skills).id.clone();
    assert_rejected(
        Op::Move {
            node: northwind.id.clone(),
            parent: ParentRef::SectionBody { section: education },
            index: 0,
        },
        |e| matches!(e, OpError::ParentMismatch { .. }),
    );
}

// SetIncluded

#[test]
fn set_included_hides_and_shows_nodes_in_a_version() {
    let resume = fixture();
    let senior = version_id(&resume, "Senior");
    let startup = version_id(&resume, "Startup");
    let clinic = job(&resume, "Clinic Labs");
    let changed = assert_inverts(Op::SetIncluded {
        version: senior.clone(),
        node: clinic.id.clone(),
        included: false,
    });
    assert!(
        changed
            .version(&senior)
            .unwrap()
            .excluded
            .contains(&clinic.id)
    );
    assert_inverts(Op::SetIncluded {
        version: senior.clone(),
        node: clinic.bullets[0].id.clone(),
        included: false,
    });
    assert_inverts(Op::SetIncluded {
        version: startup,
        node: section(&resume, SectionKind::Education).id.clone(),
        included: true,
    });
    assert_inverts(Op::SetIncluded {
        version: senior.clone(),
        node: resume.contacts[0].id().clone(),
        included: false,
    });
    assert_inverts(Op::SetIncluded {
        version: senior,
        node: NodeId::contacts(),
        included: false,
    });
}

// SetShownInLanguage

#[test]
fn a_language_leaves_a_node_out_and_shows_it_again() {
    let resume = fixture();
    let phone = resume.contacts[2].id().clone();
    let hidden = assert_inverts(Op::SetShownInLanguage {
        lang: lang("de"),
        node: phone.clone(),
        shown: false,
    });
    assert!(hidden.languages.hides(&lang("de"), &phone));
    assert!(!hidden.languages.hides(&lang("en"), &phone));
    assert_eq!(validate(&hidden), vec![]);
    let mut shown = hidden.clone();
    apply(
        &mut shown,
        Op::SetShownInLanguage {
            lang: lang("de"),
            node: phone,
            shown: true,
        },
    )
    .unwrap();
    assert_eq!(
        shown, resume,
        "a language that shows everything keeps no entry"
    );
    assert_inverts(Op::SetShownInLanguage {
        lang: lang("en"),
        node: section(&resume, SectionKind::Education).id.clone(),
        shown: false,
    });
    assert_inverts(Op::SetShownInLanguage {
        lang: lang("en"),
        node: NodeId::contacts(),
        shown: false,
    });
}

#[test]
fn what_a_language_hides_goes_with_the_node_and_with_the_language_and_comes_back() {
    let mut resume = fixture();
    let clinic = job(&resume, "Clinic Labs").id.clone();
    let phone = resume.contacts[2].id().clone();
    for node in [&clinic, &phone] {
        apply(
            &mut resume,
            Op::SetShownInLanguage {
                lang: lang("de"),
                node: node.clone(),
                shown: false,
            },
        )
        .unwrap();
    }
    let before = resume.clone();
    let inverse = apply(
        &mut resume,
        Op::Remove {
            node: clinic.clone(),
        },
    )
    .unwrap();
    assert!(!resume.languages.hides(&lang("de"), &clinic));
    assert_eq!(validate(&resume), vec![]);
    apply(&mut resume, inverse).unwrap();
    assert_eq!(resume, before);

    let inverse = apply(&mut resume, Op::RemoveLanguage { lang: lang("de") }).unwrap();
    assert!(resume.languages.hidden.is_empty());
    assert_eq!(validate(&resume), vec![]);
    apply(&mut resume, inverse).unwrap();
    assert_eq!(resume, before);
}

#[test]
fn an_own_link_needs_a_language_of_the_resume_and_leaves_with_it() {
    let mut resume = fixture();
    let entry = job(&resume, "Clinic Labs").id.clone();
    let own = |tag: &str, link: Option<&str>| Op::SetValue {
        node: entry.clone(),
        value: NodeValue::OwnEntryLink {
            lang: lang(tag),
            link: link.map(str::to_owned),
        },
    };
    assert_rejected(own("fr", Some("example.fr")), |e| {
        matches!(e, OpError::UnknownLanguage(_))
    });
    apply(&mut resume, own("de", Some("example.de"))).unwrap();
    let before = resume.clone();
    let inverse = apply(&mut resume, Op::RemoveLanguage { lang: lang("de") }).unwrap();
    assert!(job(&resume, "Clinic Labs").own_links.is_empty());
    assert_eq!(validate(&resume), vec![]);
    apply(&mut resume, inverse).unwrap();
    assert_eq!(resume, before);
    apply(&mut resume, own("de", None)).unwrap();
    assert_eq!(resume, fixture());
}

#[test]
fn a_language_hides_only_its_own_nodes_that_can_be_hidden() {
    let resume = fixture();
    let phone = resume.contacts[2].id().clone();
    assert_rejected(
        Op::SetShownInLanguage {
            lang: lang("fr"),
            node: phone,
            shown: false,
        },
        |e| matches!(e, OpError::UnknownLanguage(_)),
    );
    assert_rejected(
        Op::SetShownInLanguage {
            lang: lang("de"),
            node: NodeId::header(),
            shown: false,
        },
        |e| matches!(e, OpError::NotIncludable(NodeKind::Header)),
    );
    assert_rejected(
        Op::SetShownInLanguage {
            lang: lang("de"),
            node: new_id(),
            shown: false,
        },
        |e| matches!(e, OpError::UnknownNode(_)),
    );
}

#[test]
fn set_included_rejects_unknown_versions_nodes_and_kinds_that_cannot_be_hidden() {
    let resume = fixture();
    let senior = version_id(&resume, "Senior");
    let skill = match &section(&resume, SectionKind::Skills).body {
        SectionBody::SkillGroups(g) => g[0].skills[0].id.clone(),
        _ => unreachable!(),
    };
    assert_rejected(
        Op::SetIncluded {
            version: new_id(),
            node: skill.clone(),
            included: false,
        },
        |e| matches!(e, OpError::UnknownVersion(_)),
    );
    assert_rejected(
        Op::SetIncluded {
            version: senior.clone(),
            node: new_id(),
            included: false,
        },
        |e| matches!(e, OpError::UnknownNode(_)),
    );
    assert_rejected(
        Op::SetIncluded {
            version: senior.clone(),
            node: skill,
            included: false,
        },
        |e| matches!(e, OpError::NotIncludable(NodeKind::Skill)),
    );
    assert_rejected(
        Op::SetIncluded {
            version: senior,
            node: NodeId::header(),
            included: false,
        },
        |e| matches!(e, OpError::NotIncludable(NodeKind::Header)),
    );
}

// Versions

#[test]
fn set_version_changes_only_the_patched_fields() {
    let resume = fixture();
    let senior = version_id(&resume, "Senior");
    let patch = VersionPatch {
        name: Some("Lead".into()),
        accent: Some(Accent::Custom("#112233".into())),
        density: Some(Density::Compact),
        fit_to_one_page: Some(true),
        job: Some(JobChange::Set(JobTarget {
            text: "post".into(),
            ignored_keywords: BTreeSet::new(),
        })),
        ..VersionPatch::default()
    };
    let changed = assert_inverts(Op::SetVersion {
        version: senior.clone(),
        patch,
    });
    let version = changed.version(&senior).unwrap();
    assert_eq!(version.name, "Lead");
    assert_eq!(
        version.design.page,
        resume.version(&senior).unwrap().design.page
    );
    let platform = version_id(&resume, "Platform · Stripe");
    assert_inverts(Op::SetVersion {
        version: platform,
        patch: VersionPatch {
            job: Some(JobChange::Clear),
            ..VersionPatch::default()
        },
    });
}

#[test]
fn set_version_rejects_unknown_versions_and_invalid_accents() {
    let resume = fixture();
    let senior = version_id(&resume, "Senior");
    assert_rejected(
        Op::SetVersion {
            version: new_id(),
            patch: VersionPatch::default(),
        },
        |e| matches!(e, OpError::UnknownVersion(_)),
    );
    let patch = VersionPatch {
        accent: Some(Accent::Custom("red".into())),
        ..VersionPatch::default()
    };
    assert_rejected(
        Op::SetVersion {
            version: senior,
            patch,
        },
        |e| matches!(e, OpError::InvalidValue(_)),
    );
}

#[test]
fn create_and_remove_version_are_inverses_of_each_other() {
    let resume = fixture();
    let mut version = Version::new(new_id(), "Fresh");
    version
        .excluded
        .insert(job(&resume, "Brightpath").id.clone());
    let changed = assert_inverts(Op::CreateVersion {
        version: version.clone(),
        index: 1,
    });
    assert_eq!(changed.versions[1].id, version.id);
    assert_inverts(Op::RemoveVersion {
        version: resume.versions[1].id.clone(),
    });
    assert_inverts(Op::RemoveVersion {
        version: resume.versions[0].id.clone(),
    });
}

#[test]
fn create_version_rejects_bad_index_duplicate_ids_and_dangling_references() {
    let resume = fixture();
    assert_rejected(
        Op::CreateVersion {
            version: Version::new(new_id(), "x"),
            index: 4,
        },
        |e| matches!(e, OpError::IndexOutOfRange { index: 4, len: 3 }),
    );
    assert_rejected(
        Op::CreateVersion {
            version: Version::new(resume.versions[0].id.clone(), "x"),
            index: 0,
        },
        |e| matches!(e, OpError::DuplicateId(_)),
    );
    let mut dangling = Version::new(new_id(), "x");
    dangling.excluded.insert(new_id());
    assert_rejected(
        Op::CreateVersion {
            version: dangling,
            index: 0,
        },
        |e| matches!(e, OpError::InvalidValue(_)),
    );
    let mut bad_override = Version::new(new_id(), "x");
    bad_override.overrides.insert(
        FieldRef::new(NodeId::header(), FieldKind::Prose),
        Text::of(&lang("en"), "x"),
    );
    assert_rejected(
        Op::CreateVersion {
            version: bad_override,
            index: 0,
        },
        |e| matches!(e, OpError::InvalidValue(_)),
    );
    assert_rejected(Op::RemoveVersion { version: new_id() }, |e| {
        matches!(e, OpError::UnknownVersion(_))
    });
}

#[test]
fn move_version_reorders_the_versions_and_the_inverse_restores_the_order() {
    let resume = fixture();
    let first = resume.versions[0].id.clone();
    let last = resume.versions[2].id.clone();
    let changed = assert_inverts(Op::MoveVersion {
        version: first.clone(),
        index: 2,
    });
    assert_eq!(changed.versions[2].id, first);
    assert_eq!(changed.versions[0].id, resume.versions[1].id);
    let changed = assert_inverts(Op::MoveVersion {
        version: last.clone(),
        index: 0,
    });
    assert_eq!(changed.versions[0].id, last);
}

#[test]
fn move_version_rejects_unknown_versions_and_indices_past_the_end() {
    let resume = fixture();
    assert_rejected(
        Op::MoveVersion {
            version: resume.versions[0].id.clone(),
            index: 3,
        },
        |e| matches!(e, OpError::IndexOutOfRange { index: 3, len: 2 }),
    );
    assert_rejected(
        Op::MoveVersion {
            version: new_id(),
            index: 0,
        },
        |e| matches!(e, OpError::UnknownVersion(_)),
    );
}

// Languages

#[test]
fn add_language_appends_or_inserts_and_the_inverse_removes_it() {
    let changed = assert_inverts(Op::AddLanguage {
        lang: lang("fr"),
        index: None,
    });
    assert_eq!(changed.languages.others, [lang("de"), lang("fr")]);
    let changed = assert_inverts(Op::AddLanguage {
        lang: lang("pt-BR"),
        index: Some(0),
    });
    assert_eq!(changed.languages.others[0], lang("pt-BR"));
}

#[test]
fn add_language_rejects_existing_languages_and_bad_index() {
    assert_rejected(
        Op::AddLanguage {
            lang: lang("de"),
            index: None,
        },
        |e| matches!(e, OpError::LanguageExists(_)),
    );
    assert_rejected(
        Op::AddLanguage {
            lang: lang("en"),
            index: None,
        },
        |e| matches!(e, OpError::LanguageExists(_)),
    );
    assert_rejected(
        Op::AddLanguage {
            lang: lang("fr"),
            index: Some(2),
        },
        |e| matches!(e, OpError::IndexOutOfRange { index: 2, len: 1 }),
    );
}

#[test]
fn remove_language_drops_its_texts_and_overrides_and_the_inverse_restores_everything() {
    let mut resume = fixture();
    let platform = version_id(&resume, "Platform · Stripe");
    let header = NodeId::header();
    let mut german = set_override(
        &platform,
        &header,
        FieldKind::Headline,
        Some("Plattform-Ingenieur"),
    );
    if let Op::SetText { lang: l, .. } = &mut german {
        *l = lang("de");
    }
    apply(&mut resume, german).unwrap();
    let before = resume.clone();
    let inverse = apply(&mut resume, Op::RemoveLanguage { lang: lang("de") }).unwrap();
    assert_eq!(resume.languages.others, Vec::<LangTag>::new());
    assert_eq!(resume.languages.exported.len(), 1);
    assert!(
        resume
            .texts()
            .iter()
            .all(|(_, t)| t.get_raw(&lang("de")).is_none())
    );
    assert!(
        resume
            .versions
            .iter()
            .flat_map(|v| v.overrides.values())
            .all(|t| t.get_raw(&lang("de")).is_none())
    );
    assert_eq!(validate(&resume), vec![]);
    apply(&mut resume, inverse).unwrap();
    assert_eq!(resume, before);
}

#[test]
fn remove_language_rejects_the_primary_and_unknown_languages() {
    assert_rejected(Op::RemoveLanguage { lang: lang("en") }, |e| {
        matches!(e, OpError::PrimaryLanguage(_))
    });
    assert_rejected(Op::RemoveLanguage { lang: lang("fr") }, |e| {
        matches!(e, OpError::UnknownLanguage(_))
    });
}

#[test]
fn set_primary_language_swaps_places_with_the_old_primary_and_the_inverse_swaps_back() {
    let changed = assert_inverts(Op::SetPrimaryLanguage { lang: lang("de") });
    assert_eq!(changed.languages.primary, lang("de"));
    assert_eq!(changed.languages.others, [lang("en")]);
    let mut resume = fixture();
    let original = resume.clone();
    let inverse = apply(&mut resume, Op::SetPrimaryLanguage { lang: lang("en") }).unwrap();
    assert_eq!(resume, original);
    apply(&mut resume, inverse).unwrap();
    assert_eq!(resume, original);
    assert_rejected(Op::SetPrimaryLanguage { lang: lang("fr") }, |e| {
        matches!(e, OpError::UnknownLanguage(_))
    });
}

// Sequence

#[test]
fn a_sequence_applies_all_ops_or_none() {
    let resume = fixture();
    let clinic = job(&resume, "Clinic Labs").id.clone();
    let ok = Op::Insert {
        parent: ParentRef::EntryBullets {
            entry: clinic.clone(),
        },
        index: 0,
        node: NodeData::Bullet(new_bullet("a")),
    };
    let bad = Op::Remove {
        node: NodeId::parse("aaaaaaaaaa").unwrap(),
    };
    assert_rejected(
        Op::Sequence {
            ops: vec![ok.clone(), bad],
        },
        |e| matches!(e, OpError::UnknownNode(_)),
    );
    assert_inverts(Op::Sequence {
        ops: vec![ok, set_text(&clinic, FieldKind::Title, "en", Some("x"))],
    });
}

#[test]
fn ops_survive_a_json_round_trip() {
    let resume = fixture();
    let clinic = job(&resume, "Clinic Labs").id.clone();
    let ops = vec![
        set_text(&clinic, FieldKind::Title, "en", Some("x")),
        Op::Insert {
            parent: ParentRef::EntryBullets {
                entry: clinic.clone(),
            },
            index: 0,
            node: NodeData::Bullet(new_bullet("a")),
        },
        Op::Move {
            node: clinic,
            parent: ParentRef::Sections,
            index: 0,
        },
        Op::SetVersion {
            version: resume.versions[0].id.clone(),
            patch: VersionPatch {
                name: Some("x".into()),
                ..VersionPatch::default()
            },
        },
        Op::SetValue {
            node: resume.id.clone(),
            value: NodeValue::ExportedLanguages(BTreeSet::new()),
        },
        Op::CreateVersion {
            version: resume.versions[1].clone(),
            index: 0,
        },
        Op::Sequence {
            ops: vec![Op::AddLanguage {
                lang: lang("fr"),
                index: None,
            }],
        },
    ];
    for op in ops {
        let json = serde_json::to_string(&op).unwrap();
        assert_eq!(serde_json::from_str::<Op>(&json).unwrap(), op, "{json}");
    }
}
