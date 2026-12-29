//! The link of an entry: one every language shares, or an own one for the open language. What is
//! not a web address says why; the link is kept when the popover closes.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable, IntoElement, ParentElement as _,
    Render, Styled as _, Subscription, WeakEntity, Window, div,
};
use rg_i18n::{tr, trf};
use rg_model::NodeId;
use rg_session::{ContactInput, ContactKind, EntryLink, Intent, LinkScope};

use super::super::Editor;

/// The popover of the link of an entry.
pub struct EntryLinkPicker {
    editor: WeakEntity<Editor>,
    entry: NodeId,
    input: Entity<InputState>,
    /// The links the entry has so far.
    opened: EntryLink,
    /// The open language by name; `None` in a resume of one language, which needs no own link.
    language: Option<String>,
    /// Whether the address typed is the open language's own.
    own: bool,
    /// The person tried to keep what is no web address: it says why.
    checked: bool,
    _subscription: Subscription,
}

impl EntryLinkPicker {
    /// The popover for `entry`, which has the links `opened` so far.
    pub fn new(
        editor: WeakEntity<Editor>,
        entry: NodeId,
        opened: EntryLink,
        language: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let own = opened.own.is_some();
        let address = opened.own.clone().or_else(|| opened.shared.clone());
        let input = cx.new(|cx| {
            // Set rather than given as the default, so that the caret follows the text.
            let mut field = InputState::new(window, cx).placeholder(tr("URL"));
            field.set_value(address.unwrap_or_default(), window, cx);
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
            entry,
            input,
            opened,
            language,
            own,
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

    /// The change that gives the entry the link `address`.
    fn change(&self, address: String) -> Intent {
        Intent::SetEntryLink {
            entry: self.entry.clone(),
            link: Some(address),
            scope: if self.own {
                LinkScope::OwnToLanguage
            } else {
                LinkScope::Shared
            },
        }
    }

    /// What to change as the popover closes. `None` when nothing was changed in it, or what was
    /// typed is no web address.
    pub fn kept(&self, cx: &App) -> Option<Intent> {
        let typed = self.typed(cx);
        let scoped = if self.own {
            &self.opened.own
        } else {
            &self.opened.shared
        };
        let changed = self.own != self.opened.own.is_some()
            || scoped.as_deref().unwrap_or_default() != typed.value;
        (changed && (typed.is_blank() || typed.is_valid())).then(|| self.change(typed.value))
    }

    /// Done or Return: the entry gets the link; an empty address takes it away. What is no web
    /// address says so.
    fn done(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.typed(cx);
        if typed.is_blank() || typed.is_valid() {
            self.close(self.kept(cx), window, cx);
        } else {
            self.checked = true;
            cx.notify();
        }
    }

    fn close(&self, change: Option<Intent>, window: &mut Window, cx: &mut App) {
        self.editor
            .update(cx, |editor, cx| {
                editor.drop_picker(window, cx);
                if let Some(change) = change {
                    editor.apply(change, window, cx);
                }
            })
            .ok();
    }

    /// Gives the open language an own link, which starts as the one shown, or takes it back to
    /// the shared one.
    fn set_own(&mut self, own: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.own == own {
            return;
        }
        self.own = own;
        self.checked = false;
        let address = if own {
            self.opened.own.clone()
        } else {
            Some(self.opened.shared.clone().unwrap_or_default())
        };
        self.input.update(cx, |input, cx| {
            if let Some(address) = address {
                input.set_value(address, window, cx);
            }
            input.focus(window, cx);
        });
        cx.notify();
    }
}

impl Focusable for EntryLinkPicker {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl Render for EntryLinkPicker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let problem = self.checked.then(|| self.typed(cx).problem()).flatten();
        let danger = cx.theme().danger;
        let picker = cx.entity().downgrade();
        let own_switch = self.language.as_ref().map(|language| {
            rg_ui::switch_row(
                "entry-link-own",
                trf("Own link for {language}", &[("language", language)]).into(),
                Some(tr("Other languages keep the shared link").into()),
                self.own,
                move |own, window, cx| {
                    picker
                        .update(cx, |picker, cx| picker.set_own(own, window, cx))
                        .ok();
                },
                cx,
            )
        });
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
            .children(own_switch)
            .child(
                h_flex()
                    .gap_2()
                    .child(div().flex_1())
                    .when(!self.own && self.opened.shared.is_some(), |row| {
                        row.child(
                            Button::new("entry-link-remove")
                                .outline()
                                .small()
                                .label(tr("Remove"))
                                .on_click(cx.listener(|picker, _, window, cx| {
                                    let change = picker.change(String::new());
                                    picker.close(Some(change), window, cx);
                                })),
                        )
                    })
                    .child(
                        Button::new("entry-link-done")
                            .primary()
                            .small()
                            .label(tr("Done"))
                            .on_click(cx.listener(|picker, _, window, cx| picker.done(window, cx))),
                    ),
            )
    }
}
