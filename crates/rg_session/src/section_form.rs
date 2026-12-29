//! A free section as a text, a bulleted list or a list in a row. Turning a text into a list
//! makes each of its lines an item, and a list into a text makes each item a line, in every
//! language and in every version's own text, as one undo step.

use std::collections::BTreeMap;

use rg_i18n::tr;
use rg_model::{
    FieldKind, FieldRef, Item, ItemsDisplay, LangTag, NodeData, NodeId, NodeValue, Op, ParentRef,
    Resume, Section, SectionBody, SectionKind, StyledText, Text, TextScope, TextStyle,
};

use crate::edit::{Context, Edit, Prepared};
use crate::error::{Result, SessionError};

/// How a free section shows: as a text, or as a list of items under each other or in a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectionForm {
    /// A text with line breaks.
    Text,
    /// Items as bullets, one under the other.
    BulletedList,
    /// Items in one line.
    ListInRow,
}

impl SectionForm {
    /// The form of `section`; `None` for a section that is not a free text or list.
    pub fn of(section: &Section) -> Option<Self> {
        match section.kind {
            SectionKind::TextBlock => Some(Self::Text),
            SectionKind::ItemList => Some(match section.settings.items {
                ItemsDisplay::AsBullets => Self::BulletedList,
                ItemsDisplay::InRow => Self::ListInRow,
            }),
            _ => None,
        }
    }

    fn display(self) -> Option<ItemsDisplay> {
        match self {
            Self::Text => None,
            Self::BulletedList => Some(ItemsDisplay::AsBullets),
            Self::ListInRow => Some(ItemsDisplay::InRow),
        }
    }
}

/// Gives the free section `section` the form `form`. Between the two lists only the display
/// changes; between a text and a list the section is replaced by one of the other kind at the
/// same place, with its title, its settings and what each version hides or rewrites.
pub(crate) fn set_form(
    cx: &mut Context<'_>,
    section: &NodeId,
    form: SectionForm,
) -> Result<Prepared> {
    let resume = cx.resume;
    let (index, old) = resume
        .sections
        .iter()
        .enumerate()
        .find(|(_, s)| &s.id == section)
        .ok_or_else(|| SessionError::UnknownNode(section.clone()))?;
    let current = SectionForm::of(old).ok_or_else(|| {
        SessionError::NotApplicable("only a text or a list section changes its form".to_owned())
    })?;
    if current == form {
        return Ok(Prepared::unchanged());
    }
    let label = tr("Change section form");
    let (Some(_), Some(display)) = (current.display(), form.display()) else {
        return Ok(Prepared::of(
            replace(cx, index, old, form)?.into_edit(label),
        ));
    };
    Ok(Prepared::of(Edit::new(
        label,
        vec![Op::SetValue {
            node: section.clone(),
            value: NodeValue::ItemsDisplay(display),
        }],
    )))
}

/// The ops of a replaced section and the section that takes its place.
struct Replacement {
    ops: Vec<Op>,
    created: NodeId,
}

impl Replacement {
    fn into_edit(self, label: std::borrow::Cow<'static, str>) -> Edit {
        Edit::new(label, self.ops).creating(vec![self.created])
    }
}

fn replace(
    cx: &mut Context<'_>,
    index: usize,
    old: &Section,
    form: SectionForm,
) -> Result<Replacement> {
    let resume = cx.resume;
    let id = cx.ids.next_id();
    let mut settings = old.settings.clone();
    let (kind, body, own_texts) = match (&old.body, form.display()) {
        (SectionBody::Prose(text), Some(display)) => {
            settings.items = display;
            let (items, own) = lines_to_items(cx, resume, &old.id, text);
            (SectionKind::ItemList, SectionBody::Items(items), own)
        }
        (SectionBody::Items(items), None) => {
            let (text, own) = items_to_lines(resume, &id, items);
            (SectionKind::TextBlock, SectionBody::Prose(text), own)
        }
        _ => {
            return Err(SessionError::NotApplicable(
                "the section does not hold what its form says".to_owned(),
            ));
        }
    };
    let new = Section {
        id: id.clone(),
        kind,
        title: old.title.clone(),
        settings,
        body,
    };
    let mut ops = vec![
        Op::Insert {
            parent: ParentRef::Sections,
            index,
            node: NodeData::Section(new),
        },
        Op::Remove {
            node: old.id.clone(),
        },
    ];
    let title = FieldRef::new(old.id.clone(), FieldKind::SectionTitle);
    for version in &resume.versions {
        if version.excluded.contains(&old.id) {
            ops.push(Op::SetIncluded {
                version: version.id.clone(),
                node: id.clone(),
                included: false,
            });
        }
        if let Some(text) = version.overrides.get(&title) {
            let field = FieldRef::new(id.clone(), FieldKind::SectionTitle);
            ops.extend(own_text_ops(&version.id, &field, text));
        }
    }
    for (version, field, text) in own_texts {
        ops.extend(own_text_ops(&version, &field, &text));
    }
    for (lang, hidden) in &resume.languages.hidden {
        if hidden.contains(&old.id) {
            ops.push(Op::SetShownInLanguage {
                lang: lang.clone(),
                node: id.clone(),
                shown: false,
            });
        }
    }
    Ok(Replacement { ops, created: id })
}

