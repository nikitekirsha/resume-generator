//! Editing text in place on the page. A click puts the caret in the field under it; the text
//! the person types changes the field's text here at once and goes to the session as one
//! intent per change, which the session joins into one undo step per field; the page is laid
//! out again before the next frame, and the caret, the selection and the field's outline are
//! read from that layout. Keys that change the document's structure (Return, Backspace in an
//! empty bullet, moving, pasting lines) ask the session for an intent of their own.

use std::ops::Range;
use std::time::Duration;

use gpui_kit::{
    Bounds, ClipboardEntry, ClipboardItem, Context, EntityInputHandler, Pixels, Point, Task,
    UTF16Selection, Window, point, px,
};
use rg_model::{FieldKind, FieldRef, NodeId, StyledText};
use rg_page::keys::{Copy, Cut, Delete, MoveCaret, Paste, SelectAll};
use rg_page::{Deletion, FieldOnPage, FieldText, TextMarks};
use rg_scene::SourceTarget;
use rg_scene::hit::{TextPosition, hit_test_on_line, image_at};
use rg_session::{BulletEnd, EditableField, Intent, TextTarget, pastes_as_bullets};

use super::pickers::LinkedText;
use super::zoom::PIXELS_PER_POINT;
use super::{Editor, PickerKind, lock};
use crate::commands::{
    LineBreak, MoveBlockDown, MoveBlockUp, NextField, PreviousField, Return, StopEditing,
    ToggleBold, ToggleOwnText,
};
use crate::notices::show_failure;

/// How long the caret stays shown, and then hidden, while it blinks.
const BLINK: Duration = Duration::from_millis(500);
/// How long typing pauses before the outline, the status bar and the inspector catch up.
const VIEWS_PAUSE: Duration = Duration::from_millis(300);

/// The field being edited and its text as the person sees it.
pub struct Editing {
    field: EditableField,
    text: FieldText,
    /// The pointer is down and drags a selection.
    dragging: bool,
}

impl Editing {
    /// The field.
    pub fn field(&self) -> &FieldRef {
        &self.field.field
    }

    /// The text with its selection and what an input method composes.
    pub fn text(&self) -> &FieldText {
        &self.text
    }

    /// Whether the text is the open version's own rather than the one every version shares.
    pub fn is_own(&self) -> bool {
        self.field.own
    }

    /// Whether the field is a bullet's text.
    pub fn is_bullet(&self) -> bool {
        self.field.bullet().is_some()
    }

    /// The bullet or the entry the field belongs to, if it belongs to one.
    pub fn block(&self) -> Option<&NodeId> {
        self.field.block.as_ref()
    }

    /// Whether the pointer is still making the selection.
    pub fn is_dragging(&self) -> bool {
        self.dragging
    }

    fn target(&self) -> SourceTarget {
        SourceTarget::Field {
            field: self.field.field.clone(),
        }
    }
}

/// The caret of the field being edited.
pub(super) struct CaretState {
    /// Whether it shows now: it blinks.
    pub shown: bool,
    /// The desk scrolls it into view before the next frame.
    pub reveal: bool,
    /// Turns it on and off.
    blink: Task<()>,
}

impl Default for CaretState {
    fn default() -> Self {
        Self {
            shown: true,
            reveal: false,
            blink: Task::ready(()),
        }
    }
}

/// Where the caret goes in a field that editing moves to.
enum Caret {
    /// This selection, from its anchor to the caret.
    Select(Range<usize>),
    /// Before the first character.
    Start,
    /// After the last character.
    End,
    /// This many bytes before the end.
    BeforeEnd(usize),
}

impl Editor {
    /// The field being edited on the page, if any.
    pub fn editing(&self) -> Option<&Editing> {
        self.editing.as_ref()
    }

