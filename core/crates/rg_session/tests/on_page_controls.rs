//! What the on-page controls rely on: block geometry, duplicating, contacts and the views the
//! pickers read.

mod common;

use common::{content, env, job, lang, section_id};
use pretty_assertions::assert_eq;
use rg_model::{BodyKind, Contact, NodeId, SectionBody, SectionKind};
use rg_session::{BlockKind, Intent, NewContact, NewContent, TagKind};

#[test]
fn the_blocks_of_the_page_are_the_sections_entries_and_bullets_across_the_column() {
    let env = env();
    let mut session = env.open_sample();
    let experience = section_id(session.resume(), SectionKind::Experience);
    let clinic = job(session.resume(), "Clinic Labs").clone();
    let blocks = session.page_blocks();
    let find = |node: &NodeId| {
        blocks
            .blocks
            .iter()
            .find(|block| &block.node == node)
            .unwrap_or_else(|| panic!("no block for {node}"))
    };
    let section = find(&experience);
    assert_eq!(section.kind, BlockKind::Section);
    assert_eq!(section.body, Some(BodyKind::Entries));
    let entry = find(&clinic.id);
    assert_eq!(entry.kind, BlockKind::Entry);
    assert_eq!(entry.section, experience);
    let bullet = find(&clinic.bullets[0].id);
    assert_eq!(bullet.kind, BlockKind::Bullet);
    assert!(section.rect.y < entry.rect.y && entry.rect.y < bullet.rect.y);
    assert!(entry.rect.bottom() <= section.rect.bottom());
    assert!(bullet.rect.bottom() <= entry.rect.bottom() + 0.01);
    let (left, right) = blocks.columns[0];
    assert!(left > 0.0 && right > left);
    assert_eq!((entry.rect.x, entry.rect.right()), (left, right));
    assert!(
        blocks
            .blocks
            .iter()
            .any(|block| block.kind == BlockKind::Contacts),
        "the contact line is a block too"
    );
}

#[test]
fn duplicating_an_entry_copies_it_below_in_the_open_version_in_one_undo_step() {
    let env = env();
    let mut session = env.open_sample();
    let original = job(session.resume(), "Clinic Labs").clone();
    let before = content(session.resume());
    let change = session
        .apply(Intent::Duplicate {
            node: original.id.clone(),
        })
        .unwrap();
    assert_eq!(change.label.as_deref(), Some("Duplicate entry"));
    let [copy_id] = change.created.as_slice() else {
        panic!("{:?}", change.created);
    };
    let section = section_id(session.resume(), SectionKind::Experience);
    let SectionBody::Entries(entries) = &session
        .resume()
        .sections
        .iter()
        .find(|s| s.id == section)
        .unwrap()
        .body
    else {
        panic!("entries")
    };
    let at = entries.iter().position(|e| e.id == original.id).unwrap();
    let copy = &entries[at + 1];
    assert_eq!(&copy.id, copy_id);
    assert_eq!(copy.title, original.title);
    assert_eq!(copy.dates, original.dates);
    assert_eq!(copy.bullets.len(), original.bullets.len());
    assert_ne!(copy.bullets[0].id, original.bullets[0].id);
    let other = session
        .resume()
        .versions
        .iter()
        .find(|v| v.name != "Senior")
        .unwrap();
    assert!(
        other.excluded.contains(copy_id),
        "other versions do not show it"
    );
    session.undo().unwrap();
    assert_eq!(content(session.resume()), before);
}

#[test]
fn a_contact_turns_into_another_kind_at_the_same_place() {
    let env = env();
    let mut session = env.open_sample();
    let phone = session
        .resume()
        .contacts
        .iter()
        .position(|c| matches!(c, Contact::Phone { .. }))
        .unwrap();
    let id = session.resume().contacts[phone].id().clone();
    session
        .apply(Intent::ReplaceContact {
            contact: id.clone(),
            with: NewContact::Email("a@b.example".into()),
        })
        .unwrap();
    assert!(matches!(
        &session.resume().contacts[phone],
        Contact::Email { address, .. } if address == "a@b.example"
    ));
    assert!(session.contact(&id).is_none());
    session.undo().unwrap();
    assert!(matches!(
        &session.resume().contacts[phone],
        Contact::Phone { .. }
    ));
}

