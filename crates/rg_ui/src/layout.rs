//! Layout helpers: the text roles and spacing of every surface.

use gpui_kit::assets::IconName;
use gpui_kit::component::empty::{
    Empty, EmptyContent, EmptyDescription, EmptyHeader, EmptyMedia, EmptyMediaVariant, EmptyTitle,
};
use gpui_kit::component::text::TextView;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Div, ElementId, Hsla, ParentElement as _, SharedString, Styled as _, div,
};

/// A group heading inside a panel, dialog or list (Section role).
pub fn heading(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_xs()
        .font_semibold()
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
}

/// A description, meta line, hint or count (Caption role).
pub fn caption(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
}

/// The title of a popover, card or sheet (Title role); dialogs use the kit's own title.
pub fn title(text: impl Into<SharedString>) -> Div {
    div().text_base().font_semibold().child(text.into())
}

/// The body of a side panel or an inspector tab: padding 16, sections 24 apart.
pub fn panel() -> Div {
    v_flex().w_full().p_4().gap_6()
}

/// A titled group of rows or fields: the heading, then the children 12 apart.
pub fn section(heading_text: impl Into<SharedString>, cx: &App) -> Div {
    v_flex().w_full().gap_3().child(heading(heading_text, cx))
}

/// A group without a heading: rows or fields 12 apart.
pub fn stack() -> Div {
    v_flex().w_full().gap_3()
}

/// The body of a dialog under the kit's title: the description 4 below the title and the body
/// 16 below that, or the body 16 below the title without a description.
pub fn dialog_body(description: Option<SharedString>, cx: &App) -> Div {
    match description {
        Some(text) => v_flex().w_full().gap_4().pt_1().child(caption(text, cx)),
        None => v_flex().w_full().gap_4().pt_4(),
    }
}

/// A problem inside a panel or dialog: a warning icon and the text, as one row.
pub fn problem(text: impl Into<SharedString>, cx: &App) -> Div {
    h_flex()
        .w_full()
        .gap_2()
        .items_start()
        .child(
            Icon::new(IconName::TriangleAlert)
                .small()
                .flex_none()
                .text_color(cx.theme().warning),
        )
        .child(div().flex_1().min_w_0().child(text.into()))
}

/// A row of buttons, 8 apart.
pub fn buttons() -> Div {
    h_flex().gap_2().items_center()
}

/// A card on the window background. Padding is the caller's: 16 for content, none around a
/// thumbnail.
pub fn card(cx: &App) -> Div {
    div()
        .rounded(cx.theme().radius_lg)
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().background)
}

/// The border of a card that opens something while the pointer is over it.
pub fn hover_border(cx: &App) -> Hsla {
    cx.theme().muted_foreground.opacity(0.5)
}

/// A command or code snippet in the kit's code block, which carries a copy button.
pub fn code(id: impl Into<ElementId>, language: &str, text: &str) -> TextView {
    TextView::markdown(id, format!("```{language}\n{text}\n```"))
}

/// An empty state centered in its area: icon, title, one sentence and buttons, primary first.
pub fn empty_state(
    icon: impl Into<Icon>,
    title: impl Into<SharedString>,
    text: impl Into<SharedString>,
    actions: Vec<AnyElement>,
) -> Div {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .child(
            Empty::new()
                .header(
                    EmptyHeader::new()
                        .media(
                            EmptyMedia::new()
                                .with_variant(EmptyMediaVariant::Icon)
                                .child(icon.into()),
                        )
                        .title(EmptyTitle::new().child(title.into()))
                        .description(EmptyDescription::new().child(text.into())),
                )
                .content(EmptyContent::new().child(buttons().justify_center().children(actions))),
        )
}
