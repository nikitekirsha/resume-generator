//! Text with bold parts and links, for the fields that hold sentences.

use std::fmt;
use std::ops::{Deref, Range};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// How a part of a text looks and where it leads.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextStyle {
    /// Bold.
    pub bold: bool,
    /// The address the text links to, as typed.
    pub link: Option<String>,
}

impl TextStyle {
    /// Neither bold nor a link.
    pub const PLAIN: Self = Self {
        bold: false,
        link: None,
    };

    fn is_plain(&self) -> bool {
        self == &Self::PLAIN
    }
}

/// A string whose parts may be bold or links. It reads as its plain string; two texts are equal
/// when both the characters and their styles are.
///
/// In files a text without styles is a plain string, any other a list of pieces:
/// `["Cut costs ", {"text": "by 40%", "bold": true}]`.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct StyledText {
    text: String,
    /// The styled parts in order: not empty, not overlapping, none plain, and no two that touch
    /// have the same style.
    spans: Vec<(Range<usize>, TextStyle)>,
}

impl StyledText {
    /// The plain string.
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// Whether any part is bold or a link.
    pub fn is_styled(&self) -> bool {
        !self.spans.is_empty()
    }

    /// Adds `text` in `style` to the end. A link without an address is no link.
    pub fn push(&mut self, text: &str, mut style: TextStyle) {
        let start = self.text.len();
        self.text.push_str(text);
        let end = self.text.len();
        style.link = style.link.filter(|link| !link.is_empty());
        if start == end || style.is_plain() {
            return;
        }
        match self.spans.last_mut() {
            Some((range, last)) if range.end == start && *last == style => range.end = end,
            _ => self.spans.push((start..end, style)),
        }
    }

    /// Adds `other` to the end.
    pub fn append(&mut self, other: &Self) {
        for (_, text, style) in other.pieces() {
            self.push(text, style.clone());
        }
    }

    /// The parts of one style each in order, with their byte ranges; they cover the whole text.
    pub fn pieces(&self) -> impl Iterator<Item = (Range<usize>, &str, &TextStyle)> {
        let mut bounds = Vec::with_capacity(self.spans.len() * 2 + 1);
        let mut end = 0;
        for (range, style) in &self.spans {
            bounds.push((end..range.start, &TextStyle::PLAIN));
            bounds.push((range.clone(), style));
            end = range.end;
        }
        bounds.push((end..self.text.len(), &TextStyle::PLAIN));
        bounds
            .into_iter()
            .filter(|(range, _)| !range.is_empty())
            .map(|(range, style)| (range.clone(), &self.text[range], style))
    }

    /// The part in the byte range `range`; `None` when it is not a range of characters.
    pub fn slice(&self, range: Range<usize>) -> Option<Self> {
        self.text.get(range.clone())?;
        let mut part = Self::default();
        for (at, _, style) in self.pieces() {
            let (start, end) = (at.start.max(range.start), at.end.min(range.end));
            if start < end {
                part.push(&self.text[start..end], style.clone());
            }
        }
        Some(part)
    }

    /// Puts `with` in place of the byte range `range`; nothing when it is not a range of
    /// characters.
    pub fn replace(&mut self, range: Range<usize>, with: &Self) {
        let (Some(mut text), Some(after)) = (
            self.slice(0..range.start),
            self.slice(range.end..self.text.len()),
        ) else {
            return;
        };
        text.append(with);
        text.append(&after);
        *self = text;
    }

    /// The style text typed over `range` takes: that of the text it replaces, else of the
    /// character before the caret, or after it at the start. A link goes on only inside it.
    pub fn typing_style(&self, range: &Range<usize>) -> TextStyle {
        let at = |offset: usize| {
            self.spans
                .iter()
                .find(|(span, _)| span.contains(&offset))
                .map_or(&TextStyle::PLAIN, |(_, style)| style)
        };
        let (first, last) = if range.is_empty() {
            (range.start.checked_sub(1), range.end)
        } else {
            (Some(range.start), range.end - 1)
        };
        let first = first.map(at);
        TextStyle {
            bold: first.unwrap_or_else(|| at(last)).bold,
            link: first
                .and_then(|style| style.link.clone())
                .filter(|link| at(last).link.as_ref() == Some(link)),
        }
    }

    /// Whether every character of `range` is bold.
    pub fn is_bold(&self, range: &Range<usize>) -> bool {
        !range.is_empty()
            && self
                .pieces()
                .filter(|(at, _, _)| at.start < range.end && range.start < at.end)
                .all(|(_, _, style)| style.bold)
    }

