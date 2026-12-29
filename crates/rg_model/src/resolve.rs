//! Resolving a document for one version and language: the input of layout.

use std::collections::HashSet;

use serde::Serialize;

use crate::date::DateRange;
use crate::field::{FieldKind, FieldRef};
use crate::id::NodeId;
use crate::lang::{LangTag, Languages};
use crate::resume::{Contact, LinkKind, Photo, Resume};
use crate::section::{ItemsDisplay, SectionBody, SectionKind};
use crate::styled_text::StyledText;
use crate::text::Text;
use crate::version::{Version, VersionDesign};

/// A text ready to print, with where it came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ResolvedText {
    /// The field the text is edited as.
    pub field: FieldRef,
    /// The text; empty when the field has none at all.
    pub text: StyledText,
    /// Whether the string is the version's own text.
    pub is_override: bool,
    /// Whether the string is the primary language's because the requested language has none.
    pub is_fallback: bool,
}

/// Header of a resolved resume.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ResolvedHeader {
    /// Name.
    pub name: ResolvedText,
    /// Headline, possibly the version's own.
    pub headline: ResolvedText,
    /// Photo, only when the version shows it.
    pub photo: Option<Photo>,
}

/// A contact with its text resolved.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ResolvedContact {
    /// Id of the contact.
    pub id: NodeId,
    /// The value.
    pub value: ResolvedContactValue,
}

/// The value of a resolved contact.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ResolvedContactValue {
    /// A place.
    Location {
        /// The place.
        text: ResolvedText,
    },
    /// An email address.
    Email {
        /// The address.
        address: String,
    },
    /// A phone number.
    Phone {
        /// Number in E.164 form.
        number: String,
        /// Region for formatting.
        region: Option<String>,
    },
    /// A link.
    Link {
        /// What the link is.
        kind: LinkKind,
        /// The URL.
        url: String,
    },
}

/// A section with the content the version shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ResolvedSection {
    /// Id.
    pub id: NodeId,
    /// Kind.
    pub kind: SectionKind,
    /// Custom title; `None` means the localized default name of the kind.
    pub title: Option<ResolvedText>,
    /// How items are shown.
    pub items: ItemsDisplay,
    /// Label before keywords, if set.
    pub keywords_label: Option<ResolvedText>,
    /// Content.
    pub body: ResolvedBody,
}

/// The content of a resolved section.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", content = "content", rename_all = "snake_case")]
pub enum ResolvedBody {
    /// Prose.
    Prose(ResolvedText),
    /// Entries.
    Entries(Vec<ResolvedEntry>),
    /// Skill groups.
    SkillGroups(Vec<ResolvedSkillGroup>),
    /// Spoken languages.
    Languages(Vec<ResolvedLanguageItem>),
    /// List items.
    Items(Vec<ResolvedItem>),
}

/// A resolved entry.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ResolvedEntry {
    /// Id.
    pub id: NodeId,
    /// Title.
    pub title: ResolvedText,
    /// Organization.
    pub organization: ResolvedText,
    /// Place.
    pub place: ResolvedText,
    /// Description.
    pub description: ResolvedText,
    /// Dates.
    pub dates: DateRange,
    /// Bullets the version shows.
    pub bullets: Vec<ResolvedItem>,
    /// Keywords.
    pub keywords: Vec<ResolvedItem>,
    /// The link of the language.
    pub link: Option<String>,
}

/// A resolved skill group.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ResolvedSkillGroup {
    /// Id.
    pub id: NodeId,
    /// Label.
    pub label: ResolvedText,
    /// Skills.
    pub skills: Vec<ResolvedItem>,
}

/// A resolved language item.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ResolvedLanguageItem {
    /// Id.
    pub id: NodeId,
    /// Language name.
    pub language: ResolvedText,
    /// Level.
    pub level: ResolvedText,
}

