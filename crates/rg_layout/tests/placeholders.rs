//! The hints the editor shows in place of empty fields.

mod common;

use common::{options, resolved, sample_resume};
use rg_layout::{Layout, LayoutOptions, Layouter};
use rg_model::resolve::{ResolvedBody, ResolvedResume};
use rg_model::{DateRange, FieldKind, NodeId, PageSize, SectionKind};
use rg_scene::hit::hit_test;
use rg_scene::{Document, Item, Point, SourceTarget, TextRun, ValueKind, validate};
use rg_theme::builtin_by_id;

fn lay_out(resolved: &ResolvedResume, placeholders: bool) -> Layout {
    let options = LayoutOptions {
        placeholders,
        ..options("en")
    };
    Layouter::new().layout(
        resolved,
        builtin_by_id("standard").unwrap(),
        PageSize::A4,
        &options,
    )
}

fn runs(document: &Document) -> impl Iterator<Item = &TextRun> {
    document
        .pages
        .iter()
        .flat_map(|page| &page.items)
        .filter_map(|item| match item {
            Item::Text(run) => Some(run),
            _ => None,
        })
}

/// The hints on the page: what they say and what they stand for.
fn hints(document: &Document) -> Vec<(&str, &SourceTarget)> {
    runs(document)
        .filter_map(|run| run.source.as_ref().map(|source| (run, source)))
        .filter(|(_, source)| source.placeholder)
        .map(|(run, source)| (run.text.as_str(), &source.target))
        .collect()
}

fn hint_of_field(document: &Document, node: &NodeId, kind: FieldKind) -> Option<String> {
    hints(document)
        .into_iter()
        .find(|(_, target)| {
            matches!(target, SourceTarget::Field { field } if &field.node == node && field.field == kind)
        })
        .map(|(text, _)| text.to_owned())
}

/// The sample resume with the name, headline and contacts emptied, and the first entry of each
/// kind of section stripped of its texts and dates.
fn emptied() -> ResolvedResume {
    let mut resolved = resolved(&sample_resume(), "en");
    resolved.header.name.text = "".into();
    resolved.header.headline.text = "".into();
    resolved.contacts.clear();
    for section in &mut resolved.sections {
        if let ResolvedBody::Entries(entries) = &mut section.body
            && let Some(entry) = entries.first_mut()
        {
            entry.title.text = "".into();
            entry.organization.text = "".into();
            entry.place.text = "".into();
            entry.description.text = "".into();
            entry.dates = DateRange::default();
            for bullet in &mut entry.bullets {
                bullet.text.text = "".into();
            }
        }
    }
    resolved
}

fn first_entry_of(
    resolved: &ResolvedResume,
    kind: SectionKind,
) -> rg_model::resolve::ResolvedEntry {
    resolved
        .sections
        .iter()
        .filter(|section| section.kind == kind)
        .find_map(|section| match &section.body {
            ResolvedBody::Entries(entries) => entries.first().cloned(),
            _ => None,
        })
        .unwrap()
}

#[test]
fn an_empty_name_headline_and_contact_line_show_a_hint_each() {
    let resolved = emptied();
    let laid = lay_out(&resolved, true);
    validate(&laid.document).unwrap();

    let name = &resolved.header.name.field;
    let headline = &resolved.header.headline.field;
    assert_eq!(
        hint_of_field(&laid.document, &name.node, name.field).as_deref(),
        Some("Your name")
    );
    assert_eq!(
        hint_of_field(&laid.document, &headline.node, headline.field).as_deref(),
        Some("Headline")
    );
    let contacts = hints(&laid.document)
        .into_iter()
        .find(|(_, target)| {
            matches!(target, SourceTarget::Value { node, value: ValueKind::Email } if *node == NodeId::contacts())
        })
        .map(|(text, _)| text);
    assert_eq!(contacts, Some("Add email, phone or link"));
}

