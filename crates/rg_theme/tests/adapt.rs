//! Customization, accent, density, font override and theme files.

// Theme numbers are exact multiples of 0.75 pt; comparing them exactly is the point.
#![allow(clippy::float_cmp)]

use pretty_assertions::assert_eq;
use rg_fonts::Family;
use rg_theme::{
    Accent, BulletGlyph, Color, ColorToken, ContactsLayout, Density, EntryPart, EntryParts,
    EntryStyle, FILE_FORMAT_VERSION, HeaderAlign, HeaderLayout, HeaderRule, HeadingChoice,
    HeadingStyle, LinkDisplay, PART_GAP_RANGE, PartColor, PartStyle, SECTION_GAP_RANGE,
    SectionOverrides, TEXT_SIZE_RANGE, TextCase, Theme, ThemeCustomization, ThemeFileError,
    builtin, builtin_by_id,
};

fn standard() -> &'static Theme {
    builtin_by_id("standard").unwrap()
}

fn hex(text: &str) -> Color {
    Color::parse(text).unwrap()
}

#[test]
fn an_empty_customization_changes_nothing() {
    for theme in builtin() {
        assert_eq!(&theme.customized(&ThemeCustomization::default()), theme);
    }
}

#[test]
fn heading_choices_set_style_and_case() {
    let pick = |heading| {
        standard().customized(&ThemeCustomization {
            heading: Some(heading),
            ..Default::default()
        })
    };
    let caps = pick(HeadingChoice::Caps);
    assert_eq!(
        (caps.layout.heading_style, caps.layout.heading_case),
        (HeadingStyle::Plain, TextCase::Upper)
    );
    let plain = pick(HeadingChoice::Standard);
    assert_eq!(
        (plain.layout.heading_style, plain.layout.heading_case),
        (HeadingStyle::Plain, TextCase::AsWritten)
    );
    assert_eq!(
        pick(HeadingChoice::Chip).layout.heading_style,
        HeadingStyle::Chip
    );
    assert_eq!(
        pick(HeadingChoice::Rule).layout.heading_style,
        HeadingStyle::Rule
    );
}

#[test]
fn rule_and_chip_keep_the_themes_letter_case() {
    let graphite = builtin_by_id("graphite").unwrap();
    let chip = graphite.customized(&ThemeCustomization {
        heading: Some(HeadingChoice::Chip),
        ..Default::default()
    });
    assert_eq!(chip.layout.heading_case, TextCase::Upper);
}

#[test]
fn bullet_choice_is_applied() {
    let custom = standard().customized(&ThemeCustomization {
        bullet: Some(BulletGlyph::Dash),
        ..Default::default()
    });
    assert_eq!(custom.layout.bullet, BulletGlyph::Dash);
    assert_eq!(custom.tokens, standard().tokens);
}

#[test]
fn section_gap_is_clamped_and_non_finite_values_are_ignored() {
    let gap = |value| {
        standard()
            .customized(&ThemeCustomization {
                section_gap: Some(value),
                ..Default::default()
            })
            .tokens
            .spacing
            .section_gap
    };
    assert_eq!(gap(14.0), 14.0);
    assert_eq!(gap(-3.0), 0.0);
    assert_eq!(gap(400.0), 40.0);
    assert_eq!(gap(f32::NAN), standard().tokens.spacing.section_gap);
}

#[test]
fn line_height_keeps_the_ratio_between_body_and_bullets() {
    let custom = standard().customized(&ThemeCustomization {
        line_height: Some(1.6),
        ..Default::default()
    });
    let lines = &custom.tokens.line_heights;
    assert_eq!(lines.bullets, 1.6);
    let before = &standard().tokens.line_heights;
    assert!((lines.body / lines.bullets - before.body / before.bullets).abs() < 1e-6);
    custom.validate().unwrap();
}

#[test]
fn accent_replaces_the_tokens_that_follow_it() {
    let violet = Accent::Violet.color();
    let themed = standard().with_accent(Accent::Violet);
    let c = &themed.tokens.colors;
    assert_eq!(c.accent, violet);
    assert_eq!(c.headline, violet);
    assert_eq!(c.heading, violet);
    assert_eq!(c.header_rule, violet);
    // Rules are a tint of the accent: lighter than it, same hue direction.
    assert_eq!(c.heading_rule, violet.tinted(0.75));
}

