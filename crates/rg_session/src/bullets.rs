//! Intents on bullets: the keys of the page editor (Return, paste, move) as undo steps.

use rg_i18n::tr;
use rg_model::{
    FieldKind, FieldRef, NodeId, NodeKind, Op, ParentRef, Resume, SectionBody, StyledText,
};

use crate::edit::{Context, Edit, Prepared, insert, set_text};
use crate::error::{Result, SessionError};
use crate::intent::{BulletPlacement, NewContent, TextTarget};
use crate::tree::place_of;

/// The entry that holds `bullet` and the bullet's position in it.
fn locate(cx: &Context<'_>, bullet: &NodeId) -> Result<(NodeId, usize)> {
    let place = place_of(cx.resume, bullet)
        .filter(|place| place.kind == NodeKind::Bullet)
        .ok_or_else(|| SessionError::NotApplicable(format!("{bullet} is not a bullet")))?;
    match place.parent {
        ParentRef::EntryBullets { entry } => Ok((entry, place.index)),
        _ => Err(SessionError::NotApplicable(format!(
            "{bullet} is not a bullet"
        ))),
    }
}

/// The ids of the bullets or other nodes in the list `parent`, when it is a list of bullets.
pub(crate) fn sibling_ids(resume: &Resume, parent: &ParentRef) -> Option<Vec<NodeId>> {
    let ParentRef::EntryBullets { entry } = parent else {
        return None;
    };
    resume
        .sections
        .iter()
        .filter_map(|section| match &section.body {
            SectionBody::Entries(entries) => Some(entries),
            _ => None,
        })
        .flatten()
        .find(|candidate| &candidate.id == entry)
        .map(|entry| entry.bullets.iter().map(|b| b.id.clone()).collect())
}

/// The bullets next to `bullet` that the open version does not show.
pub(crate) fn hidden_siblings(cx: &Context<'_>, bullet: &NodeId) -> Vec<NodeId> {
    let Some(version) = cx.resume.version(cx.version) else {
        return Vec::new();
    };
    place_of(cx.resume, bullet)
        .and_then(|place| sibling_ids(cx.resume, &place.parent))
        .unwrap_or_default()
        .into_iter()
        .filter(|id| id != bullet && version.excluded.contains(id))
        .collect()
}

pub(crate) fn insert_next_to(
    cx: &mut Context<'_>,
    anchor: &NodeId,
    placement: BulletPlacement,
    text: StyledText,
) -> Result<Prepared> {
    let (entry, index) = locate(cx, anchor)?;
    let index = match placement {
        BulletPlacement::Before => index,
        BulletPlacement::After => index + 1,
    };
    insert(
        cx,
        NewContent::Bullets {
            entry,
            texts: vec![text],
        },
        Some(index),
    )
}

pub(crate) fn split(
    cx: &mut Context<'_>,
    bullet: &NodeId,
    before: StyledText,
    after: StyledText,
    target: TextTarget,
) -> Result<Prepared> {
    let (entry, index) = locate(cx, bullet)?;
    let mut built = text_ops(cx, bullet, before, target);
    built.append(insert_ops(cx, entry, index + 1, vec![after])?);
    Ok(built.step(&tr("New bullet")))
}

pub(crate) fn paste(
    cx: &mut Context<'_>,
    bullet: &NodeId,
    before: StyledText,
    pasted: &str,
    after: &StyledText,
    target: TextTarget,
) -> Result<Prepared> {
    let (entry, index) = locate(cx, bullet)?;
    let mut lines = split_lines(pasted).into_iter().map(StyledText::from);
    let mut first = before;
    if let Some(line) = lines.next() {
        first.append(&line);
    }
    let mut texts: Vec<StyledText> = lines.collect();
    texts.last_mut().unwrap_or(&mut first).append(after);
    let mut built = text_ops(cx, bullet, first, target);
    let label = if texts.is_empty() {
        tr("Paste")
    } else {
        tr("Paste lines")
    };
    if !texts.is_empty() {
        built.append(insert_ops(cx, entry, index + 1, texts)?);
    }
    Ok(built.step(&label))
}

/// The ops and created ids of a step under construction.
#[derive(Default)]
struct Built {
    ops: Vec<Op>,
    created: Vec<NodeId>,
}

impl Built {
    fn append(&mut self, other: Built) {
        self.ops.extend(other.ops);
        self.created.extend(other.created);
    }

    fn step(self, label: &str) -> Prepared {
        if self.ops.is_empty() {
            return Prepared::unchanged();
        }
        Prepared::of(Edit::new(label, self.ops).creating(self.created))
    }
}

fn text_ops(cx: &Context<'_>, bullet: &NodeId, value: StyledText, target: TextTarget) -> Built {
    let field = FieldRef::new(bullet.clone(), FieldKind::Bullet);
    Built {
        ops: set_text(cx, field, value, target)
            .edit
            .map_or_default(|edit| edit.ops),
        created: Vec::new(),
    }
}

fn insert_ops(
    cx: &mut Context<'_>,
    entry: NodeId,
    index: usize,
    texts: Vec<StyledText>,
) -> Result<Built> {
    let prepared = insert(cx, NewContent::Bullets { entry, texts }, Some(index))?;
    Ok(prepared.edit.map_or_else(Built::default, |edit| Built {
        ops: edit.ops,
        created: edit.created,
    }))
}

/// Whether pasting `pasted` into a bullet makes more bullets: it holds more than one line with
/// text. A single line is typed into the bullet as it is.
pub fn pastes_as_bullets(pasted: &str) -> bool {
    split_lines(pasted).len() > 1
}

/// The lines of pasted text as bullets: line endings unified, markers such as "•", "-" or "1."
/// removed, blank lines dropped.
fn split_lines(pasted: &str) -> Vec<String> {
    pasted
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .split('\n')
        .map(|line| strip_marker(line.trim()).trim().to_owned())
        .filter(|line| !line.is_empty())
        .collect()
}

fn strip_marker(line: &str) -> &str {
    let mut chars = line.chars();
    if let Some(first) = chars.next()
        && matches!(first, '•' | '▪' | '◦' | '·' | '-' | '–' | '—' | '*')
        && chars.as_str().starts_with(char::is_whitespace)
    {
        return chars.as_str();
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    if (1..=3).contains(&digits)
        && let Some(rest) = line[digits..]
            .strip_prefix('.')
            .or_else(|| line[digits..].strip_prefix(')'))
        && rest.starts_with(char::is_whitespace)
    {
        return rest;
    }
    line
}

#[cfg(test)]
mod tests {
    use super::{pastes_as_bullets, split_lines};

    #[test]
    fn pasted_lines_lose_their_markers_and_blank_lines() {
        assert_eq!(
            split_lines("• Built a pipeline\r\n\r\n- Cut costs\n2. Led a team\nPlain"),
            vec!["Built a pipeline", "Cut costs", "Led a team", "Plain"]
        );
    }

    #[test]
    fn only_text_of_several_lines_is_pasted_as_bullets() {
        assert!(pastes_as_bullets("Built a pipeline\nCut costs"));
        assert!(!pastes_as_bullets("Built a pipeline\n\n"));
        assert!(!pastes_as_bullets("- Cut costs"));
    }

    #[test]
    fn a_hyphen_inside_a_word_is_not_a_marker() {
        assert_eq!(
            split_lines("-1 is not a bullet"),
            vec!["-1 is not a bullet"]
        );
        assert_eq!(split_lines("2024 was good"), vec!["2024 was good"]);
    }
}
