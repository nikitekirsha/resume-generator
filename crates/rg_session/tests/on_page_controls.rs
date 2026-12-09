//! What the on-page controls rely on: block geometry, duplicating, contacts and the views the
//! pickers read.

mod common;

use common::{content, env, job, lang, section_id};
use pretty_assertions::assert_eq;
use rg_model::{BodyKind, Contact, FieldKind, FieldRef, NodeId, SectionBody, SectionKind};
use rg_scene::{Point, SourceTarget, hit};
use rg_session::{
    BlockKind, ContactInput, ContactKind, FieldPicker, Intent, NewContact, NewContent, TagKind,
    TagSuggestion, TextTarget,
};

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
    assert_eq!(session.undo_label(), Some("Duplicate entry"));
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
fn a_text_with_line_breaks_takes_every_line_it_shows_blank_ones_included() {
    let env = env();
    let mut session = env.open_sample();
    let summary = section_id(session.resume(), SectionKind::Summary);
    let field = FieldRef::new(summary.clone(), FieldKind::Prose);
    let target = SourceTarget::Field {
        field: field.clone(),
    };
    let set = |session: &mut rg_session::Session, text: &str| {
        session
            .apply(Intent::SetText {
                field: field.clone(),
                value: text.to_owned(),
                target: TextTarget::Shared,
            })
            .unwrap();
    };
    set(&mut session, "One");
    let one_line = session.page_blocks().of(&summary).unwrap().rect;
    let text = "One\n\nThree\n";
    set(&mut session, text);
    let document = &session.page().document;
    let lines = hit::lines(document, &target);
    assert_eq!(lines.len(), 4, "a run for each of the four lines");
    let line_height = lines[1].1.y - lines[0].1.y;
    let caret = |offset: usize| {
        let position = hit::TextPosition {
            target: target.clone(),
            offset: u32::try_from(offset).unwrap(),
        };
        hit::caret(document, &position).unwrap().1.y
    };
    let near = |a: f32, b: f32| (a - b).abs() < 0.01;
    assert!(
        near(caret(4), lines[1].1.y),
        "after a break the caret is on the next line"
    );
    assert!(
        near(caret(text.len()), lines[3].1.y),
        "and on the blank last line"
    );
    let block = session.page_blocks().of(&summary).unwrap().rect;
    assert!(
        (block.height - one_line.height - 3. * line_height).abs() < 0.5,
        "the block reaches down to the last line: {block:?} {one_line:?}"
    );
}

