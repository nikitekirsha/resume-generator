//! The controls of the blocks on the page: which block is under the pointer, what its handle
//! and the toolbar of its entry or section do, and dragging a block to another place. A
//! surface stays while the pointer travels from its block across the gap onto it, and the
//! block under the pointer changes outward only after a short pause.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::{Bounds, Context, Pixels, Point, Task, Window, point, px, size};
use rg_i18n::{tr, trf};
use rg_model::{FieldRef, NodeId};
use rg_session::{BlockKind, DropPlace, Intent, OwnTextMark, PageBlock, PageBlocks};

use super::Editor;
use super::pickers::PickerKind;
use super::zoom::PIXELS_PER_POINT;
use crate::commands::{DeleteBlock, DuplicateEntry};
use crate::dialogs;

/// How long the controls of a block stay after the pointer left it.
const HOVER_GRACE: Duration = Duration::from_millis(150);
/// The room left of a block where its handle is, in pixels.
pub(super) const HANDLE_REACH: f32 = 48.;
/// How far the pointer moves with the handle held before the block is dragged, in pixels.
const DRAG_START: f32 = 4.;

/// The block under the pointer, the surfaces drawn for it and a block being dragged.
#[derive(Default)]
pub struct PageControls {
    /// The blocks of the pages as last laid out.
    pub blocks: PageBlocks,
    /// The innermost block under the pointer, whose handle shows.
    pub hovered: Option<PageBlock>,
    /// A block being dragged by its handle.
    pub drag: Option<BlockDrag>,
    /// Where the toolbar and the handle were painted last frame, in the window, with the gap
    /// between the toolbar and its block.
    pub surfaces: Rc<RefCell<Vec<Bounds<Pixels>>>>,
    /// The fields the open version rewrote for itself, marked in the margin.
    pub own: Vec<OwnTextMark>,
    /// The block the pointer moves to once the pause is over.
    pending: Option<(Option<PageBlock>, Task<()>)>,
}

/// A block dragged by its handle and where it would land.
pub struct BlockDrag {
    /// The block.
    pub block: PageBlock,
    /// Where the handle was pressed, in the window.
    from: Point<Pixels>,
    /// Where it lands when let go; `None` until the pointer moved.
    pub place: Option<DropPlace>,
}

impl PageControls {
    /// The controls of pages whose blocks are `blocks` and whose own texts are `own`, with
    /// nothing under the pointer.
    pub fn new(blocks: PageBlocks, own: Vec<OwnTextMark>) -> Self {
        Self {
            blocks,
            own,
            ..Self::default()
        }
    }

    /// The entry or section the toolbar acts on: that of the block under the pointer.
    pub fn target(&self) -> Option<&PageBlock> {
        self.blocks.target_of(self.hovered.as_ref()?)
    }

    /// Takes the blocks of pages laid out again, keeping the block under the pointer when it is
    /// still there.
    fn read(&mut self, blocks: PageBlocks) {
        self.hovered = self
            .hovered
            .take()
            .and_then(|hovered| blocks.on_page(&hovered.node, hovered.page).cloned());
        if let Some(drag) = &self.drag
            && blocks.of(&drag.block.node).is_none()
        {
            self.drag = None;
        }
        self.blocks = blocks;
    }

    /// Whether `at`, in the window, is on the toolbar, the handle or the gap above the block.
    fn on_surface(&self, at: Point<Pixels>) -> bool {
        self.surfaces
            .borrow()
            .iter()
            .any(|bounds| bounds.contains(&at))
    }

    /// Keeps the block under the pointer as it is.
    fn keep(&mut self) {
        self.pending = None;
    }
}

impl Editor {
    /// Reads where the blocks are after the pages were laid out again.
    pub(super) fn read_blocks(&mut self) {
        let blocks = self.session().page_blocks();
        self.page_controls.read(blocks);
        let read = self.session().own_text_marks();
        self.page_controls.own = read;
    }

    /// The pointer moved to `at` on page `page` (`window_at` in the window): a dragged block
    /// finds where it lands, else the block under the pointer changes.
    pub(super) fn hover(
        &mut self,
        page: usize,
        at: rg_scene::Point,
        window_at: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        if self.picker.is_some() || self.previewing {
            return;
        }
        if let Some(drag) = &mut self.page_controls.drag {
            let travel = window_at - drag.from;
            if drag.place.is_none() && travel.x.abs().max(travel.y.abs()) < px(DRAG_START) {
                return;
            }
            let place = self
                .page_controls
                .blocks
                .drop_place(&drag.block, page, at.y);
            if place != drag.place {
                drag.place = place;
                cx.notify();
            }
            return;
        }
        if self.page_controls.on_surface(window_at) {
            self.page_controls.keep();
            return;
        }
        let reach = HANDLE_REACH / (self.scale() * PIXELS_PER_POINT);
        let under = self.page_controls.blocks.at(page, at, reach).cloned();
        self.hover_block(under, cx);
    }

