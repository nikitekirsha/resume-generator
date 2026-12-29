//! The window as a person uses it: the onboarding, the library's cards and keys, and the editor.

mod agent;
mod release;

use std::ops::Range;
use std::time::Duration;

use agent::Agent;
use gpui_kit::test::{
    ClickOptions, TestEventExt as _, TestInput, TestQueryExt as _, TestWindowExt as _,
};
use gpui_kit::{
    AnyWindowHandle, AppContext as _, ClipboardItem, ElementInputHandler, Entity, Focusable as _,
    Modifiers, MouseButton, MouseDownEvent, PlatformInput, TestAppContext, WindowHandle,
    base::Root, point, px, size,
};
use rg_app::agents::Agents;
use rg_app::data::AppData;
use rg_app::editor::{Editor, InspectorTab, PickerKind, ProposalView, Zoom};
use rg_app::library::Library;
use rg_app::shell::{Screen, Shell};
use rg_model::{
    BodyKind, Contact, DateRange, Entry, FieldKind, FieldRef, NodeId, NodeKind, SectionBody,
    SectionKind, StyledText,
};
use rg_scene::ValueKind;
use rg_session::{
    CardAction, ContactsLayout, EntryPart, EntryStyle, IncludedNode, LibraryFilter, LibraryItem,
    LinkDisplay, PartColor, Rule, SectionForm,
};
use rg_store::{AppFolders, Build, Environment, TestClock};
use tempfile::TempDir;

struct App {
    cx: TestAppContext,
    window: WindowHandle<Root>,
    shell: Entity<Shell>,
    clock: TestClock,
    home: TempDir,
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
    fn start(cx: TestAppContext) -> Self {
        Self::start_in(cx, tempfile::tempdir().unwrap())
    }

    /// The application on the data in `home`.
    fn start_in(mut cx: TestAppContext, home: TempDir) -> Self {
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
            home,
        };
        app.settle();
        app
    }

    /// The application past the onboarding and the interface tour, with the examples in the
    /// library.
    fn with_examples(cx: TestAppContext) -> Self {
        let app = Self::first_run(cx);
        app.cx.update(|cx| {
            cx.global::<AppData>()
                .change_settings(|settings| settings.interface_tour_shown = true)
                .unwrap();
        });
        app
    }

    /// The application just past the onboarding, with the examples in the library.
    fn first_run(cx: TestAppContext) -> Self {
        let mut app = Self::start(cx);
        app.act(|window, cx| window.click("skip", cx));
        app
    }

    /// The application started again in `cx` on the same data.
    fn restart(self, cx: TestAppContext) -> Self {
        let Self { home, .. } = self;
        Self::start_in(cx, home)
    }

    /// The Settings window, open.
    fn settings(&mut self) -> (AnyWindowHandle, Entity<rg_app::settings::SettingsWindow>) {
        self.cx
            .update(rg_app::settings::window)
            .expect("the Settings window is open")
    }

    /// The Keyboard pane of Settings, showing the commands that match `query`.
    fn keyboard_settings(&mut self, query: &str) {
        self.cx
            .update(|cx| rg_app::settings::open(rg_app::settings::Pane::Keyboard, cx));
        self.settle();
        self.in_settings(|window, cx| window.within("search-commands").click("input-state", cx));
        self.in_settings(|window, cx| window.input(query, cx));
    }

    /// Does something in the Settings window and lets it settle.
    fn in_settings(&mut self, action: impl FnOnce(&mut gpui_kit::Window, &mut gpui_kit::App)) {
        let (window, _) = self.settings();
        self.cx
            .update_window(window, |_, window, cx| action(window, cx))
            .unwrap();
        self.settle();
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
        self.act(|window, cx| window.click(format!("card-{key}"), cx));
        self.editor().expect("the editor is open")
    }

    /// Opens the English example, whose page the tests know.
    fn open_product_designer(&mut self) -> Entity<Editor> {
        self.open_example(|resume| resume.name == "Example: Product designer")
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

    /// Clicks `clicks` times on the page where byte `offset` of `field` is.
    fn click_text(&mut self, field: &FieldRef, offset: usize, clicks: usize) {
        let editor = self.editor().expect("the editor is open");
        let (page, at) = self
            .cx
            .update(|cx| editor.update(cx, |editor, _| editor.page_point(field, offset)))
            .expect("the page shows the field");
        let options = ClickOptions::new()
            .with_offset(at + point(px(1.), px(0.)))
            .with_count(clicks);
        self.act(|window, cx| window.click_with_options(("page", page), options, cx));
    }

    /// The field being edited, its text and its selection.
    fn editing(&mut self) -> Option<(FieldRef, String, Range<usize>)> {
        self.read(|editor, _| {
            editor.editing().map(|editing| {
                let text = editing.text();
                (
                    editing.field().clone(),
                    text.text().to_string(),
                    text.selection(),
                )
            })
        })
    }

    /// The first entry with two bullets or more, as the resume holds it.
    fn entry(&mut self) -> Entry {
        self.read(|editor, _| {
            editor
                .session()
                .resume()
                .sections
                .iter()
                .filter_map(|section| match &section.body {
                    SectionBody::Entries(entries) => Some(entries),
                    _ => None,
                })
                .flatten()
                .find(|entry| entry.bullets.len() >= 2)
                .cloned()
                .expect("an entry with bullets")
        })
    }

    /// How many entries the section of entries `entry` is in holds.
    fn entries_beside(&mut self, entry: &NodeId) -> usize {
        self.read(|editor, _| {
            editor
                .session()
                .resume()
                .sections
                .iter()
                .find_map(|section| match &section.body {
                    SectionBody::Entries(entries) if entries.iter().any(|e| &e.id == entry) => {
                        Some(entries.len())
                    }
                    _ => None,
                })
                .unwrap_or(0)
        })
    }

    /// The section of `kind`.
    fn section(&mut self, kind: SectionKind) -> NodeId {
        self.read(|editor, _| {
            editor
                .session()
                .resume()
                .sections
                .iter()
                .find(|section| section.kind == kind)
                .map(|section| section.id.clone())
                .expect("a section of that kind")
        })
    }

    /// Where, in the window, a point `inside` the block of `node` is: (0, 0) is its corner.
    fn block_point(
        &mut self,
        node: &NodeId,
        inside: impl FnOnce(gpui_kit::Bounds<gpui_kit::Pixels>) -> gpui_kit::Point<gpui_kit::Pixels>,
    ) -> gpui_kit::Point<gpui_kit::Pixels> {
        let (page, bounds) = self
            .read(|editor, _| editor.block_bounds(node))
            .expect("the page shows the block");
        let origin = self.page_origin(page);
        let local = inside(bounds);
        origin + local
    }

    fn page_origin(&mut self, page: usize) -> gpui_kit::Point<gpui_kit::Pixels> {
        let mut origin = None;
        self.act(|window, _| origin = Some(window.find(("page", page)).bounds().origin));
        origin.unwrap()
    }

    /// Moves the pointer to `at` in the window.
    fn point_at(&mut self, at: gpui_kit::Point<gpui_kit::Pixels>) {
        self.act(|window, cx| window.pointer_move(at, None, cx));
    }

    /// Moves the pointer onto the top line of the block of `node`.
    fn hover_block(&mut self, node: &NodeId) {
        let at = self.block_point(node, |bounds| {
            bounds.origin + point(bounds.size.width / 2., px(3.))
        });
        self.point_at(at);
    }

    /// Lets `millis` milliseconds pass.
    fn wait(&mut self, millis: u64) {
        self.cx
            .executor()
            .advance_clock(Duration::from_millis(millis));
        self.settle();
    }

    fn shows(&mut self, id: &'static str) -> bool {
        let mut shown = false;
        self.act(|window, _| shown = window.try_find(id).is_some());
        shown
    }

    /// Clicks the value `value` of `node` on the page.
    fn click_value(&mut self, node: &NodeId, value: ValueKind) {
        let editor = self.editor().expect("the editor is open");
        let (page, at) = self
            .cx
            .update(|cx| editor.update(cx, |editor, _| editor.value_point(node, value)))
            .expect("the page shows the value");
        let options = ClickOptions::new().with_offset(at);
        self.act(|window, cx| window.click_with_options(("page", page), options, cx));
    }

    /// The dates of `entry` as stored.
    fn dates(&mut self, entry: &NodeId) -> DateRange {
        self.read(|editor, _| editor.session().entry_dates(entry).unwrap())
    }

    /// Replaces the text of the field that has the focus with `text` and presses Return.
    fn type_and_return(&mut self, text: &str) {
        self.act(|window, cx| window.press("secondary-a", cx));
        self.act(|window, cx| window.input(text, cx));
        self.act(|window, cx| window.press("enter", cx));
    }

    /// The bullets of the first entry that has two or more, as the open version shows them.
    /// The skills of the first group of the Skills section, with their names.
    fn first_skills(&mut self) -> Vec<(NodeId, String)> {
        let skills = self.section(SectionKind::Skills);
        self.read(|editor, _| {
            let session = editor.session();
            let lang = session.language().clone();
            session
                .resume()
                .sections
                .iter()
                .find(|section| section.id == skills)
                .and_then(|section| match &section.body {
                    SectionBody::SkillGroups(groups) => groups.first().cloned(),
                    _ => None,
                })
                .map_or_else(Vec::new, |group| {
                    group
                        .skills
                        .iter()
                        .map(|skill| {
                            (
                                skill.id.clone(),
                                skill.name.get(&lang).unwrap_or_default().to_owned(),
                            )
                        })
                        .collect::<Vec<_>>()
                })
        })
    }

    /// Goes to the Skills section and opens the tags of its first group; returns its skills.
    fn open_first_skills(&mut self) -> Vec<(NodeId, String)> {
        let skills = self.section(SectionKind::Skills);
        let tags = self.first_skills();
        assert!(tags.len() >= 3);
        let place = self
            .section_order()
            .iter()
            .position(|id| *id == skills)
            .expect("the outline lists Skills");
        self.act(|window, cx| window.press(&command(&format!("shift-{}", place + 1)), cx));
        self.click_text(&FieldRef::new(tags[0].0.clone(), FieldKind::Skill), 0, 1);
        assert!(
            self.read(|editor, _| editor.picker().is_some()),
            "the tags open"
        );
        tags
    }

    fn bullets(&mut self) -> Vec<(NodeId, String)> {
        self.read(|editor, _| {
            let session = editor.session();
            let lang = session.language().clone();
            let entries =
                session
                    .resume()
                    .sections
                    .iter()
                    .filter_map(|section| match &section.body {
                        SectionBody::Entries(entries) => Some(entries),
                        _ => None,
                    });
            entries
                .flatten()
                .find(|entry| entry.bullets.len() >= 2)
                .map_or_else(Vec::new, |entry| {
                    entry
                        .bullets
                        .iter()
                        .map(|bullet| {
                            let text = bullet.text.get(&lang).unwrap_or_default().to_owned();
                            (bullet.id.clone(), text)
                        })
                        .collect()
                })
        })
    }
}

fn bullet_field(id: &NodeId) -> FieldRef {
    FieldRef::new(id.clone(), FieldKind::Bullet)
}