#[test]
fn accent_never_touches_text_ink_or_the_page() {
    for theme in builtin() {
        let themed = theme.with_accent(Accent::Orange);
        let (a, b) = (&theme.tokens.colors, &themed.tokens.colors);
        assert_eq!(
            (a.ink, a.muted, a.contacts, a.paper),
            (b.ink, b.muted, b.contacts, b.paper),
            "{}",
            theme.id
        );
        themed.validate().unwrap();
    }
}

#[test]
fn accent_follows_the_themes_own_design() {
    // Accent theme: the name is the accent, the headline is dark ink.
    let accent = builtin_by_id("accent").unwrap().with_accent(Accent::Teal);
    assert_eq!(accent.tokens.colors.name, Accent::Teal.color());
    assert_eq!(
        accent.tokens.colors.headline,
        builtin_by_id("accent").unwrap().tokens.colors.headline
    );
    // Chips: the pill and the dates follow, the pill's text stays white.
    let chips = builtin_by_id("chips").unwrap().with_accent(Accent::Blue);
    assert_eq!(chips.tokens.colors.heading_chip_fill, Accent::Blue.color());
    assert_eq!(chips.tokens.colors.period, Accent::Blue.color());
    assert_eq!(chips.tokens.colors.heading_chip_text, Color::WHITE);
    // Graphite: the dark header block does not follow.
    let graphite = builtin_by_id("graphite").unwrap().with_accent(Accent::Blue);
    assert_eq!(
        graphite.tokens.colors.header_fill,
        builtin_by_id("graphite").unwrap().tokens.colors.header_fill
    );
    // Portfolio: the light header block is a tint of the accent.
    let portfolio = builtin_by_id("portfolio")
        .unwrap()
        .with_accent(Accent::Blue);
    assert_eq!(
        portfolio.tokens.colors.header_fill,
        Accent::Blue.color().tinted(0.93)
    );
}

#[test]
fn a_transparent_token_that_follows_the_accent_stays_transparent() {
    let mut theme = standard().clone();
    theme
        .tokens
        .colors
        .set(ColorToken::HeaderRule, hex("#176B7300"));
    let themed = theme.with_accent(Accent::Blue);
    assert_eq!(themed.tokens.colors.header_rule.a, 0);
}

#[test]
fn applying_an_accent_twice_equals_applying_the_last_one() {
    for theme in builtin() {
        let twice = theme
            .with_accent(Accent::Violet)
            .with_accent(Accent::Custom(hex("#112233")));
        assert_eq!(
            twice,
            theme.with_accent(Accent::Custom(hex("#112233"))),
            "{}",
            theme.id
        );
    }
}

#[test]
fn named_accents_are_the_designs_swatches() {
    assert_eq!(Accent::Violet.color(), hex("#5B4BD1"));
    assert_eq!(Accent::Blue.color(), hex("#2F6BDB"));
    assert_eq!(Accent::Teal.color(), hex("#1F8A7A"));
    assert_eq!(Accent::Orange.color(), hex("#C2581C"));
}

#[test]
fn compact_density_on_standard_gives_the_compact_theme() {
    let compact = builtin_by_id("compact").unwrap();
    let scaled = standard().with_density(Density::Compact);
    let close = |a: f32, b: f32| assert!((a - b).abs() < 1e-3, "{a} vs {b}");
    let (s, c) = (&scaled.tokens, &compact.tokens);
    close(s.sizes.name, c.sizes.name);
    close(s.sizes.headline, c.sizes.headline);
    close(s.sizes.contacts, c.sizes.contacts);
    close(s.sizes.heading, c.sizes.heading);
    close(s.sizes.entry_title, c.sizes.entry_title);
    close(s.sizes.meta, c.sizes.meta);
    close(s.sizes.body, c.sizes.body);
    close(s.spacing.page_x, c.spacing.page_x);
    close(s.spacing.section_gap, c.spacing.section_gap);
    close(s.spacing.entry_gap, c.spacing.entry_gap);
    assert_eq!(s.line_heights, c.line_heights);
}

#[test]
fn regular_density_is_the_theme_itself() {
    for theme in builtin() {
        assert_eq!(&theme.with_density(Density::Regular), theme);
    }
}

