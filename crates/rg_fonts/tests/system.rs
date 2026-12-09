//! Fonts installed on the system stand in for characters no bundled font has. What is installed
//! differs by machine: a script no installed font covers is skipped, with a note.

use rg_fonts::{
    Face, Family, FontId, find, font_bytes, font_for, glyph_id, metrics, outline, system_face,
};
use skrifa::FontRef;

fn arimo() -> FontId {
    find(Face {
        family: Family::Arimo,
        weight: 400,
        italic: false,
    })
    .unwrap()
}

const SAMPLES: &[(char, &str)] = &[
    ('日', "ja"),
    ('ひ', "ja"),
    ('中', "zh"),
    ('한', "ko"),
    ('ع', "ar"),
    ('ह', "hi"),
];

#[test]
fn a_character_no_bundled_font_has_is_drawn_from_an_installed_font_with_its_outline() {
    for &(ch, lang) in SAMPLES {
        let Some(font) = font_for(arimo(), ch, lang) else {
            eprintln!("no installed font prints {ch:?}; skipped");
            continue;
        };
        let face = system_face(font).expect("the font was found on the system");
        eprintln!("{ch:?} in {lang}: {} {}", face.family, face.weight);
        assert!(!font.is_bundled());
        let glyph = glyph_id(font, ch).expect("the chosen font has the glyph");
        assert!(outline(font, glyph).len() > 2, "an outline has contours");
        assert!(metrics(font).units_per_em > 0);
        // The face is a font file of its own, whatever file it came from.
        let bytes = font_bytes(font);
        assert!(FontRef::new((*bytes).as_ref()).is_ok());
        assert_eq!(FontId::from_raw(font.raw()), Some(font));
    }
}

#[test]
fn asking_twice_gives_the_same_font() {
    for &(ch, lang) in SAMPLES {
        assert_eq!(font_for(arimo(), ch, lang), font_for(arimo(), ch, lang));
    }
}

#[test]
fn a_bold_request_gets_a_face_at_least_as_heavy_when_the_family_has_one() {
    let bold = find(Face {
        family: Family::Arimo,
        weight: 700,
        italic: false,
    })
    .unwrap();
    let (Some(regular), Some(heavy)) = (font_for(arimo(), '日', "ja"), font_for(bold, '日', "ja"))
    else {
        eprintln!("no installed font prints Japanese; skipped");
        return;
    };
    let weight = |font| system_face(font).unwrap().weight;
    assert!(weight(heavy) >= weight(regular));
}