/// A bullet, keyword, skill or list item: an id and a text.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ResolvedItem {
    /// Id.
    pub id: NodeId,
    /// Text.
    pub text: ResolvedText,
}

/// A resume as one version shows it in one language. Everything hidden is gone; every text knows
/// its field.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ResolvedResume {
    /// The version.
    pub version: NodeId,
    /// The requested language.
    pub lang: LangTag,
    /// The fallback language.
    pub primary: LangTag,
    /// Header.
    pub header: ResolvedHeader,
    /// Contacts the version shows.
    pub contacts: Vec<ResolvedContact>,
    /// The version hides the contact block, so none of the contacts is shown.
    pub contacts_hidden: bool,
    /// Sections the version shows, in order.
    pub sections: Vec<ResolvedSection>,
    /// The version's design.
    pub design: VersionDesign,
}

impl ResolvedResume {
    /// Every resolved text in reading order.
    pub fn texts(&self) -> Vec<&ResolvedText> {
        let mut out = vec![&self.header.name, &self.header.headline];
        for contact in &self.contacts {
            if let ResolvedContactValue::Location { text } = &contact.value {
                out.push(text);
            }
        }
        for section in &self.sections {
            out.extend(section.title.iter().chain(&section.keywords_label));
            match &section.body {
                ResolvedBody::Prose(text) => out.push(text),
                ResolvedBody::Entries(entries) => {
                    for e in entries {
                        out.extend([&e.title, &e.organization, &e.place, &e.description]);
                        out.extend(e.bullets.iter().chain(&e.keywords).map(|i| &i.text));
                    }
                }
                ResolvedBody::SkillGroups(groups) => {
                    for g in groups {
                        out.push(&g.label);
                        out.extend(g.skills.iter().map(|i| &i.text));
                    }
                }
                ResolvedBody::Languages(items) => {
                    for i in items {
                        out.extend([&i.language, &i.level]);
                    }
                }
                ResolvedBody::Items(items) => out.extend(items.iter().map(|i| &i.text)),
            }
        }
        out
    }
}

struct Context<'a> {
    version: &'a Version,
    lang: &'a LangTag,
    primary: &'a LangTag,
    languages: &'a Languages,
}

impl Context<'_> {
    /// Neither the version nor the language leaves the node out.
    fn shown(&self, id: &NodeId) -> bool {
        !self.version.excluded.contains(id) && !self.languages.hides(self.lang, id)
    }

    /// Own text of the version in `lang`, else shared text in `lang`, else the same in the
    /// primary language (a fallback). Overrides do not leak between languages.
    fn text(&self, node: &NodeId, field: FieldKind, shared: &Text) -> ResolvedText {
        let field = FieldRef::new(node.clone(), field);
        let own = self.version.overrides.get(&field);
        let pick = |lang: &LangTag| -> Option<(StyledText, bool)> {
            own.and_then(|t| t.get_filled(lang))
                .map(|s| (s.clone(), true))
                .or_else(|| shared.get_filled(lang).map(|s| (s.clone(), false)))
        };
        let (text, is_override, is_fallback) = match pick(self.lang) {
            Some((s, o)) => (s, o, false),
            None => match pick(self.primary) {
                Some((s, o)) => (s, o, true),
                None => (StyledText::default(), false, false),
            },
        };
        ResolvedText {
            field,
            text,
            is_override,
            is_fallback,
        }
    }

    /// An optional text exists when it is set or the version overrides it.
    fn optional_text(
        &self,
        node: &NodeId,
        field: FieldKind,
        shared: Option<&Text>,
    ) -> Option<ResolvedText> {
        let overridden = self
            .version
            .overrides
            .contains_key(&FieldRef::new(node.clone(), field));
        if shared.is_none() && !overridden {
            return None;
        }
        Some(self.text(node, field, shared.unwrap_or(&Text::new())))
    }

    fn item(&self, id: &NodeId, field: FieldKind, text: &Text) -> ResolvedItem {
        ResolvedItem {
            id: id.clone(),
            text: self.text(id, field, text),
        }
    }
}