#[test]
fn compact_density_tightens_every_theme_and_keeps_it_valid() {
    for theme in builtin() {
        let tight = theme.with_density(Density::Compact);
        assert!(
            tight.tokens.sizes.body < theme.tokens.sizes.body,
            "{}",
            theme.id
        );
        assert!(
            tight.tokens.spacing.section_gap < theme.tokens.spacing.section_gap,
            "{}",
            theme.id
        );
        assert_eq!(tight.layout, theme.layout);
        tight.validate().unwrap();
    }
}

#[test]
fn font_override_gives_every_theme_exact_files_in_every_family() {
    for theme in builtin() {
        for family in Family::ALL {
            let changed = theme.with_font_family(family);
            changed.validate().unwrap_or_else(|e| panic!("{e}"));
            let mut fonts = changed.tokens.fonts.clone();
            assert!(fonts.faces_mut().iter().all(|f| f.family == family));
        }
    }
}

#[test]
fn font_override_keeps_weight_and_slant_where_the_family_has_them() {
    let classic = builtin_by_id("classic")
        .unwrap()
        .with_font_family(Family::PtSans);
    let fonts = &classic.tokens.fonts;
    assert_eq!((fonts.name.weight, fonts.name.italic), (700, false));
    assert_eq!((fonts.headline.weight, fonts.headline.italic), (400, true)); // Classic headline is Italic
    assert_eq!((fonts.place.weight, fonts.place.italic), (400, true));
}

#[test]
fn font_override_snaps_a_missing_weight_to_the_nearest_file() {
    let minimal = builtin_by_id("minimal")
        .unwrap()
        .with_font_family(Family::Gelasio);
    // Minimal's name is Inter Light (300); Gelasio has no Light, the nearest is Regular.
    assert_eq!(minimal.tokens.fonts.name.weight, 400);
}

#[test]
fn a_theme_survives_a_round_trip_through_a_file() {
    for theme in builtin() {
        let restored = Theme::from_file_json(&theme.to_file_json().unwrap()).unwrap();
        assert_eq!(&restored, theme);
    }
}

#[test]
fn a_customized_theme_saved_under_a_new_name_round_trips() {
    let custom = standard()
        .customized(&ThemeCustomization {
            heading: Some(HeadingChoice::Caps),
            section_gap: Some(14.0),
            ..Default::default()
        })
        .with_accent(Accent::Teal)
        .renamed("my-theme", "My theme");
    let text = custom.to_file_json().unwrap();
    assert!(text.contains(&format!("\"format_version\": {FILE_FORMAT_VERSION}")));
    assert_eq!(Theme::from_file_json(&text).unwrap(), custom);
}

#[test]
fn a_file_from_a_newer_format_is_refused() {
    let text = standard()
        .to_file_json()
        .unwrap()
        .replace("\"format_version\": 1", "\"format_version\": 2");
    assert!(matches!(
        Theme::from_file_json(&text),
        Err(ThemeFileError::UnsupportedVersion {
            found: 2,
            supported: 1
        })
    ));
}

#[test]
fn files_that_are_not_theme_files_are_refused() {
    assert!(matches!(
        Theme::from_file_json("not json"),
        Err(ThemeFileError::Malformed(_))
    ));
    assert!(matches!(
        Theme::from_file_json("{}"),
        Err(ThemeFileError::Malformed(_))
    ));
    let extra = standard()
        .to_file_json()
        .unwrap()
        .replacen('{', "{\"surprise\": 1,", 1);
    assert!(matches!(
        Theme::from_file_json(&extra),
        Err(ThemeFileError::Malformed(_))
    ));
}

#[test]
fn a_file_with_an_unusable_theme_is_refused_with_the_reason() {
    let text = standard()
        .to_file_json()
        .unwrap()
        .replace("\"body\": 9.3", "\"body\": -1.0");
    let error = Theme::from_file_json(&text).unwrap_err();
    assert!(
        matches!(&error, ThemeFileError::Invalid(e) if e.field == "tokens.sizes.body"),
        "{error}"
    );

    let text = standard()
        .to_file_json()
        .unwrap()
        .replacen("\"weight\": 400", "\"weight\": 450", 1);
    let error = Theme::from_file_json(&text).unwrap_err();
    assert!(
        matches!(&error, ThemeFileError::Invalid(e) if e.field == "tokens.fonts"),
        "{error}"
    );
}

