//! A language and its level ("English", "C1"). Each keystroke is stored at once; Return in the
//! language goes to the level, Return in the level closes the popover.

use gpui_kit::component::Sizable as _;
use gpui_kit::component::form::{field, v_form};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable, IntoElement, ParentElement as _,
    Render, Subscription, WeakEntity, Window,
};
use rg_i18n::tr;
use rg_model::{FieldKind, FieldRef, NodeId};
use rg_session::{Intent, TextTarget};

use super::super::Editor;

/// The popover of one language item.
pub struct LanguagePicker {
    editor: WeakEntity<Editor>,
    item: NodeId,
    language: Entity<InputState>,
    level: Entity<InputState>,
    at_level: bool,
    _subscriptions: Vec<Subscription>,
}

impl LanguagePicker {
    /// The popover for the language `item`, which shows `texts` (the language and the level);
    /// with `at_level` the keyboard starts in the level.
    pub fn new(
        editor: WeakEntity<Editor>,
        item: NodeId,
        texts: (String, String),
        at_level: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = |text: String, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| InputState::new(window, cx).default_value(text))
        };
        let language = input(texts.0, window, cx);
        let level = input(texts.1, window, cx);
        let subscriptions = vec![
            cx.subscribe_in(
                &language,
                window,
                |picker, input, event: &InputEvent, window, cx| match event {
                    InputEvent::Change => {
                        let value = input.read(cx).value().to_string();
                        picker.store(FieldKind::Language, value, window, cx);
                    }
                    InputEvent::PressEnter { .. } => {
                        picker.level.update(cx, |level, cx| level.focus(window, cx));
                    }
                    _ => {}
                },
            ),
            cx.subscribe_in(
                &level,
                window,
                |picker, input, event: &InputEvent, window, cx| match event {
                    InputEvent::Change => {
                        let value = input.read(cx).value().to_string();
                        picker.store(FieldKind::Level, value, window, cx);
                    }
                    InputEvent::PressEnter { .. } => picker.close(window, cx),
                    _ => {}
                },
            ),
        ];
        Self {
            editor,
            item,
            language,
            level,
            at_level,
            _subscriptions: subscriptions,
        }
    }

    /// Stores `value` as the text of the item's field `kind`, as the open version shows it.
    fn store(&mut self, kind: FieldKind, value: String, window: &mut Window, cx: &mut App) {
        let field = FieldRef::new(self.item.clone(), kind);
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

    fn close(&self, window: &mut Window, cx: &mut App) {
        self.editor
            .update(cx, |editor, cx| editor.drop_picker(window, cx))
            .ok();
    }
}

impl Focusable for LanguagePicker {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        if self.at_level {
            self.level.focus_handle(cx)
        } else {
            self.language.focus_handle(cx)
        }
    }
}

impl Render for LanguagePicker {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        v_form()
            .child(
                field()
                    .label(tr("Language").into_owned())
                    .child(Input::new(&self.language).small()),
            )
            .child(
                field()
                    .label(tr("Level").into_owned())
                    .child(Input::new(&self.level).small()),
            )
    }
}
