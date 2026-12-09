//! The desk: every page of the open version, one under the other, zoomed, scrolled and panned.

use gpui_kit::component::{ActiveTheme as _, h_flex, kbd::Kbd, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Context, InteractiveElement as _, IntoElement, KeyDownEvent, KeyUpEvent, Keystroke,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement as _, PinchEvent,
    Pixels, Point, ScrollEvent, ScrollHandle, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window, div, point, px,
};
use rg_i18n::tr;
use rg_model::NodeId;

use super::Editor;
use super::zoom::{PIXELS_PER_POINT, SIDE_ROOM, Zoom, scaled, step_in, step_out};
use crate::commands::{ActualSize, FitWidth, GoToSection, ZoomIn, ZoomOut};

/// The room above the first page.
const TOP: f32 = 28.;
/// The room between two pages.
const GAP: f32 = 24.;
/// The room below the last page.
const BOTTOM: f32 = 32.;
/// How far above a section the desk stops when it jumps there.
const JUMP_MARGIN: f32 = 16.;
/// How much one pixel of a wheel turn with Command or Control zooms.
const WHEEL_ZOOM: f32 = 0.01;
/// The wheel's line height, for wheels that turn in lines.
const WHEEL_LINE: f32 = 20.;

/// Where the desk is scrolled and how it is being panned.
#[derive(Default)]
pub struct Desk {
    scroll: ScrollHandle,
    width: f32,
    space_held: bool,
    pan_from: Option<Point<Pixels>>,
}

impl Desk {
    /// The desk's width as last laid out, in pixels.
    pub fn width(&self) -> f32 {
        self.width
    }
}

impl Editor {
    fn set_zoom(&mut self, zoom: Zoom, cx: &mut Context<Self>) {
        self.zoom = zoom;
        cx.notify();
    }

    pub(super) fn zoom_in(&mut self, _: &ZoomIn, _: &mut Window, cx: &mut Context<Self>) {
        self.set_zoom(Zoom::Scale(step_in(self.scale())), cx);
    }

    pub(super) fn zoom_out(&mut self, _: &ZoomOut, _: &mut Window, cx: &mut Context<Self>) {
        self.set_zoom(Zoom::Scale(step_out(self.scale())), cx);
    }

    pub(super) fn actual_size(&mut self, _: &ActualSize, _: &mut Window, cx: &mut Context<Self>) {
        self.set_zoom(Zoom::Scale(1.), cx);
    }

    pub(super) fn fit_width(&mut self, _: &FitWidth, _: &mut Window, cx: &mut Context<Self>) {
        self.set_zoom(Zoom::FitWidth, cx);
    }

    pub(super) fn go_to_numbered_section(
        &mut self,
        GoToSection(number): &GoToSection,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let section = number
            .checked_sub(1)
            .and_then(|index| self.outline.sections.get(index))
            .map(|section| section.id.clone());
        if let Some(section) = section {
            self.go_to(Some(&section), cx);
        }
    }

    /// Scrolls the desk to where `node` (a section or the contacts) begins, or to the top.
    pub(super) fn go_to(&mut self, node: Option<&NodeId>, cx: &mut Context<Self>) {
        let (page, y) = node
            .and_then(|node| {
                let blocks = self.session.page_blocks().blocks;
                blocks
                    .into_iter()
                    .find(|block| &block.node == node)
                    .map(|block| (block.page, block.rect.y))
            })
            .unwrap_or((0, 0.));
        let pixels = self.scale() * PIXELS_PER_POINT;
        let above: f32 = self
            .pages
            .iter()
            .take(page)
            .map(|page| page.size.height * pixels + GAP)
            .sum();
        let top = (TOP + above + y * pixels - JUMP_MARGIN).max(0.);
        let lowest = self.desk.scroll.max_offset().y.as_f32().max(0.);
        let offset = self.desk.scroll.offset();
        self.desk
            .scroll
            .set_offset(point(offset.x, px(-top.min(lowest))));
        cx.notify();
    }

    fn wheel(&mut self, event: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        if !(event.modifiers.secondary(cx) || event.modifiers.control) {
            return;
        }
        let turn = event.delta.pixel_delta(px(WHEEL_LINE)).y.as_f32();
        let scale = scaled(self.scale(), (turn * WHEEL_ZOOM).exp());
        self.set_zoom(Zoom::Scale(scale), cx);
        cx.stop_propagation();
    }

