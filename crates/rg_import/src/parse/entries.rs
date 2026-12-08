//! Dated entries: jobs, schools, projects, certifications.
//!
//! An entry starts at a line with a date range ("Title, Organization | Mar 2021 - Present",
//! "2012 - 2016   `BSc` ..."), or at a line with only dates that follows or precedes its title
//! lines. After the head come an optional place, a link, a description, bullets and a keywords
//! line ("Stack: dbt, Python").

use rg_model::{PartialDate, SectionKind};

use super::contacts::{PhoneRegion, has_contact_value};
use super::dates::{DateMatch, Placement, find_range};
use super::model::ParsedEntry;
use super::util::{join_wrapped, split_label, split_outside_brackets, strip_bullet, word_count};
use super::vocab::{looks_like_organization, looks_like_title};
use crate::line::{Hint, Line};

/// A heading's context.
pub(crate) struct EntryContext {
    pub today: PartialDate,
    pub kind: SectionKind,
    pub region: PhoneRegion,
    /// The right edge of the text, to tell a wrapped line from a short one.
    pub right_edge: f32,
    pub left_edge: f32,
}

/// What the entries of a section hold.
#[derive(Debug, Default)]
pub(crate) struct EntriesResult {
    pub entries: Vec<ParsedEntry>,
    pub keywords_label: Option<String>,
    pub unmatched: Vec<String>,
}

#[derive(Debug)]
enum Role {
    Bullet(String),
    Head(DateMatch, String),
    DateOnly(DateMatch),
    Text,
}

const MAX_HEAD_WORDS: usize = 22;

fn classify(line: &Line, context: &EntryContext) -> Role {
    let text = line.text.trim();
    if let Some(item) = strip_bullet(text) {
        return Role::Bullet(item.to_owned());
    }
    if line.hint == Hint::Bullet {
        return Role::Bullet(text.to_owned());
    }
    if word_count(text) <= MAX_HEAD_WORDS
        && let Some(found) = find_range(text, Placement::Edge, context.today)
    {
        let rest = remainder(text, &found);
        if rest.is_empty() {
            return Role::DateOnly(found);
        }
        return Role::Head(found, rest);
    }
    Role::Text
}

/// The line without its dates and the separators the dates leave behind.
fn remainder(text: &str, found: &DateMatch) -> String {
    let joined = format!("{} {}", &text[..found.start], &text[found.end..]);
    trim_separators(&joined)
}

fn trim_separators(text: &str) -> String {
    text.trim_matches(|c: char| {
        c.is_whitespace()
            || matches!(
                c,
                '|' | ','
                    | ';'
                    | '('
                    | ')'
                    | '['
                    | ']'
                    | '\u{b7}'
                    | '\u{2022}'
                    | '\u{2013}'
                    | '\u{2014}'
                    | '-'
                    | ':'
            )
    })
    .replace(" \t", "\t")
    .trim()
    .to_owned()
}

/// Title, organization and place of a head line without its dates.
pub(crate) fn split_head(text: &str, kind: SectionKind) -> (String, String, String) {
    let parts = split_parts(text);
    let mut parts = parts.into_iter();
    let first = parts.next().unwrap_or_default();
    let second = parts.next().unwrap_or_default();
    let rest: Vec<String> = parts.collect();
    let (mut title, mut organization) = (first, second);
    let swap = !organization.is_empty()
        && looks_like_organization(&title)
        && looks_like_title(&organization)
        && !looks_like_title(&title);
    if swap {
        std::mem::swap(&mut title, &mut organization);
    }
    let _ = kind;
    (title, organization, rest.join(", "))
}

fn split_parts(text: &str) -> Vec<String> {
    for delimiter in [
        "\t",
        " \u{b7} ",
        " | ",
        " \u{2014} ",
        " \u{2013} ",
        " - ",
        " @ ",
        " at ",
        " bei ",
    ] {
        let parts: Vec<&str> = text
            .split(delimiter)
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .collect();
        if parts.len() >= 2 {
            return parts.into_iter().map(str::to_owned).collect();
        }
    }
    split_outside_brackets(text, &[','])
        .into_iter()
        .map(str::to_owned)
        .collect()
}

