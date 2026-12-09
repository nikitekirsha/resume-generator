//! Resume Generator, the desktop application: its window with the onboarding, the library and
//! the editor, and the `mcp` bridge an agent starts to reach it.

pub mod agents;
pub mod app_actions;
pub mod backups;
pub mod commands;
pub mod data;
pub mod dialogs;
pub mod editor;
pub mod fill_form;
pub mod import;
pub mod keymap;
pub mod library;
pub mod menus;
pub mod notices;
pub mod onboarding;
pub mod palette;
pub mod platform;
pub mod settings;
pub mod shell;
pub mod updates;

// The kit's action derive names its paths through `gpui`.
extern crate gpui_kit as gpui;

use std::process::ExitCode;

use gpui_kit::component::TitleBar;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, Entity, Task, WindowBounds, WindowOptions, px,
    size,
};
use rg_store::{AppFolders, Build};

use crate::agents::Agents;
use crate::data::{AppData, StartError};
use crate::shell::Shell;
use crate::updates::Updates;

/// Which folders this build keeps its data in: a development build keeps it in the repository.
pub const BUILD: Build = if cfg!(debug_assertions) {
    Build::Development
} else {
    Build::Release
};

/// The id the desktop environment groups the windows by.
const APP_ID: &str = "resume-generator";
/// The main window's size when it opens.
const WINDOW_SIZE: (f32, f32) = (1440., 900.);
/// The smallest the main window gets.
const MIN_WINDOW_SIZE: (f32, f32) = (1120., 720.);

/// Runs the application until its window closes.
pub fn run() -> ExitCode {
    let locale = sys_locale::get_locale().unwrap_or_else(|| "en".to_owned());
    let data = match AppFolders::of_this_process(BUILD)
        .map_err(StartError::from)
        .and_then(|folders| AppData::open(&folders, locale))
    {
        Ok(data) => data,
        Err(error) => {
            eprintln!("Resume Generator cannot start: {error}");
            return ExitCode::FAILURE;
        }
    };
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
            init(data, cx);
            let main = open_main_window(cx);
            Updates::of(cx).update(cx, Updates::check_if_due);
            backups::keep_backing_up(cx);
            // The application ends with its main window, even while a Fill a form window
            // stays open.
            cx.spawn(async move |cx| {
                if let Ok((main, _)) = main.await {
                    cx.update(|cx| {
                        cx.on_window_closed(move |cx, closed| {
                            if closed == main.window_id() || cx.windows().is_empty() {
                                cx.quit();
                            }
                        })
                        .detach();
                    });
                }
            })
            .detach();
            cx.activate(true);
        });
    ExitCode::SUCCESS
}

/// Runs the stdio bridge to the running application's agent server until either side closes.
pub fn run_bridge() -> ExitCode {
    let folders = match AppFolders::of_this_process(BUILD) {
        Ok(folders) => folders,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    match rg_mcp::relay::run(folders.home(), std::io::stdin(), std::io::stdout().lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

/// Makes `data` the application's and sets up what every window needs: the interface language,
/// the kit and its theme, the page fonts, the shortcuts, the menus, updates and the agent server.
pub fn init(data: AppData, cx: &mut App) {
    let language = data.interface_language();
    rg_i18n::set_language(language);
    // Old history and trash are removed at every start; when that fails they wait for the next.
    let _ = data.workspace().clean_up();
    cx.set_global(data);
    rg_ui::init(cx);
    gpui_kit::component::set_locale(settings::kit_locale(language));
    if let Err(error) = rg_page::register_fonts(cx) {
        eprintln!("{error}");
    }
    library::bind_keys(cx);
    keymap::bind_keys(cx);
    app_actions::handle(cx);
    menus::set_menus(cx);
    Updates::init(cx);
    Agents::init(cx);
}

/// Opens the main window, centered, with the application's own title bar.
pub fn open_main_window(cx: &mut App) -> Task<gpui_kit::Result<(AnyWindowHandle, Entity<Shell>)>> {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(WINDOW_SIZE.0), px(WINDOW_SIZE.1)),
            cx,
        ))),
        window_min_size: Some(size(px(MIN_WINDOW_SIZE.0), px(MIN_WINDOW_SIZE.1))),
        app_id: Some(APP_ID.to_owned()),
        icon: window_icon(),
        ..TitleBar::window_options()
    };
    gpui_kit::open_window(options, cx, |window, cx| {
        cx.new(|cx| Shell::new(window, cx))
    })
}

/// The window icon, which only X11 takes from the window; elsewhere the package carries it.
fn window_icon() -> Option<std::sync::Arc<image::RgbaImage>> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let png = include_bytes!("../icons/linux/resume-generator-256.png");
    image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .ok()
        .map(|icon| std::sync::Arc::new(icon.into_rgba8()))
}
