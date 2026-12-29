//! A line of tags: the skills of a group under the group's name, the keywords of an entry, the
//! items of a list in a row. Typing suggests terms; Return or a comma adds, Backspace in the
//! empty field removes the last tag, a tag's cross removes it and dragging a tag moves it. With
//! the field empty, Left and Right select a tag, the word keys (Option with them on macOS) move
//! it, and Backspace or Delete removes it; Return in the empty field and Tab close the popover.
//! Return in the group's name goes to the field.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{
    Backspace, Delete, IndentInline, Input, InputEvent, InputState, MoveDown, MoveLeft, MoveRight,
    MoveToNextWord, MoveToPreviousWord, MoveUp,
};
use gpui_kit::component::list::ListItem;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, TestSupportExt as _, WeakEntity, Window, div,
};
use rg_i18n::{tr, trf};
use rg_model::{FieldKind, FieldRef, NodeId};
use rg_session::{Intent, TagKind, TagLine, TagSuggestion, TextTarget, drop_before};

use super::super::Editor;
use crate::data::AppData;

/// How many suggestions show under the field.
const SUGGESTIONS: usize = 6;

/// A tag being dragged to another place in its line.
#[derive(Clone)]
struct DraggedTag {
    id: NodeId,
    text: SharedString,
}

/// What a dragged tag looks like under the pointer.
struct TagPreview(SharedString);

impl Render for TagPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Tag::secondary().small().child(self.0.clone())
    }
}

/// The tags popover of one line.
pub struct TagsPicker {
    editor: WeakEntity<Editor>,
    owner: NodeId,
    input: Entity<InputState>,
    /// The name of a skill group, typed above its skills.
    name: Option<Entity<InputState>>,
    /// Whether the keyboard starts in the name.
    naming: bool,
    /// The suggestion Return adds.
    highlighted: usize,
    /// The tag the arrow keys selected.
    selected: Option<usize>,
    _subscriptions: Vec<Subscription>,
}