    /// Starts editing the person's name with the caret in it, as a new resume opens.
    pub fn edit_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = FieldRef::new(NodeId::header(), FieldKind::Name);
        self.start_editing(&name, Caret::End, window, cx);
    }

    /// Where byte `offset` of `field` is on its page: the page and the middle of the caret
    /// there, in pixels from the page's corner at the zoom it shows at.
    pub fn page_point(
        &mut self,
        field: &FieldRef,
        offset: usize,
    ) -> Option<(usize, Point<Pixels>)> {
        let target = SourceTarget::Field {
            field: field.clone(),
        };
        let pixels = self.scale() * PIXELS_PER_POINT;
        let mut session = lock(&self.session);
        let document = &session.page().document;
        let (page, rect) = FieldOnPage {
            document,
            target: &target,
        }
        .caret(offset)?;
        let middle = rect.y + rect.height / 2.;
        Some((page, point(px(rect.x * pixels), px(middle * pixels))))
    }

    /// Where the value `value` of `node` (an entry's dates, a contact) shows: its page and the
    /// middle of its first line, in pixels from the page's corner at the zoom it shows at.
    pub fn value_point(
        &mut self,
        node: &NodeId,
        value: rg_scene::ValueKind,
    ) -> Option<(usize, Point<Pixels>)> {
        let target = SourceTarget::Value {
            node: node.clone(),
            value,
        };
        let pixels = self.scale() * PIXELS_PER_POINT;
        let (page, rect) = rg_scene::hit::lines(&lock(&self.session).page().document, &target)
            .into_iter()
            .next()?;
        let middle = point(
            px((rect.x + rect.width / 2.) * pixels),
            px((rect.y + rect.height / 2.) * pixels),
        );
        Some((page, middle))
    }

    /// The marks of the field being edited, as the page lays its text out now.
    pub(super) fn text_marks(&mut self) -> Option<TextMarks> {
        let editing = self.editing.as_ref()?;
        let target = editing.target();
        let wide = editing.is_bullet() || editing.field.multiline;
        let mut session = lock(&self.session);
        let layout = session.page();
        let field = FieldOnPage {
            document: &layout.document,
            target: &target,
        };
        Some(TextMarks::of(
            &editing.text,
            field,
            wide.then_some(layout.report.text_column),
        ))
    }

    /// Starts editing `field` with the caret at the end of its text.
    pub(super) fn edit_field(
        &mut self,
        field: &FieldRef,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.start_editing(field, Caret::End, window, cx);
    }

    /// Starts editing `field` with the caret where `caret` says, or opens the picker the field
    /// is edited in; nothing happens when the open version does not show the field.
    fn start_editing(
        &mut self,
        field: &FieldRef,
        caret: Caret,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let picker = self.session().field_picker(field);
        if let Some(picker) = picker {
            self.open_field_picker(picker, field, None, window, cx);
            return;
        }
        let Some(shown) = self.session().editable_field(field) else {
            return;
        };
        let length = shown.text.len();
        let selection = match caret {
            Caret::Select(range) => range,
            Caret::Start => 0..0,
            Caret::End => length..length,
            Caret::BeforeEnd(bytes) => {
                let at = length.saturating_sub(bytes);
                at..at
            }
        };
        self.session().set_editing(Some(field.clone()));
        self.editing = Some(Editing {
            text: FieldText::new(shown.text.clone(), selection),
            field: shown,
            dragging: false,
        });
        self.desk.pages_stale = true;
        self.text_focus.focus(window, cx);
        self.sync_pointer_hiding(cx);
        self.caret_moved(window, cx);
    }

    /// Ends editing; the text typed so far is in the session already.
    pub(super) fn stop_editing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.editing.take().is_none() {
            return;
        }
        self.session().set_editing(None);
        self.desk.pages_stale = true;
        self.caret.blink = Task::ready(());
        if self.text_focus.is_focused(window) {
            self.focus.focus(window, cx);
        }
        self.sync_pointer_hiding(cx);
        cx.notify();
    }

    /// After a change the session made (undo, a design change, a structural key), takes the
    /// text it holds for the field, and goes to the bullet above when the page no longer shows
    /// the field.
    pub(super) fn follow_session(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editing) = &self.editing else {
            return;
        };
        let field = editing.field.field.clone();
        let previous = editing.field.previous_bullet.clone();
        let found = self.session().editable_field(&field);
        match found {
            Some(shown) => {
                let Some(editing) = &mut self.editing else {
                    return;
                };
                if &shown.text != editing.text.text() {
                    editing.text.reset(shown.text.clone());
                }
                editing.field = shown;
            }
            None => match previous {
                Some(bullet) => {
                    let field = FieldRef::new(bullet, FieldKind::Bullet);
                    self.start_editing(&field, Caret::End, window, cx);
                }
                None => self.stop_editing(window, cx),
            },
        }
    }

    /// Sends the text of the field to the session after it changed here.
    fn text_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editing) = &self.editing else {
            return;
        };
        let intent = Intent::SetText {
            field: editing.field.field.clone(),
            value: editing.text.text().clone(),
            target: editing.field.target(),
        };
        let found = self.session().apply(intent);
        if let Err(error) = found {
            show_failure(&error.message(), window, cx);
            self.follow_session(window, cx);
        }
        self.desk.pages_stale = true;
        self.views_later(window, cx);
        window.invalidate_character_coordinates();
        self.caret_moved(window, cx);
    }

    /// Shows the caret where it is now: solid for a moment, then blinking, and in view.
    fn caret_moved(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.caret.shown = true;
        self.caret.reveal = true;
        self.caret.blink = if cx.reduce_motion() {
            Task::ready(())
        } else {
            cx.spawn_in(window, async move |editor, cx| {
                loop {
                    cx.background_executor().timer(BLINK).await;
                    let blinked = editor.update(cx, |editor, cx| {
                        editor.caret.shown = !editor.caret.shown;
                        cx.notify();
                    });
                    if blinked.is_err() {
                        break;
                    }
                }
            })
        };
        cx.notify();
    }

    /// Reads the outline, the status bar and the inspector again once typing pauses.
    fn views_later(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.views_later = cx.spawn_in(window, async move |editor, cx| {
            cx.background_executor().timer(VIEWS_PAUSE).await;
            editor.update_in(cx, Self::refresh_views).ok();
        });
    }

    /// Applies a change that is more than typing and goes on editing where `next` says.
    fn structural(
        &mut self,
        done: rg_session::Result<Option<(FieldRef, Caret)>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match done {
            Ok(next) => {
                self.refresh(window, cx);
                match next {
                    Some((field, caret)) => self.start_editing(&field, caret, window, cx),
                    None => self.stop_editing(window, cx),
                }
            }
            Err(error) => {
                show_failure(&error.message(), window, cx);
                self.refresh(window, cx);
            }
        }
    }

    // Pointer

    /// A press of the main button at `at` (points from the corner of page `page`), the
    /// `clicks`-th in a row; with `extend` the selection grows from where it was. A press on
    /// something that is not a text field ends editing.
    pub(super) fn press(
        &mut self,
        page: usize,
        at: rg_scene::Point,
        clicks: usize,
        extend: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_picker(window, cx);
        let photo = image_at(&self.session().page().document, page, at).map(|image| image.rect);
        if let Some(photo) = photo {
            self.open_picker(PickerKind::Photo, page, photo, window, cx);
            return;
        }
        let hit = hit_test_on_line(&self.session().page().document, page, at);
        let (field, offset) = match hit {
            Some(TextPosition {
                target: SourceTarget::Field { field },
                offset,
            }) => (field, offset),
            Some(TextPosition {
                target: SourceTarget::Value { node, value },
                ..
            }) => {
                self.open_value_picker(page, node, value, window, cx);
                return;
            }
            None => {
                self.stop_editing(window, cx);
                return;
            }
        };
        let picker = self.session().field_picker(&field);
        if let Some(picker) = picker {
            self.open_field_picker(picker, &field, Some(page), window, cx);
            return;
        }
        let offset = usize::try_from(offset).unwrap_or(0);
        match &mut self.editing {
            Some(editing) if editing.field.field == field => {
                if extend {
                    let anchor = editing.text.anchor();
                    editing.text.select(anchor, offset);
                } else {
                    editing.text.click(offset, clicks);
                }
                editing.dragging = true;
                self.caret_moved(window, cx);
            }
            _ => {
                let mut text = FieldText::default();
                let found = self.session().editable_field(&field);
                if let Some(shown) = found {
                    text = FieldText::new(shown.text, 0..0);
                    text.click(offset, clicks);
                }
                let selection = text.anchor()..text.head();
                self.start_editing(&field, Caret::Select(selection), window, cx);
                if let Some(editing) = &mut self.editing {
                    editing.dragging = true;
                }
            }
        }
    }

    /// The pointer moved to `at` on page `page`: with the button down the selection runs from
    /// where it started to the position nearest to it; else the pointer shows whether text is
    /// under it.
    pub(super) fn pointer_moved(
        &mut self,
        page: usize,
        at: rg_scene::Point,
        cx: &mut Context<Self>,
    ) {
        let dragging = self
            .editing
            .as_ref()
            .is_some_and(|editing| editing.dragging);
        if !dragging {
            let over = {
                let mut session = self.session();
                let document = &session.page().document;
                image_at(document, page, at).is_none()
                    && matches!(
                        hit_test_on_line(document, page, at),
                        Some(TextPosition {
                            target: SourceTarget::Field { .. },
                            ..
                        })
                    )
            };
            if over != self.desk.over_text {
                self.desk.over_text = over;
                cx.notify();
            }
            return;
        }
        let Some(editing) = &self.editing else {
            return;
        };
        let target = editing.target();
        let mut session = lock(&self.session);
        let layout = session.page();
        let near = FieldOnPage {
            document: &layout.document,
            target: &target,
        }
        .offset_near(page, at);
        if let (Some(offset), Some(editing)) = (near, &mut self.editing) {
            let anchor = editing.text.anchor();
            if editing.text.head() != offset {
                editing.text.select(anchor, offset);
                self.caret.reveal = true;
                self.caret.shown = true;
                cx.notify();
            }
        }
    }

    /// The main button went up: a drag ends.
    pub(super) fn released(&mut self, cx: &mut Context<Self>) {
        if let Some(editing) = self.editing.as_mut().filter(|editing| editing.dragging) {
            editing.dragging = false;
            cx.notify();
        }
    }

    /// A press anywhere in the editor: one outside the desk ends editing.
    pub(super) fn pressed_anywhere(
        &mut self,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.editing.is_some() && !self.desk.bounds().contains(&at) {
            self.stop_editing(window, cx);
        }
    }

    // Keys

    pub(super) fn move_caret(
        &mut self,
        action: &MoveCaret,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editing) = &self.editing else {
            return;
        };
        let target = editing.target();
        let mut session = lock(&self.session);
        let layout = session.page();
        let field = FieldOnPage {
            document: &layout.document,
            target: &target,
        };
        if let Some(editing) = &mut self.editing {
            editing
                .text
                .move_caret(action.to, action.select, Some(field));
        }
        drop(session);
        window.invalidate_character_coordinates();
        self.caret_moved(window, cx);
    }

    pub(super) fn delete(&mut self, action: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editing) = &self.editing else {
            return;
        };
        let text = &editing.text;
        let at_start = text.is_collapsed() && text.head() == 0;
        if action.0 == Deletion::Backward && at_start {
            if let Some(bullet) = editing.field.bullet().filter(|_| text.text().is_empty()) {
                let bullet = bullet.clone();
                let done = self.session().remove_empty_bullet(&bullet).map(|next| {
                    next.map(|(bullet, end)| {
                        let caret = match end {
                            BulletEnd::Start => Caret::Start,
                            BulletEnd::End => Caret::End,
                        };
                        (FieldRef::new(bullet, FieldKind::Bullet), caret)
                    })
                });
                self.structural(done, window, cx);
            }
            return;
        }
        let target = editing.target();
        let mut session = lock(&self.session);
        let layout = session.page();
        let field = FieldOnPage {
            document: &layout.document,
            target: &target,
        };
        let changed = self
            .editing
            .as_mut()
            .is_some_and(|editing| editing.text.delete(action.0, Some(field)));
        drop(session);
        if changed {
            self.text_changed(window, cx);
        }
    }

    pub(super) fn select_all(
        &mut self,
        _: &SelectAll,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(editing) = &mut self.editing {
            editing.text.select_all();
            self.caret_moved(window, cx);
        }
    }

    pub(super) fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(editing) = &self.editing
            && !editing.text.is_collapsed()
        {
            cx.write_to_clipboard(copied(&editing.text));
        }
    }

    pub(super) fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editing) = &mut self.editing else {
            return;
        };
        if editing.text.is_collapsed() {
            return;
        }
        cx.write_to_clipboard(copied(&editing.text));
        editing.text.replace_selection("");
        self.text_changed(window, cx);
    }

    /// Pastes the clipboard's text: several lines into a bullet make several bullets; a field
    /// without line breaks gets spaces for them. Text copied on the page keeps its styles where
    /// the field takes them.
    pub(super) fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = cx.read_from_clipboard() else {
            return;
        };
        let Some(pasted) = item.text() else {
            return;
        };
        let Some(editing) = &mut self.editing else {
            return;
        };
        if pasted.is_empty() {
            return;
        }
        if let Some(bullet) = editing
            .field
            .bullet()
            .filter(|_| pastes_as_bullets(&pasted))
        {
            let text = editing.text.text();
            let selection = editing.text.selection();
            let part = |range| text.slice(range).unwrap_or_default();
            let after = part(selection.end..text.len());
            let end = after.len();
            let intent = Intent::PasteIntoBullet {
                bullet: bullet.clone(),
                before: part(0..selection.start),
                pasted,
                after,
                target: editing.field.target(),
            };
            let bullet = bullet.clone();
            let done = self.session().apply(intent).map(|change| {
                let last = change.created.last().cloned().unwrap_or(bullet);
                Some((
                    FieldRef::new(last, FieldKind::Bullet),
                    Caret::BeforeEnd(end),
                ))
            });
            self.structural(done, window, cx);
            return;
        }
        let styled = match item.entries() {
            [ClipboardEntry::String(copied)] if editing.field().field.is_styled() => {
                copied.metadata_json::<StyledText>()
            }
            _ => None,
        };
        let styled = styled
            .filter(|styled| styled.as_str() == pasted)
            .filter(|_| editing.field.multiline || !pasted.contains(['\r', '\n']));
        if let Some(styled) = styled {
            editing
                .text
                .replace_styled(editing.text.selection(), &styled);
        } else {
            let pasted = typed(&pasted, editing.field.multiline);
            editing.text.replace_selection(&pasted);
        }
        self.text_changed(window, cx);
    }

    /// Return: in a bullet the next bullet (see [`rg_session::Session::return_in_bullet`]);
    /// elsewhere the end of editing.
    pub(super) fn press_return(&mut self, _: &Return, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editing) = &self.editing else {
            return;
        };
        let Some(bullet) = editing.field.bullet().cloned() else {
            self.stop_editing(window, cx);
            return;
        };
        let text = editing.text.text().clone();
        let selection = editing.text.selection();
        let target = editing.field.target();
        let done = self
            .session()
            .return_in_bullet(&bullet, &text, selection, target)
            .map(|next| Some((FieldRef::new(next, FieldKind::Bullet), Caret::Start)));
        self.structural(done, window, cx);
    }

    /// Shift+Return: a line break in a field that allows them, else as Return.
    pub(super) fn line_break(
        &mut self,
        _: &LineBreak,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match &mut self.editing {
            Some(editing) if editing.field.multiline => {
                editing.text.replace_selection("\n");
                self.text_changed(window, cx);
            }
            _ => self.press_return(&Return, window, cx),
        }
    }

    pub(super) fn next_field(
        &mut self,
        _: &NextField,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.neighbour_field(true, window, cx);
    }

    pub(super) fn previous_field(
        &mut self,
        _: &PreviousField,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.neighbour_field(false, window, cx);
    }

    fn neighbour_field(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editing) = &self.editing else {
            return;
        };
        let found = self
            .session()
            .neighbour_field(&editing.field.field, forward);
        if let Some(field) = found {
            self.start_editing(&field, Caret::Start, window, cx);
        }
    }

    pub(super) fn end_editing(
        &mut self,
        _: &StopEditing,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.editing.is_none() {
            // Nothing is edited: Esc does what it does in the editor.
            cx.propagate();
            return;
        }
        self.stop_editing(window, cx);
    }

    pub(super) fn move_block_up(
        &mut self,
        _: &MoveBlockUp,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.move_block(|node| Intent::MoveUp { node }, window, cx);
    }

    pub(super) fn move_block_down(
        &mut self,
        _: &MoveBlockDown,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.move_block(|node| Intent::MoveDown { node }, window, cx);
    }

    /// Moves the bullet or the entry being edited; the caret stays where it is in its text.
    fn move_block(
        &mut self,
        intent: impl FnOnce(NodeId) -> Intent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(block) = self.editing.as_ref().and_then(|e| e.field.block.clone()) else {
            return;
        };
        let moved = self.session().apply(intent(block));
        self.after(moved, window, cx);
        self.caret_moved(window, cx);
    }

    /// Makes the selected text bold, or no longer bold; with nothing selected, what is typed
    /// next. A field whose look is the theme's stays as it is.
    pub(super) fn toggle_bold(
        &mut self,
        _: &ToggleBold,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editing) = self
            .editing
            .as_mut()
            .filter(|editing| editing.field.field.field.is_styled())
        else {
            return;
        };
        if editing.text.toggle_bold() {
            self.text_changed(window, cx);
        }
        // A press on the toolbar's button took the keyboard.
        self.text_focus.focus(window, cx);
    }

    /// Links `text` to `address`, or takes its link away.
    pub(super) fn link_text(
        &mut self,
        text: &LinkedText,
        address: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(shown) = self.session().editable_field(&text.field) else {
            return;
        };
        let target = shown.target();
        let mut linked = FieldText::new(shown.text, text.selection.clone());
        linked.set_link(address);
        let intent = Intent::SetText {
            field: text.field.clone(),
            value: linked.text().clone(),
            target,
        };
        self.apply(intent, window, cx);
    }

    /// Goes on editing `field` with `selection` selected.
    pub(super) fn edit_selection(
        &mut self,
        field: &FieldRef,
        selection: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.start_editing(field, Caret::Select(selection), window, cx);
    }

    /// Makes the field's text the open version's own, or gives it back to the shared text.
    pub(super) fn toggle_own_text(
        &mut self,
        _: &ToggleOwnText,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editing) = &self.editing else {
            return;
        };
        let field = editing.field.field.clone();
        if editing.field.own {
            self.back_to_shared(&field, window, cx);
            return;
        }
        if editing.text.text().is_empty() {
            return;
        }
        let intent = Intent::SetText {
            field,
            value: editing.text.text().clone(),
            target: TextTarget::OwnToVersion,
        };
        let done = self.session().apply(intent);
        self.after(done, window, cx);
    }

    /// The page shows the bounds of the text `range` of the field being edited, in the window.
    fn window_bounds(&mut self, range: &Range<usize>) -> Option<Bounds<Pixels>> {
        let editing = self.editing.as_ref()?;
        let target = editing.target();
        let pixels = self.scale() * PIXELS_PER_POINT;
        let mut session = lock(&self.session);
        let layout = session.page();
        let field = FieldOnPage {
            document: &layout.document,
            target: &target,
        };
        let (page, rect) = field
            .range(range)
            .into_iter()
            .next()
            .or_else(|| field.caret(range.start))?;
        let origin = self.desk.page_origin(page)?;
        Some(rg_page::scaled(&rect, origin, pixels))
    }
}

