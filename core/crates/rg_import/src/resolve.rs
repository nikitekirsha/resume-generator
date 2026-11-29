//! Applying a resolution to a draft's resume through ops.

use rg_model::{
    IdSource, LangTag, NodeData, NodeValue, Op, ParentRef, Resume, Section, SectionBody,
    SectionKind, SectionSettings, Skill, SkillGroup, Text, TextScope, apply,
};

use crate::draft::{Resolution, ResolveError, SkillGrouping};

fn text(lang: &LangTag, value: &str) -> Text {
    if value.is_empty() {
        Text::new()
    } else {
        Text::of(lang, value)
    }
}

pub(crate) fn skill_group(
    lang: &LangTag,
    grouping: &SkillGrouping,
    ids: &mut impl IdSource,
) -> SkillGroup {
    SkillGroup {
        id: ids.next_id(),
        label: text(lang, &grouping.label),
        skills: grouping
            .skills
            .iter()
            .map(|name| Skill {
                id: ids.next_id(),
                name: text(lang, name),
            })
            .collect(),
    }
}

pub(crate) fn apply_resolution(
    resume: &mut Resume,
    notes: &mut Vec<String>,
    resolution: Resolution,
    ids: &mut impl IdSource,
) -> Result<(), ResolveError> {
    let lang = resume.languages.primary.clone();
    match resolution {
        Resolution::Dismiss => Ok(()),
        Resolution::SetDates { entry, dates } => {
            apply(
                resume,
                Op::SetValue {
                    node: entry,
                    value: NodeValue::Dates(dates),
                },
            )?;
            Ok(())
        }
        Resolution::SetText { field, value } => {
            apply(
                resume,
                Op::SetText {
                    field,
                    lang,
                    scope: TextScope::Shared,
                    value: (!value.is_empty()).then_some(value),
                },
            )?;
            Ok(())
        }
        Resolution::GroupSkills { group, groups } => {
            let (section, index) = resume
                .sections
                .iter()
                .find_map(|s| match &s.body {
                    SectionBody::SkillGroups(existing) => existing
                        .iter()
                        .position(|g| g.id == group)
                        .map(|i| (s.id.clone(), i)),
                    _ => None,
                })
                .ok_or(rg_model::OpError::UnknownNode(group.clone()))?;
            let mut ops = vec![Op::Remove { node: group }];
            for (offset, grouping) in groups.iter().enumerate() {
                ops.push(Op::Insert {
                    parent: ParentRef::SectionBody {
                        section: section.clone(),
                    },
                    index: index + offset,
                    node: NodeData::SkillGroup(skill_group(&lang, grouping, ids)),
                });
            }
            apply(resume, Op::Sequence { ops })?;
            Ok(())
        }
        Resolution::KeepAsSection { note, title } => {
            let position = notes
                .iter()
                .position(|n| *n == note)
                .ok_or(ResolveError::UnknownNote)?;
            let section = Section {
                id: ids.next_id(),
                kind: SectionKind::TextBlock,
                title: (!title.is_empty()).then(|| Text::of(&lang, &title)),
                settings: SectionSettings::default(),
                body: SectionBody::Prose(text(&lang, &note)),
            };
            apply(
                resume,
                Op::Insert {
                    parent: ParentRef::Sections,
                    index: resume.sections.len(),
                    node: NodeData::Section(section),
                },
            )?;
            notes.remove(position);
            Ok(())
        }
    }
}
