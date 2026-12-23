//! Pictures of the screens for review: `cargo test -p rg_app --test screens -- --ignored` writes
//! PNG files of the onboarding, the library, a card's menu, the dialogs, Settings, the update
//! notice, the tour, the editor, the controls
//! and pickers of the page, its palette, menus and Customize panel to `target/screens/`. It needs GPUI's real offscreen renderer (Metal on macOS, WGPU on Linux).

mod agent;
mod release;

fn main() {
    let wanted = std::env::args().any(|arg| arg == "--ignored" || arg == "--include-ignored");
    if !wanted {
        println!("screens: ignored; run with `-- --ignored` to write the pictures");
        return;
    }
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    screens::run();
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    println!("screens: skipped, no offscreen renderer on this platform");
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
mod screens {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::time::Duration;

    use gpui_kit::test::{ClickOptions, TestEventExt as _, TestInput, TestWindowExt as _};
    use gpui_kit::{
        AnyWindowHandle, AppContext as _, Bounds, ElementInputHandler, Entity, Focusable as _,
        HeadlessAppContext, ScrollDelta, Task, WindowBounds, WindowOptions, point, px, size,
    };
    use rg_app::data::AppData;
    use rg_app::editor::Editor;
    use rg_app::onboarding::Start;
    use rg_app::shell::{Screen, Shell};
    use rg_model::{Contact, FieldKind, FieldRef, NodeId, SectionBody, SectionKind};
    use rg_scene::ValueKind;
    use rg_session::LibraryFilter;
    use rg_store::{AppFolders, Build, Environment};

    fn folders(home: &Path) -> AppFolders {
        let home = home.to_path_buf();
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

    fn ready<T: 'static>(task: Task<T>) -> T {
        use std::future::Future as _;
        let mut task = std::pin::pin!(task);
        match task
            .as_mut()
            .poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
        {
            std::task::Poll::Ready(output) => output,
            std::task::Poll::Pending => panic!("the window has not opened"),
        }
    }

    struct Pictures {
        cx: HeadlessAppContext,
        window: AnyWindowHandle,
        shell: Entity<Shell>,
        folder: PathBuf,
        home: tempfile::TempDir,
    }

    impl Pictures {
        /// Lets background work (thumbnails) finish and the window settle. The executor's clock
        /// only moves when it is advanced, so each step advances it as well as real time: timers,
        /// like the one that unmounts a dismissed toast, then fire as they do in the app.
        fn settle(&mut self) {
            for _ in 0..20 {
                self.cx.run_until_parked();
                std::thread::sleep(Duration::from_millis(50));
                self.cx.advance_clock(Duration::from_millis(50));
            }
            self.cx.run_until_parked();
        }

        fn press(&mut self, keys: &str) {
            self.cx
                .update_window(self.window, |_, window, cx| window.press(keys, cx))
                .unwrap();
        }

        fn click(&mut self, id: &'static str) {
            self.cx
                .update_window(self.window, |_, window, cx| window.click(id, cx))
                .unwrap();
        }

        /// Runs the palette's command named `name`.
        fn run(&mut self, name: &str) {
            self.click("search");
            self.settle();
            self.cx
                .update_window(self.window, |_, window, cx| window.input(name, cx))
                .unwrap();
            self.settle();
            self.press("enter");
        }

        fn shows(&mut self, id: &str) -> bool {
            let id = id.to_owned();
            self.cx
                .update_window(self.window, |_, window, _| window.try_find(id).is_some())
                .unwrap()
        }

        fn right_click(&mut self, id: &'static str) {
            self.cx
                .update_window(self.window, |_, window, cx| window.right_click(id, cx))
                .unwrap();
        }

        /// Settles and draws the window, so what opened is there to click.
        fn redraw(&mut self) {
            self.settle();
            // With motion reduced, a dialog settles on the frame after the one that mounts it.
            for _ in 0..2 {
                self.cx
                    .update_window(self.window, |_, window, cx| window.render_frame(cx))
                    .unwrap();
            }
        }

        fn take(&mut self, name: &str) {
            self.redraw();
            let image = self
                .cx
                .capture_screenshot(self.window)
                .expect("offscreen rendering is available");
            let path = self.folder.join(format!("{name}.png"));
            image.save(&path).unwrap();
            println!("{}", path.display());
            // A toast of this screen is not part of the next one.
            self.cx
                .update_window(self.window, |_, window, cx| {
                    gpui_kit::component::WindowExt::clear_notifications(window, cx);
                })
                .unwrap();
        }

        /// Takes a picture of another window than the main one.
        fn take_window(&mut self, window: AnyWindowHandle, name: &str) {
            self.settle();
            for _ in 0..2 {
                self.cx
                    .update_window(window, |_, window, cx| window.render_frame(cx))
                    .unwrap();
            }
            let image = self
                .cx
                .capture_screenshot(window)
                .expect("offscreen rendering is available");
            let path = self.folder.join(format!("{name}.png"));
            image.save(&path).unwrap();
            println!("{}", path.display());
        }
    }

    /// The application on a new library, in an offscreen window of the main window's size.
    fn open() -> Pictures {
        let home = tempfile::tempdir().unwrap();
        let data = AppData::open(&folders(home.path()), "en-US".to_owned()).unwrap();
        let mut cx = HeadlessAppContext::with_platform(
            gpui_kit::platform::current_platform(true).text_system(),
            Arc::new(gpui_kit::assets::AllAssets),
            gpui_kit::platform::current_headless_renderer,
        );
        cx.update(|cx| {
            rg_app::init(data, cx);
            cx.set_reduce_motion(true);
        });
        let opening = cx.update(|cx| {
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(Bounds {
                        origin: point(px(0.), px(0.)),
                        size: size(px(1440.), px(900.)),
                    })),
                    focus: true,
                    show: false,
                    ..WindowOptions::default()
                },
                cx,
                |window, cx| cx.new(|cx| Shell::new(window, cx)),
            )
        });
        cx.run_until_parked();
        let (window, shell) = ready(opening).unwrap();
        let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/screens");
        std::fs::create_dir_all(&folder).unwrap();
        Pictures {
            cx,
            window,
            shell,
            folder,
            home,
        }
    }

    pub fn run() {
        let mut pictures = open();
        let window = pictures.window;

        pictures.take("onboarding-start");
        let onboarding = pictures
            .cx
            .update(|cx| match pictures.shell.read(cx).screen() {
                Screen::Onboarding(onboarding) => onboarding.clone(),
                _ => panic!("a new library starts with the onboarding"),
            });
        pictures.cx.update(|cx| {
            onboarding.update(cx, |onboarding, cx| onboarding.choose(Start::Agent, cx));
        });
        pictures.take("onboarding-defaults");
        pictures
            .cx
            .update_window(window, |_, window, cx| {
                window.within("phone-region").click("input", cx);
            })
            .unwrap();
        pictures.settle();
        pictures
            .cx
            .update_window(window, |_, window, cx| window.input("united", cx))
            .unwrap();
        pictures.take("onboarding-phone-region-search");
        pictures.press("escape");

        let shell = pictures.shell.clone();
        pictures
            .cx
            .update_window(window, |_, window, cx| {
                onboarding.update(cx, |onboarding, cx| onboarding.skip(window, cx));
            })
            .unwrap();
        pictures.take("library");

        let first = pictures.cx.update(|cx| {
            let library = shell.read(cx).library().read(cx);
            library.items()[0].key()
        });
        pictures
            .cx
            .update_window(window, |_, window, cx| {
                window.right_click(format!("card-{first}"), cx);
            })
            .unwrap();
        pictures.take("library-card-menu");
        pictures
            .cx
            .update_window(window, |_, window, cx| window.press("escape", cx))
            .unwrap();

        pictures
            .cx
            .update_window(window, |_, window, cx| {
                window.click(format!("card-{first}"), cx);
                window.press(trash_keys(), cx);
            })
            .unwrap();
        pictures.take("library-trash-confirm");
        pictures
            .cx
            .update_window(window, |_, window, cx| window.press("escape", cx))
            .unwrap();

        pictures.press(&format!("{}-k", modifier()));
        pictures.take("library-palette");
        pictures.press("escape");

        library_screens(&mut pictures);
        moving_screens(&mut pictures);

        settings_screens(&mut pictures);
        update_screen(&mut pictures);

        pictures
            .cx
            .update_window(window, |_, window, cx| {
                window.click(format!("card-{first}"), cx);
                window.press("enter", cx);
            })
            .unwrap();
        pictures.take("editor-tour");
        pictures.click("tour-next");
        pictures.click("tour-next");
        pictures.click("tour-next");
        pictures.click("tour-next");
        pictures.click("tour-next");
        pictures.take("editor-tour-last");
        pictures.click("tour-next");
        pictures.take("editor");
        editing_screens(&mut pictures);
        page_control_screens(&mut pictures);
        editor_screens(&mut pictures);
        photo_screens(&mut pictures);
        inspector_screens(&mut pictures);
        version_screens(&mut pictures);
        dialog_screens(&mut pictures);
        conflict_screens(&mut pictures);
        agent_screens(&mut pictures);
        fill_form_screen(&mut pictures);
        import_screens(&mut pictures);
        german_screen(&mut pictures);
    }

    /// Each pane of the Settings window, and the keyboard pane recording keys another command
    /// has.
    fn settings_screens(pictures: &mut Pictures) {
        use rg_app::settings::Pane;
        let panes = [
            (Pane::General, "settings-general"),
            (Pane::Agents, "settings-agents"),
            (Pane::ImportExport, "settings-import-export"),
            (Pane::Storage, "settings-storage"),
            (Pane::Keyboard, "settings-keyboard"),
        ];
        for (pane, name) in panes {
            pictures.cx.update(|cx| rg_app::settings::open(pane, cx));
            pictures.settle();
            let (window, _) = pictures
                .cx
                .update(rg_app::settings::window)
                .expect("the Settings window opens");
            pictures.take_window(window, name);
        }
        pictures
            .cx
            .update(|cx| rg_app::settings::open(Pane::Storage, cx));
        let (window, _) = pictures.cx.update(rg_app::settings::window).unwrap();
        let flip = |pictures: &mut Pictures| {
            pictures
                .cx
                .update_window(window, |_, window, cx| {
                    window.click("back-up-automatically", cx);
                })
                .unwrap();
            pictures.settle();
        };
        flip(pictures);
        pictures.take_window(window, "settings-storage-automatic");
        flip(pictures);
        pictures
            .cx
            .update(|cx| rg_app::settings::open(Pane::General, cx));
        pictures.settle();
        pictures
            .cx
            .update_window(window, |_, window, cx| {
                window.within("phone-region").click("input", cx);
            })
            .unwrap();
        pictures.settle();
        pictures
            .cx
            .update_window(window, |_, window, cx| window.input("gui", cx))
            .unwrap();
        pictures.take_window(window, "settings-phone-region-search");
        pictures
            .cx
            .update_window(window, |_, window, cx| window.press("escape", cx))
            .unwrap();
        pictures.settle();
        pictures
            .cx
            .update(|cx| rg_app::settings::open(Pane::Keyboard, cx));
        pictures.settle();
        pictures
            .cx
            .update_window(window, |_, window, cx| {
                window.within("search-commands").click("input-state", cx);
            })
            .unwrap();
        pictures.settle();
        pictures
            .cx
            .update_window(window, |_, window, cx| window.input("outline", cx))
            .unwrap();
        pictures.settle();
        pictures
            .cx
            .update_window(window, |_, window, cx| {
                window.click("change-toggle-outline", cx);
            })
            .unwrap();
        pictures.settle();
        pictures
            .cx
            .update_window(window, |_, window, cx| {
                window.press(&format!("{}-e", modifier()), cx);
            })
            .unwrap();
        pictures.take_window(window, "settings-keyboard-conflict");
        pictures
            .cx
            .update_window(window, |_, window, _| window.remove_window())
            .unwrap();
        pictures.settle();
    }

    /// The notice of a newer version, found by a check of a recorded release.
    fn update_screen(pictures: &mut Pictures) {
        let folder = pictures.home.path().join("update");
        pictures.cx.update(|cx| {
            rg_app::updates::Updates::use_source(Arc::new(super::release::Newer), folder, cx);
            let updates = rg_app::updates::Updates::of(cx);
            updates.update(cx, rg_app::updates::Updates::check_now);
        });
        pictures.settle();
        pictures.take("library-update-notice");
        pictures.click("update-notice-close");
        pictures.settle();
    }

    /// The Agent tab with the server off, with an agent connected and with its proposal, which
    /// the page shows too.
    fn agent_screens(pictures: &mut Pictures) {
        pictures.run("Open the Agent tab");
        pictures.take("editor-agent-off");
        pictures.click("agent-server-switch");
        pictures.settle();
        let home = pictures
            .cx
            .update(|cx| cx.global::<AppData>().home().to_path_buf());
        let mut agent = super::agent::Agent::connect(&home, "Claude Code");
        agent.call("list_resumes", &serde_json::json!({}));
        pictures.take("editor-agent-connected");
        let editor = editor(pictures);
        let (resume, bullets) = pictures.cx.update(|cx| {
            let editor = editor.read(cx);
            let session = editor.session();
            let lang = session.language().clone();
            let bullets: Vec<(String, String)> = session
                .resume()
                .sections
                .iter()
                .filter_map(|section| match &section.body {
                    SectionBody::Entries(entries) => entries.first(),
                    _ => None,
                })
                .flat_map(|entry| entry.bullets.iter().take(2))
                .map(|bullet| {
                    (
                        bullet.id.as_str().to_owned(),
                        bullet.text.get(&lang).unwrap_or_default().to_owned(),
                    )
                })
                .collect();
            (editor.id().as_str().to_owned(), bullets)
        });
        agent.propose_bullets(
            &resume,
            &[
                (
                    bullets[0].0.as_str(),
                    "Cut onboarding time by 30% with a guided setup.",
                ),
                (
                    bullets[1].0.as_str(),
                    "Led the redesign of the billing flow across web and mobile.",
                ),
            ],
        );
        pictures.take("editor-agent-proposal");
        pictures.click("toggle-inspector");
        pictures.take("editor-proposal-page");
        pictures.click("toggle-inspector");
        pictures.click("proposal-reject-all");
        pictures.settle();

        agent.call(
            "propose_changes",
            &serde_json::json!({ "resume_id": resume, "changes": [{
                "kind": "set_design", "title": "Fit on one page", "reason": "It runs long.",
                "theme": "compact", "density": "compact", "section_gap": 8,
            }]}),
        );
        pictures.take("editor-agent-design-proposal");
        review_screens(pictures, &mut agent, &resume);

        agent.propose_bullets(
            &resume,
            &[(bullets[0].0.as_str(), "Cut onboarding time by 30%.")],
        );
        pictures.settle();
        pictures.click("back");
        pictures.take("library-proposal-waiting");
        pictures
            .cx
            .update_window(pictures.window, |_, window, cx| {
                window.double_click(format!("card-{resume}"), cx);
            })
            .unwrap();
        pictures.settle();
        pictures.click("proposal-reject-all");
        pictures.settle();
    }

    /// The review of a design proposal with the page as proposed and as it is, and of changes
    /// for another version and for the resume, which show in cards.
    fn review_screens(pictures: &mut Pictures, agent: &mut super::agent::Agent, resume: &str) {
        let editor = editor(pictures);
        pictures.run("Open the Design tab");
        pictures.take("editor-design-review-proposed");
        let window = pictures.window;
        let compare = |pictures: &mut Pictures, current: bool| {
            pictures
                .cx
                .update_window(window, |_, window, cx| {
                    editor.update(cx, |editor, cx| editor.compare_design(current, window, cx));
                })
                .unwrap();
            pictures.settle();
        };
        compare(pictures, true);
        pictures.take("editor-design-review-current");
        compare(pictures, false);
        pictures.click("proposal-reject-all");
        pictures.settle();

        let other = pictures.cx.update(|cx| {
            let editor = editor.read(cx);
            editor
                .outline()
                .versions
                .iter()
                .find(|version| !version.open)
                .map(|version| version.id.as_str().to_owned())
        });
        agent.call(
            "propose_changes",
            &serde_json::json!({ "resume_id": resume, "changes": [{
                "kind": "set_design", "title": "A calmer accent", "reason": "Matches the brand.",
                "version": other, "accent": "teal",
            }]}),
        );
        pictures.take("editor-proposal-elsewhere");
        pictures.click("proposal-next");
        pictures.settle();
        pictures.take("editor-proposal-other-version");
        agent.call(
            "propose_changes",
            &serde_json::json!({ "resume_id": resume, "append": true, "changes": [{
                "kind": "create_version", "title": "A version for Stripe",
                "reason": "The post asks for payments.", "name": "Payments · Stripe",
            }]}),
        );
        pictures.settle();
        pictures.click("change-accept");
        pictures.settle();
        pictures.run("Open the Agent tab");
        pictures.take("editor-proposal-version-card");
        pictures.click("proposal-reject-all");
        pictures.settle();
    }

    /// The Fill a form window of the open resume.
    fn fill_form_screen(pictures: &mut Pictures) {
        pictures.run("Fill a form");
        pictures.settle();
        let (window, _) = pictures
            .cx
            .update(rg_app::fill_form::open_windows)
            .into_iter()
            .next()
            .expect("the Fill a form window opens");
        pictures.settle();
        let image = pictures
            .cx
            .capture_screenshot(window)
            .expect("offscreen rendering is available");
        let path = pictures.folder.join("fill-form.png");
        image.save(&path).unwrap();
        println!("{}", path.display());
    }

    /// The import dialog's tabs, a file it cannot read, and the review with a date to fix.
    fn import_screens(pictures: &mut Pictures) {
        pictures.press(&format!("{}-shift-l", modifier()));
        pictures.settle();
        let library = pictures
            .cx
            .update(|cx| pictures.shell.read(cx).library().clone());
        let import = |pictures: &mut Pictures, tab: rg_app::import::ImportTab| {
            let library = library.clone();
            pictures
                .cx
                .update_window(pictures.window, |_, window, cx| {
                    rg_app::import::open(library, tab, window, cx);
                })
                .unwrap();
        };
        import(pictures, rg_app::import::ImportTab::File);
        pictures.take("import-file");
        pictures.press("escape");
        import(pictures, rg_app::import::ImportTab::Paste);
        pictures.settle();
        pictures
            .cx
            .update_window(pictures.window, |_, window, cx| {
                window.input(RESUME_TEXT, cx);
            })
            .unwrap();
        pictures.take("import-paste");
        pictures.press("escape");

        let folder = tempfile::tempdir().unwrap();
        let empty = folder.path().join("scan-2019.txt");
        std::fs::write(&empty, "  ").unwrap();
        let file = folder.path().join("Alex Morgan.txt");
        std::fs::write(&file, RESUME_TEXT).unwrap();
        let drop = |pictures: &mut Pictures, path: &Path| {
            let (library, paths) = (library.clone(), vec![path.to_path_buf()]);
            pictures
                .cx
                .update_window(pictures.window, |_, window, cx| {
                    rg_app::import::read_dropped(library, &paths, window, cx);
                })
                .unwrap();
        };
        drop(pictures, &empty);
        pictures.take("import-failed");
        pictures.press("escape");
        drop(pictures, &file);
        pictures.settle();
        let end = (0..20)
            .map(|n| format!("doubt-end-{n}"))
            .find(|id| pictures.shows(id))
            .expect("the review asks about a date");
        pictures
            .cx
            .update_window(pictures.window, |_, window, cx| {
                window.click(end.clone(), cx);
                window.press(&format!("{}-a", modifier()), cx);
                window.input("soon", cx);
            })
            .unwrap();
        pictures.take("import-review");
        pictures.press("escape");

        // A PDF too large to read whole: the review says the text stops early.
        let id = pictures.cx.update(|cx| {
            let workspace = cx.global::<AppData>().workspace().clone();
            let pending = workspace
                .read_pasted_import(RESUME_TEXT, &mut |_| {})
                .unwrap();
            let file = workspace
                .root()
                .join(rg_store::IMPORTS_DIR)
                .join(pending.id.as_str())
                .join("draft.json");
            let mut draft: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
            draft["draft"]["stats"]["cut_short"] = serde_json::Value::Bool(true);
            std::fs::write(&file, draft.to_string()).unwrap();
            pending.id
        });
        pictures
            .cx
            .update_window(pictures.window, |_, window, cx| {
                rg_app::import::open_review(&id, true, library.clone(), window, cx);
            })
            .unwrap();
        pictures.take("import-review-cut-short");
        pictures.press("escape");
    }

    fn modifier() -> &'static str {
        if cfg!(target_os = "macos") {
            "cmd"
        } else {
            "ctrl"
        }
    }

    /// A resume as a text file might hold it, with an end date that reads two ways.
    const RESUME_TEXT: &str = "Alex Morgan
