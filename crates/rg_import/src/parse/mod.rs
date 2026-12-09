//! Turning lines of text into a [`Parsed`] resume: headings split the lines into sections, the
//! lines before the first heading are the header, and each section is read by the parser of its
//! kind.

pub(crate) mod contacts;
pub(crate) mod dates;
mod entries;
mod header;
mod lists;
pub(crate) mod model;
pub(crate) mod util;
pub(crate) mod vocab;

use rg_model::{PartialDate, SectionKind};

use crate::language::Lang;
use crate::line::{Hint, Line};
use contacts::PhoneRegion;
use dates::{Placement, find_range};
use entries::{EntryContext, parse_entries};
use lists::{parse_items, parse_languages, parse_prose, parse_skills};
use model::{Note, Parsed, ParsedBody, ParsedSection};
use util::{is_all_caps, strip_bullet, title_case, word_count};
use vocab::{heading_kind, normalize_heading};

/// What the parser needs to know about the text.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Context {
    pub today: PartialDate,
    pub language: Lang,
}

impl Context {
    fn region(self) -> PhoneRegion {
        match self.language {
            Lang::De => PhoneRegion::Germany,
            Lang::Ru => PhoneRegion::Russia,
            Lang::En => PhoneRegion::English,
        }
    }
}

/// A heading found in the lines.
struct Heading {
    index: usize,
    kind: Option<SectionKind>,
    text: String,
}

/// Page numbers and the like, which are never content.
fn is_page_furniture(text: &str) -> bool {
    let lower = text.trim().to_lowercase();
    // "2", "2 / 3": a page number, not a year.
    let digits_only = lower.split('/').all(|part| {
        (1..=3).contains(&part.trim().len()) && part.trim().chars().all(|c| c.is_ascii_digit())
    });
    let page = ["page ", "seite ", "стр.", "страница "].iter().any(|p| {
        lower.starts_with(p)
            && lower.chars().filter(char::is_ascii_digit).count() >= 1
            && word_count(&lower) <= 4
    });
    digits_only || page
}

fn find_headings(lines: &[Line]) -> Vec<Heading> {
    let mut headings = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let text = line.text.trim();
        if text.is_empty()
            || text.contains('\t') && heading_kind(text.split('\t').next().unwrap_or("")).is_none()
        {
            continue;
        }
        if let Some(kind) = heading_kind(text) {
            headings.push(Heading {
                index,
                kind: Some(kind),
                text: text.to_owned(),
            });
            continue;
        }
        let unknown_hint = line.hint == Hint::Heading && index > 0;
        // An unknown heading in capitals counts only after a known one: the headline of the
        // header may be in capitals too.
        let unknown_caps = !headings.is_empty()
            && is_all_caps(text)
            && word_count(text) <= 5
            && text.chars().count() <= 48
            && !text.chars().any(|c| c.is_ascii_digit() || c == '@')
            && strip_bullet(text).is_none();
        if unknown_hint || unknown_caps {
            headings.push(Heading {
                index,
                kind: None,
                text: text.to_owned(),
            });
        }
    }
    headings
}

/// The title to keep for a heading: none when it is the default title of its kind in the text's
/// language (layout writes the localized default itself), the heading as written otherwise.
fn custom_title(heading: &str, kind: SectionKind, language: Lang) -> Option<String> {
    let normalized = normalize_heading(heading);
    let default = rg_layout_default_title(kind, language).to_lowercase();
    if normalized == default {
        return None;
    }
    let text = heading.trim().trim_end_matches(':').trim();
    Some(if is_all_caps(text) {
        title_case(text)
    } else {
        text.to_owned()
    })
}

