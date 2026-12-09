//! Keeping a window above the windows of other apps, so it stays beside the browser or the form
//! the person fills in while they work there, also over an app in full screen.

use gpui_kit::Window;

/// Puts `window` above the windows of every app when `on`, back among them otherwise. Kept
/// windows stay when the app is in the background and show on every desktop, full-screen ones
/// included. Does nothing where the system has no such level or the window has no native
/// handle.
#[cfg(target_os = "macos")]
pub fn keep_on_top(window: &Window, on: bool) {
    use objc2_app_kit::{
        NSFloatingWindowLevel, NSNormalWindowLevel, NSView, NSWindowCollectionBehavior,
    };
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
    let Some(native) = view.window() else {
        return;
    };
    let everywhere = NSWindowCollectionBehavior::CanJoinAllSpaces
        | NSWindowCollectionBehavior::FullScreenAuxiliary;
    let behavior = native.collectionBehavior();
    if on {
        native.setLevel(NSFloatingWindowLevel);
        native.setHidesOnDeactivate(false);
        native.setCollectionBehavior(behavior | everywhere);
    } else {
        native.setLevel(NSNormalWindowLevel);
        native.setCollectionBehavior(behavior & !everywhere);
    }
}

/// Puts `window` above the windows of every app when `on`, back among them otherwise. Does
/// nothing where the system has no such level or the window has no native handle.
#[cfg(not(target_os = "macos"))]
pub fn keep_on_top(_window: &Window, _on: bool) {}
