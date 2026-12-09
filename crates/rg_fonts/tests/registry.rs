//! The bundled files: they load, say what the registry says, and have what layout and painting need.

use pretty_assertions::assert_eq;
use rg_fonts::{
    Face, Family, FontId, PathCommand, bundled, find, fonts, glyph_id, metrics, outline,
    units_per_em,
};
use skrifa::string::StringId;
use skrifa::{FontRef, MetadataProvider};

fn parsed(id: FontId) -> FontRef<'static> {
    FontRef::new(bundled(id).unwrap().bytes).expect("a bundled file is a valid font")
}

#[test]
fn every_bundled_file_loads_and_parses() {
    assert_eq!(fonts().len(), 26);
    for data in fonts() {
        assert!(
            data.bytes.len() > 10_000,
            "{:?} is suspiciously small",
            data.id
        );
        assert_eq!(units_per_em(data.id) > 0, true);
        assert_eq!(bundled(data.id).unwrap().id, data.id);
    }
}

#[test]
fn family_names_in_the_name_table_match_the_registry() {
    for data in fonts() {
        let face = parsed(data.id);
        // Static files of multi-weight families (Inter Light) put the weight into name 1 and the
        // plain family into the typographic name 16.
        let name = face
            .localized_strings(StringId::TYPOGRAPHIC_FAMILY_NAME)
            .english_or_first()
            .or_else(|| {
                face.localized_strings(StringId::FAMILY_NAME)
                    .english_or_first()
            })
            .expect("a family name")
            .to_string();
        assert_eq!(name, data.family.name(), "file {:?}", data.id);
    }
}

#[test]
fn each_family_has_the_documented_files() {
    let files = |family| {
        fonts()
            .iter()
            .filter(|d| d.family == family)
            .map(|d| (d.weight, d.italic))
            .collect::<Vec<_>>()
    };
    let four = vec![(400, false), (400, true), (700, false), (700, true)];
    for family in [
        Family::Arimo,
        Family::Gelasio,
        Family::PtSans,
        Family::PtSerif,
        Family::Cousine,
    ] {
        assert_eq!(files(family), four, "{}", family.name());
    }
    assert_eq!(
        files(Family::Inter),
        vec![
            (300, false),
            (400, false),
            (400, true),
            (500, false),
            (700, false),
            (700, true)
        ]
    );
}

#[test]
fn font_ids_are_stable() {
    let table: Vec<String> = fonts()
        .iter()
        .map(|d| {
            format!(
                "{} {} {} {}",
                d.id.raw(),
                d.family.name(),
                d.weight,
                if d.italic { "italic" } else { "upright" }
            )
        })
        .collect();
    assert_eq!(
        table.join("\n"),
        "0 Arimo 400 upright
1 Arimo 400 italic
2 Arimo 700 upright
3 Arimo 700 italic
4 Gelasio 400 upright
5 Gelasio 400 italic
6 Gelasio 700 upright
7 Gelasio 700 italic
8 Inter 300 upright
9 Inter 400 upright
10 Inter 400 italic
11 Inter 500 upright
12 Inter 700 upright
13 Inter 700 italic
14 PT Sans 400 upright
15 PT Sans 400 italic
16 PT Sans 700 upright
17 PT Sans 700 italic
18 PT Serif 400 upright
19 PT Serif 400 italic
20 PT Serif 700 upright
21 PT Serif 700 italic
22 Cousine 400 upright
23 Cousine 400 italic
24 Cousine 700 upright
25 Cousine 700 italic"
    );
}

#[test]
fn raw_ids_round_trip_and_unknown_numbers_are_rejected() {
    for data in fonts() {
        assert_eq!(FontId::from_raw(data.id.raw()), Some(data.id));
    }
    assert_eq!(FontId::from_raw(26), None);
}

#[test]
fn exact_faces_are_found_and_missing_ones_are_not() {
    let light = Face {
        family: Family::Inter,
        weight: 300,
        italic: false,
    };
    assert_eq!(find(light).map(FontId::raw), Some(8));
    assert_eq!(
        find(Face {
            family: Family::Inter,
            weight: 300,
            italic: true
        }),
        None
    );
    assert_eq!(
        find(Face {
            family: Family::Arimo,
            weight: 500,
            italic: false
        }),
        None
    );
}

#[test]
fn the_letter_a_has_an_outline_in_every_face() {
    for data in fonts() {
        let glyph = glyph_id(data.id, 'A').expect("A is in every face");
        let path = outline(data.id, glyph);
        assert!(
            matches!(path.first(), Some(PathCommand::MoveTo(..))),
            "{:?}",
            data.id
        );
        assert!(path.contains(&PathCommand::Close), "{:?}", data.id);
        assert!(path.len() >= 5, "{:?}", data.id);
    }
}

#[test]
fn outlines_are_in_font_units_with_y_up() {
    let id = find(Face {
        family: Family::Arimo,
        weight: 400,
        italic: false,
    })
    .unwrap();
    let glyph = glyph_id(id, 'H').unwrap();
    let ys: Vec<f32> = outline(id, glyph)
        .iter()
        .filter_map(|c| match c {
            PathCommand::MoveTo(_, y) | PathCommand::LineTo(_, y) => Some(*y),
            _ => None,
        })
        .collect();
    let top = ys.iter().copied().fold(f32::MIN, f32::max);
    let bottom = ys.iter().copied().fold(f32::MAX, f32::min);
    let cap_height = metrics(id).cap_height.unwrap();
    assert!(bottom.abs() < f32::EPSILON, "baseline at {bottom}");
    assert!(
        (top - cap_height).abs() < f32::EPSILON,
        "top {top} vs cap height {cap_height}"
    );
    assert_eq!(units_per_em(id), 2048);
}

#[test]
fn glyphs_without_contours_and_unknown_glyphs_give_empty_outlines() {
    let id = find(Face {
        family: Family::Inter,
        weight: 400,
        italic: false,
    })
    .unwrap();
    let space = glyph_id(id, ' ').unwrap();
    assert_eq!(outline(id, space), vec![]);
    assert_eq!(outline(id, 1_000_000), vec![]);
}

#[test]
fn line_metrics_are_present_and_consistent_in_every_face() {
    for data in fonts() {
        let m = metrics(data.id);
        assert!(
            m.ascent > 0.0 && m.descent < 0.0 && m.line_gap >= 0.0,
            "{:?}",
            data.id
        );
        assert!(
            m.cap_height.is_some_and(|h| h > 0.0 && h < m.ascent),
            "{:?}",
            data.id
        );
        assert!(
            m.x_height
                .is_some_and(|h| h > 0.0 && h < m.cap_height.unwrap()),
            "{:?}",
            data.id
        );
        assert!(
            m.underline_position < 0.0 && m.underline_thickness > 0.0,
            "{:?}",
            data.id
        );
    }
}

#[test]
fn missing_characters_have_no_glyph() {
    let id = find(Face {
        family: Family::Gelasio,
        weight: 400,
        italic: false,
    })
    .unwrap();
    assert_eq!(glyph_id(id, 'Ж'), None);
    assert!(glyph_id(id, 'é').is_some());
}

#[test]
fn font_ids_serialize_as_plain_numbers_and_unknown_numbers_fail_to_load() {
    let id = FontId::from_raw(9).unwrap();
    assert_eq!(serde_json::to_string(&id).unwrap(), "9");
    assert_eq!(serde_json::from_str::<FontId>("25").unwrap().raw(), 25);
    assert!(serde_json::from_str::<FontId>("26").is_err());
    assert!(serde_json::from_str::<FontId>("-1").is_err());
}
