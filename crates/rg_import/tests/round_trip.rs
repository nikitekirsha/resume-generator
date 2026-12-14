//! The main acceptance test: the sample resume, laid out in every built-in theme and exported as
//! PDF and as plain text, imports back to the same content.

mod common;

use common::{fixture, import_source, lay_out, resolved_in};
use pretty_assertions::assert_eq;
use rg_export::{PdfOptions, pdf, plain_text};
use rg_import::ImportSource;
use rg_layout::Language;
use rg_model::resolve::{ResolvedBody, ResolvedContactValue, ResolvedResume};
use rg_model::{SectionKind, validate};
use rg_theme::builtin;

/// The content of a resolved resume without ids, in a form that compares and prints well.
fn shape(resume: &ResolvedResume, language: Language) -> Vec<String> {
    let mut out = vec![
        format!("name: {}", resume.header.name.text),
        format!("headline: {}", resume.header.headline.text),
    ];
    for contact in &resume.contacts {
        out.push(match &contact.value {
            ResolvedContactValue::Location { text } => format!("location: {}", text.text),
            ResolvedContactValue::Email { address } => format!("email: {address}"),
            ResolvedContactValue::Phone { number, region } => {
                format!("phone: {number} {region:?}")
            }
            ResolvedContactValue::Link { kind, url } => format!("link: {kind:?} {url}"),
        });
    }
    for section in &resume.sections {
        let title = section.title.as_ref().map_or_else(
            || language.default_title(section.kind).to_owned(),
            |t| t.text.clone(),
        );
        // A theme may draw headings in another case (mono: lowercase); a custom title keeps the
        // case it was drawn in, so titles compare ignoring case.
        out.push(format!(
            "section {:?}: {}",
            section.kind,
            title.to_lowercase()
        ));
        if let Some(label) = &section.keywords_label {
            out.push(format!("  keywords label: {}", label.text));
        }
        match &section.body {
            ResolvedBody::Prose(text) => out.push(format!("  prose: {}", text.text)),
            ResolvedBody::Entries(entries) => {
                for e in entries {
                    out.push(format!(
                        "  entry: {} | {} | {} | {} | {}",
                        e.title.text,
                        e.organization.text,
                        e.place.text,
                        language.format_range(&e.dates, rg_model::DateStyle::default()),
                        e.link.clone().unwrap_or_default()
                    ));
                    if !e.description.text.is_empty() {
                        out.push(format!("    description: {}", e.description.text));
                    }
                    out.extend(
                        e.bullets
                            .iter()
                            .map(|b| format!("    bullet: {}", b.text.text)),
                    );
                    out.extend(
                        e.keywords
                            .iter()
                            .map(|k| format!("    keyword: {}", k.text.text)),
                    );
                }
            }
            ResolvedBody::SkillGroups(groups) => {
                for g in groups {
                    let skills: Vec<_> = g.skills.iter().map(|s| s.text.text.as_str()).collect();
                    out.push(format!("  group: {} = {}", g.label.text, skills.join(", ")));
                }
            }
            ResolvedBody::Languages(items) => {
                for i in items {
                    out.push(format!(
                        "  language: {} ({})",
                        i.language.text, i.level.text
                    ));
                }
            }
            ResolvedBody::Items(items) => {
                out.extend(items.iter().map(|i| format!("  item: {}", i.text.text)));
            }
        }
    }
    out
}

fn imported_shape(source: ImportSource, lang: &str) -> Vec<String> {
    let draft = import_source(source);
    assert_eq!(validate(&draft.resume), vec![]);
    assert_eq!(draft.resume.versions.len(), 1);
    shape(&resolved_in(&draft.resume, lang), Language::from_code(lang))
}

fn check_every_theme(lang: &str, export: impl Fn(&rg_scene::Document) -> ImportSource) {
    let (resume, _) = fixture();
    let resolved = resolved_in(&resume, lang);
    let expected = shape(&resolved, Language::from_code(lang));
    let mut failures = Vec::new();
    for theme in builtin() {
        let document = lay_out(&resolved, theme);
        let actual = imported_shape(export(&document), lang);
        if actual != expected {
            failures.push(format!("{}:\n{}", theme.id, diff(&expected, &actual)));
        }
    }
    assert!(
        failures.is_empty(),
        "themes that do not round-trip:\n{}",
        failures.join("\n")
    );
}

fn diff(expected: &[String], actual: &[String]) -> String {
    let missing = expected
        .iter()
        .filter(|l| !actual.contains(l))
        .map(|l| format!("  - {l}"));
    let extra = actual
        .iter()
        .filter(|l| !expected.contains(l))
        .map(|l| format!("  + {l}"));
    missing.chain(extra).collect::<Vec<_>>().join("\n")
}

#[test]
fn the_sample_resume_exported_as_pdf_in_every_theme_imports_back_equal() {
    check_every_theme("en", |document| {
        ImportSource::Pdf(pdf(document, &rg_scene::Images::new(), &PdfOptions::default()).unwrap())
    });
}

#[test]
fn the_sample_resume_exported_as_plain_text_in_every_theme_imports_back_equal() {
    check_every_theme("en", |document| ImportSource::Text(plain_text(document)));
}

#[test]
fn the_fixture_has_every_section_kind_the_round_trip_covers() {
    let kinds: Vec<_> = resolved_in(&fixture().0, "en")
        .sections
        .iter()
        .map(|s| s.kind)
        .collect();
    assert_eq!(
        kinds,
        [
            SectionKind::Summary,
            SectionKind::Experience,
            SectionKind::Skills,
            SectionKind::Education,
            SectionKind::Languages,
            SectionKind::Projects
        ]
    );
}

#[test]
fn the_german_sample_exported_as_pdf_and_text_in_every_theme_imports_back_equal() {
    check_every_theme("de", |document| {
        ImportSource::Pdf(pdf(document, &rg_scene::Images::new(), &PdfOptions::default()).unwrap())
    });
    check_every_theme("de", |document| ImportSource::Text(plain_text(document)));
}
