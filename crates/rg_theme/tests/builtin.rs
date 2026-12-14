//! The built-in themes: they load, validate, and read as described.

// Theme numbers are exact multiples of 0.75 pt; comparing them exactly is the point.
#![allow(clippy::float_cmp)]

use pretty_assertions::assert_eq;
use rg_fonts::Family;
use rg_theme::{Theme, builtin, builtin_by_id, builtin_description};

const IDS: [&str; 13] = [
    "standard",
    "classic",
    "minimal",
    "compact",
    "graphite",
    "accent",
    "timeline",
    "mono",
    "editorial",
    "portfolio",
    "chips",
    "ruled",
    "cards",
];

#[test]
fn thirteen_built_in_themes_load_in_display_order() {
    let ids: Vec<&str> = builtin().iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, IDS);
    let names: Vec<&str> = builtin().iter().map(|t| t.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Standard",
            "Classic",
            "Minimal",
            "Compact",
            "Graphite",
            "Accent",
            "Timeline",
            "Mono",
            "Editorial",
            "Portfolio",
            "Chips",
            "Ruled",
            "Cards"
        ]
    );
}

#[test]
fn every_built_in_theme_validates() {
    for theme in builtin() {
        theme.validate().unwrap_or_else(|e| panic!("{e}"));
    }
}

#[test]
fn themes_are_found_by_id() {
    assert_eq!(
        builtin_by_id("ruled").map(|t| t.name.as_str()),
        Some("Ruled")
    );
    assert!(builtin_by_id("Standard").is_none());
    assert!(builtin_by_id("nope").is_none());
}

#[test]
fn every_theme_file_is_named_after_its_theme() {
    for id in IDS {
        let path = format!("{}/themes/{id}.json", env!("CARGO_MANIFEST_DIR"));
        let text = std::fs::read_to_string(&path).unwrap();
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(value["id"], id);
    }
}

#[test]
fn every_built_in_theme_describes_its_look_in_a_sentence_or_two() {
    for id in IDS {
        let description = builtin_description(id).unwrap_or_default();
        assert!(
            (40..=160).contains(&description.len()) && description.ends_with('.'),
            "{id}: {description:?}"
        );
    }
    assert!(
        builtin_description("compact")
            .is_some_and(|text| text.contains("tight spacing") && text.contains("one page"))
    );
    assert_eq!(builtin_description("nope"), None);
}

#[test]
fn built_in_themes_use_only_the_documented_families() {
    let allowed = [
        Family::Arimo,
        Family::Gelasio,
        Family::Inter,
        Family::PtSans,
        Family::Cousine,
    ];
    for theme in builtin() {
        let mut fonts = theme.tokens.fonts.clone();
        for face in fonts.faces_mut() {
            assert!(
                allowed.contains(&face.family),
                "{}: {}",
                theme.id,
                face.family.name()
            );
        }
    }
}

#[test]
fn layout_switches_per_theme() {
    let row = |t: &Theme| {
        let l = &t.layout;
        format!(
            "{:<10} heading={:?}/{:?} name={:?} headline={:?} header={:?}/{:?} entries={:?}",
            t.id,
            l.heading_style,
            l.heading_case,
            l.name_case,
            l.headline_case,
            l.header_layout,
            l.header_rule,
            l.entry_style
        )
    };
    let table: Vec<String> = builtin().iter().map(row).collect();
    assert_eq!(
        table.join("\n"),
        "standard   heading=Rule/AsWritten name=AsWritten headline=AsWritten header=Left/Bottom entries=Plain
classic    heading=Centered/Upper name=AsWritten headline=AsWritten header=Centered/Bottom entries=Plain
minimal    heading=Plain/Upper name=AsWritten headline=AsWritten header=Left/None entries=Plain
compact    heading=Rule/AsWritten name=AsWritten headline=AsWritten header=Left/Bottom entries=Plain
graphite   heading=Rule/Upper name=AsWritten headline=AsWritten header=Block/None entries=Plain
accent     heading=Bar/AsWritten name=AsWritten headline=AsWritten header=Left/None entries=Plain
timeline   heading=Plain/AsWritten name=AsWritten headline=AsWritten header=Left/Bottom entries=Timeline
mono       heading=Rule/Lower name=AsWritten headline=AsWritten header=Left/Bottom entries=Plain
editorial  heading=Rule/AsWritten name=AsWritten headline=AsWritten header=Left/Left entries=Plain
portfolio  heading=Rule/AsWritten name=AsWritten headline=AsWritten header=Block/None entries=Plain
chips      heading=Chip/AsWritten name=AsWritten headline=AsWritten header=Left/Bottom entries=Plain
ruled      heading=Rule/Upper name=Upper headline=Upper header=Left/Bottom entries=Plain
cards      heading=Rule/AsWritten name=AsWritten headline=AsWritten header=Left/Bottom entries=Card"
    );
}

