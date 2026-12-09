//! Choosing a bundled file for a requested weight and slant.

use crate::family::Family;
use crate::registry::{FontData, FontId, fonts};

/// The file of `family` that best matches `weight` and `italic`, by the CSS font-matching rules.
///
/// Slant first: an italic request uses the family's italic files when it has any, otherwise the
/// upright ones; an upright request never gets an italic. Then weight: for 400 to 500 look at
/// weights from the request up to 500, then below it downwards, then above 500 upwards; below 400
/// look downwards first, then upwards; above 500 look upwards first, then downwards.
pub fn match_face(family: Family, weight: u16, italic: bool) -> FontId {
    let has_italic = fonts()
        .iter()
        .any(|data| data.family == family && data.italic);
    let slant = italic && has_italic;
    let candidates: Vec<&FontData> = fonts()
        .iter()
        .filter(|data| data.family == family && data.italic == slant)
        .collect();

    let heaviest_up_to = |limit: u16| {
        candidates
            .iter()
            .filter(|d| d.weight <= limit)
            .max_by_key(|d| d.weight)
    };
    let lightest_from = |limit: u16| {
        candidates
            .iter()
            .filter(|d| d.weight >= limit)
            .min_by_key(|d| d.weight)
    };
    let chosen = if (400..=500).contains(&weight) {
        lightest_from(weight)
            .filter(|d| d.weight <= 500)
            .or_else(|| heaviest_up_to(weight))
            .or_else(|| lightest_from(501))
    } else if weight < 400 {
        heaviest_up_to(weight).or_else(|| lightest_from(weight))
    } else {
        lightest_from(weight).or_else(|| heaviest_up_to(weight))
    };
    chosen
        .or_else(|| candidates.first())
        .map_or(fonts()[0].id, |data| data.id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::bundled;

    fn pick(family: Family, weight: u16, italic: bool) -> (u16, bool) {
        let data = bundled(match_face(family, weight, italic)).unwrap();
        assert_eq!(data.family, family);
        (data.weight, data.italic)
    }

    #[test]
    fn light_request_in_inter_picks_light() {
        assert_eq!(pick(Family::Inter, 300, false), (300, false));
    }

    #[test]
    fn below_regular_falls_to_regular_when_no_lighter_file_exists() {
        assert_eq!(pick(Family::Arimo, 300, false), (400, false));
        assert_eq!(pick(Family::Arimo, 100, false), (400, false));
    }

    #[test]
    fn medium_in_arimo_picks_regular_before_bold() {
        assert_eq!(pick(Family::Arimo, 500, false), (400, false));
    }

    #[test]
    fn medium_in_inter_picks_medium() {
        assert_eq!(pick(Family::Inter, 500, false), (500, false));
    }

    #[test]
    fn four_hundred_to_five_hundred_prefers_heavier_up_to_five_hundred() {
        assert_eq!(pick(Family::Inter, 450, false), (500, false));
        assert_eq!(pick(Family::Inter, 400, false), (400, false));
    }

    #[test]
    fn above_five_hundred_looks_heavier_first() {
        assert_eq!(pick(Family::Inter, 600, false), (700, false));
        assert_eq!(pick(Family::Arimo, 600, false), (700, false));
        assert_eq!(pick(Family::Arimo, 900, false), (700, false));
    }

    #[test]
    fn italic_is_used_when_the_family_has_it() {
        assert_eq!(pick(Family::Gelasio, 700, true), (700, true));
        assert_eq!(pick(Family::Inter, 500, true), (400, true));
        assert_eq!(pick(Family::Inter, 300, true), (400, true));
    }

    #[test]
    fn upright_request_never_gets_an_italic() {
        for family in Family::ALL {
            for weight in [100, 300, 400, 500, 600, 700, 900] {
                assert!(!pick(family, weight, false).1);
            }
        }
    }

    #[test]
    fn every_exact_face_matches_itself() {
        for data in fonts() {
            assert_eq!(match_face(data.family, data.weight, data.italic), data.id);
        }
    }
}