fn name_field() -> FieldRef {
    FieldRef::new(NodeId::header(), FieldKind::Name)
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
fn clicking_a_card_opens_its_first_version_and_back_returns(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    let first = app.keys()[0].clone();
    let name = app.names()[0].clone();

    app.act(|window, cx| window.click(format!("card-{first}"), cx));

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
    app.select_card(&keys[0]);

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
    app.select_card(&first);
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
    app.select_card(&first);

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

impl App {
    /// Moves the card `key` to the Trash, confirming the question.
    fn trash_card(&mut self, key: &str) {
        self.select_card(key);
        self.act(|window, cx| window.press(&command("backspace"), cx));
        self.act(|window, cx| window.press("enter", cx));
    }

    /// Selects the card `key` as the arrow keys do, with the keyboard in the library.
    fn select_card(&mut self, key: &str) {
        let library = self.library();
        self.act(|window, cx| {
            library.update(cx, |library, cx| library.select(key, cx));
            library.focus_handle(cx).focus(window, cx);
        });
    }

    /// The keys of the ticked cards, in order.
    fn ticked(&mut self) -> Vec<String> {
        let library = self.library();
        self.cx
            .update(|cx| library.read(cx).ticked().iter().cloned().collect())
    }

    /// Starts choosing several cards from the menu of the card `key`.
    fn tick_from_menu(&mut self, key: &str) {
        self.act(|window, cx| window.right_click(format!("card-{key}"), cx));
        self.act(|window, cx| {
            let select = window.within("popup-menu").find_by_label("Select");
            let at = select.bounds().center();
            window.pointer_down(at, MouseButton::Left, cx);
            window.pointer_up(at, MouseButton::Left, cx);
        });
    }

    /// Shows one of the sidebar's lists.
    fn show_list(&mut self, filter: LibraryFilter) {
        let library = self.library();
        self.cx
            .update(|cx| library.update(cx, |library, cx| library.show(filter, cx)));
        self.settle();
    }

    /// The ids of the resumes the Trash lists.
    fn trash(&mut self) -> Vec<String> {
        let library = self.library();
        self.cx.update(|cx| {
            library
                .read(cx)
                .trash()
                .iter()
                .map(|trashed| trashed.id.to_string())
                .collect()
        })
    }
}

#[gpui_kit::test]
fn select_in_a_cards_menu_ticks_it_and_clicks_tick_more_until_none_is_ticked(
    cx: &mut TestAppContext,
) {
    let mut app = App::with_examples(cx.clone());
    let keys = app.keys();
    assert_eq!(app.ticked(), Vec::<String>::new());

    app.tick_from_menu(&keys[0]);
    assert_eq!(app.ticked(), vec![keys[0].clone()]);

    app.act(|window, cx| window.click(format!("card-{}", keys[1]), cx));
    assert!(
        app.shows_library(),
        "a click ticks the card, it does not open"
    );
    let mut both = vec![keys[0].clone(), keys[1].clone()];
    both.sort();
    assert_eq!(app.ticked(), both);

    app.act(|window, cx| window.click(format!("tick-{}", keys[0]), cx));
    assert_eq!(
        app.ticked(),
        vec![keys[1].clone()],
        "a click on the checkbox of a ticked card unticks it"
    );

    app.act(|window, cx| window.click(format!("card-{}", keys[1]), cx));
    assert_eq!(app.ticked(), Vec::<String>::new());
    app.act(|window, cx| window.click(format!("card-{}", keys[1]), cx));
    assert!(
        app.editor_location().is_some(),
        "with no card ticked a click opens again"
    );
}

#[gpui_kit::test]
fn select_all_ticks_every_card_and_then_unticks_them_and_esc_unticks_too(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    let keys = app.keys();
    app.tick_from_menu(&keys[0]);

    app.act(|window, cx| window.click("tick-all", cx));
    assert_eq!(app.ticked().len(), 3);
    app.act(|window, cx| window.click("tick-all", cx));
    assert_eq!(
        app.ticked(),
        Vec::<String>::new(),
        "the same button unticks all"
    );

    app.tick_from_menu(&keys[0]);
    app.act(|window, cx| window.press("escape", cx));
    assert_eq!(app.ticked(), Vec::<String>::new());
}

#[gpui_kit::test]
fn the_ticked_resumes_go_to_the_trash_together_and_one_undo_brings_them_back(
    cx: &mut TestAppContext,
) {
    let mut app = App::with_examples(cx.clone());
    let keys = app.keys();
    app.tick_from_menu(&keys[0]);
    app.act(|window, cx| window.click(format!("card-{}", keys[2]), cx));

    app.act(|window, cx| window.click("trash-ticked", cx));
    assert_eq!(app.keys().len(), 3, "nothing moves before the confirmation");
    app.act(|window, cx| window.press("enter", cx));

    assert_eq!(app.keys(), vec![keys[1].clone()]);
    assert_eq!(app.ticked(), Vec::<String>::new());

    app.act(|window, cx| window.click("toast-action", cx));
    assert_eq!(app.keys(), keys, "Undo puts both back");
}

#[gpui_kit::test]
fn a_trashed_resume_comes_back_with_the_toasts_undo_or_from_the_trash(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    let first = app.keys()[0].clone();
    app.trash_card(&first);
    assert!(!app.keys().contains(&first));
    app.act(|window, cx| window.click("toast-action", cx));
    assert!(app.keys().contains(&first), "Undo puts it back");

    app.trash_card(&first);
    app.show_list(LibraryFilter::Trash);
    assert_eq!(app.trash(), vec![first.clone()]);
    app.act(|window, cx| window.click(("put-back", 0usize), cx));
    assert_eq!(app.trash(), Vec::<String>::new());
    app.show_list(LibraryFilter::All);
    assert!(app.keys().contains(&first));
}

impl App {
    /// Opens an example and renames it here to "Here" after another copy, renamed
    /// "Elsewhere", was saved to its file, so that the editor's save finds the file changed.
    fn conflicted_editor(&mut self) -> Entity<Editor> {
        let editor = self.open_example(|_| true);
        let rename = |name: &str| rg_session::Intent::RenameResume {
            name: name.to_owned(),
        };
        self.cx.update(|cx| {
            let id = editor.read(cx).id().clone();
            let mut other = cx
                .global::<AppData>()
                .workspace()
                .open_session(&id)
                .unwrap();
            other.apply(rename("Elsewhere")).unwrap();
            let now = other.now();
            assert_eq!(other.save_now(now), rg_session::Flush::Saved);
            editor.update(cx, |editor, _| {
                editor.session().apply(rename("Here")).unwrap();
            });
        });
        self.clock.advance_seconds(1);
        self.wait(200);
        let conflicted = self.cx.update(|cx| editor.read(cx).in_conflict());
        assert!(conflicted, "the save found the other copy");
        editor
    }
}

#[gpui_kit::test]
fn the_status_bar_asks_which_copy_stays_after_the_file_changed_elsewhere(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    let editor = app.conflicted_editor();
    app.act(|window, cx| window.click("changed-elsewhere", cx));
    app.act(|window, cx| window.click("keep-this-copy", cx));
    let conflicted = app.cx.update(|cx| editor.read(cx).in_conflict());
    assert!(!conflicted);
    app.act(|window, cx| window.click("back", cx));
    assert!(app.names().contains(&"Here".to_owned()));
}

#[gpui_kit::test]
fn cancel_in_the_question_which_copy_stays_closes_it_and_keeps_both_copies(
    cx: &mut TestAppContext,
) {
    let mut app = App::with_examples(cx.clone());
    let editor = app.conflicted_editor();
    app.act(|window, cx| window.click("changed-elsewhere", cx));
    app.act(|window, cx| window.click("conflict-cancel", cx));
    assert!(!app.shows("keep-this-copy"));
    let conflicted = app.cx.update(|cx| editor.read(cx).in_conflict());
    assert!(conflicted, "the question can be asked again");
}

#[gpui_kit::test]
fn leaving_a_resume_whose_file_changed_elsewhere_asks_which_copy_stays_first(
    cx: &mut TestAppContext,
) {
    let mut app = App::with_examples(cx.clone());
    app.conflicted_editor();
    app.act(|window, cx| window.click("back", cx));
    assert!(app.editor().is_some(), "the editor waits for the answer");
    app.act(|window, cx| window.click("take-other-copy", cx));
    assert!(app.editor().is_none(), "the library shows after the choice");
    assert!(app.names().contains(&"Elsewhere".to_owned()));
}

#[gpui_kit::test]
fn quitting_with_a_resume_changed_elsewhere_asks_which_copy_stays_first(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.conflicted_editor();
    app.act(|window, cx| window.dispatch_action(Box::new(rg_app::commands::Quit), cx));
    assert!(app.shows("keep-this-copy"));
    assert!(app.editor().is_some());
}

#[cfg(unix)]
#[gpui_kit::test]
fn leaving_a_resume_that_could_not_be_saved_asks_before_it_closes(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt as _;

    let mut app = App::with_examples(cx.clone());
    let editor = app.open_product_designer();
    let root = app
        .cx
        .update(|cx| cx.global::<AppData>().workspace().root().to_path_buf());
    let permissions = |mode| std::fs::Permissions::from_mode(mode);
    std::fs::set_permissions(&root, permissions(0o555)).unwrap();
    app.cx.update(|cx| {
        editor.update(cx, |editor, _| {
            let rename = rg_session::Intent::RenameResume {
                name: "Unsaved".to_owned(),
            };
            editor.session().apply(rename).unwrap();
        });
    });

    app.act(|window, cx| window.click("back", cx));
    let asked = dialog_open(&mut app);
    app.act(|window, cx| window.press("escape", cx));
    let stayed = app.editor().is_some();
    std::fs::set_permissions(&root, permissions(0o755)).unwrap();

    assert!(asked, "leaving asks first");
    assert!(stayed, "Cancel keeps the resume open");
    app.act(|window, cx| window.click("back", cx));
    assert!(app.shows_library(), "a save that works closes it");
    assert!(app.names().contains(&"Unsaved".to_owned()));
}

#[gpui_kit::test]
fn while_the_library_moves_it_takes_no_new_resume_and_quitting_asks_first(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.cx.update(|cx| {
        rg_app::backups::hold_on(rg_app::backups::StorageWork::Moving, cx);
    });
    app.settle();

    app.act(|window, cx| window.click("new-resume", cx));
    assert_eq!(app.keys().len(), 3, "New resume waits for the move");
    app.act(|window, cx| window.dispatch_action(Box::new(rg_app::commands::Quit), cx));
    assert!(dialog_open(&mut app), "quitting asks first");
    app.act(|window, cx| window.press("escape", cx));

    app.cx.update(rg_app::backups::release);
    app.settle();
    app.act(|window, cx| window.click("new-resume", cx));
    assert!(app.editor().is_some(), "New resume works after the move");
}

#[gpui_kit::test]
fn a_download_of_an_earlier_run_is_removed_at_the_start(
    cx: &mut TestAppContext,
    restarted: &mut TestAppContext,
) {
    let app = App::with_examples(cx.clone());
    let download = app
        .cx
        .update(|cx| cx.global::<AppData>().home().join(".update"));
    std::fs::create_dir_all(&download).unwrap();
    std::fs::write(download.join("package"), "an earlier version").unwrap();

    let _app = app.restart(restarted.clone());

    assert!(!download.exists());
}

#[gpui_kit::test]
fn a_damaged_resume_comes_back_from_a_saved_state(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    let first = app.keys()[0].clone();
    let file = app.cx.update(|cx| {
        let workspace = cx.global::<AppData>().workspace();
        let id = NodeId::parse(&first).unwrap();
        workspace.open_session(&id).unwrap().mark_state().unwrap();
        let item = workspace
            .library()
            .unwrap()
            .into_iter()
            .find(|item| item.key() == first)
            .unwrap();
        workspace.root().join(item.file())
    });
    std::fs::write(&file, "{ not a resume").unwrap();
    let library = app.library();
    app.cx.update(|cx| library.update(cx, Library::reload));
    app.settle();
    let card = |app: &mut App| {
        app.cx.update(|cx| {
            library
                .read(cx)
                .items()
                .iter()
                .find(|item| item.key() == first)
                .cloned()
                .unwrap()
        })
    };
    let damaged = card(&mut app)
        .actions()
        .contains(&CardAction::RestoreSavedState);
    assert!(damaged, "the damaged card offers a saved state");

    app.act(|window, cx| window.click(format!("card-{first}"), cx));
    app.act(|window, cx| window.click("toast-action", cx));
    app.act(|window, cx| window.click(("restore-saved-state", 0usize), cx));
    let restored = matches!(card(&mut app), LibraryItem::Resume(_));
    assert!(restored, "the card is a resume again");
}

#[gpui_kit::test]
fn deleting_from_the_trash_asks_first_and_removes_the_resume_for_good(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    let first = app.keys()[0].clone();
    app.trash_card(&first);
    app.show_list(LibraryFilter::Trash);
    app.act(|window, cx| window.click(("delete-now", 0usize), cx));
    assert_eq!(
        app.trash(),
        vec![first.clone()],
        "nothing goes before the answer"
    );
    app.act(|window, cx| window.press("enter", cx));
    assert_eq!(app.trash(), Vec::<String>::new());
    let trashed = app
        .cx
        .update(|cx| cx.global::<AppData>().workspace().trash().unwrap());
    assert_eq!(trashed, vec![]);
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
fn the_preview_from_the_eye_ends_with_esc_or_its_own_keys(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_example(|_| true);

    // The keyboard was in the outline, which the preview hides.
    app.act(|window, cx| window.click("section-1", cx));
    app.act(|window, cx| window.click("preview", cx));
    assert!(app.read(|editor, _| editor.previewing()));
    app.act(|window, cx| window.press("escape", cx));
    assert!(
        !app.read(|editor, _| editor.previewing()),
        "Esc ends the preview the eye started"
    );

    let bullet = app.bullets()[0].0.clone();
    app.click_text(&bullet_field(&bullet), 0, 1);
    app.act(|window, cx| window.press("secondary-shift-\\", cx));
    assert!(app.read(|editor, _| editor.previewing()));
    app.act(|window, cx| window.press("secondary-shift-\\", cx));
    assert!(
        !app.read(|editor, _| editor.previewing()),
        "the preview's keys end it too"
    );
}

#[gpui_kit::test]
fn the_page_stays_centered_on_entering_and_leaving_the_preview(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_example(|_| true);
    let fitted = app.read(|editor, _| editor.scale());

    // The window draws once after the action, and again only when something asks it to.
    let run_and_draw_once = |app: &mut App, action: Box<dyn gpui_kit::Action>| {
        app.cx
            .update_window(app.window.into(), |_, window, cx| {
                window.dispatch_action(action, cx);
            })
            .unwrap();
        app.cx.run_until_parked();
        app.cx
            .update_window(app.window.into(), |_, window, _| {
                let desk = window.find("desk").bounds();
                let page = window.find(("page", 0_usize)).bounds();
                (desk.center().x - page.center().x).abs()
            })
            .unwrap()
    };

    let off_center = run_and_draw_once(&mut app, Box::new(rg_app::commands::Preview));
    assert!(app.read(|editor, _| editor.previewing()));
    assert!(off_center < px(1.), "the preview's page is centered");
    assert!(
        app.read(|editor, _| editor.scale()) > fitted,
        "the page fits the wider desk"
    );

    let off_center = run_and_draw_once(&mut app, Box::new(rg_app::commands::ClosePreview));
    assert!(!app.read(|editor, _| editor.previewing()));
    assert!(off_center < px(1.), "the page is centered again");
    assert_eq!(app.read(|editor, _| editor.scale()), fitted);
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
            window.try_find("toast-action").is_some()
        })
        .unwrap();
    assert!(toast, "the toast offers to show the file");
}

#[gpui_kit::test]
fn a_press_on_a_control_of_the_title_bar_stays_with_the_control(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_example(|_| true);
    let reaches_the_bar = |app: &mut App, position| {
        app.cx
            .update_window(app.window.into(), |_, window, cx| {
                let press = PlatformInput::MouseDown(MouseDownEvent {
                    button: MouseButton::Left,
                    position,
                    modifiers: Modifiers::default(),
                    click_count: 1,
                    first_mouse: false,
                });
                window.dispatch_event(press, cx).propagate
            })
            .unwrap()
    };
    let place = |app: &mut App, id: &'static str| {
        app.cx
            .update_window(app.window.into(), |_, window, _| window.find(id).bounds())
            .unwrap()
    };

    for id in [
        "toggle-outline",
        "back",
        "search",
        "toggle-inspector",
        "settings",
        "export",
    ] {
        let center = place(&mut app, id).center();
        assert!(!reaches_the_bar(&mut app, center), "{id}");
    }

    // The gap between the search and the buttons on the right still moves the window.
    let (search, undo) = (place(&mut app, "search"), place(&mut app, "undo"));
    let gap = point((search.right() + undo.left()) / 2., search.center().y);
    assert!(reaches_the_bar(&mut app, gap));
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

#[gpui_kit::test]
fn clicking_text_places_the_caret_there(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_example(|_| true);

    app.click_text(&name_field(), 3, 1);

    let (field, _, selection) = app.editing().expect("the click starts editing");
    assert_eq!(field, name_field());
    assert_eq!(selection, 3..3);
}

#[gpui_kit::test]
fn a_double_click_selects_a_word(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let (first, text) = app.bullets()[0].clone();
    let word_end = text.find(' ').expect("a bullet of several words");

    app.click_text(&bullet_field(&first), 1, 2);

    let (_, _, selection) = app.editing().unwrap();
    assert_eq!(selection, 0..word_end);
}

#[gpui_kit::test]
fn typing_in_a_field_is_one_undo_step(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_example(|_| true);
    let before = app.read(|editor, _| editor.session().undo_label().map(str::to_owned));
    app.click_text(&name_field(), 0, 1);

    app.act(|window, cx| window.input("Dr ", cx));

    let (_, text, selection) = app.editing().unwrap();
    assert!(text.starts_with("Dr "));
    assert_eq!(selection, 3..3);
    let name = |app: &mut App| {
        app.read(|editor, _| {
            let session = editor.session();
            session
                .resume()
                .header
                .name
                .get(session.language())
                .map(str::to_owned)
        })
    };
    assert_eq!(
        name(&mut app).as_deref(),
        Some(text.as_str()),
        "the session has every keystroke"
    );

    app.act(|window, cx| window.press("secondary-z", cx));
    let undone = name(&mut app).unwrap_or_default();
    assert!(
        !undone.starts_with('D'),
        "one undo takes the whole burst back"
    );
    let (_, shown, _) = app.editing().expect("editing goes on");
    assert_eq!(shown, undone);
    assert_eq!(
        app.read(|editor, _| editor.session().undo_label().map(str::to_owned)),
        before
    );
}

#[gpui_kit::test]
fn return_in_a_bullet_creates_the_next_bullet(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_example(|_| true);
    let bullets = app.bullets();
    let (first, text) = bullets[0].clone();
    app.click_text(&bullet_field(&first), text.len(), 1);

    app.act(|window, cx| window.press("enter", cx));

    let after = app.bullets();
    assert_eq!(after.len(), bullets.len() + 1);
    assert_eq!(after[1].1, "");
    let (field, _, selection) = app.editing().unwrap();
    assert_eq!(
        field,
        bullet_field(&after[1].0),
        "the caret goes to the new bullet"
    );
    assert_eq!(selection, 0..0);
}

#[gpui_kit::test]
fn backspace_in_an_empty_bullet_removes_it(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_example(|_| true);
    let bullets = app.bullets();
    let (first, text) = bullets[0].clone();
    app.click_text(&bullet_field(&first), text.len(), 1);
    app.act(|window, cx| window.press("enter", cx));
    assert_eq!(app.bullets().len(), bullets.len() + 1);

    app.act(|window, cx| window.press("backspace", cx));

    assert_eq!(app.bullets(), bullets);
    let (field, _, selection) = app.editing().unwrap();
    assert_eq!(
        field,
        bullet_field(&first),
        "the caret goes back to the bullet above"
    );
    assert_eq!(selection, text.len()..text.len());
}

#[gpui_kit::test]
fn pasting_three_lines_into_a_bullet_makes_three_bullets(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_example(|_| true);
    let bullets = app.bullets();
    let (first, text) = bullets[0].clone();
    app.click_text(&bullet_field(&first), text.len(), 1);
    app.act(|window, cx| window.press("secondary-a", cx));
    app.cx.update(|cx| {
        cx.write_to_clipboard(ClipboardItem::new_string(
            "Cut costs\n- Led a team\nShipped it".to_owned(),
        ));
    });

    app.act(|window, cx| window.press("secondary-v", cx));

    let after: Vec<String> = app.bullets().into_iter().map(|(_, text)| text).collect();
    assert_eq!(after[..3], ["Cut costs", "Led a team", "Shipped it"]);
    assert_eq!(after.len(), bullets.len() + 2);
    let (field, _, _) = app.editing().unwrap();
    assert_eq!(
        field,
        bullet_field(&app.bullets()[2].0),
        "the caret ends in the last one"
    );
}

impl App {
    /// The text of the bullet `id` with its bold words and links.
    fn styled_bullet(&mut self, id: &NodeId) -> StyledText {
        let field = bullet_field(id);
        self.read(|editor, _| editor.session().editable_field(&field).unwrap().text)
    }

    /// Selects the first word of the first bullet with a double click; the bullet, its text
    /// and the word's length.
    fn select_first_word(&mut self) -> (NodeId, String, usize) {
        let (first, text) = self.bullets()[0].clone();
        self.click_text(&bullet_field(&first), 1, 2);
        let length = text.find(' ').unwrap();
        (first, text, length)
    }
}

#[gpui_kit::test]
fn the_toolbar_over_selected_text_makes_it_bold_and_undo_takes_it_back(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let (first, text, word) = app.select_first_word();
    assert!(app.shows("text-toolbar"));
    assert!(!app.shows("block-toolbar"), "one toolbar at a time");

    app.act(|window, cx| window.click("text-bold", cx));

    let styled = app.styled_bullet(&first);
    assert_eq!(styled.as_str(), text);
    assert!(styled.is_bold(&(0..word)) && !styled.is_bold(&(0..word + 2)));
    assert_eq!(app.editing().unwrap().2, 0..word, "the word stays selected");
    assert!(app.shows("text-toolbar"));

    app.act(|window, cx| window.press("secondary-b", cx));
    assert!(
        !app.styled_bullet(&first).is_styled(),
        "the key takes it off"
    );
    app.act(|window, cx| window.press("secondary-z", cx));
    assert!(app.styled_bullet(&first).is_bold(&(0..word)));
}

#[gpui_kit::test]
fn the_text_toolbar_shows_only_for_a_selection_in_a_text_that_takes_styles(
    cx: &mut TestAppContext,
) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let (first, _) = app.bullets()[0].clone();
    app.click_text(&bullet_field(&first), 1, 1);
    assert!(!app.shows("text-toolbar"), "a caret is no selection");

    app.click_text(&name_field(), 1, 2);
    assert!(!app.editing().unwrap().2.is_empty());
    assert!(!app.shows("text-toolbar"), "the theme sets the name");
    app.act(|window, cx| window.press("secondary-b", cx));
    assert!(app.read(|editor, _| {
        let name = editor.session().editable_field(&name_field()).unwrap();
        !name.text.is_styled()
    }));
}

