//! View models for the outline, the "What's included" tree, the language banner and the status
//! bar. They are plain data built from the document; the interface only draws them.

use rg_layout::Language;
use rg_model::{
    FieldKind, FieldRef, LangTag, Languages, NodeId, NodeKind, Resume, Section, SectionBody,
    SectionKind, Text, Version,
};

use crate::autosave::SaveStatus;
use crate::proposal::describe_node;

/// The contacts row of the outline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContactsRow {
    /// How many contacts the resume has.
    pub count: usize,
    /// Whether the open version hides the contact block.
    pub hidden: bool,
    /// Whether the open language leaves the contact block out.
    pub language_hidden: bool,
    /// The contacts, in order.
    pub items: Vec<ContactRow>,
}

impl ContactsRow {
    /// How many of the contacts the open page does not show.
    pub fn hidden_items(&self) -> usize {
        self.items
            .iter()
            .filter(|contact| contact.hidden || contact.language_hidden)
            .count()
    }
}

/// A contact under the contacts row of the outline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContactRow {
    /// The contact.
    pub id: NodeId,
    /// What it reads: the address, the number as printed, the link or the text.
    pub label: String,
    /// Whether the open version hides the contact.
    pub hidden: bool,
    /// Whether the open language leaves the contact out.
    pub language_hidden: bool,
}

/// A section row of the outline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionRow {
    /// The section.
    pub id: NodeId,
    /// Decides the icon; sections of the same kind share one.
    pub kind: SectionKind,
    /// The title in the open language: the custom title, else the name of the kind.
    pub label: String,
    /// The number beside the title: entries, skills, languages or items; none for prose.
    pub count: Option<usize>,
    /// Whether the open version hides the section.
    pub hidden: bool,
    /// Whether the open language leaves the section out.
    pub language_hidden: bool,
    /// The entries of a section of entries, in order; empty for other sections.
    pub entries: Vec<EntryRow>,
}

impl SectionRow {
    /// How many of its entries the open page does not show.
    pub fn hidden_entries(&self) -> usize {
        self.entries
            .iter()
            .filter(|entry| entry.hidden || entry.language_hidden)
            .count()
    }
}

/// An entry under its section in the outline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryRow {
    /// The entry.
    pub id: NodeId,
    /// Its title in the open language, else its organization, else the hint of an empty title.
    pub label: String,
    /// Whether the label is the hint: the entry has neither title nor organization.
    pub untitled: bool,
    /// Whether the open version hides the entry.
    pub hidden: bool,
    /// Whether the open language leaves the entry out.
    pub language_hidden: bool,
}

/// A version row of the outline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionRow {
    /// The version.
    pub id: NodeId,
    /// Its name.
    pub name: String,
    /// Its screening score, 0 to 100.
    pub score: u8,
    /// Whether it is the open version.
    pub open: bool,
}

/// The outline on the left: the header and contacts rows are always there, then the sections
/// in order, then the versions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outline {
    /// The name of the resume, as the library and the title bar show it.
    pub resume_name: String,
    /// The contacts row.
    pub contacts: ContactsRow,
    /// The sections.
    pub sections: Vec<SectionRow>,
    /// The versions.
    pub versions: Vec<VersionRow>,
}

/// A node of the "What's included" tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncludedNode {
    /// The node.
    pub id: NodeId,
    /// What it is.
    pub kind: NodeKind,
    /// Its text: the title of a section, the organization of an entry, the text of a bullet.
    pub label: String,
    /// Whether the open version has this node's box ticked.
    pub ticked: bool,
    /// Whether the node is shown: ticked, and so is everything around it.
    pub shown: bool,
    /// The nodes inside it a version can hide.
    pub children: Vec<IncludedNode>,
}

/// "Included in Senior · 26 of 29": sections, entries, bullets and skill groups, with what
/// each is ticked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncludedTree {
    /// Name of the open version.
    pub version_name: String,
    /// How many sections, entries, bullets and skill groups the version shows.
    pub shown: usize,
    /// How many there are.
    pub total: usize,
    /// The sections, in order.
    pub sections: Vec<IncludedNode>,
}

/// The texts the open language lacks, for the banner "3 not translated".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Untranslated {
    /// The open language.
    pub language: LangTag,
    /// The fields that print in the main language instead, in reading order.
    pub fields: Vec<FieldRef>,
}

