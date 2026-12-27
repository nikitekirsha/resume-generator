//! The commands of every window: the settings, a new resume, opening a JSON copy, help, the
//! windows and quitting. They run wherever they are chosen: from the keys, the menu bar or the palette.

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable as _, TitleBar, WindowExt as _, v_flex};
use gpui_kit::{
    AnyWindowHandle, App, Entity, Global, ParentElement as _, Styled as _, WeakEntity, Window, div,
    px,
};
use rg_i18n::{tr, trf};

use crate::commands::{
    About, CloseWindow, Hide, HideOthers, Minimize, NewResume, OpenDocumentation, OpenJsonCopy,
    OpenKeyboardSettings, OpenSettings, Quit, ReportProblem, ShowAll, Zoom,
};
use crate::library;
use crate::settings::{self, Pane};
use crate::shell::{Screen, Shell};
use crate::updates::VERSION;

/// The repository, where the documentation is read and problems are reported.
const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");

/// The main window and its content.
pub struct MainWindow {
    window: AnyWindowHandle,
    shell: WeakEntity<Shell>,
}

impl Global for MainWindow {}

impl MainWindow {
    /// Makes `shell` in `window` the main window's.
    pub fn set(window: AnyWindowHandle, shell: &Entity<Shell>, cx: &mut App) {
        cx.set_global(Self {
            window,
            shell: shell.downgrade(),
        });
    }

    /// The main window's content, while the window is open.
    pub fn shell(cx: &App) -> Option<Entity<Shell>> {
        cx.try_global::<Self>()?.shell.upgrade()
    }

    /// Reads the library of the main window again, from wherever it is asked; the window
    /// itself may be the one being updated.
    pub fn reload_library(cx: &mut App) {
        if let Some(shell) = Self::shell(cx) {
            let library = shell.read(cx).library().clone();
            library.update(cx, library::Library::reload);
        }
    }

    /// Runs `act` on the main window's content.
    pub fn with_shell(
        cx: &mut App,
        act: impl FnOnce(&mut Shell, &mut Window, &mut gpui_kit::Context<Shell>) + 'static,
    ) {
        let Some(main) = cx.try_global::<Self>() else {
            return;
        };
        let (handle, shell) = (main.window, main.shell.clone());
        // Deferred: a command runs while the window it was chosen in, often this one, is updated.
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| {
                let _ = shell.update(cx, |shell, cx| act(shell, window, cx));
            });
        });
    }
}

/// Makes the commands of every window work.
pub fn handle(cx: &mut App) {
    cx.on_action(|_: &OpenSettings, cx| settings::open(Pane::General, cx));
    cx.on_action(|_: &OpenKeyboardSettings, cx| settings::open(Pane::Keyboard, cx));
    cx.on_action(|_: &NewResume, cx| {
        in_library(cx, library::new_resume);
    });
    cx.on_action(|_: &OpenJsonCopy, cx| {
        in_library(cx, library::open_json_copy);
    });
    cx.on_action(|_: &About, cx| {
        MainWindow::with_shell(cx, |_, window, cx| {
            window.activate_window();
            about(window, cx);
        });
    });
    cx.on_action(|_: &OpenDocumentation, cx| cx.open_url(&format!("{REPOSITORY}#readme")));
    cx.on_action(|_: &ReportProblem, cx| {
        let body = trf(
            "Resume Generator {version} on {system}",
            &[("version", &VERSION), ("system", &std::env::consts::OS)],
        );
        cx.open_url(&format!(
            "{REPOSITORY}/issues/new?body={}",
            body.replace(' ', "+")
        ));
    });
    cx.on_action(|_: &Quit, cx| quit(cx));
    cx.on_action(|_: &Hide, cx| cx.hide());
    cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
    cx.on_action(|_: &ShowAll, cx| cx.unhide_other_apps());
    cx.on_action(|_: &Minimize, cx| in_front(cx, |window| window.minimize_window()));
    cx.on_action(|_: &Zoom, cx| in_front(cx, |window| window.zoom_window()));
    cx.on_action(|_: &CloseWindow, cx| {
        let main = cx.try_global::<MainWindow>().map(|main| main.window);
        if main.is_some() && cx.active_window() == main {
            quit(cx);
        } else {
            in_front(cx, Window::remove_window);
        }
    });
}

/// The title bar of the main window, whose close button quits as Quit does.
pub fn main_title_bar() -> TitleBar {
    TitleBar::new().on_close_window(|_, _, cx| quit(cx))
}

/// Quits the application, after the main window asked what it has to: which copy stays of a
/// resume changed in another window.
pub fn quit(cx: &mut App) {
    let Some(main) = cx.try_global::<MainWindow>() else {
        cx.quit();
        return;
    };
    let (handle, shell) = (main.window, main.shell.clone());
    // Deferred: the question opens in the main window, which may be the one being updated.
    cx.defer(move |cx| {
        let asked = handle.update(cx, |_, window, cx| {
            shell.update(cx, |shell, cx| shell.quit(window, cx))
        });
        if !matches!(asked, Ok(Ok(()))) {
            cx.quit();
        }
    });
}

/// Runs `act` on the library of the main window, unless the onboarding still shows.
fn in_library(
    cx: &mut App,
    act: impl FnOnce(&mut library::Library, &mut Window, &mut gpui_kit::Context<library::Library>)
    + 'static,
) {
    MainWindow::with_shell(cx, |shell, window, cx| {
        if matches!(shell.screen(), Screen::Onboarding(_)) {
            return;
        }
        window.activate_window();
        shell
            .library()
            .clone()
            .update(cx, |library, cx| act(library, window, cx));
    });
}

/// Runs `act` on the window in front.
fn in_front(cx: &mut App, act: impl FnOnce(&mut Window)) {
    if let Some(window) = cx.active_window() {
        let _ = window.update(cx, |_, window, _| act(window));
    }
}

/// Tells the application's name and version, and where its data stays.
pub fn about(window: &mut Window, cx: &mut App) {
    window.open_dialog(cx, |dialog, _, cx| {
        dialog.title(tr("About")).w(px(440.)).child(
            rg_ui::dialog_body(None, cx)
                .child(
                    rg_ui::buttons()
                        .gap_3()
                        .child(Icon::new(IconName::FileUser).large())
                        .child(v_flex().child(rg_ui::title("Resume Generator")).child(
                            rg_ui::caption(trf("Version {version}", &[("version", &VERSION)]), cx),
                        )),
                )
                .child(div().child(tr("Your data stays on this computer."))),
        )
    });
}
