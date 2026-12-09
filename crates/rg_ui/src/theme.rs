//! The application's one theme.

use gpui_kit::component::{Theme, ThemeMode, ThemeRegistry};
use gpui_kit::{Anchor, App, px};

/// The theme's font size in pixels; with it `text_sm` is 13, `text_xs` 11 and `text_base` 15.
pub const FONT_SIZE: f32 = 15.;

/// How far toasts sit from the window's bottom edge: a status bar's height plus a gap.
const TOAST_BOTTOM: f32 = 48.;
/// How wide toasts are: room for a file name beside a button such as "Show in Finder".
const TOAST_WIDTH: f32 = 460.;

const THEME_FILE: &str = include_str!("../assets/theme.json");
const THEME_NAME: &str = "Resume Generator Dark";

/// Sets up the kit and switches it to the dark theme the whole interface uses.
pub fn init(cx: &mut App) {
    gpui_kit::init(cx);
    // The theme file is part of this crate and a test reads it, so it always loads.
    let _ = ThemeRegistry::global_mut(cx).load_themes_from_str(THEME_FILE);
    let theme = ThemeRegistry::global(cx).themes().get(THEME_NAME).cloned();
    Theme::update(cx, |kit| {
        if let Some(theme) = theme {
            kit.dark_theme = theme;
        }
    });
    Theme::change(ThemeMode::Dark, None, cx);
    Theme::update(cx, |kit| {
        kit.font_size = px(FONT_SIZE);
        // Toasts rise from the bottom, above a status bar, so they never cover the title bar.
        kit.notification.placement = Anchor::BottomCenter;
        kit.notification.margins.bottom = px(TOAST_BOTTOM);
        kit.notification.width = px(TOAST_WIDTH);
    });
}

#[cfg(test)]
mod tests {
    use gpui_kit::component::ThemeRegistry;

    use super::*;

    #[gpui_kit::test]
    fn the_dark_theme_is_active_after_init(cx: &mut gpui_kit::TestAppContext) {
        cx.update(|cx| {
            init(cx);
            assert!(ThemeRegistry::global(cx).themes().contains_key(THEME_NAME));
            let kit = Theme::global(cx);
            assert!(kit.mode.is_dark());
            assert_eq!(kit.font_size, px(FONT_SIZE));
        });
    }
}