const SMALL_WORDS: &[&str] = &[
    "am", "an", "der", "die", "de", "la", "le", "of", "and", "und", "in", "im", "on", "upon",
    "bei", "на", "в", "и", "del", "von", "van",
];

/// A short capitalized phrase, such as "Hamburg, Germany" or "Remote".
fn is_place(text: &str) -> bool {
    let text = text.trim();
    text.chars().count() <= 48
        && word_count(text) <= 5
        && !text.ends_with(['.', ':', ';', '!', '?'])
        && !text.contains(['@', '\t'])
        && !text.chars().any(|c| c.is_ascii_digit())
        && text.starts_with(char::is_uppercase)
        && text
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|w| !w.is_empty() && !w.starts_with('('))
            .all(|w| {
                w.starts_with(char::is_uppercase)
                    || SMALL_WORDS.contains(&w.to_lowercase().as_str())
            })
}

fn is_link_line(text: &str, region: PhoneRegion) -> bool {
    !text.contains(char::is_whitespace) && has_contact_value(text, region) && !text.contains('@')
}

/// `Label: a, b, c` with a short label and short comma-separated items.
fn keywords_line(text: &str) -> Option<(String, Vec<String>)> {
    let (label, rest) = split_label(text)?;
    if word_count(label) > 3 {
        return None;
    }
    let items: Vec<String> = split_outside_brackets(rest, &[',', ';', '\u{b7}', '|'])
        .into_iter()
        .map(str::to_owned)
        .collect();
    let short = items
        .iter()
        .all(|i| word_count(i) <= 4 && !i.ends_with('.'));
    (items.len() >= 2 && short).then(|| (label.to_owned(), items))
}

struct Builder<'c> {
    context: &'c EntryContext,
    entries: Vec<ParsedEntry>,
    current: Option<ParsedEntry>,
    keywords_label: Option<String>,
    unmatched: Vec<String>,
    /// Lines of text since the last structural line.
    pending: Vec<String>,
    /// What the last line of the current entry was.
    last: Last,
    last_left: f32,
    last_right: f32,
    bullet_left: f32,
    /// The head of the next entry is the next text line (its dates came first).
    awaiting_head: bool,
    /// The current entry was made from a bullet of a section without heads.
    from_bullet: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Last {
    Nothing,
    Head,
    Bullet,
    Description,
}

impl<'c> Builder<'c> {
    fn new(context: &'c EntryContext) -> Self {
        Self {
            context,
            entries: Vec::new(),
            current: None,
            keywords_label: None,
            unmatched: Vec::new(),
            pending: Vec::new(),
            last: Last::Nothing,
            last_left: 0.0,
            last_right: 0.0,
            bullet_left: 0.0,
            awaiting_head: false,
            from_bullet: false,
        }
    }

    fn start(&mut self, entry: ParsedEntry) {
        self.finish();
        self.from_bullet = false;
        self.current = Some(entry);
        self.last = Last::Head;
    }

    fn finish(&mut self) {
        self.flush_pending();
        if let Some(entry) = self.current.take() {
            self.entries.push(entry);
        }
    }

    fn head_entry(&self, text: &str, found: Option<&DateMatch>) -> ParsedEntry {
        let (title, organization, place) = split_head(text, self.context.kind);
        let mut entry = ParsedEntry {
            title,
            organization,
            place,
            ..ParsedEntry::default()
        };
        if let Some(found) = found {
            entry.dates = found.range;
            entry.ambiguities.clone_from(&found.ambiguities);
        }
        entry
    }

