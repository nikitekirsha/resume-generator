//! Per-glyph font fallback: the requested file, its bundled fallback family, then a font
//! installed on the system.

use crate::family::{Face, Family, FamilyClass};
use crate::matching::match_face;
use crate::outline::glyph_id;
use crate::registry::{FontId, bundled, find};
use crate::script::{is_emoji, needs_glyph};
use crate::system::{self, system_face};

/// The family whose regular face covers every glyph of the class: serif text falls back to
/// PT Serif, sans to Arimo, monospace to Cousine.
fn fallback_family(class: FamilyClass) -> Family {
    match class {
        FamilyClass::Serif => Family::PtSerif,
        FamilyClass::Sans => Family::Arimo,
        FamilyClass::Mono => Family::Cousine,
    }
}

fn covers(family: Family, ch: char) -> bool {
    find(Face {
        family,
        weight: 400,
        italic: false,
    })
    .is_some_and(|id| glyph_id(id, ch).is_some())
}

/// The font file that draws `ch` in text requested in `font`, for a resume in `lang` (a BCP 47
/// tag): `font` itself when it has the glyph; the same face of the bundled fallback family
/// (Gelasio has no Cyrillic, so Cyrillic in Gelasio is set in PT Serif); otherwise the closest
/// face of a font installed on the system that has it.
///
/// `None` means nothing can print the character: no installed font has it, or it is an emoji
/// (colour glyphs do not go into the PDF). Spaces and invisible marks are always `font`.
/// Coverage of the bundled families is read from the regular face's character map.
pub fn font_for(font: FontId, ch: char, lang: &str) -> Option<FontId> {
    if !needs_glyph(ch) || glyph_id(font, ch).is_some() {
        return Some(font);
    }
    if is_emoji(ch) {
        return None;
    }
    let (weight, italic, class) = match bundled(font) {
        Some(data) => (data.weight, data.italic, data.family.class()),
        None => system_face(font).map_or((400, false, FamilyClass::Sans), |face| {
            (face.weight, face.italic, FamilyClass::Sans)
        }),
    };
    let fallback = fallback_family(class);
    if covers(fallback, ch) {
        let id = match_face(fallback, weight, italic);
        if glyph_id(id, ch).is_some() {
            return Some(id);
        }
    }
    system::find(ch, lang, weight, italic)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn regular(family: Family) -> FontId {
        find(Face {
            family,
            weight: 400,
            italic: false,
        })
        .unwrap()
    }

    #[test]
    fn cyrillic_in_gelasio_is_set_in_pt_serif() {
        let gelasio = regular(Family::Gelasio);
        assert_eq!(font_for(gelasio, 'Ж', "ru"), Some(regular(Family::PtSerif)));
        assert_eq!(font_for(gelasio, 'я', "ru"), Some(regular(Family::PtSerif)));
    }

    #[test]
    fn covered_characters_stay_in_the_requested_file() {
        for family in [Family::Gelasio, Family::PtSerif, Family::Arimo] {
            assert_eq!(font_for(regular(family), 'A', "en"), Some(regular(family)));
        }
        let pt_serif = regular(Family::PtSerif);
        assert_eq!(font_for(pt_serif, 'Ж', "ru"), Some(pt_serif));
    }

    #[test]
    fn the_fallback_keeps_the_weight_and_slant() {
        let bold_italic = find(Face {
            family: Family::Gelasio,
            weight: 700,
            italic: true,
        })
        .unwrap();
        let pt_serif = find(Face {
            family: Family::PtSerif,
            weight: 700,
            italic: true,
        });
        assert_eq!(font_for(bold_italic, 'Ж', "ru"), pt_serif);
    }

    #[test]
    fn an_emoji_never_prints() {
        assert_eq!(font_for(regular(Family::Arimo), '\u{1F600}', "en"), None);
    }

    #[test]
    fn spaces_and_invisible_marks_stay_in_the_requested_file() {
        let arimo = regular(Family::Arimo);
        assert_eq!(font_for(arimo, '\u{200B}', "en"), Some(arimo));
        assert_eq!(font_for(arimo, '\u{FE0F}', "en"), Some(arimo));
    }

    #[test]
    fn fallback_follows_the_class_of_the_family() {
        assert_eq!(FamilyClass::Serif, Family::Gelasio.class());
        assert_eq!(fallback_family(Family::Gelasio.class()), Family::PtSerif);
        assert_eq!(fallback_family(Family::Inter.class()), Family::Arimo);
        assert_eq!(fallback_family(Family::Cousine.class()), Family::Cousine);
    }
}
