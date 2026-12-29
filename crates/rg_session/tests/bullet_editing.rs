//! The keys of the page editor as intents: Return, Backspace on an empty bullet, move, paste.

mod common;

use common::{content, env, job, lang};
use pretty_assertions::assert_eq;
use rg_model::{FieldKind, FieldRef, NodeId, StyledText};
use rg_scene::hit::{TextPosition, caret, hit_test};
use rg_scene::{Point, SourceTarget};
use rg_session::{BulletEnd, BulletPlacement, Intent, Session, TextTarget};

fn bullet_texts(session: &Session, organization: &str) -> Vec<String> {
    job(session.resume(), organization)
        .bullets
        .iter()
        .map(|b| b.text.get(&lang("en")).unwrap_or("").to_owned())
        .collect()
}

fn bullet(session: &Session, organization: &str, index: usize) -> NodeId {
    job(session.resume(), organization).bullets[index]
        .id
        .clone()
}

#[test]
fn return_at_the_end_adds_a_blank_bullet_below_and_reports_it() {
    let env = env();
    let mut session = env.open_sample();
    let first = bullet(&session, "Clinic Labs", 0);
    let before = bullet_texts(&session, "Clinic Labs");
    let change = session
        .apply(Intent::InsertBullet {
            anchor: first,
            placement: BulletPlacement::After,
            text: "".into(),
        })
        .unwrap();
    assert_eq!(session.undo_label(), Some("Add bullet"));
    let after = bullet_texts(&session, "Clinic Labs");
    assert_eq!(after.len(), before.len() + 1);
    assert_eq!(after[1], "");
    assert_eq!(after[0], before[0]);
    assert_eq!(
        change.created,
        vec![bullet(&session, "Clinic Labs", 1)],
        "the editor moves the caret to the created bullet"
    );
}

#[test]
fn return_at_the_start_of_a_bullet_with_text_adds_a_blank_one_above() {
    let env = env();
    let mut session = env.open_sample();
    let first = bullet(&session, "Clinic Labs", 0);
    let before = bullet_texts(&session, "Clinic Labs");
    session
        .apply(Intent::InsertBullet {
            anchor: first.clone(),
            placement: BulletPlacement::Before,
            text: "".into(),
        })
        .unwrap();
    let after = bullet_texts(&session, "Clinic Labs");
    assert_eq!(after[0], "");
    assert_eq!(after[1], before[0]);
    assert_eq!(bullet(&session, "Clinic Labs", 1), first);
}

#[test]
fn return_in_the_middle_splits_the_bullet_in_one_undo_step() {
    let env = env();
    let mut session = env.open_sample();
    let original = content(session.resume());
    let first = bullet(&session, "Clinic Labs", 0);
    session
        .apply(Intent::SplitBullet {
            bullet: first,
            before: "Built a streaming".into(),
            after: "ingest".into(),
            target: TextTarget::Shared,
        })
        .unwrap();
    let texts = bullet_texts(&session, "Clinic Labs");
    assert_eq!(&texts[..2], ["Built a streaming", "ingest"]);
    assert_eq!(session.undo_label(), Some("New bullet"));
    session.undo().unwrap();
    assert_eq!(content(session.resume()), original);
}

#[test]
fn pasting_lines_splits_the_text_around_the_caret_over_several_bullets() {
    let env = env();
    let mut session = env.open_sample();
    let original = content(session.resume());
    let first = bullet(&session, "Clinic Labs", 0);
    let change = session
        .apply(Intent::PasteIntoBullet {
            bullet: first,
            before: "Start ".into(),
            pasted: "one\r\n\u{2022} two\n\nthree".to_owned(),
            after: " end".into(),
            target: TextTarget::Shared,
        })
        .unwrap();
    assert_eq!(session.undo_label(), Some("Paste lines"));
    assert_eq!(change.created.len(), 2);
    let texts = bullet_texts(&session, "Clinic Labs");
    assert_eq!(&texts[..3], ["Start one", "two", "three end"]);
    assert_eq!(session.undo_label(), Some("Paste lines"));
    session.undo().unwrap();
    assert_eq!(content(session.resume()), original);
}

#[test]
fn pasting_one_line_only_changes_the_text_of_the_bullet() {
    let env = env();
    let mut session = env.open_sample();
    let count = bullet_texts(&session, "Clinic Labs").len();
    let first = bullet(&session, "Clinic Labs", 0);
    let change = session
        .apply(Intent::PasteIntoBullet {
            bullet: first,
            before: "A ".into(),
            pasted: "  b ".to_owned(),
            after: " c".into(),
            target: TextTarget::Shared,
        })
        .unwrap();
    assert_eq!(session.undo_label(), Some("Paste"));
    assert_eq!(change.created.len(), 0);
    let texts = bullet_texts(&session, "Clinic Labs");
    assert_eq!(texts.len(), count);
    assert_eq!(texts[0], "A b c");
}