    /// Text lines between structural lines: the body of the current entry, or the head of a new
    /// one when the current entry already has bullets (or there is none).
    fn flush_pending(&mut self) {
        if self.pending.is_empty() {
            return;
        }
        let pending = std::mem::take(&mut self.pending);
        let first_is_keywords = pending
            .first()
            .is_some_and(|text| keywords_line(text).is_some());
        let starts_entry = match &self.current {
            None => true,
            Some(entry) => {
                // A keywords line after bullets belongs to the entry, not to a new one.
                let closes_entry = !entry.bullets.is_empty() || !entry.keywords.is_empty();
                closes_entry && (!first_is_keywords || !entry.keywords.is_empty())
            }
        };
        let mut iter = pending.into_iter();
        if starts_entry && let Some(head) = iter.next() {
            if let Some(entry) = self.current.take() {
                self.entries.push(entry);
            }
            self.current = Some(self.head_entry(&head, None));
            self.last = Last::Head;
        }
        for line in iter {
            self.body_line(&line);
        }
    }

    fn body_line(&mut self, text: &str) {
        let region = self.context.region;
        let Some(entry) = self.current.as_mut() else {
            self.unmatched.push(text.to_owned());
            return;
        };
        let at_top = entry.bullets.is_empty() && entry.keywords.is_empty();
        if at_top && entry.link.is_none() && is_link_line(text, region) {
            entry.link = Some(text.trim().to_owned());
        } else if let Some((label, items)) = keywords_line(text)
            && entry.keywords.is_empty()
            && self
                .keywords_label
                .as_ref()
                .is_none_or(|known| known.eq_ignore_ascii_case(&label))
        {
            self.keywords_label.get_or_insert(label);
            entry.keywords = items;
            self.last = Last::Head;
            return;
        } else if at_top && entry.place.is_empty() && entry.description.is_empty() && is_place(text)
        {
            text.trim().clone_into(&mut entry.place);
        } else {
            if !entry.description.is_empty() {
                entry.description.push(' ');
            }
            entry.description.push_str(text.trim());
            self.last = Last::Description;
            return;
        }
        self.last = Last::Head;
    }

    /// Whether a text line continues the bullet or description before it.
    fn continues(&self, line: &Line) -> bool {
        if !matches!(self.last, Last::Bullet | Last::Description) {
            return false;
        }
        let text = line.text.trim();
        let hanging = line.left > self.bullet_left + 3.0 && self.bullet_left > 0.0;
        let lowercase = text.starts_with(char::is_lowercase);
        let width = self.context.right_edge - self.context.left_edge;
        let full = width > 0.0 && self.last_right >= self.context.right_edge - 0.1 * width;
        let same_block = line.left >= self.last_left - 1.0;
        hanging || lowercase || (full && same_block && !line.blank_before)
    }