impl TagsPicker {
    /// The popover for the tags of `line`; with `naming` the keyboard starts in the name of a
    /// skill group, as it does for a group without one.
    pub fn new(
        editor: WeakEntity<Editor>,
        line: &TagLine,
        naming: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder(line)));
        let mut subscriptions = vec![cx.subscribe_in(
            &input,
            window,
            |picker, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => picker.typed(window, cx),
                InputEvent::PressEnter { .. } => picker.add_highlighted(window, cx),
                _ => {}
            },
        )];
        let name = (line.kind == TagKind::Skills).then(|| {
            let label = line.label.clone().unwrap_or_default();
            cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(tr("Group"))
                    .default_value(label)
            })
        });
        let unnamed = line
            .label
            .as_deref()
            .is_none_or(|label| label.trim().is_empty());
        if let Some(name) = &name {
            subscriptions.push(cx.subscribe_in(
                name,
                window,
                |picker, name, event: &InputEvent, window, cx| match event {
                    InputEvent::Change => {
                        let value = name.read(cx).value().to_string();
                        picker.rename(value, window, cx);
                    }
                    InputEvent::PressEnter { .. } => {
                        picker.input.update(cx, |input, cx| input.focus(window, cx));
                    }
                    _ => {}
                },
            ));
        }
        Self {
            editor,
            owner: line.owner.clone(),
            input,
            naming: name.is_some() && (naming || unnamed),
            name,
            highlighted: 0,
            selected: None,
            _subscriptions: subscriptions,
        }
    }

    /// Stores `value` as the name of the skill group, as the open version shows it.
    fn rename(&mut self, value: String, window: &mut Window, cx: &mut Context<Self>) {
        let field = FieldRef::new(self.owner.clone(), FieldKind::GroupLabel);
        self.editor
            .update(cx, |editor, cx| {
                let target = editor
                    .session()
                    .editable_field(&field)
                    .map_or(TextTarget::Shared, |shown| shown.target());
                editor.apply(
                    Intent::SetText {
                        field,
                        value: value.into(),
                        target,
                    },
                    window,
                    cx,
                );
            })
            .ok();
    }

    /// The line as the open version shows it now.
    fn line(&self, cx: &App) -> Option<TagLine> {
        let editor = self.editor.upgrade()?;
        editor.read(cx).session().tag_line(&self.owner)
    }

    /// What Return would add for the text typed.
    fn suggestions(&self, cx: &App) -> Vec<TagSuggestion> {
        let typed = self.input.read(cx).value();
        let vocabulary = cx.global::<AppData>().settings().editing.suggest_values;
        self.line(cx).map_or_else(Vec::new, |line| {
            line.suggestions(&typed, SUGGESTIONS, vocabulary)
        })
    }

    /// The field changed: text before a comma becomes tags.
    fn typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.highlighted = 0;
        self.selected = None;
        let value = self.input.read(cx).value().to_string();
        if let Some((done, rest)) = value.rsplit_once(',') {
            for text in done.split(',') {
                self.add(text, window, cx);
            }
            let rest = rest.trim_start().to_owned();
            self.input
                .update(cx, |input, cx| input.set_value(rest, window, cx));
        }
        cx.notify();
    }

    /// Adds the highlighted suggestion, or the text as typed.
    fn add_highlighted(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let suggestions = self.suggestions(cx);
        if suggestions.is_empty() && self.input.read(cx).value().trim().is_empty() {
            self.close(window, cx);
            return;
        }
        let text = suggestions.get(self.highlighted).map_or_else(
            || self.input.read(cx).value().to_string(),
            |suggestion| suggestion.text().to_owned(),
        );
        self.add(&text, window, cx);
        self.clear(window, cx);
    }

    /// Adds the suggestion `text` and empties the field.
    fn pick(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.add(text, window, cx);
        self.clear(window, cx);
        self.input.update(cx, |input, cx| input.focus(window, cx));
    }

    fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.highlighted = 0;
        self.input
            .update(cx, |input, cx| input.set_value("", window, cx));
        cx.notify();
    }

    /// Adds the tag `text` at the end of the line, unless it is empty or there already.
    fn add(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(line) = self.line(cx) else {
            return;
        };
        self.editor
            .update(cx, |editor, cx| {
                let added = editor.session().add_tag(&line, text);
                editor.after(added, window, cx);
            })
            .ok();
    }

    /// Closes the popover.
    fn close(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.editor
            .update(cx, |editor, cx| editor.drop_picker(window, cx))
            .ok();
    }

    /// Moves the selected tag one place left or right (`right`).
    fn move_selected(&mut self, right: bool, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(index), Some(line)) = (self.selected, self.line(cx)) else {
            return;
        };
        let Some(target) = (if right {
            index.checked_add(1)
        } else {
            index.checked_sub(1)
        })
        .filter(|target| *target < line.tags.len()) else {
            return;
        };
        let node = line.tags[index].id.clone();
        let intent = if right {
            Intent::MoveDown { node }
        } else {
            Intent::MoveUp { node }
        };
        self.editor
            .update(cx, |editor, cx| editor.apply(intent, window, cx))
            .ok();
        self.selected = Some(target);
    }

    /// Left and Right with the field empty: the tag before or after the selected one is
    /// selected, the last one first; past the last one none is.
    fn select_beside(&mut self, right: bool, count: usize) {
        self.selected = match (self.selected, right) {
            (None, false) => count.checked_sub(1),
            (None, true) => None,
            (Some(index), false) => Some(index.saturating_sub(1)),
            (Some(index), true) => Some(index + 1).filter(|next| *next < count),
        };
    }

    /// Removes the tag `id`.
    fn remove(&mut self, id: NodeId, window: &mut Window, cx: &mut Context<Self>) {
        self.editor
            .update(cx, |editor, cx| {
                editor.apply(Intent::Remove { node: id }, window, cx);
            })
            .ok();
        cx.notify();
    }

    /// Moves the tag `dragged` to where it was dropped, on the tag `target`.
    fn drop_on(
        &mut self,
        dragged: &NodeId,
        target: &NodeId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(line) = self.line(cx) else {
            return;
        };
        let order: Vec<NodeId> = line.tags.iter().map(|tag| tag.id.clone()).collect();
        if let Some(before) = drop_before(&order, dragged, target) {
            let node = dragged.clone();
            self.editor
                .update(cx, |editor, cx| {
                    editor.apply(Intent::MoveBefore { node, before }, window, cx);
                })
                .ok();
        }
        cx.notify();
    }

    /// Up and Down pick a suggestion.
    fn highlight(&mut self, down: bool, cx: &mut Context<Self>) {
        let count = self.suggestions(cx).len();
        if count == 0 {
            return;
        }
        self.highlighted = if down {
            (self.highlighted + 1) % count
        } else {
            (self.highlighted + count - 1) % count
        };
        cx.stop_propagation();
        cx.notify();
    }

    /// With the field empty, Left and Right select the tag beside the selected one.
    fn select(&mut self, right: bool, cx: &mut Context<Self>) {
        let count = self.line(cx).map_or(0, |line| line.tags.len());
        if !self.input.read(cx).value().is_empty() || count == 0 {
            return;
        }
        if right && self.selected.is_none() {
            return;
        }
        self.select_beside(right, count);
        cx.stop_propagation();
        cx.notify();
    }

    /// With a tag selected, the keys that move by a word move it.
    fn move_by_key(&mut self, right: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.is_none() || !self.input.read(cx).value().is_empty() {
            return;
        }
        self.move_selected(right, window, cx);
        cx.stop_propagation();
        cx.notify();
    }

    /// With the field empty, Backspace removes the selected tag or the last one, and Delete
    /// the selected one.
    fn remove_by_key(&mut self, backspace: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.input.read(cx).value().is_empty() {
            return;
        }
        let tags = self.line(cx).map_or_else(Vec::new, |line| line.tags);
        let removed = match self.selected.take() {
            Some(index) => tags.get(index),
            None if backspace => tags.last(),
            None => None,
        };
        if let Some(tag) = removed {
            self.remove(tag.id.clone(), window, cx);
        }
        cx.stop_propagation();
    }

    /// The tags with their crosses, each one draggable onto another.
    fn render_tags(
        line: &TagLine,
        selected: Option<usize>,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let accent = cx.theme().drag_border;
        let ring = cx.theme().ring;
        h_flex()
            .flex_wrap()
            .gap_1()
            .children(line.tags.iter().enumerate().map(|(index, tag)| {
                let dragged = DraggedTag {
                    id: tag.id.clone(),
                    text: tag.text.clone().into(),
                };
                let (target, removed) = (tag.id.clone(), tag.id.clone());
                div()
                    .id(("tag", index))
                    .test_support()
                    .rounded(cx.theme().radius)
                    .when(selected == Some(index), |tag| {
                        tag.border_1().border_color(ring)
                    })
                    .on_drag(dragged, |tag, _, _, cx| {
                        let text = tag.text.clone();
                        cx.new(|_| TagPreview(text))
                    })
                    .drag_over::<DraggedTag>(move |style, _, _, _| {
                        style.border_l_2().border_color(accent)
                    })
                    .on_drop(
                        cx.listener(move |picker, dragged: &DraggedTag, window, cx| {
                            picker.drop_on(&dragged.id, &target, window, cx);
                        }),
                    )
                    .child(
                        Tag::secondary().small().child(
                            h_flex()
                                .gap_1()
                                .items_center()
                                .child(tag.text.clone())
                                .child(
                                    Button::new(("tag-remove", index))
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::X)
                                        .tooltip(trf("Remove {name}", &[("name", &tag.text)]))
                                        .on_click(cx.listener(move |picker, _, window, cx| {
                                            picker.remove(removed.clone(), window, cx);
                                        })),
                                ),
                        ),
                    )
            }))
    }

    /// The suggestions for what is typed, the highlighted one selected.
    fn render_suggestions(&self, cx: &Context<Self>) -> impl IntoElement {
        v_flex().children(self.suggestions(cx).into_iter().enumerate().map(
            |(index, suggestion)| {
                let label = match &suggestion {
                    TagSuggestion::Term(text) => text.clone(),
                    TagSuggestion::New(text) => trf("Add \"{name}\" as new", &[("name", text)]),
                };
                let text = suggestion.text().to_owned();
                ListItem::new(("tag-suggestion", index))
                    .selected(index == self.highlighted)
                    .child(label)
                    .on_click(cx.listener(move |picker, _, window, cx| {
                        picker.pick(&text, window, cx);
                    }))
            },
        ))
    }
}

