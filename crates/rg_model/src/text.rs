//! Localized text.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::lang::LangTag;

/// A string per language. A missing or empty entry means "not translated".
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Text(BTreeMap<LangTag, String>);

impl Text {
    /// A text without any language.
    pub fn new() -> Self {
        Self::default()
    }

    /// A text with one language.
    pub fn of(lang: &LangTag, value: &str) -> Self {
        let mut text = Self::new();
        text.set(lang.clone(), value.to_owned());
        text
    }

    /// The string in `lang`; empty strings count as missing.
    pub fn get(&self, lang: &LangTag) -> Option<&str> {
        self.get_raw(lang).filter(|s| !s.is_empty())
    }

    /// The string in `lang` exactly as stored, including an empty one.
    pub fn get_raw(&self, lang: &LangTag) -> Option<&str> {
        self.0.get(lang).map(String::as_str)
    }

    /// The string in `lang`, or the one in `primary` when `lang` has none.
    ///
    /// The flag is true only for a fallback: `lang` is missing and `primary` has a string.
    /// A text empty in both languages gives `("", false)`.
    pub fn get_or_fallback(&self, lang: &LangTag, primary: &LangTag) -> (&str, bool) {
        match (self.get(lang), self.get(primary)) {
            (Some(own), _) => (own, false),
            (None, Some(fallback)) => (fallback, true),
            (None, None) => ("", false),
        }
    }

    /// Stores the string for `lang`, replacing any previous one.
    pub fn set(&mut self, lang: LangTag, value: String) {
        self.0.insert(lang, value);
    }

    /// Drops the string for `lang` and returns it.
    pub fn remove(&mut self, lang: &LangTag) -> Option<String> {
        self.0.remove(lang)
    }

    /// Whether `lang` has a non-empty string.
    pub fn is_translated(&self, lang: &LangTag) -> bool {
        self.get(lang).is_some()
    }

    /// Whether no language is stored at all.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The stored languages and strings in tag order.
    pub fn iter(&self) -> impl Iterator<Item = (&LangTag, &str)> {
        self.0.iter().map(|(lang, s)| (lang, s.as_str()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lang(s: &str) -> LangTag {
        s.parse().unwrap()
    }

    #[test]
    fn missing_and_empty_strings_are_not_translated() {
        let mut text = Text::of(&lang("en"), "Hello");
        text.set(lang("de"), String::new());
        assert!(text.is_translated(&lang("en")));
        assert!(!text.is_translated(&lang("de")));
        assert!(!text.is_translated(&lang("fr")));
        assert_eq!(text.get(&lang("de")), None);
        assert_eq!(text.get_raw(&lang("de")), Some(""));
    }

    #[test]
    fn fallback_uses_the_primary_language_and_says_so() {
        let mut text = Text::of(&lang("en"), "Hello");
        assert_eq!(
            text.get_or_fallback(&lang("de"), &lang("en")),
            ("Hello", true)
        );
        text.set(lang("de"), "Hallo".into());
        assert_eq!(
            text.get_or_fallback(&lang("de"), &lang("en")),
            ("Hallo", false)
        );
        assert_eq!(
            text.get_or_fallback(&lang("en"), &lang("en")),
            ("Hello", false)
        );
    }

    #[test]
    fn text_empty_in_both_languages_is_not_a_fallback() {
        let text = Text::new();
        assert_eq!(text.get_or_fallback(&lang("de"), &lang("en")), ("", false));
    }

    #[test]
    fn remove_drops_one_language() {
        let mut text = Text::of(&lang("en"), "Hello");
        text.set(lang("de"), "Hallo".into());
        assert_eq!(text.remove(&lang("de")), Some("Hallo".to_owned()));
        assert_eq!(text.remove(&lang("de")), None);
        assert!(!text.is_empty());
    }
}

/// Counts the words of `text`: runs of non-space characters that hold at least one letter or
/// digit. Bullet markers, dashes and separators such as "·" or "|" are not words.
pub fn count_words(text: &str) -> usize {
    text.split_whitespace()
        .filter(|token| token.chars().any(char::is_alphanumeric))
        .count()
}

#[cfg(test)]
mod word_count_tests {
    use super::count_words;

    #[test]
    fn words_hold_a_letter_or_digit_and_markers_do_not_count() {
        assert_eq!(count_words("- Led a team of four · 2021 – 2023 | •"), 7);
        assert_eq!(count_words("  "), 0);
        assert_eq!(count_words("Ünïcödé слова 4h"), 3);
    }
}
