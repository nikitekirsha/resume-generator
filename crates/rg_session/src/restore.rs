//! Restoring an earlier state as ordinary ops, so a restore is one undo step.

use rg_model::{
    FieldKind, FieldRef, LangTag, NodeData, NodeId, NodeValue, Op, ParentRef, Resume, TextScope,
};

/// The ops that turn the content of `current` into the content of `target`: remove every
/// version, contact and section, align the languages, set the header, the photo and the name,
/// then insert the target's contacts, sections and versions. Creation and modification times
/// and the kept original are not content and stay as they are.
///
/// Both documents must be valid; the ops then apply in order and every inverse is the model's
/// own, so undo restores `current` exactly.
pub(crate) fn replace_content(current: &Resume, target: &Resume) -> Vec<Op> {
    let mut ops = Vec::new();
    ops.extend(current.versions.iter().map(|v| Op::RemoveVersion {
        version: v.id.clone(),
    }));
    ops.extend(current.contacts.iter().map(|c| Op::Remove {
        node: c.id().clone(),
    }));
    ops.extend(
        current
            .sections
            .iter()
            .map(|s| Op::Remove { node: s.id.clone() }),
    );

    align_languages(current, target, &mut ops);

    for (field, shared) in [
        (FieldKind::Name, &target.header.name),
        (FieldKind::Headline, &target.header.headline),
    ] {
        let existing = match field {
            FieldKind::Name => &current.header.name,
            _ => &current.header.headline,
        };
        for lang in target.languages.all() {
            let wanted = shared.get_raw(lang).map(str::to_owned);
            // Only the target's main language keeps its header text through the alignment.
            let present = (lang == &target.languages.primary)
                .then(|| existing.get_raw(lang).map(str::to_owned))
                .flatten();
            if wanted != present {
                ops.push(set_header_text(field, lang, wanted));
            }
        }
    }
    if current.header.photo != target.header.photo {
        ops.push(Op::SetValue {
            node: NodeId::header(),
            value: NodeValue::Photo(target.header.photo.clone()),
        });
    }
    if current.name != target.name {
        ops.push(Op::SetValue {
            node: current.id.clone(),
            value: NodeValue::ResumeName(target.name.clone()),
        });
    }
    ops.extend(
        target
            .contacts
            .iter()
            .enumerate()
            .map(|(index, c)| Op::Insert {
                parent: ParentRef::Contacts,
                index,
                node: NodeData::Contact(c.clone()),
            }),
    );
    ops.extend(
        target
            .sections
            .iter()
            .enumerate()
            .map(|(index, s)| Op::Insert {
                parent: ParentRef::Sections,
                index,
                node: NodeData::Section(s.clone()),
            }),
    );
    ops.extend(
        target
            .versions
            .iter()
            .enumerate()
            .map(|(index, v)| Op::CreateVersion {
                version: v.clone(),
                index,
            }),
    );
    ops
}

/// Makes the languages of `current` those of `target`. Languages other than the target's primary
/// are removed and added again, which drops their texts; the header texts are set afterwards.
fn align_languages(current: &Resume, target: &Resume, ops: &mut Vec<Op>) {
    let wanted_primary = &target.languages.primary;
    let mut languages = current.languages.clone();
    if &languages.primary != wanted_primary {
        if !languages.contains(wanted_primary) {
            ops.push(Op::AddLanguage {
                lang: wanted_primary.clone(),
                index: None,
            });
            languages.others.push(wanted_primary.clone());
        }
        ops.push(Op::SetPrimaryLanguage {
            lang: wanted_primary.clone(),
        });
        if let Some(slot) = languages.others.iter_mut().find(|l| *l == wanted_primary) {
            *slot = std::mem::replace(&mut languages.primary, wanted_primary.clone());
        }
    }
    ops.extend(
        languages
            .others
            .iter()
            .map(|lang| Op::RemoveLanguage { lang: lang.clone() }),
    );
    ops.extend(target.languages.others.iter().map(|lang| Op::AddLanguage {
        lang: lang.clone(),
        index: None,
    }));
    let exported_now: std::collections::BTreeSet<LangTag> = current
        .languages
        .exported
        .iter()
        .filter(|lang| *lang == wanted_primary)
        .cloned()
        .collect();
    if exported_now != target.languages.exported {
        ops.push(Op::SetValue {
            node: current.id.clone(),
            value: NodeValue::ExportedLanguages(target.languages.exported.clone()),
        });
    }
}

fn set_header_text(field: FieldKind, lang: &LangTag, value: Option<String>) -> Op {
    Op::SetText {
        field: FieldRef::new(NodeId::header(), field),
        lang: lang.clone(),
        scope: TextScope::Shared,
        value,
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;
    use rg_model::fixtures::alex_morgan;
    use rg_model::{apply_all, validate};

    use super::*;

    /// The content of a resume, without the fields a restore leaves alone.
    fn content(resume: &Resume) -> Resume {
        let mut copy = resume.clone();
        copy.created = alex_morgan().created;
        copy.modified = alex_morgan().modified;
        copy.source = None;
        copy
    }

    fn lang(tag: &str) -> LangTag {
        tag.parse().unwrap()
    }

    #[test]
    fn replacing_content_turns_one_document_into_the_other_and_the_inverse_undoes_it() {
        let target = alex_morgan();
        let mut current = alex_morgan();
        let ops = vec![
            Op::SetPrimaryLanguage { lang: lang("de") },
            Op::AddLanguage {
                lang: lang("fr"),
                index: None,
            },
            Op::Remove {
                node: current.sections[0].id.clone(),
            },
            Op::Remove {
                node: current.contacts[1].id().clone(),
            },
            Op::RemoveVersion {
                version: current.versions[2].id.clone(),
            },
            Op::SetValue {
                node: current.id.clone(),
                value: NodeValue::ResumeName("Other".into()),
            },
        ];
        apply_all(&mut current, ops).unwrap();
        let before = current.clone();
        let ops = replace_content(&current, &target);
        let undo = apply_all(&mut current, ops).unwrap();
        assert_eq!(content(&current), content(&target));
        assert_eq!(validate(&current), vec![]);
        apply_all(&mut current, undo).unwrap();
        assert_eq!(current, before);
    }

    #[test]
    fn replacing_a_document_with_itself_leaves_it_equal() {
        let target = alex_morgan();
        let mut current = alex_morgan();
        let ops = replace_content(&current, &target);
        apply_all(&mut current, ops).unwrap();
        assert_eq!(current, target);
    }
}