    /// The pointer moved to `at` (in the window) off the pages, or off the desk.
    pub(super) fn hover_off_pages(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        if self.page_controls.on_surface(at) {
            self.page_controls.keep();
        } else if self.page_controls.drag.is_none() {
            self.hover_block(None, cx);
        }
    }

    /// Makes `under` the block under the pointer: at once for a block inside the current one or
    /// beside it, after a pause for the block around it or for none.
    fn hover_block(&mut self, under: Option<PageBlock>, cx: &mut Context<Self>) {
        let controls = &mut self.page_controls;
        match (&controls.hovered, under) {
            (Some(current), Some(under))
                if current.node == under.node && current.page == under.page =>
            {
                controls.keep();
            }
            (Some(current), Some(under)) if controls.blocks.surrounds(&under, current) => {
                self.hover_later(Some(under), cx);
            }
            (_, Some(under)) => {
                controls.keep();
                controls.hovered = Some(under);
                cx.notify();
            }
            (Some(_), None) => self.hover_later(None, cx),
            (None, None) => controls.keep(),
        }
    }

    /// Moves the pointer's block to `block` once the pause is over, unless the pointer comes
    /// back before.
    fn hover_later(&mut self, block: Option<PageBlock>, cx: &mut Context<Self>) {
        let controls = &mut self.page_controls;
        if controls
            .pending
            .as_ref()
            .is_some_and(|(pending, _)| *pending == block)
        {
            return;
        }
        let later = block.clone();
        let task = cx.spawn(async move |editor, cx| {
            cx.background_executor().timer(HOVER_GRACE).await;
            editor
                .update(cx, |editor, cx| {
                    editor.page_controls.pending = None;
                    editor.page_controls.hovered = later;
                    cx.notify();
                })
                .ok();
        });
        controls.pending = Some((block, task));
    }

    /// Forgets the block under the pointer, as when a block goes away or a picker opens.
    pub(super) fn forget_hover(&mut self) {
        self.page_controls.keep();
        self.page_controls.hovered = None;
    }

    /// Where `node`'s block is on the first page it is on: the page and the block's bounds in
    /// pixels from the page's corner at the zoom it shows at.
    pub fn block_bounds(&self, node: &NodeId) -> Option<(usize, Bounds<Pixels>)> {
        let block = self.page_controls.blocks.of(node)?;
        let pixels = self.scale() * PIXELS_PER_POINT;
        let rect = block.rect;
        Some((
            block.page,
            Bounds::new(
                point(px(rect.x * pixels), px(rect.y * pixels)),
                size(px(rect.width * pixels), px(rect.height * pixels)),
            ),
        ))
    }

    /// The entry or section the block keys act on: that of the field being edited, else the
    /// one under the pointer.
    fn key_target(&self) -> Option<PageBlock> {
        let blocks = &self.page_controls.blocks;
        let edited = self
            .editing
            .as_ref()
            .and_then(|editing| editing.block())
            .and_then(|node| blocks.of(node))
            .and_then(|block| blocks.target_of(block));
        edited.or_else(|| self.page_controls.target()).cloned()
    }

    // Toolbar

    /// Moves `block` one place up or down among its siblings.
    pub(super) fn move_block_by(
        &mut self,
        block: &PageBlock,
        down: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let node = block.node.clone();
        let intent = if down {
            Intent::MoveDown { node }
        } else {
            Intent::MoveUp { node }
        };
        self.apply(intent, window, cx);
    }

    /// Hides `block` in the open version; the other versions keep it.
    pub(super) fn hide_block(
        &mut self,
        block: &PageBlock,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.forget_hover();
        let node = block.node.clone();
        self.apply(
            Intent::SetIncluded {
                node,
                included: false,
            },
            window,
            cx,
        );
    }

    /// Copies the entry `block` below it and edits the copy's title.
    pub(super) fn duplicate_block(
        &mut self,
        block: &PageBlock,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if block.kind != BlockKind::Entry {
            return;
        }
        let node = block.node.clone();
        let done = self.session().apply(Intent::Duplicate { node });
        self.edit_created(done, window, cx);
    }

