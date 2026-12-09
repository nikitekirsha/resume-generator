//! The window as a person uses it: the onboarding, the library's cards and keys, and the editor.

use std::time::Duration;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AppContext as _, Entity, TestAppContext, WindowHandle, base::Root, px, size};
use rg_app::data::AppData;
use rg_app::editor::{Editor, Zoom};
use rg_app::library::Library;
use rg_app::shell::{Screen, Shell};
use rg_model::NodeId;
use rg_session::{CardAction, LibraryItem};
use rg_store::{AppFolders, Build, Environment, TestClock};
use tempfile::TempDir;

struct App {
    cx: TestAppContext,
    window: WindowHandle<Root>,
    shell: Entity<Shell>,
    clock: TestClock,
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
        let clock = TestClock::new("2026-12-01T12:00:00Z".parse().unwrap());
        let data =
            AppData::open_with_clock(&folders(&home), "en-US".to_owned(), clock.clone()).unwrap();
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
            clock,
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

    /// Opens the example resume that `wanted` picks from the library in the editor.
    fn open_example(
        &mut self,
        wanted: impl Fn(&rg_session::ResumeListing) -> bool,
    ) -> Entity<Editor> {
        let library = self.library();
        let key = self.cx.update(|cx| {
            library
                .read(cx)
                .items()
                .iter()
                .find(|item| matches!(item, LibraryItem::Resume(resume) if wanted(resume)))
                .map(LibraryItem::key)
                .expect("an example resume like that")
        });
        self.act(|window, cx| window.double_click(format!("card-{key}"), cx));
        self.editor().expect("the editor is open")
    }

    fn editor(&mut self) -> Option<Entity<Editor>> {
        self.cx.update(|cx| match self.shell.read(cx).screen() {
            Screen::Editor(editor) => Some(editor.clone()),
            _ => None,
        })
    }

    /// Reads something from the open editor.
    fn read<T>(&mut self, read: impl FnOnce(&Editor, &gpui_kit::App) -> T) -> T {
        let editor = self.editor().expect("the editor is open");
        self.cx.update(|cx| read(editor.read(cx), cx))
    }

