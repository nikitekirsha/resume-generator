//! Sample documents for tests of this crate and of later ones.
//!
//! The fixtures are built in code with seeded ids, so they never change unless the code does.
//! `core/fixtures/alex-morgan.json` is the serialized form for crates and apps that read files.

use std::collections::{BTreeMap, BTreeSet};

use jiff::Timestamp;

use crate::date::{DateEnd, DateRange, PartialDate};
use crate::field::{FieldKind, FieldRef};
use crate::id::{IdSource, NodeId, SeededIds};
use crate::lang::{LangTag, Languages};
use crate::resume::{Contact, Header, LinkKind, Resume, SCHEMA_VERSION};
use crate::section::{
    Bullet, Entry, ItemsDisplay, Keyword, LanguageItem, Section, SectionBody, SectionKind,
    SectionSettings, Skill, SkillGroup,
};
use crate::text::Text;
use crate::version::VersionDesign;
use crate::version::{Accent, AccentName, Density, JobTarget, PageSize, ThemeRef, Version};

fn en() -> LangTag {
    LangTag::parse("en").expect("valid tag")
}

fn de() -> LangTag {
    LangTag::parse("de").expect("valid tag")
}

/// English and German.
fn t(english: &str, german: &str) -> Text {
    let mut text = Text::of(&en(), english);
    text.set(de(), german.to_owned());
    text
}

/// The same string in both languages (names, tools).
fn same(s: &str) -> Text {
    t(s, s)
}

/// English only: a text the German version lacks.
fn only_en(s: &str) -> Text {
    Text::of(&en(), s)
}

fn month(year: u16, month: u8) -> PartialDate {
    PartialDate {
        year,
        month: Some(month),
    }
}

fn bullet(ids: &mut SeededIds, english: &str, german: &str) -> Bullet {
    Bullet {
        id: ids.next_id(),
        text: t(english, german),
    }
}

fn skills(ids: &mut SeededIds, names: &[&str]) -> Vec<Skill> {
    names
        .iter()
        .map(|n| Skill {
            id: ids.next_id(),
            name: same(n),
        })
        .collect()
}

fn skill_group(id: NodeId, ids: &mut SeededIds, label: Text, names: &[&str]) -> SkillGroup {
    SkillGroup {
        id,
        label,
        skills: skills(ids, names),
    }
}

fn language_item(ids: &mut SeededIds, language: (&str, &str), level: (&str, &str)) -> LanguageItem {
    LanguageItem {
        id: ids.next_id(),
        language: t(language.0, language.1),
        level: t(level.0, level.1),
    }
}

fn entry(
    id: NodeId,
    (title, organization, place): (Text, Text, Text),
    dates: DateRange,
    bullets: Vec<Bullet>,
) -> Entry {
    Entry {
        id,
        title,
        organization,
        place,
        description: Text::new(),
        dates,
        bullets,
        keywords: Vec::new(),
        link: None,
    }
}

fn section(id: NodeId, kind: SectionKind, title: Text, body: SectionBody) -> Section {
    Section {
        id,
        kind,
        title: Some(title),
        settings: SectionSettings::default(),
        body,
    }
}

fn timestamp(s: &str) -> Timestamp {
    s.parse().expect("valid timestamp")
}

fn excluding(ids: &[&NodeId]) -> BTreeSet<NodeId> {
    ids.iter().map(|id| (*id).clone()).collect()
}

