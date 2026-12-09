//! The texts the open version rewrote for itself: where the page shows them, and the way back
//! to the text every version shares.

use rg_i18n::tr;
use rg_model::{FieldRef, Op, TextScope};
use rg_scene::hit::lines;
use rg_scene::{Rect, SourceTarget};

use crate::blocks::union;
use crate::change::Change;
use crate::error::Result;
use crate::session::Session;

/// A field the open version rewrote for itself, where the page first shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct OwnTextMark {
    /// The field.
    pub field: FieldRef,
    /// The page that shows it first.
    pub page: usize,
    /// The bounds of its lines on that page, in points.
    pub rect: Rect,
}

impl Session {
    /// The fields with own text that the open version's pages show, in reading order.
    pub fn own_text_marks(&mut self) -> Vec<OwnTextMark> {
        let fields = self.own_fields();
        let document = &self.page().document;
        fields
            .into_iter()
            .filter_map(|field| {
                let shown = lines(
                    document,
                    &SourceTarget::Field {
                        field: field.clone(),
                    },
                );
                let page = shown.first()?.0;
                let rect = shown
                    .into_iter()
                    .filter(|(on, _)| *on == page)
                    .map(|(_, rect)| rect)
                    .reduce(|mut all, rect| {
                        union(&mut all, rect);
                        all
                    })?;
                Some(OwnTextMark { field, page, rect })
            })
            .collect()
    }

    /// Gives `field` back to the text every version shares, as a step of its own to undo even
    /// right after typing the own text. `None` when the open version has no own text for it.
    pub fn back_to_shared(&mut self, field: &FieldRef) -> Result<Option<Change>> {
        if !self.own_fields().contains(field) {
            return Ok(None);
        }
        let op = Op::SetText {
            field: field.clone(),
            lang: self.language().clone(),
            scope: TextScope::Version(self.version().clone()),
            value: None,
        };
        self.apply_ops(&tr("Back to shared"), vec![op]).map(Some)
    }
}
