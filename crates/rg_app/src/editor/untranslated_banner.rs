//! The banner over the page while the open language lacks some texts: how many, and the first
//! ones quoted, and a way through them. It can be closed for the language.

use gpui_kit::assets::IconName;
use gpui_kit::component::alert::Alert;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Sizable as _, h_flex};
use gpui_kit::{AnyElement, Context, IntoElement, ParentElement as _, Styled as _};
use rg_i18n::tr;

use super::Editor;

impl Editor {
    /// The banner, unless every text is translated or it was closed for the open language.
    pub(super) fn untranslated_banner(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let message = self.untranslated.clone()?;
        let language = self.session().language().clone();
        if self.untranslated_closed.as_ref() == Some(&language) {
            return None;
        }
        Some(
            h_flex()
                .w_full()
                .relative()
                .child(Alert::warning("untranslated", message).small().banner())
                .child(
                    h_flex()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .right_3()
                        .items_center()
                        .gap_1()
                        .child(
                            Button::new("untranslated-review")
                                .outline()
                                .small()
                                .label(tr("Review"))
                                .tooltip(tr("Go to the next text without a translation"))
                                .on_click(cx.listener(|editor, _, window, cx| {
                                    editor.review_untranslated(window, cx);
                                })),
                        )
                        .child(
                            Button::new("untranslated-close")
                                .ghost()
                                .small()
                                .icon(IconName::X)
                                .tooltip(tr("Close"))
                                .on_click(cx.listener(|editor, _, _, cx| {
                                    let language = editor.session().language().clone();
                                    editor.untranslated_closed = Some(language);
                                    cx.notify();
                                })),
                        ),
                )
                .into_any_element(),
        )
    }
}