/// Resolves `resume` for `version` in `lang`: hidden nodes dropped, the version's own texts
/// applied, texts in `lang` with fallback to the primary language.
///
/// An unknown `version` resolves like a version that hides nothing and has the default design.
pub fn resolve(resume: &Resume, version: &NodeId, lang: &LangTag) -> ResolvedResume {
    let fallback_version;
    let version = if let Some(v) = resume.version(version) {
        v
    } else {
        fallback_version = Version::new(version.clone(), "");
        &fallback_version
    };
    let cx = Context {
        version,
        lang,
        primary: &resume.languages.primary,
        languages: &resume.languages,
    };
    let header_id = NodeId::header();
    let header = ResolvedHeader {
        name: cx.text(&header_id, FieldKind::Name, &resume.header.name),
        headline: cx.text(&header_id, FieldKind::Headline, &resume.header.headline),
        photo: resume
            .header
            .photo
            .clone()
            .filter(|_| version.design.photo_visible),
    };
    let contacts_hidden = !cx.shown(&NodeId::contacts());
    let contacts = if contacts_hidden {
        Vec::new()
    } else {
        resume
            .contacts
            .iter()
            .filter(|c| cx.shown(c.id()))
            .map(|c| resolve_contact(&cx, c))
            .collect()
    };
    let sections = resume
        .sections
        .iter()
        .filter(|s| cx.shown(&s.id))
        .map(|s| ResolvedSection {
            id: s.id.clone(),
            kind: s.kind,
            title: cx.optional_text(&s.id, FieldKind::SectionTitle, s.title.as_ref()),
            items: s.settings.items,
            keywords_label: cx.optional_text(
                &s.id,
                FieldKind::KeywordsLabel,
                s.settings.keywords_label.as_ref(),
            ),
            body: resolve_body(&cx, &s.id, &s.body),
        })
        .collect();
    ResolvedResume {
        version: version.id.clone(),
        lang: lang.clone(),
        primary: resume.languages.primary.clone(),
        header,
        contacts,
        contacts_hidden,
        sections,
        design: version.design.clone(),
    }
}

fn resolve_contact(cx: &Context<'_>, contact: &Contact) -> ResolvedContact {
    let value = match contact {
        Contact::Location { id, text } => ResolvedContactValue::Location {
            text: cx.text(id, FieldKind::Location, text),
        },
        Contact::Email { address, .. } => ResolvedContactValue::Email {
            address: address.clone(),
        },
        Contact::Phone { number, region, .. } => ResolvedContactValue::Phone {
            number: number.clone(),
            region: region.clone(),
        },
        Contact::Link { kind, url, .. } => ResolvedContactValue::Link {
            kind: *kind,
            url: url.clone(),
        },
    };
    ResolvedContact {
        id: contact.id().clone(),
        value,
    }
}

