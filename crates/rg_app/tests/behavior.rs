//! The window as a person uses it: the onboarding, the library's cards and keys, and the editor.

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AppContext as _, Entity, TestAppContext, WindowHandle, base::Root, px, size};
use rg_app::data::AppData;
use rg_app::library::Library;
use rg_app::shell::{Screen, Shell};
use rg_session::CardAction;
use rg_store::{AppFolders, Build, Environment};
use tempfile::TempDir;

struct App {
    cx: TestAppContext,
    window: WindowHandle<Root>,
    shell: Entity<Shell>,
    _home: TempDir,
}

/// The data folders of a Linux user whose data lives in `home`.
fn folders(home: &TempDir) -> AppFolders {
    let home = home.path().to_path_buf();
    let environment = Environment {
        system: "linux".to_owned(),
        variable: Box::new(move |name| {
            (name == "XDG_DATA_HOME").then(|| home.display().to_string())
        }),
        starts: Vec::new(),
        temp: std::env::temp_dir(),
    };
    AppFolders::resolve(Build::Release, &environment).unwrap()
}

impl App {
    /// The application on a library that has never been opened.
    fn start(mut cx: TestAppContext) -> Self {
        let home = tempfile::tempdir().unwrap();
        let data = AppData::open(&folders(&home), "en-US".to_owned()).unwrap();
        cx.update(|cx| {
            rg_app::init(data, cx);
            cx.set_reduce_motion(true);
        });
        let mut shell = None;
        let window = cx.open_window(size(px(1440.), px(900.)), |window, cx| {
            let view = cx.new(|cx| Shell::new(window, cx));
            shell = Some(view.clone());
            Root::new(view, window, cx)
        });
        let mut app = Self {
            cx,
            window,
            shell: shell.unwrap(),
            _home: home,
        };
        app.settle();
        app
    }

    /// The application past the onboarding, with the examples in the library.
    fn with_examples(cx: TestAppContext) -> Self {
        let mut app = Self::start(cx);
        app.act(|window, cx| window.click("skip", cx));
        app
    }

    fn settle(&mut self) {
        self.cx.run_until_parked();
        self.cx
            .update_window(self.window.into(), |_, window, cx| window.render_frame(cx))
            .unwrap();
        self.cx.run_until_parked();
        self.cx
            .update_window(self.window.into(), |_, window, cx| window.render_frame(cx))
            .unwrap();
    }

    /// Does something in the window and lets it settle.
    fn act(&mut self, action: impl FnOnce(&mut gpui_kit::Window, &mut gpui_kit::App)) {
        self.cx
            .update_window(self.window.into(), |_, window, cx| action(window, cx))
            .unwrap();
        self.settle();
    }

    fn library(&mut self) -> Entity<Library> {
        self.cx.update(|cx| self.shell.read(cx).library().clone())
    }

    fn names(&mut self) -> Vec<String> {
        let library = self.library();
        self.cx.update(|cx| {
            library
                .read(cx)
                .items()
                .iter()
                .map(rg_session::LibraryItem::name)
                .collect()
        })
    }

    fn keys(&mut self) -> Vec<String> {
        let library = self.library();
        self.cx.update(|cx| {
            library
                .read(cx)
                .items()
                .iter()
                .map(rg_session::LibraryItem::key)
                .collect()
        })
    }

    fn selected(&mut self) -> Option<String> {
        let library = self.library();
        self.cx
            .update(|cx| library.read(cx).selected().map(str::to_owned))
    }

    fn editor_location(&mut self) -> Option<(String, String)> {
        self.cx.update(|cx| match self.shell.read(cx).screen() {
            Screen::Editor(editor) => {
                let (resume, version) = editor.read(cx).location();
                Some((resume.to_owned(), version.to_owned()))
            }
            _ => None,
        })
    }

    fn shows_library(&mut self) -> bool {
        self.cx
            .update(|cx| matches!(self.shell.read(cx).screen(), Screen::Library))
    }
}

fn command(key: &str) -> String {
    let modifier = if cfg!(target_os = "macos") {
        "cmd"
    } else {
        "ctrl"
    };
    format!("{modifier}-{key}")
}