#[test]
fn standard_theme_numbers_are_the_designs_in_points() {
    let t = &builtin_by_id("standard").unwrap().tokens;
    assert_eq!(t.sizes.name, 19.875); // 26.5 px
    assert_eq!(t.sizes.body, 9.3); // 12.4 px
    assert_eq!(t.spacing.page_x, 42.75); // 57 px
    assert_eq!(t.spacing.section_gap, 11.625); // 15.5 px
    assert_eq!(t.header.rule_width, 1.125); // 1.5 px
    assert_eq!(t.line_heights.bullets, 1.45);
    assert_eq!(t.colors.accent.to_string(), "#176B73");
    assert_eq!(t.fonts.heading.family, Family::Arimo);
}

#[test]
fn bullet_markers_exist_in_every_bundled_family() {
    use rg_fonts::{Face, find, glyph_id};
    use rg_theme::BulletGlyph;
    for glyph in [BulletGlyph::Dot, BulletGlyph::Dash] {
        for family in Family::ALL {
            let id = find(Face {
                family,
                weight: 400,
                italic: false,
            })
            .unwrap();
            assert!(
                glyph_id(id, glyph.character()).is_some(),
                "{glyph:?} in {}",
                family.name()
            );
        }
    }
}

#[test]
fn letter_spacing_wider_than_eight_hundredths_of_an_em_is_refused() {
    let mut theme = builtin_by_id("standard").unwrap().clone();
    theme.tokens.letter_spacing.heading = theme.tokens.sizes.heading * 0.09;
    let error = theme.validate().unwrap_err();
    assert_eq!(error.field, "tokens.letter_spacing.heading");
    theme.tokens.letter_spacing.heading = theme.tokens.sizes.heading * 0.08;
    assert!(theme.validate().is_ok());
}

#[test]
fn every_built_in_theme_has_the_default_fit_bounds() {
    for theme in builtin() {
        assert_eq!(theme.fit, rg_theme::FitBounds::default(), "{}", theme.id);
        assert_eq!(theme.fit.min_spacing_scale, 0.6);
        assert_eq!(theme.fit.min_font_scale, 0.9);
    }
}

#[test]
fn a_theme_file_written_before_photos_loads_with_a_round_inch_photo() {
    let mut value = serde_json::to_value(builtin_by_id("ruled").unwrap()).unwrap();
    let header = value["tokens"]["header"].as_object_mut().unwrap();
    for key in ["photo_size", "photo_radius", "photo_gap"] {
        assert!(header.remove(key).is_some(), "{key}");
    }
    let file = serde_json::json!({ "format_version": 1, "theme": value }).to_string();
    let theme = Theme::from_file_json(&file).unwrap();
    let header = &theme.tokens.header;
    assert_eq!(
        (header.photo_size, header.photo_radius, header.photo_gap),
        (72.0, 36.0, 18.0)
    );
}

#[test]
fn a_photo_needs_a_positive_size_and_a_radius_and_gap_that_are_not_negative() {
    let base = builtin_by_id("standard").unwrap().clone();
    let mut theme = base.clone();
    theme.tokens.header.photo_size = 0.0;
    assert!(theme.validate().is_err());
    let mut theme = base.clone();
    theme.tokens.header.photo_radius = -1.0;
    assert!(theme.validate().is_err());
    let mut theme = base;
    theme.tokens.header.photo_gap = f32::NAN;
    assert!(theme.validate().is_err());
}
