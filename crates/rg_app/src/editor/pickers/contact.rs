//! A contact of the header: an email address, a phone number formatted as it is typed, a
//! link, or text such as a city, which is then edited on the page. A phone number is read in the country chosen beside it, which a number typed with
//! its calling code chooses itself. What is not a value of its kind says why; a contact is
//! kept when the popover closes.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::list::ListItem;
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::component::separator::Separator;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable, IntoElement, ParentElement as _,
    Pixels, Render, SharedString, Styled as _, Subscription, WeakEntity, Window, div, px,
};
use rg_i18n::{tr, trf};
use rg_model::{NodeId, example_national_phone};
use rg_session::{ContactInput, ContactKind, Intent, language_name, phone_region_choices};
use rg_ui::{Choice, Choices};

use super::super::Editor;

/// The kinds the popover offers, in the order of its tabs.
const KINDS: [ContactKind; 4] = [
    ContactKind::Email,
    ContactKind::Phone,
    ContactKind::Link,
    ContactKind::Text,
];
/// The width of the country select beside a phone number; its list is as wide as its names.
const COUNTRY_WIDTH: f32 = 112.;

/// The countries a phone number can be read in, by name with their calling codes.
type Countries = Choices<SharedString>;

/// The contact popover.
pub struct ContactPicker {
    editor: WeakEntity<Editor>,
    contact: Option<NodeId>,
    kind: ContactKind,
    input: Entity<InputState>,
    /// The country a phone number is read in, an ISO 3166 code.
    region: String,
    country: Entity<SelectState<Countries>>,
    /// The width the country list needs to show every name whole.
    countries_width: Pixels,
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
    /// `region` until another country is chosen.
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
        let region = opened
            .as_ref()
            .and_then(|input| input.region.clone())
            .unwrap_or(region);
        let countries: Countries = phone_region_choices()
            .into_iter()
            .map(|region| {
                Choice::new(SharedString::from(region.code), region.label).short(region.short)
            })
            .collect();
        let countries_width = countries.list_width(window).max(px(COUNTRY_WIDTH));
        let country = cx.new(|cx| {
            let mut select = SelectState::new(countries, None, window, cx).searchable(true);
            select.set_selected_value(&SharedString::from(region.clone()), window, cx);
            select
        });
        let subscriptions = vec![
            cx.subscribe_in(
                &input,
                window,
                |picker, _, event: &InputEvent, window, cx| match event {
                    InputEvent::Change => picker.typed(window, cx),
                    InputEvent::PressEnter { .. } => picker.done(window, cx),
                    _ => {}
                },
            ),
            cx.subscribe_in(
                &country,
                window,
                |picker, _, event: &SelectEvent<Countries>, window, cx| {
                    let SelectEvent::Confirm(Some(code)) = event else {
                        return;
                    };
                    picker.choose_country(code.to_string(), window, cx);
                },
            ),
        ];
        Self {
            editor,
            contact,
            kind,
            input,
            region,
            country,
            countries_width,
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

    /// The text changed: a number typed with its calling code chooses its country, and a phone
    /// number takes its international form once it is a number.
    fn typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.checked = false;
        let mut input = self.typed_input(cx);
        if let Some(named) = input.named_region() {
            self.country.update(cx, |select, cx| {
                select.set_selected_value(&SharedString::from(named.clone()), window, cx);
            });
            input.region = Some(named.clone());
            self.region = named;
        }
        if let Some(formatted) = input.formatted()
            && formatted != input.value
        {
            self.input
                .update(cx, |field, cx| field.set_value(formatted, window, cx));
        }
        cx.notify();
    }

