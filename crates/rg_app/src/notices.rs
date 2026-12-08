//! Toasts: a failure, and a file that was written.

use std::path::PathBuf;

use gpui_kit::component::Sizable as _;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::notification::Notification;
use gpui_kit::{App, Window};
use rg_i18n::{tr, trf};

/// "Show in Finder", in the file manager's name on each platform.
pub fn show_file_label() -> std::borrow::Cow<'static, str> {
    if cfg!(target_os = "macos") {
        tr("Show in Finder")
    } else if cfg!(target_os = "windows") {
        tr("Show in Explorer")
    } else {
        tr("Show in folder")
    }
}

/// Shows a failure as an error toast, its first letter capitalized.
pub fn show_failure(message: &str, window: &mut Window, cx: &mut App) {
    let mut chars = message.chars();
    let text = chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    });
    window.push_notification(Notification::error(text), cx);
}

/// Says that `file` was written, with a button that shows it in the file manager.
pub fn show_downloaded(file: PathBuf, window: &mut Window, cx: &mut App) {
    let name = file
        .file_name()
        .map_or_default(|name| name.to_string_lossy().into_owned());
    window.push_notification(
        Notification::success(trf("Downloaded: {file}", &[("file", &name)])).action(
            move |_, _, _| {
                let file = file.clone();
                Button::new("show-file")
                    .outline()
                    .small()
                    .label(show_file_label())
                    .on_click(move |_, _, cx| cx.reveal_path(&file))
            },
        ),
        cx,
    );
}
