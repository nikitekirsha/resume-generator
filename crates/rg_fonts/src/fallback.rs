//! Per-glyph font fallback.

use crate::family::Face;
use crate::family::{Family, FamilyClass};
use crate::outline::glyph_id;
use crate::registry::find;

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

/// The family to set `ch` in when `family` has no glyph for it.
///
/// `None` means no change: either `family` covers the character, or its fallback does not either
/// (the text shows the missing-glyph box of the requested family). Coverage is read from the
/// regular face's character map. Gelasio has no Cyrillic, so Cyrillic in Gelasio is set in
/// PT Serif.
pub fn fallback_for(family: Family, ch: char) -> Option<Family> {
    if covers(family, ch) {
        return None;
    }
    let fallback = fallback_family(family.class());
    (fallback != family && covers(fallback, ch)).then_some(fallback)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cyrillic_in_gelasio_is_set_in_pt_serif() {
        assert_eq!(fallback_for(Family::Gelasio, 'Ж'), Some(Family::PtSerif));
        assert_eq!(fallback_for(Family::Gelasio, 'я'), Some(Family::PtSerif));
    }

    #[test]
    fn covered_characters_need_no_fallback() {
        assert_eq!(fallback_for(Family::Gelasio, 'A'), None);
        assert_eq!(fallback_for(Family::PtSerif, 'Ж'), None);
        assert_eq!(fallback_for(Family::Arimo, 'Ж'), None);
    }

    #[test]
    fn a_character_no_bundled_family_has_stays_in_the_requested_family() {
        assert_eq!(fallback_for(Family::Gelasio, '\u{1F600}'), None);
    }

    #[test]
    fn fallback_follows_the_class_of_the_family() {
        assert_eq!(FamilyClass::Serif, Family::Gelasio.class());
        assert_eq!(fallback_family(Family::Gelasio.class()), Family::PtSerif);
        assert_eq!(fallback_family(Family::Inter.class()), Family::Arimo);
        assert_eq!(fallback_family(Family::Cousine.class()), Family::Cousine);
    }
}
