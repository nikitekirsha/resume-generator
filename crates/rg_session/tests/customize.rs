//! The Customize panel changes the page of the open version.

mod common;

use common::env;
use rg_scene::Item;
use rg_session::Intent;
use rg_theme::{HeadingChoice, ThemeCustomization};

/// Filled rectangles taller than a rule: heading pills, header blocks, cards.
fn pills(session: &mut rg_session::Session) -> usize {
    session
        .page()
        .document
        .pages
        .iter()
        .flat_map(|page| &page.items)
        .filter(|item| {
            matches!(item, Item::Rect(rect)
                if rect.fill.is_some_and(|c| c.a > 0) && rect.rect.height > 4.0)
        })
        .count()
}

#[test]
fn chip_headings_draw_a_filled_pill_behind_every_section_heading() {
    let env = env();
    let mut session = env.open_sample();
    let before = pills(&mut session);
    let shown = session
        .outline()
        .sections
        .iter()
        .filter(|s| !s.hidden)
        .count();

    session
        .apply(Intent::CustomizeTheme(ThemeCustomization {
            heading: Some(HeadingChoice::Chip),
            ..ThemeCustomization::default()
        }))
        .unwrap();

    assert_eq!(pills(&mut session), before + shown);
    session.undo().unwrap();
    assert_eq!(pills(&mut session), before);
}

#[test]
fn a_saved_theme_file_imports_back_under_its_new_name_as_one_undo_step() {
    let env = env();
    let mut session = env.open_sample();
    let path = env.dir.path().join("mine.json");
    session
        .apply(Intent::CustomizeTheme(ThemeCustomization {
            heading: Some(HeadingChoice::Chip),
            ..ThemeCustomization::default()
        }))
        .expect("customizes");
    session.save_theme_file(&path, "My chips").expect("saves");
    session.undo().expect("undoes the customization");

    session.import_theme_file(&path).expect("imports");
    let design = &session
        .resume()
        .version(session.version())
        .expect("version")
        .design;
    assert_eq!(rg_session::base_theme(design).name, "My chips");
    session.undo().expect("undoes the import");
    let design = &session
        .resume()
        .version(session.version())
        .expect("version")
        .design;
    assert_ne!(rg_session::base_theme(design).name, "My chips");
}

#[test]
fn a_file_that_is_not_a_theme_is_refused_with_a_message() {
    let env = env();
    let mut session = env.open_sample();
    let path = env.dir.path().join("nope.json");
    std::fs::write(&path, "{\"hello\": 1}").expect("writes");
    let error = session.import_theme_file(&path).expect_err("refused");
    assert!(error.to_string().starts_with("Not a theme file"));
}