    fn pinch(&mut self, event: &PinchEvent, _: &mut Window, cx: &mut Context<Self>) {
        let scale = scaled(self.scale(), 1. + event.delta);
        self.set_zoom(Zoom::Scale(scale), cx);
        cx.stop_propagation();
    }

    pub(super) fn key_down(
        &mut self,
        event: &KeyDownEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.keystroke.key == "space" && !event.keystroke.modifiers.modified() {
            self.desk.space_held = true;
            cx.notify();
        }
    }

    pub(super) fn key_up(&mut self, event: &KeyUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key == "space" {
            self.desk.space_held = false;
            self.desk.pan_from = None;
            cx.notify();
        }
    }

    fn start_pan(&mut self, event: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if event.button == MouseButton::Middle || self.desk.space_held {
            self.desk.pan_from = Some(event.position);
            cx.stop_propagation();
        }
    }

    fn pan(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some(from) = self.desk.pan_from else {
            return;
        };
        let lowest = self.desk.scroll.max_offset();
        let offset = self.desk.scroll.offset() + (event.position - from);
        self.desk.scroll.set_offset(point(
            offset.x.clamp(-lowest.x.max(px(0.)), px(0.)),
            offset.y.clamp(-lowest.y.max(px(0.)), px(0.)),
        ));
        self.desk.pan_from = Some(event.position);
        cx.notify();
    }

    fn end_pan(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.desk.pan_from.take().is_some() {
            cx.notify();
        }
    }

    /// The desk with every page; `previewing` adds the hint that Esc ends the preview.
    pub(super) fn render_desk(
        &mut self,
        previewing: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let laid_out = self.desk.scroll.bounds().size.width.as_f32();
        if laid_out > 0. && (laid_out - self.desk.width).abs() > 0.5 {
            self.desk.width = laid_out;
            window.request_animation_frame();
        }
        let pixels = self.scale() * PIXELS_PER_POINT;
        let widest = self
            .pages
            .iter()
            .map(|page| page.size.width * pixels)
            .fold(0., f32::max);
        let pages = v_flex()
            .id("desk-pages")
            .w(px(self.desk.width.max(widest + 2. * SIDE_ROOM)))
            .items_center()
            .pt(px(TOP))
            .pb(px(BOTTOM))
            .gap(px(GAP))
            .on_scroll(cx.listener(Self::wheel))
            .on_pinch(cx.listener(Self::pinch))
            .children(self.pages.iter().enumerate().map(|(index, page)| {
                div()
                    .id(("page", index))
                    .flex_none()
                    .shadow_lg()
                    .child(rg_page::page_view(page.clone(), pixels))
            }));
        let panning = self.desk.space_held || self.desk.pan_from.is_some();
        let desk = div()
            .id("desk")
            .size_full()
            .overflow_scroll()
            .track_scroll(&self.desk.scroll)
            .bg(cx.theme().background)
            .when(panning, gpui_kit::Styled::cursor_grab)
            .on_mouse_down(MouseButton::Left, cx.listener(Self::start_pan))
            .on_mouse_down(MouseButton::Middle, cx.listener(Self::start_pan))
            .on_mouse_move(cx.listener(Self::pan))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::end_pan))
            .on_mouse_up(MouseButton::Middle, cx.listener(Self::end_pan))
            .child(pages);
        if !previewing {
            return desk.into_any_element();
        }
        div()
            .size_full()
            .relative()
            .child(desk)
            .child(
                h_flex()
                    .absolute()
                    .bottom_6()
                    .left_0()
                    .right_0()
                    .justify_center()
                    .child(close_hint(cx)),
            )
            .into_any_element()
    }
}

/// "Press Esc to close", with the key drawn as a key.
fn close_hint(cx: &gpui_kit::App) -> impl IntoElement {
    let text = tr("Press {key} to close");
    let (before, after) = text.split_once("{key}").unwrap_or((&text, ""));
    rg_ui::buttons()
        .id("preview-hint")
        .test_support()
        .px_3()
        .py_2()
        .rounded(cx.theme().radius_lg)
        .bg(cx.theme().popover)
        .border_1()
        .border_color(cx.theme().border)
        .when(!before.trim().is_empty(), |hint| {
            hint.child(before.trim().to_owned())
        })
        .child(Kbd::new(Keystroke {
            key: "escape".into(),
            ..Keystroke::default()
        }))
        .when(!after.trim().is_empty(), |hint| {
            hint.child(after.trim().to_owned())
        })
}
