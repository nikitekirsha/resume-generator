//! The lines before the first heading: name, headline, contacts.

use super::contacts::{
    ContactLine, ParsedContact, PhoneRegion, has_contact_value, parse_contact_line,
};
use super::util::{is_all_caps, strip_bullet, title_case, word_count};
use super::vocab::{heading_kind, looks_like_title};
use crate::line::{Hint, Line};

/// What the header lines held.
#[derive(Debug, Default)]
pub(crate) struct Header {
    pub name: String,
    pub headline: String,
    pub contacts: Vec<ParsedContact>,
    /// Paragraphs of prose that belong to a summary without a heading.
    pub prose: Vec<String>,
    pub unmatched: Vec<String>,
}

const DOCUMENT_TITLES: &[&str] = &[
    "resume",
    "résumé",
    "curriculum vitae",
    "cv",
    "lebenslauf",
    "bewerbung",
    "резюме",
    "contact",
    "contacts",
    "contact details",
    "kontakt",
    "контакты",
    "personal details",
    "persönliche daten",
];

/// Lines of the header zone that stand for nothing and are dropped.
fn is_noise(text: &str) -> bool {
    let lower = text.trim().trim_end_matches(':').to_lowercase();
    DOCUMENT_TITLES.contains(&lower.as_str())
}

/// Whether a line could be a person's name.
fn name_like(line: &Line, region: PhoneRegion) -> bool {
    let text = line.text.trim();
    let words = word_count(text);
    (1..=5).contains(&words)
        && text.chars().count() <= 40
        && !text.contains(['@', ':', '\t', '|', '/'])
        && !text.chars().any(|c| c.is_ascii_digit())
        && !text.ends_with('.')
        && text.starts_with(char::is_alphabetic)
        && strip_bullet(text).is_none()
        && heading_kind(text).is_none()
        && !is_noise(text)
        && !has_contact_value(text, region)
}

/// Whether a line is a place on its own ("Berlin, Germany") rather than a headline.
fn place_like(text: &str) -> bool {
    word_count(text) <= 4
        && text.contains(',')
        && !looks_like_title(text)
        && text
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|w| !w.is_empty())
            .all(|w| w.starts_with(char::is_uppercase))
}

/// Reads the header zone.
pub(crate) fn parse_header(lines: &[&Line], region: PhoneRegion) -> Header {
    let mut header = Header::default();
    // The name is the largest name-like line among the first few, else the first.
    let candidates: Vec<usize> = lines
        .iter()
        .enumerate()
        .take(6)
        .filter(|(_, l)| l.hint == Hint::Title || name_like(l, region))
        .map(|(i, _)| i)
        .collect();
    let name_index = candidates.iter().copied().max_by(|a, b| {
        let rank = |i: usize| (lines[i].hint == Hint::Title, lines[i].size);
        let (ra, rb) = (rank(*a), rank(*b));
        ra.0.cmp(&rb.0)
            .then(ra.1.total_cmp(&rb.1))
            // Earlier wins a tie.
            .then(b.cmp(a))
    });
    let mut used = vec![false; lines.len()];
    if let Some(i) = name_index {
        let text = lines[i].text.trim();
        header.name = if is_all_caps(text) {
            title_case(text)
        } else {
            text.to_owned()
        };
        used[i] = true;
        let next = (i + 1..lines.len()).find(|j| !is_noise(&lines[*j].text));
        if let Some(j) = next {
            let text = lines[j].text.trim();
            if word_count(text) <= 12
                && text.chars().count() <= 90
                && !text.ends_with('.')
                && !has_contact_value(text, region)
                && !place_like(text)
                && strip_bullet(text).is_none()
                && !text.contains('\t')
            {
                header.headline = if is_all_caps(text) {
                    title_case(text)
                } else {
                    text.to_owned()
                };
                used[j] = true;
            }
        }
    }
    for (i, line) in lines.iter().enumerate() {
        if used[i] {
            continue;
        }
        let text = line.text.trim();
        if is_noise(text) {
            continue;
        }
        if has_contact_value(text, region) {
            let ContactLine { contacts, unread } = parse_contact_line(text, region);
            header.contacts.extend(contacts);
            header.unmatched.extend(unread);
        } else if word_count(text) >= 10 || text.ends_with('.') && word_count(text) >= 6 {
            header.prose.push(text.to_owned());
        } else if word_count(text) <= 6 && text.chars().any(char::is_alphabetic) && place_like(text)
        {
            header
                .contacts
                .extend(parse_contact_line(text, region).contacts);
        } else {
            header.unmatched.push(text.to_owned());
        }
    }
    header
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(texts: &[&str]) -> Vec<Line> {
        texts.iter().map(|t| Line::plain(t)).collect()
    }

    fn parse(texts: &[&str]) -> Header {
        let owned = lines(texts);
        let refs: Vec<&Line> = owned.iter().collect();
        parse_header(&refs, PhoneRegion::English)
    }

    #[test]
    fn name_headline_and_contacts_are_told_apart() {
        let header = parse(&[
            "ALEX MORGAN",
            "SENIOR DATA ENGINEER",
            "Berlin, Germany | alex@example.com | +49 1512 3456789",
            "linkedin.com/in/alexmorgan | github.com/amorgan",
        ]);
        assert_eq!(header.name, "Alex Morgan");
        assert_eq!(header.headline, "Senior Data Engineer");
        assert_eq!(header.contacts.len(), 5);
        assert_eq!(header.unmatched, Vec::<String>::new());
    }

    #[test]
    fn a_document_title_before_the_name_is_ignored() {
        let header = parse(&["Curriculum Vitae", "Anna Berg", "anna@example.org"]);
        assert_eq!(header.name, "Anna Berg");
        assert_eq!(header.headline, "");
        assert_eq!(header.contacts.len(), 1);
    }

    #[test]
    fn the_largest_name_like_line_is_the_name_when_sizes_are_known() {
        let mut owned = lines(&["Resume of", "Alex Morgan"]);
        owned[0].size = 9.0;
        owned[1].size = 20.0;
        let refs: Vec<&Line> = owned.iter().collect();
        let header = parse_header(&refs, PhoneRegion::English);
        assert_eq!(header.name, "Alex Morgan");
    }

    #[test]
    fn a_long_sentence_in_the_header_is_a_summary_and_a_stray_word_is_unmatched() {
        let header = parse(&[
            "Alex Morgan",
            "alex@example.com",
            "Data engineer with eight years of experience building pipelines for logistics.",
            "Page",
        ]);
        assert_eq!(header.prose.len(), 1);
        assert_eq!(header.unmatched, ["Page"]);
    }
}
