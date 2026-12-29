//! What the page editor needs to know about the field it edits, and what its keys for bullets
//! do: Return and Backspace on an empty bullet.

use std::ops::Range;

use rg_check::Target;
use rg_model::resolve::{ResolvedBody, ResolvedResume, ResolvedText};
use rg_model::{
    FieldKind, FieldRef, ItemsDisplay, NodeId, NodeKind, SectionBody, StyledText, resolve,
};
use rg_scene::SourceTarget;
use rg_scene::hit::runs_of;

use crate::error::{Result, SessionError};
use crate::intent::{BulletPlacement, Intent, TextTarget};
use crate::session::Session;
use crate::tree::is_within;

/// Where the caret goes in a bullet the editor moves to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BulletEnd {
    /// Before its first character.
    Start,
    /// After its last character.
    End,
}

/// A field as the page shows it, with what editing it means.
// The flags are forwarded one by one to the interface; a state machine would only hide them.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditableField {
    /// The field.
    pub field: FieldRef,
    /// The text the page shows for it in the open version and language: the version's own text,
    /// else the shared one, else the main language's.
    pub text: StyledText,
    /// The text is the open version's own. Edits go to the own text; otherwise to the shared
    /// one.
    pub own: bool,
    /// The text is the main language's because the open language has none yet.
    pub fallback: bool,
    /// The text is generated (a section's default title) and stored nowhere yet.
    pub generated: bool,
    /// The field may hold line breaks: prose and descriptions.
    pub multiline: bool,
    /// For a bullet, the bullet above it in the open version.
    pub previous_bullet: Option<NodeId>,
    /// For a bullet, the bullet below it in the open version.
    pub next_bullet: Option<NodeId>,
    /// The bullet or the entry the field belongs to, which moving up and down moves while the
    /// field is edited; `None` for the fields of other blocks.
    pub block: Option<NodeId>,
}

impl EditableField {
    /// For a bullet, its node.
    pub fn bullet(&self) -> Option<&NodeId> {
        (self.field.field == FieldKind::Bullet).then_some(&self.field.node)
    }

    /// Whose text an edit of this field changes: the open version's own when the field shows
    /// it, else the shared one.
    pub fn target(&self) -> TextTarget {
        if self.own {
            TextTarget::OwnToVersion
        } else {
            TextTarget::Shared
        }
    }
}

impl Session {
    /// The field the page keeps a line for while it has no text, because the user is editing it.
    pub fn editing(&self) -> Option<&FieldRef> {
        self.editing.as_ref()
    }

    /// Names the field being edited, or `None` when editing stops. The page is laid out again
    /// when it changes, so an empty field has a place for the caret.
    pub fn set_editing(&mut self, field: Option<FieldRef>) {
        self.editing = field;
    }

    /// `field` as the page shows it; `None` when the open version does not show it.
    pub fn editable_field(&mut self, field: &FieldRef) -> Option<EditableField> {
        let resolved = resolve(&self.resume, &self.version, &self.lang);
        let found = resolved.texts().into_iter().find(|t| &t.field == field);
        let (text, own, fallback, generated) = match found {
            Some(text) if !text.text.is_empty() || field.field != FieldKind::SectionTitle => {
                (text.text.clone(), text.is_override, text.is_fallback, false)
            }
            _ => (self.generated_text(field)?.into(), false, false, true),
        };
        let (previous_bullet, next_bullet) = bullet_neighbours(&resolved, field);
        let block = matches!(field.field.node_kind(), NodeKind::Bullet | NodeKind::Entry)
            .then(|| field.node.clone());
        Some(EditableField {
            field: field.clone(),
            text,
            own,
            fallback,
            generated,
            multiline: matches!(field.field, FieldKind::Prose | FieldKind::Description),
            previous_bullet,
            next_bullet,
            block,
        })
    }

    /// Return in the bullet `bullet`, whose text is `text` with `selection` (byte offsets), as
    /// one undo step: at the start of a bullet with text a blank bullet goes above it; at the
    /// end a blank bullet goes below it; elsewhere the bullet splits at the selection, which is
    /// dropped. Returns the bullet the caret goes to, at its start: the one below the split or
    /// the blank one below, else `bullet` itself.
    pub fn return_in_bullet(
        &mut self,
        bullet: &NodeId,
        text: &StyledText,
        selection: Range<usize>,
        target: TextTarget,
    ) -> Result<NodeId> {
        let (Some(before), Some(after)) = (
            text.slice(0..selection.start),
            text.slice(selection.end..text.len()),
        ) else {
            return Err(SessionError::NotApplicable(format!(
                "{selection:?} is not a selection of the bullet's text"
            )));
        };
        let collapsed = selection.is_empty();
        let intent = if collapsed && selection.start == 0 && !text.is_empty() {
            Intent::InsertBullet {
                anchor: bullet.clone(),
                placement: BulletPlacement::Before,
                text: StyledText::default(),
            }
        } else if collapsed && after.is_empty() {
            Intent::InsertBullet {
                anchor: bullet.clone(),
                placement: BulletPlacement::After,
                text: StyledText::default(),
            }
        } else {
            Intent::SplitBullet {
                bullet: bullet.clone(),
                before,
                after,
                target,
            }
        };
        let stays = matches!(
            intent,
            Intent::InsertBullet {
                placement: BulletPlacement::Before,
                ..
            }
        );
        let change = self.apply(intent)?;
        Ok(match change.created.into_iter().next() {
            Some(created) if !stays => created,
            _ => bullet.clone(),
        })
    }

