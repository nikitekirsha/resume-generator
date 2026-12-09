//! A contact of the header: an email address, a phone number formatted as it is typed, or a
//! link. What is not a value of its kind says why; a contact is kept when the popover closes.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable, IntoElement, ParentElement as _,
    Render, Styled as _, Subscription, WeakEntity, Window, div,
};
use rg_i18n::{tr, trf};
use rg_model::NodeId;
use rg_session::{ContactInput, ContactKind, Intent, phone_region_choices};

use super::super::Editor;

/// The kinds the popover offers, in the order of its tabs.
const KINDS: [ContactKind; 3] = [ContactKind::Email, ContactKind::Phone, ContactKind::Link];

/// The contact popover.
pub struct ContactPicker {
    editor: WeakEntity<Editor>,
    contact: Option<NodeId>,
    kind: ContactKind,
    input: Entity<InputState>,
    region: String,
    /// What the popover showed when it opened; nothing is stored while it is unchanged, so a
    /// new contact's start alone is not kept.
    opened: Option<ContactInput>,
    /// The person tried to keep a value that is not one of its kind: it says why.
    checked: bool,
    /// The contact was removed; nothing is kept on closing.
    removed: bool,
    _subscriptions: Vec<Subscription>,
}

impl ContactPicker {
    /// The popover for the contact `contact`, or for a new one, showing `opened`: the stored
    /// contact, or what a new one starts as. Phone numbers without a country code are read in
    /// `region`.
    pub fn new(
        editor: WeakEntity<Editor>,
        contact: Option<NodeId>,
        opened: Option<ContactInput>,
        region: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (kind, value) = opened
            .as_ref()
            .map_or((ContactKind::Email, String::new()), |input| {
                (input.kind, input.value.clone())
            });
        let input = cx.new(|cx| {
            // Set rather than given as the default, so that the caret follows the text.
            let mut field = InputState::new(window, cx).placeholder(placeholder(kind));
            field.set_value(value, window, cx);
            field
        });
        let subscriptions = vec![cx.subscribe_in(
            &input,
            window,
            |picker, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => picker.typed(window, cx),
                InputEvent::PressEnter { .. } => picker.done(window, cx),
                _ => {}
            },
        )];
        Self {
            editor,
            contact,
            kind,
            input,
            region: opened
                .as_ref()
                .and_then(|input| input.region.clone())
                .unwrap_or(region),
            opened,
            checked: false,
            removed: false,
            _subscriptions: subscriptions,
        }
    }

    /// The contact as typed.
    fn typed_input(&self, cx: &App) -> ContactInput {
        ContactInput {
            kind: self.kind,
            value: self.input.read(cx).value().to_string(),
            region: Some(self.region.clone()),
        }
    }

    /// What to keep as the popover closes: the contact edited (`None` for a new one) and what
    /// was typed. `None` when it was removed, left as it was, or nothing was typed.
    pub fn kept(&self, cx: &App) -> Option<(Option<NodeId>, ContactInput)> {
        let input = self.typed_input(cx);
        let unchanged = self.opened.as_ref().is_some_and(|opened| {
            opened.kind == input.kind && opened.value.trim() == input.value.trim()
        });
        (!self.removed && !unchanged && !input.is_blank()).then(|| (self.contact.clone(), input))
    }

    /// The text changed: a phone number takes its international form once it is a number.
    fn typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.checked = false;
        let input = self.typed_input(cx);
        if let Some(formatted) = input.formatted()
            && formatted != input.value
        {
            self.input
                .update(cx, |field, cx| field.set_value(formatted, window, cx));
        }
        cx.notify();
    }

    /// Another kind was chosen.
    fn choose(&mut self, kind: ContactKind, window: &mut Window, cx: &mut Context<Self>) {
        self.kind = kind;
        self.checked = false;
        self.input.update(cx, |input, cx| {
            input.set_placeholder(placeholder(kind), window, cx);
            input.focus(window, cx);
        });
        self.typed(window, cx);
    }

    /// Done or Return: the popover closes and keeps the contact, unless it is not a value of
    /// its kind, which it then says.
    fn done(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = self.typed_input(cx);
        if !input.is_blank() && !input.is_valid() {
            self.checked = true;
            cx.notify();
            return;
        }
        let kept = self.kept(cx);
        self.removed = true;
        self.editor
            .update(cx, |editor, cx| {
                editor.drop_picker(window, cx);
                if let Some((contact, input)) = kept {
                    editor.save_contact(contact.as_ref(), &input, window, cx);
                }
            })
            .ok();
    }

    /// Removes the contact and closes the popover.
    fn remove(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(contact) = self.contact.clone() else {
            return;
        };
        self.removed = true;
        self.editor
            .update(cx, |editor, cx| {
                editor.drop_picker(window, cx);
                editor.apply(Intent::Remove { node: contact }, window, cx);
            })
            .ok();
    }
}

/// The hint in the empty field of `kind`.
fn placeholder(kind: ContactKind) -> String {
    match kind {
        ContactKind::Email => tr("Address"),
        ContactKind::Phone => tr("Number"),
        ContactKind::Link => tr("URL"),
    }
    .into_owned()
}

impl Focusable for ContactPicker {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl Render for ContactPicker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let input = self.typed_input(cx);
        let problem = self.checked.then(|| input.problem()).flatten();
        let danger = cx.theme().danger;
        let selected = KINDS
            .iter()
            .position(|kind| *kind == self.kind)
            .unwrap_or(0);
        let region = phone_region_choices()
            .into_iter()
            .find(|region| region.code.eq_ignore_ascii_case(&self.region))
            .map_or_else(|| self.region.clone(), |region| region.name);
        v_flex()
            .gap_3()
            .child(
                TabBar::new("contact-kind")
                    .segmented()
                    .small()
                    .selected_index(selected)
                    .on_click(cx.listener(|picker, index: &usize, window, cx| {
                        if let Some(kind) = KINDS.get(*index) {
                            picker.choose(*kind, window, cx);
                        }
                    }))
                    .child(Tab::new().label(tr("Email")).flex_1())
                    .child(Tab::new().label(tr("Phone")).flex_1())
                    .child(Tab::new().label(tr("Link")).flex_1()),
            )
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
                    )
                    .when(self.kind == ContactKind::Phone, |body| {
                        body.child(rg_ui::caption(
                            trf(
                                "{region} · formatted as international. Typing 0151... also works.",
                                &[("region", &region)],
                            ),
                            cx,
                        ))
                    }),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(div().flex_1())
                    .when(self.contact.is_some(), |row| {
                        row.child(
                            Button::new("contact-remove")
                                .outline()
                                .small()
                                .label(tr("Remove"))
                                .on_click(cx.listener(|picker, _, window, cx| {
                                    picker.remove(window, cx);
                                })),
                        )
                    })
                    .child(
                        Button::new("contact-done")
                            .primary()
                            .small()
                            .label(tr("Done"))
                            .on_click(cx.listener(|picker, _, window, cx| picker.done(window, cx))),
                    ),
            )
    }
}
