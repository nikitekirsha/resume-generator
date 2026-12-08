//! Small text helpers shared by the parsers.

/// Characters that start a list item when followed by a space or a tab.
const BULLET_MARKS: &[char] = &[
    '\u{2022}', '\u{25cf}', '\u{25aa}', '\u{25e6}', '\u{2023}', '\u{2219}', '\u{b7}', '\u{25a0}',
    '\u{25a1}', '\u{25ba}', '\u{25b8}', '\u{2013}', '\u{2014}', '-', '*', '\u{2192}', '>',
    '\u{f0b7}', '\u{f0a7}', '\u{2043}',
];

/// The text of a list item without its marker (`•`, `-`, `*`, `–`, `1.`, `a)`), if `line` is one.
pub(crate) fn strip_bullet(line: &str) -> Option<&str> {
    let mut chars = line.chars();
    let first = chars.next()?;
    let rest = chars.as_str();
    if BULLET_MARKS.contains(&first) && rest.starts_with([' ', '\t']) {
        let item = rest.trim_start_matches([' ', '\t']);
        return (!item.is_empty()).then_some(item);
    }
    // 1. text, 1) text, (1) text
    let digits: usize = line.chars().take_while(char::is_ascii_digit).count();
    if (1..=2).contains(&digits) {
        let after = &line[digits..];
        for marker in [". ", ") "] {
            if let Some(item) = after.strip_prefix(marker) {
                let item = item.trim_start();
                // "2021. " is not a list item, and neither is "3. 2021".
                if !item.is_empty() && !item.starts_with(|c: char| c.is_ascii_digit()) {
                    return Some(item);
                }
            }
        }
    }
    None
}

/// The number of words, as the rest of the app counts them.
pub(crate) fn word_count(text: &str) -> usize {
    rg_model::count_words(text)
}

/// Whether every letter is an uppercase one and there are at least two.
pub(crate) fn is_all_caps(text: &str) -> bool {
    let letters: Vec<char> = text.chars().filter(|c| c.is_alphabetic()).collect();
    letters.len() >= 2 && letters.iter().all(|c| c.is_uppercase())
}

/// `ALEX MORGAN` as `Alex Morgan`; hyphens and apostrophes start a new capital.
pub(crate) fn title_case(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut start = true;
    for c in text.chars() {
        if c.is_alphabetic() {
            if start {
                out.extend(c.to_uppercase());
            } else {
                out.extend(c.to_lowercase());
            }
            start = false;
        } else {
            out.push(c);
            start = !(c.is_ascii_digit() || c == '.' || c == '+' || c == '#');
        }
    }
    out
}

/// Parts of `text` between any of `separators`, ignoring separators inside brackets; empty parts
/// are dropped and parts are trimmed.
pub(crate) fn split_outside_brackets<'a>(text: &'a str, separators: &[char]) -> Vec<&'a str> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut start = 0;
    for (i, c) in text.char_indices() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = (depth - 1).max(0),
            c if depth == 0 && separators.contains(&c) => {
                parts.push(&text[start..i]);
                start = i + c.len_utf8();
            }
            _ => {}
        }
    }
    parts.push(&text[start..]);
    parts
        .into_iter()
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect()
}

/// `Label: rest` with a short label; the label and the rest, trimmed.
pub(crate) fn split_label(text: &str) -> Option<(&str, &str)> {
    let colon = text.find(':')?;
    let (label, rest) = text.split_at(colon);
    let rest = &rest[1..];
    let label = label.trim();
    let valid_label = !label.is_empty()
        && word_count(label) <= 4
        && label.chars().count() <= 40
        && !label.contains(['@', '/', '\t', ','])
        && !label.chars().any(|c| c.is_ascii_digit());
    // "https://..." is not a label, and neither is "10:30".
    let rest_ok = !rest.starts_with("//") && !rest.trim().is_empty();
    (valid_label && rest_ok).then(|| (label, rest.trim()))
}

/// Joins wrapped lines into one paragraph; a trailing hyphen joins the word halves.
pub(crate) fn join_wrapped(lines: &[&str]) -> String {
    let mut out = String::new();
    for line in lines {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if out.is_empty() {
            out.push_str(line);
        } else if out.ends_with('-')
            && out[..out.len() - 1]
                .chars()
                .last()
                .is_some_and(char::is_alphabetic)
            && line.starts_with(char::is_lowercase)
        {
            out.pop();
            out.push_str(line);
        } else {
            out.push(' ');
            out.push_str(line);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_markers_and_numbers_are_stripped() {
        let cases = [
            ("- Led a team", Some("Led a team")),
            ("\u{2022}\tLed a team", Some("Led a team")),
            ("* Led", Some("Led")),
            ("\u{2013} Led", Some("Led")),
            ("1. Led", Some("Led")),
            ("2) Led", Some("Led")),
            ("2021. Led", None),
            ("-Led", None),
            ("Led", None),
            ("2012 \u{2013} 2016", None),
        ];
        for (line, expected) in cases {
            assert_eq!(strip_bullet(line), expected, "{line}");
        }
    }

    #[test]
    fn capitals_are_turned_into_a_name() {
        assert_eq!(title_case("ALEX MORGAN"), "Alex Morgan");
        assert_eq!(title_case("ANNA-MARIA O'NEIL"), "Anna-Maria O'Neil");
        assert!(is_all_caps("SENIOR DATA ENGINEER"));
        assert!(!is_all_caps("Senior Data Engineer"));
    }

    #[test]
    fn splitting_keeps_bracketed_commas() {
        assert_eq!(
            split_outside_brackets("AWS (S3, EC2), GCP, Docker", &[',']),
            ["AWS (S3, EC2)", "GCP", "Docker"]
        );
    }

    #[test]
    fn labels_are_short_and_urls_are_not_labels() {
        assert_eq!(
            split_label("Languages: Python, SQL"),
            Some(("Languages", "Python, SQL"))
        );
        assert_eq!(split_label("https://example.com"), None);
        assert_eq!(split_label("Time 10:30 start"), None);
    }

    #[test]
    fn wrapped_lines_join_with_a_space_and_hyphenated_words_without() {
        assert_eq!(join_wrapped(&["one two", "three"]), "one two three");
        assert_eq!(join_wrapped(&["data-", "base"]), "database");
        assert_eq!(join_wrapped(&["well-", "Known"]), "well- Known");
    }
}