/// The status bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusBar {
    /// "Saved on this Mac", "Saving..." and the rest.
    pub save: SaveStatus,
    /// Pages of the open version.
    pub pages: usize,
    /// Words of the open version.
    pub words: usize,
    /// Screening score of the open version.
    pub screening_score: u8,
}

/// How a screening score reads: good from 80, fair from 60, poor below.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScoreBand {
    /// 80 and up.
    Good,
    /// 60 to 79.
    Fair,
    /// Below 60.
    Poor,
}

impl ScoreBand {
    /// The band of `score`.
    pub fn of(score: u8) -> Self {
        match score {
            80.. => Self::Good,
            60..=79 => Self::Fair,
            _ => Self::Poor,
        }
    }
}

/// How often the derived views were computed in a session, for tests and diagnostics: a view is
/// computed once per document revision, version and language, however often it is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ComputeCounts {
    /// Page layouts, including those of other versions made for scores.
    pub layouts: usize,
    /// Screening checks.
    pub checks: usize,
    /// Keyword matches.
    pub keyword_matches: usize,
}

/// The text a version shows for a field: its own text in `lang`, else the shared one, else the
/// same in the main language.
fn shown_text<'a>(
    version: &'a Version,
    field: &FieldRef,
    shared: Option<&'a Text>,
    lang: &LangTag,
    primary: &LangTag,
) -> Option<&'a str> {
    let own = version.overrides.get(field);
    [lang, primary].into_iter().find_map(|l| {
        own.and_then(|t| t.get(l))
            .or_else(|| shared.and_then(|t| t.get(l)))
    })
}

fn section_label(
    section: &Section,
    version: &Version,
    lang: &LangTag,
    primary: &LangTag,
) -> String {
    let field = FieldRef::new(section.id.clone(), FieldKind::SectionTitle);
    shown_text(version, &field, section.title.as_ref(), lang, primary).map_or_else(
        || {
            Language::from_tag(lang)
                .default_title(section.kind)
                .to_owned()
        },
        str::to_owned,
    )
}

fn entry_rows(
    section: &Section,
    version: &Version,
    lang: &LangTag,
    languages: &Languages,
) -> Vec<EntryRow> {
    let primary = &languages.primary;
    let SectionBody::Entries(entries) = &section.body else {
        return Vec::new();
    };
    entries
        .iter()
        .map(|entry| {
            let shown = |kind: FieldKind, text: &Text| {
                let field = FieldRef::new(entry.id.clone(), kind);
                shown_text(version, &field, Some(text), lang, primary)
                    .map(str::trim)
                    .filter(|text| !text.is_empty())
                    .map(str::to_owned)
            };
            let named = shown(FieldKind::Title, &entry.title)
                .or_else(|| shown(FieldKind::Organization, &entry.organization));
            let untitled = named.is_none();
            let label = named.unwrap_or_else(|| {
                rg_layout::field_hint(FieldKind::Title, Some(section.kind))
                    .unwrap_or_default()
                    .into_owned()
            });
            EntryRow {
                id: entry.id.clone(),
                label,
                untitled,
                hidden: version.excluded.contains(&entry.id),
                language_hidden: languages.hides(lang, &entry.id),
            }
        })
        .collect()
}

fn count_of(body: &SectionBody) -> Option<usize> {
    match body {
        SectionBody::Prose(_) => None,
        SectionBody::Entries(entries) => Some(entries.len()),
        SectionBody::SkillGroups(groups) => Some(groups.iter().map(|g| g.skills.len()).sum()),
        SectionBody::Languages(items) => Some(items.len()),
        SectionBody::Items(items) => Some(items.len()),
    }
}