#[gpui_kit::test]
fn a_link_is_set_changed_and_removed_in_its_popover_and_the_text_stays_selected(
    cx: &mut TestAppContext,
) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let (first, _, word) = app.select_first_word();
    let links = |app: &mut App| -> Vec<String> {
        app.styled_bullet(&first)
            .links()
            .map(str::to_owned)
            .collect()
    };

    app.act(|window, cx| window.click("text-link", cx));
    app.act(|window, cx| window.input("not a link", cx));
    app.act(|window, cx| window.press("enter", cx));
    assert!(
        app.read(|editor, _| editor.picker().is_some()),
        "it says why"
    );
    assert_eq!(links(&mut app), Vec::<String>::new());

    app.act(|window, cx| window.press("secondary-a", cx));
    app.act(|window, cx| window.input("example.com/work", cx));
    app.act(|window, cx| window.press("enter", cx));
    assert_eq!(links(&mut app), ["example.com/work"]);
    assert!(app.read(|editor, _| editor.picker().is_none()));
    let (field, _, selection) = app.editing().expect("the text is edited on");
    assert_eq!((field, selection), (bullet_field(&first), 0..word));

    app.act(|window, cx| window.click("text-link", cx));
    app.act(|window, cx| window.press("secondary-a", cx));
    app.act(|window, cx| window.input("example.com/other", cx));
    app.act(|window, cx| window.click("text-link-done", cx));
    assert_eq!(links(&mut app), ["example.com/other"]);

    app.act(|window, cx| window.click("text-link", cx));
    app.act(|window, cx| window.click("text-link-remove", cx));
    assert_eq!(links(&mut app), Vec::<String>::new());
    assert_eq!(app.editing().unwrap().2, 0..word);
}

#[gpui_kit::test]
fn an_entry_gets_a_link_from_its_toolbar_and_a_language_its_own_until_it_takes_the_shared_one_back(
    cx: &mut TestAppContext,
) {
    let mut app = App::with_examples(cx.clone());
    app.open_example(|resume| resume.name.contains("German and English"));
    let entry = app.entry().id;
    let links = |app: &mut App| {
        app.read(|editor, _| {
            let link = editor.session().entry_link(&entry).unwrap();
            (link.shared, link.own)
        })
    };
    let link = |text: &str| Some(text.to_owned());

    app.hover_block(&entry);
    app.act(|window, cx| window.click("block-link", cx));
    app.type_and_return("not a link");
    assert!(
        app.read(|editor, _| editor.picker().is_some()),
        "it says why"
    );
    app.type_and_return("example.com");
    assert_eq!(links(&mut app), (link("example.com"), None));
    assert!(app.read(|editor, _| editor.picker().is_none()));

    app.click_value(&entry, ValueKind::Link);
    app.act(|window, cx| window.click(("entry-link-own", 1usize), cx));
    app.type_and_return("example.de");
    assert_eq!(links(&mut app), (link("example.com"), link("example.de")));

    app.act(|window, cx| window.click("language", cx));
    app.act(|window, cx| window.within("popup-menu").click(1usize, cx));
    assert_eq!(links(&mut app), (link("example.com"), None));
    app.act(|window, cx| window.click("language", cx));
    app.act(|window, cx| window.within("popup-menu").click(0usize, cx));

    app.click_value(&entry, ValueKind::Link);
    assert!(!app.shows("entry-link-remove"), "the switch takes it back");
    app.act(|window, cx| window.click(("entry-link-own", 1usize), cx));
    app.act(|window, cx| window.click("entry-link-done", cx));
    assert_eq!(links(&mut app), (link("example.com"), None));

    app.click_value(&entry, ValueKind::Link);
    app.act(|window, cx| window.click("entry-link-remove", cx));
    assert_eq!(links(&mut app), (None, None));
}

#[gpui_kit::test]
fn copied_text_keeps_its_styles_on_the_page_and_is_plain_elsewhere(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let (first, text, word) = app.select_first_word();
    app.act(|window, cx| window.press("secondary-b", cx));
    app.act(|window, cx| window.press("secondary-c", cx));
    let copied = app
        .cx
        .update(|cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(copied.as_deref(), Some(&text[..word]));

    let (second, other) = app.bullets()[1].clone();
    app.click_text(&bullet_field(&second), other.len(), 1);
    app.act(|window, cx| window.press("secondary-v", cx));
    let pasted = app.styled_bullet(&second);
    assert_eq!(pasted.as_str(), format!("{other}{}", &text[..word]));
    assert!(pasted.is_bold(&(other.len()..pasted.len())));

    app.click_text(&name_field(), 0, 1);
    app.act(|window, cx| window.press("secondary-v", cx));
    let name = app.read(|editor, _| editor.session().editable_field(&name_field()).unwrap().text);
    assert!(name.starts_with(&text[..word]) && !name.is_styled());
    assert_eq!(app.bullets()[0], (first, text));
}

#[gpui_kit::test]
fn tab_goes_to_the_next_field_in_reading_order(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_example(|_| true);
    let order = app.read(|editor, _| editor.session().field_order());
    app.click_text(&name_field(), 0, 1);

    app.act(|window, cx| window.press("tab", cx));
    assert_eq!(app.editing().unwrap().0, order[1]);
    app.act(|window, cx| window.press("shift-tab", cx));
    assert_eq!(app.editing().unwrap().0, order[0]);
    app.act(|window, cx| window.press("escape", cx));
    assert_eq!(app.editing(), None, "Esc ends editing");
}

#[gpui_kit::test]
fn option_down_moves_the_bullet_being_edited(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_example(|_| true);
    let bullets = app.bullets();
    let (first, _) = bullets[0].clone();
    app.click_text(&bullet_field(&first), 2, 1);

    app.act(|window, cx| window.press("alt-down", cx));

    let after = app.bullets();
    assert_eq!(after[1], bullets[0]);
    assert_eq!(after[0], bullets[1]);
    let (field, _, selection) = app.editing().unwrap();
    assert_eq!(
        field,
        bullet_field(&first),
        "editing goes on in the moved bullet"
    );
    assert_eq!(selection, 2..2);
}

#[gpui_kit::test]
fn composed_text_is_inserted_once_when_committed(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    let editor = app.open_example(|_| true);
    app.click_text(&name_field(), 0, 1);

    app.act(|window, cx| {
        let bounds = window.find("desk").bounds();
        let mut input = TestInput::new(ElementInputHandler::new(bounds, editor.clone()), window);
        input.compose_text(None, "に", None, cx);
        assert_eq!(input.marked_text_range(cx), Some(0..1));
        input.compose_text(None, "日本", None, cx);
        input.commit_text("日本", cx);
        assert_eq!(input.marked_text_range(cx), None);
    });

    let (_, text, selection) = app.editing().unwrap();
    assert!(text.starts_with("日本"), "{text}");
    assert!(!text.contains('に'));
    assert_eq!(text.matches("日本").count(), 1);
    assert_eq!(selection, 6..6);
}

#[gpui_kit::test]
fn the_toolbar_stays_while_the_pointer_travels_from_its_block_onto_it(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let entry = app.entry();
    let count = app.entries_beside(&entry.id);
    app.hover_block(&entry.id);
    assert!(
        app.shows("block-toolbar"),
        "the toolbar shows over the entry"
    );

    let mut toolbar = None;
    app.act(|window, _| toolbar = Some(window.find("block-toolbar").bounds()));
    let toolbar = toolbar.unwrap();
    let gap = point(toolbar.center().x, toolbar.bottom() + px(2.));
    app.point_at(gap);
    app.wait(400);
    assert!(app.shows("block-toolbar"), "the gap keeps it");
    app.point_at(toolbar.center());
    app.wait(400);
    assert!(app.shows("block-toolbar"), "and so does the toolbar itself");

    app.act(|window, cx| window.click("block-duplicate", cx));
    assert_eq!(app.entries_beside(&entry.id), count + 1);

    app.point_at(point(px(1.), px(1.)));
    app.wait(400);
    assert!(!app.shows("block-toolbar"), "leaving the page closes it");
}

#[gpui_kit::test]
fn the_plus_of_a_bullets_handle_adds_a_bullet_below_and_a_click_on_its_grip_moves_nothing(
    cx: &mut TestAppContext,
) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let bullets = app.bullets();
    app.hover_block(&bullets[0].0);

    app.act(|window, cx| window.click("block-handle-grip", cx));
    assert_eq!(app.bullets(), bullets, "the grip only drags");
    assert!(app.editing().is_none());

    app.hover_block(&bullets[0].0);
    app.act(|window, cx| window.click("block-handle-add", cx));
    let after = app.bullets();
    assert_eq!(after.len(), bullets.len() + 1);
    assert_eq!(after[0], bullets[0]);
    assert_eq!(after[1].1, "", "an empty bullet below the first");
    assert_eq!(
        app.editing().map(|(field, _, _)| field.node),
        Some(after[1].0.clone()),
        "and the caret in it"
    );
}

#[gpui_kit::test]
fn dragging_a_bullet_by_its_grip_moves_it_below_the_next(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let bullets = app.bullets();
    app.hover_block(&bullets[0].0);
    let mut handle = None;
    app.act(|window, _| handle = Some(window.find("block-handle-grip").bounds().center()));
    let below = app.block_point(&bullets[1].0, |bounds| {
        point(bounds.origin.x + px(20.), bounds.bottom() - px(1.))
    });

    app.act(|window, cx| window.drag(handle.unwrap(), below, cx));

    let after = app.bullets();
    assert_eq!(after[0], bullets[1]);
    assert_eq!(after[1], bullets[0]);
}

#[gpui_kit::test]
fn command_d_duplicates_the_entry_being_edited_and_undo_removes_the_copy(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let entry = app.entry();
    let count = app.entries_beside(&entry.id);
    app.click_text(&FieldRef::new(entry.id.clone(), FieldKind::Title), 1, 1);

    app.act(|window, cx| window.press(&command("d"), cx));

    assert_eq!(app.entries_beside(&entry.id), count + 1);
    let (field, _, _) = app.editing().expect("the copy's title is edited");
    assert_eq!(field.field, FieldKind::Title);
    assert_ne!(field.node, entry.id);
    app.act(|window, cx| window.press("escape", cx));
    app.act(|window, cx| window.press(&command("z"), cx));
    assert_eq!(app.entries_beside(&entry.id), count);
}

#[gpui_kit::test]
fn command_backspace_deletes_the_entry_under_the_pointer_once_confirmed(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let entry = app.entry();
    let count = app.entries_beside(&entry.id);
    app.hover_block(&entry.id);

    app.act(|window, cx| window.press(&command("backspace"), cx));
    assert_eq!(app.entries_beside(&entry.id), count, "it asks first");
    app.act(|window, cx| window.press("enter", cx));

    let left = app.entry().id;
    assert_ne!(left, entry.id);
    assert_eq!(app.entries_beside(&left), count - 1);
}

#[gpui_kit::test]
fn a_year_picked_from_the_list_is_stored_at_once(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let entry = app.entry();
    let before = app.dates(&entry.id).start.expect("the entry has a start");
    app.click_value(&entry.id, ValueKind::Dates);
    assert!(
        app.read(|editor, _| editor.picker().is_some()),
        "the dates open"
    );

    app.act(|window, cx| window.press("enter", cx));
    app.act(|window, cx| window.press("down", cx));
    app.act(|window, cx| window.press("enter", cx));

    let start = app.dates(&entry.id).start.expect("the start stays a date");
    assert_eq!(
        (start.year, start.month),
        (before.year - 1, before.month),
        "the year one below the stored one is stored with the same month"
    );
}

#[gpui_kit::test]
fn a_phone_number_added_to_the_contacts_is_formatted_and_kept(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let contacts = app.read(|editor, _| editor.session().resume().contacts.len());
    app.hover_block(&NodeId::contacts());
    app.act(|window, cx| window.click("block-handle-add", cx));
    assert!(
        app.read(|editor, _| editor.picker().is_some()),
        "the contact opens"
    );
    app.act(|window, cx| window.within("contact-kind").click(1usize, cx));
    app.act(|window, cx| window.input("4155550142", cx));
    app.act(|window, cx| window.press("enter", cx));

    let stored = app.read(|editor, _| editor.session().resume().contacts.clone());
    assert_eq!(stored.len(), contacts + 1);
    assert!(matches!(
        stored.last(),
        Some(Contact::Phone { number, .. }) if number == "+14155550142"
    ));
    assert_eq!(app.read(|editor, _| editor.picker().cloned()), None);
}

#[gpui_kit::test]
fn a_calling_code_typed_for_a_phone_chooses_the_country_later_numbers_are_read_in(
    cx: &mut TestAppContext,
) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    app.hover_block(&NodeId::contacts());
    app.act(|window, cx| window.click("block-handle-add", cx));
    app.act(|window, cx| window.within("contact-kind").click(1usize, cx));
    app.act(|window, cx| window.input("+995", cx));
    app.act(|window, cx| window.press("secondary-a", cx));
    app.act(|window, cx| window.press("backspace", cx));
    app.act(|window, cx| window.input("555 12 34 56", cx));
    app.act(|window, cx| window.press("enter", cx));

    let stored = app.read(|editor, _| editor.session().resume().contacts.clone());
    assert!(
        matches!(
            stored.last(),
            Some(Contact::Phone { number, region, .. })
                if number == "+995555123456" && region.as_deref() == Some("GE")
        ),
        "{:?}",
        stored.last()
    );
}

#[gpui_kit::test]
fn the_contact_popover_adds_text_such_as_a_place_to_the_contact_line(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    app.hover_block(&NodeId::contacts());
    app.act(|window, cx| window.click("block-handle-add", cx));
    app.act(|window, cx| window.within("contact-kind").click(3usize, cx));
    app.act(|window, cx| window.input("Open to relocation", cx));
    app.act(|window, cx| window.press("enter", cx));

    let (stored, lang) = app.read(|editor, _| {
        let session = editor.session();
        let resume = session.resume();
        (resume.contacts.clone(), resume.languages.primary.clone())
    });
    assert!(
        matches!(
            stored.last(),
            Some(Contact::Location { text, .. }) if text.get(&lang) == Some("Open to relocation")
        ),
        "{:?}",
        stored.last()
    );
    assert_eq!(app.read(|editor, _| editor.picker().cloned()), None);
}