    /// Asks, then deletes the entry or section `block` from every version.
    pub(super) fn delete_block_asking(
        &mut self,
        block: &PageBlock,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let entry = match block.kind {
            BlockKind::Entry => true,
            BlockKind::Section => false,
            BlockKind::Bullet | BlockKind::Contacts => return,
        };
        let name = self.session().block_name(&block.node);
        let keys = crate::keymap::keys_text("undo", cx);
        let message = if name.is_empty() {
            trf(
                "It disappears from every version. You can undo this with {keys}.",
                &[("keys", &keys)],
            )
        } else {
            trf(
                "\"{name}\" disappears from every version. You can undo this with {keys}.",
                &[("name", &name), ("keys", &keys)],
            )
        };
        let title = if entry {
            tr("Delete this entry?")
        } else {
            tr("Delete this section?")
        };
        let node = block.node.clone();
        dialogs::confirm(
            &self.focus.clone(),
            title.into_owned(),
            message,
            tr("Delete").into_owned(),
            move |editor: &mut Editor, window, cx| {
                editor.stop_editing(window, cx);
                editor.forget_hover();
                editor.apply(Intent::Remove { node: node.clone() }, window, cx);
            },
            window,
            cx,
        );
    }

    /// The handle's plus was clicked: a bullet gets a bullet below it, an entry the next entry, a
    /// section the menu of sections to add below it, the contact line a new contact.
    pub(super) fn add_below(
        &mut self,
        block: &PageBlock,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match block.kind {
            BlockKind::Bullet => {
                let done = self.session().add_bullet_below(&block.node);
                self.edit_created(done, window, cx);
            }
            BlockKind::Entry => self.add_to(&block.section, Some(&block.node), window, cx),
            BlockKind::Section => self.open_picker(
                PickerKind::AddSection {
                    after: Some(block.node.clone()),
                },
                block.page,
                block.rect,
                window,
                cx,
            ),
            BlockKind::Contacts => self.open_picker(
                PickerKind::Contact {
                    contact: None,
                    draft: None,
                },
                block.page,
                block.rect,
                window,
                cx,
            ),
        }
    }

    /// Goes to the contact line; while the resume has no contact, the popover that adds the
    /// first one opens there.
    pub(super) fn go_to_contacts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let contacts = NodeId::contacts();
        self.go_to(Some(&contacts), cx);
        if self.outline.contacts.count > 0 {
            return;
        }
        if let Some(block) = self.page_controls.blocks.of(&contacts).cloned() {
            self.add_below(&block, window, cx);
        }
    }

    /// Adds an empty entry, group, language or item to `section` below `after` (at the end
    /// without it) and edits it.
    pub(super) fn add_to(
        &mut self,
        section: &NodeId,
        after: Option<&NodeId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let done = self.session().add_to_section(section, after);
        self.edit_created(done, window, cx);
    }

    /// Shows a change that made a node and edits that node's first field.
    pub(super) fn edit_created(
        &mut self,
        done: rg_session::Result<rg_session::Change>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let field: Option<FieldRef> = match &done {
            Ok(change) => change
                .created
                .first()
                .and_then(|node| self.session().first_field(node)),
            Err(_) => None,
        };
        self.after(done, window, cx);
        if let Some(field) = field {
            self.edit_field(&field, window, cx);
        }
    }

    // Keys

    pub(super) fn duplicate_entry(
        &mut self,
        _: &DuplicateEntry,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(block) = self.key_target() {
            self.duplicate_block(&block, window, cx);
        }
    }

    pub(super) fn delete_block(
        &mut self,
        _: &DeleteBlock,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(block) = self.key_target() {
            self.delete_block_asking(&block, window, cx);
        }
    }

    // Dragging

    /// The main button went down on the handle of `block`: a drag may start.
    pub(super) fn grab_block(
        &mut self,
        block: PageBlock,
        from: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.page_controls.drag = Some(BlockDrag {
            block,
            from,
            place: None,
        });
        cx.notify();
    }

    /// The main button went up: a dragged block lands where the line shows; a grip let go
    /// where it was pressed leaves the block where it is.
    pub(super) fn release_block(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(drag) = self.page_controls.drag.take() else {
            return;
        };
        match drag.place {
            Some(place) => {
                let node = drag.block.node.clone();
                self.apply(
                    Intent::MoveBefore {
                        node,
                        before: place.before,
                    },
                    window,
                    cx,
                );
            }
            None => cx.notify(),
        }
    }
}
