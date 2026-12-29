//! Structural invariants of a document.
//!
//! Content rules that block export (no name, no sections in a version, invalid links) belong to
//! the screening check, not here.

use std::collections::HashSet;

use crate::date::DateError;
use crate::field::{FieldKind, FieldRef};
use crate::id::NodeId;
use crate::lang::LangTag;
use crate::resume::{Resume, SCHEMA_VERSION, is_plain_file_name};
use crate::section::SectionBody;
use crate::text::Text;
use crate::version::{Accent, Version};

/// A broken invariant.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Issue {
    /// The file declares a format this code does not write.
    #[error("unsupported schema version {0}")]
    UnsupportedSchemaVersion(u32),
    /// Two nodes share an id.
    #[error("id {0} is used more than once")]
    DuplicateId(NodeId),
    /// A node uses `header` or `contacts`.
    #[error("id {0} is reserved")]
    ReservedId(NodeId),
    /// A section holds a body its kind does not allow.
    #[error("section {0} holds a body its kind does not allow")]
    BodyMismatch(NodeId),
    /// A version hides a node that does not exist.
    #[error("version {version} hides unknown node {node}")]
    UnknownExcludedNode {
        /// The version.
        version: NodeId,
        /// The missing node.
        node: NodeId,
    },
    /// A version hides a node of a kind that cannot be hidden.
    #[error("version {version} hides {node}, which cannot be hidden")]
    NotExcludable {
        /// The version.
        version: NodeId,
        /// The node.
        node: NodeId,
    },
    /// A language leaves out a node that does not exist or cannot be hidden, or the language
    /// is not one of the resume's.
    #[error("language {lang} hides {node}, which it cannot")]
    InvalidHiddenInLanguage {
        /// The language.
        lang: LangTag,
        /// The node.
        node: NodeId,
    },
    /// A version overrides a text that does not exist.
    #[error("version {version} overrides {field}, which is not a text field")]
    InvalidOverride {
        /// The version.
        version: NodeId,
        /// The field.
        field: FieldRef,
    },
    /// An override without any language.
    #[error("version {version} has an empty override of {field}")]
    EmptyOverride {
        /// The version.
        version: NodeId,
        /// The field.
        field: FieldRef,
    },
    /// An optional text (title, keywords label) is stored without any language.
    #[error("{0} is stored empty instead of unset")]
    EmptyOptionalText(FieldRef),
    /// A text holds a language the resume does not list.
    #[error("{field} has text in {lang}, which is not a language of the resume")]
    TextInUnlistedLanguage {
        /// The field.
        field: FieldRef,
        /// The language.
        lang: LangTag,
    },
    /// An entry has an own link in a language the resume does not list.
    #[error("entry {entry} has a link in {lang}, which is not a language of the resume")]
    LinkInUnlistedLanguage {
        /// The entry.
        entry: NodeId,
        /// The language.
        lang: LangTag,
    },
    /// A text that takes no styles has bold parts or links.
    #[error("{0} takes no bold text and no links")]
    StyledPlainField(FieldRef),
    /// A month is not 1..=12.
    #[error("entry {0} has a month outside 1..=12")]
    InvalidMonth(NodeId),
    /// An entry ends before it starts.
    #[error("entry {0} ends before it starts")]
    DatesOutOfOrder(NodeId),
    /// A language is listed twice, or the primary language is also among the others.
    #[error("language {0} is listed more than once")]
    DuplicateLanguage(LangTag),
    /// The photo names a file that is not a plain file name.
    #[error("{0:?} is not a plain file name")]
    InvalidAssetName(String),
    /// An exported language is not a language of the resume.
    #[error("exported language {0} is not a language of the resume")]
    ExportedLanguageUnknown(LangTag),
    /// A custom accent is not `#RRGGBB`.
    #[error("version {version} has the invalid accent {value:?}")]
    InvalidAccent {
        /// The version.
        version: NodeId,
        /// The value.
        value: String,
    },
}

