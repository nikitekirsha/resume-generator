//! Finding and reading dates and date ranges in a line of text.
//!
//! Understood: `Mar 2021`, `March 2021`, `Mär 2021`, `мар 2021`, `3/2021`, `03.2021`, `2021-03`,
//! `03/21` (reported as ambiguous), `13/2020` (a month that cannot be one: read as the year and
//! reported), `2021`, the open ends `Present`, `now`, `heute`, `н. в.`, and
//! ranges of two of them joined by a dash, `to`, `bis` or `до`, or an open start (`since 2020`).

use rg_model::{DateEnd, DateInput, DateRange, PartialDate, parse_date};

use super::vocab::{month_number, present_tokens_at};

/// Which end of a range a doubt is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DatePart {
    /// The start.
    Start,
    /// The end.
    End,
}

/// A date that was read with a guess the user should confirm.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Ambiguity {
    pub part: DatePart,
    /// The text as written (`02/21`).
    pub text: String,
}

/// A date range found in a line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DateMatch {
    pub range: DateRange,
    /// Byte offsets of the matched text in the line.
    pub start: usize,
    pub end: usize,
    pub ambiguities: Vec<Ambiguity>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Num,
    Word,
    Dash,
    Slash,
    Dot,
    Other,
}

#[derive(Debug, Clone, Copy)]
struct Token<'a> {
    kind: Kind,
    text: &'a str,
    start: usize,
    end: usize,
}

fn is_dash(c: char) -> bool {
    matches!(
        c,
        '-' | '\u{2013}' | '\u{2014}' | '\u{2212}' | '\u{2010}' | '\u{2011}'
    )
}

fn tokenize(line: &str) -> Vec<Token<'_>> {
    let mut tokens = Vec::new();
    let mut chars = line.char_indices().peekable();
    while let Some((start, c)) = chars.next() {
        let mut end = start + c.len_utf8();
        let kind = if c.is_ascii_digit() {
            while let Some(&(i, d)) = chars.peek() {
                if !d.is_ascii_digit() {
                    break;
                }
                end = i + d.len_utf8();
                chars.next();
            }
            Kind::Num
        } else if c.is_alphabetic() {
            while let Some(&(i, d)) = chars.peek() {
                if !d.is_alphabetic() {
                    break;
                }
                end = i + d.len_utf8();
                chars.next();
            }
            Kind::Word
        } else if is_dash(c) {
            Kind::Dash
        } else if c == '/' {
            Kind::Slash
        } else if c == '.' {
            Kind::Dot
        } else if c.is_whitespace() {
            continue;
        } else {
            Kind::Other
        };
        tokens.push(Token {
            kind,
            text: &line[start..end],
            start,
            end,
        });
    }
    tokens
}

/// One end of a range.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Atom {
    Date {
        date: PartialDate,
        ambiguous: Option<String>,
    },
    Present,
}

struct Parsed {
    atom: Atom,
    /// Index of the first token after the atom.
    next: usize,
}

impl Parsed {
    /// A date that ends before token `next`, `ambiguous` when the person should confirm it.
    fn date(date: PartialDate, ambiguous: Option<String>, next: usize) -> Self {
        Self {
            atom: Atom::Date { date, ambiguous },
            next,
        }
    }
}

fn year4(text: &str) -> Option<u16> {
    (text.len() == 4)
        .then(|| text.parse::<u16>().ok())
        .flatten()
        .filter(|y| (1900..=2100).contains(y))
}

fn small(text: &str) -> Option<u8> {
    (text.len() <= 2).then(|| text.parse::<u8>().ok()).flatten()
}

fn is_separator(token: &Token<'_>, kind: Kind) -> bool {
    token.kind == kind
        || (matches!(kind, Kind::Slash) && token.kind == Kind::Dash)
        || (matches!(kind, Kind::Dot) && token.kind == Kind::Dash)
}

