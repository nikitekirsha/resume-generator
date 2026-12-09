//! Where the caret goes for the keys that move it by a character or a word, and what a double
//! click selects. Offsets are byte offsets into the text, always on a character boundary.

use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation as _;

/// The start of the character before `at`: a user-perceived character, so an emoji or a letter
/// with a combining mark moves as one. 0 at the start.
pub fn previous_character(text: &str, at: usize) -> usize {
    text.grapheme_indices(true)
        .map(|(start, _)| start)
        .take_while(|start| *start < at)
        .last()
        .unwrap_or(0)
}

/// The end of the character at `at`; the length of `text` at the end.
pub fn next_character(text: &str, at: usize) -> usize {
    text.grapheme_indices(true)
        .map(|(start, grapheme)| start + grapheme.len())
        .find(|end| *end > at)
        .unwrap_or(text.len())
}

/// The start of the word before `at`: spaces are skipped, then the run of letters and digits
/// (or one punctuation character) before them.
pub fn previous_word_start(text: &str, at: usize) -> usize {
    let mut index = at.min(text.len());
    while index > 0 && class_before(text, index) == Class::Space {
        index = previous_character(text, index);
    }
    if index == 0 {
        return 0;
    }
    if class_before(text, index) == Class::Punctuation {
        return previous_character(text, index);
    }
    while index > 0 && class_before(text, index) == Class::Word {
        index = previous_character(text, index);
    }
    index
}

/// The end of the word after `at`: spaces are skipped, then the run of letters and digits (or
/// one punctuation character) after them.
pub fn next_word_end(text: &str, at: usize) -> usize {
    let mut index = at.min(text.len());
    while index < text.len() && class_at(text, index) == Class::Space {
        index = next_character(text, index);
    }
    if index >= text.len() {
        return text.len();
    }
    if class_at(text, index) == Class::Punctuation {
        return next_character(text, index);
    }
    while index < text.len() && class_at(text, index) == Class::Word {
        index = next_character(text, index);
    }
    index
}

/// What a double click at `at` selects: the run of letters and digits around it, or the run of
/// spaces, or the punctuation character it lands on. A click just after a word selects that
/// word.
pub fn word_at(text: &str, at: usize) -> Range<usize> {
    if text.is_empty() {
        return 0..0;
    }
    let mut index = at.min(text.len());
    if index == text.len()
        || (index > 0
            && class_at(text, index) != Class::Word
            && class_before(text, index) == Class::Word)
    {
        index = previous_character(text, index);
    }
    let class = class_at(text, index);
    let same = |at: usize| class != Class::Punctuation && class_at(text, at) == class;
    let mut start = index;
    while start > 0 && same(previous_character(text, start)) {
        start = previous_character(text, start);
    }
    let mut end = next_character(text, index);
    while end < text.len() && same(end) {
        end = next_character(text, end);
    }
    start..end
}

/// What a character is for word moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    /// A letter, a digit, a mark or an underscore.
    Word,
    /// A space, a tab or a line break.
    Space,
    /// Anything else.
    Punctuation,
}

fn class_of(character: char) -> Class {
    if character.is_alphanumeric() || character == '_' || is_mark(character) {
        Class::Word
    } else if character.is_whitespace() {
        Class::Space
    } else {
        Class::Punctuation
    }
}

/// Whether `character` is a combining mark, which belongs to the letter before it.
fn is_mark(character: char) -> bool {
    matches!(u32::from(character), 0x0300..=0x036F | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0xFE20..=0xFE2F)
}

fn class_at(text: &str, at: usize) -> Class {
    text[at..].chars().next().map_or(Class::Space, class_of)
}

fn class_before(text: &str, at: usize) -> Class {
    text[previous_character(text, at)..]
        .chars()
        .next()
        .map_or(Class::Space, class_of)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_character_with_a_combining_mark_moves_as_one() {
        let text = "ae\u{301}b";
        assert_eq!(next_character(text, 1), 4);
        assert_eq!(previous_character(text, 4), 1);
        assert_eq!(previous_character(text, 0), 0);
        assert_eq!(next_character(text, text.len()), text.len());
    }

    #[test]
    fn word_moves_skip_spaces_then_a_word_or_one_punctuation_mark() {
        let text = "Led a team, of 12.";
        assert_eq!(next_word_end(text, 0), 3);
        assert_eq!(next_word_end(text, 3), 5);
        assert_eq!(next_word_end(text, 10), 11, "a comma is a word of its own");
        assert_eq!(previous_word_start(text, 10), 6);
        assert_eq!(previous_word_start(text, 11), 10);
        assert_eq!(previous_word_start(text, 3), 0);
        assert_eq!(next_word_end(text, text.len()), text.len());
    }

    #[test]
    fn a_double_click_selects_the_word_around_it() {
        let text = "Built a pipeline, fast";
        assert_eq!(word_at(text, 10), 8..16);
        assert_eq!(word_at(text, 16), 8..16, "just after a word: that word");
        assert_eq!(word_at(text, 7), 6..7);
        assert_eq!(word_at(text, text.len()), 18..22);
        assert_eq!(word_at("", 0), 0..0);
        assert_eq!(word_at("Grüße aus Köln", 4), 0..7);
    }
}
