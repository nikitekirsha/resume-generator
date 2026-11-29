//! Which of English, German and Russian a text is written in.

use rg_model::LangTag;

/// A language the importer has vocabulary for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Lang {
    #[default]
    En,
    De,
    Ru,
}

const ENGLISH_WORDS: &[&str] = &[
    "the",
    "and",
    "with",
    "of",
    "for",
    "in",
    "to",
    "a",
    "an",
    "on",
    "at",
    "by",
    "from",
    "as",
    "led",
    "built",
    "managed",
    "developed",
    "experience",
    "worked",
    "team",
    "years",
    "using",
    "skills",
    "present",
    "education",
    "university",
    "responsible",
    "designed",
    "is",
    "was",
];

const GERMAN_WORDS: &[&str] = &[
    "und",
    "der",
    "die",
    "das",
    "mit",
    "für",
    "von",
    "bei",
    "im",
    "zu",
    "ein",
    "eine",
    "den",
    "dem",
    "des",
    "als",
    "auf",
    "aus",
    "durch",
    "über",
    "erfahrung",
    "berufserfahrung",
    "ausbildung",
    "kenntnisse",
    "entwicklung",
    "leitung",
    "aufbau",
    "verantwortlich",
    "heute",
    "sprachen",
    "studium",
    "projekte",
    "werkstudent",
    "umgesetzt",
    "entwickelt",
    "betreut",
];

impl Lang {
    /// The tag of the language.
    pub fn tag(self) -> LangTag {
        LangTag::parse(self.code()).unwrap_or_else(|_| unreachable_tag())
    }

    /// `en`, `de` or `ru`.
    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::De => "de",
            Self::Ru => "ru",
        }
    }

    /// The language of a tag the caller chose; anything but German and Russian is English.
    pub fn from_tag(tag: &LangTag) -> Self {
        match tag.as_str().split('-').next().unwrap_or_default() {
            "de" => Self::De,
            "ru" => Self::Ru,
            _ => Self::En,
        }
    }
}

/// `en` is always a valid tag.
fn unreachable_tag() -> LangTag {
    LangTag::parse("en").expect("en is a valid language tag")
}

/// Guesses the language of `text`: Russian when a third of the letters are Cyrillic, German when
/// more German than English function words occur (or umlauts are frequent), English otherwise.
pub(crate) fn detect(text: &str) -> Lang {
    let letters = text.chars().filter(|c| c.is_alphabetic()).count();
    if letters == 0 {
        return Lang::En;
    }
    let cyrillic = text
        .chars()
        .filter(|c| ('\u{400}'..='\u{4ff}').contains(c))
        .count();
    if cyrillic * 3 >= letters {
        return Lang::Ru;
    }
    let lower = text.to_lowercase();
    let mut english = 0usize;
    let mut german = 0usize;
    for word in lower.split(|c: char| !c.is_alphabetic()) {
        english += usize::from(ENGLISH_WORDS.contains(&word));
        german += usize::from(GERMAN_WORDS.contains(&word));
    }
    let umlauts = lower
        .chars()
        .filter(|c| matches!(c, 'ä' | 'ö' | 'ü' | 'ß'))
        .count();
    if german > english || (german >= 2 && german * 2 >= english && umlauts * 50 > letters) {
        Lang::De
    } else {
        Lang::En
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_language_of_a_resume_text_is_detected() {
        assert_eq!(
            detect("Led a team of four and built the platform with Kafka"),
            Lang::En
        );
        assert_eq!(
            detect(
                "Berufserfahrung\nLeitung eines Teams und Aufbau der Datenplattform für die Abrechnung"
            ),
            Lang::De
        );
        assert_eq!(detect("Опыт работы\nРазработал платформу данных"), Lang::Ru);
        assert_eq!(detect("1234"), Lang::En);
    }
}
