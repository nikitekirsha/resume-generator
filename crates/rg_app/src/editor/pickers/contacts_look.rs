//! How the contacts show, where they are on the page: in a row, one on each line or in two
//! columns, what stands between them in a row, and how links print. These are the settings of
//! the Customize panel's Header group, so a change here is a change of the version's theme.

use gpui_kit::component::form::{field, v_form};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{Sizable as _, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Context, FocusHandle, Focusable, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, Styled as _, WeakEntity, Window,
};
use rg_i18n::tr;
use rg_model::NodeId;
use rg_session::{
    ContactSeparator, ContactsLayout, Intent, LinkDisplay, ThemeCustomization, contacts_name,
    links_name,
};

use super::super::Editor;

const LAYOUTS: [ContactsLayout; 3] = [
    ContactsLayout::Row,
    ContactsLayout::Lines,
    ContactsLayout::Columns,
];
const SEPARATORS: [ContactSeparator; 3] = [
    ContactSeparator::Dot,
    ContactSeparator::Bar,
    ContactSeparator::Bullet,
];
const LINKS: [LinkDisplay; 2] = [LinkDisplay::Full, LinkDisplay::Short];

/// The popover of the contact block's look.
pub struct ContactsLook {
    editor: WeakEntity<Editor>,
    focus: FocusHandle,
}

impl ContactsLook {
    /// The popover for the contacts of `editor`'s open version.
    pub fn new(editor: WeakEntity<Editor>, cx: &mut Context<Self>) -> Self {
        Self {
            editor,
            focus: cx.focus_handle(),
        }
    }

    /// Applies `choices` to the version's theme; the popover follows the contacts, which the
    /// change may have made taller or shorter.
    fn customize(&self, choices: ThemeCustomization, window: &mut Window, cx: &mut Context<Self>) {
        self.editor
            .update(cx, |editor, cx| {
                editor.apply(Intent::CustomizeTheme(choices), window, cx);
                editor.picker_follows(&NodeId::contacts(), cx);
            })
            .ok();
        cx.notify();
    }

    /// A row of choices, `selected` marked; picking one applies what `set` makes of it.
    fn tabs<T: Copy + PartialEq + 'static>(
        id: &'static str,
        choices: &[(T, String)],
        selected: Option<T>,
        set: fn(T) -> ThemeCustomization,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<T> {
        let index = choices
            .iter()
            .position(|(choice, _)| Some(*choice) == selected)
            .unwrap_or(usize::MAX);
        let values: Vec<T> = choices.iter().map(|(choice, _)| *choice).collect();
        TabBar::new(id)
            .segmented()
            .small()
            .selected_index(index)
            .on_click(cx.listener(move |look, index: &usize, window, cx| {
                if let Some(choice) = values.get(*index) {
                    look.customize(set(*choice), window, cx);
                }
            }))
            .children(
                choices
                    .iter()
                    .map(|(_, label)| Tab::new().label(label.clone()).flex_1()),
            )
    }
}

impl Focusable for ContactsLook {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for ContactsLook {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let choices = self
            .editor
            .upgrade()
            .map_or_default(|editor| editor.read(cx).session().customization().choices);
        let in_row = choices.contacts == Some(ContactsLayout::Row);
        v_flex()
            .track_focus(&self.focus)
            .gap_3()
            .child(rg_ui::heading(tr("How the contacts show"), cx))
            .child(
                v_form()
                    .child(field().label(tr("Contacts").into_owned()).child(Self::tabs(
                        "contacts-look-layout",
                        &LAYOUTS.map(|layout| (layout, contacts_name(layout))),
                        choices.contacts,
                        |contacts| ThemeCustomization {
                            contacts: Some(contacts),
                            ..ThemeCustomization::default()
                        },
                        cx,
                    )))
                    .when(in_row, |form| {
                        form.child(field().label(tr("Between contacts").into_owned()).child(
                            Self::tabs(
                                "contacts-look-separator",
                                &SEPARATORS.map(|separator| {
                                    (separator, separator.text().trim().to_owned())
                                }),
                                choices.separator,
                                |separator| ThemeCustomization {
                                    separator: Some(separator),
                                    ..ThemeCustomization::default()
                                },
                                cx,
                            ),
                        ))
                    })
                    .child(field().label(tr("Links").into_owned()).child(Self::tabs(
                        "contacts-look-links",
                        &LINKS.map(|links| (links, links_name(links))),
                        choices.links,
                        |links| ThemeCustomization {
                            links: Some(links),
                            ..ThemeCustomization::default()
                        },
                        cx,
                    ))),
            )
            .child(rg_ui::caption(
                tr("This changes the theme of this version. Customize theme has the rest."),
                cx,
            ))
    }
}
