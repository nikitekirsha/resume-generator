//! What the button of a check finding does: the caret in the text it is about, the popover of
//! its contact, dates or link, or what it says is missing added; a dashed outline around the place
//! for a moment.

use std::time::Duration;

use gpui_kit::{AnyElement, Context, Window};
use rg_model::{Contact, NodeId};
use rg_scene::{Rect, ValueKind};
use rg_session::{Finding, FindingStep};

use super::Editor;
use super::block_toolbar::outline;
use super::inspector::InspectorTab;
use super::pickers::PickerKind;

/// How long the outline stays around the place.
const HIGHLIGHT_TIME: Duration = Duration::from_millis(1500);

impl Editor {
    /// Does what the button of `finding` offers: goes to the text, contact, dates or block it
    /// is about with the place outlined, adds what it says is missing, or shows what the
    /// version includes.
    pub fn act_on_finding(
        &mut self,
        finding: &Finding,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(step) = self.session().finding_step(finding) else {
            return;
        };
        match step {
            FindingStep::Edit(field) => {
                let place = self.session().place_on_page(&field.node);
                self.edit_field(&field, window, cx);
                self.highlight(place, cx);
            }
            FindingStep::Show(node) => self.show_node(&node, window, cx),
            FindingStep::EditContact(contact) => self.edit_contact(&contact, window, cx),
            FindingStep::EditDates(entry) => {
                let kind = PickerKind::Dates {
                    entry: entry.clone(),
                };
                self.open_picker_on(kind, &entry, Some(ValueKind::Dates), window, cx);
            }
            FindingStep::EditEntryLink(entry) => {
                let kind = PickerKind::EntryLink {
                    entry: entry.clone(),
                };
                self.open_picker_on(kind, &entry, Some(ValueKind::Link), window, cx);
            }
            FindingStep::AddTo(section) => self.add_to(&section, None, window, cx),
            FindingStep::AddContact(draft) => {
                let kind = PickerKind::Contact {
                    contact: None,
                    draft: Some(draft),
                };
                self.open_picker_on(kind, &NodeId::contacts(), None, window, cx);
            }
            FindingStep::ShowIncluded => self.show_tab(InspectorTab::Content, cx),
            FindingStep::ShowPhoto => self.reveal_photo(window, cx),
        }
    }

    /// Goes to `contact` on the page and opens its popover; a text contact, which is edited on
    /// the page, is outlined for a moment. Nothing happens for a contact the page hides.
    pub(super) fn edit_contact(
        &mut self,
        contact: &NodeId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let stored = self.session().contact(contact);
        match stored.as_ref().and_then(contact_value) {
            Some(value) => {
                let kind = PickerKind::Contact {
                    contact: Some(contact.clone()),
                    draft: None,
                };
                self.open_picker_on(kind, contact, Some(value), window, cx);
            }
            None => self.show_node(contact, window, cx),
        }
    }

    /// Outlines `place` (a page and a rectangle on it) for a moment.
    /// Scrolls the page to `node` and outlines it for a moment; editing text ends.
    pub(super) fn show_node(&mut self, node: &NodeId, window: &mut Window, cx: &mut Context<Self>) {
        let place = self.session().place_on_page(node);
        self.stop_editing(window, cx);
        if let Some((page, rect)) = place {
            self.go_to_place(page, rect.y, cx);
        }
        self.highlight(place, cx);
    }

    fn highlight(&mut self, place: Option<(usize, Rect)>, cx: &mut Context<Self>) {
        self.highlight = place;
        self.highlight_timer = if place.is_some() {
            cx.spawn(async move |editor, cx| {
                cx.background_executor().timer(HIGHLIGHT_TIME).await;
                editor
                    .update(cx, |editor, cx| {
                        editor.highlight = None;
                        cx.notify();
                    })
                    .ok();
            })
        } else {
            gpui_kit::Task::ready(())
        };
        cx.notify();
    }

    /// Where a place is outlined, the outline on page `page` drawn at `pixels` per point.
    pub(super) fn highlight_on(
        &self,
        page: usize,
        pixels: f32,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let (on, rect) = self.highlight?;
        (on == page).then(|| outline(rect, pixels, cx))
    }

    /// Whether a place on the page is outlined now.
    pub fn highlighted(&self) -> bool {
        self.highlight.is_some()
    }
}

/// How the page shows `contact`: an address, a number or a link; `None` for a place.
fn contact_value(contact: &Contact) -> Option<ValueKind> {
    match contact {
        Contact::Email { .. } => Some(ValueKind::Email),
        Contact::Phone { .. } => Some(ValueKind::Phone),
        Contact::Link { .. } => Some(ValueKind::Link),
        Contact::Location { .. } => None,
    }
}