/// The hint in the empty field: what a tag of `line` is.
fn placeholder(line: &TagLine) -> String {
    match line.kind {
        TagKind::Skills => tr("Add a skill"),
        TagKind::Keywords => tr("Add a keyword"),
        TagKind::Items => tr("Add an item"),
    }
    .into_owned()
}

/// The heading of the popover: the line's label, else what its tags are.
fn heading(line: &TagLine) -> String {
    match &line.label {
        Some(label) if !label.trim().is_empty() => label.clone(),
        _ => match line.kind {
            TagKind::Skills => tr("Skills"),
            TagKind::Keywords => tr("Keywords"),
            TagKind::Items => tr("Items"),
        }
        .into_owned(),
    }
}

impl Focusable for TagsPicker {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match &self.name {
            Some(name) if self.naming => name.focus_handle(cx),
            _ => self.input.focus_handle(cx),
        }
    }
}

impl Render for TagsPicker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(line) = self.line(cx) else {
            return v_flex().into_any_element();
        };
        let top = match &self.name {
            Some(name) => Input::new(name).small().into_any_element(),
            None => rg_ui::heading(heading(&line), cx).into_any_element(),
        };
        v_flex()
            .gap_3()
            .child(top)
            .child(Self::render_tags(&line, self.selected, cx))
            .child(
                div()
                    .capture_action(cx.listener(|picker, _: &MoveUp, _, cx| {
                        picker.highlight(false, cx);
                    }))
                    .capture_action(cx.listener(|picker, _: &MoveDown, _, cx| {
                        picker.highlight(true, cx);
                    }))
                    .capture_action(cx.listener(|picker, _: &MoveLeft, _, cx| {
                        picker.select(false, cx);
                    }))
                    .capture_action(cx.listener(|picker, _: &MoveRight, _, cx| {
                        picker.select(true, cx);
                    }))
                    .capture_action(cx.listener(|picker, _: &MoveToPreviousWord, window, cx| {
                        picker.move_by_key(false, window, cx);
                    }))
                    .capture_action(cx.listener(|picker, _: &MoveToNextWord, window, cx| {
                        picker.move_by_key(true, window, cx);
                    }))
                    .capture_action(cx.listener(|picker, _: &Backspace, window, cx| {
                        picker.remove_by_key(true, window, cx);
                    }))
                    .capture_action(cx.listener(|picker, _: &Delete, window, cx| {
                        picker.remove_by_key(false, window, cx);
                    }))
                    .capture_action(cx.listener(|picker, _: &IndentInline, window, cx| {
                        picker.close(window, cx);
                        cx.stop_propagation();
                    }))
                    .child(Input::new(&self.input).small()),
            )
            .child(self.render_suggestions(cx))
            .into_any_element()
    }
}
