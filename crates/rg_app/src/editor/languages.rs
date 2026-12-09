//! The languages of the resume: the dialog that adds and removes them, and the review that
//! goes through the texts the open language still lacks.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogClose, DialogFooter};
use gpui_kit::component::form::{field, v_form};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _,
    Styled as _, Window, div, px,
};
use rg_i18n::{tr, trf};
use rg_model::LangTag;
use rg_session::{Intent, LanguageStatus, Session, language_name};

use super::Editor;
use super::inspector::Choice;
use crate::commands;
use crate::dialogs;

/// The width of the dialog.
const DIALOG_WIDTH: f32 = 560.;
/// The width of a row's `⋯` button.
const ACTIONS_WIDTH: f32 = 28.;

/// The languages "Add a language" offers.
type Addable = Vec<Choice<LangTag>>;

/// The common languages `session`'s resume does not have yet, named and tagged.
fn addable(session: &Session) -> Addable {
    session
        .addable_languages()
        .into_iter()
        .map(|lang| {
            let label = format!("{} · {lang}", language_name(&lang));
            Choice::new(lang, label)
        })
        .collect()
}

impl Editor {
    /// Opens "Resume languages": each language with how complete it is, removing one, and
    /// adding one.
    pub(super) fn edit_languages_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let add = cx.new(|cx| {
            SelectState::new(addable(&self.session()), None, window, cx).searchable(true)
        });
        cx.subscribe_in(&add, window, |editor, select, event, window, cx| {
            let SelectEvent::Confirm(Some(lang)) = event else {
                return;
            };
            let lang = lang.clone();
            editor.apply(Intent::AddLanguage { lang }, window, cx);
            let choices = addable(&editor.session());
            select.update(cx, |select, cx| {
                select.set_items(choices, window, cx);
                select.set_selected_index(None, window, cx);
            });
        })
        .detach();
        let editor = cx.entity();
        window.open_dialog(cx, move |dialog, _, cx| {
            let statuses = editor.read(cx).session().language_statuses();
            let rows = statuses
                .iter()
                .enumerate()
                .map(|(index, status)| language_row(&editor, status, index, cx));
            dialog
                .title(tr("Resume languages"))
                .w(px(DIALOG_WIDTH))
                .child(
                    rg_ui::dialog_body(
                        Some(tr("Each language is a separate translation of the same resume. Switch between them in the title bar.").into()),
                        cx,
                    )
                    .child(v_flex().gap_1().children(rows))
                    .child(
                        v_form().child(
                            field().label(tr("Add a language").into_owned()).child(
                                Select::new(&add)
                                    .placeholder(tr("Choose a language"))
                                    .search_placeholder(tr("Search languages")),
                            ),
                        ),
                    ),
                )
                .footer(DialogFooter::new().child(
                    DialogClose::new().trigger(|button| button.primary().label(tr("Done"))),
                ))
        });
    }

    /// Goes to the next text the open language lacks, with the caret in it.
    pub fn review_untranslated(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(field) = self.session().next_untranslated(self.reviewed.as_ref()) else {
            return;
        };
        self.reviewed = Some(field.clone());
        self.edit_field(&field, window, cx);
    }

    pub(super) fn edit_languages(
        &mut self,
        _: &commands::EditLanguages,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.edit_languages_now(window, cx);
    }
}

/// A language of the resume: its name, what it is, how complete, and removing it.
fn language_row(
    editor: &Entity<Editor>,
    status: &LanguageStatus,
    index: usize,
    cx: &App,
) -> AnyElement {
    let name = language_name(&status.lang);
    let (role, tag) = if status.primary {
        (
            tr("Main language of this resume"),
            Tag::primary().small().child(tr("Primary")),
        )
    } else if status.untranslated == 0 {
        (
            tr("Translate the texts yourself"),
            Tag::success().small().child(tr("Complete")),
        )
    } else {
        (
            tr("Translate the texts yourself"),
            Tag::warning().small().child(trf(
                "{count} not translated",
                &[("count", &status.untranslated)],
            )),
        )
    };
    let actions = if status.primary {
        // The main language cannot be removed and is primary already; the room keeps the tags
        // in one column.
        div().w(px(ACTIONS_WIDTH)).into_any_element()
    } else {
        language_actions(editor, &status.lang, &name, index).into_any_element()
    };
    h_flex()
        .w_full()
        .gap_3()
        .px_2()
        .py_2()
        .items_center()
        .rounded(cx.theme().radius)
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(div().truncate().child(name))
                .child(rg_ui::caption(role, cx)),
        )
        .child(tag)
        .child(actions)
        .into_any_element()
}

/// The `⋯` menu of a language that is not the main one: make it the main one, or remove it.
fn language_actions(
    editor: &Entity<Editor>,
    lang: &LangTag,
    name: &str,
    index: usize,
) -> impl IntoElement {
    let (editor, lang, name) = (editor.clone(), lang.clone(), name.to_owned());
    Button::new(("language-actions", index))
        .ghost()
        .small()
        .icon(IconName::Ellipsis)
        .tooltip(trf("Actions for {name}", &[("name", &name)]))
        .dropdown_menu(move |menu, _, _| {
            let primary = {
                let (editor, lang) = (editor.clone(), lang.clone());
                move |_: &gpui_kit::ClickEvent, window: &mut Window, cx: &mut App| {
                    let lang = lang.clone();
                    editor.update(cx, |editor, cx| {
                        editor.apply(Intent::SetPrimaryLanguage { lang }, window, cx);
                    });
                }
            };
            let remove = {
                let (editor, lang, name) = (editor.clone(), lang.clone(), name.clone());
                move |_: &gpui_kit::ClickEvent, window: &mut Window, cx: &mut App| {
                    editor.update(cx, |editor, cx| {
                        remove_language(editor, &lang, &name, window, cx);
                    });
                }
            };
            menu.item(
                PopupMenuItem::new(tr("Make primary"))
                    .icon(IconName::Star)
                    .on_click(primary),
            )
            .separator()
            .item(
                PopupMenuItem::new(tr("Remove..."))
                    .icon(IconName::Trash)
                    .danger()
                    .on_click(remove),
            )
        })
}

/// Asks before removing `lang` and everything written in it.
fn remove_language(
    _: &mut Editor,
    lang: &LangTag,
    name: &str,
    window: &mut Window,
    cx: &mut Context<Editor>,
) {
    let lang = lang.clone();
    dialogs::confirm(
        trf("Remove {name}?", &[("name", &name)]),
        trf(
            "Everything written in {name} is removed from every version. You can undo this with ⌘Z.",
            &[("name", &name)],
        ),
        tr("Remove").into_owned(),
        move |editor: &mut Editor, window, cx| {
            let lang = lang.clone();
            editor.apply(Intent::RemoveLanguage { lang }, window, cx);
        },
        window,
        cx,
    );
}