#[test]
fn the_dates_view_carries_the_stored_dates_and_the_drafts() {
    let env = env();
    let mut session = env.open_sample();
    let entry = job(session.resume(), "Clinic Labs").id.clone();
    session
        .apply(Intent::SetDate {
            entry: entry.clone(),
            field: rg_session::DateField::End,
            text: "mar 2x".into(),
        })
        .unwrap();
    let view = session.entry_dates(&entry).unwrap();
    assert_eq!(view.dates, job(session.resume(), "Clinic Labs").dates);
    assert_eq!(view.drafts.len(), 1);
    assert_eq!(view.drafts[0].text, "mar 2x");
    assert!(session.entry_dates(&NodeId::header()).is_err());
}

#[test]
fn a_line_of_tags_is_found_from_any_of_its_tags() {
    let env = env();
    let session = env.open_sample();
    let skills = section_id(session.resume(), SectionKind::Skills);
    let SectionBody::SkillGroups(groups) = &session
        .resume()
        .sections
        .iter()
        .find(|s| s.id == skills)
        .unwrap()
        .body
    else {
        panic!("skill groups")
    };
    let group = &groups[0];
    let line = session.tag_line(&group.skills[1].id).unwrap();
    assert_eq!(line.owner, group.id);
    assert_eq!(line.kind, TagKind::Skills);
    assert_eq!(line.tags.len(), group.skills.len());
    assert_eq!(line.tags[1].id, group.skills[1].id);
    assert_eq!(line.label.as_deref(), group.label.get(&lang("en")));
    assert_eq!(session.tag_line(&group.id).unwrap().owner, group.id);
}

#[test]
fn a_new_section_is_added_to_the_open_version_only_and_has_settings() {
    let env = env();
    let mut session = env.open_sample();
    let change = session
        .apply(Intent::Insert {
            content: NewContent::Section {
                kind: SectionKind::ItemList,
            },
            index: None,
        })
        .unwrap();
    let section = change.created[0].clone();
    let info = session.section_info(&section).unwrap();
    assert_eq!(info.kind, SectionKind::ItemList);
    assert_eq!(info.body, BodyKind::Items);
    assert!(
        session
            .resume()
            .versions
            .iter()
            .any(|v| v.excluded.contains(&section))
    );
}

#[test]
fn a_block_dropped_before_another_lands_in_front_of_it_even_past_hidden_nodes() {
    let env = env();
    let mut session = env.open_sample();
    let ids: Vec<NodeId> = session
        .resume()
        .sections
        .iter()
        .map(|s| s.id.clone())
        .collect();
    let last = ids.last().unwrap().clone();
    let change = session
        .apply(Intent::MoveBefore {
            node: last.clone(),
            before: Some(ids[1].clone()),
        })
        .unwrap();
    assert_eq!(change.label.as_deref(), Some("Move section"));
    let now: Vec<NodeId> = session
        .resume()
        .sections
        .iter()
        .map(|s| s.id.clone())
        .collect();
    assert_eq!(now[1], last);
    assert_eq!(now.len(), ids.len());
    session
        .apply(Intent::MoveBefore {
            node: last.clone(),
            before: None,
        })
        .unwrap();
    assert_eq!(session.resume().sections.last().unwrap().id, last);
    let again = session
        .apply(Intent::MoveBefore {
            node: last,
            before: None,
        })
        .unwrap();
    assert!(!again.document_changed, "already at the end");
    assert!(
        session
            .apply(Intent::MoveBefore {
                node: ids[0].clone(),
                before: Some(job(session.resume(), "Clinic Labs").id.clone()),
            })
            .is_err()
    );
}

mod placeholders {
    use super::*;
    use rg_model::{FieldKind, FieldRef};
    use rg_scene::SourceTarget;
    use rg_scene::hit::{TextPosition, caret, runs_of};

    fn has_empty_run(session: &mut rg_session::Session, field: &FieldRef) -> bool {
        let target = SourceTarget::Field {
            field: field.clone(),
        };
        let document = session.page().document.clone();
        runs_of(&document, &target).any(|(_, run)| run.text.is_empty())
            && caret(
                &document,
                &TextPosition {
                    target: target.clone(),
                    offset: 0,
                },
            )
            .is_some()
    }

