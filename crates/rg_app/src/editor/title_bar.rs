//! The editor's title bar: the panels, the way back, where the resume is, its language, the
//! palette, undo and redo, the resume's menu and the export.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, h_flex};
use gpui_kit::{
    Context, Div, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window, div, px,
};
use rg_i18n::{tr, trf};
use rg_session::{LanguageStatus, language_name};

use super::{Editor, TourTarget, flows, tour};
use crate::commands::{
    CONTEXT, ExportPdf, FillForm, GoToLibrary, OpenPalette, OpenSettings, Redo, ToggleInspector,
    ToggleOutline, Undo,
};

/// The title bar of `editor`.
pub(super) fn render(
    editor: &Editor,
    window: &mut Window,
    cx: &mut Context<Editor>,
) -> impl IntoElement {
    let (resume, version) = editor.location();
    let outline_tip = if editor.outline_shown {
        tr("Hide the outline")
    } else {
        tr("Show the outline")
    };
    let inspector_tip = if editor.inspector_shown {
        tr("Hide the inspector")
    } else {
        tr("Show the inspector")
    };
    crate::app_actions::main_title_bar().child(
        h_flex()
            .w_full()
            .pr_3()
            .gap_2()
            .items_center()
            .child(
                controls()
                    .min_w_0()
                    .child(
                        Button::new("toggle-outline")
                            .ghost()
                            .small()
                            .icon(IconName::PanelLeft)
                            .tooltip_with_action(outline_tip, &ToggleOutline, Some(CONTEXT))
                            .on_click(cx.listener(|editor, _, window, cx| {
                                editor.toggle_outline(&ToggleOutline, window, cx);
                            })),
                    )
                    .child(location(resume, version, cx))
                    .child({
                        let chip = language_chip(editor, cx).into_any_element();
                        tour::mark(editor, TourTarget::Language, chip, cx)
                    }),
            )
            .child(div().flex_1())
            .child(
                controls().child(tour::mark(
                    editor,
                    TourTarget::Search,
                    rg_ui::buttons()
                        .child(
                            Button::new("search")
                                .outline()
                                .small()
                                .label(tr("Search or run a command"))
                                .on_click(cx.listener(|editor, _, window, cx| {
                                    editor.open_palette(&OpenPalette, window, cx);
                                })),
                        )
                        .children(Kbd::binding_for_action(&OpenPalette, Some(CONTEXT), window)),
                    cx,
                )),
            )
            .child(div().flex_1())
            .child(
                controls()
                    .child(undo_button(editor, cx))
                    .child(redo_button(editor, cx))
                    .child(
                        Button::new("toggle-inspector")
                            .ghost()
                            .small()
                            .icon(IconName::PanelRight)
                            .tooltip_with_action(inspector_tip, &ToggleInspector, Some(CONTEXT))
                            .on_click(cx.listener(|editor, _, window, cx| {
                                editor.toggle_inspector(&ToggleInspector, window, cx);
                            })),
                    )
                    .child(
                        Button::new("settings")
                            .ghost()
                            .small()
                            .icon(IconName::Settings)
                            .tooltip_with_action(tr("Settings"), &OpenSettings, Some(CONTEXT))
                            .on_click(|_, window, cx| {
                                window.dispatch_action(Box::new(OpenSettings), cx);
                            }),
                    )
                    .child(resume_menu(cx))
                    .child(tour::mark(
                        editor,
                        TourTarget::Export,
                        Button::new("export")
                            .primary()
                            .small()
                            .label(tr("Export PDF"))
                            .tooltip_with_action(tr("Export PDF"), &ExportPdf, Some(CONTEXT))
                            .on_click(cx.listener(|editor, _, window, cx| {
                                flows::export_pdf(editor, window, cx);
                            })),
                        cx,
                    )),
            ),
    )
}

/// A group of the bar's controls, which keeps a press on them from the bar. On Windows the
/// bar is the window's caption: a press that reaches it starts a window move, and the system
/// takes the release, so the control is never clicked.
fn controls() -> Div {
    h_flex()
        .gap_2()
        .items_center()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}

/// Where the resume is: the way back to the library, which takes the resume's name too, and
/// the version open. The names sit a pixel higher than the line's middle, where their letters
/// look centered beside the icons.
fn location(resume: &str, version: &str, cx: &mut Context<Editor>) -> impl IntoElement {
    let (muted, hover) = (cx.theme().muted_foreground, cx.theme().accent);
    let name = |text: &str| {
        div()
            .relative()
            .top(px(-1.))
            .truncate()
            .child(text.to_owned())
    };
    h_flex()
        .min_w_0()
        .gap_1p5()
        .items_center()
        .child(
            h_flex()
                .id("back")
                .min_w_0()
                .h_6()
                .pl_1()
                .pr_2()
                .gap_1()
                .items_center()
                .rounded(cx.theme().radius)
                .text_color(muted)
                .cursor_pointer()
                .hover(move |style| style.bg(hover))
                .tooltip(|window, cx| {
                    Tooltip::new(tr("Back to the library").into_owned())
                        .action(&GoToLibrary, Some(CONTEXT))
                        .build(window, cx)
                })
                .on_click(cx.listener(|editor, _, _, cx| editor.leave(cx)))
                .child(Icon::new(IconName::ChevronLeft).small().flex_none())
                .child(name(resume))
                .test_support(),
        )
        .child(
            Icon::new(IconName::ChevronRight)
                .size_3p5()
                .flex_none()
                .text_color(muted),
        )
        .child(name(version))
}

