//! The values of "Fill a form": what an employer's application form asks for, in the order it
//! asks, taken from one version of a resume in one language.
//!
//! The window that shows them reads the resume without opening an editing session, so nothing
//! here writes: [`FillForm`] is a copy of the file as it was read, and
//! [`Workspace::fill_form_is_current`] says whether the file changed since.

use std::borrow::Cow;

use rg_i18n::{tr, trf, trn};
use rg_layout::Language;
use rg_model::resolve::{ResolvedBody, ResolvedContactValue, ResolvedEntry};
use rg_model::{
    DateEnd, LangTag, LinkKind, NodeId, PartialDate, Resume, SectionKind, Version,
    format_phone_international, phone_calling_code, resolve,
};
use rg_store::Revision;

use crate::error::{Result, SessionError};
use crate::workspace::Workspace;

/// One row of the form: a label, what the window shows and what a click copies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormField {
    /// What forms call the value: "First name".
    pub label: String,
    /// What the row shows; it can be shorter than [`FormField::value`] ("3 bullets, as plain
    /// lines").
    pub display: String,
    /// What a click copies; lines are separated by `\n`.
    pub value: String,
}

impl FormField {
    fn new(label: &str, value: String) -> Self {
        Self {
            label: label.to_owned(),
            display: value.clone(),
            value,
        }
    }
}

/// Every field of one version in one language, grouped as the window lists them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FormFields {
    /// Name, contacts and links.
    pub contact: Vec<FormField>,
    /// One list of fields per job, newest first as in the resume.
    pub jobs: Vec<Vec<FormField>>,
    /// One list of fields per school.
    pub schools: Vec<Vec<FormField>>,
}

impl FormFields {
    /// All fields as plain text: a block per group, `Label: value` per line, a value of several
    /// lines under its label.
    pub fn text(&self) -> String {
        let mut blocks = Vec::new();
        if !self.contact.is_empty() {
            blocks.push(block(&tr("Contact"), &self.contact));
        }
        for (title, groups) in [
            (tr("Experience"), &self.jobs),
            (tr("Education"), &self.schools),
        ] {
            for (index, fields) in groups.iter().enumerate() {
                let title = if groups.len() > 1 {
                    trf(
                        "{title} {index} of {count}",
                        &[
                            ("title", &title),
                            ("index", &(index + 1)),
                            ("count", &groups.len()),
                        ],
                    )
                } else {
                    title.clone().into_owned()
                };
                blocks.push(block(&title, fields));
            }
        }
        blocks.join("\n\n")
    }
}

fn block(title: &str, fields: &[FormField]) -> String {
    let mut lines = vec![title.to_owned()];
    for field in fields {
        if field.value.contains('\n') {
            lines.push(format!("{}:", field.label));
            lines.push(field.value.clone());
        } else {
            lines.push(format!("{}: {}", field.label, field.value));
        }
    }
    lines.join("\n")
}

/// The fields of `version` in `lang`. An unknown version lists what a version that hides nothing
/// would.
pub fn form_fields(resume: &Resume, version: &NodeId, lang: &LangTag) -> FormFields {
    let resolved = resolve(resume, version, lang);
    let language = Language::from_tag(lang);
    let mut contact = Vec::new();
    push_name(&mut contact, &resolved.header.name.text);
    let shown = |kind: fn(&ResolvedContactValue) -> Option<String>| {
        resolved.contacts.iter().find_map(|c| kind(&c.value))
    };
    push(
        &mut contact,
        &tr("Email"),
        shown(|value| match value {
            ResolvedContactValue::Email { address } => Some(address.clone()),
            _ => None,
        }),
    );
    if let Some(number) = shown(|value| match value {
        ResolvedContactValue::Phone { number, .. } => Some(number.clone()),
        _ => None,
    }) {
        contact.push(FormField::new(
            &tr("Phone"),
            format_phone_international(&number),
        ));
        push(
            &mut contact,
            &tr("Country code"),
            phone_calling_code(&number).map(|code| format!("+{code}")),
        );
    }
    push(
        &mut contact,
        &tr("City"),
        shown(|value| match value {
            ResolvedContactValue::Location { text } => Some(city(&text.text)),
            _ => None,
        }),
    );
    for entry in &resolved.contacts {
        if let ResolvedContactValue::Link { kind, url } = &entry.value {
            push(&mut contact, &link_label(*kind), Some(url.clone()));
        }
    }
    FormFields {
        contact,
        jobs: entries_of(&resolved, SectionKind::Experience, language, job_fields),
        schools: entries_of(&resolved, SectionKind::Education, language, school_fields),
    }
}

fn entries_of(
    resolved: &rg_model::ResolvedResume,
    kind: SectionKind,
    language: Language,
    fields: fn(&ResolvedEntry, Language) -> Vec<FormField>,
) -> Vec<Vec<FormField>> {
    resolved
        .sections
        .iter()
        .filter(|section| section.kind == kind)
        .filter_map(|section| match &section.body {
            ResolvedBody::Entries(entries) => Some(entries),
            _ => None,
        })
        .flatten()
        .map(|entry| fields(entry, language))
        .filter(|fields| !fields.is_empty())
        .collect()
}

fn job_fields(entry: &ResolvedEntry, language: Language) -> Vec<FormField> {
    let mut fields = Vec::new();
    push(&mut fields, &tr("Job title"), text(&entry.title.text));
    push(&mut fields, &tr("Company"), text(&entry.organization.text));
    push_dates(&mut fields, entry, language);
    push_description(&mut fields, entry);
    fields
}