    #[test]
    fn an_empty_skill_keyword_and_item_keep_a_place_for_the_caret_while_edited() {
        let env = env();
        let mut session = env.open_sample();
        let skills = section_id(session.resume(), SectionKind::Skills);
        let SectionBody::SkillGroups(groups) = &session
            .resume()
            .sections
            .iter()
            .find(|s| s.id == skills)
            .unwrap()
            .body
        else {
            panic!("skill groups")
        };
        let group = groups[0].id.clone();
        let change = session
            .apply(Intent::Insert {
                content: NewContent::Skill {
                    group,
                    name: String::new(),
                },
                index: None,
            })
            .unwrap();
        let field = FieldRef::new(change.created[0].clone(), FieldKind::Skill);
        assert!(!has_empty_run(&mut session, &field), "nothing while idle");
        session.set_editing(Some(field.clone()));
        assert!(has_empty_run(&mut session, &field), "an empty skill");

        let entry = job(session.resume(), "Clinic Labs").id.clone();
        let change = session
            .apply(Intent::Insert {
                content: NewContent::Keyword {
                    entry,
                    text: String::new(),
                },
                index: None,
            })
            .unwrap();
        let keyword = FieldRef::new(change.created[0].clone(), FieldKind::Keyword);
        session.set_editing(Some(keyword.clone()));
        assert!(has_empty_run(&mut session, &keyword), "an empty keyword");
    }

    #[test]
    fn an_empty_title_beside_its_organization_keeps_a_place_for_the_caret() {
        let env = env();
        let mut session = env.open_sample();
        let entry = job(session.resume(), "Clinic Labs").id.clone();
        let title = FieldRef::new(entry, FieldKind::Title);
        session
            .apply(Intent::SetText {
                field: title.clone(),
                value: String::new(),
                target: rg_session::TextTarget::Shared,
            })
            .unwrap();
        session.set_editing(Some(title.clone()));
        assert!(has_empty_run(&mut session, &title));
    }
}

#[test]
fn tab_visits_every_text_field_in_reading_order_including_empty_ones() {
    let env = env();
    let mut session = env.open_sample();
    let entry = job(session.resume(), "Clinic Labs").clone();
    session
        .apply(Intent::SetText {
            field: rg_model::FieldRef::new(entry.id.clone(), rg_model::FieldKind::Place),
            value: String::new(),
            target: rg_session::TextTarget::Shared,
        })
        .unwrap();
    let order: Vec<String> = session
        .field_order()
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(order[0], "header.name");
    let at = |field: String| order.iter().position(|f| *f == field).unwrap();
    let title = at(format!("{}.title", entry.id));
    assert_eq!(at(format!("{}.organization", entry.id)), title + 1);
    assert_eq!(
        at(format!("{}.place", entry.id)),
        title + 2,
        "the emptied place is still visited"
    );
    assert_eq!(at(format!("{}.bullet", entry.bullets[0].id)), title + 4);
    assert!(order.iter().all(|f| !f.ends_with(".section_title")));
}

#[test]
fn the_fields_the_open_version_rewrote_are_listed_as_own() {
    let env = env();
    let mut session = env.open_sample();
    let before = session.own_fields();
    let bullet = job(session.resume(), "Clinic Labs").bullets[0].id.clone();
    let field = rg_model::FieldRef::new(bullet, rg_model::FieldKind::Bullet);
    session
        .apply(Intent::SetText {
            field: field.clone(),
            value: "Rewritten".into(),
            target: rg_session::TextTarget::OwnToVersion,
        })
        .unwrap();
    assert_eq!(session.own_fields().len(), before.len() + 1);
    assert!(session.own_fields().contains(&field));
    session
        .apply(Intent::SetText {
            field: field.clone(),
            value: String::new(),
            target: rg_session::TextTarget::OwnToVersion,
        })
        .unwrap();
    assert!(!session.own_fields().contains(&field));
}

#[test]
fn the_editors_page_hints_at_empty_fields_but_the_exports_and_the_status_do_not() {
    let env = env();
    let mut session = env.open_sample();
    session.set_placeholders(true);
    let name = rg_model::FieldRef::new(NodeId::header(), rg_model::FieldKind::Name);
    session
        .apply(Intent::SetText {
            field: name,
            value: String::new(),
            target: rg_session::TextTarget::Shared,
        })
        .unwrap();
    let hinted = |document: &rg_scene::Document| {
        document
            .pages
            .iter()
            .flat_map(|page| &page.items)
            .any(|item| {
                matches!(item, rg_scene::Item::Text(run)
                if run.source.as_ref().is_some_and(|source| source.placeholder))
            })
    };
    assert!(hinted(&session.page().document));
    assert!(!hinted(&session.exported_page().document));
    assert!(!session.plain_text().contains("Your name"));
}
