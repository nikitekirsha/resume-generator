//! A rough count of what differs between two copies of a resume, for the conflict dialog
//! ("Edited 12:43 · 1 change").

use std::collections::{BTreeMap, BTreeSet};

use rg_model::{Contact, Resume, SectionBody};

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
}