#[gpui_kit::test]
fn hiding_a_section_from_its_settings_hides_it_in_this_version_only(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let experience = app.section(SectionKind::Experience);
    app.hover_block(&experience);
    app.act(|window, cx| window.click("block-settings", cx));
    app.act(|window, cx| window.click("section-hide", cx));

    let hidden = app.read(|editor, _| {
        editor
            .outline()
            .sections
            .iter()
            .find(|section| section.id == experience)
            .map(|section| section.hidden)
    });
    assert_eq!(hidden, Some(true));
}

#[gpui_kit::test]
fn dragging_a_tag_onto_another_moves_it_there(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let before = app.open_first_skills();

    app.act(|window, cx| window.drag_to(("tag", 0usize), ("tag", 2usize), cx));

    let after = app.first_skills();
    assert_eq!(after[2], before[0]);
    assert_eq!(after[0], before[1]);
}

#[gpui_kit::test]
fn left_selects_the_last_tag_and_the_word_key_moves_it_one_place(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let before = app.open_first_skills();
    let last = before.len() - 1;

    app.act(|window, cx| window.press("left", cx));
    // Option-Left on macOS, Control-Left elsewhere: the key that moves by a word.
    let word_left = if cfg!(target_os = "macos") {
        "alt-left"
    } else {
        "ctrl-left"
    };
    app.act(|window, cx| window.press(word_left, cx));

    let after = app.first_skills();
    assert_eq!(after[last - 1], before[last]);
    assert_eq!(after[last], before[last - 1]);
    app.act(|window, cx| window.press("backspace", cx));
    let left = app.first_skills();
    assert_eq!(left.len(), before.len() - 1);
    assert!(
        !left.contains(&before[last]),
        "Backspace removes the selected tag"
    );
}

#[gpui_kit::test]
fn the_dot_beside_own_text_gives_the_shared_text_back_as_one_undo_step(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let own = |app: &mut App| app.read(|editor, _| editor.session().own_fields());
    assert_eq!(own(&mut app), [], "the example has no own text");
    let (bullet, shared) = app.bullets()[0].clone();
    app.click_text(&bullet_field(&bullet), 1, 1);
    app.act(|window, cx| window.press(&command("shift-o"), cx));
    app.act(|window, cx| window.press(&command("a"), cx));
    app.act(|window, cx| window.input("Own words", cx));
    app.act(|window, cx| window.press("escape", cx));
    assert_eq!(own(&mut app), [bullet_field(&bullet)]);

    app.act(|window, cx| window.click(("own-text-mark", 0usize), cx));

    assert_eq!(own(&mut app), []);
    assert_eq!(app.bullets()[0].1, shared);
    app.act(|window, cx| window.press(&command("z"), cx));
    assert_eq!(own(&mut app), [bullet_field(&bullet)]);
}

/// The nodes of the open version's What's included, in the order the Content tab lists them.
fn included_rows(app: &mut App) -> Vec<(NodeId, NodeKind, bool)> {
    fn flatten(node: &IncludedNode, out: &mut Vec<(NodeId, NodeKind, bool)>) {
        out.push((node.id.clone(), node.kind, node.ticked));
        node.children.iter().for_each(|child| flatten(child, out));
    }
    app.read(|editor, _| {
        let mut rows = Vec::new();
        for section in &editor.session().included_tree().sections {
            flatten(section, &mut rows);
        }
        rows
    })
}

fn shows_id(app: &mut App, id: &str) -> bool {
    let mut shown = false;
    let id = id.to_owned();
    app.act(|window, _| shown = window.try_find(id).is_some());
    shown
}

/// Runs the palette's command named `name`.
fn run_command(app: &mut App, name: &str) {
    app.act(|window, cx| window.press("secondary-k", cx));
    app.act(|window, cx| window.input(name, cx));
    app.act(|window, cx| window.press("enter", cx));
}

/// Whether the page shows the organization of the entry `entry`.
fn shows_on_page(app: &mut App, entry: &NodeId) -> bool {
    let editor = app.editor().expect("the editor is open");
    let field = FieldRef::new(entry.clone(), FieldKind::Organization);
    app.cx
        .update(|cx| editor.update(cx, |editor, _| editor.page_point(&field, 0)))
        .is_some()
}

#[gpui_kit::test]
fn fit_to_the_job_unticks_bullets_without_keywords_and_undo_ticks_them_again(
    cx: &mut TestAppContext,
) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    app.act(|window, cx| window.click("version-1", cx));
    let shown = |app: &mut App| app.read(|editor, _| editor.session().included_tree().shown);
    let before = shown(&mut app);

    run_command(&mut app, "Fit to the job");
    assert!(
        shown(&mut app) < before,
        "bullets without a keyword are unticked"
    );
    assert_eq!(
        app.read(|editor, _| editor.inspector_tab()),
        InspectorTab::Design,
        "with a job post, the step needs no tab"
    );

    app.act(|window, cx| window.press("secondary-z", cx));
    assert_eq!(shown(&mut app), before, "one undo ticks them all again");
}

#[gpui_kit::test]
fn ticking_an_entry_in_whats_included_shows_it_on_the_page(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    run_command(&mut app, "Open the Content tab");
    let rows = included_rows(&mut app);
    let (index, (entry, _, ticked)) = rows
        .iter()
        .enumerate()
        .find(|(_, (_, kind, _))| *kind == NodeKind::Entry)
        .expect("the example has an entry");
    assert!(*ticked && shows_on_page(&mut app, entry));

    app.act(|window, cx| window.click(("included-row", index), cx));
    assert!(
        !shows_on_page(&mut app, entry),
        "unticking its row hides it"
    );
    app.act(|window, cx| window.click(("included", index), cx));
    assert!(
        shows_on_page(&mut app, entry),
        "ticking its box shows it again"
    );
}

#[gpui_kit::test]
fn the_check_adds_a_profile_link_to_a_resume_without_any_link(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let first_link = |app: &mut App| {
        app.read(|editor, _| {
            editor
                .session()
                .resume()
                .contacts
                .iter()
                .find(|contact| matches!(contact, Contact::Link { .. }))
                .map(|contact| contact.id().clone())
        })
    };
    while let Some(link) = first_link(&mut app) {
        app.click_value(&link, ValueKind::Link);
        app.act(|window, cx| window.click("contact-remove", cx));
    }
    app.act(|window, cx| window.click("screening", cx));
    let index = app
        .read(|editor, _| {
            let hints = editor.session().check().hints.clone();
            hints
                .iter()
                .position(|hint| hint.rule == Rule::NoProfileLink)
        })
        .expect("the check misses the profile");

    app.act(|window, cx| window.click(format!("hint-open-{index}"), cx));
    assert!(
        matches!(
            app.read(|editor, _| editor.picker().cloned()),
            Some(PickerKind::Contact {
                contact: None,
                draft: Some(_)
            })
        ),
        "a new contact opens on the page"
    );
    app.act(|window, cx| window.input("hh.ru/resume/jane", cx));
    app.act(|window, cx| window.press("enter", cx));

    let profiles = app.read(|editor, _| {
        editor
            .session()
            .resume()
            .contacts
            .iter()
            .filter_map(|contact| match contact {
                Contact::Link { url, .. } => Some(url.clone()),
                _ => None,
            })
            .filter(|url| url.contains("hh.ru/resume/jane"))
            .count()
    });
    assert_eq!(profiles, 1, "the typed profile is kept");
}

#[gpui_kit::test]
fn the_country_list_narrows_to_what_is_typed_best_match_first(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let phone = app.read(|editor, _| {
        editor
            .session()
            .resume()
            .contacts
            .iter()
            .find(|contact| matches!(contact, Contact::Phone { .. }))
            .map(|contact| contact.id().clone())
            .expect("the example has a phone number")
    });
    app.click_value(&phone, ValueKind::Phone);
    let choose = |app: &mut App, typed: &str| {
        app.act(|window, cx| window.within("country").click("input", cx));
        app.act(|window, cx| window.input(typed, cx));
        app.act(|window, cx| window.press("enter", cx));
        let mut chosen = None;
        app.act(|window, _| chosen = window.find("country").value().map(str::to_owned));
        chosen
    };

    assert_eq!(
        choose(&mut app, "georgia").as_deref(),
        Some("Georgia (+995)"),
        "the name that starts with it comes before South Georgia"
    );
    assert_eq!(choose(&mut app, "+49").as_deref(), Some("Germany (+49)"));
    assert_eq!(
        choose(&mut app, "49").as_deref(),
        Some("Germany (+49)"),
        "the calling code is found without its plus"
    );
    assert_eq!(
        choose(&mut app, "ÅLAND").as_deref(),
        Some("Åland Islands (+358)"),
        "case and diacritics do not matter"
    );
}

#[gpui_kit::test]
fn the_phone_region_of_the_settings_is_found_by_typing(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.cx
        .update(|cx| rg_app::settings::open(rg_app::settings::Pane::General, cx));
    app.settle();

    app.in_settings(|window, cx| window.within("phone-region").click("input", cx));
    app.in_settings(|window, cx| window.input("switz", cx));
    app.in_settings(|window, cx| window.press("enter", cx));

    let region = app
        .cx
        .update(|cx| cx.global::<AppData>().settings().general.phone_region);
    assert_eq!(region.as_deref(), Some("CH"));
}

#[gpui_kit::test]
fn a_new_contacts_draft_alone_is_not_kept(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let before = app.read(|editor, _| editor.session().resume().contacts.len());
    let finding = rg_session::Finding {
        rule: Rule::NoProfileLink,
        title: String::new(),
        detail: String::new(),
        targets: vec![rg_session::Target::NewContact(
            rg_session::MissingContact::ProfileLink,
        )],
    };
    let editor = app.editor().unwrap();
    app.act(|window, cx| {
        editor.update(cx, |editor, cx| editor.act_on_finding(&finding, window, cx));
    });
    app.act(|window, cx| window.press("escape", cx));

    assert_eq!(app.read(|editor, _| editor.picker().cloned()), None);
    assert_eq!(
        app.read(|editor, _| editor.session().resume().contacts.len()),
        before
    );
}

#[gpui_kit::test]
fn a_check_hints_open_puts_the_caret_in_its_field(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    app.act(|window, cx| window.click("screening", cx));
    assert_eq!(
        app.read(|editor, _| editor.inspector_tab()),
        InspectorTab::Check,
        "the screening chip opens the check"
    );
    let open = (0..20)
        .map(|index| format!("hint-open-{index}"))
        .find(|id| shows_id(&mut app, id))
        .expect("the example has a hint about a text");
    assert!(app.editing().is_none());

    app.act(|window, cx| window.click(open, cx));
    assert!(app.editing().is_some(), "the caret is in the hint's field");
    assert!(
        app.read(|editor, _| editor.highlighted()),
        "its place is outlined"
    );
    app.wait(1600);
    assert!(!app.read(|editor, _| editor.highlighted()), "for a moment");
}

#[gpui_kit::test]
fn a_new_version_starts_like_the_open_one(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    app.act(|window, cx| window.click("version-1", cx));
    let like = app.read(|editor, _| {
        let session = editor.session();
        (session.included_tree().shown, session.job_text().to_owned())
    });

    app.act(|window, cx| window.press("secondary-shift-n", cx));
    app.act(|window, cx| window.input("Platform", cx));
    app.act(|window, cx| window.press("enter", cx));

    assert_eq!(
        app.editor_location().map(|(_, version)| version).as_deref(),
        Some("Platform")
    );
    let created = app.read(|editor, _| {
        let session = editor.session();
        (session.included_tree().shown, session.job_text().to_owned())
    });
    assert_eq!(created.0, like.0, "it includes what the other version does");
    assert!(created.1.is_empty(), "the job post was left empty");
    assert_eq!(
        app.read(|editor, _| editor.inspector_tab()),
        InspectorTab::Content,
        "what it includes is shown to choose from"
    );
}

#[gpui_kit::test]
fn the_language_chip_switches_the_language(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_example(|resume| resume.name.contains("German and English"));
    let language = |app: &mut App| app.read(|editor, _| editor.session().language().to_string());
    assert_eq!(language(&mut app), "de");

    app.act(|window, cx| window.click("language", cx));
    app.act(|window, cx| window.within("popup-menu").click(1usize, cx));
    assert_eq!(language(&mut app), "en");
}

#[gpui_kit::test]
fn restoring_a_kept_state_brings_it_back(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let hidden = |app: &mut App| app.read(|editor, _| editor.outline().sections[0].hidden);
    app.act(|window, cx| window.press("secondary-s", cx));
    app.act(|window, cx| window.click("section-eye-0", cx));
    assert!(hidden(&mut app));

    run_command(&mut app, "Version history");
    app.act(|window, cx| window.click("restore-state", cx));
    assert!(hidden(&mut app), "nothing changes before the confirmation");
    app.act(|window, cx| window.press("enter", cx));
    assert!(!hidden(&mut app), "the kept state is back");
}

#[gpui_kit::test]
fn command_s_keeps_the_state_in_the_history(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let kept = |app: &mut App| app.read(|editor, _| editor.session().history().unwrap().len());
    let before = kept(&mut app);

    app.act(|window, cx| window.press("secondary-s", cx));
    assert_eq!(kept(&mut app), before + 1);
}

#[gpui_kit::test]
fn command_s_in_the_open_history_keeps_the_state_and_lists_it(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let kept = |app: &mut App| app.read(|editor, _| editor.session().history().unwrap().len());
    let rows = |app: &mut App| {
        let mut count = 0;
        app.act(|window, _| {
            while window.try_find(("history-state", count)).is_some() {
                count += 1;
            }
        });
        count
    };
    let before = kept(&mut app);
    run_command(&mut app, "Version history");
    assert_eq!(rows(&mut app), before);

    app.act(|window, cx| window.press("secondary-s", cx));
    assert_eq!(kept(&mut app), before + 1);
    assert_eq!(rows(&mut app), before + 1, "the open list shows it");
}

#[gpui_kit::test]
fn closing_an_edited_resume_keeps_its_state_in_the_history(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let id = app.read(|editor, _| editor.session().resume().id.clone());
    app.act(|window, cx| window.click("section-eye-0", cx));
    app.act(|window, cx| window.press("secondary-shift-l", cx));
    assert!(app.shows_library());
    let reasons = app.cx.update(|cx| {
        cx.global::<AppData>()
            .workspace()
            .open_session(&id)
            .unwrap()
            .history()
            .unwrap()
            .into_iter()
            .map(|state| state.reason)
            .collect::<Vec<_>>()
    });
    assert_eq!(reasons, [rg_store::SnapshotReason::Autosaved]);
}

