//! Pictures of the screens for review: `cargo test -p rg_app --test screens -- --ignored` writes
//! PNG files of the onboarding, the library, a card's menu, the dialogs, the editor, its palette,
//! menus and Customize panel to `target/screens/`. It needs GPUI's real offscreen renderer (Metal on macOS, WGPU on Linux).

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

    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{
        AnyWindowHandle, AppContext as _, Bounds, Entity, HeadlessAppContext, Task, WindowBounds,
        WindowOptions, point, px, size,
    };
    use rg_app::data::AppData;
    use rg_app::onboarding::Start;
    use rg_app::shell::{Screen, Shell};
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
        _home: tempfile::TempDir,
    }

    impl Pictures {
        /// Lets background work (thumbnails) finish and the window settle.
        fn settle(&mut self) {
            for _ in 0..20 {
                self.cx.run_until_parked();
                std::thread::sleep(Duration::from_millis(50));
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

        fn right_click(&mut self, id: &'static str) {
            self.cx
                .update_window(self.window, |_, window, cx| window.right_click(id, cx))
                .unwrap();
        }

        fn take(&mut self, name: &str) {
            self.settle();
            // With motion reduced, a dialog settles on the frame after the one that mounts it.
            self.cx
                .update_window(self.window, |_, window, cx| window.render_frame(cx))
                .unwrap();
            self.cx
                .update_window(self.window, |_, window, cx| window.render_frame(cx))
                .unwrap();
            let image = self
                .cx
                .capture_screenshot(self.window)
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
            _home: home,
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

        pictures
            .cx
            .update_window(window, |_, window, cx| {
                rg_app::agents::open_dialog(window, cx);
            })
            .unwrap();
        pictures.take("library-agents");
        pictures
            .cx
            .update_window(window, |_, window, cx| window.press("escape", cx))
            .unwrap();

        pictures
            .cx
            .update_window(window, |_, window, cx| {
                window.click(format!("card-{first}"), cx);
                window.press("enter", cx);
            })
            .unwrap();
        pictures.take("editor");
        editor_screens(&mut pictures);
    }

    /// The open editor with the outline narrowed to icons, the palette, the Customize panel, the
    /// menus and the export's toast.
    fn editor_screens(pictures: &mut Pictures) {
        let window = pictures.window;
        let shell = pictures.shell.clone();
        let editor = pictures.cx.update(|cx| match shell.read(cx).screen() {
            Screen::Editor(editor) => editor.clone(),
            _ => panic!("Return opens the selected card"),
        });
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

        pictures.click("more");
        pictures.take("editor-more-menu");
        pictures.press("escape");

        pictures.click("export");
        pictures.take("editor-export-toast");
    }

    fn trash_keys() -> &'static str {
        if cfg!(target_os = "macos") {
            "cmd-backspace"
        } else {
            "ctrl-backspace"
        }
    }
}
