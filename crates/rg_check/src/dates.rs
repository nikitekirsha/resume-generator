//! Date rules: complete ranges, one format, newest first, no overlaps, nothing in the future.

use rg_model::resolve::{ResolvedBody, ResolvedEntry, ResolvedResume};
use rg_model::{DateEnd, DateRange, PartialDate, SectionKind};

use crate::check::Findings;
use crate::content::default_section_name;
use rg_i18n::{tr, trf, trn};

use crate::finding::{Finding, Rule, Target};

/// Jobs may overlap by this many months before the overlap is reported: a handover or a side
/// job is normal, three months is the usual notice period.
const OVERLAP_TOLERANCE_MONTHS: i32 = 3;

/// Two overlapping jobs: where each is and how it is called.
type Overlap = ((Target, String), (Target, String));

/// What the date rules found in the entries the version shows.
#[derive(Default)]
struct DateIssues {
    missing: Vec<Target>,
    mixed: Vec<Target>,
    unordered: Vec<Target>,
    unordered_sections: Vec<String>,
    overlaps: Vec<Overlap>,
    future: Vec<Target>,
    any_dates: bool,
}

/// Runs the date rules over the entries the version shows. Returns whether the resume has dated
/// entries and every date rule is quiet, which is what the "Dates are consistent" pass says.
pub(crate) fn check_dates(resume: &ResolvedResume, today: PartialDate, out: &mut Findings) -> bool {
    let issues = scan(resume, today);
    let before = out.hints.len();
    report(
        issues.missing,
        issues.mixed,
        issues.unordered,
        &issues.unordered_sections,
        out,
    );
    report_overlaps_and_future(&issues.overlaps, issues.future, out);
    issues.any_dates && out.hints.len() == before
}

fn scan(resume: &ResolvedResume, today: PartialDate) -> DateIssues {
    let mut issues = DateIssues::default();
    for section in &resume.sections {
        let ResolvedBody::Entries(entries) = &section.body else {
            continue;
        };
        issues.any_dates |= entries
            .iter()
            .any(|e| e.dates.start.is_some() || e.dates.end != DateEnd::None);
        if section.kind == SectionKind::Experience {
            issues.missing.extend(
                entries
                    .iter()
                    .filter(|e| e.dates.start.is_none() || e.dates.end == DateEnd::None)
                    .map(node),
            );
            issues.overlaps.extend(overlapping_pairs(entries, today));
        }
        issues.mixed.extend(minority_format(entries));
        let out_of_order = out_of_order(entries);
        if !out_of_order.is_empty() {
            issues.unordered_sections.push(match &section.title {
                Some(title) if !title.text.is_empty() => title.text.to_string(),
                _ => default_section_name(section.kind).into_owned(),
            });
            issues.unordered.extend(out_of_order);
        }
        if section.kind != SectionKind::Education {
            issues.future.extend(
                entries
                    .iter()
                    .filter(|e| is_in_future(e.dates, today))
                    .map(node),
            );
        }
    }
    issues
}

fn report(
    missing: Vec<Target>,
    mixed: Vec<Target>,
    unordered: Vec<Target>,
    unordered_sections: &[String],
    out: &mut Findings,
) {
    if !missing.is_empty() {
        let title = trn(
            missing.len() as u64,
            "A job has no complete dates",
            "{count} jobs have no complete dates",
            &[],
        );
        out.hints.push(
            Finding::new(
                Rule::MissingDates,
                title,
                tr("Screening tools build your timeline from start and end dates."),
            )
            .with_targets(missing),
        );
    }
    if !mixed.is_empty() {
        out.hints.push(
            Finding::new(
                Rule::InconsistentDateFormats,
                tr("Dates mix months and years only"),
                tr("Pick one format for a section, for example \"Mar 2021\"."),
            )
            .with_targets(mixed),
        );
    }
    if !unordered.is_empty() {
        let title = match unordered_sections {
            [one] => trf("{section} is not newest first", &[("section", one)]),
            _ => tr("Some sections are not newest first").into_owned(),
        };
        out.hints.push(
            Finding::new(
                Rule::NotNewestFirst,
                title,
                tr("Readers and parsers expect the latest entry on top."),
            )
            .with_targets(unordered),
        );
    }
}