#[gpui_kit::test]
fn making_a_language_primary_puts_it_first_and_undo_takes_it_back(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_example(|resume| resume.name.contains("German and English"));
    let order = |app: &mut App| {
        app.read(|editor, _| {
            editor
                .session()
                .language_statuses()
                .iter()
                .map(|status| (status.lang.to_string(), status.primary))
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(order(&mut app), [("de".into(), true), ("en".into(), false)]);

    run_command(&mut app, "Edit languages");
    app.act(|window, cx| window.click(("language-actions", 1usize), cx));
    app.act(|window, cx| window.within("popup-menu").click(0usize, cx));
    assert_eq!(
        order(&mut app),
        [("en".into(), true), ("de".into(), false)],
        "the new main language is marked and comes first in the chip's menu"
    );

    app.act(|window, cx| window.press("escape", cx));
    app.act(|window, cx| window.press("secondary-z", cx));
    assert_eq!(order(&mut app), [("de".into(), true), ("en".into(), false)]);
}

#[gpui_kit::test]
fn deleting_the_only_version_explains_why_it_stays(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let versions = |app: &mut App| app.read(|editor, _| editor.outline().versions.len());
    let delete_first = |app: &mut App| {
        app.act(|window, cx| window.right_click("version-0", cx));
        app.act(|window, cx| window.within("popup-menu").click(0usize, cx));
        app.act(|window, cx| window.click("delete-version", cx));
    };

    delete_first(&mut app);
    app.act(|window, cx| window.press("enter", cx));
    assert_eq!(versions(&mut app), 1);

    delete_first(&mut app);
    let mut explained = false;
    app.act(|window, _| explained = window.try_find_by_label("OK").is_some());
    assert!(explained, "a dialog says why, with one OK");
    app.act(|window, cx| window.press("enter", cx));
    assert_eq!(versions(&mut app), 1, "the only version stays");
}

/// Writes `text` into a file called `name` in a folder of its own.
fn text_file(name: &str, text: &str) -> (TempDir, std::path::PathBuf) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(name);
    std::fs::write(&path, text).unwrap();
    (folder, path)
}

impl App {
    /// Turns the agent server on and connects an agent called `name`.
    fn connect_agent(&mut self, name: &str) -> Agent {
        // The server answers on its own threads.
        self.cx.executor().allow_parking();
        self.act(|_, cx| Agents::of(cx).update(cx, |agents, cx| agents.set_on(true, cx)));
        let home = self
            .cx
            .update(|cx| cx.global::<AppData>().home().to_path_buf());
        let agent = Agent::connect(&home, name);
        self.settle();
        agent
    }

    fn resume_id(&mut self) -> String {
        self.read(|editor, _| editor.id().as_str().to_owned())
    }

    fn pending_changes(&mut self) -> Option<usize> {
        self.read(|editor, _| editor.proposal().map(rg_app::editor::ProposalView::pending))
    }
}

#[gpui_kit::test]
fn a_proposal_from_an_agent_shows_in_the_agent_tab_and_on_the_page(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let mut agent = app.connect_agent("Claude Code");
    let resume = app.resume_id();
    let bullets = app.bullets();

    let (failed, _) =
        agent.propose_bullets(&resume, &[(bullets[0].0.as_str(), "Cut churn by 12%")]);
    app.settle();

    assert!(!failed);
    assert_eq!(app.pending_changes(), Some(1));
    assert!(app.shows("proposal-strip"), "the strip names the proposal");
    assert!(
        app.shows("change-popover"),
        "the current change has its popover"
    );
    app.act(|window, cx| window.dispatch_action(Box::new(rg_app::commands::OpenAgentTab), cx));
    assert_eq!(
        app.read(|editor, _| editor.inspector_tab()),
        InspectorTab::Agent
    );
    assert!(app.shows("tab-accept-all"));
    let agents = app.cx.update(|cx| {
        Agents::of(cx).read(cx).status().map(|status| {
            status
                .agents
                .iter()
                .map(|a| a.name.clone())
                .collect::<Vec<_>>()
        })
    });
    assert_eq!(agents, Some(vec!["Claude Code".to_owned()]));
}

#[gpui_kit::test]
fn accepting_a_proposed_change_applies_it_and_one_undo_takes_it_back(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let mut agent = app.connect_agent("Claude Code");
    let resume = app.resume_id();
    let bullets = app.bullets();
    agent.propose_bullets(&resume, &[(bullets[0].0.as_str(), "Cut churn by 12%")]);
    app.settle();

    app.act(|window, cx| window.click("change-accept", cx));

    assert_eq!(app.pending_changes(), None, "the review is over");
    assert_eq!(app.bullets()[0].1, "Cut churn by 12%");
    app.act(|window, cx| window.press(&command("z"), cx));
    assert_eq!(app.bullets()[0].1, bullets[0].1);
}

#[gpui_kit::test]
fn a_proposed_design_change_lists_each_setting_and_accepting_it_sets_them(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let mut agent = app.connect_agent("Claude Code");
    let resume = app.resume_id();
    let (failed, said) = agent.call(
        "propose_changes",
        &serde_json::json!({ "resume_id": resume, "changes": [{
            "kind": "set_design", "title": "Fit more on a page", "reason": "It runs long.",
            "density": "compact", "font": "PT Serif",
        }]}),
    );
    assert!(!failed, "{said}");
    app.settle();
    let lines = app.read(|editor, _| {
        editor
            .proposal()
            .map(|proposal| proposal.changes()[0].details.clone())
    });
    assert_eq!(
        lines,
        Some(vec![
            "Density: Regular → Compact".to_owned(),
            "Font: Theme default → PT Serif".to_owned(),
        ])
    );

    app.act(|window, cx| window.click("change-accept", cx));

    let design = app.read(|editor, _| editor.session().design());
    assert_eq!(design.density, rg_model::Density::Compact);
    assert_eq!(
        design.font,
        rg_model::FontChoice::Family("PT Serif".to_owned())
    );
}

impl App {
    /// Has `agent` propose `changes` to the open resume and lets the review read them.
    fn propose(&mut self, agent: &mut Agent, changes: &serde_json::Value) {
        let resume = self.resume_id();
        let (failed, said) = agent.call(
            "propose_changes",
            &serde_json::json!({ "resume_id": resume, "changes": changes }),
        );
        assert!(!failed, "{said}");
        self.settle();
    }

    /// The id of the version called `name`.
    fn version_named(&mut self, name: &str) -> String {
        self.read(|editor, _| {
            editor
                .outline()
                .versions
                .iter()
                .find(|version| version.name == name)
                .map(|version| version.id.as_str().to_owned())
                .expect("the resume has the version")
        })
    }

    /// The label and the details of the change the review looks at.
    fn looked_at(&mut self) -> Option<(String, Vec<String>)> {
        self.read(|editor, _| {
            let proposal = editor.proposal()?;
            let change = &proposal.changes()[proposal.current()];
            Some((change.label.clone(), change.details.clone()))
        })
    }

    fn compare_design(&mut self, current: bool) {
        let editor = self.editor().expect("the editor is open");
        self.act(|window, cx| {
            editor.update(cx, |editor, cx| editor.compare_design(current, window, cx));
        });
    }
}

#[gpui_kit::test]
fn a_design_change_for_another_version_is_reviewed_there_with_the_proposed_look(
    cx: &mut TestAppContext,
) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let mut agent = app.connect_agent("Claude Code");
    let other = app.version_named("Design systems · Atlas Bank");
    app.propose(
        &mut agent,
        &serde_json::json!([{
            "kind": "set_design", "title": "Fit more on a page", "reason": "It runs long.",
            "version": other, "theme": "compact", "density": "compact",
        }]),
    );
    assert_eq!(
        app.read(|editor, _| editor.location().1.to_owned()),
        "Product design"
    );
    assert!(app.read(|editor, _| editor.proposal().is_some_and(ProposalView::elsewhere)));
    assert!(
        !app.shows("change-card"),
        "the change is not in the open version"
    );
    let named = app.read(|editor, _| {
        editor
            .proposal()
            .map(|proposal| proposal.named_version().1.to_owned())
    });
    assert_eq!(
        named.as_deref(),
        Some("Design systems · Atlas Bank"),
        "the strip names the version the change is in"
    );

    app.act(|window, cx| window.click("proposal-next", cx));

    assert_eq!(
        app.read(|editor, _| editor.location().1.to_owned()),
        "Design systems · Atlas Bank",
        "the review opens the version the change is for"
    );
    assert!(app.shows("change-card"), "the card at the top of the page");
    let (label, details) = app.looked_at().unwrap();
    assert_eq!(label, "Design");
    assert!(
        details.contains(&"Density: Regular → Compact".to_owned()),
        "{details:?}"
    );
    let proposed = |app: &mut App| {
        app.read(|editor, _| {
            editor
                .proposal()
                .and_then(ProposalView::proposed_design)
                .is_some()
        })
    };
    assert!(
        proposed(&mut app),
        "the page is drawn with the proposed design"
    );
    app.act(|window, cx| window.dispatch_action(Box::new(rg_app::commands::OpenDesignTab), cx));
    assert!(
        app.shows("design-proposed"),
        "the Design tab shows the proposed values"
    );
    app.compare_design(true);
    assert!(!proposed(&mut app), "the current look to compare with");
    assert!(!app.shows("design-proposed"));
    app.compare_design(false);
    assert!(proposed(&mut app));

    app.act(|window, cx| window.click("change-accept", cx));

    assert_eq!(app.pending_changes(), None);
    let design = app.read(|editor, _| editor.session().design());
    assert_eq!(design.density, rg_model::Density::Compact);
    app.act(|window, cx| window.press(&command("z"), cx));
    let design = app.read(|editor, _| editor.session().design());
    assert_eq!(design.density, rg_model::Density::Regular, "one undo step");
}

#[gpui_kit::test]
fn rejecting_a_design_change_leaves_the_page_as_it_was(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let pages = app.read(|editor, _| editor.session().page().document.clone());
    let mut agent = app.connect_agent("Claude Code");
    app.propose(
        &mut agent,
        &serde_json::json!([{
            "kind": "set_design", "title": "Plainer", "reason": "Reads calmer.",
            "theme": "classic",
        }]),
    );
    assert!(app.shows("change-card"));

    app.act(|window, cx| window.click("change-reject", cx));

    assert_eq!(app.pending_changes(), None);
    let after = app.read(|editor, _| editor.session().page().document.clone());
    assert_eq!(after, pages);
}

#[gpui_kit::test]
fn a_new_version_is_proposed_in_a_card_that_names_it(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let mut agent = app.connect_agent("Claude Code");
    app.propose(
        &mut agent,
        &serde_json::json!([{
            "kind": "create_version", "title": "A version for Stripe",
            "reason": "The post asks for payments.", "name": "Payments · Stripe",
        }]),
    );

    assert!(app.shows("change-card"));
    assert!(!app.shows("change-popover"), "nothing on the page to mark");
    assert_eq!(
        app.looked_at(),
        Some((
            "New version".to_owned(),
            vec!["Payments · Stripe".to_owned()]
        ))
    );
    app.act(|window, cx| window.click("change-accept", cx));
    let versions: Vec<String> = app.read(|editor, _| {
        editor
            .outline()
            .versions
            .iter()
            .map(|v| v.name.clone())
            .collect()
    });
    assert!(
        versions.contains(&"Payments · Stripe".to_owned()),
        "{versions:?}"
    );
}

#[gpui_kit::test]
fn a_new_name_for_the_resume_is_proposed_in_a_card_with_both_names(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let mut agent = app.connect_agent("Claude Code");
    app.propose(
        &mut agent,
        &serde_json::json!([{
            "kind": "rename_resume", "title": "A clearer name",
            "reason": "Says the role.", "name": "Product designer, fintech",
        }]),
    );

    assert!(app.shows("change-card"));
    assert_eq!(
        app.looked_at(),
        Some((
            "Resume name".to_owned(),
            vec!["Example: Product designer → Product designer, fintech".to_owned()]
        ))
    );
    app.act(|window, cx| window.click("change-accept", cx));
    assert_eq!(
        app.read(|editor, _| editor.location().0.to_owned()),
        "Product designer, fintech"
    );
}

#[gpui_kit::test]
fn a_new_language_is_proposed_in_a_card_that_names_it(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let mut agent = app.connect_agent("Claude Code");
    app.propose(
        &mut agent,
        &serde_json::json!([{
            "kind": "add_language", "title": "A German copy",
            "reason": "The job is in Berlin.", "tag": "de",
        }]),
    );

    assert!(app.shows("change-card"));
    assert_eq!(
        app.looked_at(),
        Some(("New language".to_owned(), vec!["German".to_owned()]))
    );
    app.act(|window, cx| window.click("change-accept", cx));
    let languages = app.read(|editor, _| editor.session().resume().languages.clone());
    assert!(languages.contains(&"de".parse().unwrap()));
}

#[gpui_kit::test]
fn a_row_of_the_agent_tab_goes_to_its_change(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let mut agent = app.connect_agent("Claude Code");
    let bullets = app.bullets();
    let other = app.version_named("Design systems · Atlas Bank");
    app.propose(
        &mut agent,
        &serde_json::json!([
            {
                "kind": "set_field", "title": "Lead with the result", "reason": "Numbers first.",
                "node": bullets[0].0.as_str(), "field": "bullet", "text": "Cut churn by 12%",
            },
            {
                "kind": "set_design", "title": "Teal", "reason": "Matches the bank.",
                "version": other, "accent": "teal",
            },
        ]),
    );
    assert!(
        app.shows("change-popover"),
        "the first change has its card beside it"
    );
    app.act(|window, cx| window.dispatch_action(Box::new(rg_app::commands::OpenAgentTab), cx));

    app.act(|window, cx| window.click(("agent-change", 1usize), cx));

    assert_eq!(
        app.read(|editor, _| editor.location().1.to_owned()),
        "Design systems · Atlas Bank"
    );
    assert_eq!(
        app.read(|editor, _| editor.proposal().map(ProposalView::current)),
        Some(1)
    );
    assert!(app.shows("change-card"));

    app.act(|window, cx| window.click(("agent-change", 0usize), cx));

    assert_eq!(
        app.read(|editor, _| editor.proposal().map(ProposalView::current)),
        Some(0)
    );
    assert!(
        app.shows("change-popover"),
        "the text change shows in this version too"
    );
}

#[gpui_kit::test]
fn reject_all_ends_the_review_and_changes_nothing(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let mut agent = app.connect_agent("Codex");
    let resume = app.resume_id();
    let bullets = app.bullets();
    agent.propose_bullets(
        &resume,
        &[
            (bullets[0].0.as_str(), "Cut churn by 12%"),
            (bullets[1].0.as_str(), "Led a team of five"),
        ],
    );
    app.settle();
    assert_eq!(app.pending_changes(), Some(2));

    app.act(|window, cx| window.click("proposal-reject-all", cx));

    assert_eq!(app.pending_changes(), None);
    assert_eq!(app.bullets(), bullets);
}

#[gpui_kit::test]
fn in_view_only_mode_an_agent_cannot_propose_changes(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let mut agent = app.connect_agent("Cursor");
    app.act(|_, cx| {
        Agents::of(cx).update(cx, |agents, cx| {
            agents.set_mode(rg_session::AgentMode::ReadOnly, cx);
        });
    });
    let resume = app.resume_id();
    let bullets = app.bullets();

    let (failed, said) = agent.propose_bullets(&resume, &[(bullets[0].0.as_str(), "Cut churn")]);
    app.settle();

    assert!(failed, "{said}");
    assert_eq!(app.pending_changes(), None);
    assert_eq!(app.bullets(), bullets);
}

/// The id of the resume in [`json_copy`].
const COPIED: &str = "cccccccccc";

/// A JSON copy of the first example resume under an id of its own, so the library lacks it.
fn json_copy(app: &mut App) -> (TempDir, std::path::PathBuf) {
    let id: NodeId = app.keys()[0].parse().unwrap();
    let copy = app
        .cx
        .update(|cx| cx.global::<AppData>().workspace().export_json(&id).unwrap());
    let mut value: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(copy).unwrap()).unwrap();
    value["id"] = serde_json::json!(COPIED);
    text_file("copy.json", &value.to_string())
}

impl App {
    /// Answers the system's file dialog with `path`.
    fn choose_file(&mut self, path: std::path::PathBuf) {
        assert!(self.cx.did_prompt_for_paths(), "the file dialog opens");
        self.cx.simulate_path_prompt_response(|_| Some(vec![path]));
        self.settle();
    }
}

#[gpui_kit::test]
fn new_resume_chosen_as_a_command_opens_a_blank_resume(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.act(|window, cx| window.dispatch_action(Box::new(rg_app::commands::NewResume), cx));
    assert!(app.editor().is_some());
}

#[gpui_kit::test]
fn a_json_copy_opened_from_its_card_is_added_and_selected(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    let before = app.keys().len();
    let (_folder, path) = json_copy(&mut app);

    app.act(|window, cx| window.click("start-json-copy", cx));
    app.choose_file(path);

    assert_eq!(app.keys().len(), before + 1);
    assert_eq!(app.selected().as_deref(), Some(COPIED));
    assert_eq!(toasts(&mut app), 0);
}

#[gpui_kit::test]
fn a_json_copy_opened_from_the_editor_shows_in_the_library(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    let (_folder, path) = json_copy(&mut app);
    app.open_product_designer();

    app.act(|window, cx| {
        window.dispatch_action(Box::new(rg_app::commands::OpenJsonCopy), cx);
    });
    app.choose_file(path);

    assert!(app.editor().is_none(), "the library shows");
    assert_eq!(app.selected().as_deref(), Some(COPIED));
}

#[gpui_kit::test]
fn a_file_that_is_not_a_json_copy_adds_nothing_and_a_toast_says_why(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    let before = app.keys();
    let (_folder, path) = text_file("notes.txt", "not a resume");

    app.act(|window, cx| window.click("start-json-copy", cx));
    app.choose_file(path);

    assert_eq!(app.keys(), before);
    assert_eq!(toasts(&mut app), 1);
}