fn resolve_body(cx: &Context<'_>, section: &NodeId, body: &SectionBody) -> ResolvedBody {
    match body {
        SectionBody::Prose(text) => ResolvedBody::Prose(cx.text(section, FieldKind::Prose, text)),
        SectionBody::Entries(entries) => ResolvedBody::Entries(
            entries
                .iter()
                .filter(|e| cx.shown(&e.id))
                .map(|e| ResolvedEntry {
                    id: e.id.clone(),
                    title: cx.text(&e.id, FieldKind::Title, &e.title),
                    organization: cx.text(&e.id, FieldKind::Organization, &e.organization),
                    place: cx.text(&e.id, FieldKind::Place, &e.place),
                    description: cx.text(&e.id, FieldKind::Description, &e.description),
                    dates: e.dates,
                    bullets: e
                        .bullets
                        .iter()
                        .filter(|b| cx.shown(&b.id))
                        .map(|b| cx.item(&b.id, FieldKind::Bullet, &b.text))
                        .collect(),
                    keywords: e
                        .keywords
                        .iter()
                        .map(|k| cx.item(&k.id, FieldKind::Keyword, &k.text))
                        .collect(),
                    link: e.link_in(cx.lang).map(str::to_owned),
                })
                .collect(),
        ),
        SectionBody::SkillGroups(groups) => ResolvedBody::SkillGroups(
            groups
                .iter()
                .filter(|g| cx.shown(&g.id))
                .map(|g| ResolvedSkillGroup {
                    id: g.id.clone(),
                    label: cx.text(&g.id, FieldKind::GroupLabel, &g.label),
                    skills: g
                        .skills
                        .iter()
                        .map(|s| cx.item(&s.id, FieldKind::Skill, &s.name))
                        .collect(),
                })
                .collect(),
        ),
        SectionBody::Languages(items) => ResolvedBody::Languages(
            items
                .iter()
                .map(|i| ResolvedLanguageItem {
                    id: i.id.clone(),
                    language: cx.text(&i.id, FieldKind::Language, &i.language),
                    level: cx.text(&i.id, FieldKind::Level, &i.level),
                })
                .collect(),
        ),
        SectionBody::Items(items) => ResolvedBody::Items(
            items
                .iter()
                .map(|i| cx.item(&i.id, FieldKind::Item, &i.text))
                .collect(),
        ),
    }
}

/// The texts of `version` that `lang` lacks and that therefore print in the primary language, in
/// reading order. Only texts the version shows count, and only those that read differently from
/// one language to another (see [`ResolvedResume::untranslated`]).
pub fn untranslated_fields(resume: &Resume, version: &NodeId, lang: &LangTag) -> Vec<FieldRef> {
    resolve(resume, version, lang)
        .untranslated()
        .into_iter()
        .map(|t| t.field.clone())
        .collect()
}

impl ResolvedResume {
    /// The texts that print in the primary language although they read differently in the
    /// requested one, in reading order. Names and codes are left out: organizations, skills,
    /// keywords, the titles of projects, certifications and publications, language levels such
    /// as "C1", links, email addresses and texts without letters read the same everywhere.
    pub fn untranslated(&self) -> Vec<&ResolvedText> {
        let named: HashSet<&NodeId> = self
            .sections
            .iter()
            .filter(|s| {
                matches!(
                    s.kind,
                    SectionKind::Projects | SectionKind::Certifications | SectionKind::Publications
                )
            })
            .flat_map(|s| match &s.body {
                ResolvedBody::Entries(entries) => entries.iter().map(|e| &e.id).collect(),
                _ => Vec::new(),
            })
            .collect();
        self.texts()
            .into_iter()
            .filter(|t| t.is_fallback && needs_translation(t))
            .filter(|t| !(t.field.field == FieldKind::Title && named.contains(&t.field.node)))
            .collect()
    }
}

/// Whether a text of this kind and content is usually written differently in another language.
fn needs_translation(text: &ResolvedText) -> bool {
    if matches!(
        text.field.field,
        FieldKind::Organization | FieldKind::Skill | FieldKind::Keyword
    ) {
        return false;
    }
    let value = text.text.trim();
    let looks_like_link = value.contains("://")
        || value.starts_with("www.")
        || (value.contains('@') && !value.contains(char::is_whitespace));
    let language_level = text.field.field == FieldKind::Level && is_cefr_level(value);
    !looks_like_link && !language_level && value.chars().any(char::is_alphabetic)
}

