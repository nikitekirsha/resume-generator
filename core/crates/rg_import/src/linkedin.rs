//! The `LinkedIn` "Get a copy of your data" archive: CSV files read with their real column names.
//!
//! No sign-in and no scraping: the user downloads the ZIP from `LinkedIn` and gives it to the app.
//! Read: `Profile.csv` (First Name, Last Name, Headline, Summary, Geo Location, Websites),
//! `Positions.csv` (Company Name, Title, Description, Location, Started On, Finished On),
//! `Education.csv` (School Name, Start Date, End Date, Notes, Degree Name), `Skills.csv` (Name),
//! and when present `Languages.csv` (Name, Proficiency) and `Certifications.csv` (Name, Url,
//! Authority, Started On, Finished On).

use std::collections::HashMap;
use std::io::{Cursor, Read};

use rg_model::{DateEnd, DateRange, LinkKind, PartialDate, SectionKind};
use zip::ZipArchive;

use crate::error::ImportError;
use crate::parse::contacts::ParsedContact;
use crate::parse::dates::parse_date_text;
use crate::parse::model::{
    Parsed, ParsedBody, ParsedEntry, ParsedGroup, ParsedLanguage, ParsedSection,
};
use crate::parse::util::strip_bullet;

/// What the archive held.
pub(crate) struct LinkedInExport {
    pub parsed: Parsed,
    /// All the text, for language detection.
    pub text: String,
    pub words: usize,
}

type Row = HashMap<String, String>;

#[allow(clippy::needless_pass_by_value)] // used as a `map_err` callback
fn invalid(message: impl ToString) -> ImportError {
    ImportError::InvalidLinkedIn(message.to_string())
}

/// The CSV files of the archive by lowercase file name (folders are ignored).
fn read_files(bytes: &[u8]) -> Result<HashMap<String, Vec<u8>>, ImportError> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(invalid)?;
    let mut files = HashMap::new();
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).map_err(invalid)?;
        if file.is_dir() {
            continue;
        }
        let name = file
            .name()
            .map(|n| n.rsplit('/').next().unwrap_or_default().to_lowercase())
            .unwrap_or_default();
        if std::path::Path::new(&name)
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("csv"))
        {
            let mut content = Vec::new();
            file.read_to_end(&mut content).map_err(invalid)?;
            files.insert(name, content);
        }
    }
    Ok(files)
}

fn read_table(bytes: &[u8]) -> Result<Vec<Row>, ImportError> {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    let mut reader = csv::ReaderBuilder::new()
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(bytes);
    let headers = reader.headers().map_err(invalid)?.clone();
    let mut rows = Vec::new();
    for record in reader.records() {
        let record = record.map_err(invalid)?;
        let row: Row = headers
            .iter()
            .zip(record.iter())
            .map(|(h, v)| (h.to_owned(), v.to_owned()))
            .collect();
        if row.values().any(|v| !v.is_empty()) {
            rows.push(row);
        }
    }
    Ok(rows)
}

fn field<'a>(row: &'a Row, name: &str) -> &'a str {
    row.get(name).map_or("", String::as_str)
}

/// "Berlin, Berlin, Germany" is "Berlin, Germany".
fn dedupe_place(place: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in place.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        if parts.last() != Some(&part) {
            parts.push(part);
        }
    }
    parts.join(", ")
}

/// `[PERSONAL:https://example.com],[OTHER:https://github.com/x]` → the URLs.
fn websites(text: &str) -> Vec<String> {
    text.split(',')
        .map(|part| part.trim().trim_matches(['[', ']']))
        .map(|part| part.split_once(':').map_or(part, |(_, url)| url))
        .filter(|url| !url.is_empty())
        .map(str::to_owned)
        .collect()
}

fn link_contact(url: &str) -> ParsedContact {
    let lower = url.to_lowercase();
    let kind = if lower.contains("linkedin.") {
        LinkKind::LinkedIn
    } else if lower.contains("github.") {
        LinkKind::GitHub
    } else {
        LinkKind::Website
    };
    ParsedContact::Link {
        kind,
        url: url.to_owned(),
    }
}