/// Undo, named after what it would undo.
fn undo_button(editor: &Editor, cx: &mut Context<Editor>) -> Button {
    let (can_undo, tip) = {
        let session = editor.session();
        (session.can_undo(), session.undo_tooltip())
    };
    Button::new("undo")
        .ghost()
        .small()
        .icon(IconName::Undo2)
        .disabled(!can_undo)
        .tooltip_with_action(tip, &Undo, Some(CONTEXT))
        .on_click(cx.listener(|editor, _, window, cx| editor.undo(&Undo, window, cx)))
}

/// Redo, named after what it would redo.
fn redo_button(editor: &Editor, cx: &mut Context<Editor>) -> Button {
    let (can_redo, tip) = {
        let session = editor.session();
        (session.can_redo(), session.redo_tooltip())
    };
    Button::new("redo")
        .ghost()
        .small()
        .icon(IconName::Redo2)
        .disabled(!can_redo)
        .tooltip_with_action(tip, &Redo, Some(CONTEXT))
        .on_click(cx.listener(|editor, _, window, cx| editor.redo(&Redo, window, cx)))
}

/// The language being written, with a menu of the resume's languages and a way to edit them.
fn language_chip(editor: &Editor, cx: &mut Context<Editor>) -> impl IntoElement {
    let open = editor.session().language().clone();
    let statuses = editor.session().language_statuses();
    let this = cx.entity();
    Button::new("language")
        .outline()
        .small()
        .label(open.as_str().to_uppercase())
        .dropdown_caret(true)
        .tooltip(trf(
            "Resume language: {language}. Switch to see the other translation",
            &[("language", &language_name(&open))],
        ))
        .dropdown_menu(move |menu, _, _| {
            let edit = {
                let this = this.clone();
                move |_: &gpui_kit::ClickEvent, window: &mut Window, cx: &mut gpui_kit::App| {
                    this.update(cx, |editor, cx| editor.edit_languages_now(window, cx));
                }
            };
            statuses
                .iter()
                .fold(menu, |menu, status| {
                    let (this, lang) = (this.clone(), status.lang.clone());
                    menu.item(
                        PopupMenuItem::new(language_label(status))
                            .checked(status.lang == open)
                            .on_click(move |_, window, cx| {
                                this.update(cx, |editor, cx| {
                                    editor.open_language(&lang, window, cx);
                                });
                            }),
                    )
                })
                .separator()
                .item(
                    PopupMenuItem::new(tr("Edit languages"))
                        .icon(IconName::Globe)
                        .on_click(edit),
                )
        })
}

/// "Deutsch", or "Deutsch · 3 not translated" while texts wait for their translation.
fn language_label(status: &LanguageStatus) -> String {
    let name = language_name(&status.lang);
    if status.untranslated == 0 {
        return name;
    }
    trf(
        "{name} · {count} not translated",
        &[("name", &name), ("count", &status.untranslated)],
    )
}

/// The resume's own menu: its history, the Fill a form window, a new one, its name, a copy, the trash.
fn resume_menu(cx: &mut Context<Editor>) -> impl IntoElement {
    let this = cx.entity();
    Button::new("more")
        .ghost()
        .small()
        .icon(IconName::Ellipsis)
        .tooltip(tr("More actions"))
        .dropdown_menu(move |menu, _, _| {
            let run = |flow: fn(&mut Editor, &mut Window, &mut Context<Editor>)| {
                let this = this.clone();
                move |_: &gpui_kit::ClickEvent, window: &mut Window, cx: &mut gpui_kit::App| {
                    this.update(cx, |editor, cx| flow(editor, window, cx));
                }
            };
            menu.item(
                PopupMenuItem::new(tr("Version history"))
                    .icon(IconName::RotateCcwClock)
                    .on_click(run(Editor::version_history_now)),
            )
            .item(
                PopupMenuItem::new(tr("Fill a form"))
                    .icon(IconName::ClipboardList)
                    // Shows the command's keys; the click runs the flow below.
                    .action(Box::new(FillForm))
                    .on_click(run(Editor::fill_form_now)),
            )
            .separator()
            .item(
                PopupMenuItem::new(tr("New resume"))
                    .icon(IconName::Plus)
                    .on_click(run(flows::new_resume)),
            )
            .item(
                PopupMenuItem::new(tr("Rename resume"))
                    .icon(IconName::Pencil)
                    .on_click(run(flows::rename_resume)),
            )
            .item(
                PopupMenuItem::new(tr("Duplicate resume"))
                    .icon(IconName::Copy)
                    .on_click(run(flows::duplicate_resume)),
            )
            .separator()
            .item(
                PopupMenuItem::new(tr("Move to Trash"))
                    .icon(IconName::Trash)
                    .danger()
                    .on_click(run(flows::trash_resume)),
            )
        })
}
