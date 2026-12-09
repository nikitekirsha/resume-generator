//! Keeping a window above the windows of other apps, so it stays beside the browser while the
//! person works there.

use gpui_kit::Window;

/// Puts `window` above the windows of every app when `on`, back among them otherwise. Does
/// nothing where the system has no such level or the window has no native handle.
#[cfg(target_os = "macos")]
pub fn keep_on_top(window: &Window, on: bool) {
    use objc2_app_kit::{NSFloatingWindowLevel, NSNormalWindowLevel, NSView};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::AppKit(appkit) = handle.as_raw() else {
        return;
    };
    #[allow(unsafe_code)]
    // SAFETY: an AppKit window handle points at the window's content `NSView`, which lives as
    // long as the window borrowed for `handle`; this runs on the main thread, where GPUI calls
    // into its windows, and the reference does not outlive this function.
    let view: &NSView = unsafe { appkit.ns_view.cast::<NSView>().as_ref() };
    if let Some(native) = view.window() {
        native.setLevel(if on {
            NSFloatingWindowLevel
        } else {
            NSNormalWindowLevel
        });
    }
}

/// Puts `window` above the windows of every app when `on`, back among them otherwise. Does
/// nothing where the system has no such level or the window has no native handle.
#[cfg(not(target_os = "macos"))]
pub fn keep_on_top(_window: &Window, _on: bool) {}