    /// Makes `range` bold, or not.
    pub fn set_bold(&mut self, range: &Range<usize>, bold: bool) {
        self.restyle(range, |style| style.bold = bold);
    }

    /// The first link that `range` touches: its whole range and its address.
    pub fn link_in(&self, range: &Range<usize>) -> Option<(Range<usize>, &str)> {
        let mut found: Option<(Range<usize>, &str)> = None;
        for (at, _, style) in self.pieces() {
            let link = style.link.as_deref();
            match (&mut found, link) {
                // A bold word inside a link splits its pieces, not the link.
                (Some((whole, address)), Some(link))
                    if whole.end == at.start && *address == link =>
                {
                    whole.end = at.end;
                }
                (Some((whole, _)), _) if range.start < whole.end => break,
                (_, Some(link)) if at.start < range.end => found = Some((at, link)),
                _ => {}
            }
        }
        found.filter(|(whole, _)| whole.start < range.end && range.start < whole.end)
    }

    /// Links `range` to `address`; `None` takes the links in it away.
    pub fn set_link(&mut self, range: &Range<usize>, address: Option<&str>) {
        self.restyle(range, |style| style.link = address.map(str::to_owned));
    }

    /// The addresses the text links to, in order, each link once.
    pub fn links(&self) -> impl Iterator<Item = &str> {
        let mut last = (0, None);
        self.spans.iter().filter_map(move |(range, style)| {
            let link = style.link.as_deref();
            let goes_on = last == (range.start, link);
            last = (range.end, link);
            link.filter(|_| !goes_on)
        })
    }

    /// The text without the spaces around it.
    pub fn trimmed(&self) -> Self {
        let start = self.text.len() - self.text.trim_start().len();
        let end = self.text.trim_end().len();
        self.slice(start..end.max(start)).unwrap_or_default()
    }

    fn restyle(&mut self, range: &Range<usize>, change: impl Fn(&mut TextStyle)) {
        let Some(part) = self.slice(range.clone()) else {
            return;
        };
        let mut restyled = Self::default();
        for (_, text, style) in part.pieces() {
            let mut style = style.clone();
            change(&mut style);
            restyled.push(text, style);
        }
        self.replace(range.clone(), &restyled);
    }
}

impl Deref for StyledText {
    type Target = str;

    fn deref(&self) -> &str {
        &self.text
    }
}

impl From<String> for StyledText {
    fn from(text: String) -> Self {
        Self {
            text,
            spans: Vec::new(),
        }
    }
}

impl From<&str> for StyledText {
    fn from(text: &str) -> Self {
        text.to_owned().into()
    }
}

impl PartialEq<str> for StyledText {
    fn eq(&self, other: &str) -> bool {
        !self.is_styled() && self.text == other
    }
}

impl PartialEq<&str> for StyledText {
    fn eq(&self, other: &&str) -> bool {
        self == *other
    }
}

impl fmt::Display for StyledText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.text.fmt(f)
    }
}

impl fmt::Debug for StyledText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_styled() {
            f.debug_list().entries(self.pieces()).finish()
        } else {
            self.text.fmt(f)
        }
    }
}

/// A text as files hold it.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Stored {
    Plain(String),
    Pieces(Vec<Piece>),
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Piece {
    Plain(String),
    Styled {
        text: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        bold: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        link: Option<String>,
    },
}

impl Serialize for StyledText {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if !self.is_styled() {
            return serializer.serialize_str(&self.text);
        }
        serializer.collect_seq(self.pieces().map(|(_, text, style)| {
            if style.is_plain() {
                Piece::Plain(text.to_owned())
            } else {
                Piece::Styled {
                    text: text.to_owned(),
                    bold: style.bold,
                    link: style.link.clone(),
                }
            }
        }))
    }
}

impl<'de> Deserialize<'de> for StyledText {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let pieces = match Stored::deserialize(deserializer)? {
            Stored::Plain(text) => return Ok(text.into()),
            Stored::Pieces(pieces) => pieces,
        };
        let mut styled = Self::default();
        for piece in pieces {
            match piece {
                Piece::Plain(text) => styled.push(&text, TextStyle::PLAIN),
                Piece::Styled { text, bold, link } => styled.push(&text, TextStyle { bold, link }),
            }
        }
        Ok(styled)
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    /// `text` with `[bold]` parts and `<links>` to `x.io`.
    fn styled(text: &str) -> StyledText {
        let mut styled = StyledText::default();
        let mut style = TextStyle::PLAIN;
        for part in text.split_inclusive(['[', ']', '<', '>']) {
            let mark = part.chars().last().filter(|c| "[]<>".contains(*c));
            styled.push(part.trim_end_matches(['[', ']', '<', '>']), style.clone());
            match mark {
                Some('[') => style.bold = true,
                Some(']') => style.bold = false,
                Some('<') => style.link = Some("x.io".to_owned()),
                Some('>') => style.link = None,
                _ => {}
            }
        }
        styled
    }

