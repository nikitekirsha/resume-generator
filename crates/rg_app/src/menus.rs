//! The menu bar, made from the commands: each item runs a command and shows its keys in force.
//! It is set again when the keys or the interface language change.

use gpui_kit::{Action, App, Menu, MenuItem, OsAction, SystemMenuType};
use rg_i18n::tr;
use rg_page::keys::{Copy, Cut, Paste, SelectAll};

use crate::commands::{self, Command};

/// A place in a menu.
enum Entry {
    /// The command with this id, left out where the platform has no such command.
    Command(&'static str),
    /// A text-editing item the system knows, which works on the field being edited.
    Text(String, Box<dyn Action>, OsAction),
    /// The system's Services menu.
    Services,
    /// A line between groups.
    Separator,
}

use Entry::{Command as C, Separator as Line};

/// Sets the application's menus from the commands in the interface language.
pub fn set_menus(cx: &mut App) {
    let all = commands::commands();
    let window = tr("Window").into_owned();
    let mut help = vec![
        C("interface-tour"),
        C("keyboard-shortcuts"),
        Line,
        C("documentation"),
        C("report-problem"),
    ];
    let mut menus = Vec::new();
    if cfg!(target_os = "macos") {
        menus.push(("Resume Generator".to_owned(), app_menu()));
    } else {
        help.extend([Line, C("about")]);
    }
    menus.extend([
        (tr("File").into_owned(), file_menu()),
        (tr("Edit").into_owned(), edit_menu()),
        (tr("View").into_owned(), view_menu()),
        (window.clone(), vec![C("minimize"), C("zoom-window")]),
        (tr("Help").into_owned(), help),
    ]);
    cx.set_menus(
        menus
            .into_iter()
            .map(|(name, entries)| Menu {
                name: name.into(),
                items: items(entries, &all),
                disabled: false,
            })
            .collect::<Vec<_>>(),
    );
    #[cfg(target_os = "macos")]
    register_window_menu(&window);
}

/// Tells macOS which menu, by its title, is the Window menu: the system adds its own items there
/// (Fill, Center, Move & Resize) with the keys that arrange windows. GPUI does so itself only
/// for a menu named "Window" in English.
#[cfg(target_os = "macos")]
fn register_window_menu(title: &str) {
    use objc2_app_kit::NSApplication;

    let Some(main_thread) = objc2::MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(main_thread);
    let Some(bar) = app.mainMenu() else {
        return;
    };
    let window = (0..bar.numberOfItems())
        .filter_map(|index| bar.itemAtIndex(index)?.submenu())
        .find(|menu| menu.title().to_string() == title);
    if let Some(window) = window {
        app.setWindowsMenu(Some(&window));
    }
}

fn app_menu() -> Vec<Entry> {
    vec![
        C("about"),
        Line,
        C("settings"),
        Line,
        Entry::Services,
        Line,
        C("hide"),
        C("hide-others"),
        C("show-all"),
        Line,
        C("quit"),
    ]
}

fn file_menu() -> Vec<Entry> {
    let mut entries = vec![C("new-resume"), C("open-json-copy")];
    if !cfg!(target_os = "macos") {
        entries.extend([Line, C("settings")]);
    }
    entries.extend([
        Line,
        C("new-version"),
        C("mark-state"),
        C("version-history"),
        C("edit-languages"),
        Line,
        C("export-pdf"),
        C("export-all-versions"),
        C("copy-plain-text"),
        C("fill-form"),
        Line,
        C("close-window"),
    ]);
    if !cfg!(target_os = "macos") {
        entries.extend([Line, C("quit")]);
    }
    entries
}

fn edit_menu() -> Vec<Entry> {
    vec![
        C("undo"),
        C("redo"),
        Line,
        Entry::Text(tr("Cut").into_owned(), Box::new(Cut), OsAction::Cut),
        Entry::Text(tr("Copy").into_owned(), Box::new(Copy), OsAction::Copy),
        Entry::Text(tr("Paste").into_owned(), Box::new(Paste), OsAction::Paste),
        Entry::Text(
            tr("Select all").into_owned(),
            Box::new(SelectAll),
            OsAction::SelectAll,
        ),
        Line,
        C("search"),
    ]
}

fn view_menu() -> Vec<Entry> {
    vec![
        C("toggle-outline"),
        C("toggle-inspector"),
        C("preview"),
        Line,
        C("zoom-in"),
        C("zoom-out"),
        C("zoom-actual"),
        C("zoom-fit"),
        Line,
        C("open-design-tab"),
        C("open-content-tab"),
        C("open-check-tab"),
        C("open-agent-tab"),
        Line,
        C("match-keywords"),
        C("fit-to-job"),
        C("parser-view"),
        Line,
        C("go-to-library"),
        C("previous-version"),
        C("next-version"),
        C("next-language"),
    ]
}

/// The menu items of `entries`: commands the platform does not have are left out, and with them
/// the lines that would no longer separate anything.
fn items(entries: Vec<Entry>, all: &[Command]) -> Vec<MenuItem> {
    let mut items: Vec<MenuItem> = Vec::new();
    for entry in entries {
        let item = match entry {
            Entry::Command(id) => all.iter().find(|command| command.id == id).map(|command| {
                action_item(command.label.clone(), command.action.boxed_clone(), None)
            }),
            Entry::Text(label, action, os_action) => {
                Some(action_item(label, action, Some(os_action)))
            }
            Entry::Services => Some(MenuItem::os_submenu(
                tr("Services"),
                SystemMenuType::Services,
            )),
            Entry::Separator => (!items.is_empty()
                && !matches!(items.last(), Some(MenuItem::Separator)))
            .then(MenuItem::separator),
        };
        items.extend(item);
    }
    if matches!(items.last(), Some(MenuItem::Separator)) {
        items.pop();
    }
    items
}

fn action_item(name: String, action: Box<dyn Action>, os_action: Option<OsAction>) -> MenuItem {
    MenuItem::Action {
        name: name.into(),
        action,
        os_action,
        checked: false,
        disabled: false,
    }
}