#[test]
fn the_dates_of_an_entry_are_read_for_its_picker() {
    let env = env();
    let session = env.open_sample();
    let entry = job(session.resume(), "Clinic Labs").id.clone();
    assert_eq!(
        session.entry_dates(&entry).unwrap(),
        job(session.resume(), "Clinic Labs").dates
    );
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
                with_blank: true,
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
    session
        .apply(Intent::MoveBefore {
            node: last.clone(),
            before: Some(ids[1].clone()),
        })
        .unwrap();
    assert_eq!(session.undo_label(), Some("Move section"));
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
    let revision = session.document_revision();
    let again = session
        .apply(Intent::MoveBefore {
            node: last,
            before: None,
        })
        .unwrap();
    assert_eq!(again.document_revision, revision, "already at the end");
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
fn skills_languages_keywords_and_items_in_a_row_open_a_picker_and_tab_skips_them() {
    let env = env();
    let session = env.open_sample();
    let resume = session.resume().clone();
    let picker_of = |field: FieldRef| session.field_picker(&field);
    for section in &resume.sections {
        match &section.body {
            SectionBody::SkillGroups(groups) => {
                let group = &groups[0];
                let tags = Some(FieldPicker::Tags {
                    owner: group.id.clone(),
                });
                assert_eq!(
                    picker_of(FieldRef::new(group.id.clone(), FieldKind::GroupLabel)),
                    tags
                );
                let skill = group.skills[0].id.clone();
                assert_eq!(picker_of(FieldRef::new(skill, FieldKind::Skill)), tags);
            }
            SectionBody::Languages(items) => {
                let item = items[0].id.clone();
                let language = Some(FieldPicker::Language { item: item.clone() });
                assert_eq!(
                    picker_of(FieldRef::new(item.clone(), FieldKind::Language)),
                    language
                );
                assert_eq!(picker_of(FieldRef::new(item, FieldKind::Level)), language);
            }
            _ => {}
        }
    }
    let project = job(&resume, "Northwind Logistics").clone();
    let mut session = session;
    let keyword = session
        .apply(Intent::Insert {
            content: NewContent::Keyword {
                entry: project.id.clone(),
                text: "dbt".to_owned(),
            },
            index: None,
        })
        .unwrap()
        .created[0]
        .clone();
    let picker_of = |field: FieldRef| session.field_picker(&field);
    assert_eq!(
        picker_of(FieldRef::new(keyword, FieldKind::Keyword)),
        Some(FieldPicker::Tags {
            owner: project.id.clone()
        })
    );
    assert_eq!(
        picker_of(FieldRef::new(project.id.clone(), FieldKind::Title)),
        None,
        "a title is typed on the page"
    );
    let order = session.field_order();
    assert!(order.iter().all(|field| !matches!(
        field.field,
        FieldKind::Skill
            | FieldKind::GroupLabel
            | FieldKind::Keyword
            | FieldKind::Language
            | FieldKind::Level
    )));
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
fn own_text_is_marked_where_the_page_shows_it_and_goes_back_to_shared_as_its_own_step() {
    let env = env();
    let mut session = env.open_sample();
    let bullet = job(session.resume(), "Clinic Labs").bullets[0].id.clone();
    let field = FieldRef::new(bullet.clone(), FieldKind::Bullet);
    session
        .apply(Intent::SetText {
            field: field.clone(),
            value: "Rewritten".into(),
            target: rg_session::TextTarget::OwnToVersion,
        })
        .unwrap();
    let block = session
        .page_blocks()
        .of(&bullet)
        .cloned()
        .expect("a bullet block");
    let mark = session
        .own_text_marks()
        .into_iter()
        .find(|mark| mark.field == field)
        .expect("a mark for the bullet");
    assert_eq!(mark.page, block.page);
    assert!(mark.rect.y >= block.rect.y - 0.01 && mark.rect.bottom() <= block.rect.bottom() + 0.01);

    assert!(session.back_to_shared(&field).unwrap().is_some());
    assert!(!session.own_fields().contains(&field));
    assert_eq!(session.back_to_shared(&field).unwrap(), None);
    session.undo().unwrap();
    assert!(
        session.own_fields().contains(&field),
        "the own text comes back"
    );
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

#[test]
fn the_block_under_the_pointer_is_the_innermost_and_the_toolbar_acts_on_its_entry() {
    let env = env();
    let mut session = env.open_sample();
    let clinic = job(session.resume(), "Clinic Labs").clone();
    let blocks = session.page_blocks();
    let bullet = blocks.of(&clinic.bullets[0].id).unwrap().clone();
    let middle = Point::new(bullet.rect.x + 10., bullet.rect.y + bullet.rect.height / 2.);
    assert_eq!(
        blocks.at(bullet.page, middle, 48.).unwrap().node,
        bullet.node
    );
    let in_the_margin = Point::new(bullet.rect.x - 40., middle.y);
    assert_eq!(
        blocks.at(bullet.page, in_the_margin, 48.).unwrap().node,
        bullet.node,
        "the handle's room counts"
    );
    assert!(blocks.at(bullet.page, in_the_margin, 20.).is_none());
    let entry = blocks.target_of(&bullet).unwrap();
    assert_eq!(entry.node, clinic.id);
    assert!(blocks.surrounds(entry, &bullet));
    let section = blocks.of(&entry.section).unwrap();
    assert!(blocks.surrounds(section, entry));
    assert!(!blocks.surrounds(&bullet, entry));
    let contacts = blocks
        .blocks
        .iter()
        .find(|block| block.kind == BlockKind::Contacts)
        .unwrap();
    assert!(blocks.target_of(contacts).is_none(), "no toolbar");
}

#[test]
fn a_dragged_bullet_lands_in_front_of_the_first_sibling_below_the_pointer() {
    let env = env();
    let mut session = env.open_sample();
    let clinic = job(session.resume(), "Clinic Labs").clone();
    assert!(clinic.bullets.len() >= 2);
    let blocks = session.page_blocks();
    let first = blocks.of(&clinic.bullets[0].id).unwrap().clone();
    let siblings: Vec<NodeId> = blocks
        .siblings(&first)
        .iter()
        .map(|block| block.node.clone())
        .collect();
    let bullets: Vec<NodeId> = clinic.bullets.iter().map(|b| b.id.clone()).collect();
    assert_eq!(siblings, bullets, "the bullets of its entry only");

    let last = blocks.of(bullets.last().unwrap()).unwrap();
    let place = blocks
        .drop_place(&first, first.page, last.rect.y + last.rect.height * 0.75)
        .unwrap();
    assert_eq!(
        place.before, None,
        "below the middle of the last one: the end"
    );
    assert!((place.line.y - last.rect.bottom()).abs() < 0.01);
    let place = blocks
        .drop_place(&first, first.page, last.rect.y + 1.)
        .unwrap();
    assert_eq!(place.before.as_ref(), bullets.last());
    assert!((place.line.y - last.rect.y).abs() < 0.01);
}

#[test]
fn adding_to_a_section_adds_what_it_holds_below_the_given_node() {
    let env = env();
    let mut session = env.open_sample();
    let experience = section_id(session.resume(), SectionKind::Experience);
    let clinic = job(session.resume(), "Clinic Labs").id.clone();
    let change = session.add_to_section(&experience, Some(&clinic)).unwrap();
    let SectionBody::Entries(entries) = &session
        .resume()
        .sections
        .iter()
        .find(|s| s.id == experience)
        .unwrap()
        .body
    else {
        panic!("entries")
    };
    let at = entries.iter().position(|e| e.id == clinic).unwrap();
    assert_eq!(entries[at + 1].id, change.created[0]);

    let skills = section_id(session.resume(), SectionKind::Skills);
    let change = session.add_to_section(&skills, None).unwrap();
    assert!(session.tag_line(&change.created[0]).is_some(), "a group");
    let summary = section_id(session.resume(), SectionKind::Summary);
    assert!(session.add_to_section(&summary, None).is_err());
}

#[test]
fn a_tag_is_added_once_and_suggestions_leave_out_the_tags_of_the_line() {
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
    let line = session.tag_line(&groups[0].id).unwrap();
    let count = line.tags.len();
    let change = session.add_tag(&line, " Kubernetes ").unwrap().unwrap();
    let line = session.tag_line(&change.created[0]).unwrap();
    assert_eq!(line.tags.len(), count + 1);
    assert_eq!(line.tags[count].text, "Kubernetes");
    assert!(session.add_tag(&line, "kubernetes").unwrap().is_none());

    let suggestions = line.suggestions("kube", 5, true);
    assert!(
        suggestions
            .iter()
            .all(|s| !s.text().eq_ignore_ascii_case("Kubernetes")),
        "{suggestions:?}"
    );
    assert_eq!(
        suggestions.last(),
        Some(&TagSuggestion::New("kube".to_owned()))
    );
    assert_eq!(
        line.suggestions("pyt", 5, false),
        [TagSuggestion::New("pyt".to_owned())]
    );
    assert_eq!(line.suggestions("  ", 5, true), []);
}

#[test]
fn a_contact_is_added_changed_and_turned_into_another_kind_from_what_was_typed() {
    let env = env();
    let mut session = env.open_sample();
    let count = session.resume().contacts.len();
    let phone = ContactInput {
        kind: ContactKind::Phone,
        value: "0151 23456789".to_owned(),
        region: Some("DE".to_owned()),
    };
    let change = session.save_contact(None, &phone).unwrap().unwrap();
    let id = change.created[0].clone();
    assert_eq!(session.resume().contacts.len(), count + 1);
    assert!(matches!(
        session.contact(&id),
        Some(Contact::Phone { number, .. }) if number == "+4915123456789"
    ));

    let half = ContactInput {
        value: "0151 2".to_owned(),
        ..phone.clone()
    };
    assert!(session.save_contact(Some(&id), &half).unwrap().is_none());

    let email = ContactInput {
        kind: ContactKind::Email,
        value: "alex@example.com".to_owned(),
        region: None,
    };
    let change = session.save_contact(Some(&id), &email).unwrap().unwrap();
    let replaced = change.created[0].clone();
    assert_eq!(session.resume().contacts.len(), count + 1);
    assert!(matches!(
        session.contact(&replaced),
        Some(Contact::Email { address, .. }) if address == "alex@example.com"
    ));
}

#[test]
fn text_typed_as_a_contact_is_added_in_the_open_language_and_any_text_is_kept() {
    let env = env();
    let mut session = env.open_sample();
    let note = ContactInput {
        kind: ContactKind::Text,
        value: " Tbilisi, Georgia · open to relocation ".to_owned(),
        region: None,
    };
    assert!(note.is_valid() && note.problem().is_none());
    let change = session.save_contact(None, &note).unwrap().unwrap();
    let id = change.created[0].clone();
    let lang = session.resume().languages.primary.clone();
    assert!(matches!(
        session.contact(&id),
        Some(Contact::Location { text, .. })
            if text.get(&lang) == Some("Tbilisi, Georgia · open to relocation")
    ));
    assert!(
        ContactInput::of(&session.contact(&id).unwrap()).is_none(),
        "the text is edited on the page, not in the popover"
    );
}

#[test]
fn a_bullet_added_below_another_comes_right_after_it_and_is_edited_in_its_text() {
    let env = env();
    let mut session = env.open_sample();
    let clinic = job(session.resume(), "Clinic Labs").clone();
    let change = session.add_bullet_below(&clinic.bullets[0].id).unwrap();
    let bullets = &job(session.resume(), "Clinic Labs").bullets;
    assert_eq!(bullets.len(), clinic.bullets.len() + 1);
    assert_eq!(bullets[1].id, change.created[0]);
    assert_eq!(
        session.first_field(&change.created[0]),
        Some(FieldRef::new(change.created[0].clone(), FieldKind::Bullet))
    );
    assert!(session.add_bullet_below(&clinic.id).is_err());
}

#[test]
fn a_block_is_named_by_its_title_and_organization() {
    let env = env();
    let mut session = env.open_sample();
    let clinic = job(session.resume(), "Clinic Labs").clone();
    let name = session.block_name(&clinic.id);
    assert!(name.ends_with(" · Clinic Labs"), "{name}");
    let skills = section_id(session.resume(), SectionKind::Skills);
    assert_ne!(session.block_name(&skills), "");
}

#[test]
fn a_phone_is_read_in_its_own_country_else_the_resume_language_country_else_the_settings_region() {
    let env = env();
    let session = env.open_sample();
    let phone = session
        .resume()
        .contacts
        .iter()
        .find(|c| matches!(c, Contact::Phone { .. }))
        .unwrap()
        .id()
        .clone();
    assert_eq!(session.phone_region(Some(&phone), "GE"), "DE");
    assert_eq!(
        session.phone_region(None, "GE"),
        "GE",
        "English belongs to no single country"
    );
    let russian = env.workspace.create_blank("Резюме", &lang("ru")).unwrap();
    let session = env.workspace.open_session(&russian).unwrap();
    assert_eq!(session.phone_region(None, "GE"), "RU");
}
