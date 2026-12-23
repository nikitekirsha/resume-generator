//! Scaling a theme for "fit to one page".

use rg_theme::{EntryPart, Theme};

/// The theme with vertical distances scaled by `spacing` and type by `font`.
///
/// Spacing scales every vertical distance (page margins above and below, gaps between blocks and
/// lines, paddings above and below) and the leading, which is the part of a line height above one
/// times the font size. Horizontal distances (side margins, indents, columns) stay: shrinking
/// them would reflow lines instead of making room. Font scales every font size and letter
/// spacing; line heights follow because they are multiples of the size.
pub(crate) fn scaled(theme: &Theme, spacing: f32, font: f32) -> Theme {
    let mut theme = theme.clone();
    let t = &mut theme.tokens;
    let s = &mut t.spacing;
    for value in [
        &mut s.page_top,
        &mut s.page_bottom,
        &mut s.section_gap,
        &mut s.entry_gap,
        &mut s.heading_gap,
        &mut s.heading_inner_gap,
        &mut s.header_gap,
        &mut s.entry_separation,
        &mut s.entry_inner_gap,
        &mut s.bullets_top,
        &mut s.bullet_gap,
        &mut s.keywords_top,
        &mut t.header.padding_top,
        &mut t.header.padding_bottom,
        &mut t.heading.chip_padding_y,
        &mut t.entry.card_padding_y,
        &mut t.entry.timeline_dot_top,
    ] {
        *value *= spacing;
    }
    // The gaps the parts of an entry were given are vertical distances like the tokens'.
    for part in EntryPart::ALL {
        if let Some(gap) = &mut theme.layout.parts.get_mut(part).gap_above {
            *gap *= spacing;
        }
    }
    for value in [&mut t.line_heights.body, &mut t.line_heights.bullets] {
        *value = 1.0 + (*value - 1.0) * spacing;
    }
    for value in [
        &mut t.sizes.name,
        &mut t.sizes.headline,
        &mut t.sizes.contacts,
        &mut t.sizes.heading,
        &mut t.sizes.entry_title,
        &mut t.sizes.meta,
        &mut t.sizes.body,
        &mut t.letter_spacing.name,
        &mut t.letter_spacing.headline,
        &mut t.letter_spacing.heading,
    ] {
        *value *= font;
    }
    theme
}