fn school_fields(entry: &ResolvedEntry, language: Language) -> Vec<FormField> {
    let mut fields = Vec::new();
    push(&mut fields, &tr("Degree"), text(&entry.title.text));
    push(&mut fields, &tr("School"), text(&entry.organization.text));
    push_dates(&mut fields, entry, language);
    fields
}

fn push(fields: &mut Vec<FormField>, label: &str, value: Option<String>) {
    if let Some(value) = value {
        fields.push(FormField::new(label, value));
    }
}

fn text(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

/// First and last name from the header name: the last word is the last name, the words before
/// it the first name. A single word is a first name only.
fn push_name(fields: &mut Vec<FormField>, name: &str) {
    let words: Vec<&str> = name.split_whitespace().collect();
    match words.split_last() {
        None => {}
        Some((only, [])) => fields.push(FormField::new(&tr("First name"), (*only).to_owned())),
        Some((last, first)) => {
            fields.push(FormField::new(&tr("First name"), first.join(" ")));
            fields.push(FormField::new(&tr("Last name"), (*last).to_owned()));
        }
    }
}

/// The city of a place written "Berlin, Germany".
fn city(place: &str) -> String {
    place
        .split(',')
        .next()
        .unwrap_or_default()
        .trim()
        .to_owned()
}

fn link_label(kind: LinkKind) -> Cow<'static, str> {
    match kind {
        LinkKind::LinkedIn => Cow::Borrowed("LinkedIn"),
        LinkKind::GitHub => Cow::Borrowed("GitHub"),
        LinkKind::Website => tr("Website"),
        LinkKind::Other => tr("Link"),
    }
}

/// "03 / 2021", or "2021" when the month is not known.
fn date(date: PartialDate) -> String {
    date.month.map_or_else(
        || date.year.to_string(),
        |month| format!("{month:02} / {}", date.year),
    )
}

fn push_dates(fields: &mut Vec<FormField>, entry: &ResolvedEntry, language: Language) {
    push(fields, &tr("From"), entry.dates.start.map(date));
    push(
        fields,
        &tr("To"),
        match &entry.dates.end {
            DateEnd::None => None,
            DateEnd::Date(end) => Some(date(*end)),
            DateEnd::Present => Some(language.present().to_owned()),
        },
    );
}

/// The description and the bullets as plain lines without markers; the row says how many.
fn push_description(fields: &mut Vec<FormField>, entry: &ResolvedEntry) {
    let described: Vec<String> = entry.description.text.lines().filter_map(text).collect();
    let bullets: Vec<String> = entry
        .bullets
        .iter()
        .filter_map(|bullet| {
            text(
                &bullet
                    .text
                    .text
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" "),
            )
        })
        .collect();
    let count = described.len() + bullets.len();
    if count == 0 {
        return;
    }
    let display = if described.is_empty() {
        trn(
            count as u64,
            "{count} bullet, as plain lines",
            "{count} bullets, as plain lines",
            &[],
        )
    } else {
        trn(
            count as u64,
            "{count} line, as plain lines",
            "{count} lines, as plain lines",
            &[],
        )
    };
    let lines: Vec<String> = described.into_iter().chain(bullets).collect();
    fields.push(FormField {
        label: tr("Description").into_owned(),
        display,
        value: lines.join("\n"),
    });
}

/// A resume as it was read for the Fill a form window: a copy that nothing writes back.
pub struct FillForm {
    resume: Resume,
    revision: Revision,
}

impl FillForm {
    /// The title of the resume.
    pub fn name(&self) -> &str {
        &self.resume.name
    }

    /// The versions in the order of the outline.
    pub fn versions(&self) -> &[Version] {
        &self.resume.versions
    }

    /// The language the fields are listed in unless another is asked for.
    pub fn primary_language(&self) -> &LangTag {
        &self.resume.languages.primary
    }

    /// The fields of `version` (the first one when `None`) in `lang` (the primary language when
    /// `None`).
    pub fn fields(&self, version: Option<&NodeId>, lang: Option<&LangTag>) -> Result<FormFields> {
        let version = match version {
            Some(id) => {
                if self.resume.version(id).is_none() {
                    return Err(SessionError::UnknownVersion(id.clone()));
                }
                id.clone()
            }
            None => self
                .resume
                .versions
                .first()
                .map_or_else(NodeId::header, |first| first.id.clone()),
        };
        let lang = lang.unwrap_or(&self.resume.languages.primary);
        if !self.resume.languages.contains(lang) {
            return Err(SessionError::UnknownLanguage(lang.clone()));
        }
        Ok(form_fields(&self.resume, &version, lang))
    }
}

impl Workspace {
    /// Reads a resume for "Fill a form". Nothing is written and the resume is not marked as
    /// opened.
    pub fn fill_form(&self, id: &NodeId) -> Result<FillForm> {
        let loaded = self.store.load(id)?;
        Ok(FillForm {
            resume: loaded.resume,
            revision: loaded.revision,
        })
    }

    /// Whether the file still holds what `form` was read from; `false` once the editor saved a
    /// change (read the resume again then).
    pub fn fill_form_is_current(&self, form: &FillForm) -> Result<bool> {
        Ok(self.store.load(&form.resume.id)?.revision == form.revision)
    }
}