/// The description of a position: bulleted lines are bullets; a paragraph is a description;
/// several unmarked lines are bullets.
fn description_parts(text: &str) -> (String, Vec<String>) {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let marked = lines.iter().any(|l| strip_bullet(l).is_some());
    match lines.as_slice() {
        [] => (String::new(), Vec::new()),
        [only] if strip_bullet(only).is_none() => ((*only).to_owned(), Vec::new()),
        _ if marked => {
            let mut description = Vec::new();
            let mut bullets = Vec::new();
            for line in lines {
                match strip_bullet(line) {
                    Some(item) => bullets.push(item.to_owned()),
                    None if bullets.is_empty() => description.push(line),
                    None => {
                        if let Some(last) = bullets.last_mut() {
                            last.push(' ');
                            last.push_str(line);
                        }
                    }
                }
            }
            (description.join(" "), bullets)
        }
        _ => (
            String::new(),
            lines.into_iter().map(str::to_owned).collect(),
        ),
    }
}

fn proficiency(value: &str) -> String {
    value.to_lowercase().replace('_', " ")
}

fn dates(start: &str, end: &str, today: PartialDate, open_end: bool) -> DateRange {
    let start = parse_date_text(start, today);
    let end = parse_date_text(end, today);
    DateRange {
        start,
        end: match (end, start) {
            (Some(date), _) => DateEnd::Date(date),
            (None, Some(_)) if open_end => DateEnd::Present,
            _ => DateEnd::None,
        },
    }
}

fn section(kind: SectionKind, body: ParsedBody) -> ParsedSection {
    ParsedSection {
        kind,
        title: None,
        body,
        keywords_label: None,
        items_in_row: false,
    }
}

/// Collects the parsed resume and the text it was read from.
struct Collector {
    today: PartialDate,
    parsed: Parsed,
    text: String,
}

impl Collector {
    fn take(&mut self, text: &str) {
        self.text.push_str(text);
        self.text.push('\n');
    }

    fn add(&mut self, kind: SectionKind, body: ParsedBody) {
        self.parsed.sections.push(section(kind, body));
    }

    fn profile(&mut self, rows: &[Row]) {
        let Some(profile) = rows.first() else {
            return;
        };
        let name = format!(
            "{} {}",
            field(profile, "First Name"),
            field(profile, "Last Name")
        );
        name.trim().clone_into(&mut self.parsed.name);
        field(profile, "Headline").clone_into(&mut self.parsed.headline);
        let headline = self.parsed.headline.clone();
        self.take(&headline);
        let place = dedupe_place(field(profile, "Geo Location"));
        if !place.is_empty() {
            self.parsed.contacts.push(ParsedContact::Location(place));
        }
        self.parsed.contacts.extend(
            websites(field(profile, "Websites"))
                .iter()
                .map(|u| link_contact(u)),
        );
        let summary = field(profile, "Summary");
        if !summary.is_empty() {
            self.take(summary);
            let prose = summary.split_whitespace().collect::<Vec<_>>().join(" ");
            self.add(SectionKind::Summary, ParsedBody::Prose(prose));
        }
    }

    fn positions(&mut self, rows: &[Row]) {
        let mut entries = Vec::new();
        for row in rows {
            let (description, bullets) = description_parts(field(row, "Description"));
            self.take(&description);
            for bullet in &bullets {
                self.take(bullet);
            }
            entries.push(ParsedEntry {
                title: field(row, "Title").to_owned(),
                organization: field(row, "Company Name").to_owned(),
                place: dedupe_place(field(row, "Location")),
                description,
                dates: dates(
                    field(row, "Started On"),
                    field(row, "Finished On"),
                    self.today,
                    true,
                ),
                bullets,
                ..ParsedEntry::default()
            });
        }
        if !entries.is_empty() {
            self.add(SectionKind::Experience, ParsedBody::Entries(entries));
        }
    }

    fn education(&mut self, rows: &[Row]) {
        let entries: Vec<ParsedEntry> = rows
            .iter()
            .map(|row| ParsedEntry {
                title: field(row, "Degree Name").to_owned(),
                organization: field(row, "School Name").to_owned(),
                description: field(row, "Notes").to_owned(),
                dates: dates(
                    field(row, "Start Date"),
                    field(row, "End Date"),
                    self.today,
                    false,
                ),
                ..ParsedEntry::default()
            })
            .collect();
        if !entries.is_empty() {
            self.add(SectionKind::Education, ParsedBody::Entries(entries));
        }
    }