Senior Data Engineer
alex.morgan@example.com

EXPERIENCE
Senior Data Engineer, Northwind Logistics    Mar 2021 \u{2013} Present
- Designed the shipment-tracking warehouse

Data Engineer, Clinic Labs    Jun 2018 \u{2013} 02/21
- Built a streaming ingest

EDUCATION
BSc Computer Science, TU Berlin    2012 \u{2013} 2016";

    /// The open editor's editor.
    fn editor(pictures: &mut Pictures) -> Entity<Editor> {
        let shell = pictures.shell.clone();
        pictures.cx.update(|cx| match shell.read(cx).screen() {
            Screen::Editor(editor) => editor.clone(),
            _ => panic!("Return opens the selected card"),
        })
    }

    /// Clicks `clicks` times where byte `offset` of `field` shows on the page.
    fn click_text(pictures: &mut Pictures, field: &FieldRef, offset: usize, clicks: usize) {
        let editor = editor(pictures);
        let (page, at) = pictures
            .cx
            .update(|cx| editor.update(cx, |editor, _| editor.page_point(field, offset)))
            .expect("the page shows the field");
        let options = ClickOptions::new()
            .with_offset(at + point(px(1.), px(0.)))
            .with_count(clicks);
        pictures
            .cx
            .update_window(pictures.window, |_, window, cx| {
                window.click_with_options(("page", page), options, cx);
            })
            .unwrap();
    }

    /// Clicks the value `value` of `node` where it shows on the page.
    fn click_value(pictures: &mut Pictures, node: &NodeId, value: ValueKind) {
        let editor = editor(pictures);
        let (page, at) = pictures
            .cx
            .update(|cx| editor.update(cx, |editor, _| editor.value_point(node, value)))
            .expect("the page shows the value");
        pictures
            .cx
            .update_window(pictures.window, |_, window, cx| {
                window.click_with_options(("page", page), ClickOptions::new().with_offset(at), cx);
            })
            .unwrap();
    }

    /// Moves the pointer onto the top line of the block of `node`.
    fn hover_block(pictures: &mut Pictures, node: &NodeId) {
        let editor = editor(pictures);
        let (page, bounds) = pictures
            .cx
            .update(|cx| editor.read(cx).block_bounds(node))
            .expect("the page shows the block");
        pictures
            .cx
            .update_window(pictures.window, |_, window, cx| {
                let origin = window.find(("page", page)).bounds().origin;
                let at = origin + bounds.origin + point(bounds.size.width / 2., px(3.));
                window.pointer_move(at, None, cx);
            })
            .unwrap();
    }

    /// The controls of the page: the toolbar over an entry, the section's settings, a bullet
    /// rewritten for the open version, the dates, a contact, the tags of a skill group and its
    /// name, a language, a list's settings, a version that shows no section and the sections
    /// to add.
    /// How the contacts show, opened from the handle of the contact block.
    fn contacts_look_screen(pictures: &mut Pictures) {
        hover_block(pictures, &NodeId::contacts());
        pictures.click("block-handle-look");
        pictures.take("page-contacts-look");
        pictures.press("escape");
    }

    fn page_control_screens(pictures: &mut Pictures) {
        let editor = editor(pictures);
        let (entry, bullet, skill, phone, sections) = pictures.cx.update(|cx| {
            let session = editor.read(cx).session();
            let resume = session.resume();
            let entry = resume
                .sections
                .iter()
                .find_map(|section| match &section.body {
                    SectionBody::Entries(entries) => entries.first(),
                    _ => None,
                })
                .expect("an entry");
            let bullet = entry.bullets.first().expect("a bullet").id.clone();
            let entry = entry.id.clone();
            let skill = resume
                .sections
                .iter()
                .find(|section| section.kind == SectionKind::Skills)
                .and_then(|section| match &section.body {
                    SectionBody::SkillGroups(groups) => groups.first()?.skills.first(),
                    _ => None,
                })
                .map(|skill| skill.id.clone())
                .expect("a skill");
            let phone = resume
                .contacts
                .iter()
                .find(|contact| matches!(contact, Contact::Phone { .. }))
                .map(|contact| contact.id().clone())
                .expect("a phone number");
            (
                entry,
                bullet,
                skill,
                phone,
                editor.read(cx).outline().sections.len(),
            )
        });

        hover_block(pictures, &entry);
        pictures.take("page-block-toolbar");
        pictures.click("block-settings");
        pictures.take("page-section-settings");
        pictures.press("escape");

        contacts_look_screen(pictures);

        own_text_screen(pictures, bullet);

        click_value(pictures, &entry, ValueKind::Dates);
        pictures.take("page-dates");
        pictures.press("escape");

        click_value(pictures, &phone, ValueKind::Phone);
        pictures.take("page-contact");
        pictures
            .cx
            .update_window(pictures.window, |_, window, cx| {
                window.within("country").click("input", cx);
            })
            .unwrap();
        pictures.take("page-contact-countries");
        pictures
            .cx
            .update_window(pictures.window, |_, window, cx| window.input("rep", cx))
            .unwrap();
        pictures.take("page-contact-countries-search");
        pictures.press("escape");
        pictures.press("escape");

        let skills = pictures.cx.update(|cx| {
            let outline = editor.read(cx).outline();
            let session = editor.read(cx).session();
            let resume = session.resume();
            let id = resume
                .sections
                .iter()
                .find(|section| section.kind == SectionKind::Skills)
                .map(|section| section.id.clone());
            outline
                .sections
                .iter()
                .position(|section| Some(&section.id) == id.as_ref())
        });
        if let Some(place) = skills {
            pictures.press(&format!("secondary-shift-{}", place + 1));
        }
        click_text(
            pictures,
            &FieldRef::new(skill.clone(), FieldKind::Skill),
            0,
            1,
        );
        pictures.take("page-tags");
        pictures.press("escape");
        let group = pictures.cx.update(|cx| {
            let line = editor.read(cx).session().tag_line(&skill);
            line.map(|line| line.owner)
                .expect("the skill is in a group")
        });
        click_text(pictures, &FieldRef::new(group, FieldKind::GroupLabel), 0, 1);
        pictures.take("page-skill-group");
        pictures.press("escape");

        language_screen(pictures);
        list_settings_screen(pictures);
        empty_version_screens(pictures, sections);
    }

    /// The popover of a spoken language and its level.
    fn language_screen(pictures: &mut Pictures) {
        let editor = editor(pictures);
        let found = pictures.cx.update(|cx| {
            let outline = editor.read(cx).outline();
            let session = editor.read(cx).session();
            session
                .resume()
                .sections
                .iter()
                .find_map(|section| match &section.body {
                    SectionBody::Languages(items) => {
                        let place = outline
                            .sections
                            .iter()
                            .position(|row| row.id == section.id)?;
                        Some((place, items.first()?.id.clone()))
                    }
                    _ => None,
                })
        });
        let Some((place, item)) = found else {
            return;
        };
        pictures.press(&format!("secondary-shift-{}", place + 1));
        click_text(pictures, &FieldRef::new(item, FieldKind::Language), 0, 1);
        pictures.take("page-language");
        pictures.press("escape");
    }

    /// A bulleted list added from the page, and its settings that make it a text or a list in
    /// a row.
    fn list_settings_screen(pictures: &mut Pictures) {
        let editor = editor(pictures);
        let (first, list) = pictures.cx.update(|cx| {
            let editor = editor.read(cx);
            let first = editor.outline().sections.first().map(|row| row.id.clone());
            let list = editor
                .session()
                .addable_sections()
                .iter()
                .position(|kind| *kind == SectionKind::ItemList);
            (first, list)
        });
        let (Some(first), Some(list)) = (first, list) else {
            return;
        };
        pictures.press("secondary-shift-1");
        hover_block(pictures, &first);
        pictures.click("block-handle-add");
        pictures
            .cx
            .update_window(pictures.window, |_, window, cx| {
                window.click(("add-section", list), cx);
                window.input("Chess, hiking and rowing", cx);
            })
            .unwrap();
        pictures.press("escape");
        let added = pictures.cx.update(|cx| {
            let session = editor.read(cx).session();
            session
                .resume()
                .sections
                .iter()
                .find(|section| section.kind == SectionKind::ItemList)
                .map(|section| section.id.clone())
        });
        if let Some(added) = added {
            hover_block(pictures, &added);
            pictures.click("block-settings");
            pictures.take("page-list-settings");
            pictures.press("escape");
        }
        pictures.press("secondary-z");
        pictures.press("secondary-z");
    }

    /// A bullet rewritten for the open version while it is edited: its chip and its dot.
    fn own_text_screen(pictures: &mut Pictures, bullet: NodeId) {
        let bullet = FieldRef::new(bullet, FieldKind::Bullet);
        click_text(pictures, &bullet, 1, 1);
        pictures.press("secondary-shift-o");
        pictures.press("secondary-a");
        pictures
            .cx
            .update_window(pictures.window, |_, window, cx| {
                window.input("Rewritten for this version only.", cx);
            })
            .unwrap();
        pictures.take("page-own-text");
        pictures.press("escape");
        pictures.press("secondary-z");
    }

    /// The open version with each of its `sections` hidden, and the sections it offers to add.
    fn empty_version_screens(pictures: &mut Pictures, sections: usize) {
        let editor = editor(pictures);
        let mut hidden = 0;
        for index in 0..sections {
            let shown = pictures
                .cx
                .update(|cx| !editor.read(cx).outline().sections[index].hidden);
            if shown {
                pictures
                    .cx
                    .update_window(pictures.window, |_, window, cx| {
                        window.click(format!("section-eye-{index}"), cx);
                    })
                    .unwrap();
                hidden += 1;
            }
        }
        pictures
            .cx
            .update_window(pictures.window, |_, window, cx| {
                window.scroll("desk", ScrollDelta::Pixels(point(px(0.), px(5000.))), cx);
            })
            .unwrap();
        pictures.take("page-empty-version");
        pictures.click("empty-version-add");
        pictures.take("page-add-section");
        pictures.press("escape");
        for _ in 0..hidden {
            pictures.press("secondary-z");
        }
    }

    /// Text edited on the page: a caret in the name, a word selected in a bullet, the hint of an
    /// empty bullet, and a word an input method is composing.
    fn editing_screens(pictures: &mut Pictures) {
        let editor = editor(pictures);
        let name = FieldRef::new(NodeId::header(), FieldKind::Name);
        click_text(pictures, &name, 3, 1);
        pictures.take("editing-caret");

        let bullet = pictures.cx.update(|cx| {
            let session = editor.read(cx).session();
            let bullets =
                session
                    .resume()
                    .sections
                    .iter()
                    .find_map(|section| match &section.body {
                        SectionBody::Entries(entries) => {
                            entries.iter().find(|entry| !entry.bullets.is_empty())
                        }
                        _ => None,
                    });
            let bullet = &bullets.expect("an entry with bullets").bullets[0];
            let length = bullet
                .text
                .get(session.language())
                .unwrap_or_default()
                .len();
            (FieldRef::new(bullet.id.clone(), FieldKind::Bullet), length)
        });
        click_text(pictures, &bullet.0, 1, 2);
        pictures.take("editing-selection");

        click_text(pictures, &bullet.0, bullet.1, 1);
        pictures.press("enter");
        pictures.take("editing-empty-hint");
        pictures.press("escape");
        pictures.press("secondary-z");

        click_text(pictures, &name, 0, 1);
        pictures
            .cx
            .update_window(pictures.window, |_, window, cx| {
                let bounds = window.find("desk").bounds();
                let handler = ElementInputHandler::new(bounds, editor.clone());
                TestInput::new(handler, window).compose_text(None, "Dra. ", None, cx);
            })
            .unwrap();
        pictures.take("editing-composing");
        pictures
            .cx
            .update_window(pictures.window, |_, window, cx| {
                let bounds = window.find("desk").bounds();
                let handler = ElementInputHandler::new(bounds, editor.clone());
                let mut input = TestInput::new(handler, window);
                input.compose_text(None, "", None, cx);
                input.commit_text("", cx);
            })
            .unwrap();
        pictures.press("escape");
    }

    /// The open editor with the outline narrowed to icons, the palette, the Customize panel, the
    /// menus and the export's toast.
    fn editor_screens(pictures: &mut Pictures) {
        let window = pictures.window;
        let editor = editor(pictures);
        let panels = pictures.cx.update(|cx| editor.read(cx).panels().clone());
        pictures
            .cx
            .update_window(window, |_, window, cx| {
                panels.update(cx, |panels, cx| {
                    panels.resize_panel(0, px(100.), window, cx);
                });
            })
            .unwrap();
        pictures.take("editor-compact-outline");
        pictures
            .cx
            .update_window(window, |_, window, cx| {
                panels.update(cx, |panels, cx| {
                    panels.resize_panel(0, px(240.), window, cx);
                });
            })
            .unwrap();

        pictures.press("secondary-k");
        pictures.take("editor-palette");
        pictures.press("escape");

        pictures.click("customize");
        pictures.take("editor-customize");
        pictures.click("customize-back");

        pictures.right_click("section-1");
        pictures.take("editor-section-menu");
        pictures.press("escape");

        pictures
            .cx
            .update_window(window, |_, window, cx| {
                window.within("section-1").click("caret", cx);
            })
            .unwrap();
        pictures.take("editor-outline-entries");
        pictures
            .cx
            .update_window(window, |_, window, cx| {
                window.within("section-1").click("caret", cx);
            })
            .unwrap();

        pictures.click("more");
        pictures.take("editor-more-menu");
        pictures.press("escape");

        pictures.click("preview");
        pictures.take("editor-preview");
        pictures.press("escape");
        pictures.take("editor-after-preview");

        pictures.click("export");
        pictures.take("editor-export-toast");
    }

    /// The Design tab's Photo group without a photo, the popover a click on the photo opens,
    /// and the photo on the page with its group. The photo is removed again for the screens
    /// after.
    fn photo_screens(pictures: &mut Pictures) {
        let window = pictures.window;
        let editor = editor(pictures);
        pictures.take("editor-design-photo-none");
        let path = pictures.home.path().join("portrait.png");
        image::RgbImage::from_fn(300, 400, |x, y| {
            #[allow(clippy::cast_possible_truncation)]
            image::Rgb([(x * 255 / 300) as u8, (y * 255 / 400) as u8, 160])
        })
        .save(&path)
        .unwrap();
        pictures
            .cx
            .update_window(window, |_, window, cx| {
                editor.update(cx, |editor, cx| editor.read_photo(path, window, cx));
            })
            .unwrap();
        pictures.settle();
        let (page, at) = pictures
            .cx
            .update(|cx| editor.read(cx).photo_point())
            .expect("the page shows the photo");
        pictures
            .cx
            .update_window(window, |_, window, cx| {
                window.click_with_options(("page", page), ClickOptions::new().with_offset(at), cx);
            })
            .unwrap();
        pictures.take("editor-photo-menu");
        pictures.press("escape");
        pictures.take("editor-design-photo");
        pictures
            .cx
            .update_window(window, |_, window, cx| {
                window.dispatch_action(Box::new(rg_app::commands::RemovePhoto), cx);
            })
            .unwrap();
        pictures.settle();
    }

    /// The Content and Check tabs, the parser's view and a hint's place on the page.
    fn inspector_screens(pictures: &mut Pictures) {
        pictures
            .cx
            .update_window(pictures.window, |_, window, cx| {
                gpui_kit::component::WindowExt::clear_notifications(window, cx);
            })
            .unwrap();
        pictures.run("Open the Content tab");
        pictures.take("editor-content-tab");
        pictures.run("Match keywords of the job post");
        pictures
            .cx
            .update_window(pictures.window, |_, window, cx| {
                window.input(
                    "Analista de datos con SQL, Python, Tableau y Looker. Modelos de previsión, pruebas A/B y paneles para equipos de producto.",
                    cx,
                );
            })
            .unwrap();
        pictures.take("editor-content-match");

        pictures.click("screening");
        pictures.take("editor-check-tab");
        if pictures.shows("hint-open-0") {
            pictures.click("hint-open-0");
            pictures.take("editor-check-hint-open");
            pictures.press("escape");
        }
        pictures.click("parser-view");
        pictures.take("editor-parser-view");
        pictures.press("escape");
    }

    /// The version menu and dialogs, the languages and the history.
    fn version_screens(pictures: &mut Pictures) {
        pictures.press("secondary-shift-n");
        pictures.take("editor-new-version");
        pictures.press("escape");

        pictures.right_click("version-0");
        pictures.take("editor-version-menu");
        pictures
            .cx
            .update_window(pictures.window, |_, window, cx| {
                window.within("popup-menu").click(0usize, cx);
            })
            .unwrap();
        pictures.take("editor-version-settings");
        pictures.press("escape");

        pictures.click("language");
        pictures.take("editor-language-menu");
        pictures.press("escape");
        pictures.run("Edit languages");
        pictures.take("editor-languages");
        pictures.press("escape");

        pictures.press("secondary-s");
        pictures.run("Version history");
        pictures.take("editor-history");
        pictures.click("restore-state");
        pictures.take("editor-history-restore");
        pictures.press("escape");
        pictures.press("escape");
    }

    /// The archive with nothing in it, the Trash, a damaged resume and a search that finds
    /// nothing.
    fn library_screens(pictures: &mut Pictures) {
        let show = |pictures: &mut Pictures, filter| {
            let library = pictures
                .cx
                .update(|cx| pictures.shell.read(cx).library().clone());
            pictures
                .cx
                .update(|cx| library.update(cx, |library, cx| library.show(filter, cx)));
        };
        show(pictures, LibraryFilter::Archived);
        pictures.take("library-archived");
        show(pictures, LibraryFilter::All);

        let last = pictures.cx.update(|cx| {
            let library = pictures.shell.read(cx).library().read(cx);
            library.items().last().map(rg_session::LibraryItem::key)
        });
        let last = last.expect("the examples are in the library");
        pictures
            .cx
            .update_window(pictures.window, |_, window, cx| {
                window.click(format!("card-{last}"), cx);
                window.press(trash_keys(), cx);
                window.press("enter", cx);
            })
            .unwrap();
        pictures.take("library-trashed-toast");
        show(pictures, LibraryFilter::Trash);
        pictures.take("library-trash");
        pictures
            .cx
            .update_window(pictures.window, |_, window, cx| {
                window.click(("put-back", 0usize), cx);
            })
            .unwrap();
        pictures.settle();
        pictures.take("library-trash-empty");
        show(pictures, LibraryFilter::All);

        let file = pictures.cx.update(|cx| {
            let workspace = cx.global::<AppData>().workspace();
            let id = NodeId::parse(&last).unwrap();
            workspace.open_session(&id).unwrap().mark_state().unwrap();
            let item = workspace
                .library()
                .unwrap()
                .into_iter()
                .find(|item| item.key() == last)
                .unwrap();
            workspace.root().join(item.file().unwrap())
        });
        let intact = std::fs::read(&file).unwrap();
        std::fs::write(&file, "{ not a resume").unwrap();
        let library = pictures
            .cx
            .update(|cx| pictures.shell.read(cx).library().clone());
        pictures
            .cx
            .update(|cx| library.update(cx, rg_app::library::Library::reload));
        pictures
            .cx
            .update_window(pictures.window, |_, window, cx| {
                window.double_click(format!("card-{last}"), cx);
            })
            .unwrap();
        pictures.take("library-damaged-toast");
        pictures.click("toast-action");
        pictures.take("library-restore-saved-state");
        pictures.press("escape");

        let owner = pictures.cx.update(|cx| library.read(cx).focus_handle(cx));
        pictures
            .cx
            .update_window(pictures.window, |_, window, cx| {
                let copy = std::path::PathBuf::from(
                    "/Users/you/Library/Application Support/Resume Generator/.settings-damaged-20261210-0915.json",
                );
                rg_app::dialogs::tell_settings_reset(&owner, copy, window, cx);
            })
            .unwrap();
        pictures.take("settings-reset");
        pictures.press("escape");
        std::fs::write(&file, intact).unwrap();
        pictures
            .cx
            .update(|cx| library.update(cx, rg_app::library::Library::reload));
        pictures
            .cx
            .update_window(pictures.window, |_, window, cx| {
                window.within("search").click("input-state", cx);
                window.input("nobody", cx);
            })
            .unwrap();
        pictures.take("library-search-empty");
        pictures.click("clear-search");
    }

    /// The library while it moves, and the question when quitting meanwhile.
    fn moving_screens(pictures: &mut Pictures) {
        pictures.cx.update(|cx| {
            rg_app::backups::hold_on(rg_app::backups::StorageWork::Moving, cx);
        });
        pictures.settle();
        pictures.take("library-while-moving");
        pictures
            .cx
            .update_window(pictures.window, |_, window, cx| {
                window.dispatch_action(Box::new(rg_app::commands::Quit), cx);
            })
            .unwrap();
        pictures.take("quit-while-moving");
        pictures.press("escape");
        pictures.cx.update(rg_app::backups::release);
        pictures.settle();
    }

    /// The status bar and the question after the resume's file changed in another window.
    fn conflict_screens(pictures: &mut Pictures) {
        let editor = editor(pictures);
        let rename = |name: &str| rg_session::Intent::RenameResume {
            name: name.to_owned(),
        };
        let name = pictures.cx.update(|cx| {
            let id = editor.read(cx).id().clone();
            let name = editor.read(cx).session().resume().name.clone();
            let mut other = cx
                .global::<AppData>()
                .workspace()
                .open_session(&id)
                .unwrap();
            other.apply(rename("Elsewhere")).unwrap();
            other.apply(rename(&name)).unwrap();
            let now = other.now();
            other.save_now(now);
            editor.update(cx, |editor, _| {
                editor.session().apply(rename("Here")).unwrap();
            });
            name
        });
        pictures.settle();
        pictures.take("editor-changed-elsewhere");
        pictures.click("changed-elsewhere");
        pictures.take("editor-changed-elsewhere-question");
        pictures.click("keep-this-copy");
        pictures.cx.update(|cx| {
            editor.update(cx, |editor, _| {
                editor.session().apply(rename(&name)).unwrap();
            });
        });
        pictures.settle();
        could_not_save_screen(pictures, &editor);
    }

    /// The question when the resume could not be saved as it closes.
    #[cfg(unix)]
    fn could_not_save_screen(pictures: &mut Pictures, editor: &Entity<Editor>) {
        use std::os::unix::fs::PermissionsExt as _;

        let root = pictures
            .cx
            .update(|cx| cx.global::<AppData>().workspace().root().to_path_buf());
        let permissions = |mode| std::fs::Permissions::from_mode(mode);
        let rename = |name: String| rg_session::Intent::RenameResume { name };
        std::fs::set_permissions(&root, permissions(0o555)).unwrap();
        let name = pictures.cx.update(|cx| {
            editor.update(cx, |editor, _| {
                let name = editor.session().resume().name.clone();
                editor.session().apply(rename("Here".to_owned())).unwrap();
                name
            })
        });
        pictures.click("back");
        pictures.take("editor-could-not-save");
        pictures.press("escape");
        std::fs::set_permissions(&root, permissions(0o755)).unwrap();
        pictures.cx.update(|cx| {
            editor.update(cx, |editor, _| {
                editor.session().apply(rename(name)).unwrap()
            });
        });
        pictures.settle();
    }

    #[cfg(not(unix))]
    fn could_not_save_screen(_: &mut Pictures, _: &Entity<Editor>) {}

    /// The resume's rename, deleting a version, About and the quick preview.
    fn dialog_screens(pictures: &mut Pictures) {
        pictures.click("more");
        pictures.redraw();
        pictures
            .cx
            .update_window(pictures.window, |_, window, cx| {
                window.within("popup-menu").click(4usize, cx);
            })
            .unwrap();
        pictures.take("editor-rename-resume");
        pictures.press("escape");

        pictures.right_click("version-0");
        pictures.redraw();
        pictures
            .cx
            .update_window(pictures.window, |_, window, cx| {
                window.within("popup-menu").click(4usize, cx);
            })
            .unwrap();
        pictures.take("editor-delete-version");
        pictures.press("escape");

        pictures
            .cx
            .update_window(pictures.window, |_, window, cx| {
                rg_app::app_actions::about(window, cx);
            })
            .unwrap();
        pictures.take("about");
        pictures.press("escape");

        pictures.run("Preview the page");
        pictures.take("editor-preview");
        pictures.press("escape");
    }

    /// The interface in German on the German example, with its check.
    fn german_screen(pictures: &mut Pictures) {
        interface_language(pictures, "de");
        let shell = pictures.shell.clone();
        let german = pictures.cx.update(|cx| {
            let library = shell.read(cx).library().read(cx);
            library
                .items()
                .iter()
                .find(|item| item.name().contains("Backend"))
                .expect("the library has the German example")
                .key()
        });
        pictures
            .cx
            .update_window(pictures.window, |_, window, cx| {
                window.click(format!("card-{german}"), cx);
                window.press("enter", cx);
            })
            .unwrap();
        pictures.settle();
        pictures.click("screening");
        pictures.take("editor-german");
        // The longest inspector tab labels of all interface languages.
        interface_language(pictures, "ja");
        pictures.take("editor-japanese");
    }

    fn interface_language(pictures: &mut Pictures, tag: &str) {
        pictures.cx.update(|cx| {
            cx.global::<AppData>()
                .change_settings(|settings| settings.interface_language = Some(tag.to_owned()))
                .unwrap();
            rg_app::settings::apply_interface_language(cx);
        });
    }

    fn trash_keys() -> &'static str {
        if cfg!(target_os = "macos") {
            "cmd-backspace"
        } else {
            "ctrl-backspace"
        }
    }
}
