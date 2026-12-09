//! Going to the place a finding of the check is about: the caret in its field, and a dashed
//! outline around the place for a moment.

use std::time::Duration;

use gpui_kit::{AnyElement, Context, Window};
use rg_scene::Rect;
use rg_session::Target;

use super::Editor;
use super::block_toolbar::outline;
use super::inspector::InspectorTab;

/// How long the outline stays around the place.
const HIGHLIGHT_TIME: Duration = Duration::from_millis(1500);

impl Editor {
    /// Goes to what `target` points at: the caret in its field and the place outlined; for a
    /// version, what it includes in the Content tab.
    pub(super) fn open_finding(
        &mut self,
        target: &Target,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let node = match target {
            Target::Field(field) => field.node.clone(),
            Target::Node(node) => node.clone(),
        };
        if self.session().resume().version(&node).is_some() {
            self.show_tab(InspectorTab::Content, cx);
            return;
        }
        let place = self.session().place_on_page(&node);
        let found = self.session().field_to_open(target);
        if let Some(field) = found {
            self.edit_field(&field, window, cx);
        } else {
            self.stop_editing(window, cx);
            if let Some((page, rect)) = place {
                self.go_to_place(page, rect.y, cx);
            }
        }
        self.highlight(place, cx);
    }

    /// Outlines `place` (a page and a rectangle on it) for a moment.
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
