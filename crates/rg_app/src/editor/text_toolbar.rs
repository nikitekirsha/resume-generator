//! The toolbar over text selected on the page: bold and a link. It shows where the field takes
//! them, once the selection is made.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::{Selectable as _, ThemeStyled as _, h_flex};
use gpui_kit::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _,
    TestSupportExt as _, Window, px,
};
use rg_i18n::tr;
use rg_page::TextMarks;
use rg_scene::Rect;

use super::Editor;
use super::pickers::{LinkedText, PickerKind};
use crate::commands::{PAGE_CONTEXT, ToggleBold};

/// The height of the toolbar: its buttons and the room around them.
const HEIGHT: f32 = 42.;
/// The room between the toolbar and the selected text under it.
const GAP: f32 = 6.;

impl Editor {
    /// Whether the toolbar over the selected text shows, which other surfaces give way to.
    pub(super) fn text_toolbar_shows(&self) -> bool {
        self.editing.as_ref().is_some_and(|editing| {
            editing.field().field.is_styled()
                && !editing.is_dragging()
                && !editing.text().is_collapsed()
                && editing.text().marked().is_none()
        })
    }

    /// The toolbar on page `page`, `width` pixels wide, when the selection begins there.
    pub(super) fn text_toolbar_on(
        &self,
        page: usize,
        marks: Option<&TextMarks>,
        pixels: f32,
        width: f32,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let (on, first) = *marks?.selection.first()?;
        let text = self.editing.as_ref()?.text();
        if on != page || !self.text_toolbar_shows() {
            return None;
        }
        let bar = h_flex()
            .id("text-toolbar")
            .test_support()
            .absolute()
            .top(px(first.y * pixels - HEIGHT - GAP))
            .h(px(HEIGHT))
            .px_1()
            .gap_1()
            .items_center()
            .occlude()
            .popover_style(cx)
            .child(
                rg_ui::floating_button(Button::new("text-bold").icon(IconName::Bold), cx)
                    .selected(text.is_bold())
                    .tooltip_with_action(tr("Bold"), &ToggleBold, Some(PAGE_CONTEXT))
                    .on_click(cx.listener(|editor, _, window, cx| {
                        editor.toggle_bold(&ToggleBold, window, cx);
                    })),
            )
            .child(
                rg_ui::floating_button(Button::new("text-link").icon(IconName::Link), cx)
                    .selected(text.link().is_some())
                    .tooltip(tr("Link"))
                    .on_click(cx.listener(move |editor, _, window, cx| {
                        editor.open_text_link(page, first, window, cx);
                    })),
            );
        // Text at the right of the page has the toolbar grow to the left, so it stays over it.
        let middle = (first.x + first.width / 2.) * pixels;
        let bar = if middle > width / 2. {
            bar.right(px(width - first.right() * pixels))
        } else {
            bar.left(px(first.x * pixels))
        };
        Some(bar.into_any_element())
    }

    /// Opens the address of the selected text under `anchor`, the first line of the selection.
    fn open_text_link(
        &mut self,
        page: usize,
        anchor: Rect,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editing) = &self.editing else {
            return;
        };
        let kind = PickerKind::TextLink {
            text: LinkedText {
                field: editing.field().clone(),
                selection: editing.text().selection(),
            },
            address: editing.text().link().map(str::to_owned),
        };
        self.open_picker(kind, page, anchor, window, cx);
    }
}