    fn skills(&mut self, rows: &[Row]) {
        let skills: Vec<String> = rows
            .iter()
            .map(|row| field(row, "Name").to_owned())
            .filter(|s| !s.is_empty())
            .collect();
        if !skills.is_empty() {
            let group = ParsedGroup {
                label: String::new(),
                skills,
            };
            self.add(SectionKind::Skills, ParsedBody::SkillGroups(vec![group]));
        }
    }

    fn languages(&mut self, rows: &[Row]) {
        let items: Vec<ParsedLanguage> = rows
            .iter()
            .map(|row| ParsedLanguage {
                language: field(row, "Name").to_owned(),
                level: proficiency(field(row, "Proficiency")),
            })
            .filter(|l| !l.language.is_empty())
            .collect();
        if !items.is_empty() {
            self.add(SectionKind::Languages, ParsedBody::Languages(items));
        }
    }

    fn certifications(&mut self, rows: &[Row]) {
        let entries: Vec<ParsedEntry> = rows
            .iter()
            .map(|row| ParsedEntry {
                title: field(row, "Name").to_owned(),
                organization: field(row, "Authority").to_owned(),
                dates: dates(
                    field(row, "Started On"),
                    field(row, "Finished On"),
                    self.today,
                    false,
                ),
                link: Some(field(row, "Url").to_owned()).filter(|u| !u.is_empty()),
                ..ParsedEntry::default()
            })
            .filter(|e| !e.title.is_empty())
            .collect();
        if !entries.is_empty() {
            self.add(SectionKind::Certifications, ParsedBody::Entries(entries));
        }
    }
}

/// Reads the archive. At least one of the four main files must be present.
pub(crate) fn read(bytes: &[u8], today: PartialDate) -> Result<LinkedInExport, ImportError> {
    let files = read_files(bytes)?;
    let main = [
        "profile.csv",
        "positions.csv",
        "education.csv",
        "skills.csv",
    ];
    if !main.iter().any(|name| files.contains_key(*name)) {
        return Err(invalid(
            "none of Profile.csv, Positions.csv, Education.csv or Skills.csv is in the archive",
        ));
    }
    let table = |name: &str| -> Result<Vec<Row>, ImportError> {
        files.get(name).map_or(Ok(Vec::new()), |b| read_table(b))
    };
    let mut collector = Collector {
        today,
        parsed: Parsed::default(),
        text: String::new(),
    };
    collector.profile(&table("profile.csv")?);
    collector.positions(&table("positions.csv")?);
    collector.education(&table("education.csv")?);
    collector.skills(&table("skills.csv")?);
    collector.languages(&table("languages.csv")?);
    collector.certifications(&table("certifications.csv")?);
    let titles: Vec<String> = collector
        .parsed
        .sections
        .iter()
        .filter_map(|s| match &s.body {
            ParsedBody::Entries(entries) => Some(entries.iter().map(|e| e.title.clone())),
            _ => None,
        })
        .flatten()
        .collect();
    for title in &titles {
        collector.take(title);
    }
    let words = collector.text.split_whitespace().count();
    Ok(LinkedInExport {
        parsed: collector.parsed,
        text: collector.text,
        words,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_parts_of_a_geo_location_are_merged() {
        assert_eq!(dedupe_place("Berlin, Berlin, Germany"), "Berlin, Germany");
    }

    #[test]
    fn websites_are_listed_without_their_type_labels() {
        assert_eq!(
            websites("[PERSONAL:https://example.com],[OTHER:github.com/x]"),
            ["https://example.com", "github.com/x"]
        );
    }

    #[test]
    fn a_description_with_bullets_splits_into_text_and_bullets() {
        let (description, bullets) = description_parts("Ran the platform.\n- Cut cost\n- Led four");
        assert_eq!(description, "Ran the platform.");
        assert_eq!(bullets, ["Cut cost", "Led four"]);
        assert_eq!(
            description_parts("One paragraph only").1,
            Vec::<String>::new()
        );
    }
}