    #[test]
    fn bold_covers_exactly_the_chosen_range_and_goes_away_again() {
        let mut text = StyledText::from("Cut costs by half");
        text.set_bold(&(4..9), true);
        assert_eq!(text, styled("Cut [costs] by half"));
        assert!(text.is_bold(&(4..9)) && !text.is_bold(&(3..9)));
        text.set_bold(&(9..12), true);
        assert_eq!(text, styled("Cut [costs by] half"));
        text.set_bold(&(0..17), false);
        assert_eq!(text, "Cut costs by half");
    }

    #[test]
    fn a_link_with_a_bold_word_is_one_link() {
        let text = styled("See <my [new] site> and <this>");
        assert_eq!(text.link_in(&(8..9)), Some((4..15, "x.io")));
        assert_eq!(text.link_in(&(0..30)), Some((4..15, "x.io")));
        assert_eq!(text.link_in(&(20..24)), Some((20..24, "x.io")));
        assert_eq!(text.link_in(&(15..20)), None);
        assert_eq!(text.link_in(&(0..4)), None);
    }

    #[test]
    fn a_link_is_taken_away_with_its_bold_words_kept() {
        let mut text = styled("See <my [new] site>");
        text.set_link(&(4..15), None);
        assert_eq!(text, styled("See my [new] site"));
        text.set_link(&(4..6), Some(""));
        assert_eq!(text, styled("See my [new] site"));
    }

    #[test]
    fn slices_and_replacements_keep_the_styles_around_them() {
        let text = styled("Cut [costs] by <half>");
        assert_eq!(text.slice(2..6), Some(styled("t [co]")));
        assert_eq!(StyledText::from("né").slice(0..2), None);
        let mut replaced = text.clone();
        replaced.replace(6..14, &styled("-[x]"));
        assert_eq!(replaced, styled("Cut [co]-[x]<alf>"));
    }

    #[test]
    fn typing_goes_on_in_bold_but_not_in_a_link_after_its_end() {
        let text = styled("Cut [costs] <now>");
        let style = |range: Range<usize>| text.typing_style(&range);
        assert!(style(9..9).bold && !style(4..4).bold);
        assert_eq!(
            style(13..13),
            TextStyle {
                bold: false,
                link: None
            }
        );
        assert_eq!(style(11..11).link.as_deref(), Some("x.io"));
        assert_eq!(style(10..13).link.as_deref(), Some("x.io"));
        assert_eq!(style(9..13).link, None);
        assert!(styled("[Cut] costs").typing_style(&(0..0)).bold);
    }

    #[test]
    fn trimming_drops_the_spaces_around_a_text() {
        assert_eq!(styled(" [ a] b ").trimmed(), styled("[a] b"));
        assert_eq!(styled(" [ ] ").trimmed(), "");
    }

    #[test]
    fn a_text_without_styles_is_stored_as_a_string_and_others_in_pieces() {
        let plain = StyledText::from("Hello");
        assert_eq!(serde_json::to_string(&plain).unwrap(), "\"Hello\"");
        let text = styled("Cut [costs] <now>");
        let json = serde_json::to_value(&text).unwrap();
        assert_eq!(
            json,
            serde_json::json!([
                "Cut ",
                {"text": "costs", "bold": true},
                " ",
                {"text": "now", "link": "x.io"}
            ])
        );
        assert_eq!(serde_json::from_value::<StyledText>(json).unwrap(), text);
    }

    #[test]
    fn pieces_of_the_same_style_are_read_as_one() {
        let text: StyledText = serde_json::from_str(
            r#"["", {"text": "a", "bold": true}, {"text": "b", "bold": true}, {"text": "c"}]"#,
        )
        .unwrap();
        assert_eq!(text, styled("[ab]c"));
    }

    #[test]
    fn links_are_listed_once_each() {
        let text = styled("<my [new] site> and <this>");
        assert_eq!(text.links().count(), 2);
    }
}
