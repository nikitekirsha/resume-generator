//! The rows of the review: a summary line and a status for each part of the resume.

use std::borrow::Cow;

use rg_i18n::{tr, trf, trn};
use rg_model::{
    Contact, DateEnd, DateRange, Entry, LangTag, NodeId, PartialDate, Resume, Section, SectionBody,
    SectionKind, format_phone_international,
};

use crate::draft::{Doubt, DoubtKind, DoubtTarget, ReviewItem, ReviewSection, ReviewStatus};

/// Short month names in the interface language.
fn months() -> [Cow<'static, str>; 12] {
    [
        tr("Jan"),
        tr("Feb"),
        tr("Mar"),
        tr("Apr"),
        // The short name of May, which English writes in full.
        tr("May "),
        tr("Jun"),
        tr("Jul"),
        tr("Aug"),
        tr("Sep"),
        tr("Oct"),
        tr("Nov"),
        tr("Dec"),
    ]
}

/// Full month names in the interface language.
fn full_months() -> [Cow<'static, str>; 12] {
    [
        tr("January"),
        tr("February"),
        tr("March"),
        tr("April"),
        tr("May"),
        tr("June"),
        tr("July"),
        tr("August"),
        tr("September"),
        tr("October"),
        tr("November"),
        tr("December"),
    ]
}

fn month_name(date: PartialDate, names: &[Cow<'static, str>; 12]) -> String {
    match date.month.and_then(|m| names.get(usize::from(m) - 1)) {
        Some(name) => trf(
            "{month} {year}",
            &[("month", &name.trim()), ("year", &date.year)],
        ),
        None => date.year.to_string(),
    }
}

/// "Mar 2021–Present", "2012–2016".
pub(crate) fn short_range(range: DateRange) -> String {
    format_range(range, &months(), "\u{2013}")
}

/// "June 2018 – February 2021": the form a doubt's explanation uses.
pub(crate) fn long_range(range: DateRange) -> String {
    format_range(range, &full_months(), " \u{2013} ")
}

fn format_range(range: DateRange, names: &[Cow<'static, str>; 12], dash: &str) -> String {
    let start = range.start.map(|d| month_name(d, names));
    let end = match range.end {
        DateEnd::None => None,
        DateEnd::Date(d) => Some(month_name(d, names)),
        DateEnd::Present => Some(tr("Present").into_owned()),
    };
    match (start, end) {
        (Some(s), Some(e)) => format!("{s}{dash}{e}"),
        (Some(t), None) | (None, Some(t)) => t,
        (None, None) => String::new(),
    }
}

fn text<'a>(value: &'a rg_model::Text, lang: &LangTag) -> &'a str {
    value.get(lang).unwrap_or_default()
}

fn contacts_summary(resume: &Resume) -> String {
    let mut parts = Vec::new();
    if resume
        .contacts
        .iter()
        .any(|c| matches!(c, Contact::Email { .. }))
    {
        parts.push(tr("email").into_owned());
    }
    if let Some(number) = resume.contacts.iter().find_map(|c| match c {
        Contact::Phone { number, .. } => Some(number),
        _ => None,
    }) {
        parts.push(trf(
            "phone (formatted {number})",
            &[("number", &format_phone_international(number))],
        ));
    }
    let links = resume
        .contacts
        .iter()
        .filter(|c| matches!(c, Contact::Link { .. }))
        .count();
    if links > 0 {
        parts.push(trn(links as u64, "{count} link", "{count} links", &[]));
    }
    if parts.is_empty() {
        tr("No email, phone or links found").into_owned()
    } else {
        parts.join(" \u{b7} ")
    }
}

/// "3 jobs", "1 school": how many entries a section of `kind` has.
fn entry_count(kind: SectionKind, count: usize) -> String {
    let count = count as u64;
    match kind {
        SectionKind::Experience => trn(count, "{count} job", "{count} jobs", &[]),
        SectionKind::Education => trn(count, "{count} school", "{count} schools", &[]),
        SectionKind::Projects => trn(count, "{count} project", "{count} projects", &[]),
        SectionKind::Certifications => trn(
            count,
            "{count} certification",
            "{count} certifications",
            &[],
        ),
        SectionKind::Publications => trn(count, "{count} publication", "{count} publications", &[]),
        SectionKind::Volunteering => trn(count, "{count} role", "{count} roles", &[]),
        SectionKind::Awards => trn(count, "{count} award", "{count} awards", &[]),
        _ => trn(count, "{count} entry", "{count} entries", &[]),
    }
}

