//! Text the open version rewrote for itself: a dot in the margin beside each such field, and a
//! chip over the field being edited. Both give the field back to the text every version shares.

use gpui_kit::component::button::Button;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, ThemeStyled as _, h_flex};
use gpui_kit::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window, div, px,
};
use rg_i18n::{tr, trf};
use rg_model::FieldRef;
use rg_page::TextMarks;

use super::Editor;

/// The side of the area that takes a press on the margin dot.
const MARK_HIT: f32 = 16.;
/// The diameter of the margin dot.
const MARK_DOT: f32 = 6.;
/// The room between the text column and the margin dot.
const MARK_GAP: f32 = 4.;
/// The height of the chip over the field being edited.
const CHIP_HEIGHT: f32 = 36.;
/// The room between the chip and the field under it.
const CHIP_GAP: f32 = 4.;

impl Editor {
    /// What the tooltips of the dot and of the chip's badge say.
    fn own_text_tip(&self) -> SharedString {
        trf(
            "Rewritten for \"{version}\" only. Click to go back to the shared text",
            &[("version", &self.location().1)],
        )
        .into()
    }

    /// The margin dots beside the fields with own text on page `page`, drawn at `pixels` per
    /// point.
    pub(super) fn own_text_marks_on(
        &self,
        page: usize,
        pixels: f32,
        cx: &Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(&(_, right)) = self.page_controls.blocks.columns.get(page) else {
            return Vec::new();
        };
        let (dot, hover) = (cx.theme().primary, cx.theme().primary_hover);
        self.page_controls
            .own
            .iter()
            .enumerate()
            .filter(|(_, mark)| mark.page == page)
            .map(|(index, mark)| {
                let tip = self.own_text_tip();
                let field = mark.field.clone();
                let top = (mark.rect.y + mark.rect.height / 2.) * pixels - MARK_HIT / 2.;
                div()
                    .id(("own-text-mark", index))
                    .test_support()
                    .absolute()
                    .left(px(right * pixels + MARK_GAP))
                    .top(px(top))
                    .size(px(MARK_HIT))
                    .flex()
                    .items_center()
                    .justify_center()
                    .occlude()
                    .cursor_pointer()
                    .group("own-text-mark")
                    .child(
                        div()
                            .size(px(MARK_DOT))
                            .rounded_full()
                            .bg(dot)
                            .group_hover("own-text-mark", move |style| style.bg(hover)),
                    )
                    .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                    .on_click(cx.listener(move |editor, _, window, cx| {
                        editor.back_to_shared(&field, window, cx);
                    }))
                    .into_any_element()
            })
            .collect()
    }

    /// The chip over the field being edited on page `page` when its text is the open
    /// version's own: what that means and the way back to the shared text.
    pub(super) fn own_text_chip_on(
        &self,
        page: usize,
        marks: Option<&TextMarks>,
        pixels: f32,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let editing = self
            .editing
            .as_ref()
            .filter(|editing| editing.is_own() && !self.text_toolbar_shows())?;
        let (_, outline) = marks?.outline.iter().find(|(on, _)| *on == page)?;
        let field = editing.field().clone();
        let tip = self.own_text_tip();
        let version = self.location().1.to_owned();
        Some(
            h_flex()
                .id("own-text-chip")
                .test_support()
                .absolute()
                .left(px(outline.x * pixels))
                .top(px(outline.y * pixels - CHIP_HEIGHT - CHIP_GAP))
                .h(px(CHIP_HEIGHT))
                .px_2()
                .gap_2()
                .occlude()
                .popover_style(cx)
                .child(
                    div()
                        .id("own-text-badge")
                        .child(Tag::primary().small().child(tr("Own text")))
                        .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx)),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(trf(
                            "Rewritten for \"{version}\" only",
                            &[("version", &version)],
                        )),
                )
                .child(
                    rg_ui::floating_button(
                        Button::new("own-text-back")
                            .small()
                            .label(tr("Back to shared")),
                        cx,
                    )
                    .on_click(cx.listener(move |editor, _, window, cx| {
                        editor.back_to_shared(&field, window, cx);
                    })),
                )
                .into_any_element(),
        )
    }

    /// Gives `field` back to the text every version shares.
    pub(super) fn back_to_shared(
        &mut self,
        field: &FieldRef,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let done = self.session().back_to_shared(field);
        self.after(done, window, cx);
    }
}
