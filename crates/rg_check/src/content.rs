//! The texts of a resume as one version shows them, and where they sit.
//!
//! The keyword match, the "skills only in Skills" rule and "Fit to the job" all need the same
//! view: every content text of the resume in a language, with whether the version shows it and a
//! name for the place it belongs to.

use std::borrow::Cow;

use rg_i18n::tr;
use rg_model::{
    Entry, FieldKind, FieldRef, LangTag, Languages, NodeId, Resume, Section, SectionBody,
    SectionKind, Text, Version,
};
use serde::Serialize;

use crate::finding::Target;

/// A place in the resume a keyword was found in: "Brightpath", "Summary".
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Place {
    /// What "Open" jumps to: the entry, the section or the header.
    pub target: Target,
    /// How the interface names the place: the organization of an entry (its title when it has
    /// none), the title of a section, "Headline".
    pub label: String,
}

/// A content text with its place.
#[derive(Debug, Clone)]
pub(crate) struct Located {
    pub field: FieldRef,
    pub text: String,
    /// Whether the version shows it.
    pub visible: bool,
    pub place: Place,
}

/// The text of `shared` for `version` in `lang`, with the lookup of `rg_model::resolve`: the
/// version's own text in `lang`, the shared one, then the same two in the primary language.
pub(crate) fn effective_text(
    version: &Version,
    field: &FieldRef,
    shared: &Text,
    lang: &LangTag,
    primary: &LangTag,
) -> String {
    let own = version.overrides.get(field);
    let pick = |lang: &LangTag| {
        own.and_then(|t| t.get(lang))
            .or_else(|| shared.get(lang))
            .map(str::to_owned)
    };
    pick(lang).or_else(|| pick(primary)).unwrap_or_default()
}

/// The name of a kind of section in the interface language, for sections without a title of
/// their own.
pub(crate) fn default_section_name(kind: SectionKind) -> Cow<'static, str> {
    match kind {
        SectionKind::Summary => tr("Summary"),
        SectionKind::Experience => tr("Experience"),
        SectionKind::Education => tr("Education"),
        SectionKind::Skills => tr("Skills"),
        SectionKind::Languages => tr("Languages"),
        SectionKind::Projects => tr("Projects"),
        SectionKind::Certifications => tr("Certifications"),
        SectionKind::Publications => tr("Publications"),
        SectionKind::Volunteering => tr("Volunteering"),
        SectionKind::Awards => tr("Awards"),
        SectionKind::TextBlock => tr("Text"),
        SectionKind::ItemList => tr("List"),
    }
}

fn section_label(
    version: &Version,
    section: &Section,
    lang: &LangTag,
    primary: &LangTag,
) -> String {
    let title = section.title.as_ref().map_or_else(String::new, |shared| {
        let field = FieldRef::new(section.id.clone(), FieldKind::SectionTitle);
        effective_text(version, &field, shared, lang, primary)
    });
    if title.is_empty() {
        default_section_name(section.kind).into_owned()
    } else {
        title
    }
}

/// Collects located texts for one version and language.
struct Collector<'a> {
    version: &'a Version,
    lang: &'a LangTag,
    primary: &'a LangTag,
    languages: &'a Languages,
    out: Vec<Located>,
}