#[test]
fn the_fields_of_an_empty_entry_are_named_by_what_they_mean_in_their_section() {
    let resolved = emptied();
    let laid = lay_out(&resolved, true);

    let job = first_entry_of(&resolved, SectionKind::Experience);
    let hint = |entry: &rg_model::resolve::ResolvedEntry, kind| {
        hint_of_field(&laid.document, &entry.id, kind)
    };
    assert_eq!(hint(&job, FieldKind::Title).as_deref(), Some("Role"));
    assert_eq!(
        hint(&job, FieldKind::Organization).as_deref(),
        Some("Company")
    );
    assert_eq!(hint(&job, FieldKind::Place).as_deref(), Some("Place"));
    assert_eq!(
        hint(&job, FieldKind::Description).as_deref(),
        Some("Description")
    );
    let school = first_entry_of(&resolved, SectionKind::Education);
    assert_eq!(hint(&school, FieldKind::Title).as_deref(), Some("Degree"));
    assert_eq!(
        hint(&school, FieldKind::Organization).as_deref(),
        Some("School")
    );
    let bullet = &job.bullets[0].text.field;
    assert_eq!(
        hint_of_field(&laid.document, &bullet.node, bullet.field).as_deref(),
        Some("Bullet")
    );
    let dates = hints(&laid.document)
        .into_iter()
        .find(|(_, target)| {
            matches!(target, SourceTarget::Value { node, value: ValueKind::Dates } if *node == job.id)
        })
        .map(|(text, _)| text);
    assert_eq!(dates, Some("Dates"));
}

#[test]
fn without_the_option_nothing_is_added_for_an_empty_field() {
    let laid = lay_out(&emptied(), false);
    assert_eq!(hints(&laid.document), vec![]);
    assert!(runs(&laid.document).all(|run| !run.text.is_empty()));
}

#[test]
fn a_hint_is_set_in_the_style_of_the_field_it_stands_for() {
    let resolved = emptied();
    let laid = lay_out(&resolved, true);
    let job = first_entry_of(&resolved, SectionKind::Experience);
    let other_bullet = &resolved
        .sections
        .iter()
        .find_map(|section| match &section.body {
            ResolvedBody::Entries(entries) => entries
                .iter()
                .skip(1)
                .find_map(|entry| entry.bullets.first().cloned()),
            _ => None,
        })
        .unwrap();
    let bullet = &job.bullets[0].text.field;
    let hint = runs(&laid.document)
        .find(|run| {
            run.source.as_ref().is_some_and(|s| {
                s.placeholder
                    && matches!(&s.target, SourceTarget::Field { field } if field == bullet)
            })
        })
        .unwrap();
    let text = runs(&laid.document)
        .find(|run| run.text.starts_with(&other_bullet.text.text[..12]))
        .unwrap();
    assert_eq!((hint.font, hint.size), (text.font, text.size));
    assert!(!hint.glyphs.is_empty() && hint.width() > 0.0);
}

#[test]
fn a_hint_stands_for_the_start_of_an_empty_field_wherever_it_is_hit() {
    let resolved = emptied();
    let laid = lay_out(&resolved, true);
    let name = &resolved.header.name.field;
    let run = runs(&laid.document)
        .find(|run| {
            run.source.as_ref().is_some_and(|s| {
                s.placeholder && matches!(&s.target, SourceTarget::Field { field } if field == name)
            })
        })
        .unwrap();
    let bounds = run.bounds();
    let hit = hit_test(
        &laid.document,
        0,
        Point::new(
            bounds.x + bounds.width * 0.9,
            bounds.y + bounds.height / 2.0,
        ),
    )
    .unwrap();
    assert_eq!(hit.offset, 0);
    assert_eq!(
        hit.target,
        SourceTarget::Field {
            field: name.clone()
        }
    );
}

#[test]
fn hints_are_not_words_of_the_resume() {
    let resolved = emptied();
    let with = lay_out(&resolved, true);
    let without = lay_out(&resolved, false);
    assert_eq!(with.report.words, without.report.words);
}

#[test]
fn a_version_that_hides_the_contact_block_shows_no_hint_for_it() {
    let mut resolved = emptied();
    resolved.contacts_hidden = true;
    let laid = lay_out(&resolved, true);
    assert!(hints(&laid.document).iter().all(|(_, target)| {
        !matches!(target, SourceTarget::Value { node, .. } if *node == NodeId::contacts())
    }));
}

#[test]
fn an_empty_field_keeps_its_place_so_typing_into_it_does_not_move_the_page() {
    let mut resolved = emptied();
    let hinted = lay_out(&resolved, true);
    resolved.header.name.text = "Alex Morgan".into();
    let typed = lay_out(&resolved, true);
    let end_of = |document: &Document| {
        document.pages[0]
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Text(run) => Some(run.bounds().y + run.bounds().height),
                _ => None,
            })
            .fold(0.0_f32, f32::max)
    };
    assert!((end_of(&hinted.document) - end_of(&typed.document)).abs() < 0.5);
}
