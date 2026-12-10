//! The open version as a parser receives it: its plain text in reading order, to read and to
//! copy.

use gpui_kit::assets::IconName;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogClose, DialogFooter};
use gpui_kit::component::input::{Textarea, TextareaState};
use gpui_kit::component::notification::Notification;
use gpui_kit::{AppContext as _, ClipboardItem, Context, ParentElement as _, Window, px};
use rg_i18n::{tr, trn};

use super::Editor;
use crate::commands;
use crate::notices::{Topic, toast};

/// The width of the dialog.
const DIALOG_WIDTH: f32 = 640.;
/// The height of the text in it.
const TEXT_HEIGHT: f32 = 280.;

impl Editor {
    /// Shows "What a parser receives" with the open version's plain text.
    pub(super) fn view_as_parser_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.session().plain_text();
        let words = trn(
            self.status.words as u64,
            "Single column, selectable text, {count} word",
            "Single column, selectable text, {count} words",
            &[],
        );
        let field = cx.new(|cx| TextareaState::new(window, cx).default_value(text.clone()));
        crate::dialogs::open(&self.focus, window, cx, move |dialog, _, cx| {
            let text = text.clone();
            dialog
                .title(tr("What a parser receives"))
                .w(px(DIALOG_WIDTH))
                .child(
                    rg_ui::dialog_body(
                        Some(
                            tr("The PDF as plain text in reading order. You can paste it into an application form or an AI assistant.")
                                .into(),
                        ),
                        cx,
                    )
                    .child(
                        Textarea::new(&field)
                            .readonly(true)
                            .h(px(TEXT_HEIGHT))
                            .aria_label(tr("Plain text of the resume")),
                    )
                    .child(rg_ui::caption(words.clone(), cx)),
                )
                .footer(
                    DialogFooter::new()
                        .child(
                            crate::dialogs::compact(DialogClose::new()
                                .trigger(|button| button.outline().label(tr("Close")))),
                        )
                        .child(
                            Button::new("copy-text")
                                .primary()
                                .icon(IconName::ClipboardCopy)
                                .label(tr("Copy the text"))
                                .on_click(move |_, window, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                                    window.close_dialog(cx);
                                    toast(&Topic::Copied, Notification::success(tr("Copied")), None, window, cx);
                                }),
                        ),
                )
        });
    }

    pub(super) fn view_as_parser(
        &mut self,
        _: &commands::ViewAsParser,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.view_as_parser_now(window, cx);
    }

    pub(super) fn copy_plain_text(
        &mut self,
        _: &commands::CopyPlainText,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = self.session().plain_text();
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        toast(
            &Topic::Copied,
            Notification::success(tr("Copied")),
            None,
            window,
            cx,
        );
    }
}
