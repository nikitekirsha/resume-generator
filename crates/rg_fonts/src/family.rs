//! Families and faces.

use serde::{Deserialize, Serialize};

/// A bundled font family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Family {
    /// Arimo, a sans-serif metric-compatible with Arial.
    #[serde(rename = "Arimo")]
    Arimo,
    /// Gelasio, a serif metric-compatible with Georgia (no Cyrillic).
    #[serde(rename = "Gelasio")]
    Gelasio,
    /// Inter, a sans-serif.
    #[serde(rename = "Inter")]
    Inter,
    /// PT Sans, a sans-serif with Cyrillic.
    #[serde(rename = "PT Sans")]
    PtSans,
    /// PT Serif, a serif with Cyrillic.
    #[serde(rename = "PT Serif")]
    PtSerif,
    /// Cousine, a monospace metric-compatible with Courier New.
    #[serde(rename = "Cousine")]
    Cousine,
}

/// The kind of letterform a family has; decides which family covers its missing glyphs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FamilyClass {
    /// Serif faces.
    Serif,
    /// Sans-serif faces.
    Sans,
    /// Monospace faces.
    Mono,
}

impl Family {
    /// Every family, in registry order.
    pub const ALL: [Self; 6] = [
        Self::Arimo,
        Self::Gelasio,
        Self::Inter,
        Self::PtSans,
        Self::PtSerif,
        Self::Cousine,
    ];

    /// The family name as the font's name table spells it ("PT Sans").
    pub fn name(self) -> &'static str {
        match self {
            Self::Arimo => "Arimo",
            Self::Gelasio => "Gelasio",
            Self::Inter => "Inter",
            Self::PtSans => "PT Sans",
            Self::PtSerif => "PT Serif",
            Self::Cousine => "Cousine",
        }
    }

    /// Finds a family by name, ignoring case and spaces ("pt sans" and "pt serif" both work).
    pub fn parse(name: &str) -> Option<Self> {
        let key = |s: &str| {
            s.chars()
                .filter(|c| !c.is_whitespace())
                .flat_map(char::to_lowercase)
                .collect::<String>()
        };
        let wanted = key(name);
        Self::ALL
            .into_iter()
            .find(|family| key(family.name()) == wanted)
    }

    /// The letterform class of the family.
    pub fn class(self) -> FamilyClass {
        match self {
            Self::Gelasio | Self::PtSerif => FamilyClass::Serif,
            Self::Arimo | Self::Inter | Self::PtSans => FamilyClass::Sans,
            Self::Cousine => FamilyClass::Mono,
        }
    }
}

/// A requested look: family, CSS weight (100 to 900) and slant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Face {
    /// Font family.
    pub family: Family,
    /// CSS weight: 400 regular, 700 bold.
    pub weight: u16,
    /// Italic when true.
    pub italic: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn family_names_parse_back_ignoring_case_and_spaces() {
        for family in Family::ALL {
            assert_eq!(Family::parse(family.name()), Some(family));
        }
        assert_eq!(Family::parse("ptsans"), Some(Family::PtSans));
        assert_eq!(Family::parse("PT  serif"), Some(Family::PtSerif));
        assert_eq!(Family::parse("Helvetica"), None);
    }

    #[test]
    fn family_serializes_as_its_name() {
        let face = Face {
            family: Family::PtSans,
            weight: 700,
            italic: true,
        };
        assert_eq!(
            serde_json::to_string(&face).unwrap(),
            r#"{"family":"PT Sans","weight":700,"italic":true}"#
        );
    }
}
