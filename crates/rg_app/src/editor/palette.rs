//! The command palette: the editor's commands with their keys, the sections to go to, the
//! versions and languages to open, and the other resumes.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::command::{Command, CommandGroup, CommandItem, CommandState};
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::{ActiveTheme as _, Icon, IndexPath, WindowExt as _, h_flex};
use gpui_kit::{
    Action, App, AppContext as _, Context, Entity, ParentElement as _, Styled as _, Window, div, px,
};
use rg_i18n::{tr, trf};
use rg_model::{LangTag, NodeId};
use rg_session::{LibraryItem, language_name};

use super::outline::section_icon;
use super::{Editor, EditorEvent};
use crate::commands::{self, CONTEXT};
use crate::data::AppData;

/// The palette's width.
const WIDTH: f32 = 560.;
/// The palette's distance from the top of the window.
const TOP: f32 = 90.;
/// The tallest the palette's list gets.
const LIST_HEIGHT: f32 = 380.;

/// What a palette row does.
enum Run {
    Command(Box<dyn Action>),
    Section(NodeId),
    Version(NodeId),
    Language(LangTag),
    Resume(NodeId),
}

/// A row of the palette.
struct Entry {
    label: String,
    icon: IconName,
    run: Run,
}

/// The palette's groups: a heading and its rows.
type Groups = Vec<(String, Vec<Entry>)>;

/// Opens the palette over the editor.
pub(super) fn open(editor: &mut Editor, window: &mut Window, cx: &mut Context<Editor>) {
    let groups: Rc<Groups> = Rc::new(groups(editor, cx));
    let state = cx.new(|cx| CommandState::new(window, cx));
    let this = cx.entity();
    window.open_dialog(cx, {
        let state = state.clone();
        move |dialog, _, _| {
            let (groups, this) = (groups.clone(), this.clone());
            let command = groups.iter().fold(
                Command::new(&state)
                    .bordered(false)
                    .placeholder(tr("Search commands, resumes and sections"))
                    .max_h(px(LIST_HEIGHT))
                    .empty(|state, _, cx| {
                        div().p_4().child(rg_ui::caption(
                            trf(
                                "No command matches \"{query}\".",
                                &[("query", &state.query(cx))],
                            ),
                            cx,
                        ))
                    })
                    .footer(|_, _, cx| {
                        h_flex()
                            .px_3()
                            .py_2()
                            .border_t_1()
                            .border_color(cx.theme().border)
                            .child(rg_ui::caption(tr("↑↓ navigate    ↵ run    esc close"), cx))
                    }),
                |command, (label, entries)| {
                    command.group(
                        CommandGroup::new()
                            .label(label.clone())
                            .items(entries.iter().map(item)),
                    )
                },
            );
            dialog
                .w(px(WIDTH))
                .margin_top(px(TOP))
                .close_button(false)
                .p_0()
                .child(command.on_confirm(move |index: IndexPath, window, cx| {
                    window.close_dialog(cx);
                    if let Some(entry) = groups
                        .get(index.section)
                        .and_then(|(_, entries)| entries.get(index.row))
                    {
                        run(&this, &entry.run, window, cx);
                    }
                }))
        }
    });
    state.update(cx, |state, cx| state.focus(window, cx));
}

/// The row of `entry`: its icon, its label and the keys of its command.
fn item(entry: &Entry) -> CommandItem {
    let (label, icon) = (entry.label.clone(), entry.icon);
    let action = match &entry.run {
        Run::Command(action) => Some(action.boxed_clone()),
        _ => None,
    };
    CommandItem::new()
        .label(label.clone())
        .icon(icon)
        .child(move |window, cx| {
            let keys = action
                .as_ref()
                .and_then(|action| Kbd::binding_for_action(&**action, Some(CONTEXT), window));
            h_flex()
                .w_full()
                .gap_2()
                .items_center()
                .child(
                    Icon::new(icon)
                        .size_4()
                        .text_color(cx.theme().muted_foreground),
                )
                .child(div().flex_1().truncate().child(label.clone()))
                .children(keys)
        })
}

/// Does what a confirmed row says, back in the editor.
fn run(this: &Entity<Editor>, what: &Run, window: &mut Window, cx: &mut App) {
    this.update(cx, |editor, cx| match what {
        Run::Command(action) => {
            editor.focus.focus(window, cx);
            window.dispatch_action(action.boxed_clone(), cx);
        }
        Run::Section(id) => editor.go_to(Some(id), cx),
        Run::Version(id) => editor.open_version(id, window, cx),
        Run::Language(lang) => editor.open_language(lang, window, cx),
        Run::Resume(id) => {
            editor.save_now();
            cx.emit(EditorEvent::Open(id.clone()));
        }
    });
}

/// The rows of the palette for `editor`, group by group.
fn groups(editor: &Editor, cx: &App) -> Groups {
    let commands = commands::commands()
        .into_iter()
        .filter(|command| command.in_palette)
        .map(|command| Entry {
            label: command.label,
            icon: command.icon,
            run: Run::Command(command.action),
        })
        .collect();
    let sections = editor
        .outline
        .sections
        .iter()
        .map(|section| Entry {
            label: trf("Go to {section}", &[("section", &section.label)]),
            icon: section_icon(section.kind),
            run: Run::Section(section.id.clone()),
        })
        .collect();
    let versions = editor
        .outline
        .versions
        .iter()
        .filter(|version| !version.open)
        .map(|version| Entry {
            label: trf("Open {name}", &[("name", &version.name)]),
            icon: IconName::FileText,
            run: Run::Version(version.id.clone()),
        })
        .collect();
    let session = editor.session();
    let open = session.language();
    let languages = session
        .resume()
        .languages
        .all()
        .filter(|lang| *lang != open)
        .map(|lang| Entry {
            label: trf("Write in {language}", &[("language", &language_name(lang))]),
            icon: IconName::Languages,
            run: Run::Language(lang.clone()),
        })
        .collect();
    drop(session);
    let resumes = cx
        .global::<AppData>()
        .workspace()
        .library()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|item| match item {
            LibraryItem::Resume(resume) if !resume.archived && resume.id != editor.id => {
                Some(Entry {
                    label: trf("Open {name}", &[("name", &resume.name)]),
                    icon: IconName::FileText,
                    run: Run::Resume(resume.id),
                })
            }
            _ => None,
        })
        .collect();
    [
        (tr("Commands").into_owned(), commands),
        (tr("Sections").into_owned(), sections),
        (tr("Versions").into_owned(), versions),
        (tr("Languages").into_owned(), languages),
        (tr("Resumes").into_owned(), resumes),
    ]
    .into_iter()
    .filter(|(_, entries): &(String, Vec<Entry>)| !entries.is_empty())
    .collect()
}
