//! The screening check of a version.

use rg_model::{
    FieldRef, LangTag, NodeId, PartialDate, Resume, resolve,
    resolve::{ResolvedBody, ResolvedResume},
    untranslated_fields,
};

use crate::contacts::check_contacts;
use crate::content::{content, default_section_name, version_or_default};
use crate::dates::check_dates;
use rg_i18n::{tr, trf, trn};

use crate::finding::{Finding, Rule, Target};
use crate::report::CheckReport;
use crate::skills::check_skills;

/// Bullets longer than this many characters (about three printed lines) are reported.
const LONG_BULLET_CHARS: usize = 240;

/// Findings being collected.
#[derive(Default)]
pub(crate) struct Findings {
    pub errors: Vec<Finding>,
    pub hints: Vec<Finding>,
    pub passes: Vec<Finding>,
}

/// Checks `version` of `resume` in `lang` as of today. See [`check_at`].
pub fn check(resume: &Resume, version: &NodeId, lang: &LangTag) -> CheckReport {
    check_at(resume, version, lang, today())
}

/// Checks `version` of `resume` in `lang` as of `today`.
///
/// Errors (no name, no sections, an invalid email, phone or link) block the PDF. Hints are
/// advice and never block. Passes list what was checked and is fine. The score and the rules'
/// weights are described at [`score_for`](crate::score_for) and [`Rule`]. The page-count and
/// overflow hints need a layout and are added by [`check_layout`](crate::check_layout).
pub fn check_at(
    resume: &Resume,
    version: &NodeId,
    lang: &LangTag,
    today: PartialDate,
) -> CheckReport {
    let resolved = resolve(resume, version, lang);
    let mut out = Findings::default();

    check_name(&resolved, &mut out);
    check_sections(&resolved, version, &mut out);
    check_contacts(&resolved, &mut out);
    check_headline(&resolved, &mut out);
    check_photo(&resolved, &mut out);
    check_bullets(&resolved, &mut out);
    check_empty_sections(&resolved, &mut out);
    check_translation(resume, &resolved, &mut out);
    let dates_fine = check_dates(&resolved, today, &mut out);
    let version_data = version_or_default(resume, version);
    check_skills(&content(resume, &version_data, lang), &mut out);

    out.passes.push(Finding::new(
        Rule::SelectableText,
        tr("Text is selectable, single column"),
        "",
    ));
    if dates_fine {
        out.passes.push(Finding::new(
            Rule::DatesConsistent,
            tr("Dates are consistent, newest first"),
            "",
        ));
    }
    CheckReport::new(out.errors, out.hints, out.passes)
}

fn today() -> PartialDate {
    let now = jiff::ZonedDateTime::now();
    PartialDate {
        year: u16::try_from(now.year()).unwrap_or(2000),
        month: u8::try_from(now.month()).ok(),
    }
}

fn check_name(resume: &ResolvedResume, out: &mut Findings) {
    if resume.header.name.text.trim().is_empty() {
        out.errors.push(
            Finding::new(
                Rule::NoName,
                tr("Add your name"),
                tr("The header has no name."),
            )
            .with_targets(vec![Target::Field(resume.header.name.field.clone())]),
        );
    }
}

fn check_sections(resume: &ResolvedResume, version: &NodeId, out: &mut Findings) {
    if resume.sections.is_empty() {
        out.errors.push(
            Finding::new(
                Rule::NoSections,
                tr("No sections in this version"),
                tr("Tick some in What's included."),
            )
            .with_targets(vec![Target::Node(version.clone())]),
        );
    }
}

fn check_headline(resume: &ResolvedResume, out: &mut Findings) {
    if resume.header.headline.text.trim().is_empty() {
        out.hints.push(
            Finding::new(
                Rule::NoHeadline,
                tr("No headline under your name"),
                tr("A line with the role you apply for tells readers and screening tools where to file you."),
            )
            .with_targets(vec![Target::Field(resume.header.headline.field.clone())]),
        );
    }
}

fn check_photo(resume: &ResolvedResume, out: &mut Findings) {
    if resume.header.photo.is_some() {
        out.hints.push(
            Finding::new(
                Rule::PhotoShown,
                tr("A photo is shown"),
                tr("Many screening systems ignore it, and some employers prefer none."),
            )
            .with_targets(vec![Target::Node(NodeId::header())]),
        );
    }
}

/// Bullets without a digit and bullets over the length limit.
fn check_bullets(resume: &ResolvedResume, out: &mut Findings) {
    let mut plain = Vec::new();
    let mut long = Vec::new();
    for section in &resume.sections {
        let ResolvedBody::Entries(entries) = &section.body else {
            continue;
        };
        for bullet in entries.iter().flat_map(|e| &e.bullets) {
            let text = bullet.text.text.trim();
            if text.is_empty() {
                continue;
            }
            let target = Target::Field(bullet.text.field.clone());
            if !text.chars().any(|c| c.is_ascii_digit()) {
                plain.push(target.clone());
            }
            if text.chars().count() > LONG_BULLET_CHARS {
                long.push(target);
            }
        }
    }
    if !plain.is_empty() {
        out.hints.push(
            Finding::new(
                Rule::BulletsWithoutNumbers,
                trn(
                    plain.len() as u64,
                    "{count} bullet has no numbers",
                    "{count} bullets have no numbers",
                    &[],
                ),
                tr("Results with figures read stronger."),
            )
            .with_targets(plain),
        );
    }
    if !long.is_empty() {
        out.hints.push(
            Finding::new(
                Rule::LongBullets,
                trn(
                    long.len() as u64,
                    "{count} bullet is very long",
                    "{count} bullets are very long",
                    &[],
                ),
                tr("Two lines are easy to skim. Split a long bullet in two."),
            )
            .with_targets(long),
        );
    }
}

