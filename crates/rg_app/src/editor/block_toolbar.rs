//! What the page draws for the block under the pointer: a dashed outline around the entry or
//! section the toolbar acts on, the handle beside the block, the toolbar above the outline,
//! and the line where a dragged block lands.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::separator::Separator;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, ThemeStyled as _, h_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Bounds, Context, InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent,
    ParentElement as _, Pixels, SharedString, StatefulInteractiveElement as _, Styled,
    TestSupportExt as _, canvas, div, px,
};
use rg_i18n::{tr, trf};
use rg_model::{BodyKind, FieldKind, FieldRef};
use rg_scene::{Rect, SourceTarget, ValueKind};
use rg_session::{BlockKind, PageBlock};

use super::Editor;
use super::pickers::PickerKind;
use crate::commands::{
    CONTEXT, DeleteBlock, DuplicateEntry, MoveBlockDown, MoveBlockUp, PAGE_CONTEXT,
};

/// The handle's width with its two parts: the plus, and the grip or the contacts' look.
const HANDLE_WIDTH: f32 = 36.;
/// The handle's height.
const HANDLE_HEIGHT: f32 = 22.;
/// The room between the handle and its block.
const HANDLE_GAP: f32 = 4.;
/// The room between the toolbar and the outline under it.
const TOOLBAR_GAP: f32 = 4.;
/// How far the dashed outline sits outside its block.
const OUTLINE_INSET: f32 = 3.;
/// How strong the dashed outline is.
const OUTLINE_OPACITY: f32 = 0.6;
/// The thickness of the line where a dragged block lands.
const DROP_LINE: f32 = 2.;

/// `rect` in pixels from its page's corner at `pixels` per point.
fn scaled(rect: Rect, pixels: f32) -> (f32, f32, f32, f32) {
    (
        rect.x * pixels,
        rect.y * pixels,
        rect.width * pixels,
        rect.height * pixels,
    )
}

impl Editor {
    /// The outline, the handle, the toolbar and the drop line that fall on page `page`.
    pub(super) fn block_controls_on(
        &self,
        page: usize,
        pixels: f32,
        cx: &Context<Self>,
    ) -> Vec<AnyElement> {
        // Over the desk being dragged they would catch the pointer and keep it from letting go.
        if self.picker.is_some() || self.text_toolbar_shows() || self.pans() {
            return Vec::new();
        }
        let controls = &self.page_controls;
        let mut elements = Vec::new();
        if let Some(drag) = &controls.drag {
            if drag.block.page == page {
                elements.push(outline(drag.block.rect, pixels, cx));
            }
            if let Some(place) = drag.place.as_ref().filter(|place| place.page == page) {
                elements.push(drop_line(place.line, pixels, cx));
            }
        }
        let target = controls.target().filter(|target| target.page == page);
        if controls.drag.is_none()
            && let Some(target) = target
        {
            elements.push(outline(target.rect, pixels, cx));
            elements.push(self.toolbar(target, pixels, cx));
        }
        if let Some(hovered) = controls.hovered.as_ref().filter(|block| block.page == page) {
            elements.push(self.handle(hovered, pixels, cx));
        }
        elements
    }

    /// Records where a surface was painted, with `below` pixels under it, so the pointer can
    /// travel over it without the block under it taking over.
    fn surface_marker(&self, below: f32) -> impl IntoElement {
        let surfaces = self.page_controls.surfaces.clone();
        canvas(
            move |bounds: Bounds<Pixels>, _, _| {
                let mut reach = bounds;
                reach.size.height += px(below);
                surfaces.borrow_mut().push(reach);
            },
            |_, (), _, _| {},
        )
        .absolute()
        .size_full()
    }

