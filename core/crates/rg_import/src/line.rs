//! The common shape of every text source: a list of lines, each with the little a source knows
//! beyond the words (position, size, weight, a heading or list style).

/// What a source says about the role of a line, apart from its words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Hint {
    /// Nothing.
    #[default]
    None,
    /// A heading style (DOCX `Heading 1`, `Heading 2`).
    Heading,
    /// A list item (DOCX numbering).
    Bullet,
    /// The document title style: the name.
    Title,
}

/// A line of text. A wide gap inside it (a tab, a column of dates at the right) is `\t`.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Line {
    pub text: String,
    /// Left edge in points (PDF) or in columns of indentation (text); 0 when unknown.
    pub left: f32,
    /// Right edge in points; 0 when unknown.
    pub right: f32,
    /// Font size in points; 0 when unknown.
    pub size: f32,
    /// Whether the line is set in a bold face.
    pub bold: bool,
    /// A blank line, or a larger gap than the line pitch, precedes the line.
    pub blank_before: bool,
    pub hint: Hint,
}

#[cfg(test)]
impl Line {
    /// A line of plain text with no layout information.
    pub fn plain(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            ..Self::default()
        }
    }
}

/// Splits pasted or dropped text into lines.
///
/// Leading spaces become `left`; a tab or a run of three or more spaces inside a line becomes
/// `\t`, a run of two spaces one space; blank lines set `blank_before` on the next line.
pub(crate) fn lines_from_text(text: &str) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut blank = false;
    for raw in text.lines() {
        let raw = raw.replace('\u{a0}', " ");
        let content = raw.trim_start_matches([' ', '\t']);
        if content.trim().is_empty() {
            blank = true;
            continue;
        }
        let leading = raw[..raw.len() - content.len()]
            .chars()
            .map(|c| if c == '\t' { 4.0 } else { 1.0 })
            .sum::<f32>();
        lines.push(Line {
            text: normalize_gaps(content.trim_end()),
            left: leading,
            blank_before: blank,
            ..Line::default()
        });
        blank = false;
    }
    lines
}

/// Replaces tabs and runs of three or more spaces with `\t` and a run of two spaces with one.
pub(crate) fn normalize_gaps(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut spaces = 0usize;
    let mut tab = false;
    for c in text.chars() {
        match c {
            ' ' => spaces += 1,
            '\t' => tab = true,
            _ => {
                if tab || spaces >= 3 {
                    out.push('\t');
                } else if spaces > 0 {
                    out.push(' ');
                }
                spaces = 0;
                tab = false;
                out.push(c);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gaps_of_three_spaces_or_a_tab_become_a_tab_and_two_spaces_one_space() {
        assert_eq!(normalize_gaps("a   b"), "a\tb");
        assert_eq!(normalize_gaps("a\t\tb"), "a\tb");
        assert_eq!(normalize_gaps("Languages:  Python"), "Languages: Python");
        assert_eq!(normalize_gaps("a b"), "a b");
    }

    #[test]
    fn blank_lines_mark_the_next_line_and_indentation_is_kept() {
        let lines = lines_from_text("Alex\n\n  - one\n- two\n");
        assert_eq!(lines.len(), 3);
        assert!(!lines[0].blank_before);
        assert!(lines[1].blank_before);
        assert!((lines[1].left - 2.0).abs() < f32::EPSILON);
        assert!(!lines[2].blank_before);
    }
}
