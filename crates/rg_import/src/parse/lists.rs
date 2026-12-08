//! Sections that are not dated entries: skills, languages, plain lists and prose.

use super::model::{ParsedGroup, ParsedLanguage};
use super::util::{join_wrapped, split_label, split_outside_brackets, strip_bullet, word_count};
use super::vocab::{is_language_name, is_level};
use crate::line::{Hint, Line};

/// Separators between skills written in one line.
const SKILL_SEPARATORS: &[char] = &[',', ';', '\u{b7}', '|', '\u{2022}', '\t', '\u{25cf}'];

fn item_text(line: &Line) -> &str {
    let text = line.text.trim();
    strip_bullet(text).unwrap_or(text)
}

/// What a skills section held.
#[derive(Debug, Default)]
pub(crate) struct SkillsResult {
    pub groups: Vec<ParsedGroup>,
    pub unmatched: Vec<String>,
}

/// Skills as `Label: a, b, c` groups and loose items; loose items form one group without a
/// label, in the place where they appear.
pub(crate) fn parse_skills(lines: &[&Line]) -> SkillsResult {
    let mut result = SkillsResult::default();
    let mut loose: Option<usize> = None;
    for line in lines {
        let text = item_text(line);
        if let Some((label, rest)) = split_label(text) {
            let skills = split_skills(rest);
            if !skills.is_empty() {
                result.groups.push(ParsedGroup {
                    label: label.to_owned(),
                    skills,
                });
                loose = None;
                continue;
            }
        }
        let skills = split_skills(text);
        let separated = text.contains(SKILL_SEPARATORS);
        let is_item_line = separated || word_count(text) <= 4;
        if skills.is_empty() || !is_item_line {
            // A sentence is not a skill; if it follows a group it continues its label.
            result.unmatched.push(text.to_owned());
            continue;
        }
        let index = *loose.get_or_insert_with(|| {
            result.groups.push(ParsedGroup::default());
            result.groups.len() - 1
        });
        result.groups[index].skills.extend(skills);
    }
    result
}

fn split_skills(text: &str) -> Vec<String> {
    split_outside_brackets(text, SKILL_SEPARATORS)
        .into_iter()
        .map(|s| s.trim_end_matches('.').trim().to_owned())
        .filter(|s| !s.is_empty())
        .collect()
}

/// What a languages section held.
#[derive(Debug, Default)]
pub(crate) struct LanguagesResult {
    pub items: Vec<ParsedLanguage>,
    pub unmatched: Vec<String>,
}

/// Spoken languages with their levels: `English (fluent)`, `German: native`, `French - B2`,
/// `Spanish basic`, or `English, fluent` as two pieces.
pub(crate) fn parse_languages(lines: &[&Line]) -> LanguagesResult {
    let mut result = LanguagesResult::default();
    for line in lines {
        let text = item_text(line);
        let pieces = split_outside_brackets(text, &['\u{b7}', '|', '\u{2022}', '\t', ';', ',']);
        for piece in pieces {
            // "English, fluent" arrives as two pieces: a level belongs to the language before it.
            if is_level(piece)
                && let Some(last) = result.items.last_mut()
                && last.level.is_empty()
            {
                piece.clone_into(&mut last.level);
                continue;
            }
            match language_item(piece) {
                Some(item) => result.items.push(item),
                None => result.unmatched.push(piece.to_owned()),
            }
        }
    }
    result
}

fn language_item(piece: &str) -> Option<ParsedLanguage> {
    let piece = piece.trim();
    if piece.is_empty() {
        return None;
    }
    if let Some(open) = piece.rfind('(')
        && piece.ends_with(')')
    {
        let language = piece[..open].trim();
        let level = piece[open + 1..piece.len() - 1].trim();
        return (!language.is_empty() && word_count(language) <= 3).then(|| ParsedLanguage {
            language: language.to_owned(),
            level: level.to_owned(),
        });
    }
    for separator in [':', '\u{2013}', '\u{2014}', '-'] {
        if let Some((language, level)) = piece.split_once(separator)
            && word_count(language) <= 3
            && !language.trim().is_empty()
            && !level.trim().is_empty()
        {
            return Some(ParsedLanguage {
                language: language.trim().to_owned(),
                level: level.trim().to_owned(),
            });
        }
    }
    let words: Vec<&str> = piece.split_whitespace().collect();
    for level_words in [2usize, 1] {
        if words.len() > level_words {
            let (language, level) = words.split_at(words.len() - level_words);
            let level = level.join(" ");
            if is_level(&level) {
                return Some(ParsedLanguage {
                    language: language.join(" "),
                    level,
                });
            }
        }
    }
    (words.len() <= 2 && (is_language_name(piece) || piece.starts_with(char::is_uppercase))).then(
        || ParsedLanguage {
            language: piece.to_owned(),
            level: String::new(),
        },
    )
}