#[gpui_kit::test]
fn fill_a_form_lists_the_fields_and_a_click_copies_the_value(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();

    app.act(|window, cx| window.press(&format!("alt-{}", command("f")), cx));

    let (window, form) = app
        .cx
        .update(rg_app::fill_form::open_windows)
        .into_iter()
        .next()
        .expect("the Fill a form window opens");
    let first = app.cx.update(|cx| {
        let fields = form.read(cx).fields().cloned().expect("the resume is read");
        assert!(!fields.jobs.is_empty(), "the jobs are listed");
        fields.contact[0].clone()
    });
    app.cx
        .update_window(window, |_, window, cx| window.click("row-contact-0", cx))
        .unwrap();
    app.settle();

    let copied = app
        .cx
        .update(|cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(copied, Some(first.value));
}

#[gpui_kit::test]
fn command_comma_opens_settings_from_the_library_and_from_the_editor(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());

    app.act(|window, cx| window.press(&command(","), cx));
    let (window, settings) = app.settings();
    let pane = app.cx.update(|cx| settings.read(cx).pane(cx));
    assert_eq!(pane, rg_app::settings::Pane::General);
    app.in_settings(|window, cx| window.press("escape", cx));
    assert!(
        app.cx.update(rg_app::settings::window).is_none(),
        "Esc closes it"
    );

    app.open_product_designer();
    app.act(|window, cx| window.press(&command(","), cx));
    let (reopened, _) = app.settings();
    assert_ne!(reopened, window, "a new Settings window opens");
}

#[gpui_kit::test]
fn a_shortcut_changed_in_settings_replaces_the_old_one_and_stays_after_a_restart(
    cx: &mut TestAppContext,
    restarted: &mut TestAppContext,
) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    app.keyboard_settings("outline");

    app.in_settings(|window, cx| window.click("change-toggle-outline", cx));
    app.in_settings(|window, cx| window.press(&format!("alt-{}", command("o")), cx));
    app.in_settings(|window, cx| window.press("escape", cx));

    assert!(app.shows("outline-header"));
    app.act(|window, cx| window.press(&command("\\"), cx));
    assert!(app.shows("outline-header"), "the old keys do nothing");
    app.act(|window, cx| window.press(&format!("alt-{}", command("o")), cx));
    assert!(
        !app.shows("outline-header"),
        "the new keys hide the outline"
    );

    let mut app = app.restart(restarted.clone());
    app.open_product_designer();
    app.act(|window, cx| window.press(&command("\\"), cx));
    assert!(app.shows("outline-header"), "the old keys still do nothing");
    app.act(|window, cx| window.press(&format!("alt-{}", command("o")), cx));
    assert!(
        !app.shows("outline-header"),
        "the new keys still hide the outline"
    );
}

#[gpui_kit::test]
fn recording_keys_another_command_has_names_it_and_changes_nothing(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.keyboard_settings("outline");

    app.in_settings(|window, cx| window.click("change-toggle-outline", cx));
    app.in_settings(|window, cx| window.press(&command("e"), cx));

    let (_, settings) = app.settings();
    let (recording, taken_by) = app.cx.update(|cx| {
        let keyboard = settings.read(cx).keyboard().read(cx);
        (
            keyboard.recording().map(str::to_owned),
            keyboard.taken_by().map(str::to_owned),
        )
    });
    assert_eq!(
        recording.as_deref(),
        Some("toggle-outline"),
        "it keeps listening"
    );
    assert!(taken_by.is_some(), "it names the command that has the keys");
    let changed = app.cx.update(|cx| {
        cx.global::<AppData>()
            .settings()
            .keyboard
            .overrides
            .is_empty()
    });
    assert!(changed, "nothing is stored");
}

#[gpui_kit::test]
fn the_tour_starts_once_in_the_first_editor_and_steps_until_skipped(
    cx: &mut TestAppContext,
    restarted: &mut TestAppContext,
) {
    let mut app = App::first_run(cx.clone());
    let editor = app.open_product_designer();
    let step = |app: &mut App| app.cx.update(|cx| editor.read(cx).tour().step());
    assert_eq!(step(&mut app), Some(0), "the tour starts by itself");

    app.act(|window, cx| window.click("tour-next", cx));
    assert_eq!(step(&mut app), Some(1));
    app.act(|window, cx| window.press("right", cx));
    assert_eq!(step(&mut app), Some(2), "the arrow keys step too");
    app.act(|window, cx| window.click("tour-back", cx));
    assert_eq!(step(&mut app), Some(1));
    app.act(|window, cx| window.click("tour-skip", cx));
    assert_eq!(step(&mut app), None);

    let mut app = app.restart(restarted.clone());
    let editor = app.open_product_designer();
    let shown = app.cx.update(|cx| editor.read(cx).tour().step());
    assert_eq!(shown, None, "it does not come back by itself");
}

#[gpui_kit::test]
fn the_tour_can_be_taken_again_from_the_palette(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    let editor = app.open_product_designer();
    assert_eq!(app.cx.update(|cx| editor.read(cx).tour().step()), None);

    app.act(|window, cx| window.dispatch_action(Box::new(rg_app::commands::TakeTour), cx));

    assert_eq!(app.cx.update(|cx| editor.read(cx).tour().step()), Some(0));
    app.act(|window, cx| window.press("escape", cx));
    assert_eq!(
        app.cx.update(|cx| editor.read(cx).tour().step()),
        None,
        "Esc ends it"
    );
}

#[gpui_kit::test]
fn the_arrow_keys_move_between_the_outline_rows_and_return_opens_one(cx: &mut TestAppContext) {
    use rg_app::editor::OutlineStop;
    let mut app = App::with_examples(cx.clone());
    let editor = app.open_product_designer();
    let cursor = |app: &mut App| {
        app.cx
            .update(|cx| editor.read(cx).outline_cursor().cloned())
    };

    app.act(|window, cx| window.click("outline-header", cx));
    assert_eq!(cursor(&mut app), Some(OutlineStop::Header));
    app.act(|window, cx| window.press("down", cx));
    assert_eq!(cursor(&mut app), Some(OutlineStop::Contacts));
    app.act(|window, cx| window.press("down", cx));
    let first = app.read(|editor, _| editor.outline().sections[0].id.clone());
    assert_eq!(cursor(&mut app), Some(OutlineStop::Section(first)));
    app.act(|window, cx| window.press("up", cx));
    app.act(|window, cx| window.press("up", cx));
    app.act(|window, cx| window.press("up", cx));
    assert_eq!(
        cursor(&mut app),
        Some(OutlineStop::Header),
        "it stops at the first row"
    );

    let versions = app.read(|editor, _| editor.outline().versions.clone());
    let other = versions
        .iter()
        .find(|version| !version.open)
        .expect("the example has another version")
        .clone();
    let rows = 2 + app.read(|editor, _| editor.outline().sections.len());
    let at = versions.iter().position(|v| v.id == other.id).unwrap();
    for _ in 0..rows + at {
        app.act(|window, cx| window.press("down", cx));
    }
    assert_eq!(
        cursor(&mut app),
        Some(OutlineStop::Version(other.id.clone()))
    );
    app.act(|window, cx| window.press("enter", cx));
    let (_, version) = app.editor_location().unwrap();
    assert_eq!(version, other.name, "Return opens the version");
}

#[gpui_kit::test]
fn a_newer_release_shows_a_notice_until_it_is_closed(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    let folder = app.home.path().join("update");
    assert!(!app.shows("update-notice-action"));

    app.cx.update(|cx| {
        rg_app::updates::Updates::use_source(std::sync::Arc::new(release::Newer), folder, cx);
        let updates = rg_app::updates::Updates::of(cx);
        updates.update(cx, rg_app::updates::Updates::check_now);
    });
    app.settle();

    assert!(
        app.shows("update-notice-action"),
        "the library shows the notice"
    );
    let checked = app
        .cx
        .update(|cx| cx.global::<AppData>().settings().updates.last_checked);
    assert!(checked.is_some(), "the check is recorded");
    app.act(|window, cx| window.click("update-notice-close", cx));
    assert!(!app.shows("update-notice-action"));
}

#[gpui_kit::test]
fn command_k_in_the_library_opens_the_palette_which_runs_a_command_and_opens_resumes(
    cx: &mut TestAppContext,
) {
    let mut app = App::with_examples(cx.clone());

    app.act(|window, cx| window.press(&command("k"), cx));
    app.act(|window, cx| window.input("Settings", cx));
    app.act(|window, cx| window.press("enter", cx));
    assert!(
        app.cx.update(rg_app::settings::window).is_some(),
        "the command opened Settings"
    );
    app.in_settings(|window, cx| window.press("escape", cx));

    app.act(|window, cx| window.press(&command("k"), cx));
    app.act(|window, cx| window.input("Open Example: Product designer", cx));
    app.act(|window, cx| window.press("enter", cx));
    let (resume, _) = app.editor_location().expect("the resume opened");
    assert_eq!(resume, "Example: Product designer");
}

#[gpui_kit::test]
fn the_edit_menu_copies_and_pastes_in_a_text_field(cx: &mut TestAppContext) {
    use gpui_kit::component::input::{Copy, Paste, SelectAll};
    let mut app = App::with_examples(cx.clone());
    app.act(|window, cx| window.press(&command("f"), cx));
    app.act(|window, cx| window.input("designer", cx));

    app.act(|window, cx| window.dispatch_action(Box::new(SelectAll), cx));
    app.act(|window, cx| window.dispatch_action(Box::new(Copy), cx));
    let copied = app
        .cx
        .update(|cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(copied.as_deref(), Some("designer"));

    app.cx
        .update(|cx| cx.write_to_clipboard(ClipboardItem::new_string("analyst".to_owned())));
    app.act(|window, cx| window.dispatch_action(Box::new(SelectAll), cx));
    app.act(|window, cx| window.dispatch_action(Box::new(Paste), cx));
    assert_eq!(
        app.names(),
        vec!["Example: Data analyst, Spanish".to_owned()],
        "the search holds the pasted text"
    );
}

#[gpui_kit::test]
fn the_text_of_a_switch_row_flips_it_and_the_text_of_a_radio_row_chooses_it(
    cx: &mut TestAppContext,
) {
    let mut app = App::with_examples(cx.clone());
    let suggests = |app: &mut App| {
        app.cx
            .update(|cx| cx.global::<AppData>().settings().editing.suggest_values)
    };
    let before = suggests(&mut app);
    app.cx
        .update(|cx| rg_app::settings::open(rg_app::settings::Pane::General, cx));
    app.settle();

    app.in_settings(|window, cx| window.click_at("suggest-values", point(px(12.), px(8.)), cx));
    assert_eq!(
        suggests(&mut app),
        !before,
        "a click on the title flips the switch"
    );
    app.in_settings(|window, cx| window.click(("suggest-values", 1usize), cx));
    assert_eq!(
        suggests(&mut app),
        before,
        "and so does a click on the switch, once"
    );

    app.cx.update(|cx| {
        Agents::of(cx).update(cx, |agents, cx| {
            agents.set_mode(rg_session::AgentMode::ReadOnly, cx);
        });
        rg_app::settings::open(rg_app::settings::Pane::Agents, cx);
    });
    app.settle();
    app.in_settings(|window, cx| {
        window.click_at(("agent-mode-row", 0usize), point(px(60.), px(8.)), cx);
    });
    assert_eq!(
        app.cx.update(|cx| Agents::mode(cx)),
        rg_session::AgentMode::AskFirst
    );
}

#[gpui_kit::test]
fn backing_up_runs_in_the_background_and_records_when(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.cx
        .update(|cx| rg_app::settings::open(rg_app::settings::Pane::Storage, cx));
    app.settle();
    let (window, _) = app.settings();
    app.cx
        .update_window(window, |_, window, cx| window.click("back-up-now", cx))
        .unwrap();
    assert_eq!(
        app.cx.update(|cx| rg_app::backups::busy(cx)),
        Some(rg_app::backups::StorageWork::BackingUp),
        "the button waits for the backup"
    );

    app.settle();

    assert_eq!(app.cx.update(|cx| rg_app::backups::busy(cx)), None);
    let (last, folder) = app.cx.update(|cx| {
        let data = cx.global::<AppData>();
        (data.settings().storage.last_backup, data.backup_folder())
    });
    assert!(last.is_some());
    assert_eq!(std::fs::read_dir(folder).unwrap().count(), 1);
}

#[gpui_kit::test]
fn the_schedule_of_backups_shows_only_while_they_are_automatic(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.cx
        .update(|cx| rg_app::settings::open(rg_app::settings::Pane::Storage, cx));
    app.settle();
    // How often and how many to keep are the pane's only dropdowns.
    let dropdowns = |app: &mut App| {
        let mut count = 0;
        app.in_settings(|window, _| count = window.find_all("btn").len());
        count
    };
    let by_hand = |app: &mut App| {
        let mut shown = false;
        app.in_settings(|window, _| shown = window.try_find("back-up-now").is_some());
        shown
    };
    assert_eq!(dropdowns(&mut app), 0);
    assert!(by_hand(&mut app), "backing up by hand stays");

    app.in_settings(|window, cx| window.click("back-up-automatically", cx));

    assert!(app.cx.update(|cx| {
        cx.global::<AppData>()
            .settings()
            .storage
            .back_up_automatically
    }));
    assert_eq!(dropdowns(&mut app), 2);
    assert!(by_hand(&mut app));
}

#[gpui_kit::test]
fn a_section_added_from_the_menu_has_an_entry_to_type_in_and_one_undo_takes_it_away(
    cx: &mut TestAppContext,
) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let before = app.section_order();
    app.hover_block(&before[0]);
    app.act(|window, cx| window.click("block-handle-add", cx));
    let kinds = app.read(|editor, _| editor.session().addable_sections());
    let (index, kind) = kinds
        .iter()
        .copied()
        .enumerate()
        .find(|(_, kind)| kind.body_kind() == BodyKind::Entries)
        .expect("a kind of entries is offered");
    app.act(|window, cx| window.click(("add-section", index), cx));

    let after = app.section_order();
    assert_eq!(after.len(), before.len() + 1);
    let (field, text, _) = app.editing().expect("the caret is in the new section");
    assert_eq!((field.field, text.as_str()), (FieldKind::Title, ""));
    assert!(
        !app.read(|editor, _| editor.session().addable_sections())
            .contains(&kind),
        "the kind is not offered twice"
    );

    app.act(|window, cx| window.press("escape", cx));
    app.act(|window, cx| window.press(&command("z"), cx));
    assert_eq!(app.section_order(), before, "one undo removes the section");
}

#[gpui_kit::test]
fn the_outline_lists_the_entries_of_a_section_and_their_eyes_hide_and_show_them(
    cx: &mut TestAppContext,
) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let experience = app.section(SectionKind::Experience);
    let index = app
        .section_order()
        .iter()
        .position(|id| *id == experience)
        .expect("the outline lists Experience");
    let row = format!("section-{index}");
    let row_of = |app: &mut App| {
        app.read(|editor, _| {
            editor
                .outline()
                .sections
                .iter()
                .find(|row| row.id == experience)
                .cloned()
                .expect("the row of Experience")
        })
    };
    let first = row_of(&mut app).entries[0].clone();
    assert!(!first.hidden);

    app.act(|window, cx| window.within(row.clone()).click("caret", cx));
    app.act(|window, cx| window.click(format!("entry-eye-{index}-0"), cx));
    let hidden = row_of(&mut app);
    assert!(hidden.entries[0].hidden, "the eye hides the entry");
    assert_eq!(hidden.hidden_entries(), 1);
    assert!(app.read(|editor, _| editor.session().place_on_page(&first.id).is_none()));

    app.act(|window, cx| window.click(format!("entry-eye-{index}-0"), cx));
    assert!(!row_of(&mut app).entries[0].hidden, "and shows it again");
    assert!(app.read(|editor, _| editor.session().place_on_page(&first.id).is_some()));
}