fn report_overlaps_and_future(overlaps: &[Overlap], future: Vec<Target>, out: &mut Findings) {
    if !overlaps.is_empty() {
        let title = match overlaps {
            [(a, b)] => trf("\"{a}\" and \"{b}\" overlap", &[("a", &a.1), ("b", &b.1)]),
            pairs => trn(
                pairs.len() as u64,
                "{count} pair of jobs overlap",
                "{count} pairs of jobs overlap",
                &[],
            ),
        };
        let targets = overlaps
            .iter()
            .flat_map(|(a, b)| [a.0.clone(), b.0.clone()])
            .collect();
        out.hints.push(
            Finding::new(
                Rule::OverlappingDates,
                title,
                tr("Overlapping dates read as a mistake. Shorten one of the two."),
            )
            .with_targets(targets),
        );
    }
    if !future.is_empty() {
        out.hints.push(
            Finding::new(
                Rule::FutureDates,
                trn(
                    future.len() as u64,
                    "{count} entry has dates that lie in the future",
                    "{count} entries have dates that lie in the future",
                    &[],
                ),
                tr("Use \"Present\" for a job that has not ended."),
            )
            .with_targets(future),
        );
    }
}

fn node(entry: &ResolvedEntry) -> Target {
    Target::Node(entry.id.clone())
}

fn label(entry: &ResolvedEntry) -> String {
    if entry.organization.text.is_empty() {
        entry.title.text.to_string()
    } else {
        entry.organization.text.to_string()
    }
}

/// Months since year 0 for `date`, with `default_month` where only the year is known.
fn month_index(date: PartialDate, default_month: u8) -> i32 {
    i32::from(date.year) * 12 + i32::from(date.month.unwrap_or(default_month))
}

/// Start and end of a range in months; an end that is "Present" is `today`. `None` when a
/// bound is missing.
fn span(dates: DateRange, today: PartialDate) -> Option<(i32, i32)> {
    let start = month_index(dates.start?, 1);
    let end = match dates.end {
        DateEnd::None => return None,
        DateEnd::Present => month_index(today, 12),
        DateEnd::Date(end) => month_index(end, 12),
    };
    Some((start, end))
}

fn overlapping_pairs(entries: &[ResolvedEntry], today: PartialDate) -> Vec<Overlap> {
    let spans: Vec<_> = entries
        .iter()
        .filter_map(|e| span(e.dates, today).map(|s| (e, s)))
        .collect();
    let mut pairs = Vec::new();
    for (i, (a, (a_start, a_end))) in spans.iter().enumerate() {
        for (b, (b_start, b_end)) in &spans[i + 1..] {
            let overlap = (*a_end).min(*b_end) - (*a_start).max(*b_start);
            if overlap > OVERLAP_TOLERANCE_MONTHS {
                pairs.push(((node(a), label(a)), (node(b), label(b))));
            }
        }
    }
    pairs
}

/// Whether a start or end date is after `today`. An unspecified month counts as January, so a
/// year-only date in the current year is not in the future.
fn is_in_future(dates: DateRange, today: PartialDate) -> bool {
    let now = month_index(today, 1);
    dates.start.is_some_and(|d| month_index(d, 1) > now)
        || matches!(dates.end, DateEnd::Date(d) if month_index(d, 1) > now)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Grain {
    Year,
    Month,
}

fn grain(date: PartialDate) -> Grain {
    if date.month.is_some() {
        Grain::Month
    } else {
        Grain::Year
    }
}

fn grains(dates: DateRange) -> Vec<Grain> {
    let end = match dates.end {
        DateEnd::Date(d) => Some(grain(d)),
        _ => None,
    };
    dates.start.map(grain).into_iter().chain(end).collect()
}

/// The entries of a section whose dates are in the less used format, when the section uses both.
/// With equal use the year-only entries are the odd ones, because month dates carry more.
fn minority_format(entries: &[ResolvedEntry]) -> Vec<Target> {
    let all: Vec<Grain> = entries.iter().flat_map(|e| grains(e.dates)).collect();
    let months = all.iter().filter(|g| **g == Grain::Month).count();
    let years = all.len() - months;
    if months == 0 || years == 0 {
        return Vec::new();
    }
    let odd = if months >= years {
        Grain::Year
    } else {
        Grain::Month
    };
    entries
        .iter()
        .filter(|e| grains(e.dates).contains(&odd))
        .map(node)
        .collect()
}

/// Sort key of an entry: when it ended (a running job is the latest), then when it began.
fn recency(dates: DateRange) -> Option<(i32, i32)> {
    let start = dates.start.map(|d| month_index(d, 1));
    let end = match dates.end {
        DateEnd::Present => Some(i32::MAX),
        DateEnd::Date(d) => Some(month_index(d, 12)),
        DateEnd::None => start,
    };
    Some((end?, start.unwrap_or(i32::MIN)))
}

/// The entries that are newer than the entry above them.
fn out_of_order(entries: &[ResolvedEntry]) -> Vec<Target> {
    let dated: Vec<_> = entries
        .iter()
        .filter_map(|e| recency(e.dates).map(|key| (e, key)))
        .collect();
    dated
        .windows(2)
        .filter(|pair| pair[1].1 > pair[0].1)
        .map(|pair| node(pair[1].0))
        .collect()
}