/// Lists every broken invariant of `resume`, in document order. Empty means structurally valid.
pub fn validate(resume: &Resume) -> Vec<Issue> {
    let mut issues = Vec::new();
    if resume.schema_version != SCHEMA_VERSION {
        issues.push(Issue::UnsupportedSchemaVersion(resume.schema_version));
    }
    check_ids(resume, &mut issues);
    check_languages(resume, &mut issues);
    check_photo_name(resume, &mut issues);
    check_sections(resume, &mut issues);
    check_texts(resume, &mut issues);
    check_own_links(resume, &mut issues);
    for version in &resume.versions {
        check_version(resume, version, &mut issues);
    }
    issues
}

fn check_ids(resume: &Resume, issues: &mut Vec<Issue>) {
    let mut seen = HashSet::new();
    for (id, _) in resume.nodes() {
        if id.is_well_known() {
            issues.push(Issue::ReservedId(id));
        } else if !seen.insert(id.clone()) {
            issues.push(Issue::DuplicateId(id));
        }
    }
}

fn check_languages(resume: &Resume, issues: &mut Vec<Issue>) {
    let languages = &resume.languages;
    let mut seen = HashSet::new();
    for lang in languages.all() {
        if !seen.insert(lang) {
            issues.push(Issue::DuplicateLanguage(lang.clone()));
        }
    }
    for lang in languages.exported.iter().filter(|l| !languages.contains(l)) {
        issues.push(Issue::ExportedLanguageUnknown(lang.clone()));
    }
    for (lang, hidden) in &languages.hidden {
        for node in hidden {
            let hideable = resume
                .locate(node)
                .is_some_and(|location| location.kind().is_includable());
            if !hideable || !languages.contains(lang) {
                issues.push(Issue::InvalidHiddenInLanguage {
                    lang: lang.clone(),
                    node: node.clone(),
                });
            }
        }
    }
}

fn check_photo_name(resume: &Resume, issues: &mut Vec<Issue>) {
    if let Some(photo) = &resume.header.photo
        && !is_plain_file_name(&photo.file)
    {
        issues.push(Issue::InvalidAssetName(photo.file.clone()));
    }
}

fn check_sections(resume: &Resume, issues: &mut Vec<Issue>) {
    for section in &resume.sections {
        if section.kind.body_kind() != section.body.kind() {
            issues.push(Issue::BodyMismatch(section.id.clone()));
        }
        if let SectionBody::Entries(entries) = &section.body {
            for entry in entries {
                match entry.dates.validate() {
                    Ok(()) => {}
                    Err(DateError::InvalidMonth) => {
                        issues.push(Issue::InvalidMonth(entry.id.clone()));
                    }
                    Err(DateError::EndBeforeStart) => {
                        issues.push(Issue::DatesOutOfOrder(entry.id.clone()));
                    }
                }
            }
        }
    }
}

fn check_own_links(resume: &Resume, issues: &mut Vec<Issue>) {
    for entry in resume.entries() {
        for lang in entry.own_links.keys() {
            if !resume.languages.contains(lang) {
                issues.push(Issue::LinkInUnlistedLanguage {
                    entry: entry.id.clone(),
                    lang: lang.clone(),
                });
            }
        }
    }
}

fn check_texts(resume: &Resume, issues: &mut Vec<Issue>) {
    for (field, text) in resume.texts() {
        let optional = matches!(
            field.field,
            FieldKind::SectionTitle | FieldKind::KeywordsLabel
        );
        if optional && text.is_empty() {
            issues.push(Issue::EmptyOptionalText(field.clone()));
        }
        check_styles(&field, text, issues);
        for (lang, _) in text
            .iter()
            .filter(|(lang, _)| !resume.languages.contains(lang))
        {
            issues.push(Issue::TextInUnlistedLanguage {
                field: field.clone(),
                lang: lang.clone(),
            });
        }
    }
}

fn check_styles(field: &FieldRef, text: &Text, issues: &mut Vec<Issue>) {
    if !field.field.is_styled() && text.iter().any(|(_, text)| text.is_styled()) {
        issues.push(Issue::StyledPlainField(field.clone()));
    }
}

