//! A rough count of what differs between two copies of a resume, for the conflict dialog
//! ("Edited 12:43 · 1 change").

use std::collections::{BTreeMap, BTreeSet};

use rg_model::{Contact, NodeId, NodeKind, Resume, SectionBody};

/// How many things differ: texts, nodes present in one copy only, dates and links of entries,
/// contact values, section settings, versions, the photo and the title. Order is not counted.
pub(crate) fn count_differences(a: &Resume, b: &Resume) -> usize {
    let mut count = usize::from(a.name != b.name) + usize::from(a.header.photo != b.header.photo);
    count += usize::from(a.languages != b.languages);

    let texts = |r: &Resume| -> BTreeMap<_, _> {
        r.texts()
            .into_iter()
            .map(|(field, text)| (field, text.clone()))
            .collect()
    };
    let (ta, tb) = (texts(a), texts(b));
    let fields: BTreeSet<_> = ta.keys().chain(tb.keys()).collect();
    count += fields.iter().filter(|f| ta.get(**f) != tb.get(**f)).count();

    let ids = |r: &Resume| -> BTreeSet<_> { r.nodes().into_iter().map(|(id, _)| id).collect() };
    let (ia, ib) = (ids(a), ids(b));
    count += ia.symmetric_difference(&ib).count();

    count += non_text_contacts(a)
        .iter()
        .filter(|(id, contact)| non_text_contacts(b).get(*id) != Some(contact))
        .count();
    count += entry_facts(a)
        .iter()
        .filter(|(id, facts)| entry_facts(b).get(*id).is_some_and(|other| other != *facts))
        .count();
    count += a
        .versions
        .iter()
        .filter(|v| b.version(&v.id).is_some_and(|other| other != *v))
        .count();
    count
}

/// What differs between the current copy of a resume and another one, counted by what the user
/// sees: "2 bullets, 1 skill". A node counts once however many of its texts differ.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DiffSummary {
    /// Bullets added, removed or reworded.
    pub bullets: usize,
    /// Entries (jobs, schools, projects) added, removed or changed in their own texts, dates or
    /// link.
    pub entries: usize,
    /// Skills and skill groups added, removed or renamed.
    pub skills: usize,
    /// Sections added, removed or retitled.
    pub sections: usize,
    /// Other texts: the name, the headline, contacts, keywords, languages and list items, and
    /// the title of the resume.
    pub texts: usize,
    /// Versions added, removed or changed.
    pub versions: usize,
    /// Languages added or removed.
    pub languages: usize,
}

impl DiffSummary {
    /// Whether the two copies have the same content.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// Counts what differs between `current` and `other`; see [`DiffSummary`].
pub(crate) fn summarize(current: &Resume, other: &Resume) -> DiffSummary {
    let mut kinds: BTreeMap<NodeId, NodeKind> = BTreeMap::new();
    kinds.extend(current.nodes());
    kinds.extend(other.nodes());
    let ids = |resume: &Resume| -> BTreeSet<NodeId> {
        resume.nodes().into_iter().map(|(id, _)| id).collect()
    };
    let (ids_current, ids_other) = (ids(current), ids(other));

    let mut changed: BTreeSet<NodeId> = ids_current
        .symmetric_difference(&ids_other)
        .cloned()
        .collect();

    let texts = |resume: &Resume| -> BTreeMap<_, _> {
        resume
            .texts()
            .into_iter()
            .map(|(field, text)| (field, text.clone()))
            .collect()
    };
    let (texts_current, texts_other) = (texts(current), texts(other));
    changed.extend(
        texts_current
            .keys()
            .chain(texts_other.keys())
            .filter(|field| texts_current.get(*field) != texts_other.get(*field))
            .map(|field| field.node.clone()),
    );
    let (contacts_current, contacts_other) = (non_text_contacts(current), non_text_contacts(other));
    changed.extend(
        contacts_current
            .iter()
            .filter(|(id, contact)| contacts_other.get(*id) != Some(contact))
            .map(|(id, _)| id.clone()),
    );
    let (facts_current, facts_other) = (entry_facts(current), entry_facts(other));
    changed.extend(
        facts_current
            .iter()
            .filter(|(id, facts)| facts_other.get(*id).is_some_and(|other| other != *facts))
            .map(|(id, _)| id.clone()),
    );
    if current.name != other.name || current.header.photo != other.header.photo {
        changed.insert(current.id.clone());
    }

    let mut summary = DiffSummary::default();
    for id in &changed {
        match kinds.get(id) {
            Some(NodeKind::Bullet) => summary.bullets += 1,
            Some(NodeKind::Entry) => summary.entries += 1,
            Some(NodeKind::Skill | NodeKind::SkillGroup) => summary.skills += 1,
            Some(NodeKind::Section) => summary.sections += 1,
            Some(NodeKind::Version) => {}
            _ => summary.texts += 1,
        }
    }
    summary.versions = current
        .versions
        .iter()
        .filter(|v| other.version(&v.id).is_none_or(|same| same != *v))
        .count()
        + other
            .versions
            .iter()
            .filter(|v| current.version(&v.id).is_none())
            .count();
    let languages = |resume: &Resume| -> BTreeSet<_> { resume.languages.all().cloned().collect() };
    summary.languages = languages(current)
        .symmetric_difference(&languages(other))
        .count();
    summary
}

fn non_text_contacts(resume: &Resume) -> BTreeMap<rg_model::NodeId, &Contact> {
    resume
        .contacts
        .iter()
        .filter(|c| !matches!(c, Contact::Location { .. }))
        .map(|c| (c.id().clone(), c))
        .collect()
}

type EntryFacts = (rg_model::DateRange, Option<String>);

fn entry_facts(resume: &Resume) -> BTreeMap<rg_model::NodeId, EntryFacts> {
    resume
        .sections
        .iter()
        .filter_map(|s| match &s.body {
            SectionBody::Entries(entries) => Some(entries),
            _ => None,
        })
        .flatten()
        .map(|e| (e.id.clone(), (e.dates, e.link.clone())))
        .collect()
}

#[cfg(test)]
mod tests {
    use rg_model::fixtures::alex_morgan;
    use rg_model::{NodeValue, Op, apply};