    fn section_order(&mut self) -> Vec<NodeId> {
        self.read(|editor, _| {
            editor
                .outline()
                .sections
                .iter()
                .map(|s| s.id.clone())
                .collect()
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

#[gpui_kit::test]
fn undo_takes_back_an_outline_change_and_redo_makes_it_again(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_example(|_| true);
    let hidden = |app: &mut App| app.read(|editor, _| editor.outline().sections[0].hidden);
    assert!(!hidden(&mut app));

    app.act(|window, cx| window.click("section-eye-0", cx));
    assert!(
        hidden(&mut app),
        "the eye hides the section in this version"
    );

    app.act(|window, cx| window.press("secondary-z", cx));
    assert!(!hidden(&mut app), "undo shows it again");
    app.act(|window, cx| window.press("secondary-shift-z", cx));
    assert!(hidden(&mut app), "redo hides it again");
}

#[gpui_kit::test]
fn dragging_a_section_onto_another_moves_it_there(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_example(|_| true);
    let before = app.section_order();
    assert!(before.len() >= 3);

    app.act(|window, cx| window.drag_to("section-0", "section-2", cx));

    let after = app.section_order();
    assert_eq!(
        after[2], before[0],
        "the dragged section takes the place it was dropped on"
    );
    assert_eq!(after[0], before[1]);
}

#[gpui_kit::test]
fn a_version_opens_from_the_outline_and_the_keys_go_round(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_example(|resume| resume.versions.len() == 2);
    let names: Vec<String> = app.read(|editor, _| {
        editor
            .outline()
            .versions
            .iter()
            .map(|v| v.name.clone())
            .collect()
    });
    let open = |app: &mut App| app.editor_location().map(|(_, version)| version);
    assert_eq!(open(&mut app).as_deref(), Some(names[0].as_str()));

    app.act(|window, cx| window.click("version-1", cx));
    assert_eq!(open(&mut app).as_deref(), Some(names[1].as_str()));
    let selected: Vec<bool> =
        app.read(|editor, _| editor.outline().versions.iter().map(|v| v.open).collect());
    assert_eq!(selected, [false, true], "only the open version is selected");

    app.act(|window, cx| window.press("secondary-]", cx));
    assert_eq!(
        open(&mut app).as_deref(),
        Some(names[0].as_str()),
        "the next version after the last is the first"
    );
    app.act(|window, cx| window.press("secondary-[", cx));
    assert_eq!(open(&mut app).as_deref(), Some(names[1].as_str()));
}

#[gpui_kit::test]
fn the_zoom_keys_step_the_zoom_and_fit_follows_the_desk(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_example(|_| true);
    assert_eq!(
        app.read(|editor, _| editor.zoom()),
        Zoom::FitWidth,
        "the page fits at first"
    );

    app.act(|window, cx| window.press("secondary-0", cx));
    assert_eq!(app.read(|editor, _| editor.scale()), 1.);
    app.act(|window, cx| window.press("secondary-=", cx));
    assert_eq!(app.read(|editor, _| editor.scale()), 1.25);
    app.act(|window, cx| window.press("secondary--", cx));
    app.act(|window, cx| window.press("secondary--", cx));
    assert_eq!(app.read(|editor, _| editor.scale()), 0.75);

    app.act(|window, cx| window.press("secondary-9", cx));
    assert_eq!(app.read(|editor, _| editor.zoom()), Zoom::FitWidth);
    let fitted = app.read(|editor, _| editor.scale());
    app.act(|window, cx| window.press("alt-secondary-\\", cx));
    let wider = app.read(|editor, _| editor.scale());
    assert!(
        wider > fitted,
        "without the inspector the fitted page is larger"
    );
}

#[gpui_kit::test]
fn escape_ends_the_quick_preview(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_example(|_| true);

    app.act(|window, cx| window.press("secondary-shift-\\", cx));
    assert!(app.read(|editor, _| editor.previewing()));
    let hint = app
        .cx
        .update_window(app.window.into(), |_, window, _| {
            window.try_find("preview-hint").is_some()
        })
        .unwrap();
    assert!(hint, "the preview says how to end it");
    assert!(
        app.cx
            .update_window(app.window.into(), |_, window, _| window
                .try_find("export")
                .is_none())
            .unwrap(),
        "the preview hides the panels"
    );

    app.act(|window, cx| window.press("escape", cx));
    assert!(!app.read(|editor, _| editor.previewing()));
}

#[gpui_kit::test]
fn the_palette_runs_the_command_it_finds(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_example(|_| true);

    app.act(|window, cx| window.press("secondary-k", cx));
    app.act(|window, cx| window.input("Actual size", cx));
    app.act(|window, cx| window.press("enter", cx));

    assert_eq!(app.read(|editor, _| editor.zoom()), Zoom::Scale(1.));
    let open = app
        .cx
        .update_window(app.window.into(), |_, window, cx| {
            gpui_kit::component::WindowExt::has_active_dialog(window, cx)
        })
        .unwrap();
    assert!(!open, "running a command closes the palette");
}

#[gpui_kit::test]
fn export_writes_the_pdf_into_the_pdf_folder_and_says_so(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_example(|_| true);
    let folder = app
        .cx
        .update(|cx| cx.global::<AppData>().workspace().pdf_folder());

    app.act(|window, cx| window.click("export", cx));

    let pdfs: Vec<_> = std::fs::read_dir(&folder)
        .expect("the PDF folder exists")
        .filter_map(Result::ok)
        .filter(|file| file.path().extension().is_some_and(|e| e == "pdf"))
        .collect();
    assert_eq!(pdfs.len(), 1);
    let toast = app
        .cx
        .update_window(app.window.into(), |_, window, _| {
            window.try_find("show-file").is_some()
        })
        .unwrap();
    assert!(toast, "the toast offers to show the file");
}

#[gpui_kit::test]
fn a_change_is_saved_after_a_short_pause(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    let editor = app.open_example(|_| true);
    let id = app.read(|editor, _| editor.session().resume().id.clone());
    let saved_hidden = |app: &mut App| {
        app.cx.update(|cx| {
            let session = cx
                .global::<AppData>()
                .workspace()
                .open_session(&id)
                .unwrap();
            session.resume().versions[0].excluded.len()
        })
    };
    let before = saved_hidden(&mut app);

    app.act(|window, cx| window.click("section-eye-0", cx));
    assert_eq!(
        saved_hidden(&mut app),
        before,
        "the change waits for a pause"
    );

    app.clock.advance_seconds(1);
    app.cx.executor().advance_clock(Duration::from_millis(200));
    app.settle();
    assert_eq!(saved_hidden(&mut app), before + 1);
    let status = app.cx.update(|cx| editor.read(cx).save_status().clone());
    assert_eq!(status, rg_session::SaveStatus::Saved);
}

#[gpui_kit::test]
fn an_outline_let_go_narrower_than_its_labels_snaps_to_icons(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    let editor = app.open_example(|_| true);
    let panels = app.cx.update(|cx| editor.read(cx).panels().clone());
    assert!(!app.cx.update(|cx| editor.read(cx).outline_compact(cx)));

    app.act(|window, cx| {
        panels.update(cx, |panels, cx| {
            panels.resize_panel(0, px(120.), window, cx);
        });
    });

    let width = app.cx.update(|cx| panels.read(cx).sizes()[0]);
    assert_eq!(width, px(48.));
    assert!(app.cx.update(|cx| editor.read(cx).outline_compact(cx)));
}