    fn handle(&mut self, line: &Line) {
        match classify(line, self.context) {
            Role::Bullet(text) => {
                self.flush_pending();
                self.bullet_left = line.left;
                self.last_left = line.left;
                self.last_right = line.right;
                let new_entry = self.is_titled_by_bullets()
                    && self
                        .current
                        .as_ref()
                        .is_none_or(|e| self.from_bullet && e.bullets.is_empty());
                if new_entry {
                    self.finish();
                    self.current = Some(self.orphan_entry(&text));
                    self.from_bullet = true;
                    self.last = Last::Head;
                    return;
                }
                self.from_bullet = false;
                self.current
                    .get_or_insert_with(ParsedEntry::default)
                    .bullets
                    .push(text);
                self.last = Last::Bullet;
            }
            Role::Head(found, rest) => {
                self.awaiting_head = false;
                self.flush_pending();
                let entry = self.head_entry(&rest, Some(&found));
                self.start(entry);
            }
            Role::DateOnly(found) => {
                self.awaiting_head = false;
                // The title lines come before the dates (up to two), else after them.
                let take = self.pending.len().min(2);
                let title_lines: Vec<String> = self.pending.split_off(self.pending.len() - take);
                self.finish();
                let mut entry = ParsedEntry {
                    dates: found.range,
                    ambiguities: found.ambiguities,
                    ..ParsedEntry::default()
                };
                if title_lines.is_empty() {
                    self.awaiting_head = true;
                } else {
                    let (title, organization, place) =
                        split_head(&title_lines[0], self.context.kind);
                    entry.title = title;
                    entry.organization = organization;
                    entry.place = place;
                    if let Some(second) = title_lines.get(1) {
                        if entry.organization.is_empty() {
                            entry.organization.clone_from(second);
                        } else {
                            entry.place.clone_from(second);
                        }
                    }
                }
                self.current = Some(entry);
                self.from_bullet = false;
                self.last = Last::Head;
            }
            Role::Text => {
                let text = line.text.trim().to_owned();
                if self.awaiting_head {
                    self.awaiting_head = false;
                    let (title, organization, place) = split_head(&text, self.context.kind);
                    if let Some(entry) = self.current.as_mut() {
                        entry.title = title;
                        entry.organization = organization;
                        entry.place = place;
                    }
                    self.last = Last::Head;
                    return;
                }
                if self.continues(line) {
                    self.append_to_last(&text);
                    self.last_right = line.right;
                    return;
                }
                self.pending.push(text);
                self.last_left = line.left;
                self.last_right = line.right;
            }
        }
    }

    fn append_to_last(&mut self, text: &str) {
        let Some(entry) = self.current.as_mut() else {
            return;
        };
        let target = match self.last {
            Last::Bullet => entry.bullets.last_mut(),
            _ => Some(&mut entry.description),
        };
        if let Some(target) = target {
            *target = join_wrapped(&[target.as_str(), text]);
        }
    }

    /// Sections whose entries may be single bullets ("- AWS Certified Solutions Architect").
    fn is_titled_by_bullets(&self) -> bool {
        !matches!(
            self.context.kind,
            SectionKind::Experience | SectionKind::Education
        )
    }

    fn orphan_entry(&self, bullet: &str) -> ParsedEntry {
        if self.is_titled_by_bullets() {
            let found = find_range(bullet, Placement::Edge, self.context.today);
            let text = found
                .as_ref()
                .map_or_else(|| bullet.to_owned(), |f| remainder(bullet, f));
            let mut entry = self.head_entry(&text, found.as_ref());
            if entry.title.is_empty() {
                bullet.clone_into(&mut entry.title);
            }
            entry
        } else {
            ParsedEntry::default()
        }
    }
}

/// Reads the body lines of an entry section into entries.
pub(crate) fn parse_entries(lines: &[&Line], context: &EntryContext) -> EntriesResult {
    let mut builder = Builder::new(context);
    for line in lines {
        builder.handle(line);
    }
    builder.finish();
    EntriesResult {
        entries: builder.entries,
        keywords_label: builder.keywords_label,
        unmatched: builder.unmatched,
    }
}

#[cfg(test)]
mod tests {
    use rg_model::DateRange;

    use super::*;

    const TODAY: PartialDate = PartialDate {
        year: 2026,
        month: Some(11),
    };

    fn context(kind: SectionKind) -> EntryContext {
        EntryContext {
            today: TODAY,
            kind,
            region: PhoneRegion::English,
            right_edge: 0.0,
            left_edge: 0.0,
        }
    }

    fn parse(kind: SectionKind, texts: &[&str]) -> EntriesResult {
        let owned: Vec<Line> = texts.iter().map(|t| Line::plain(t)).collect();
        let refs: Vec<&Line> = owned.iter().collect();
        parse_entries(&refs, &context(kind))
    }