#[test]
fn an_intent_for_a_bullet_refuses_a_node_that_is_not_one() {
    let env = env();
    let mut session = env.open_sample();
    let entry = job(session.resume(), "Clinic Labs").id.clone();
    let refused = session.apply(Intent::InsertBullet {
        anchor: entry,
        placement: BulletPlacement::After,
        text: "".into(),
    });
    assert!(refused.is_err());
    assert!(!session.can_undo());
}

#[test]
fn moving_a_bullet_steps_over_the_bullets_the_open_version_hides() {
    let env = env();
    let mut session = env.open_sample();
    let ids: Vec<NodeId> = job(session.resume(), "Northwind Logistics")
        .bullets
        .iter()
        .map(|b| b.id.clone())
        .collect();
    assert!(ids.len() >= 3);
    session
        .apply(Intent::SetIncluded {
            node: ids[1].clone(),
            included: false,
        })
        .unwrap();
    session
        .apply(Intent::MoveUp {
            node: ids[2].clone(),
        })
        .unwrap();
    let order: Vec<NodeId> = job(session.resume(), "Northwind Logistics")
        .bullets
        .iter()
        .map(|b| b.id.clone())
        .collect();
    assert_eq!(order[0], ids[2], "it passed the visible bullet at the top");
    assert_eq!(order[1], ids[0]);
    assert_eq!(order[2], ids[1]);
}

#[test]
fn the_editable_field_knows_its_text_its_owner_and_the_bullets_around_it() {
    let env = env();
    let mut session = env.open_sample();
    let first = bullet(&session, "Clinic Labs", 0);
    let second = bullet(&session, "Clinic Labs", 1);
    let field = FieldRef::new(first.clone(), FieldKind::Bullet);
    let editable = session.editable_field(&field).unwrap();
    assert_eq!(
        editable.text.as_str(),
        bullet_texts(&session, "Clinic Labs")[0]
    );
    assert!(!editable.own && !editable.multiline);
    assert_eq!(
        (editable.previous_bullet, editable.next_bullet),
        (None, Some(second))
    );

    session
        .apply(Intent::SetText {
            field: field.clone(),
            value: "Only in Senior".into(),
            target: TextTarget::OwnToVersion,
        })
        .unwrap();
    let own = session.editable_field(&field).unwrap();
    assert!(own.own);
    assert_eq!(own.text, "Only in Senior");
}

#[test]
fn a_section_without_a_title_is_edited_from_the_default_title_it_shows() {
    let env = env();
    let mut session = env.open_sample();
    let section = session.resume().sections[0].id.clone();
    let field = FieldRef::new(section, FieldKind::SectionTitle);
    session
        .apply(Intent::SetText {
            field: field.clone(),
            value: "".into(),
            target: TextTarget::Shared,
        })
        .unwrap();
    let editable = session.editable_field(&field).unwrap();
    assert!(editable.generated);
    assert_ne!(editable.text, "");
}

#[test]
fn the_field_being_edited_keeps_its_place_on_the_page_while_it_is_empty() {
    let env = env();
    let mut session = env.open_sample();
    let first = bullet(&session, "Clinic Labs", 0);
    let field = FieldRef::new(first, FieldKind::Bullet);
    session
        .apply(Intent::SetText {
            field: field.clone(),
            value: "".into(),
            target: TextTarget::Shared,
        })
        .unwrap();
    let target = SourceTarget::Field {
        field: field.clone(),
    };
    let position = TextPosition { target, offset: 0 };
    assert!(caret(&session.page().document, &position).is_none());

    session.set_editing(Some(field.clone()));
    let (page, rect) = caret(&session.page().document, &position).expect("a caret rectangle");
    let hit = hit_test(
        &session.page().document,
        page,
        Point::new(rect.x + 1.0, rect.y + rect.height / 2.0),
    );
    assert_eq!(hit.map(|h| h.offset), Some(0));

    session.set_editing(None);
    assert!(caret(&session.page().document, &position).is_none());
}

#[test]
fn prose_and_descriptions_allow_line_breaks_and_titles_do_not() {
    let env = env();
    let mut session = env.open_sample();
    let summary = session
        .resume()
        .sections
        .iter()
        .find(|s| matches!(s.body, rg_model::SectionBody::Prose(_)))
        .expect("a prose section")
        .id
        .clone();
    let prose = session
        .editable_field(&FieldRef::new(summary, FieldKind::Prose))
        .unwrap();
    assert!(prose.multiline);
    let title = FieldRef::new(
        job(session.resume(), "Clinic Labs").id.clone(),
        FieldKind::Title,
    );
    assert!(!session.editable_field(&title).unwrap().multiline);
}

