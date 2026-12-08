//! What the page editor needs to know about the field it edits.

use rg_model::resolve::{ResolvedBody, ResolvedResume, ResolvedText};
use rg_model::{FieldKind, FieldRef, NodeId, resolve};
use rg_scene::SourceTarget;
use rg_scene::hit::runs_of;

use crate::session::Session;

/// A field as the page shows it, with what editing it means.
// The flags are forwarded one by one to the interface; a state machine would only hide them.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditableField {
    /// The field.
    pub field: FieldRef,
    /// The text the page shows for it in the open version and language: the version's own text,
    /// else the shared one, else the main language's.
    pub text: String,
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
            _ => (self.generated_text(field)?, false, false, true),
        };
        let (previous_bullet, next_bullet) = bullet_neighbours(&resolved, field);
        Some(EditableField {
            field: field.clone(),
            text,
            own,
            fallback,
            generated,
            multiline: matches!(field.field, FieldKind::Prose | FieldKind::Description),
            previous_bullet,
            next_bullet,
        })
    }

    /// The text fields of the open version in reading order, empty ones included, which is the
    /// order Tab visits them. Section titles and the keywords label are left out: they are
    /// shown by default text or only when the section has keywords.
    pub fn field_order(&self) -> Vec<FieldRef> {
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