#[test]
fn colors_in_files_are_hex_strings() {
    let text = standard().to_file_json().unwrap();
    assert!(text.contains("\"accent\": \"#176B73\""));
    assert!(text.contains("\"header_fill\": \"#FFFFFF00\""));
}

#[test]
fn a_theme_reports_the_customization_that_produces_it() {
    for theme in builtin() {
        let shown = theme.customization();
        assert_eq!(shown.bullet, Some(theme.layout.bullet));
        assert_eq!(shown.section_gap, Some(theme.tokens.spacing.section_gap));
        let again = theme.customized(&shown);
        assert_eq!(again.customization(), shown);
    }
    let chip = standard().customized(&ThemeCustomization {
        heading: Some(HeadingChoice::Chip),
        ..Default::default()
    });
    assert_eq!(chip.customization().heading, Some(HeadingChoice::Chip));
}

#[test]
fn a_theme_that_uses_no_newer_choice_writes_a_file_an_older_version_reads() {
    let file = standard().to_file_value().unwrap();
    let theme = &file["theme"];
    for newer in ["contacts", "contact_links", "parts"] {
        assert!(theme["layout"].get(newer).is_none(), "{newer}");
    }
    assert!(theme.get("sections").is_none());
    assert!(theme["tokens"]["spacing"].get("keywords_top").is_none());
    let customized = standard().customized(&ThemeCustomization {
        contacts: Some(ContactsLayout::Lines),
        links: Some(LinkDisplay::Short),
        parts: EntryParts::only(
            EntryPart::Keywords,
            PartStyle {
                color: Some(PartColor::Ink),
                gap_above: Some(8.0),
            },
        ),
        ..Default::default()
    });
    let text = customized.to_file_json().unwrap();
    assert!(text.contains("\"contacts\": \"lines\""));
    assert!(text.contains("\"contact_links\": \"short\""));
    let parts = &customized.to_file_value().unwrap()["theme"]["layout"]["parts"];
    assert_eq!(
        parts,
        &serde_json::json!({ "keywords": { "color": "ink", "gap_above": 8.0 } }),
        "only the part that was set apart is written"
    );
    assert_eq!(Theme::from_file_json(&text).unwrap(), customized);
}

#[test]
fn the_header_is_centered_except_on_a_block_and_a_side_bar_becomes_a_rule_below() {
    let centered = |id: &str| {
        builtin_by_id(id).unwrap().customized(&ThemeCustomization {
            header: Some(HeaderAlign::Centered),
            ..Default::default()
        })
    };
    let editorial = centered("editorial");
    assert_eq!(editorial.layout.header_layout, HeaderLayout::Centered);
    assert_eq!(editorial.layout.header_rule, HeaderRule::Bottom);
    assert_eq!(editorial.tokens.header.padding_left, 0.0);
    editorial.validate().unwrap();

    let graphite = centered("graphite");
    assert_eq!(graphite.layout.header_layout, HeaderLayout::Block);
    assert_eq!(graphite.customization().header, None);
    assert_eq!(&graphite, builtin_by_id("graphite").unwrap());
}

#[test]
fn cards_get_a_fill_that_follows_the_accent_in_a_theme_that_had_none() {
    let cards = standard().customized(&ThemeCustomization {
        entries: Some(EntryStyle::Card),
        ..Default::default()
    });
    assert_eq!(cards.layout.entry_style, EntryStyle::Card);
    assert_eq!(cards.tokens.colors.card_fill.a, 255);
    assert_eq!(cards.tokens.spacing.entry_separation, 0.0);
    let orange = cards.with_accent(Accent::Orange);
    assert_ne!(
        orange.tokens.colors.card_fill,
        cards.tokens.colors.card_fill
    );

    let plain = cards.customized(&ThemeCustomization {
        entries: Some(EntryStyle::Plain),
        ..Default::default()
    });
    assert_eq!(
        plain.tokens.spacing.entry_separation,
        standard().tokens.spacing.entry_separation
    );
}