#[test]
fn return_in_a_bullet_goes_on_in_the_bullet_it_leads_to() {
    let env = env();
    let mut session = env.open_sample();
    let first = bullet(&session, "Clinic Labs", 0);
    let text = StyledText::from(bullet_texts(&session, "Clinic Labs")[0].as_str());

    let next = session
        .return_in_bullet(&first, &text, text.len()..text.len(), TextTarget::Shared)
        .unwrap();
    assert_eq!(
        next,
        bullet(&session, "Clinic Labs", 1),
        "the blank bullet below"
    );
    assert_eq!(bullet_texts(&session, "Clinic Labs")[1], "");

    let stays = session
        .return_in_bullet(&first, &text, 0..0, TextTarget::Shared)
        .unwrap();
    assert_eq!(stays, first, "a blank bullet above, the caret stays");
    assert_eq!(bullet_texts(&session, "Clinic Labs")[0], "");

    let split = session
        .return_in_bullet(&first, &text, 5..8, TextTarget::Shared)
        .unwrap();
    let texts = bullet_texts(&session, "Clinic Labs");
    assert_eq!(texts[1], text[..5]);
    assert_eq!(texts[2], text[8..], "the selection is dropped");
    assert_eq!(split, bullet(&session, "Clinic Labs", 2));
}

#[test]
fn backspace_in_an_empty_bullet_goes_to_the_bullet_above_else_below() {
    let env = env();
    let mut session = env.open_sample();
    let first = bullet(&session, "Clinic Labs", 0);
    let second = bullet(&session, "Clinic Labs", 1);
    assert_eq!(
        session.remove_empty_bullet(&second).unwrap(),
        Some((first.clone(), BulletEnd::End))
    );
    session
        .apply(Intent::InsertBullet {
            anchor: first.clone(),
            placement: BulletPlacement::After,
            text: "".into(),
        })
        .unwrap();
    let below = bullet(&session, "Clinic Labs", 1);
    let count = bullet_texts(&session, "Clinic Labs").len();
    assert_eq!(
        session.remove_empty_bullet(&first).unwrap(),
        Some((below.clone(), BulletEnd::Start)),
        "the first bullet hands the caret to the one below"
    );
    assert_eq!(bullet_texts(&session, "Clinic Labs").len(), count - 1);
    while bullet_texts(&session, "Clinic Labs").len() > 1 {
        let last = bullet(&session, "Clinic Labs", 1);
        session.remove_empty_bullet(&last).unwrap();
    }
    assert_eq!(
        session.remove_empty_bullet(&below).unwrap(),
        None,
        "the only bullet leaves nothing to go to"
    );
}

#[test]
fn moving_up_and_down_moves_the_bullet_or_the_entry_of_the_field() {
    let env = env();
    let mut session = env.open_sample();
    let first = bullet(&session, "Clinic Labs", 0);
    let entry = job(session.resume(), "Clinic Labs").id.clone();
    let of = |session: &mut Session, field| session.editable_field(&field).unwrap().block;
    assert_eq!(
        of(
            &mut session,
            FieldRef::new(first.clone(), FieldKind::Bullet)
        ),
        Some(first)
    );
    assert_eq!(
        of(&mut session, FieldRef::new(entry.clone(), FieldKind::Title)),
        Some(entry)
    );
    assert_eq!(
        of(
            &mut session,
            FieldRef::new(NodeId::header(), FieldKind::Name)
        ),
        None
    );
}

#[test]
fn tab_visits_the_fields_in_reading_order_and_stops_at_the_ends() {
    let env = env();
    let session = env.open_sample();
    let order = session.field_order();
    let name = FieldRef::new(NodeId::header(), FieldKind::Name);
    assert_eq!(order[0], name);
    assert_eq!(session.neighbour_field(&name, true), Some(order[1].clone()));
    assert_eq!(
        session.neighbour_field(&order[1], false),
        Some(name.clone())
    );
    assert_eq!(session.neighbour_field(&name, false), None);
    let last = order.last().unwrap();
    assert_eq!(session.neighbour_field(last, true), None);
}

#[test]
fn bold_words_and_links_stay_where_they_are_when_a_bullet_is_split_and_pasted_into() {
    let env = env();
    let mut session = env.open_sample();
    let first = bullet(&session, "Clinic Labs", 0);
    let styled = |session: &Session, index: usize| {
        job(session.resume(), "Clinic Labs").bullets[index]
            .text
            .get_raw(&lang("en"))
            .cloned()
            .unwrap_or_default()
    };
    let mut text = StyledText::from("Cut cost by 40% in a year");
    text.set_bold(&(12..15), true);
    text.set_link(&(21..25), Some("example.com"));

    session
        .return_in_bullet(&first, &text, 15..16, TextTarget::Shared)
        .unwrap();
    assert_eq!(styled(&session, 0), text.slice(0..15).unwrap());
    assert_eq!(styled(&session, 1), text.slice(16..25).unwrap());

    session
        .apply(Intent::PasteIntoBullet {
            bullet: first,
            before: text.slice(0..16).unwrap(),
            pasted: "fast\nand".to_owned(),
            after: text.slice(15..25).unwrap(),
            target: TextTarget::Shared,
        })
        .unwrap();
    assert_eq!(styled(&session, 0).as_str(), "Cut cost by 40% fast");
    assert!(styled(&session, 0).is_bold(&(12..15)));
    assert_eq!(styled(&session, 1).as_str(), "and in a year");
    assert_eq!(
        styled(&session, 1).links().collect::<Vec<_>>(),
        ["example.com"]
    );
}