#[gpui_kit::test]
fn a_contact_is_hidden_in_a_version_or_a_language_from_its_popover_and_the_outline_brings_it_back(
    cx: &mut TestAppContext,
) {
    let mut app = App::with_examples(cx.clone());
    app.open_example(|resume| resume.name.starts_with("Example: Backend engineer"));
    let (index, link) = app.read(|editor, _| {
        editor
            .session()
            .resume()
            .contacts
            .iter()
            .enumerate()
            .find(|(_, contact)| matches!(contact, Contact::Link { .. }))
            .map(|(index, contact)| (index, contact.id().clone()))
            .expect("the example has a link")
    });
    let row = |app: &mut App| app.read(|editor, _| editor.outline().contacts.items[index].clone());
    let on_page =
        |app: &mut App| app.read(|editor, _| editor.session().place_on_page(&link).is_some());
    let open = app.read(|editor, _| editor.session().language().clone());

    app.click_value(&link, ValueKind::Link);
    app.act(|window, cx| window.click("contact-hide-language", cx));
    assert!(row(&mut app).language_hidden, "the language leaves it out");
    assert!(!row(&mut app).hidden, "the version still has it");
    assert!(!on_page(&mut app));
    assert!(app.read(|editor, _| editor.session().resume().languages.hides(&open, &link)));
    assert_eq!(app.read(|editor, _| editor.picker().cloned()), None);

    app.act(|window, cx| window.within("outline-contacts").click("caret", cx));
    app.act(|window, cx| window.click(format!("contact-eye-{index}"), cx));
    assert!(!row(&mut app).language_hidden, "the eye brings it back");
    assert!(on_page(&mut app));

    app.click_value(&link, ValueKind::Link);
    app.act(|window, cx| window.click("contact-hide-version", cx));
    assert!(row(&mut app).hidden, "the version hides it");
    assert!(!on_page(&mut app));
    app.act(|window, cx| window.click(format!("contact-eye-{index}"), cx));
    assert!(on_page(&mut app));
}

#[gpui_kit::test]
fn the_handle_of_the_contacts_sets_how_they_show_and_the_popover_stays_open(
    cx: &mut TestAppContext,
) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let contacts =
        |app: &mut App| app.read(|editor, _| editor.session().customization().choices.contacts);
    let height = |app: &mut App| {
        app.read(|editor, _| {
            let blocks = editor.session().page_blocks().blocks;
            blocks
                .iter()
                .find(|block| block.node == NodeId::contacts())
                .map(|block| block.rect.height)
                .expect("the page shows the contacts")
        })
    };
    assert_eq!(contacts(&mut app), Some(ContactsLayout::Row));
    let in_a_row = height(&mut app);

    app.hover_block(&NodeId::contacts());
    app.act(|window, cx| window.click("block-handle-look", cx));
    assert_eq!(
        app.read(|editor, _| editor.picker().cloned()),
        Some(PickerKind::ContactsLook)
    );
    app.act(|window, cx| window.within("contacts-look-layout").click(1usize, cx));
    assert_eq!(contacts(&mut app), Some(ContactsLayout::Lines));
    assert!(height(&mut app) > in_a_row * 2., "one contact on each line");
    assert_eq!(
        app.read(|editor, _| editor.picker().cloned()),
        Some(PickerKind::ContactsLook),
        "the popover stays for the next choice"
    );
    assert!(!shows_id(&mut app, "contacts-look-separator"));

    app.act(|window, cx| window.within("contacts-look-layout").click(2usize, cx));
    assert_eq!(contacts(&mut app), Some(ContactsLayout::Columns));
    app.act(|window, cx| window.within("contacts-look-links").click(1usize, cx));
    assert_eq!(
        app.read(|editor, _| editor.session().customization().choices.links),
        Some(LinkDisplay::Short)
    );

    app.act(|window, cx| window.press("escape", cx));
    app.act(|window, cx| window.press(&command("z"), cx));
    assert_eq!(contacts(&mut app), Some(ContactsLayout::Row), "one undo");
}

#[gpui_kit::test]
fn a_section_gets_a_look_of_its_own_from_its_settings_and_follows_the_theme_again(
    cx: &mut TestAppContext,
) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let experience = app.section(SectionKind::Experience);
    let look = |app: &mut App| {
        app.read(|editor, _| {
            editor
                .session()
                .section_info(&experience)
                .expect("the section is there")
                .look
        })
    };
    let page_style =
        |app: &mut App| app.read(|editor, _| editor.session().customization().choices.entries);
    let before = look(&mut app);
    assert!(!before.own);

    app.hover_block(&experience);
    app.act(|window, cx| window.click("block-settings", cx));
    assert!(!shows_id(&mut app, "section-look-reset"));
    app.act(|window, cx| window.within("section-look-entries").click(2usize, cx));
    let cards = look(&mut app);
    assert_eq!(cards.entries, EntryStyle::Card);
    assert!(cards.own);
    assert_eq!(
        page_style(&mut app),
        Some(before.entries),
        "the page keeps its style"
    );

    // The title of the entries of this section in the accent: the others keep the theme's.
    assert_eq!(cards.present.first(), Some(&EntryPart::Title));
    assert_eq!(cards.parts.title.color, Some(PartColor::Ink));
    app.act(|window, cx| window.within("section-look-part-color").click(2usize, cx));
    assert_eq!(look(&mut app).parts.title.color, Some(PartColor::Accent));
    let elsewhere = app.read(|editor, _| editor.session().customization().choices.parts);
    assert_eq!(
        elsewhere.title.color,
        Some(PartColor::Ink),
        "the page keeps its titles"
    );

    app.act(|window, cx| window.click("section-look-reset", cx));
    assert_eq!(look(&mut app), before);
}

#[gpui_kit::test]
fn a_resume_in_one_language_offers_no_language_to_hide_a_contact_in(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let link = app.read(|editor, _| {
        editor
            .session()
            .resume()
            .contacts
            .iter()
            .find(|contact| matches!(contact, Contact::Link { .. }))
            .map(|contact| contact.id().clone())
            .expect("the example has a link")
    });
    app.click_value(&link, ValueKind::Link);
    assert!(shows_id(&mut app, "contact-hide-version"));
    assert!(!shows_id(&mut app, "contact-hide-language"));
}

#[gpui_kit::test]
fn a_click_on_a_skill_groups_name_opens_its_tags_where_the_name_is_typed(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let skills = app.first_skills();
    let group = app.read(|editor, _| {
        editor
            .session()
            .tag_line(&skills[0].0)
            .expect("the skill is in a line")
            .owner
    });
    app.open_first_skills();
    let label = FieldRef::new(group.clone(), FieldKind::GroupLabel);
    app.act(|window, cx| window.press("escape", cx));
    app.click_text(&label, 0, 1);
    assert_eq!(
        app.read(|editor, _| editor.picker().cloned()),
        Some(PickerKind::Tags {
            owner: group.clone(),
            naming: true
        })
    );
    assert!(app.editing().is_none(), "the name is not typed on the page");

    app.type_and_return("Design tools");
    let name = app.read(|editor, _| {
        editor
            .session()
            .editable_field(&label)
            .map(|field| field.text)
    });
    assert_eq!(name.as_deref(), Some("Design tools"));
}

#[gpui_kit::test]
fn a_click_on_a_language_opens_its_picker_and_the_level_is_typed_there(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let item = app.read(|editor, _| {
        editor
            .session()
            .resume()
            .sections
            .iter()
            .find_map(|section| match &section.body {
                SectionBody::Languages(items) => items.first().map(|item| item.id.clone()),
                _ => None,
            })
            .expect("a language")
    });
    let level = FieldRef::new(item.clone(), FieldKind::Level);
    let languages = app.section(SectionKind::Languages);
    let place = app
        .section_order()
        .iter()
        .position(|id| *id == languages)
        .expect("the outline lists Languages");
    app.act(|window, cx| window.press(&command(&format!("shift-{}", place + 1)), cx));
    app.click_text(&FieldRef::new(item.clone(), FieldKind::Language), 0, 1);
    assert_eq!(
        app.read(|editor, _| editor.picker().cloned()),
        Some(PickerKind::Language {
            item: item.clone(),
            at_level: false
        })
    );
    assert!(app.editing().is_none());

    app.act(|window, cx| window.press("enter", cx));
    app.type_and_return("C2");
    let shown = app.read(|editor, _| {
        editor
            .session()
            .editable_field(&level)
            .map(|field| field.text)
    });
    assert_eq!(shown.as_deref(), Some("C2"));
    assert!(
        app.read(|editor, _| editor.picker().is_none()),
        "Return in the level closes the popover"
    );
}

#[gpui_kit::test]
fn a_bulleted_list_from_the_menu_becomes_a_text_in_its_settings_and_back_by_undo(
    cx: &mut TestAppContext,
) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let before = app.section_order();
    app.hover_block(&before[0]);
    app.act(|window, cx| window.click("block-handle-add", cx));
    let kinds = app.read(|editor, _| editor.session().addable_sections());
    let index = kinds
        .iter()
        .position(|kind| *kind == SectionKind::ItemList)
        .expect("a list is offered");
    app.act(|window, cx| window.click(("add-section", index), cx));
    app.act(|window, cx| window.input("Chess", cx));
    app.act(|window, cx| window.press("escape", cx));
    let list = app.section(SectionKind::ItemList);
    let info = app.read(|editor, _| editor.session().section_info(&list).unwrap());
    assert_eq!(info.form, Some(SectionForm::BulletedList));

    app.hover_block(&list);
    app.act(|window, cx| window.click("block-settings", cx));
    app.act(|window, cx| window.within("section-form").click(0usize, cx));
    let text = app.section(SectionKind::TextBlock);
    let prose = app.read(|editor, _| {
        editor
            .session()
            .editable_field(&FieldRef::new(text.clone(), FieldKind::Prose))
            .map(|field| field.text)
    });
    assert_eq!(prose.as_deref(), Some("Chess"), "the item became a line");

    app.act(|window, cx| window.press("escape", cx));
    app.act(|window, cx| window.press(&command("z"), cx));
    let info = app.read(|editor, _| editor.session().section_info(&list));
    assert_eq!(
        info.and_then(|info| info.form),
        Some(SectionForm::BulletedList)
    );
}

#[gpui_kit::test]
fn the_settings_of_a_list_turned_into_a_text_stay_open_on_the_text_and_close_when_undo_removes_it(
    cx: &mut TestAppContext,
) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let before = app.section_order();
    app.hover_block(&before[0]);
    app.act(|window, cx| window.click("block-handle-add", cx));
    let kinds = app.read(|editor, _| editor.session().addable_sections());
    let index = kinds
        .iter()
        .position(|kind| *kind == SectionKind::ItemList)
        .expect("a list is offered");
    app.act(|window, cx| window.click(("add-section", index), cx));
    app.act(|window, cx| window.input("Chess", cx));
    app.act(|window, cx| window.press("escape", cx));
    let list = app.section(SectionKind::ItemList);
    app.hover_block(&list);
    app.act(|window, cx| window.click("block-settings", cx));

    app.act(|window, cx| window.within("section-form").click(0usize, cx));
    let text = app.section(SectionKind::TextBlock);
    assert_eq!(
        app.read(|editor, _| editor.picker().cloned()),
        Some(PickerKind::SectionSettings {
            section: text.clone()
        }),
        "the settings follow the section that took the list's place"
    );
    app.act(|window, cx| window.within("section-form").click(2usize, cx));
    let row = app.section(SectionKind::ItemList);
    let info = app.read(|editor, _| editor.session().section_info(&row).unwrap());
    assert_eq!(
        info.form,
        Some(SectionForm::ListInRow),
        "and change it again"
    );
    assert_eq!(
        app.read(|editor, _| editor.picker().cloned()),
        Some(PickerKind::SectionSettings { section: row })
    );

    app.act(|window, cx| window.press("escape", cx));
    assert!(
        app.read(|editor, _| editor.picker().is_none()),
        "Esc closes them"
    );
    app.act(|window, cx| window.press(&command("z"), cx));
    app.act(|window, cx| window.press(&command("z"), cx));
    let after = app.read(|editor, _| editor.session().has_node(&list));
    assert!(after, "two undos bring the list back");

    app.hover_block(&list);
    app.act(|window, cx| window.click("block-settings", cx));
    app.act(|window, cx| window.within("section-form").click(0usize, cx));
    app.act(|window, cx| window.press(&command("z"), cx));
    assert!(
        app.read(|editor, _| editor.picker().is_none()),
        "undo takes the text away and its settings with it"
    );
    assert!(app.read(|editor, _| editor.session().has_node(&list)));
}

#[gpui_kit::test]
fn a_waiting_proposal_shows_in_the_library_and_quitting_asks_first(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let mut agent = app.connect_agent("Claude Code");
    let resume = app.resume_id();
    let bullets = app.bullets();
    let (failed, _) =
        agent.propose_bullets(&resume, &[(bullets[0].0.as_str(), "Cut churn by 12%")]);
    assert!(!failed);
    app.act(|window, cx| window.click("back", cx));

    let library = app.library();
    let (waiting, proposals) = app.cx.update(|cx| {
        let library = library.read(cx);
        let waiting: Vec<String> = library
            .items()
            .iter()
            .filter(|item| item.proposal_waiting())
            .map(LibraryItem::key)
            .collect();
        (waiting, library.counts().proposals)
    });
    assert_eq!(waiting, vec![resume]);
    assert_eq!(proposals, 1);

    app.act(|window, cx| window.dispatch_action(Box::new(rg_app::commands::Quit), cx));
    assert!(dialog_open(&mut app), "quitting asks first");
}

#[gpui_kit::test]
fn damaged_settings_start_over_and_say_where_the_damaged_file_went(cx: &mut TestAppContext) {
    let home = tempfile::tempdir().unwrap();
    let settings = folders(&home).settings_file();
    std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
    std::fs::write(&settings, "not settings").unwrap();
    let mut app = App::start_in(cx.clone(), home);
    let copy = app.cx.update(|cx| {
        cx.global::<AppData>()
            .damaged_settings()
            .map(std::path::Path::to_path_buf)
    });
    assert!(copy.is_some_and(|copy| copy.is_file()));
    assert!(dialog_open(&mut app), "the reset is told");
}

#[gpui_kit::test]
fn the_toasts_of_an_editor_go_when_it_closes(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    app.act(|window, cx| window.dispatch_action(Box::new(rg_app::commands::MarkState), cx));
    assert!(app.shows("notification"), "the kept state is told");
    app.act(|window, cx| window.click("back", cx));
    app.wait(1000);
    assert!(!app.shows("notification"));
}

/// Whether a dialog of the window is open.
fn dialog_open(app: &mut App) -> bool {
    app.cx
        .update_window(app.window.into(), |_, window, cx| {
            gpui_kit::component::WindowExt::has_active_dialog(window, cx)
        })
        .unwrap()
}

/// Whether ⌘K opens the palette once what closed last has faded out, with nothing else open;
/// it is closed again after.
fn palette_opens(app: &mut App) -> bool {
    app.wait(500);
    assert!(!dialog_open(app), "nothing is open before ⌘K");
    app.act(|window, cx| window.press("secondary-k", cx));
    let open = dialog_open(app);
    app.act(|window, cx| window.press("escape", cx));
    app.wait(500);
    open
}

#[gpui_kit::test]
fn command_k_works_after_a_version_is_created(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    app.act(|window, cx| window.dispatch_action(Box::new(rg_app::commands::NewVersion), cx));
    app.act(|window, cx| window.input("Tailored", cx));
    let before = app.read(|editor, _| editor.session().resume().versions.len());
    app.act(|window, cx| window.press("enter", cx));
    let after = app.read(|editor, _| editor.session().resume().versions.len());
    assert_eq!(after, before + 1, "Return creates one version");
    assert!(palette_opens(&mut app));

    run_command(&mut app, "New version");
    app.act(|window, cx| window.input("From the palette", cx));
    app.act(|window, cx| window.press("enter", cx));
    assert!(palette_opens(&mut app));
    let versions = app.read(|editor, _| editor.session().resume().versions.len());
    assert_eq!(versions, before + 2);
}

#[gpui_kit::test]
fn command_k_works_after_a_dialog_is_closed_with_escape(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    for name in [
        "Version history",
        "Edit languages",
        "New version",
        "View as a parser",
    ] {
        run_command(&mut app, name);
        assert!(dialog_open(&mut app), "{name} opens");
        app.act(|window, cx| window.press("escape", cx));
        app.wait(500);
        assert!(!dialog_open(&mut app), "Esc closes {name}");
        assert!(palette_opens(&mut app), "after {name}");
    }
}

#[gpui_kit::test]
fn command_k_works_after_a_confirmation_is_cancelled(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let entry = app.entry();
    app.hover_block(&entry.id);
    app.act(|window, cx| window.dispatch_action(Box::new(rg_app::commands::DeleteBlock), cx));
    assert!(dialog_open(&mut app), "the deletion asks first");
    app.act(|window, cx| window.press("escape", cx));
    assert!(palette_opens(&mut app));
}