#[test]
fn sizes_take_their_letter_spacing_along_and_every_theme_stays_valid() {
    for theme in builtin() {
        let changed = theme.customized(&ThemeCustomization {
            text_size: Some(7.0),
            name_size: Some(14.0),
            heading_size: Some(7.0),
            side_margin: Some(30.0),
            top_margin: Some(18.0),
            entry_gap: Some(2.0),
            ..Default::default()
        });
        changed.validate().unwrap();
        assert_eq!(changed.tokens.sizes.body, 7.0);
        let factor = 7.0 / theme.tokens.sizes.body;
        assert!((changed.tokens.sizes.meta - theme.tokens.sizes.meta * factor).abs() < 1e-4);
        assert_eq!(changed.tokens.spacing.page_x, 30.0);
        assert!(changed.tokens.spacing.page_bottom < theme.tokens.spacing.page_bottom);
    }
    let huge = standard().customized(&ThemeCustomization {
        text_size: Some(99.0),
        ..Default::default()
    });
    assert_eq!(huge.tokens.sizes.body, *TEXT_SIZE_RANGE.end());
}

#[test]
fn a_kind_of_section_does_things_its_own_way_and_follows_the_theme_again() {
    let own = standard().with_section(
        "projects",
        SectionOverrides {
            entries: Some(EntryStyle::Card),
            gap_above: Some(99.0),
            ..Default::default()
        },
    );
    own.validate().unwrap();
    let projects = own.for_section("projects");
    assert_eq!(projects.layout.entry_style, EntryStyle::Card);
    assert_eq!(
        projects.tokens.spacing.section_gap,
        *SECTION_GAP_RANGE.end()
    );
    assert_eq!(
        own.for_section("experience").layout.entry_style,
        EntryStyle::Plain
    );
    assert_eq!(own.layout.entry_style, EntryStyle::Plain);

    let text = own.to_file_json().unwrap();
    assert_eq!(Theme::from_file_json(&text).unwrap(), own);
    assert_eq!(&own.without_section("projects"), standard());
    let same = own.with_section("skills", SectionOverrides::default());
    assert_eq!(same.sections.len(), 1, "an empty look adds nothing");
}

#[test]
fn a_part_of_an_entry_takes_a_color_and_a_gap_and_the_others_keep_the_themes() {
    let theme = standard();
    let spacing = &theme.tokens.spacing;
    let shown = theme.parts();
    assert_eq!(shown.title.color, Some(PartColor::Ink));
    assert_eq!(
        shown.title.gap_above, None,
        "the entry gap is above the title"
    );
    assert_eq!(shown.place.color, Some(PartColor::Muted));
    assert_eq!(shown.keywords.color, Some(PartColor::Muted));
    assert_eq!(shown.keywords.gap_above, Some(spacing.keywords_top));
    assert_eq!(
        shown.bullets.gap_above,
        Some(spacing.entry_inner_gap + spacing.bullets_top)
    );

    let changed = theme.customized(&ThemeCustomization {
        parts: EntryParts {
            title: PartStyle {
                color: Some(PartColor::Accent),
                gap_above: Some(9.0),
            },
            bullets: PartStyle {
                color: None,
                gap_above: Some(99.0),
            },
            ..EntryParts::default()
        },
        ..Default::default()
    });
    changed.validate().unwrap();
    let parts = changed.parts();
    assert_eq!(parts.title.color, Some(PartColor::Accent));
    assert_eq!(
        parts.title.gap_above, None,
        "the title takes no gap of its own"
    );
    assert_eq!(parts.bullets.gap_above, Some(*PART_GAP_RANGE.end()));
    assert_eq!(parts.bullets.color, Some(PartColor::Ink));
    assert_eq!(parts.place, shown.place);
    assert_eq!(changed.customization().parts, parts);

    let own = theme.with_section(
        "projects",
        SectionOverrides {
            parts: EntryParts::only(
                EntryPart::Description,
                PartStyle {
                    color: Some(PartColor::Muted),
                    gap_above: None,
                },
            ),
            ..Default::default()
        },
    );
    assert_eq!(
        own.for_section("projects")
            .part(EntryPart::Description)
            .color,
        Some(PartColor::Muted)
    );
    assert_eq!(
        own.for_section("experience")
            .part(EntryPart::Description)
            .color,
        Some(PartColor::Ink)
    );
    assert_eq!(
        Theme::from_file_json(&own.to_file_json().unwrap()).unwrap(),
        own
    );
}
