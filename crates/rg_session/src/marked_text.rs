//! Styled text as agents read and write it: `**bold**` and `[words](address)`, as in Markdown.
//! A backslash before `*`, `[`, `]` or a backslash takes the character as it is.

use rg_model::{FieldKind, StyledText, TextStyle};

/// The characters a backslash makes ordinary.
const MARKS: [char; 4] = ['*', '[', ']', '\\'];

/// The text agents read for `text` of a `field`: with marks where the field takes styles, as it
/// is elsewhere.
pub fn text_with_marks(text: &StyledText, field: FieldKind) -> String {
    if !field.is_styled() {
        return text.to_string();
    }
    let mut marked = String::new();
    let mut link: Option<&str> = None;
    for (_, part, style) in text.pieces() {
        if style.link.as_deref() != link {
            close_link(&mut marked, link);
            link = style.link.as_deref();
            if link.is_some() {
                marked.push('[');
            }
        }
        let bold = if style.bold { "**" } else { "" };
        marked.push_str(bold);
        escape(part, &mut marked);
        marked.push_str(bold);
    }
    close_link(&mut marked, link);
    marked
}

fn close_link(marked: &mut String, link: Option<&str>) {
    if let Some(address) = link {
        // A parenthesis would end the address early.
        let address = address.replace('(', "%28").replace(')', "%29");
        marked.push_str("](");
        marked.push_str(&address);
        marked.push(')');
    }
}

/// Adds `text` to `marked` so that nothing in it reads as a mark. A lone asterisk between other
/// characters is none.
fn escape(text: &str, marked: &mut String) {
    let chars: Vec<char> = text.chars().collect();
    for (index, ch) in chars.iter().enumerate() {
        let before = index.checked_sub(1).map(|at| chars[at]);
        let after = chars.get(index + 1);
        let is_mark = match ch {
            '*' => before.is_none_or(|c| c == '*') || after.is_none_or(|c| *c == '*'),
            '\\' => after.is_none_or(|c| MARKS.contains(c)),
            '[' | ']' => true,
            _ => false,
        };
        if is_mark {
            marked.push('\\');
        }
        marked.push(*ch);
    }
}

/// The text an agent wrote for a `field`: marks become styles where the field takes them; what
/// is not a whole mark stays as written.
pub fn text_from_marks(text: &str, field: FieldKind) -> StyledText {
    if !field.is_styled() {
        return text.into();
    }
    let mut styled = StyledText::default();
    read(text, &TextStyle::PLAIN, &mut styled);
    styled
}

fn read(text: &str, style: &TextStyle, into: &mut StyledText) {
    let mut rest = text;
    while let Some(ch) = rest.chars().next() {
        if let Some((inner, after)) = bold_part(rest).filter(|_| !style.bold) {
            let bold = TextStyle {
                bold: true,
                ..style.clone()
            };
            read(inner, &bold, into);
            rest = after;
        } else if let Some((inner, address, after)) =
            link_part(rest).filter(|_| style.link.is_none())
        {
            let link = TextStyle {
                link: Some(address.to_owned()),
                ..style.clone()
            };
            read(inner, &link, into);
            rest = after;
        } else {
            let escaped = rest
                .strip_prefix('\\')
                .and_then(|after| after.chars().next())
                .filter(|next| MARKS.contains(next));
            let (skipped, shown) = escaped.map_or((0, ch), |next| (1, next));
            let end = skipped + shown.len_utf8();
            into.push(&rest[skipped..end], style.clone());
            rest = &rest[end..];
        }
    }
}

/// The inside of the `**bold**` part `text` begins with, and what follows it.
fn bold_part(text: &str) -> Option<(&str, &str)> {
    let inner = text.strip_prefix("**")?;
    let end = find_unescaped(inner, "**").filter(|end| *end > 0)?;
    Some((&inner[..end], &inner[end + 2..]))
}

/// The words and the address of the `[words](address)` part `text` begins with, and what
/// follows it.
fn link_part(text: &str) -> Option<(&str, &str, &str)> {
    let inner = text.strip_prefix('[')?;
    let end = find_unescaped(inner, "]").filter(|end| *end > 0)?;
    let address = inner[end + 1..].strip_prefix('(')?;
    let mut depth = 0;
    let close = address.find(|ch| {
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        depth < 0
    })?;
    let (address, after) = (&address[..close], &address[close + 1..]);
    let whole = !address.is_empty() && !address.contains(char::is_whitespace);
    whole.then_some((&inner[..end], address, after))
}

/// Where `mark` first stands in `text` without a backslash before it.
fn find_unescaped(text: &str, mark: &str) -> Option<usize> {
    let mut escaped = false;
    text.char_indices().find_map(|(at, ch)| {
        let found = !escaped && text[at..].starts_with(mark);
        escaped = !escaped && ch == '\\';
        found.then_some(at)
    })
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    fn read_back(marked: &str) -> String {
        text_with_marks(
            &text_from_marks(marked, FieldKind::Bullet),
            FieldKind::Bullet,
        )
    }

    #[test]
    fn marks_become_styles_and_styles_become_the_same_marks() {
        let marked = "Cut **costs** by [half **in** a year](https://alex.dev/case)";
        let text = text_from_marks(marked, FieldKind::Bullet);
        assert_eq!(text.as_str(), "Cut costs by half in a year");
        assert!(text.is_bold(&(4..9)));
        assert_eq!(
            text.link_in(&(20..21)),
            Some((13..27, "https://alex.dev/case"))
        );
        assert_eq!(text_with_marks(&text, FieldKind::Bullet), marked);
    }

    #[test]
    fn what_is_no_whole_mark_stays_as_written() {
        for text in [
            "2 * 3 * 4",
            "**open",
            "a **** b",
            "see (note)",
            "C:\\temp",
            "",
        ] {
            assert_eq!(text_from_marks(text, FieldKind::Prose), text);
        }
        assert_eq!(
            text_from_marks("[1] [x]() [y](two words)", FieldKind::Prose),
            "[1] [x]() [y](two words)"
        );
    }

    #[test]
    fn characters_that_would_read_as_marks_are_escaped() {
        for text in ["**not bold**", "[a](b.io)", "ends with *", "\\[", "\\"] {
            let plain = StyledText::from(text);
            let marked = text_with_marks(&plain, FieldKind::Item);
            assert_eq!(text_from_marks(&marked, FieldKind::Item), plain, "{marked}");
        }
        assert_eq!(read_back("**5\\***"), "**5\\***");
    }

    #[test]
    fn an_address_with_parentheses_stays_whole() {
        let text = text_from_marks("[Rust](x.org/Rust_(language)) now", FieldKind::Prose);
        assert_eq!(text.links().collect::<Vec<_>>(), ["x.org/Rust_(language)"]);
        assert_eq!(
            text_with_marks(&text, FieldKind::Prose),
            "[Rust](x.org/Rust_%28language%29) now"
        );
    }

    #[test]
    fn a_field_without_styles_keeps_its_asterisks() {
        let text = text_from_marks("**Lead**", FieldKind::Title);
        assert_eq!(text, "**Lead**");
        assert_eq!(text_with_marks(&text, FieldKind::Title), "**Lead**");
    }
}