/// The outline of `resume` for `version`; `scores` gives the screening score of each version.
pub(crate) fn outline(
    resume: &Resume,
    version: &NodeId,
    lang: &LangTag,
    scores: &[(NodeId, u8)],
) -> Outline {
    let primary = &resume.languages.primary;
    let fallback = Version::new(version.clone(), "");
    let open = resume.version(version).unwrap_or(&fallback);
    Outline {
        resume_name: resume.name.clone(),
        contacts: ContactsRow {
            count: resume.contacts.len(),
            hidden: open.excluded.contains(&NodeId::contacts()),
            language_hidden: resume.languages.hides(lang, &NodeId::contacts()),
            items: resume
                .contacts
                .iter()
                .map(|contact| ContactRow {
                    id: contact.id().clone(),
                    label: describe_node(resume, contact.id(), lang).unwrap_or_default(),
                    hidden: open.excluded.contains(contact.id()),
                    language_hidden: resume.languages.hides(lang, contact.id()),
                })
                .collect(),
        },
        sections: resume
            .sections
            .iter()
            .map(|section| SectionRow {
                id: section.id.clone(),
                kind: section.kind,
                label: section_label(section, open, lang, primary),
                count: count_of(&section.body),
                hidden: open.excluded.contains(&section.id),
                language_hidden: resume.languages.hides(lang, &section.id),
                entries: entry_rows(section, open, lang, &resume.languages),
            })
            .collect(),
        versions: resume
            .versions
            .iter()
            .map(|v| VersionRow {
                id: v.id.clone(),
                name: v.name.clone(),
                score: scores
                    .iter()
                    .find(|(id, _)| id == &v.id)
                    .map_or(0, |(_, score)| *score),
                open: &v.id == version,
            })
            .collect(),
    }
}

/// The "What's included" tree of `version`.
pub(crate) fn included_tree(resume: &Resume, version: &NodeId, lang: &LangTag) -> IncludedTree {
    let primary = &resume.languages.primary;
    let fallback = Version::new(version.clone(), "");
    let open = resume.version(version).unwrap_or(&fallback);
    let ticked = |id: &NodeId| !open.excluded.contains(id);
    let node = |id: &NodeId, kind, label: String, parent_shown: bool, children| {
        let own = ticked(id);
        IncludedNode {
            id: id.clone(),
            kind,
            label,
            ticked: own,
            shown: own && parent_shown,
            children,
        }
    };
    let text = |id: &NodeId, field, shared: &Text| {
        shown_text(
            open,
            &FieldRef::new(id.clone(), field),
            Some(shared),
            lang,
            primary,
        )
        .unwrap_or_default()
        .to_owned()
    };
    let sections: Vec<IncludedNode> = resume
        .sections
        .iter()
        .map(|section| {
            let shown = ticked(&section.id);
            let children = match &section.body {
                SectionBody::Entries(entries) => entries
                    .iter()
                    .map(|entry| {
                        let label = [
                            text(&entry.id, FieldKind::Organization, &entry.organization),
                            text(&entry.id, FieldKind::Title, &entry.title),
                        ]
                        .into_iter()
                        .find(|s| !s.is_empty())
                        .unwrap_or_default();
                        let entry_shown = shown && ticked(&entry.id);
                        let bullets = entry
                            .bullets
                            .iter()
                            .map(|b| {
                                let label = text(&b.id, FieldKind::Bullet, &b.text);
                                node(&b.id, NodeKind::Bullet, label, entry_shown, Vec::new())
                            })
                            .collect();
                        node(&entry.id, NodeKind::Entry, label, shown, bullets)
                    })
                    .collect(),
                SectionBody::SkillGroups(groups) => groups
                    .iter()
                    .map(|g| {
                        let label = text(&g.id, FieldKind::GroupLabel, &g.label);
                        node(&g.id, NodeKind::SkillGroup, label, shown, Vec::new())
                    })
                    .collect(),
                _ => Vec::new(),
            };
            let label = section_label(section, open, lang, primary);
            node(&section.id, NodeKind::Section, label, true, children)
        })
        .collect();
    let (mut shown, mut total) = (0, 0);
    let mut stack: Vec<&IncludedNode> = sections.iter().collect();
    while let Some(node) = stack.pop() {
        total += 1;
        shown += usize::from(node.shown);
        stack.extend(&node.children);
    }
    IncludedTree {
        version_name: open.name.clone(),
        shown,
        total,
        sections,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scores_fall_into_good_fair_and_poor() {
        assert_eq!(ScoreBand::of(80), ScoreBand::Good);
        assert_eq!(ScoreBand::of(79), ScoreBand::Fair);
        assert_eq!(ScoreBand::of(60), ScoreBand::Fair);
        assert_eq!(ScoreBand::of(59), ScoreBand::Poor);
    }
}