/// The items of a plain list and whether they were written in one line.
pub(crate) fn parse_items(lines: &[&Line]) -> (Vec<String>, bool) {
    let mut items = Vec::new();
    let mut separated_only = !lines.is_empty();
    for line in lines {
        let text = item_text(line);
        let is_bullet = strip_bullet(line.text.trim()).is_some() || line.hint == Hint::Bullet;
        let parts = split_outside_brackets(text, SKILL_SEPARATORS);
        if !is_bullet && parts.len() >= 2 {
            items.extend(parts.into_iter().map(str::to_owned));
        } else {
            separated_only = false;
            items.push(text.to_owned());
        }
    }
    (items, separated_only && lines.len() == 1)
}

/// Prose: wrapped lines joined into one paragraph.
pub(crate) fn parse_prose(lines: &[&Line]) -> String {
    let texts: Vec<&str> = lines.iter().map(|l| item_text(l)).collect();
    join_wrapped(&texts)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(texts: &[&str]) -> Vec<Line> {
        texts.iter().map(|t| Line::plain(t)).collect()
    }

    fn skills(texts: &[&str]) -> SkillsResult {
        let owned = lines(texts);
        let refs: Vec<&Line> = owned.iter().collect();
        parse_skills(&refs)
    }

    fn languages(texts: &[&str]) -> Vec<(String, String)> {
        let owned = lines(texts);
        let refs: Vec<&Line> = owned.iter().collect();
        parse_languages(&refs)
            .items
            .into_iter()
            .map(|i| (i.language, i.level))
            .collect()
    }

    #[test]
    fn labelled_skill_lines_make_groups_and_a_bare_line_one_unlabelled_group() {
        let result = skills(&["Languages: Python, SQL", "Cloud: AWS (S3, EC2), GCP"]);
        assert_eq!(result.groups[0].label, "Languages");
        assert_eq!(result.groups[1].skills, ["AWS (S3, EC2)", "GCP"]);
        let bare = skills(&["Python, SQL \u{b7} Go | Rust"]);
        assert_eq!(bare.groups.len(), 1);
        assert_eq!(bare.groups[0].label, "");
        assert_eq!(bare.groups[0].skills, ["Python", "SQL", "Go", "Rust"]);
    }

    #[test]
    fn a_bulleted_skill_list_is_one_group_and_a_sentence_is_unmatched() {
        let result = skills(&[
            "- Python",
            "- SQL",
            "I like building things that last for many years",
        ]);
        assert_eq!(result.groups[0].skills, ["Python", "SQL"]);
        assert_eq!(result.unmatched.len(), 1);
    }

    #[test]
    fn language_levels_are_read_in_every_common_form() {
        let expected = vec![
            ("English".to_owned(), "fluent".to_owned()),
            ("German".to_owned(), "native".to_owned()),
            ("French".to_owned(), "B2".to_owned()),
            ("Spanish".to_owned(), "basic".to_owned()),
        ];
        assert_eq!(
            languages(&["English (fluent) \u{b7} German: native | French - B2, Spanish basic"]),
            expected
        );
        assert_eq!(
            languages(&[
                "English, fluent",
                "German \u{2013} native",
                "French (B2)",
                "- Spanish basic"
            ]),
            expected
        );
    }

    #[test]
    fn a_language_without_a_level_keeps_an_empty_level() {
        assert_eq!(
            languages(&["Russian"]),
            [("Russian".to_owned(), String::new())]
        );
    }

    #[test]
    fn items_in_one_line_are_marked_as_in_a_row() {
        let owned = lines(&["Hiking, Chess, Photography"]);
        let refs: Vec<&Line> = owned.iter().collect();
        assert_eq!(
            parse_items(&refs),
            (
                vec![
                    "Hiking".to_owned(),
                    "Chess".to_owned(),
                    "Photography".to_owned()
                ],
                true
            )
        );
    }
}