impl EntityInputHandler for Editor {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let editing = self.editing.as_ref()?;
        Some(editing.text.text_for_utf16(range, adjusted))
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let text = &self.editing.as_ref()?.text;
        Some(UTF16Selection {
            range: text.range_to_utf16(&text.selection()),
            reversed: text.head() < text.anchor(),
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let text = &self.editing.as_ref()?.text;
        text.marked().map(|marked| text.range_to_utf16(&marked))
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(editing) = &mut self.editing {
            editing.text.unmark();
            cx.notify();
        }
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editing) = &mut self.editing else {
            return;
        };
        let text = typed(text, editing.field.multiline);
        editing.text.insert(range, &text);
        self.text_changed(window, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editing) = &mut self.editing else {
            return;
        };
        let text = typed(text, editing.field.multiline);
        editing.text.compose(range, &text, selected);
        self.text_changed(window, cx);
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let bytes = self.editing.as_ref()?.text.range_from_utf16(&range);
        self.window_bounds(&bytes)
    }

    fn character_index_for_point(
        &mut self,
        at: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let target = self.editing.as_ref()?.target();
        let pixels = self.scale() * PIXELS_PER_POINT;
        let (page, local) = self.desk.on_page(at)?;
        let mut session = lock(&self.session);
        let layout = session.page();
        let offset = FieldOnPage {
            document: &layout.document,
            target: &target,
        }
        .offset_at(
            page,
            rg_scene::Point::new(local.x.as_f32() / pixels, local.y.as_f32() / pixels),
        )?;
        Some(self.editing.as_ref()?.text.to_utf16(offset))
    }

    fn accepts_text_input(&self, _: &mut Window, _: &mut Context<Self>) -> bool {
        self.editing.is_some()
    }
}

/// The selected text for the clipboard; other apps get it plain, the page with its styles.
fn copied(text: &FieldText) -> ClipboardItem {
    let selected = text.selected();
    let plain = selected.to_string();
    if selected.is_styled() {
        ClipboardItem::new_string_with_json_metadata(plain, selected)
    } else {
        ClipboardItem::new_string(plain)
    }
}

/// Text typed into a field: line breaks become spaces where the field allows none.
fn typed(text: &str, multiline: bool) -> String {
    if multiline {
        text.to_owned()
    } else {
        without_line_breaks(text)
    }
}

fn without_line_breaks(text: &str) -> String {
    text.replace(['\r', '\n'], " ")
}