    /// The handle beside `block`: its plus adds below, its grip drags the block. The contact
    /// block's handle adds a contact and, in place of a grip, opens how the contacts show.
    fn handle(&self, block: &PageBlock, pixels: f32, cx: &Context<Self>) -> AnyElement {
        let (x, y, _, _) = scaled(block.rect, pixels);
        let adds_only = block.kind == BlockKind::Contacts;
        let width = HANDLE_WIDTH;
        let add_tip = SharedString::from(if adds_only {
            tr("Add a contact").into_owned()
        } else {
            tr("Add below").into_owned()
        });
        let muted = cx.theme().muted_foreground;
        let hover = cx.theme().foreground.opacity(rg_ui::FLOATING_HOVER);
        let part = |id: &'static str| {
            h_flex()
                .id(id)
                .test_support()
                .h_full()
                .flex_1()
                .justify_center()
                .items_center()
                .rounded(cx.theme().radius)
                .text_color(muted)
                .hover(move |style| style.bg(hover))
        };
        let added = block.clone();
        let add = part("block-handle-add")
            .cursor_pointer()
            .child(Icon::new(IconName::Plus).xsmall())
            .tooltip(move |window, cx| Tooltip::new(add_tip.clone()).build(window, cx))
            // The press is the handle's, not the page's under it.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |editor, _, window, cx| {
                editor.add_below(&added, window, cx);
            }));
        let pressed = block.clone();
        let grip = (!adds_only).then(|| {
            part("block-handle-grip")
                .cursor_grab()
                .child(Icon::new(IconName::GripVertical).xsmall())
                .tooltip(|window, cx| {
                    Tooltip::new(tr("Drag to move").into_owned()).build(window, cx)
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |editor, event: &MouseDownEvent, _, cx| {
                        editor.grab_block(pressed.clone(), event.position, cx);
                        cx.stop_propagation();
                    }),
                )
        });
        let looked = block.clone();
        let look = adds_only.then(|| {
            part("block-handle-look")
                .cursor_pointer()
                .child(Icon::new(IconName::SlidersHorizontal).xsmall())
                .tooltip(|window, cx| {
                    Tooltip::new(
                        tr("How the contacts show: in a row, one per line or in columns")
                            .into_owned(),
                    )
                    .build(window, cx)
                })
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |editor, _, window, cx| {
                    editor.open_picker(
                        PickerKind::ContactsLook,
                        looked.page,
                        looked.rect,
                        window,
                        cx,
                    );
                }))
        });
        h_flex()
            .id("block-handle")
            .test_support()
            .absolute()
            .left(px(x - width - HANDLE_GAP))
            .top(px(y))
            .w(px(width))
            .h(px(HANDLE_HEIGHT))
            .occlude()
            .popover_style(cx)
            .child(add)
            .children(grip)
            .children(look)
            .child(self.surface_marker(0.))
            .into_any_element()
    }

    /// The toolbar above the entry or section `target`, at its right edge.
    fn toolbar(&self, target: &PageBlock, pixels: f32, cx: &Context<Self>) -> AnyElement {
        let (x, y, width, _) = scaled(target.rect, pixels);
        let entry = target.kind == BlockKind::Entry;
        let version = self.location().1.to_owned();
        let button = |id: &'static str, icon: IconName| {
            rg_ui::floating_button(Button::new(id).icon(icon), cx)
        };
        let act =
            |act: fn(&mut Editor, &PageBlock, &mut gpui_kit::Window, &mut Context<Editor>)| {
                let block = target.clone();
                cx.listener(move |editor, _, window, cx| act(editor, &block, window, cx))
            };
        let add = Self::add_label(target).map(|label| (label, target.clone()));
        let bar = h_flex()
            .id("block-toolbar")
            .test_support()
            .absolute()
            .bottom_0()
            .right_0()
            .occlude()
            .popover_style(cx)
            .p_1()
            .gap_1()
            .child(
                button("block-move-up", IconName::ChevronUp)
                    .tooltip_with_action(tr("Move up"), &MoveBlockUp, Some(PAGE_CONTEXT))
                    .on_click(act(|editor, block, window, cx| {
                        editor.move_block_by(block, false, window, cx);
                    })),
            )
            .child(
                button("block-move-down", IconName::ChevronDown)
                    .tooltip_with_action(tr("Move down"), &MoveBlockDown, Some(PAGE_CONTEXT))
                    .on_click(act(|editor, block, window, cx| {
                        editor.move_block_by(block, true, window, cx);
                    })),
            )
            .child(
                button("block-hide", IconName::EyeOff)
                    .tooltip(trf("Hide in \"{version}\" only", &[("version", &version)]))
                    .on_click(act(Editor::hide_block)),
            )
            .child(
                button("block-settings", IconName::SlidersHorizontal)
                    .tooltip(tr(
                        "Section settings: how the items show, the label before keywords",
                    ))
                    .on_click(act(Editor::open_section_settings)),
            )
            .children(entry.then(|| Self::link_button(target, cx)))
            .child(
                button("block-duplicate", IconName::Copy)
                    .tooltip_with_action(
                        if entry {
                            tr("Duplicate this entry")
                        } else {
                            tr("Duplicate this section")
                        },
                        &DuplicateEntry,
                        Some(CONTEXT),
                    )
                    .disabled(!entry)
                    .when(!entry, Styled::cursor_default)
                    .on_click(act(Editor::duplicate_block)),
            )
            .child(
                button("block-delete", IconName::Trash)
                    .tooltip_with_action(
                        if entry {
                            tr("Delete this entry")
                        } else {
                            tr("Delete this section")
                        },
                        &DeleteBlock,
                        Some(CONTEXT),
                    )
                    .on_click(act(Editor::delete_block_asking)),
            )
            .when_some(add, |bar, (label, block)| {
                bar.child(Separator::vertical().h_5()).child(
                    rg_ui::floating_button(
                        Button::new("block-add").icon(IconName::Plus).label(label),
                        cx,
                    )
                    .on_click(cx.listener(move |editor, _, window, cx| {
                        let after = (block.kind == BlockKind::Entry).then_some(&block.node);
                        editor.add_to(&block.section, after, window, cx);
                    })),
                )
            })
            .child(self.surface_marker(TOOLBAR_GAP + OUTLINE_INSET));
        div()
            .absolute()
            .left(px(x))
            .top(px(y - OUTLINE_INSET - TOOLBAR_GAP))
            .w(px(width))
            .h_0()
            .child(bar)
            .into_any_element()
    }

    /// The toolbar's button that opens the link of the entry `target`.
    fn link_button(target: &PageBlock, cx: &Context<Self>) -> Button {
        let block = target.clone();
        rg_ui::floating_button(Button::new("block-link").icon(IconName::Link), cx)
            .tooltip(tr("Link of this entry"))
            .on_click(cx.listener(move |editor, _, window, cx| {
                editor.open_entry_link(&block, window, cx);
            }))
    }

    /// Opens the link of the entry `block`, hanging under the link, or under the line it would
    /// be on.
    fn open_entry_link(
        &mut self,
        block: &PageBlock,
        window: &mut gpui_kit::Window,
        cx: &mut Context<Self>,
    ) {
        let kind = PickerKind::EntryLink {
            entry: block.node.clone(),
        };
        let node = &block.node;
        let link = SourceTarget::Value {
            node: node.clone(),
            value: ValueKind::Link,
        };
        let texts = [FieldKind::Place, FieldKind::Title, FieldKind::Organization].map(|field| {
            SourceTarget::Field {
                field: FieldRef::new(node.clone(), field),
            }
        });
        let anchor = std::iter::once(link)
            .chain(texts)
            .find_map(|target| self.anchor_of(&target, block.page))
            .unwrap_or(block.rect);
        self.open_picker(kind, block.page, anchor, window, cx);
    }

    /// Opens the settings of the section of `block`, hanging from the section's top.
    fn open_section_settings(
        &mut self,
        block: &PageBlock,
        window: &mut gpui_kit::Window,
        cx: &mut Context<Self>,
    ) {
        let section = self
            .page_controls
            .blocks
            .on_page(&block.section, block.page)
            .cloned()
            .unwrap_or_else(|| block.clone());
        let top = Rect::new(section.rect.x, section.rect.y, section.rect.width, 0.);
        let kind = PickerKind::SectionSettings {
            section: block.section.clone(),
        };
        self.open_picker(kind, section.page, top, window, cx);
    }

    /// The label of the toolbar's button that adds what the section of `target` holds; `None`
    /// for a text section.
    fn add_label(target: &PageBlock) -> Option<String> {
        let body = match target.kind {
            BlockKind::Entry => BodyKind::Entries,
            _ => target.body?,
        };
        let label = match body {
            BodyKind::Entries => tr("Add an entry"),
            BodyKind::SkillGroups => tr("Add a group"),
            BodyKind::Languages => tr("Add a language"),
            BodyKind::Items => tr("Add an item"),
            BodyKind::Prose => return None,
        };
        Some(label.into_owned())
    }
}

/// The dashed outline around a block.
pub(super) fn outline(rect: Rect, pixels: f32, cx: &Context<Editor>) -> AnyElement {
    let (x, y, width, height) = scaled(rect, pixels);
    div()
        .absolute()
        .left(px(x - OUTLINE_INSET))
        .top(px(y - OUTLINE_INSET))
        .w(px(width + 2. * OUTLINE_INSET))
        .h(px(height + 2. * OUTLINE_INSET))
        .rounded(cx.theme().radius)
        .border_1()
        .border_dashed()
        .border_color(cx.theme().primary.opacity(OUTLINE_OPACITY))
        .into_any_element()
}

/// The line where a dragged block lands.
fn drop_line(line: Rect, pixels: f32, cx: &Context<Editor>) -> AnyElement {
    let (x, y, width, _) = scaled(line, pixels);
    div()
        .absolute()
        .left(px(x))
        .top(px(y - DROP_LINE / 2.))
        .w(px(width))
        .h(px(DROP_LINE))
        .rounded(px(DROP_LINE))
        .bg(cx.theme().drag_border)
        .into_any_element()
}