    #[test]
    fn head_lines_with_dates_start_entries_in_every_common_layout() {
        let result = parse(
            SectionKind::Experience,
            &[
                "Senior Data Engineer, Northwind Logistics | Mar 2021 - Present",
                "Berlin, Germany",
                "- Designed the warehouse",
                "Data Engineer \u{b7} Clinic Labs\t\u{2013}\tJun 2018 \u{2013} Feb 2021",
                "- Built a streaming ingest",
                "03/2016 - 05/2018 Junior Analyst at Brightpath",
            ],
        );
        let titles: Vec<_> = result
            .entries
            .iter()
            .map(|e| (e.title.as_str(), e.organization.as_str()))
            .collect();
        assert_eq!(
            titles,
            [
                ("Senior Data Engineer", "Northwind Logistics"),
                ("Data Engineer", "Clinic Labs"),
                ("Junior Analyst", "Brightpath"),
            ]
        );
        assert_eq!(result.entries[0].place, "Berlin, Germany");
        assert_eq!(result.entries[0].bullets, ["Designed the warehouse"]);
    }

    #[test]
    fn title_lines_before_a_date_line_and_after_it_both_form_a_head() {
        let result = parse(
            SectionKind::Education,
            &[
                "BSc Computer Science",
                "Technical University of Berlin",
                "2012 - 2016",
                "2016 - 2018",
                "MSc Data Science, TU Munich",
            ],
        );
        assert_eq!(result.entries.len(), 2);
        assert_eq!(result.entries[0].title, "BSc Computer Science");
        assert_eq!(
            result.entries[0].organization,
            "Technical University of Berlin"
        );
        assert_eq!(result.entries[1].title, "MSc Data Science");
        assert_eq!(result.entries[1].organization, "TU Munich");
    }

    #[test]
    fn link_description_and_keywords_lines_fill_their_fields() {
        let result = parse(
            SectionKind::Projects,
            &[
                "dbt-contracts, Open source | 2022 - Present",
                "github.com/amorgan/dbt-contracts",
                "A linter that checks data contracts in dbt projects.",
                "- Used by 200 teams",
                "Stack: dbt, Python",
            ],
        );
        let entry = &result.entries[0];
        assert_eq!(
            entry.link.as_deref(),
            Some("github.com/amorgan/dbt-contracts")
        );
        assert_eq!(
            entry.description,
            "A linter that checks data contracts in dbt projects."
        );
        assert_eq!(entry.keywords, ["dbt", "Python"]);
        assert_eq!(result.keywords_label.as_deref(), Some("Stack"));
    }

    #[test]
    fn a_title_that_looks_like_an_organization_swaps_with_the_title() {
        assert_eq!(
            split_head("Acme GmbH, Software Engineer", SectionKind::Experience).0,
            "Software Engineer"
        );
    }

    #[test]
    fn undated_entries_after_bullets_start_a_new_entry() {
        let result = parse(
            SectionKind::Experience,
            &[
                "Data Engineer, Clinic Labs | 2018 - 2021",
                "- Built a streaming ingest",
                "Junior Analyst, Brightpath",
                "- Automated reports",
            ],
        );
        assert_eq!(result.entries.len(), 2);
        assert_eq!(result.entries[1].title, "Junior Analyst");
        assert_eq!(result.entries[1].dates, DateRange::default());
    }

    #[test]
    fn bullets_without_heads_in_a_certifications_section_are_entries() {
        let result = parse(
            SectionKind::Certifications,
            &[
                "- AWS Certified Solutions Architect, 2022",
                "- Scrum Master",
            ],
        );
        let titles: Vec<_> = result.entries.iter().map(|e| e.title.as_str()).collect();
        assert_eq!(
            titles,
            ["AWS Certified Solutions Architect", "Scrum Master"]
        );
        assert!(result.entries[0].dates.start.is_some());
    }

    #[test]
    fn a_wrapped_bullet_continues_on_a_lowercase_line() {
        let result = parse(
            SectionKind::Experience,
            &[
                "Engineer, Org | 2020 - 2021",
                "- Designed the warehouse used by operations and",
                "billing teams",
            ],
        );
        assert_eq!(
            result.entries[0].bullets,
            ["Designed the warehouse used by operations and billing teams"]
        );
    }
}
