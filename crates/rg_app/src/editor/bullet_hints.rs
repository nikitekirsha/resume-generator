//! The strip under the bullet being edited: what Return, Backspace, ⌥↑ ⌥↓ and pasting do.

use gpui_kit::component::{ActiveTheme as _, h_flex, kbd::Kbd};
use gpui_kit::{App, IntoElement, Keystroke, ParentElement as _, Styled as _, div};
use rg_i18n::tr;

/// The keys the strip names, each group with what it does.
fn hints() -> [(&'static [&'static str], std::borrow::Cow<'static, str>); 4] {
    [
        (&["enter"], tr("New bullet")),
        (&["backspace"], tr("Delete if empty")),
        (&["alt-up", "alt-down"], tr("Move")),
        (&["secondary-v"], tr("Paste lines")),
    ]
}

/// The keyboard hints of a bullet, in the keys of this platform.
pub fn bullet_hints(cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    h_flex()
        .gap_3()
        .px_2()
        .py_1()
        .rounded(theme.radius)
        .bg(theme.popover)
        .border_1()
        .border_color(theme.border)
        .shadow_sm()
        .text_xs()
        .text_color(theme.muted_foreground)
        .children(hints().into_iter().map(|(keys, label)| {
            h_flex()
                .gap_1()
                .children(keys.iter().filter_map(|keys| {
                    Keystroke::parse_with_os(keys, cx.platform_info().os)
                        .ok()
                        .map(Kbd::new)
                }))
                .child(div().child(label))
        }))
}
