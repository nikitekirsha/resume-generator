//! The photo's popover, hanging under the photo on the page: whether the open version shows it,
//! choosing another picture and removing it.

use gpui_kit::assets::IconName;
use gpui_kit::component::list::ListItem;
use gpui_kit::component::separator::Separator;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    App, Context, FocusHandle, Focusable, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, Styled as _, WeakEntity, Window,
};
use rg_i18n::tr;

use super::super::Editor;

/// The popover of the photo.
pub struct PhotoMenu {
    editor: WeakEntity<Editor>,
    focus: FocusHandle,
}

impl PhotoMenu {
    /// The popover of the photo of `editor`'s resume.
    pub fn new(editor: WeakEntity<Editor>, cx: &mut Context<Self>) -> Self {
        Self {
            editor,
            focus: cx.focus_handle(),
        }
    }

    /// Shows or hides the photo in the open version; the popover stays to show it again.
    fn show(&mut self, visible: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.editor
            .update(cx, |editor, cx| editor.show_photo(visible, window, cx))
            .ok();
        cx.notify();
    }

    /// Closes the popover and asks for another picture.
    fn replace(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.editor
            .update(cx, |editor, cx| {
                editor.drop_picker(window, cx);
                Editor::choose_photo_file(window, cx);
            })
            .ok();
    }

    /// Closes the popover and takes the photo off the resume.
    fn remove(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.editor
            .update(cx, |editor, cx| {
                editor.drop_picker(window, cx);
                editor.remove_photo_now(window, cx);
            })
            .ok();
    }
}

impl Focusable for PhotoMenu {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for PhotoMenu {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = self
            .editor
            .upgrade()
            .is_some_and(|editor| editor.read(cx).controls.photo_shown());
        let menu = cx.entity().downgrade();
        let danger = cx.theme().danger;
        v_flex()
            .track_focus(&self.focus)
            .gap_3()
            .child(rg_ui::heading(tr("Photo"), cx))
            .child(rg_ui::switch_row(
                "photo-menu-shown",
                tr("Show in this version").into(),
                None,
                shown,
                move |on, window, cx| {
                    menu.update(cx, |menu, cx| menu.show(on, window, cx)).ok();
                },
                cx,
            ))
            .child(Separator::horizontal())
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        ListItem::new("photo-menu-replace")
                            .child(
                                h_flex()
                                    .gap_2()
                                    .text_sm()
                                    .child(Icon::new(IconName::Replace).small())
                                    .child(tr("Replace photo")),
                            )
                            .on_click(cx.listener(|menu, _, window, cx| {
                                menu.replace(window, cx);
                            })),
                    )
                    .child(
                        ListItem::new("photo-menu-remove")
                            .child(
                                h_flex()
                                    .gap_2()
                                    .text_sm()
                                    .text_color(danger)
                                    .child(Icon::new(IconName::Trash).small())
                                    .child(tr("Remove photo")),
                            )
                            .on_click(cx.listener(|menu, _, window, cx| {
                                menu.remove(window, cx);
                            })),
                    ),
            )
    }
}