/// Checks one version against the document: references, overrides, accent.
pub(crate) fn check_version(resume: &Resume, version: &Version, issues: &mut Vec<Issue>) {
    for node in &version.excluded {
        match resume.locate(node) {
            None => issues.push(Issue::UnknownExcludedNode {
                version: version.id.clone(),
                node: node.clone(),
            }),
            Some(location) if !location.kind().is_includable() => {
                issues.push(Issue::NotExcludable {
                    version: version.id.clone(),
                    node: node.clone(),
                });
            }
            Some(_) => {}
        }
    }
    for (field, text) in &version.overrides {
        if resume.locate_field(field).is_err() {
            issues.push(Issue::InvalidOverride {
                version: version.id.clone(),
                field: field.clone(),
            });
        }
        if text.is_empty() {
            issues.push(Issue::EmptyOverride {
                version: version.id.clone(),
                field: field.clone(),
            });
        }
        check_styles(field, text, issues);
        for (lang, _) in text
            .iter()
            .filter(|(lang, _)| !resume.languages.contains(lang))
        {
            issues.push(Issue::TextInUnlistedLanguage {
                field: field.clone(),
                lang: lang.clone(),
            });
        }
    }
    if let Accent::Custom(value) = &version.design.accent
        && !version.design.accent.is_valid()
    {
        issues.push(Issue::InvalidAccent {
            version: version.id.clone(),
            value: value.clone(),
        });
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;
    use crate::resume::Contact;
    use crate::section::{SectionBody, SectionKind};
    use crate::styled_text::StyledText;
    use crate::testing::{entries, fixture, job, lang, new_id, section, version_id};
    use crate::version::Accent;

    fn issues_after(change: impl FnOnce(&mut Resume)) -> Vec<Issue> {
        let mut resume = fixture();
        change(&mut resume);
        validate(&resume)
    }

    #[test]
    fn the_fixture_has_no_issues() {
        assert_eq!(validate(&fixture()), vec![]);
    }

    #[test]
    fn unsupported_schema_versions_are_reported() {
        assert_eq!(
            issues_after(|r| r.schema_version = 2),
            [Issue::UnsupportedSchemaVersion(2)]
        );
    }

    #[test]
    fn a_photo_file_must_have_a_plain_name() {
        use crate::resume::{Photo, PhotoType};
        let photo = |file: &str| Photo {
            file: file.into(),
            media_type: PhotoType::Jpeg,
        };
        assert_eq!(
            issues_after(|r| r.header.photo = Some(photo("photo.jpg"))),
            []
        );
        for bad in ["", "..", "a/b.jpg", "..\\x.jpg", "a\0b"] {
            assert_eq!(
                issues_after(|r| r.header.photo = Some(photo(bad))),
                [Issue::InvalidAssetName(bad.into())]
            );
        }
    }

    #[test]
    fn duplicate_and_reserved_ids_are_reported() {
        let clinic = job(&fixture(), "Clinic Labs").id.clone();
        let issues = issues_after(|r| {
            r.contacts[0] = Contact::Email {
                id: clinic.clone(),
                address: String::new(),
            }
        });
        assert!(issues.contains(&Issue::DuplicateId(clinic)));
        let issues = issues_after(|r| r.versions[0].id = NodeId::header());
        assert!(issues.contains(&Issue::ReservedId(NodeId::header())));
    }

    #[test]
    fn a_body_that_does_not_match_the_kind_is_reported() {
        let issues = issues_after(|r| r.sections[0].body = SectionBody::Items(Vec::new()));
        // The version overrides the summary's prose, which no longer exists either.
        assert!(issues.contains(&Issue::BodyMismatch(fixture().sections[0].id.clone())));
    }

    #[test]
    fn versions_that_hide_missing_or_unhideable_nodes_are_reported() {
        let skill = match &section(&fixture(), SectionKind::Skills).body {
            SectionBody::SkillGroups(g) => g[0].skills[0].id.clone(),
            _ => unreachable!(),
        };
        let missing = new_id();
        let version = fixture().versions[0].id.clone();
        let issues = issues_after(|r| {
            r.versions[0].excluded.insert(missing.clone());
            r.versions[0].excluded.insert(skill.clone());
        });
        assert!(issues.contains(&Issue::UnknownExcludedNode {
            version: version.clone(),
            node: missing
        }));
        assert!(issues.contains(&Issue::NotExcludable {
            version,
            node: skill
        }));
    }

    #[test]
    fn overrides_of_missing_fields_or_without_text_are_reported() {
        let resume = fixture();
        let version = version_id(&resume, "Senior");
        let entry = job(&resume, "Clinic Labs").id.clone();
        let wrong_field = FieldRef::new(entry.clone(), FieldKind::Bullet);
        let missing_node = FieldRef::new(new_id(), FieldKind::Bullet);
        let empty = FieldRef::new(entry, FieldKind::Title);
        let issues = issues_after(|r| {
            r.versions[0]
                .overrides
                .insert(wrong_field.clone(), Text::of(&lang("en"), "x"));
            r.versions[0]
                .overrides
                .insert(missing_node.clone(), Text::of(&lang("en"), "x"));
            r.versions[0].overrides.insert(empty.clone(), Text::new());
        });
        assert!(issues.contains(&Issue::InvalidOverride {
            version: version.clone(),
            field: wrong_field
        }));
        assert!(issues.contains(&Issue::InvalidOverride {
            version: version.clone(),
            field: missing_node
        }));
        assert!(issues.contains(&Issue::EmptyOverride {
            version,
            field: empty
        }));
    }

    #[test]
    fn texts_in_unlisted_languages_and_empty_optional_texts_are_reported() {
        let resume = fixture();
        let title = FieldRef::new(resume.sections[1].id.clone(), FieldKind::SectionTitle);
        let issues = issues_after(|r| {
            r.sections[1].title = Some(Text::new());
            r.header.name.set(lang("fr"), "Alex".into());
        });
        assert!(issues.contains(&Issue::EmptyOptionalText(title)));
        assert!(issues.contains(&Issue::TextInUnlistedLanguage {
            field: FieldRef::new(NodeId::header(), FieldKind::Name),
            lang: lang("fr"),
        }));
    }

    #[test]
    fn styles_in_a_field_that_takes_none_are_reported() {
        let mut bold = StyledText::from("Ada");
        bold.set_bold(&(0..3), true);
        assert_eq!(
            issues_after(|r| r.header.name.set(lang("en"), bold.clone())),
            [Issue::StyledPlainField(FieldRef::new(
                NodeId::header(),
                FieldKind::Name
            ))]
        );
        let mut version = fixture();
        let headline = FieldRef::new(NodeId::header(), FieldKind::Headline);
        version.versions[0]
            .overrides
            .insert(headline.clone(), Text::of(&lang("en"), bold));
        assert_eq!(validate(&version), [Issue::StyledPlainField(headline)]);
    }

    #[test]
    fn invalid_months_and_reversed_dates_are_reported() {
        use crate::date::{DateEnd, DateRange, PartialDate};
        let resume = fixture();
        let (a, b) = (
            job(&resume, "Clinic Labs").id.clone(),
            job(&resume, "Brightpath").id.clone(),
        );
        let issues = issues_after(|r| {
            let SectionBody::Entries(entries) = &mut r.sections[1].body else {
                unreachable!()
            };
            entries[1].dates.start = Some(PartialDate {
                year: 2020,
                month: Some(14),
            });
            entries[2].dates = DateRange {
                start: Some(PartialDate {
                    year: 2020,
                    month: None,
                }),
                end: DateEnd::Date(PartialDate {
                    year: 2019,
                    month: None,
                }),
            };
        });
        assert_eq!(issues, [Issue::InvalidMonth(a), Issue::DatesOutOfOrder(b)]);
        assert_eq!(entries(&resume, SectionKind::Experience).len(), 3);
    }

    #[test]
    fn language_configuration_problems_are_reported() {
        let issues = issues_after(|r| {
            r.languages.others.push(lang("en"));
            r.languages.exported.insert(lang("fr"));
        });
        assert_eq!(
            issues,
            [
                Issue::DuplicateLanguage(lang("en")),
                Issue::ExportedLanguageUnknown(lang("fr"))
            ]
        );
    }

    #[test]
    fn a_custom_accent_that_is_not_a_hex_color_is_reported() {
        let version = fixture().versions[0].id.clone();
        let issues = issues_after(|r| r.versions[0].design.accent = Accent::Custom("blue".into()));
        assert_eq!(
            issues,
            [Issue::InvalidAccent {
                version,
                value: "blue".into()
            }]
        );
    }
}