/// A level of the Common European Framework, "B2" or "C1-C2", the same in every language.
fn is_cefr_level(value: &str) -> bool {
    value
        .split(['-', '/', ' '])
        .filter(|p| !p.is_empty())
        .all(|part| {
            let mut chars = part.chars();
            matches!(chars.next(), Some('A' | 'B' | 'C'))
                && matches!(chars.next(), Some('1' | '2'))
                && chars.next().is_none()
        })
        && !value.trim().is_empty()
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;
    use crate::op::{Op, TextScope, apply};
    use crate::section::SectionKind;
    use crate::testing::{fixture, lang, new_id, version_id};

    fn entries_of(resolved: &ResolvedResume, kind: SectionKind) -> Vec<&ResolvedEntry> {
        match &resolved
            .sections
            .iter()
            .find(|s| s.kind == kind)
            .unwrap()
            .body
        {
            ResolvedBody::Entries(entries) => entries.iter().collect(),
            _ => panic!("not entries"),
        }
    }

    #[test]
    fn hidden_sections_entries_and_bullets_are_left_out_and_order_is_kept() {
        let resume = fixture();
        let senior = resolve(&resume, &version_id(&resume, "Senior"), &lang("en"));
        let kinds: Vec<_> = senior.sections.iter().map(|s| s.kind).collect();
        assert_eq!(
            kinds,
            [
                SectionKind::Summary,
                SectionKind::Experience,
                SectionKind::Skills,
                SectionKind::Education,
                SectionKind::Languages
            ]
        );
        let orgs: Vec<_> = entries_of(&senior, SectionKind::Experience)
            .iter()
            .map(|e| e.organization.text.as_str())
            .collect();
        assert_eq!(orgs, ["Northwind Logistics", "Clinic Labs"]);

        let startup = resolve(&resume, &version_id(&resume, "Startup"), &lang("en"));
        assert!(
            startup
                .sections
                .iter()
                .all(|s| s.kind != SectionKind::Education)
        );
        let northwind = &entries_of(&startup, SectionKind::Experience)[0];
        assert_eq!(northwind.bullets.len(), 2);
        assert_eq!(
            northwind.bullets[0].text.text.split(' ').next(),
            Some("Designed")
        );
    }

    #[test]
    fn a_version_with_all_content_shows_every_section_and_hidden_contacts_disappear() {
        let mut resume = fixture();
        let platform = version_id(&resume, "Platform · Stripe");
        let all = resolve(&resume, &platform, &lang("en"));
        assert_eq!(all.sections.len(), 5);
        assert_eq!(all.contacts.len(), 5);
        let phone = resume.contacts[2].id().clone();
        apply(
            &mut resume,
            Op::SetIncluded {
                version: platform.clone(),
                node: phone,
                included: false,
            },
        )
        .unwrap();
        assert_eq!(resolve(&resume, &platform, &lang("en")).contacts.len(), 4);
        apply(
            &mut resume,
            Op::SetIncluded {
                version: platform.clone(),
                node: NodeId::contacts(),
                included: false,
            },
        )
        .unwrap();
        assert_eq!(resolve(&resume, &platform, &lang("en")).contacts, vec![]);
    }

    #[test]
    fn what_a_language_leaves_out_shows_in_the_other_languages_of_every_version() {
        let mut resume = fixture();
        let phone = resume.contacts[2].id().clone();
        let education = resume
            .sections
            .iter()
            .find(|section| section.kind == SectionKind::Education)
            .unwrap()
            .id
            .clone();
        for node in [&phone, &education] {
            apply(
                &mut resume,
                Op::SetShownInLanguage {
                    lang: lang("de"),
                    node: node.clone(),
                    shown: false,
                },
            )
            .unwrap();
        }
        for version in resume.versions.clone() {
            let english = resolve(&resume, &version.id, &lang("en"));
            let german = resolve(&resume, &version.id, &lang("de"));
            assert!(german.contacts.iter().all(|contact| contact.id != phone));
            assert!(
                german
                    .sections
                    .iter()
                    .all(|section| section.id != education)
            );
            if !version.excluded.contains(&phone) {
                assert!(english.contacts.iter().any(|contact| contact.id == phone));
            }
        }
    }

    #[test]
    fn a_versions_own_text_replaces_the_shared_text_and_says_so() {
        let resume = fixture();
        let platform = resolve(
            &resume,
            &version_id(&resume, "Platform · Stripe"),
            &lang("en"),
        );
        assert_eq!(platform.header.headline.text, "Data Platform Engineer");
        assert!(platform.header.headline.is_override);
        assert_eq!(
            platform.header.headline.field.to_string(),
            "header.headline"
        );
        assert!(!platform.header.name.is_override);
        let senior = resolve(&resume, &version_id(&resume, "Senior"), &lang("en"));
        assert_eq!(senior.header.headline.text, "Senior Data Engineer");
        assert!(!senior.header.headline.is_override);
    }

    #[test]
    fn overrides_apply_per_language_and_do_not_leak_into_other_languages() {
        let resume = fixture();
        let platform = resolve(
            &resume,
            &version_id(&resume, "Platform · Stripe"),
            &lang("de"),
        );
        // The version's own headline exists in English only; German shows the shared German text.
        assert_eq!(platform.header.headline.text, "Senior Data Engineer");
        assert!(!platform.header.headline.is_override && !platform.header.headline.is_fallback);
        // The own summary is English only and the shared summary is untranslated: fallback to the
        // version's own English text.
        let ResolvedBody::Prose(summary) = &platform.sections[0].body else {
            panic!()
        };
        assert!(
            summary.text.starts_with("Platform-minded")
                && summary.is_override
                && summary.is_fallback
        );
    }

    #[test]
    fn missing_translations_fall_back_to_the_primary_language_and_are_flagged() {
        let resume = fixture();
        let senior = version_id(&resume, "Senior");
        let german = resolve(&resume, &senior, &lang("de"));
        let ResolvedBody::Prose(summary) = &german.sections[0].body else {
            panic!()
        };
        assert!(summary.text.starts_with("Data engineer with 8 years") && summary.is_fallback);
        let northwind = &entries_of(&german, SectionKind::Experience)[0];
        assert!(northwind.organization.is_fallback);
        assert_eq!(northwind.organization.text, "Northwind Logistics");
        assert!(!northwind.title.is_fallback);
        assert!(northwind.bullets[1].text.text.starts_with("40 nächtliche"));
        assert!(!northwind.bullets[1].text.is_fallback);
        assert_eq!(
            german.sections[1].title.as_ref().unwrap().text,
            "Berufserfahrung"
        );

        let english = resolve(&resume, &senior, &lang("en"));
        assert!(english.texts().iter().all(|t| !t.is_fallback));
    }

    #[test]
    fn untranslated_fields_lists_fallback_fields_of_shown_content_in_reading_order() {
        let mut resume = fixture();
        let senior = version_id(&resume, "Senior");
        let de = lang("de");
        let fields = untranslated_fields(&resume, &senior, &de);
        let nodes: Vec<_> = fields.iter().map(|f| (f.node.clone(), f.field)).collect();
        assert_eq!(
            nodes,
            [
                (resume.sections[0].id.clone(), FieldKind::Prose),
                (resume.sections[2].id.clone(), FieldKind::SectionTitle),
            ]
        );
        assert_eq!(untranslated_fields(&resume, &senior, &lang("en")), vec![]);
        // Hiding the section removes its title from the list.
        let titled = resume.sections[2].id.clone();
        apply(
            &mut resume,
            Op::SetIncluded {
                version: senior.clone(),
                node: titled,
                included: false,
            },
        )
        .unwrap();
        assert_eq!(untranslated_fields(&resume, &senior, &de).len(), 1);
        // A text empty in the primary language is not untranslated.
        let summary = resume.sections[0].id.clone();
        let clear = Op::SetText {
            field: FieldRef::new(summary, FieldKind::Prose),
            lang: lang("en"),
            scope: TextScope::Shared,
            value: None,
        };
        apply(&mut resume, clear).unwrap();
        assert_eq!(untranslated_fields(&resume, &senior, &de), vec![]);
    }

    #[test]
    fn skills_links_and_texts_without_letters_are_not_asked_to_be_translated() {
        let text = |field: FieldKind, value: &str| ResolvedText {
            field: FieldRef::new(new_id(), field),
            text: value.into(),
            is_override: false,
            is_fallback: true,
        };
        assert!(!needs_translation(&text(
            FieldKind::Organization,
            "Acme Studio"
        )));
        assert!(!needs_translation(&text(FieldKind::Skill, "TypeScript")));
        assert!(!needs_translation(&text(FieldKind::Keyword, "Kafka")));
        assert!(!needs_translation(&text(
            FieldKind::Location,
            "https://t.me/someone"
        )));
        assert!(!needs_translation(&text(
            FieldKind::Location,
            "www.example.com"
        )));
        assert!(!needs_translation(&text(
            FieldKind::Location,
            "me@example.com"
        )));
        assert!(!needs_translation(&text(FieldKind::Item, "2019 - 2021")));
        assert!(needs_translation(&text(
            FieldKind::Location,
            "Berlin, Germany"
        )));
        assert!(needs_translation(&text(
            FieldKind::Bullet,
            "Cut costs by 30%"
        )));
    }

    #[test]
    fn titles_of_projects_are_names_and_need_no_translation() {
        let mut resume = fixture();
        let platform = version_id(&resume, "Platform · Stripe");
        let projects = resume
            .sections
            .iter()
            .find(|s| s.kind == SectionKind::Projects)
            .unwrap();
        let SectionBody::Entries(entries) = &projects.body else {
            panic!("not entries");
        };
        let title = FieldRef::new(entries[0].id.clone(), FieldKind::Title);
        let remove_german = Op::SetText {
            field: title.clone(),
            lang: lang("de"),
            scope: TextScope::Shared,
            value: None,
        };
        apply(&mut resume, remove_german).unwrap();
        let resolved = resolve(&resume, &platform, &lang("de"));
        assert!(
            resolved
                .texts()
                .iter()
                .any(|t| t.field == title && t.is_fallback)
        );
        assert!(!untranslated_fields(&resume, &platform, &lang("de")).contains(&title));
    }

    #[test]
    fn section_titles_are_present_only_when_set_or_overridden() {
        let mut resume = fixture();
        let senior = version_id(&resume, "Senior");
        resume.sections[0].title = None;
        let id = resume.sections[0].id.clone();
        assert!(
            resolve(&resume, &senior, &lang("en")).sections[0]
                .title
                .is_none()
        );
        let set = Op::SetText {
            field: FieldRef::new(id, FieldKind::SectionTitle),
            lang: lang("en"),
            scope: TextScope::Version(senior.clone()),
            value: Some("About me".into()),
        };
        apply(&mut resume, set).unwrap();
        let title = resolve(&resume, &senior, &lang("en")).sections[0]
            .title
            .clone()
            .unwrap();
        assert_eq!((title.text.as_str(), title.is_override), ("About me", true));
    }

    #[test]
    fn the_photo_and_design_follow_the_version() {
        let mut resume = fixture();
        resume.header.photo = Some(Photo {
            file: "photo.jpg".into(),
            media_type: crate::resume::PhotoType::Jpeg,
        });
        let senior = version_id(&resume, "Senior");
        assert!(
            resolve(&resume, &senior, &lang("en"))
                .header
                .photo
                .is_none()
        );
        resume.versions[0].design.photo_visible = true;
        let resolved = resolve(&resume, &senior, &lang("en"));
        assert!(resolved.header.photo.is_some());
        assert_eq!(resolved.design, resume.versions[0].design);
    }

    #[test]
    fn an_unknown_version_resolves_like_one_that_hides_nothing() {
        let resume = fixture();
        let resolved = resolve(&resume, &new_id(), &lang("en"));
        assert_eq!(resolved.sections.len(), 6);
        assert_eq!(resolved.design, VersionDesign::default());
    }
}
