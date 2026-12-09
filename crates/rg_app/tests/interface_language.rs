//! The interface language, changed while the window is open. It runs on its own because the
//! language is the whole process's.

use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{AppContext as _, TestAppContext, base::Root, px, size};
use rg_app::data::AppData;
use rg_app::shell::Shell;
use rg_store::{AppFolders, Build, Environment};

fn folders(home: &tempfile::TempDir) -> AppFolders {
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

#[gpui_kit::test]
fn choosing_another_interface_language_relabels_the_open_window(cx: &mut TestAppContext) {
    let home = tempfile::tempdir().unwrap();
    let data = AppData::open(&folders(&home), "en-US".to_owned()).unwrap();
    cx.update(|cx| {
        rg_app::init(data, cx);
        cx.set_reduce_motion(true);
    });
    let window = cx.open_window(size(px(1440.), px(900.)), |window, cx| {
        let view = cx.new(|cx| Shell::new(window, cx));
        Root::new(view, window, cx)
    });
    let settle = |cx: &mut TestAppContext| {
        cx.run_until_parked();
        cx.update_window(window.into(), |_, window, cx| window.render_frame(cx))
            .unwrap();
    };
    settle(cx);
    cx.update_window(window.into(), |_, window, cx| window.click("skip", cx))
        .unwrap();
    settle(cx);
    let labelled = |cx: &mut TestAppContext, label: &str| {
        cx.update_window(window.into(), |_, window, _| {
            window.try_find_by_label(label).is_some()
        })
        .unwrap()
    };
    assert!(labelled(cx, "Settings"));

    cx.update(|cx| {
        cx.global::<AppData>()
            .change_settings(|settings| settings.interface_language = Some("de".to_owned()))
            .unwrap();
        rg_app::settings::apply_interface_language(cx);
    });
    settle(cx);

    assert!(labelled(cx, "Einstellungen"), "the sidebar speaks German");
    assert!(!labelled(cx, "Settings"));
    rg_i18n::set_language("en");
}