#[gpui_kit::test]
fn skipping_the_onboarding_opens_the_library_with_the_examples(cx: &mut TestAppContext) {
    let mut app = App::start(cx.clone());
    let onboarding = app
        .cx
        .update(|cx| matches!(app.shell.read(cx).screen(), Screen::Onboarding(_)));
    assert!(
        onboarding,
        "a library that was never opened starts with the onboarding"
    );

    app.act(|window, cx| window.click("skip", cx));

    assert!(app.shows_library());
    assert_eq!(app.names().len(), 3, "{:?}", app.names());
    assert!(app.names().iter().all(|name| name.starts_with("Example: ")));
    let completed = app
        .cx
        .update(|cx| cx.global::<AppData>().settings().onboarding_completed);
    assert!(completed, "the onboarding does not come back");
}

#[gpui_kit::test]
fn the_defaults_step_saves_the_paper_and_the_agents_choice(cx: &mut TestAppContext) {
    let mut app = App::start(cx.clone());
    app.act(|window, cx| window.click("start-agent", cx));
    app.act(|window, cx| window.click("finish", cx));

    assert!(app.shows_library());
    assert_eq!(app.names().len(), 3);
    let settings = app.cx.update(|cx| cx.global::<AppData>().settings());
    assert!(settings.onboarding_completed);
    assert!(
        settings.agents.server_on,
        "choosing an agent turns the agent server on"
    );
}

#[gpui_kit::test]
fn double_clicking_a_card_opens_its_first_version_and_back_returns(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    let first = app.keys()[0].clone();
    let name = app.names()[0].clone();

    app.act(|window, cx| window.double_click(format!("card-{first}"), cx));

    let (resume, version) = app.editor_location().expect("the editor is open");
    assert_eq!(resume, name);
    assert_ne!(version, "");

    app.act(|window, cx| window.click("back", cx));
    assert!(app.shows_library());
    assert_eq!(
        app.selected(),
        Some(first),
        "the opened card stays selected"
    );
}

#[gpui_kit::test]
fn arrows_move_the_selection_and_return_opens_it(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    let keys = app.keys();
    let names = app.names();
    app.act(|window, cx| window.click(format!("card-{}", keys[0]), cx));
    assert_eq!(app.selected().as_deref(), Some(keys[0].as_str()));

    app.act(|window, cx| window.press("right", cx));
    assert_eq!(app.selected().as_deref(), Some(keys[1].as_str()));
    app.act(|window, cx| window.press("right", cx));
    app.act(|window, cx| window.press("right", cx));
    assert_eq!(
        app.selected().as_deref(),
        Some(keys[2].as_str()),
        "the last card stays selected"
    );
    app.act(|window, cx| window.press("left", cx));
    assert_eq!(app.selected().as_deref(), Some(keys[1].as_str()));

    app.act(|window, cx| window.press("enter", cx));
    let (resume, _) = app
        .editor_location()
        .expect("Return opens the selected card");
    assert_eq!(resume, names[1]);
}

#[gpui_kit::test]
fn renaming_a_card_changes_its_name(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    let first = app.keys()[0].clone();
    app.act(|window, cx| window.click(format!("card-{first}"), cx));
    let library = app.library();
    app.act(|window, cx| {
        library.update(cx, |library, cx| {
            library.act_on_selected(CardAction::Rename, window, cx);
        });
    });

    app.act(|window, cx| window.press(&command("a"), cx));
    app.act(|window, cx| window.input("Data analyst", cx));
    app.act(|window, cx| window.press("enter", cx));

    assert!(
        app.names().contains(&"Data analyst".to_owned()),
        "{:?}",
        app.names()
    );
}

#[gpui_kit::test]
fn moving_a_card_to_the_trash_asks_first(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    let first = app.keys()[0].clone();
    app.act(|window, cx| window.click(format!("card-{first}"), cx));

    app.act(|window, cx| window.press(&command("backspace"), cx));
    assert_eq!(app.keys().len(), 3, "nothing moves before the confirmation");
    app.act(|window, cx| window.press("escape", cx));
    assert_eq!(
        app.keys().len(),
        3,
        "a cancelled confirmation keeps the card"
    );

    app.act(|window, cx| window.press(&command("backspace"), cx));
    app.act(|window, cx| window.press("enter", cx));
    assert_eq!(app.keys().len(), 2);
    assert!(!app.keys().contains(&first));
    assert!(app.selected().is_some(), "another card takes the selection");
}