fn single_entry_line(entry: &Entry, lang: &LangTag) -> String {
    [
        text(&entry.title, lang).to_owned(),
        text(&entry.organization, lang).to_owned(),
        short_range(entry.dates),
    ]
    .into_iter()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join(" \u{b7} ")
}

fn section_summary(section: &Section, lang: &LangTag) -> String {
    match &section.body {
        SectionBody::Prose(prose) => {
            let words = rg_model::count_words(text(prose, lang)) as u64;
            trn(words, "{count} word", "{count} words", &[])
        }
        SectionBody::Entries(entries) => match entries.as_slice() {
            [only] if section.kind == SectionKind::Education => single_entry_line(only, lang),
            _ => entry_count(section.kind, entries.len()),
        },
        SectionBody::SkillGroups(groups) => {
            let skills: usize = groups.iter().map(|g| g.skills.len()).sum();
            let labelled = groups.iter().filter(|g| !g.label.is_empty()).count();
            if labelled > 0 {
                format!(
                    "{} \u{b7} {}",
                    trn(groups.len() as u64, "{count} group", "{count} groups", &[]),
                    trn(skills as u64, "{count} skill", "{count} skills", &[])
                )
            } else {
                trn(skills as u64, "{count} skill", "{count} skills", &[])
            }
        }
        SectionBody::Languages(items) => {
            if items.len() <= 4 {
                items
                    .iter()
                    .map(|i| {
                        let level = text(&i.level, lang);
                        let name = text(&i.language, lang);
                        if level.is_empty() {
                            name.to_owned()
                        } else {
                            format!("{name} ({level})")
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" \u{b7} ")
            } else {
                trn(
                    items.len() as u64,
                    "{count} language",
                    "{count} languages",
                    &[],
                )
            }
        }
        SectionBody::Items(items) => trn(items.len() as u64, "{count} item", "{count} items", &[]),
    }
}

/// The section that holds a node, searching entries, groups and the section itself.
fn section_of(resume: &Resume, node: &NodeId) -> Option<NodeId> {
    resume.sections.iter().find_map(|section| {
        let holds = section.id == *node
            || match &section.body {
                SectionBody::Entries(entries) => entries.iter().any(|e| e.id == *node),
                SectionBody::SkillGroups(groups) => groups.iter().any(|g| g.id == *node),
                _ => false,
            };
        holds.then(|| section.id.clone())
    })
}

fn row(section: ReviewSection, summary: String, doubts: Vec<Doubt>) -> ReviewItem {
    let status = if doubts.iter().any(Doubt::needs_check) {
        ReviewStatus::Check
    } else {
        ReviewStatus::Ok
    };
    ReviewItem {
        section,
        summary,
        status,
        doubts,
    }
}

/// Builds the review rows: name, headline, contacts, every section, and the notes.
pub(crate) fn rows(resume: &Resume, notes: &[String], doubts: &[Doubt]) -> Vec<ReviewItem> {
    let lang = &resume.languages.primary;
    let for_row = |wanted: &dyn Fn(&Doubt) -> bool| -> Vec<Doubt> {
        doubts.iter().filter(|d| wanted(d)).cloned().collect()
    };
    let mut rows = Vec::new();
    let name = text(&resume.header.name, lang);
    rows.push(row(
        ReviewSection::Name,
        if name.is_empty() {
            tr("No name found").into_owned()
        } else {
            name.to_owned()
        },
        for_row(&|d| matches!(d.target, DoubtTarget::Field(_))),
    ));
    let headline = text(&resume.header.headline, lang);
    rows.push(row(
        ReviewSection::Headline,
        if headline.is_empty() {
            tr("No headline").into_owned()
        } else {
            headline.to_owned()
        },
        Vec::new(),
    ));
    rows.push(row(
        ReviewSection::Contacts,
        contacts_summary(resume),
        Vec::new(),
    ));
    for section in &resume.sections {
        let own = for_row(&|d| {
            d.kind != DoubtKind::UnmatchedLine
                && matches!(&d.target, DoubtTarget::Node(node) if section_of(resume, node).as_ref() == Some(&section.id))
        });
        rows.push(row(
            ReviewSection::Section {
                id: section.id.clone(),
                kind: section.kind,
            },
            section_summary(section, lang),
            own,
        ));
    }
    if !notes.is_empty() {
        rows.push(row(
            ReviewSection::Notes,
            trn(
                notes.len() as u64,
                "{count} unmatched line will be kept as notes",
                "{count} unmatched lines will be kept as notes",
                &[],
            ),
            for_row(&|d| d.kind == DoubtKind::UnmatchedLine),
        ));
    }
    rows
}
