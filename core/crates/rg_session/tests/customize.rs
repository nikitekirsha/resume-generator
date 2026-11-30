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
