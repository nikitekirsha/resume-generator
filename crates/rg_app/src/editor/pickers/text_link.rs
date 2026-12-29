//! The address that text selected on the page links to. What is not a web address says why; the
//! address is kept when the popover closes.

use std::ops::Range;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable, IntoElement, ParentElement as _,
    Render, Styled as _, Subscription, WeakEntity, Window, div,
};
use rg_i18n::tr;
use rg_model::FieldRef;
use rg_session::{ContactInput, ContactKind};

use super::super::Editor;

/// Text of a field that a link covers or is to cover, in bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedText {
    /// The field.
    pub field: FieldRef,
    /// The text selected in it.
    pub selection: Range<usize>,
}

/// The popover of a link in a text.
pub struct TextLinkPicker {
    editor: WeakEntity<Editor>,
    text: LinkedText,
    input: Entity<InputState>,
    /// The address the text links to so far; `None` for a new link.
    opened: Option<String>,
    /// The person tried to keep what is no web address: it says why.
    checked: bool,
    _subscription: Subscription,
}

impl TextLinkPicker {
    /// The popover for `text`, which links to `opened` so far.
    pub fn new(
        editor: WeakEntity<Editor>,
        text: LinkedText,
        opened: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let address = opened.clone().unwrap_or_default();
        let input = cx.new(|cx| {
            // Set rather than given as the default, so that the caret follows the text.
            let mut field = InputState::new(window, cx).placeholder(tr("URL"));
            field.set_value(address, window, cx);
            field
        });
        let subscription = cx.subscribe_in(
            &input,
            window,
            |picker, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    picker.checked = false;
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => picker.done(window, cx),
                _ => {}
            },
        );
        Self {
            editor,
            text,
            input,
            opened,
            checked: false,
            _subscription: subscription,
        }
    }

    /// The address as typed, checked as the link of a contact is.
    fn typed(&self, cx: &App) -> ContactInput {
        ContactInput {
            kind: ContactKind::Link,
            value: self.input.read(cx).value().trim().to_owned(),
            region: None,
        }
    }

    /// What to keep as the popover closes: the text and its new address. `None` when the
    /// address is as it was or is none.
    pub fn kept(&self, cx: &App) -> Option<(LinkedText, String)> {
        let typed = self.typed(cx);
        let changed = self.opened.as_ref() != Some(&typed.value);
        (changed && typed.is_valid()).then(|| (self.text.clone(), typed.value))
    }

    /// Done or Return: the text links to the address and is edited on; an empty address takes
    /// the link away. What is no web address says so.
    fn done(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.typed(cx);
        if typed.is_blank() {
            self.close(None, window, cx);
        } else if typed.is_valid() {
            self.close(Some(&typed.value), window, cx);
        } else {
            self.checked = true;
            cx.notify();
        }
    }

    fn close(&self, address: Option<&str>, window: &mut Window, cx: &mut App) {
        let text = self.text.clone();
        self.editor
            .update(cx, |editor, cx| {
                editor.drop_picker(window, cx);
                editor.link_text(&text, address, window, cx);
                editor.edit_selection(&text.field, text.selection, window, cx);
            })
            .ok();
    }
}

impl Focusable for TextLinkPicker {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl Render for TextLinkPicker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let problem = self.checked.then(|| self.typed(cx).problem()).flatten();
        let danger = cx.theme().danger;
        v_flex()
            .gap_3()
            .child(
                v_flex()
                    .gap_2()
                    .child(
                        Input::new(&self.input)
                            .small()
                            .when(problem.is_some(), |field| field.border_color(danger)),
                    )
                    .children(
                        problem.map(|problem| div().text_xs().text_color(danger).child(problem)),
                    ),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(div().flex_1())
                    .when(self.opened.is_some(), |row| {
                        row.child(
                            Button::new("text-link-remove")
                                .outline()
                                .small()
                                .label(tr("Remove"))
                                .on_click(cx.listener(|picker, _, window, cx| {
                                    picker.close(None, window, cx);
                                })),
                        )
                    })
                    .child(
                        Button::new("text-link-done")
                            .primary()
                            .small()
                            .label(tr("Done"))
                            .on_click(cx.listener(|picker, _, window, cx| picker.done(window, cx))),
                    ),
            )
    }
}