/// The sample resume of the design: Alex Morgan, a senior data engineer.
///
/// Languages: English (primary) and German. In German three texts are missing: the summary, the
/// organization of the Northwind entry and the title of the Skills section.
/// Versions: "Senior" (hides Brightpath and the Projects section), "Platform · Stripe" and
/// "Startup".
#[allow(clippy::too_many_lines)] // one literal document, clearer unsplit
pub fn alex_morgan() -> Resume {
    let ids = &mut SeededIds::new(2026);

    let contacts = vec![
        Contact::Location {
            id: ids.next_id(),
            text: t("Berlin, Germany", "Berlin, Deutschland"),
        },
        Contact::Email {
            id: ids.next_id(),
            address: "alex.morgan@example.com".to_owned(),
        },
        Contact::Phone {
            id: ids.next_id(),
            number: "+4915123456789".to_owned(),
            region: Some("DE".to_owned()),
        },
        Contact::Link {
            id: ids.next_id(),
            kind: LinkKind::LinkedIn,
            url: "linkedin.com/in/alexmorgan".to_owned(),
        },
        Contact::Link {
            id: ids.next_id(),
            kind: LinkKind::GitHub,
            url: "github.com/amorgan".to_owned(),
        },
    ];

    let summary = section(
        ids.next_id(),
        SectionKind::Summary,
        t("Summary", "Profil"),
        SectionBody::Prose(only_en(
            "Data engineer with 8 years of experience building batch and streaming pipelines for \
             logistics and healthcare. Comfortable owning a platform end to end: ingestion, \
             modelling, orchestration, cost and on-call.",
        )),
    );

    let northwind = entry(
        ids.next_id(),
        (
            same("Senior Data Engineer"),
            only_en("Northwind Logistics"),
            t("Berlin, Germany", "Berlin, Deutschland"),
        ),
        DateRange {
            start: Some(month(2021, 3)),
            end: DateEnd::Present,
        },
        vec![
            bullet(
                ids,
                "Designed the shipment-tracking warehouse used by operations and billing; cut daily load time from 4 h to 35 min.",
                "Data-Warehouse für die Sendungsverfolgung entworfen, das von Betrieb und Abrechnung genutzt wird; die tägliche Ladezeit von 4 h auf 35 min gesenkt.",
            ),
            bullet(
                ids,
                "Moved 40 nightly jobs to dbt with data contracts; late-data incidents fell by 70%.",
                "40 nächtliche Jobs mit Datenverträgen auf dbt umgestellt; Vorfälle durch verspätete Daten sanken um 70 %.",
            ),
            bullet(
                ids,
                "Led a team of four; introduced code review and an on-call rotation for the data platform.",
                "Ein Team von vier Personen geleitet; Code-Reviews und eine Rufbereitschaft für die Datenplattform eingeführt.",
            ),
        ],
    );
    let clinic_labs = entry(
        ids.next_id(),
        (same("Data Engineer"), same("Clinic Labs"), same("Remote")),
        DateRange {
            start: Some(month(2018, 6)),
            end: DateEnd::Date(month(2021, 2)),
        },
        vec![
            bullet(
                ids,
                "Built a streaming ingest for clinic events (Kafka, Flink) that replaced three batch exports.",
                "Eine Streaming-Erfassung für Klinikereignisse (Kafka, Flink) gebaut, die drei Batch-Exporte ersetzte.",
            ),
            bullet(
                ids,
                "Reduced warehouse spend by 28% through partitioning and storage tiering.",
                "Warehouse-Kosten durch Partitionierung und Speicher-Tiering um 28 % gesenkt.",
            ),
        ],
    );
    let brightpath = entry(
        ids.next_id(),
        (
            same("Junior Data Analyst"),
            same("Brightpath"),
            t("Hamburg, Germany", "Hamburg, Deutschland"),
        ),
        DateRange {
            start: Some(month(2016, 9)),
            end: DateEnd::Date(month(2018, 5)),
        },
        vec![bullet(
            ids,
            "Automated weekly reporting in Python, saving about 12 analyst hours per week.",
            "Wöchentliches Reporting in Python automatisiert und dadurch etwa 12 Analystenstunden pro Woche gespart.",
        )],
    );
    let northwind_id = northwind.id.clone();
    let northwind_last_bullet = northwind.bullets[2].id.clone();
    let brightpath_id = brightpath.id.clone();
    let experience = section(
        ids.next_id(),
        SectionKind::Experience,
        t("Experience", "Berufserfahrung"),
        SectionBody::Entries(vec![northwind, clinic_labs, brightpath]),
    );

    let mut skills_section = section(
        ids.next_id(),
        SectionKind::Skills,
        only_en("Skills"),
        SectionBody::SkillGroups(vec![
            skill_group(
                ids.next_id(),
                ids,
                t("Languages", "Sprachen"),
                &["Python", "SQL", "Scala", "Go"],
            ),
            skill_group(
                ids.next_id(),
                ids,
                t("Data", "Daten"),
                &[
                    "Spark",
                    "Flink",
                    "Kafka",
                    "dbt",
                    "Airflow",
                    "Snowflake",
                    "BigQuery",
                ],
            ),
            skill_group(
                ids.next_id(),
                ids,
                same("Cloud"),
                &["AWS", "GCP", "Terraform", "Docker", "Kubernetes"],
            ),
        ]),
    );
    skills_section.settings.items = ItemsDisplay::InRow;

    let bsc = entry(
        ids.next_id(),
        (
            t("BSc Computer Science", "BSc Informatik"),
            t(
                "Technical University of Berlin",
                "Technische Universität Berlin",
            ),
            Text::new(),
        ),
        DateRange {
            start: Some(PartialDate {
                year: 2012,
                month: None,
            }),
            end: DateEnd::Date(PartialDate {
                year: 2016,
                month: None,
            }),
        },
        Vec::new(),
    );
    let education = section(
        ids.next_id(),
        SectionKind::Education,
        t("Education", "Ausbildung"),
        SectionBody::Entries(vec![bsc]),
    );

    let languages = section(
        ids.next_id(),
        SectionKind::Languages,
        t("Languages", "Sprachen"),
        SectionBody::Languages(vec![
            language_item(ids, ("English", "Englisch"), ("fluent", "fließend")),
            language_item(ids, ("German", "Deutsch"), ("native", "Muttersprache")),
            language_item(
                ids,
                ("Russian", "Russisch"),
                ("intermediate", "Mittelstufe"),
            ),
        ]),
    );

    let mut project = entry(
        ids.next_id(),
        (
            same("dbt-contracts"),
            t("Open source", "Open Source"),
            Text::new(),
        ),
        DateRange {
            start: Some(PartialDate {
                year: 2022,
                month: None,
            }),
            end: DateEnd::Present,
        },
        vec![bullet(
            ids,
            "Used by 200 teams to catch breaking schema changes before they reach production.",
            "Von 200 Teams genutzt, um fehlerhafte Schemaänderungen vor der Produktion zu finden.",
        )],
    );
    project.description = t(
        "A linter that checks data contracts in dbt projects.",
        "Ein Linter, der Datenverträge in dbt-Projekten prüft.",
    );
    project.keywords = vec![
        Keyword {
            id: ids.next_id(),
            text: same("dbt"),
        },
        Keyword {
            id: ids.next_id(),
            text: same("Python"),
        },
    ];
    project.link = Some("github.com/amorgan/dbt-contracts".to_owned());
    let mut projects = section(
        ids.next_id(),
        SectionKind::Projects,
        t("Projects", "Projekte"),
        SectionBody::Entries(vec![project]),
    );
    projects.settings.keywords_label = Some(t("Stack", "Stack"));

    let senior = Version {
        excluded: excluding(&[&brightpath_id, &projects.id]),
        ..Version::new(ids.next_id(), "Senior")
    };
    let platform = Version {
        excluded: excluding(&[&brightpath_id, &languages.id]),
        overrides: BTreeMap::from([
            (
                FieldRef::new(NodeId::header(), FieldKind::Headline),
                only_en("Data Platform Engineer"),
            ),
            (
                FieldRef::new(summary.id.clone(), FieldKind::Prose),
                only_en(
                    "Platform-minded data engineer who owns ingestion, orchestration and cost of \
                     large batch and streaming systems, with a record of reliable on-call.",
                ),
            ),
        ]),
        design: VersionDesign {
            theme: ThemeRef::Builtin("classic".to_owned()),
            accent: Accent::Named(AccentName::Blue),
            page: PageSize::UsLetter,
            ..VersionDesign::default()
        },
        job: Some(JobTarget {
            text: "Data Platform Engineer, Stripe. Build and operate the batch and streaming \
                   infrastructure behind financial reporting."
                .to_owned(),
            ignored_keywords: BTreeSet::from(["scala".to_owned()]),
        }),
        ..Version::new(ids.next_id(), "Platform · Stripe")
    };
    let startup = Version {
        excluded: excluding(&[&education.id, &brightpath_id, &northwind_last_bullet]),
        design: VersionDesign {
            theme: ThemeRef::Builtin("compact".to_owned()),
            accent: Accent::Custom("#0F766E".to_owned()),
            density: Density::Compact,
            fit_to_one_page: true,
            ..VersionDesign::default()
        },
        ..Version::new(ids.next_id(), "Startup")
    };
    let _ = northwind_id;

    Resume {
        schema_version: SCHEMA_VERSION,
        id: ids.next_id(),
        name: "Data engineer".to_owned(),
        languages: Languages {
            primary: en(),
            others: vec![de()],
            exported: BTreeSet::from([en(), de()]),
        },
        header: Header {
            name: same("Alex Morgan"),
            headline: same("Senior Data Engineer"),
            photo: None,
        },
        contacts,
        sections: vec![
            summary,
            experience,
            skills_section,
            education,
            languages,
            projects,
        ],
        versions: vec![senior, platform, startup],
        source: None,
        created: timestamp("2026-11-01T09:00:00Z"),
        modified: timestamp("2026-11-20T18:30:00Z"),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use pretty_assertions::assert_eq;

    use super::*;
    use crate::resolve::untranslated_fields;
    use crate::validate::validate;

    fn fixture_path() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/alex-morgan.json")
    }

    /// The checked-in JSON equals the serialized fixture. After changing the fixture, regenerate
    /// the file with `RG_UPDATE_FIXTURES=1 cargo test -p rg_model fixture_file`.
    #[test]
    fn fixture_file_equals_the_serialized_fixture() {
        let expected = format!("{}\n", alex_morgan().to_json_pretty().unwrap());
        let path = fixture_path();
        if std::env::var_os("RG_UPDATE_FIXTURES").is_some() {
            std::fs::write(&path, &expected).unwrap();
        }
        let actual = std::fs::read_to_string(&path).unwrap_or_default();
        assert_eq!(
            actual, expected,
            "run with RG_UPDATE_FIXTURES=1 to regenerate"
        );
    }

    #[test]
    fn fixture_is_structurally_valid() {
        assert_eq!(validate(&alex_morgan()), vec![]);
    }

    #[test]
    fn german_lacks_exactly_the_three_texts_of_the_design_banner() {
        let resume = alex_morgan();
        let senior = &resume.versions[0].id;
        let platform = &resume.versions[1].id;
        let de = de();
        let missing = untranslated_fields(&resume, senior, &de);
        let kinds: Vec<_> = missing.iter().map(|f| f.field).collect();
        assert_eq!(
            kinds,
            [
                FieldKind::Prose,
                FieldKind::Organization,
                FieldKind::SectionTitle
            ]
        );
        // The Stripe version overrides the summary in English only.
        assert_eq!(untranslated_fields(&resume, platform, &de).len(), 3);
    }
}
