//! The command palette: a search field over groups of rows, each with its icon, its label and
//! the keys of its command. The editor and the library fill it with their own rows.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::command::{Command, CommandGroup, CommandItem, CommandState};
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::{ActiveTheme as _, Icon, IndexPath, WindowExt as _, h_flex};
use gpui_kit::{Action, App, AppContext as _, ParentElement as _, Styled as _, Window, div, px};
use rg_i18n::{tr, trf};

use crate::commands::{Command as Registered, Scope};

/// The palette's width.
const WIDTH: f32 = 560.;
/// The palette's distance from the top of the window.
const TOP: f32 = 90.;
/// The tallest the palette's list gets.
const LIST_HEIGHT: f32 = 380.;

/// What a row does once confirmed.
type Run = Rc<dyn Fn(&mut Window, &mut App)>;

/// A row of the palette.
pub struct Entry {
    label: String,
    icon: IconName,
    /// The command whose keys the row shows.
    keys: Option<Box<dyn Action>>,
    run: Run,
}

impl Entry {
    /// A row labelled `label` that does `run` once confirmed.
    pub fn new(
        label: impl Into<String>,
        icon: IconName,
        run: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            icon,
            keys: None,
            run: Rc::new(run),
        }
    }

    /// The row of a registered command, which dispatches its action after `before` runs.
    pub fn command(command: &Registered, before: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        let action = command.action.boxed_clone();
        Self {
            label: command.label.clone(),
            icon: command.icon,
            keys: Some(command.action.boxed_clone()),
            run: Rc::new(move |window, cx| {
                before(window, cx);
                window.dispatch_action(action.boxed_clone(), cx);
            }),
        }
    }
}

/// The palette's groups: a heading and its rows.
pub type Groups = Vec<(String, Vec<Entry>)>;

/// The registered commands of `scopes` that the palette lists, in the registry's order.
pub fn commands_of(scopes: &[Scope]) -> Vec<Registered> {
    crate::commands::commands()
        .into_iter()
        .filter(|command| command.in_palette && scopes.contains(&command.scope))
        .collect()
}

/// Opens the palette over `window` with the non-empty groups of `groups`; the keys shown are
/// those that work in the key context `context`.
pub fn open(groups: Groups, context: Option<&'static str>, window: &mut Window, cx: &mut App) {
    let groups: Rc<Groups> = Rc::new(
        groups
            .into_iter()
            .filter(|(_, entries)| !entries.is_empty())
            .collect(),
    );
    let state = cx.new(|cx| CommandState::new(window, cx));
    window.open_dialog(cx, {
        let state = state.clone();
        move |dialog, _, _| {
            let groups = groups.clone();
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
                            .items(entries.iter().map(|entry| item(entry, context))),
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
                        (entry.run)(window, cx);
                    }
                }))
        }
    });
    state.update(cx, |state, cx| state.focus(window, cx));
}

/// The row of `entry`: its icon, its label and the keys of its command in `context`.
fn item(entry: &Entry, context: Option<&'static str>) -> CommandItem {
    let (label, icon) = (entry.label.clone(), entry.icon);
    let action = entry.keys.as_ref().map(|action| action.boxed_clone());
    CommandItem::new()
        .label(label.clone())
        .icon(icon)
        .child(move |window, cx| {
            let keys = action
                .as_ref()
                .and_then(|action| Kbd::binding_for_action(&**action, context, window));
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
