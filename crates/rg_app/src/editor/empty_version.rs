//! What the first page says while the open version shows no section: under the header, the
//! way to add one or to tick what the version includes.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, Bounds, Context, FontWeight, IntoElement, ParentElement as _, Pixels, Styled as _,
    canvas, div, px, rgb,
};
use rg_i18n::tr;
use rg_scene::{Item, Page, Rect};

use super::Editor;
use super::inspector::InspectorTab;
use super::pickers::PickerKind;
use super::zoom::PIXELS_PER_POINT;

/// The colour of the message's title: ink on the paper, whatever the interface's theme.
const TITLE_INK: u32 = 0x14_14_1A;
/// The colour of the sentence under the title.
const HINT_INK: u32 = 0x6A_6A_75;
/// The size of the title, in pixels.
const TITLE_SIZE: f32 = 18.;
/// The size of the sentence, in pixels.
const HINT_SIZE: f32 = 14.;
/// The room between the lines of the message, in pixels.
const LINE_GAP: f32 = 10.;

/// The colour a secondary button is drawn from on the paper; its fill is this colour at a fifth
/// of its strength.
const BUTTON_INK: u32 = 0xC8_C8_D0;
/// The fill of that button under the pointer.
const BUTTON_HOVER: u32 = 0xEC_EC_F0;
/// The fill of that button while it is pressed.
const BUTTON_PRESSED: u32 = 0xE2_E2_E8;

/// A secondary button on the white paper, beside the primary one, whatever the interface's
/// theme: a light gray fill and ink text.
fn on_paper(cx: &gpui_kit::App) -> ButtonCustomVariant {
    ButtonCustomVariant::new(cx)
        .color(rgb(BUTTON_INK).into())
        .foreground(rgb(TITLE_INK).into())
        .hover(rgb(BUTTON_HOVER).into())
        .active(rgb(BUTTON_PRESSED).into())
}

/// The lowest point of what `page` draws, in points: the header, its photo and its rule.
fn content_bottom(page: &Page) -> f32 {
    page.items
        .iter()
        .map(|item| match item {
            Item::Text(run) => run.bounds().bottom(),
            Item::Rect(rect) => rect.rect.bottom(),
            Item::Line(line) => line.from.y.max(line.to.y),
            Item::Ellipse(ellipse) => ellipse.rect.bottom(),
            Item::Image(image) => image.rect.bottom(),
            Item::Link(_) => 0.,
        })
        .fold(0., f32::max)
}

impl Editor {
    /// The message on page `page` drawn at `pixels` per point, when it is the first page and
    /// the open version shows no section.
    pub(super) fn empty_version_on(
        &self,
        page: usize,
        pixels: f32,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let empty = self.outline.sections.iter().all(|section| section.hidden);
        if page != 0 || !empty || self.previewing {
            return None;
        }
        let first = self.pages.first()?;
        let top = content_bottom(first) * pixels;
        let button = Rc::new(Cell::new(Bounds::<Pixels>::default()));
        let painted = button.clone();
        let add = Button::new("empty-version-add")
            .primary()
            .icon(IconName::Plus)
            .label(tr("Add a section"))
            .on_click(cx.listener(move |editor, _, window, cx| {
                let Some(anchor) = editor.on_first_page(button.get()) else {
                    return;
                };
                editor.open_picker(
                    PickerKind::AddSection { after: None },
                    0,
                    anchor,
                    window,
                    cx,
                );
            }));
        Some(
            v_flex()
                .absolute()
                .left_0()
                .right_0()
                .top(px(top))
                .bottom_0()
                .items_center()
                .justify_center()
                .gap(px(LINE_GAP))
                .child(
                    div()
                        .text_size(px(TITLE_SIZE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(TITLE_INK))
                        .child(tr("This version has no sections yet")),
                )
                .child(
                    div()
                        .text_size(px(HINT_SIZE))
                        .text_color(rgb(HINT_INK))
                        .child(tr(
                            "Add a section from the outline, or tick some in What's included.",
                        )),
                )
                .child(
                    h_flex()
                        .mt(px(LINE_GAP))
                        .gap_2()
                        .child(
                            div().relative().child(add).child(
                                canvas(move |bounds, _, _| painted.set(bounds), |_, (), _, _| {})
                                    .absolute()
                                    .size_full(),
                            ),
                        )
                        .child(
                            Button::new("empty-version-include")
                                .custom(on_paper(cx))
                                .label(tr("Choose what's included"))
                                .on_click(cx.listener(|editor, _, _, cx| {
                                    editor.show_tab(InspectorTab::Content, cx);
                                })),
                        ),
                )
                .into_any_element(),
        )
    }

    /// `bounds` in the window as a rectangle in points on the first page.
    fn on_first_page(&self, bounds: Bounds<Pixels>) -> Option<Rect> {
        let origin = self.desk.page_origin(0)?;
        let pixels = self.scale() * PIXELS_PER_POINT;
        let at = bounds.origin - origin;
        Some(Rect::new(
            at.x.as_f32() / pixels,
            at.y.as_f32() / pixels,
            bounds.size.width.as_f32() / pixels,
            bounds.size.height.as_f32() / pixels,
        ))
    }
}