#[gpui_kit::test]
fn command_k_works_after_a_picker_closes(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let entry = app.entry();
    app.click_value(&entry.id, ValueKind::Dates);
    assert!(app.read(|editor, _| editor.picker().is_some()));
    app.act(|window, cx| window.press("escape", cx));
    assert!(app.read(|editor, _| editor.picker().is_none()));
    assert!(palette_opens(&mut app));

    app.hover_block(&NodeId::contacts());
    app.act(|window, cx| window.click("block-handle-add", cx));
    app.act(|window, cx| window.input("a@b.example", cx));
    app.act(|window, cx| window.press("enter", cx));
    assert!(palette_opens(&mut app));
}

#[gpui_kit::test]
fn command_k_works_in_the_library_after_a_rename(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    let first = app.keys()[0].clone();
    app.select_card(&first);
    let library = app.library();
    app.act(|window, cx| {
        library.update(cx, |library, cx| {
            library.act_on_selected(CardAction::Rename, window, cx);
        });
    });
    app.act(|window, cx| window.input("Renamed", cx));
    app.act(|window, cx| window.press("enter", cx));
    assert!(palette_opens(&mut app));
}

#[gpui_kit::test]
fn command_k_works_after_a_rename_from_the_resume_menu(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    app.act(|window, cx| window.click("more", cx));
    let mut item = None;
    app.act(|window, _| item = Some(window.find_by_label("Rename resume").bounds().center()));
    let at = item.unwrap();
    app.act(|window, cx| {
        window.pointer_down(at, gpui_kit::MouseButton::Left, cx);
        window.pointer_up(at, gpui_kit::MouseButton::Left, cx);
    });
    assert!(dialog_open(&mut app), "the name is asked for");
    app.act(|window, cx| window.press("secondary-a", cx));
    app.act(|window, cx| window.input("From the menu", cx));
    app.act(|window, cx| window.press("enter", cx));
    assert_eq!(
        app.read(|editor, _| editor.session().resume().name.clone()),
        "From the menu"
    );
    assert!(palette_opens(&mut app));
}

#[gpui_kit::test]
fn command_k_works_after_a_year_is_picked_and_the_dates_close(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let entry = app.entry();
    app.click_value(&entry.id, ValueKind::Dates);
    app.act(|window, cx| window.press("tab", cx));
    app.act(|window, cx| window.press("tab", cx));
    app.act(|window, cx| window.press("enter", cx));
    app.act(|window, cx| window.press("down", cx));
    app.act(|window, cx| window.press("enter", cx));
    app.act(|window, cx| window.press("escape", cx));
    assert!(app.read(|editor, _| editor.picker().is_none()));
    assert!(palette_opens(&mut app));
}

#[gpui_kit::test]
fn space_over_the_desk_shows_an_open_hand_a_closed_one_while_dragging_and_the_pointer_on_release(
    cx: &mut TestAppContext,
) {
    use gpui_kit::{CursorStyle, MouseButton};
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let entry = app.entry();
    let over_text = app.block_point(&entry.id, |bounds| {
        bounds.origin + point(bounds.size.width / 2., px(3.))
    });
    app.point_at(over_text);
    assert_eq!(app.read(|editor, _| editor.pan_cursor()), None);

    app.act(|window, cx| window.key_down("space", false, cx));
    app.act(|window, cx| window.key_down("space", true, cx));
    assert_eq!(
        app.read(|editor, _| editor.pan_cursor()),
        Some(CursorStyle::OpenHand)
    );

    app.act(|window, cx| window.pointer_down(over_text, MouseButton::Left, cx));
    let dragged = over_text + point(px(0.), px(-40.));
    app.act(|window, cx| window.pointer_move(dragged, Some(MouseButton::Left), cx));
    assert_eq!(
        app.read(|editor, _| editor.pan_cursor()),
        Some(CursorStyle::ClosedHand)
    );
    assert!(app.read(|editor, _| editor.editing().is_none()));

    app.act(|window, cx| window.pointer_up(dragged, MouseButton::Left, cx));
    assert_eq!(
        app.read(|editor, _| editor.pan_cursor()),
        Some(CursorStyle::OpenHand)
    );
    app.act(|window, cx| window.key_up("space", cx));
    assert_eq!(app.read(|editor, _| editor.pan_cursor()), None);
}

/// How many toasts the window shows.
fn toasts(app: &mut App) -> usize {
    let mut count = 0;
    app.act(|window, cx| {
        count = gpui_kit::component::WindowExt::notifications(window, cx).len();
    });
    count
}

#[gpui_kit::test]
fn a_toast_hides_on_its_own_and_a_newer_one_about_the_same_thing_takes_its_place(
    cx: &mut TestAppContext,
) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let copy = || Box::new(rg_app::commands::CopyPlainText);
    app.act(|window, cx| window.dispatch_action(copy(), cx));
    app.act(|window, cx| window.dispatch_action(copy(), cx));
    assert_eq!(toasts(&mut app), 1);
    app.wait(4000);
    assert_eq!(toasts(&mut app), 1);
    app.wait(2000);
    assert_eq!(toasts(&mut app), 0);
}

#[gpui_kit::test]
fn a_toast_with_a_button_shows_longer_and_not_while_the_pointer_is_on_it(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    app.act(|window, cx| window.press("secondary-s", cx));
    app.act(|window, cx| window.click("section-eye-0", cx));
    run_command(&mut app, "Version history");
    app.act(|window, cx| window.click("restore-state", cx));
    app.act(|window, cx| window.press("enter", cx));
    assert_eq!(
        toasts(&mut app),
        1,
        "the toast that ⌘S showed gave way to the Undo toast"
    );
    app.wait(6000);
    assert_eq!(toasts(&mut app), 1, "the Undo toast is still shown");

    let mut on_toast = None;
    app.act(|window, _| on_toast = Some(window.find("toast-action").bounds().center()));
    app.point_at(on_toast.unwrap());
    app.wait(10_000);
    assert_eq!(toasts(&mut app), 1, "the pointer holds the toast");

    app.point_at(point(px(5.), px(5.)));
    app.wait(5000);
    assert_eq!(toasts(&mut app), 0);
}

/// A portrait picture in a file of its own: a PNG taller than wide.
fn picture_file() -> (TempDir, std::path::PathBuf) {
    picture_file_colored([180, 120, 90])
}

/// A portrait PNG in one `color`, in a file of its own.
fn picture_file_colored(color: [u8; 3]) -> (TempDir, std::path::PathBuf) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("portrait.png");
    image::RgbImage::from_pixel(120, 160, image::Rgb(color))
        .save(&path)
        .unwrap();
    (folder, path)
}

impl App {
    /// Makes the picture at `path` the photo, as choosing it in the file dialog does.
    fn choose_photo(&mut self, path: std::path::PathBuf) {
        let editor = self.editor().expect("the editor is open");
        self.act(|window, cx| editor.update(cx, |editor, cx| editor.read_photo(path, window, cx)));
    }

    /// Whether the open version's page shows a photo, as laid out and, while no picker hides
    /// the hint over it, as the window draws it.
    fn page_shows_photo(&mut self) -> bool {
        let laid_out = self.read(|editor, _| {
            editor.session().page().document.pages[0]
                .items
                .iter()
                .any(|item| matches!(item, rg_scene::Item::Image(_)))
        });
        // The hint over the photo shows while no picker is open.
        if self.read(|editor, _| editor.picker().is_none()) {
            let drawn = self.shows("photo-hint");
            assert_eq!(laid_out, drawn, "the window draws the page as laid out");
        }
        laid_out
    }
}

#[gpui_kit::test]
fn the_photo_group_offers_a_picture_and_then_the_photo_with_its_controls(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    assert!(app.shows("design-photo"));
    assert!(app.shows("photo-choose"), "a button to choose a picture");
    assert!(!app.shows("photo-preview") && !app.shows("photo-remove"));
    assert!(!app.page_shows_photo());

    let (_folder, path) = picture_file();
    app.act(|window, cx| window.click("photo-choose", cx));
    assert!(app.cx.did_prompt_for_paths(), "the file dialog opens");
    app.cx.simulate_path_prompt_response(|_| Some(vec![path]));
    app.settle();

    assert!(app.page_shows_photo(), "the page shows the chosen photo");
    assert!(app.shows("photo-preview"), "the group shows the photo");
    assert!(app.shows("photo-choose") && app.shows("photo-remove"));
    let mut switch = false;
    app.act(|window, _| switch = window.try_find(("photo-shown", 1usize)).is_some());
    assert!(switch, "the switch of the open version");
    assert!(!app.shows("photo-unreadable"));

    app.act(|window, cx| window.click("photo-remove", cx));
    assert!(!app.page_shows_photo());
    assert!(!app.shows("photo-preview"));
}

#[gpui_kit::test]
fn undo_after_choosing_a_photo_takes_it_off_the_page(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let (_folder, path) = picture_file();
    app.choose_photo(path);
    assert!(app.page_shows_photo());

    app.act(|window, cx| window.press(&command("z"), cx));
    assert!(!app.page_shows_photo());
    assert!(!app.shows("photo-preview"));
    app.act(|window, cx| window.press(&command("shift-z"), cx));
    assert!(app.page_shows_photo());
}

#[gpui_kit::test]
fn each_version_shows_the_photo_by_its_own_switch(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let (_folder, path) = picture_file();
    app.choose_photo(path);
    assert!(app.page_shows_photo());

    app.act(|window, cx| window.press(&command("]"), cx));
    assert_ne!(
        app.editor_location().unwrap().1,
        "Product design",
        "another version is open"
    );
    assert!(
        !app.page_shows_photo(),
        "choosing the photo showed it in its own version only"
    );
    app.act(|window, cx| window.click(("photo-shown", 1usize), cx));
    assert!(app.page_shows_photo());

    app.act(|window, cx| window.press(&command("["), cx));
    assert!(app.page_shows_photo());
    app.act(|window, cx| window.click(("photo-shown", 1usize), cx));
    assert!(!app.page_shows_photo(), "hidden in this version");
    app.act(|window, cx| window.press(&command("]"), cx));
    assert!(app.page_shows_photo(), "still shown in the other one");
}

#[gpui_kit::test]
fn a_file_that_is_not_a_picture_is_refused_with_a_message(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let (_folder, path) = text_file("portrait.png", "not a picture");
    app.choose_photo(path);

    assert_eq!(toasts(&mut app), 1, "a toast says why");
    assert!(!app.page_shows_photo());
    assert!(
        app.read(|editor, _| editor.session().resume().header.photo.is_none()),
        "the resume has no photo"
    );
}

#[gpui_kit::test]
fn a_picture_dropped_on_the_page_becomes_the_photo(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let (_folder, path) = picture_file();
    let position = app.page_origin(0) + point(px(200.), px(300.));
    let paths = gpui_kit::ExternalPaths(vec![path].into());

    app.act(|window, cx| {
        window.dispatch_event(
            gpui_kit::PlatformInput::FileDrop(gpui_kit::FileDropEvent::Entered { position, paths }),
            cx,
        );
    });
    app.act(|window, cx| {
        window.dispatch_event(
            gpui_kit::PlatformInput::FileDrop(gpui_kit::FileDropEvent::Submit { position }),
            cx,
        );
    });

    assert!(app.page_shows_photo());
}

impl App {
    /// Clicks the middle of the photo on the page.
    fn click_photo(&mut self) {
        let (page, at) = self
            .read(|editor, _| editor.photo_point())
            .expect("the page shows the photo");
        let options = ClickOptions::new().with_offset(at);
        self.act(|window, cx| window.click_with_options(("page", page), options, cx));
    }

    fn photo_menu_open(&mut self) -> bool {
        self.read(|editor, _| editor.picker() == Some(&PickerKind::Photo))
    }
}

#[gpui_kit::test]
fn clicking_the_photo_opens_its_popover_whose_switch_hides_it_and_esc_closes_it(
    cx: &mut TestAppContext,
) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let (_folder, path) = picture_file();
    app.choose_photo(path);
    let name = FieldRef::new(NodeId::header(), FieldKind::Name);
    app.click_text(&name, 1, 1);
    assert!(app.editing().is_some());

    app.click_photo();
    assert!(app.photo_menu_open(), "the photo's popover opens");
    assert!(app.editing().is_none(), "editing the name ends");
    assert!(app.shows("photo-menu-replace") && app.shows("photo-menu-remove"));

    app.act(|window, cx| window.click(("photo-menu-shown", 1usize), cx));
    assert!(!app.page_shows_photo(), "hidden in this version");
    assert!(app.photo_menu_open(), "the popover stays to show it again");
    app.act(|window, cx| window.click(("photo-menu-shown", 1usize), cx));
    assert!(app.photo_menu_open());
    assert!(app.page_shows_photo());

    app.act(|window, cx| window.press("escape", cx));
    assert!(!app.photo_menu_open(), "Esc closes it");
}

#[gpui_kit::test]
fn the_photo_popover_replaces_and_removes_the_photo_and_closes(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let (_folder, path) = picture_file();
    app.choose_photo(path);
    let first = app.read(|editor, _| editor.session().resume().header.photo.clone());

    app.click_photo();
    app.act(|window, cx| window.click("photo-menu-replace", cx));
    assert!(!app.photo_menu_open(), "Replace closes the popover");
    assert!(app.cx.did_prompt_for_paths(), "the file dialog opens");
    let (_other_folder, other) = picture_file_colored([40, 90, 200]);
    app.cx.simulate_path_prompt_response(|_| Some(vec![other]));
    app.settle();
    let second = app.read(|editor, _| editor.session().resume().header.photo.clone());
    assert!(
        second.is_some() && second != first,
        "another picture is the photo"
    );

    app.click_photo();
    app.act(|window, cx| window.click("photo-menu-remove", cx));
    assert!(!app.photo_menu_open(), "Remove closes the popover");
    assert!(!app.page_shows_photo());
    assert!(app.read(|editor, _| editor.session().resume().header.photo.is_none()));
}

#[gpui_kit::test]
fn the_check_hint_about_the_photo_opens_its_group_in_the_design_tab(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let (_folder, path) = picture_file();
    app.choose_photo(path);
    app.act(|window, cx| window.dispatch_action(Box::new(rg_app::commands::OpenCheckTab), cx));
    let finding = app.read(|editor, _| {
        editor
            .session()
            .check()
            .hints
            .iter()
            .find(|finding| finding.rule == Rule::PhotoShown)
            .cloned()
            .expect("the check names the photo")
    });
    let editor = app.editor().unwrap();
    app.act(|window, cx| {
        editor.update(cx, |editor, cx| editor.act_on_finding(&finding, window, cx));
    });

    assert_eq!(
        app.read(|editor, _| editor.inspector_tab()),
        InspectorTab::Design
    );
    assert!(app.shows("design-photo"));
}

#[gpui_kit::test]
fn the_photo_commands_reach_their_handlers(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let (_folder, path) = picture_file();
    app.choose_photo(path);
    app.act(|window, cx| window.dispatch_action(Box::new(rg_app::commands::RemovePhoto), cx));
    assert!(!app.page_shows_photo());
    app.act(|window, cx| window.dispatch_action(Box::new(rg_app::commands::ChoosePhoto), cx));
    assert!(app.cx.did_prompt_for_paths(), "the file dialog opens");
}

#[gpui_kit::test]
fn a_photo_whose_file_is_gone_says_so_and_offers_to_choose_again(cx: &mut TestAppContext) {
    let mut app = App::with_examples(cx.clone());
    app.open_product_designer();
    let (_folder, path) = picture_file();
    app.choose_photo(path);
    let (id, file) = app.read(|editor, _| {
        let session = editor.session();
        let photo = session.resume().header.photo.clone().unwrap();
        (session.resume().id.clone(), photo.file)
    });
    app.act(|window, cx| window.press(&command("shift-l"), cx));
    let assets = app
        .cx
        .update(|cx| cx.global::<AppData>().workspace().root().join("assets"));
    std::fs::remove_file(assets.join(id.as_str()).join(file)).unwrap();
    app.open_product_designer();

    assert!(app.shows("photo-unreadable"));
    assert!(!app.shows("photo-preview"));
    assert!(app.shows("photo-choose") && app.shows("photo-remove"));
    assert!(!app.page_shows_photo());
}