/// The ops that give `field` the own text `text` in `version`, language by language.
fn own_text_ops(version: &NodeId, field: &FieldRef, text: &Text) -> Vec<Op> {
    text.iter()
        .map(|(lang, value)| Op::SetText {
            field: field.clone(),
            lang: lang.clone(),
            scope: TextScope::Version(version.clone()),
            value: Some(value.clone()),
        })
        .collect()
}

/// The lines of a text that hold something, without a bullet sign typed before them.
fn lines_of(text: &StyledText) -> Vec<StyledText> {
    let mut start = 0;
    text.split_inclusive('\n')
        .filter_map(|line| {
            let range = start..start + line.len();
            start = range.end;
            let line = text.slice(range)?.trimmed();
            let sign = line
                .strip_prefix(['•', '-', '*', '–'])
                .map_or(0, |rest| line.len() - rest.len());
            Some(line.slice(sign..line.len())?.trimmed())
        })
        .filter(|line| !line.is_empty())
        .collect()
}

/// Splits each language of `text` into lines: `lines[i]` holds line `i` in every language
/// that has one.
fn split(text: &Text) -> Vec<Text> {
    let mut lines: Vec<Text> = Vec::new();
    for (lang, value) in text.iter() {
        for (index, line) in lines_of(value).into_iter().enumerate() {
            if lines.len() <= index {
                lines.resize_with(index + 1, Text::new);
            }
            lines[index].set(lang.clone(), line);
        }
    }
    lines
}

/// Version texts that a replacement carries over: the version, the new field and its own text.
type OwnTexts = Vec<(NodeId, FieldRef, Text)>;

/// One item per line of the text of section `old`, and the lines of each version's own text
/// for the items. A text without lines gives one empty item to type in.
fn lines_to_items(
    cx: &mut Context<'_>,
    resume: &Resume,
    old: &NodeId,
    text: &Text,
) -> (Vec<Item>, OwnTexts) {
    let mut lines = split(text);
    let prose = FieldRef::new(old.clone(), FieldKind::Prose);
    let own: Vec<(NodeId, Vec<Text>)> = resume
        .versions
        .iter()
        .filter_map(|v| {
            v.overrides
                .get(&prose)
                .map(|text| (v.id.clone(), split(text)))
        })
        .collect();
    let count = own
        .iter()
        .map(|(_, lines)| lines.len())
        .chain([lines.len(), 1])
        .max()
        .unwrap_or(1);
    lines.resize_with(count, Text::new);
    let items: Vec<Item> = lines
        .into_iter()
        .map(|text| Item {
            id: cx.ids.next_id(),
            text,
        })
        .collect();
    let own_texts = own
        .into_iter()
        .flat_map(|(version, lines)| {
            lines
                .into_iter()
                .zip(&items)
                .filter(|(text, _)| !text.is_empty())
                .map(move |(text, item)| {
                    let field = FieldRef::new(item.id.clone(), FieldKind::Item);
                    (version.clone(), field, text)
                })
                .collect::<Vec<_>>()
        })
        .collect();
    (items, own_texts)
}

/// The items joined into lines, language by language, for the text of the new section `new`,
/// and the own text of each version that rewrites an item.
fn items_to_lines(resume: &Resume, new: &NodeId, items: &[Item]) -> (Text, OwnTexts) {
    let joined = |texts: Vec<&Text>| -> Text {
        let mut joined: BTreeMap<LangTag, StyledText> = BTreeMap::new();
        for text in texts {
            for (lang, value) in text.iter() {
                let line = value.trimmed();
                if line.is_empty() {
                    continue;
                }
                let lines = joined.entry(lang.clone()).or_default();
                if !lines.is_empty() {
                    lines.push("\n", TextStyle::PLAIN);
                }
                lines.append(&line);
            }
        }
        let mut text = Text::new();
        for (lang, lines) in joined {
            text.set(lang, lines);
        }
        text
    };
    let shared = joined(items.iter().map(|item| &item.text).collect());
    let prose = FieldRef::new(new.clone(), FieldKind::Prose);
    let own = resume
        .versions
        .iter()
        .filter_map(|version| {
            let rewritten: Vec<Option<&Text>> = items
                .iter()
                .map(|item| {
                    let field = FieldRef::new(item.id.clone(), FieldKind::Item);
                    version.overrides.get(&field)
                })
                .collect();
            if rewritten.iter().all(Option::is_none) {
                return None;
            }
            let texts = items
                .iter()
                .zip(rewritten)
                .map(|(item, own)| own.unwrap_or(&item.text))
                .collect();
            Some((version.id.clone(), prose.clone(), joined(texts)))
        })
        .collect();
    (shared, own)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lines_of_a_text_lose_their_bullet_signs_and_blank_lines() {
        assert_eq!(
            lines_of(&"• Chess\n\n- Hiking \n  Rowing".into()),
            ["Chess", "Hiking", "Rowing"]
        );
    }
}