/// Reads one date at token `i`.
fn atom_at(tokens: &[Token<'_>], i: usize, today: PartialDate) -> Option<Parsed> {
    let first = tokens.get(i)?;
    match first.kind {
        Kind::Word => {
            if let Some(count) = present_tokens_at(tokens.iter().skip(i).map(|t| t.text)) {
                return Some(Parsed {
                    atom: Atom::Present,
                    next: i + count,
                });
            }
            let month = month_number(first.text)?;
            let mut next = i + 1;
            if tokens.get(next).is_some_and(|t| t.kind == Kind::Dot) {
                next += 1;
            }
            if tokens.get(next).is_some_and(|t| t.text == ",") {
                next += 1;
            }
            let year = tokens.get(next)?;
            if year.kind != Kind::Num {
                return None;
            }
            let year = year4(year.text)?;
            Some(Parsed {
                atom: Atom::Date {
                    date: PartialDate {
                        year,
                        month: Some(month),
                    },
                    ambiguous: None,
                },
                next: next + 1,
            })
        }
        Kind::Num => numeric_atom(tokens, i, today),
        _ => None,
    }
}

fn numeric_atom(tokens: &[Token<'_>], i: usize, today: PartialDate) -> Option<Parsed> {
    let first = tokens[i];
    let second = tokens.get(i + 1);
    let third = tokens.get(i + 2);
    let fourth = tokens.get(i + 3);
    let fifth = tokens.get(i + 4);
    // D.M.YYYY and M/D/YYYY: three numbers; the month is ambiguous when both can be one.
    if let (Some(sep1), Some(b), Some(sep2), Some(c)) = (second, third, fourth, fifth)
        && b.kind == Kind::Num
        && c.kind == Kind::Num
        && (is_separator(sep1, Kind::Dot) || is_separator(sep1, Kind::Slash))
        && sep1.kind == sep2.kind
        && let Some(year) = year4(c.text)
        && let (Some(x), Some(y)) = (small(first.text), small(b.text))
        && first.kind == Kind::Num
    {
        let day_first = sep1.kind == Kind::Dot;
        let (day, month) = if day_first { (x, y) } else { (y, x) };
        if (1..=31).contains(&day) && (1..=12).contains(&month) {
            let text = format!(
                "{}{}{}{}{}",
                first.text, sep1.text, b.text, sep2.text, c.text
            );
            let ambiguous = (x <= 12 && y <= 12 && x != y).then_some(text);
            return Some(Parsed::date(
                PartialDate {
                    year,
                    month: Some(month),
                },
                ambiguous,
                i + 5,
            ));
        }
    }
    if let (Some(sep), Some(b)) = (second, third)
        && b.kind == Kind::Num
        && (is_separator(sep, Kind::Slash)
            || is_separator(sep, Kind::Dot)
            || sep.kind == Kind::Dash)
        && sep.end == b.start
        && first.end == sep.start
    {
        // M/YYYY, MM.YYYY
        if let (Some(month), Some(year)) = (small(first.text), year4(b.text))
            && (1..=12).contains(&month)
            && !(sep.kind == Kind::Dash && first.text.len() != 2)
        {
            return Some(Parsed::date(
                PartialDate {
                    year,
                    month: Some(month),
                },
                None,
                i + 3,
            ));
        }
        // M/YYYY with a month that cannot be one ("13/2020"): the year, for the person to check,
        // rather than a year that leaves "13/" behind in the title.
        if let (Some(_), Some(year)) = (small(first.text), year4(b.text))
            && sep.kind != Kind::Dash
        {
            return Some(Parsed::date(
                PartialDate { year, month: None },
                Some(format!("{}{}{}", first.text, sep.text, b.text)),
                i + 3,
            ));
        }
        // YYYY-MM, YYYY/MM, YYYY.MM
        if let (Some(year), Some(month)) = (year4(first.text), small(b.text))
            && b.text.len() == 2
            && (1..=12).contains(&month)
        {
            return Some(Parsed::date(
                PartialDate {
                    year,
                    month: Some(month),
                },
                None,
                i + 3,
            ));
        }
        // MM/YY
        if let (Some(month), true) = (small(first.text), b.text.len() == 2)
            && (1..=12).contains(&month)
            && sep.kind != Kind::Dash
            && let Ok(DateInput::Date(date)) =
                parse_date(&format!("{}/{}", first.text, b.text), today)
        {
            return Some(Parsed::date(
                date,
                Some(format!("{}{}{}", first.text, sep.text, b.text)),
                i + 3,
            ));
        }
    }
    let year = year4(first.text)?;
    Some(Parsed::date(PartialDate { year, month: None }, None, i + 1))
}

fn is_range_word(text: &str) -> bool {
    matches!(
        text.to_lowercase().as_str(),
        "to" | "until" | "till" | "through" | "bis" | "до" | "по"
    )
}

fn is_since_word(text: &str) -> bool {
    matches!(
        text.to_lowercase().as_str(),
        "since" | "from" | "seit" | "ab" | "von" | "с" | "со"
    )
}

/// A range that starts at token `i`: its token count and value.
fn range_at(
    tokens: &[Token<'_>],
    i: usize,
    today: PartialDate,
) -> Option<(usize, DateRange, Vec<Ambiguity>)> {
    let mut start_index = i;
    if tokens
        .get(i)
        .is_some_and(|t| t.kind == Kind::Word && is_since_word(t.text))
        && atom_at(tokens, i + 1, today).is_some()
    {
        start_index = i + 1;
    }
    let first = atom_at(tokens, start_index, today)?;
    let mut ambiguities = Vec::new();
    let mut after = first.next;
    // Optional separator and a second date.
    let mut sep_end = after;
    while tokens
        .get(sep_end)
        .is_some_and(|t| t.kind == Kind::Dash || (t.kind == Kind::Word && is_range_word(t.text)))
    {
        sep_end += 1;
    }
    let second = if sep_end > after {
        atom_at(tokens, sep_end, today)
    } else {
        None
    };
    let mut range = DateRange::default();
    let to_end = |atom: &Atom| match atom {
        Atom::Present => DateEnd::Present,
        Atom::Date { date, .. } => DateEnd::Date(*date),
    };
    match (&first.atom, second.as_ref().map(|s| &s.atom)) {
        (Atom::Date { date, ambiguous }, Some(end)) => {
            range.start = Some(*date);
            range.end = to_end(end);
            if let Some(text) = ambiguous {
                ambiguities.push(Ambiguity {
                    part: DatePart::Start,
                    text: text.clone(),
                });
            }
            if let Atom::Date {
                ambiguous: Some(text),
                ..
            } = end
            {
                ambiguities.push(Ambiguity {
                    part: DatePart::End,
                    text: text.clone(),
                });
            }
            after = second.as_ref().map_or(after, |s| s.next);
        }
        (Atom::Present, Some(_)) => return None,
        (Atom::Date { date, ambiguous }, None) => {
            range.start = Some(*date);
            if let Some(text) = ambiguous {
                ambiguities.push(Ambiguity {
                    part: DatePart::Start,
                    text: text.clone(),
                });
            }
        }
        (Atom::Present, None) => range.end = DateEnd::Present,
    }
    // A trailing dash with nothing after it ("2020 –") means "until now".
    if second.is_none()
        && sep_end > after
        && sep_end >= tokens.len()
        && tokens[after..sep_end].iter().all(|t| t.kind == Kind::Dash)
    {
        range.end = DateEnd::Present;
        after = sep_end;
    }
    let span = after - i;
    Some((span, range, ambiguities))
}

/// How strictly a match must sit in the line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Placement {
    /// The range must be the whole line.
    Whole,
    /// The range must start or end the line, apart from brackets and separators.
    Edge,
}

fn is_edge_filler(token: &Token<'_>) -> bool {
    matches!(
        token.text,
        "(" | ")" | "[" | "]" | "|" | "," | ";" | ":" | "\u{b7}" | "\u{2022}"
    ) || token.kind == Kind::Dash
}

/// The date range of a line, if there is one where `placement` allows it.
///
/// A lone year or month in the middle of text is not a range. A single date at the end of a
/// line counts only after a separator (`Title | 2016`, `Title, Mar 2021`) or when it has a
/// month, so "joined in 2019" is not a head.
pub(crate) fn find_range(
    line: &str,
    placement: Placement,
    today: PartialDate,
) -> Option<DateMatch> {
    let tokens = tokenize(line);
    let mut best: Option<(usize, usize, DateRange, Vec<Ambiguity>)> = None;
    for i in 0..tokens.len() {
        let Some((span, range, ambiguities)) = range_at(&tokens, i, today) else {
            continue;
        };
        let end_index = i + span;
        let before = &tokens[..i];
        let after = &tokens[end_index..];
        let at_start = before.iter().all(is_edge_filler);
        let at_end = after.iter().all(is_edge_filler);
        let fits = match placement {
            Placement::Whole => at_start && at_end,
            Placement::Edge => at_start || at_end,
        };
        if !fits {
            continue;
        }
        let single = range.start.is_some() != (range.end != DateEnd::None)
            || (range.start.is_some() && range.end == DateEnd::None);
        let one_atom = single && range.end == DateEnd::None;
        if one_atom && !at_start && !before.is_empty() {
            let has_month = range.start.is_some_and(|d| d.month.is_some());
            let separated = before.last().is_some_and(is_edge_filler)
                || line[..tokens[i].start].ends_with('\t');
            if !has_month && !separated {
                continue;
            }
        }
        // Prefer the longest match; ties go to the one at the end of the line.
        let better = best.as_ref().is_none_or(|(s, e, ..)| {
            let (new, old) = (end_index - i, e - s);
            new > old || (new == old && at_end)
        });
        if better {
            best = Some((i, end_index, range, ambiguities));
        }
    }
    let (first, last, range, ambiguities) = best?;
    let start = tokens[first].start;
    let mut end = tokens[last - 1].end;
    // A dot after an abbreviated month or "н. в." belongs to the date.
    if line[end..].starts_with('.') && tokens.get(last).is_none_or(|t| t.start > end) {
        end += 1;
    }
    Some(DateMatch {
        range,
        start,
        end,
        ambiguities,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TODAY: PartialDate = PartialDate {
        year: 2026,
        month: Some(11),
    };

    fn month(year: u16, month: u8) -> PartialDate {
        PartialDate {
            year,
            month: Some(month),
        }
    }

    fn year(year: u16) -> PartialDate {
        PartialDate { year, month: None }
    }

    fn range(line: &str) -> Option<DateRange> {
        find_range(line, Placement::Edge, TODAY).map(|m| m.range)
    }

    #[test]
    fn month_and_year_ranges_in_english_german_and_russian_are_read() {
        let cases = [
            (
                "Title, Org | Mar 2021 - Present",
                DateRange {
                    start: Some(month(2021, 3)),
                    end: DateEnd::Present,
                },
            ),
            (
                "Title \u{b7} Org\t\tJun 2018 \u{2013} Feb 2021",
                DateRange {
                    start: Some(month(2018, 6)),
                    end: DateEnd::Date(month(2021, 2)),
                },
            ),
            (
                "Entwickler, Firma | Mär 2021 \u{2013} heute",
                DateRange {
                    start: Some(month(2021, 3)),
                    end: DateEnd::Present,
                },
            ),
            (
                "Инженер, Компания  мар 2021 \u{2013} н. в.",
                DateRange {
                    start: Some(month(2021, 3)),
                    end: DateEnd::Present,
                },
            ),
            (
                "Март 2019 - Июнь 2020 Менеджер",
                DateRange {
                    start: Some(month(2019, 3)),
                    end: DateEnd::Date(month(2020, 6)),
                },
            ),
        ];
        for (line, expected) in cases {
            assert_eq!(range(line), Some(expected), "{line}");
        }
    }

    #[test]
    fn numeric_and_year_only_ranges_are_read() {
        let cases = [
            (
                "BSc, TU Berlin | 2012 - 2016",
                DateRange {
                    start: Some(year(2012)),
                    end: DateEnd::Date(year(2016)),
                },
            ),
            (
                "2012\u{2013}2016",
                DateRange {
                    start: Some(year(2012)),
                    end: DateEnd::Date(year(2016)),
                },
            ),
            (
                "03/2021 - now  Engineer",
                DateRange {
                    start: Some(month(2021, 3)),
                    end: DateEnd::Present,
                },
            ),
            (
                "2021-03 to 2022-08",
                DateRange {
                    start: Some(month(2021, 3)),
                    end: DateEnd::Date(month(2022, 8)),
                },
            ),
            (
                "Engineer, Org (since 2020)",
                DateRange {
                    start: Some(year(2020)),
                    end: DateEnd::None,
                },
            ),
        ];
        for (line, expected) in cases {
            assert_eq!(range(line), Some(expected), "{line}");
        }
    }

    #[test]
    fn a_two_digit_year_is_read_and_reported_as_ambiguous() {
        let found = find_range(
            "Data Engineer, Clinic Labs   06/18 - 02/21",
            Placement::Edge,
            TODAY,
        )
        .unwrap();
        assert_eq!(
            found.range,
            DateRange {
                start: Some(month(2018, 6)),
                end: DateEnd::Date(month(2021, 2)),
            }
        );
        let parts: Vec<_> = found
            .ambiguities
            .iter()
            .map(|a| (a.part, a.text.as_str()))
            .collect();
        assert_eq!(
            parts,
            [(DatePart::Start, "06/18"), (DatePart::End, "02/21")]
        );
    }

    #[test]
    fn a_month_that_cannot_be_one_is_read_as_its_year_and_reported() {
        let found =
            find_range("Engineer, Acme   13/2020 - 02/2021", Placement::Edge, TODAY).unwrap();
        assert_eq!(
            found.range,
            DateRange {
                start: Some(year(2020)),
                end: DateEnd::Date(month(2021, 2)),
            }
        );
        assert_eq!(found.ambiguities[0].text, "13/2020");
        assert_eq!(found.start, "Engineer, Acme   ".len());
    }

    #[test]
    fn a_year_inside_a_sentence_is_not_a_date() {
        for line in [
            "Joined the company in 2019 and stayed",
            "Improved latency for 2000 users",
            "Joined in 2019",
        ] {
            assert_eq!(range(line), None, "{line}");
        }
    }

    #[test]
    fn the_matched_span_covers_the_dates_only() {
        let line = "Title, Org | Mar 2021 \u{2013} Present";
        let found = find_range(line, Placement::Edge, TODAY).unwrap();
        assert_eq!(&line[found.start..found.end], "Mar 2021 \u{2013} Present");
    }

    #[test]
    fn whole_placement_requires_the_line_to_be_only_dates() {
        assert!(find_range("2012 - 2016", Placement::Whole, TODAY).is_some());
        assert!(find_range("BSc | 2012 - 2016", Placement::Whole, TODAY).is_none());
    }
}