    use super::*;

    #[test]
    fn identical_copies_differ_by_nothing_and_each_edit_counts_once() {
        let a = alex_morgan();
        let mut b = alex_morgan();
        assert_eq!(count_differences(&a, &b), 0);
        let contact = b.contacts[1].id().clone();
        apply(
            &mut b,
            Op::SetValue {
                node: contact,
                value: NodeValue::EmailAddress("new@example.com".into()),
            },
        )
        .unwrap();
        let id = b.id.clone();
        apply(
            &mut b,
            Op::SetValue {
                node: id,
                value: NodeValue::ResumeName("Other".into()),
            },
        )
        .unwrap();
        assert_eq!(count_differences(&a, &b), 2);
        assert_eq!(count_differences(&b, &a), 2);
    }

    #[test]
    fn a_summary_counts_each_changed_node_once_under_its_kind() {
        let current = alex_morgan();
        assert!(summarize(&current, &current).is_empty());

        let mut other = alex_morgan();
        let bullets: Vec<NodeId> = other
            .nodes()
            .into_iter()
            .filter(|(_, kind)| *kind == NodeKind::Bullet)
            .map(|(id, _)| id)
            .take(2)
            .collect();
        for bullet in &bullets {
            apply(
                &mut other,
                Op::Remove {
                    node: bullet.clone(),
                },
            )
            .unwrap();
        }
        let skill = other
            .nodes()
            .into_iter()
            .find(|(_, kind)| *kind == NodeKind::Skill)
            .map(|(id, _)| id)
            .unwrap();
        apply(&mut other, Op::Remove { node: skill }).unwrap();

        let summary = summarize(&current, &other);
        assert_eq!((summary.bullets, summary.skills), (2, 1));
        assert_eq!(
            (summary.entries, summary.sections, summary.versions),
            (0, 0, 0)
        );
        assert_eq!(
            summarize(&other, &current),
            summary,
            "the count is symmetric"
        );
    }

    #[test]
    fn a_renamed_resume_counts_as_a_text_and_a_removed_language_as_a_language() {
        let current = alex_morgan();
        let mut renamed = alex_morgan();
        let id = renamed.id.clone();
        apply(
            &mut renamed,
            Op::SetValue {
                node: id,
                value: NodeValue::ResumeName("Other".into()),
            },
        )
        .unwrap();
        let summary = summarize(&current, &renamed);
        assert_eq!(
            (summary.texts, summary.languages, summary.bullets),
            (1, 0, 0)
        );

        let mut fewer = alex_morgan();
        let language = fewer.languages.others[0].clone();
        apply(&mut fewer, Op::RemoveLanguage { lang: language }).unwrap();
        assert_eq!(summarize(&current, &fewer).languages, 1);
    }
}