    /// Another country was chosen: what was typed is read again as a number there, and the
    /// keyboard goes back to the number once the list has closed.
    fn choose_country(&mut self, region: String, window: &mut Window, cx: &mut Context<Self>) {
        let reread = self.typed_input(cx).in_region(&region);
        self.region = region;
        self.input.update(cx, |field, cx| {
            if field.value() != reread.value.as_str() {
                field.set_value(reread.value, window, cx);
            }
        });
        self.typed(window, cx);
        let input = self.input.clone();
        window.defer(cx, move |window, cx| {
            input.update(cx, |field, cx| field.focus(window, cx));
        });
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

    /// Hides the contact in the open version, or leaves it out of the open language in every
    /// version, and closes the popover; what was typed is kept first.
    fn hide(&mut self, in_language: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(contact) = self.contact.clone() else {
            return;
        };
        let kept = self.kept(cx);
        self.removed = true;
        self.editor
            .update(cx, |editor, cx| {
                editor.drop_picker(window, cx);
                if let Some((stored, input)) = kept {
                    editor.save_contact(stored.as_ref(), &input, window, cx);
                }
                let intent = if in_language {
                    let lang = editor.session().language().clone();
                    Intent::SetShownInLanguage {
                        node: contact,
                        lang,
                        shown: false,
                    }
                } else {
                    Intent::SetIncluded {
                        node: contact,
                        included: false,
                    }
                };
                editor.apply(intent, window, cx);
            })
            .ok();
    }

    /// Where the contact shows: hiding it in the open version, or in the open language in
    /// every version when the resume has several. The outline's eye brings it back. Nothing
    /// for a contact that is not stored yet.
    fn render_places(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let editor = self.contact.as_ref().and_then(|_| self.editor.upgrade())?;
        let editor = editor.read(cx);
        let language = editor.session().language_to_hide_in().map(language_name);
        let version = editor.location().1.to_owned();
        Some(Self::places(&version, language, cx))
    }

    fn places(
        version: &str,
        language: Option<String>,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        v_flex().gap_3().child(Separator::horizontal()).child(
            v_flex()
                .gap_1()
                .child(
                    ListItem::new("contact-hide-version")
                        .child(
                            h_flex()
                                .gap_2()
                                .text_sm()
                                .child(Icon::new(IconName::EyeOff).small())
                                .child(trf("Hide in \"{version}\"", &[("version", &version)])),
                        )
                        .on_click(cx.listener(|picker, _, window, cx| {
                            picker.hide(false, window, cx);
                        })),
                )
                .when_some(language, |list, language| {
                    list.child(
                        ListItem::new("contact-hide-language")
                            .child(
                                h_flex()
                                    .gap_2()
                                    .text_sm()
                                    .child(Icon::new(IconName::Languages).small())
                                    .child(trf(
                                        "Hide in {language}, in every version",
                                        &[("language", &language)],
                                    )),
                            )
                            .on_click(cx.listener(|picker, _, window, cx| {
                                picker.hide(true, window, cx);
                            })),
                    )
                }),
        )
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
        ContactKind::Text => tr("City, country or a short note"),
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
        let phone = self.kind == ContactKind::Phone;
        let example = example_national_phone(&self.region);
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
                    .child(Tab::new().label(tr("Link")).flex_1())
                    .child(Tab::new().label(tr("Text")).flex_1()),
            )
            .child(
                v_flex()
                    .gap_2()
                    .child(
                        h_flex()
                            .gap_2()
                            .when(phone, |row| {
                                row.child(
                                    div().w(px(COUNTRY_WIDTH)).flex_none().child(
                                        Select::new(&self.country)
                                            .id("country")
                                            .small()
                                            .menu_width(self.countries_width)
                                            .search_placeholder(tr("Search countries")),
                                    ),
                                )
                            })
                            .child(
                                div().flex_1().min_w_0().child(
                                    Input::new(&self.input)
                                        .small()
                                        .when(problem.is_some(), |field| {
                                            field.border_color(danger)
                                        }),
                                ),
                            ),
                    )
                    .children(
                        problem.map(|problem| div().text_xs().text_color(danger).child(problem)),
                    )
                    .when(phone, |body| {
                        body.child(rg_ui::caption(
                            match example {
                                Some(example) => trf(
                                    "Formatted as international. Typing {example} also works.",
                                    &[("example", &example)],
                                ),
                                None => tr("Formatted as international.").into_owned(),
                            },
                            cx,
                        ))
                    }),
            )
            .children(self.render_places(cx))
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