/// The default section titles of the importer's languages (the strings layout writes).
fn rg_layout_default_title(kind: SectionKind, language: Lang) -> &'static str {
    let (en, de, ru) = match kind {
        SectionKind::Summary => ("Summary", "Profil", "О себе"),
        SectionKind::Experience => ("Experience", "Berufserfahrung", "Опыт работы"),
        SectionKind::Education => ("Education", "Ausbildung", "Образование"),
        SectionKind::Skills => ("Skills", "Kenntnisse", "Навыки"),
        SectionKind::Languages => ("Languages", "Sprachen", "Языки"),
        SectionKind::Projects => ("Projects", "Projekte", "Проекты"),
        SectionKind::Certifications => ("Certifications", "Zertifikate", "Сертификаты"),
        SectionKind::Publications => ("Publications", "Veröffentlichungen", "Публикации"),
        SectionKind::Volunteering => ("Volunteering", "Ehrenamt", "Волонтёрство"),
        SectionKind::Awards => ("Awards", "Auszeichnungen", "Награды"),
        SectionKind::TextBlock => ("Additional information", "Weitere Angaben", "Дополнительно"),
        SectionKind::ItemList => ("Other", "Sonstiges", "Прочее"),
    };
    match language {
        Lang::En => en,
        Lang::De => de,
        Lang::Ru => ru,
    }
}

/// Reads lines into a resume. Pure: the same lines give the same result.
pub(crate) fn parse(lines: &[Line], context: Context) -> Parsed {
    let lines: Vec<Line> = lines
        .iter()
        .filter(|l| !is_page_furniture(&l.text))
        .cloned()
        .collect();
    let region = context.region();
    let headings = find_headings(&lines);
    let zone_end = headings
        .first()
        .map_or_else(|| header_end_without_headings(&lines, context), |h| h.index);
    let mut parsed = Parsed::default();
    let header_lines: Vec<&Line> = lines[..zone_end].iter().collect();
    let header = header::parse_header(&header_lines, region);
    parsed.name = header.name;
    parsed.headline = header.headline;
    parsed.contacts = header.contacts;
    parsed
        .notes
        .extend(header.unmatched.into_iter().map(|text| Note {
            text,
            section: None,
        }));
    if !header.prose.is_empty() {
        parsed.add_section(
            ParsedSection {
                kind: SectionKind::Summary,
                title: None,
                body: ParsedBody::Prose(header.prose.join(" ")),
                keywords_label: None,
                items_in_row: false,
            },
            Vec::new(),
        );
    }
    let (left_edge, right_edge) = edges(&lines);
    let entry_context = |kind| EntryContext {
        today: context.today,
        kind,
        region,
        right_edge,
        left_edge,
    };
    if headings.is_empty() {
        // No headings: the rest is a job list when it has dated lines, a summary otherwise.
        let rest: Vec<&Line> = lines[zone_end..].iter().collect();
        let dated = rest
            .iter()
            .any(|l| find_range(&l.text, Placement::Edge, context.today).is_some());
        if dated {
            let section = entry_section(
                SectionKind::Experience,
                None,
                &rest,
                &entry_context(SectionKind::Experience),
                parsed.sections.len(),
            );
            parsed.add_section(section.0, section.1);
        } else if !rest.is_empty() {
            parsed.add_section(
                ParsedSection {
                    kind: SectionKind::Summary,
                    title: None,
                    body: ParsedBody::Prose(parse_prose(&rest)),
                    keywords_label: None,
                    items_in_row: false,
                },
                Vec::new(),
            );
        }
        return parsed;
    }
    for (n, heading) in headings.iter().enumerate() {
        let end = headings.get(n + 1).map_or(lines.len(), |h| h.index);
        let body: Vec<&Line> = lines[heading.index + 1..end].iter().collect();
        let index = parsed.sections.len();
        let (section, notes) = read_section(heading, &body, context, &entry_context, index);
        parsed.add_section(section, notes);
    }
    parsed
}

/// Without headings, the header ends before the first dated or bulleted line (and before the
/// title line above a line of dates alone).
fn header_end_without_headings(lines: &[Line], context: Context) -> usize {
    let first = lines.iter().position(|l| {
        strip_bullet(l.text.trim()).is_some()
            || l.hint == Hint::Bullet
            || find_range(&l.text, Placement::Edge, context.today).is_some()
    });
    let Some(first) = first else {
        return lines.len();
    };
    let date_only = find_range(&lines[first].text, Placement::Whole, context.today).is_some();
    // The name takes the first line; a title above the dates belongs to the entry.
    if date_only && first >= 3 {
        first - 1
    } else {
        first
    }
}