impl Collector<'_> {
    fn text(&self, field: &FieldRef, shared: &Text) -> String {
        effective_text(self.version, field, shared, self.lang, self.primary)
    }

    fn push(
        &mut self,
        kind: FieldKind,
        node: &NodeId,
        shared: &Text,
        visible: bool,
        place: &Place,
    ) {
        let field = FieldRef::new(node.clone(), kind);
        self.out.push(Located {
            text: self.text(&field, shared),
            field,
            visible,
            place: place.clone(),
        });
    }

    fn entry(&mut self, entry: &Entry, visible: bool) {
        let organization = FieldRef::new(entry.id.clone(), FieldKind::Organization);
        let mut label = self.text(&organization, &entry.organization);
        if label.is_empty() {
            let title = FieldRef::new(entry.id.clone(), FieldKind::Title);
            label = self.text(&title, &entry.title);
        }
        let place = Place {
            target: Target::Node(entry.id.clone()),
            label,
        };
        self.push(FieldKind::Title, &entry.id, &entry.title, visible, &place);
        self.push(
            FieldKind::Organization,
            &entry.id,
            &entry.organization,
            visible,
            &place,
        );
        self.push(
            FieldKind::Description,
            &entry.id,
            &entry.description,
            visible,
            &place,
        );
        for bullet in &entry.bullets {
            if self.left_out(&bullet.id) {
                continue;
            }
            let visible = visible && !self.version.excluded.contains(&bullet.id);
            self.push(FieldKind::Bullet, &bullet.id, &bullet.text, visible, &place);
        }
        for keyword in &entry.keywords {
            self.push(
                FieldKind::Keyword,
                &keyword.id,
                &keyword.text,
                visible,
                &place,
            );
        }
    }

    /// The language leaves the node out: it is no content of this language, in any version.
    fn left_out(&self, id: &NodeId) -> bool {
        self.languages.hides(self.lang, id)
    }

    fn section(&mut self, section: &Section) {
        if self.left_out(&section.id) {
            return;
        }
        let shown = |collector: &Self, id: &NodeId| !collector.version.excluded.contains(id);
        let section_visible = shown(self, &section.id);
        let place = Place {
            target: Target::Node(section.id.clone()),
            label: section_label(self.version, section, self.lang, self.primary),
        };
        match &section.body {
            SectionBody::Prose(text) => {
                self.push(FieldKind::Prose, &section.id, text, section_visible, &place);
            }
            SectionBody::Entries(entries) => {
                for entry in entries {
                    if self.left_out(&entry.id) {
                        continue;
                    }
                    let visible = section_visible && shown(self, &entry.id);
                    self.entry(entry, visible);
                }
            }
            SectionBody::SkillGroups(groups) => {
                for group in groups {
                    if self.left_out(&group.id) {
                        continue;
                    }
                    let visible = section_visible && shown(self, &group.id);
                    for skill in &group.skills {
                        self.push(FieldKind::Skill, &skill.id, &skill.name, visible, &place);
                    }
                }
            }
            SectionBody::Items(items) => {
                for item in items {
                    self.push(
                        FieldKind::Item,
                        &item.id,
                        &item.text,
                        section_visible,
                        &place,
                    );
                }
            }
            SectionBody::Languages(_) => {}
        }
    }
}

/// Every content text of `resume` (the headline, prose, entry titles, organizations,
/// descriptions, bullets and keywords, skills, list items) in `lang`, in document order.
/// Names, places, section titles, labels and language levels are not content for matching.
/// Texts that are empty are left out.
pub(crate) fn content(resume: &Resume, version: &Version, lang: &LangTag) -> Vec<Located> {
    let mut collector = Collector {
        version,
        lang,
        primary: &resume.languages.primary,
        languages: &resume.languages,
        out: Vec::new(),
    };
    let header = NodeId::header();
    let place = Place {
        target: Target::Node(header.clone()),
        label: tr("Headline").into_owned(),
    };
    collector.push(
        FieldKind::Headline,
        &header,
        &resume.header.headline,
        true,
        &place,
    );
    for section in &resume.sections {
        collector.section(section);
    }
    let mut out = collector.out;
    out.retain(|l| !l.text.is_empty());
    out
}

/// `version` of `resume`, or a version that hides nothing when the id is unknown (as
/// `rg_model::resolve` treats it).
pub(crate) fn version_or_default(resume: &Resume, id: &NodeId) -> Version {
    resume
        .version(id)
        .cloned()
        .unwrap_or_else(|| Version::new(id.clone(), ""))
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;
    use rg_model::fixtures::alex_morgan;

    use super::*;

    #[test]
    fn hidden_entries_are_listed_but_marked_not_visible() {
        let resume = alex_morgan();
        let senior = resume.versions[0].clone();
        let en: LangTag = "en".parse().unwrap();
        let all = content(&resume, &senior, &en);
        let brightpath: Vec<_> = all
            .iter()
            .filter(|l| l.place.label == "Brightpath")
            .collect();
        assert!(!brightpath.is_empty());
        assert!(brightpath.iter().all(|l| !l.visible));
        assert!(
            all.iter()
                .any(|l| l.visible && l.place.label == "Northwind Logistics")
        );
    }

    #[test]
    fn a_versions_own_text_replaces_the_shared_one() {
        let resume = alex_morgan();
        let platform = resume.versions[1].clone();
        let en: LangTag = "en".parse().unwrap();
        let headline = &content(&resume, &platform, &en)[0];
        assert_eq!(headline.text, "Data Platform Engineer");
        assert_eq!(headline.place.label, "Headline");
    }

    #[test]
    fn texts_missing_in_a_language_fall_back_to_the_primary_one() {
        let resume = alex_morgan();
        let senior = resume.versions[0].clone();
        let de: LangTag = "de".parse().unwrap();
        let summary = content(&resume, &senior, &de)
            .into_iter()
            .find(|l| l.field.field == FieldKind::Prose)
            .unwrap();
        assert!(summary.text.starts_with("Data engineer with 8 years"));
    }
}