fn check_empty_sections(resume: &ResolvedResume, out: &mut Findings) {
    let empty: Vec<_> = resume
        .sections
        .iter()
        .filter(|section| match &section.body {
            ResolvedBody::Prose(text) => text.text.trim().is_empty(),
            ResolvedBody::Entries(entries) => entries.is_empty(),
            ResolvedBody::SkillGroups(groups) => groups.iter().all(|g| g.skills.is_empty()),
            ResolvedBody::Languages(items) => items.is_empty(),
            ResolvedBody::Items(items) => items.is_empty(),
        })
        .collect();
    if empty.is_empty() {
        return;
    }
    let title = match empty.as_slice() {
        [one] => trf(
            "{section} is empty",
            &[(
                "section",
                &one.title
                    .as_ref()
                    .filter(|t| !t.text.is_empty())
                    .map_or_else(
                        || default_section_name(one.kind).into_owned(),
                        |t| t.text.to_string(),
                    ),
            )],
        ),
        many => trn(
            many.len() as u64,
            "{count} section is empty",
            "{count} sections are empty",
            &[],
        ),
    };
    out.hints.push(
        Finding::new(
            Rule::EmptySection,
            title,
            tr("Fill it in, or hide it in What's included. An empty heading confuses readers."),
        )
        .with_targets(empty.iter().map(|s| Target::Node(s.id.clone())).collect()),
    );
}

fn check_translation(resume: &Resume, resolved: &ResolvedResume, out: &mut Findings) {
    if resolved.lang == resume.languages.primary {
        return;
    }
    let fields: Vec<FieldRef> = untranslated_fields(resume, &resolved.version, &resolved.lang);
    if fields.is_empty() {
        return;
    }
    out.hints.push(
        Finding::new(
            Rule::UntranslatedTexts,
            trn(
                fields.len() as u64,
                "{count} text is not translated to {language}",
                "{count} texts are not translated to {language}",
                &[("language", &language_name(&resolved.lang))],
            ),
            trf(
                "They print in {language} for now.",
                &[("language", &language_name(&resume.languages.primary))],
            ),
        )
        .with_targets(fields.into_iter().map(Target::Field).collect()),
    );
}

/// The name of a language tag in the interface language: "English (United Kingdom)" for
/// `en-GB`, the base language's name for a region this list does not know, the tag itself for
/// a language it does not know.
pub fn language_name(tag: &LangTag) -> String {
    let named = match tag.as_str() {
        "en-GB" => Some(tr("English (United Kingdom)")),
        "en-US" => Some(tr("English (United States)")),
        "pt-BR" => Some(tr("Portuguese (Brazil)")),
        _ => None,
    };
    if let Some(name) = named {
        return name.into_owned();
    }
    let base = tag.as_str().split('-').next().unwrap_or("");
    match base {
        "en" => tr("English"),
        "de" => tr("German"),
        "fr" => tr("French"),
        "es" => tr("Spanish"),
        "it" => tr("Italian"),
        "pt" => tr("Portuguese"),
        "nl" => tr("Dutch"),
        "pl" => tr("Polish"),
        "cs" => tr("Czech"),
        "sk" => tr("Slovak"),
        "hu" => tr("Hungarian"),
        "ro" => tr("Romanian"),
        "bg" => tr("Bulgarian"),
        "el" => tr("Greek"),
        "tr" => tr("Turkish"),
        "sv" => tr("Swedish"),
        "da" => tr("Danish"),
        "nb" => tr("Norwegian"),
        "fi" => tr("Finnish"),
        "ru" => tr("Russian"),
        "uk" => tr("Ukrainian"),
        "ar" => tr("Arabic"),
        "he" => tr("Hebrew"),
        "hi" => tr("Hindi"),
        "zh" => tr("Chinese"),
        "ja" => tr("Japanese"),
        "ko" => tr("Korean"),
        _ => return tag.to_string(),
    }
    .into_owned()
}

/// The languages a resume can add, as their tags, in the order the interface offers them.
pub const RESUME_LANGUAGES: [&str; 30] = [
    "en", "en-GB", "en-US", "de", "fr", "es", "it", "pt", "pt-BR", "nl", "pl", "cs", "sk", "hu",
    "ro", "bg", "el", "tr", "sv", "da", "nb", "fi", "ru", "uk", "ar", "he", "hi", "zh", "ja", "ko",
];