/// The left and right edge of the text, when the lines carry positions.
fn edges(lines: &[Line]) -> (f32, f32) {
    let positioned = || lines.iter().filter(|l| l.right > 0.0);
    let left = positioned().map(|l| l.left).fold(f32::INFINITY, f32::min);
    let right = positioned().map(|l| l.right).fold(0.0, f32::max);
    if right > 0.0 {
        (left, right)
    } else {
        (0.0, 0.0)
    }
}

fn entry_section(
    kind: SectionKind,
    title: Option<String>,
    body: &[&Line],
    context: &EntryContext,
    index: usize,
) -> (ParsedSection, Vec<Note>) {
    let result = parse_entries(body, context);
    let notes = result
        .unmatched
        .into_iter()
        .map(|text| Note {
            text,
            section: Some(index),
        })
        .collect();
    (
        ParsedSection {
            kind,
            title,
            body: ParsedBody::Entries(result.entries),
            keywords_label: result.keywords_label,
            items_in_row: false,
        },
        notes,
    )
}

fn read_section(
    heading: &Heading,
    body: &[&Line],
    context: Context,
    entry_context: &dyn Fn(SectionKind) -> EntryContext,
    index: usize,
) -> (ParsedSection, Vec<Note>) {
    let mut kind = heading.kind.unwrap_or(SectionKind::TextBlock);
    let note = |text: String| Note {
        text,
        section: Some(index),
    };
    if heading.kind.is_none() {
        // An unknown heading: dated lines make it a list of entries, bullets a list of items.
        let dated = body.iter().any(|l| {
            find_range(&l.text, Placement::Edge, context.today).is_some()
                && strip_bullet(&l.text).is_none()
        });
        let bulleted = !body.is_empty()
            && body
                .iter()
                .all(|l| strip_bullet(l.text.trim()).is_some() || l.hint == Hint::Bullet);
        kind = if dated {
            SectionKind::Projects
        } else if bulleted {
            SectionKind::ItemList
        } else {
            SectionKind::TextBlock
        };
    }
    let title = match heading.kind {
        Some(kind) => custom_title(&heading.text, kind, context.language),
        None => custom_title(&heading.text, kind, context.language)
            .or_else(|| Some(heading.text.trim().to_owned())),
    };
    match kind {
        SectionKind::Experience
        | SectionKind::Education
        | SectionKind::Projects
        | SectionKind::Certifications
        | SectionKind::Publications
        | SectionKind::Volunteering
        | SectionKind::Awards => entry_section(kind, title, body, &entry_context(kind), index),
        SectionKind::Skills => {
            let result = parse_skills(body);
            (
                ParsedSection {
                    kind,
                    title,
                    body: ParsedBody::SkillGroups(result.groups),
                    keywords_label: None,
                    items_in_row: false,
                },
                result.unmatched.into_iter().map(note).collect(),
            )
        }
        SectionKind::Languages => {
            let result = parse_languages(body);
            (
                ParsedSection {
                    kind,
                    title,
                    body: ParsedBody::Languages(result.items),
                    keywords_label: None,
                    items_in_row: false,
                },
                result.unmatched.into_iter().map(note).collect(),
            )
        }
        SectionKind::ItemList => {
            let (items, in_row) = parse_items(body);
            (
                ParsedSection {
                    kind,
                    title,
                    body: ParsedBody::Items(items),
                    keywords_label: None,
                    items_in_row: in_row,
                },
                Vec::new(),
            )
        }
        SectionKind::Summary | SectionKind::TextBlock => (
            ParsedSection {
                kind,
                title,
                body: ParsedBody::Prose(parse_prose(body)),
                keywords_label: None,
                items_in_row: false,
            },
            Vec::new(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::line::lines_from_text;

    const CONTEXT: Context = Context {
        today: PartialDate {
            year: 2026,
            month: Some(11),
        },
        language: Lang::En,
    };

    fn parse_text(text: &str) -> Parsed {
        parse(&lines_from_text(text), CONTEXT)
    }

    #[test]
    fn headings_split_the_text_into_sections_of_the_right_kinds() {
        let parsed = parse_text(
            "Alex Morgan\nSenior Data Engineer\n\nEXPERIENCE\nEngineer, Org | 2020 - 2021\n- Did things\n\nEDUCATION\nBSc, TU Berlin | 2012 - 2016\n\nSKILLS\nPython, SQL\n\nLANGUAGES\nEnglish (fluent)",
        );
        let kinds: Vec<_> = parsed.sections.iter().map(|s| s.kind).collect();
        assert_eq!(
            kinds,
            [
                SectionKind::Experience,
                SectionKind::Education,
                SectionKind::Skills,
                SectionKind::Languages
            ]
        );
        assert_eq!(parsed.name, "Alex Morgan");
        assert!(parsed.sections.iter().all(|s| s.title.is_none()));
    }

    #[test]
    fn a_kind_that_appears_once_joins_its_earlier_section_and_custom_ones_repeat() {
        let parsed = parse_text(
            "Alex Morgan\n\nPROJECTS\nTracker | 2020 - 2021\n- Built it\n\nMY HOBBIES\n- Chess\n\nEXPERIENCE\nEngineer, Org | 2019 - 2021\n\nPROJECTS\nPlanner | 2022 - 2023\n- Planned it\n\nMY CLUBS\n- Rowing",
        );
        let kinds: Vec<_> = parsed.sections.iter().map(|s| s.kind).collect();
        assert_eq!(
            kinds,
            [
                SectionKind::Projects,
                SectionKind::ItemList,
                SectionKind::Experience,
                SectionKind::ItemList
            ]
        );
        let ParsedBody::Entries(projects) = &parsed.sections[0].body else {
            panic!("{:?}", parsed.sections[0].body);
        };
        let titles: Vec<_> = projects.iter().map(|p| p.title.as_str()).collect();
        assert_eq!(titles, ["Tracker", "Planner"]);
    }

    #[test]
    fn german_and_russian_headings_are_recognized() {
        let de = parse_text(
            "Anna Berg\n\nBerufserfahrung\nEntwicklerin, Firma | 03/2019 - heute\n\nAusbildung\nBSc, TU | 2012 - 2016",
        );
        assert_eq!(de.sections[0].kind, SectionKind::Experience);
        assert_eq!(de.sections[1].kind, SectionKind::Education);
        let ru = parse_text(
            "Иван Петров\n\nОпыт работы\nИнженер, Компания | мар 2019 - н. в.\n\nОбразование\nБакалавр, МГУ | 2012 - 2016",
        );
        assert_eq!(ru.sections[0].kind, SectionKind::Experience);
        assert_eq!(ru.sections[1].kind, SectionKind::Education);
    }

    #[test]
    fn an_unknown_heading_in_capitals_after_a_known_one_is_a_custom_section() {
        let parsed = parse_text(
            "Alex\n\nEXPERIENCE\nEngineer, Org | 2020 - 2021\n\nMY HOBBIES\n- Chess\n- Hiking",
        );
        assert_eq!(parsed.sections[1].kind, SectionKind::ItemList);
        assert_eq!(parsed.sections[1].title.as_deref(), Some("My Hobbies"));
    }

    #[test]
    fn a_synonym_heading_keeps_its_own_title_and_a_default_heading_does_not() {
        let parsed = parse_text(
            "Alex\n\nWORK HISTORY\nEngineer, Org | 2020 - 2021\n\nEDUCATION\nBSc, TU Berlin | 2012 - 2016",
        );
        assert_eq!(parsed.sections[0].title.as_deref(), Some("Work History"));
        assert_eq!(parsed.sections[1].title, None);
    }

    #[test]
    fn text_without_headings_but_with_dated_lines_becomes_experience() {
        let parsed = parse_text(
            "Alex Morgan\nalex@example.com\n\nEngineer, Org | 2020 - 2021\n- Did things",
        );
        assert_eq!(parsed.sections.len(), 1);
        assert_eq!(parsed.sections[0].kind, SectionKind::Experience);
    }

    #[test]
    fn page_numbers_are_dropped() {
        let parsed = parse_text(
            "Alex Morgan\n\nSUMMARY\nSome words about me that are long enough.\nPage 2 of 3\n2",
        );
        assert_eq!(parsed.notes, vec![]);
    }
}
