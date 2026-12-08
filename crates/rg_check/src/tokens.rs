//! Splitting text into comparable tokens.
//!
//! Matching is case- and punctuation-insensitive and tolerant of plural endings: both the text
//! and the vocabulary go through the same tokenizer, so a stem only has to be consistent, not
//! linguistically correct.

/// A word of a text: as written, and in the form used for comparison.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Token {
    /// The word as written.
    pub raw: String,
    /// Lowercase, without a plural ending.
    pub stem: String,
}

/// Splits `text` into words. Letters and digits form words; `+` and `#` stay in a word after a
/// letter or digit (`C++`, `C#`), every other character separates words (so `Node.js` is `node`
/// and `js`, `CI/CD` is `ci` and `cd`).
pub(crate) fn tokenize(text: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    for c in text.chars() {
        let continues = c.is_alphanumeric()
            || (matches!(c, '+' | '#')
                && current
                    .chars()
                    .last()
                    .is_some_and(|p| p.is_alphanumeric() || p == '+'));
        if continues {
            current.push(c);
        } else if !current.is_empty() {
            tokens.push(token(std::mem::take(&mut current)));
        }
    }
    if !current.is_empty() {
        tokens.push(token(current));
    }
    tokens
}

fn token(raw: String) -> Token {
    let stem = stem(&raw.to_lowercase());
    Token { raw, stem }
}

/// Drops a plural ending: `pipelines` to `pipeline`, `technologies` to `technology`,
/// `processes` to `process`. Short words, words with digits or symbols and words ending in `ss`,
/// `us` or `is` stay as they are.
fn stem(word: &str) -> String {
    let len = word.chars().count();
    let plain = word.chars().all(char::is_alphabetic);
    if len <= 3 || !plain {
        return word.to_owned();
    }
    if let Some(base) = word.strip_suffix("ies") {
        return format!("{base}y");
    }
    for suffix in ["sses", "ches", "shes", "xes"] {
        if let Some(base) = word.strip_suffix("es").filter(|_| word.ends_with(suffix)) {
            return base.to_owned();
        }
    }
    match word.strip_suffix('s') {
        Some(base) if !word.ends_with("ss") && !word.ends_with("us") && !word.ends_with("is") => {
            base.to_owned()
        }
        _ => word.to_owned(),
    }
}

/// Whether the stems of `needle` appear in `haystack` as consecutive words.
pub(crate) fn contains_phrase(haystack: &[Token], needle: &[Token]) -> bool {
    !needle.is_empty()
        && haystack
            .windows(needle.len())
            .any(|window| window.iter().zip(needle).all(|(a, b)| a.stem == b.stem))
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    fn stems(text: &str) -> Vec<String> {
        tokenize(text).into_iter().map(|t| t.stem).collect()
    }

    #[test]
    fn punctuation_separates_words_and_case_is_ignored() {
        assert_eq!(
            stems("Node.js, CI/CD; (Spark)"),
            ["node", "js", "ci", "cd", "spark"]
        );
    }

    #[test]
    fn plus_and_hash_stay_in_a_word() {
        assert_eq!(stems("C++ and C# or F#"), ["c++", "and", "c#", "or", "f#"]);
    }

    #[test]
    fn plural_endings_are_dropped() {
        let cases = [
            ("pipelines", "pipeline"),
            ("technologies", "technology"),
            ("processes", "process"),
            ("databases", "database"),
            ("business", "business"),
            ("redis", "redis"),
            ("aws", "aws"),
            ("status", "status"),
        ];
        for (word, expected) in cases {
            assert_eq!(stems(word), [expected], "{word}");
        }
    }

    #[test]
    fn raw_words_keep_their_case() {
        assert_eq!(tokenize("Go Rust")[0].raw, "Go");
    }

    #[test]
    fn a_phrase_is_found_only_as_consecutive_words() {
        let text = tokenize("We use machine learning daily");
        assert!(contains_phrase(&text, &tokenize("Machine Learnings")));
        assert!(!contains_phrase(&text, &tokenize("learning machine")));
        assert!(!contains_phrase(&text, &[]));
    }
}