    /// Backspace in the empty bullet `bullet`: removes it as one undo step and returns where the
    /// caret goes: the end of the bullet above it, else the start of the bullet below it;
    /// `None` when it was the entry's only bullet.
    pub fn remove_empty_bullet(&mut self, bullet: &NodeId) -> Result<Option<(NodeId, BulletEnd)>> {
        let field = FieldRef::new(bullet.clone(), FieldKind::Bullet);
        let shown = self.editable_field(&field);
        let next = shown.as_ref().and_then(|shown| {
            shown
                .previous_bullet
                .clone()
                .map(|previous| (previous, BulletEnd::End))
                .or_else(|| {
                    shown
                        .next_bullet
                        .clone()
                        .map(|next| (next, BulletEnd::Start))
                })
        });
        self.apply(Intent::Remove {
            node: bullet.clone(),
        })?;
        Ok(next)
    }

    /// The text fields of the open version in reading order, empty ones included, which is the
    /// order Tab visits them. Section titles and the keywords label are left out: they are
    /// shown by default text or only when the section has keywords. So are the fields edited in
    /// a picker (see [`Session::field_picker`]).
    pub fn field_order(&self) -> Vec<FieldRef> {
        let in_row: Vec<&NodeId> = self
            .resume
            .sections
            .iter()
            .filter(|section| section.settings.items == ItemsDisplay::InRow)
            .filter_map(|section| match &section.body {
                SectionBody::Items(items) => Some(items.iter().map(|item| &item.id)),
                _ => None,
            })
            .flatten()
            .collect();
        self.texts_in_order()
            .into_iter()
            .filter(|field| match field.field {
                FieldKind::Skill
                | FieldKind::GroupLabel
                | FieldKind::Keyword
                | FieldKind::Language
                | FieldKind::Level => false,
                FieldKind::Item => !in_row.contains(&&field.node),
                _ => true,
            })
            .collect()
    }

    /// Every text field of the open version in reading order but section titles and the
    /// keywords label.
    fn texts_in_order(&self) -> Vec<FieldRef> {
        resolve(&self.resume, &self.version, &self.lang)
            .texts()
            .into_iter()
            .map(|text| text.field.clone())
            .filter(|field| {
                !matches!(
                    field.field,
                    FieldKind::SectionTitle | FieldKind::KeywordsLabel
                )
            })
            .collect()
    }

    /// The field "Open" of a check finding puts the caret in: the finding's field when the page
    /// shows it, else the first field in reading order of the node it is about or of what that
    /// node holds. `None` when the page shows no such field.
    pub fn field_to_open(&self, target: &Target) -> Option<FieldRef> {
        let order = self.texts_in_order();
        if let Target::Field(field) = target
            && order.contains(field)
        {
            return Some(field.clone());
        }
        let node = match target {
            Target::Field(field) => &field.node,
            Target::Node(node) => node,
            Target::NewContact(_) => return None,
        };
        order
            .into_iter()
            .find(|field| is_within(&self.resume, &field.node, node))
    }

    /// The field Tab (`forward`) or Shift+Tab goes to from `field`: the next or the previous one
    /// in reading order; `None` at either end and for a field Tab does not visit.
    pub fn neighbour_field(&self, field: &FieldRef, forward: bool) -> Option<FieldRef> {
        let order = self.field_order();
        let index = order.iter().position(|candidate| candidate == field)?;
        let neighbour = if forward {
            index.checked_add(1)?
        } else {
            index.checked_sub(1)?
        };
        order.get(neighbour).cloned()
    }

    /// The fields whose text the open version overrides, which the page marks as own text.
    pub fn own_fields(&self) -> Vec<FieldRef> {
        resolve(&self.resume, &self.version, &self.lang)
            .texts()
            .into_iter()
            .filter(|text| text.is_override)
            .map(|text| text.field.clone())
            .collect()
    }

    /// The default title the page shows for a section whose title is not set.
    fn generated_text(&mut self, field: &FieldRef) -> Option<String> {
        if field.field != FieldKind::SectionTitle {
            return None;
        }
        let target = SourceTarget::Field {
            field: field.clone(),
        };
        let layout = self.page();
        let text: String = runs_of(&layout.document, &target)
            .filter(|(_, run)| run.source.as_ref().is_some_and(|s| s.generated))
            .map(|(_, run)| run.text.as_str())
            .collect();
        (!text.is_empty()).then_some(text)
    }
}

fn bullet_neighbours(
    resolved: &ResolvedResume,
    field: &FieldRef,
) -> (Option<NodeId>, Option<NodeId>) {
    if field.field != FieldKind::Bullet {
        return (None, None);
    }
    for section in &resolved.sections {
        let ResolvedBody::Entries(entries) = &section.body else {
            continue;
        };
        for entry in entries {
            let ids: Vec<&ResolvedText> = entry.bullets.iter().map(|b| &b.text).collect();
            if let Some(index) = ids.iter().position(|text| &text.field == field) {
                let id = |at: usize| entry.bullets.get(at).map(|bullet| bullet.id.clone());
                return (index.checked_sub(1).and_then(id), id(index + 1));
            }
        }
    }
    (None, None)
}
