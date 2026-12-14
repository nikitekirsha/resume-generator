//! The photo from the editor: a picture chosen in the system's file dialog or dropped on the
//! page, removing it, showing it in the open version, and the way to its controls.

use std::path::{Path, PathBuf};

use gpui_kit::{AppContext as _, Context, PathPromptOptions, Pixels, Point, Window, point, px};
use rg_scene::Item;
use rg_session::{ChosenPhoto, PHOTO_EXTENSIONS};

use super::zoom::PIXELS_PER_POINT;
use super::{Editor, InspectorTab};
use crate::commands;

impl Editor {
    /// Asks for a picture and makes it the photo.
    pub(super) fn choose_photo_file(window: &mut Window, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |editor, cx| {
            let Ok(Ok(Some(paths))) = chosen.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            editor
                .update_in(cx, |editor, window, cx| editor.read_photo(path, window, cx))
                .ok();
        })
        .detach();
    }

    /// Reads the picture at `path` off the window's thread and makes it the photo, or says why
    /// it cannot be.
    pub fn read_photo(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let reading = cx.background_spawn(async move { ChosenPhoto::read(&path) });
        cx.spawn_in(window, async move |editor, cx| {
            let chosen = reading.await;
            editor
                .update_in(cx, |editor, window, cx| {
                    let set = chosen.and_then(|photo| editor.session().set_chosen_photo(photo));
                    editor.after(set, window, cx);
                })
                .ok();
        })
        .detach();
    }

    /// A picture among `paths` dropped at `at` (in the window) onto a page becomes the photo.
    /// Whether the drop was taken; other files and drops elsewhere are left to the window.
    pub fn drop_photo(
        &mut self,
        paths: &[PathBuf],
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let picture = paths.iter().find(|path| is_picture(path));
        let Some(path) = picture.filter(|_| self.desk.on_page(at).is_some()) else {
            return false;
        };
        self.read_photo(path.clone(), window, cx);
        true
    }

    /// Where the photo shows: its page and its middle, in pixels from the page's corner at the
    /// zoom it shows at.
    pub fn photo_point(&self) -> Option<(usize, Point<Pixels>)> {
        let pixels = self.scale() * PIXELS_PER_POINT;
        self.pages.iter().enumerate().find_map(|(page, shown)| {
            shown.items.iter().find_map(|item| match item {
                Item::Image(image) => {
                    let rect = image.rect;
                    let middle = point(
                        px((rect.x + rect.width / 2.) * pixels),
                        px((rect.y + rect.height / 2.) * pixels),
                    );
                    Some((page, middle))
                }
                _ => None,
            })
        })
    }

    /// Takes the photo off the resume.
    pub(super) fn remove_photo_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let removed = self.session().remove_photo();
        self.after(removed, window, cx);
    }

    /// Shows or hides the photo in the open version.
    pub(super) fn show_photo(
        &mut self,
        visible: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let set = self.session().set_photo_visible(visible);
        self.after(set, window, cx);
    }

    /// Shows the Design tab with the photo's controls in view.
    pub(super) fn reveal_photo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.stop_editing(window, cx);
        self.controls.reveal_photo();
        self.show_tab(InspectorTab::Design, cx);
    }

    pub(super) fn remove_photo(
        &mut self,
        _: &commands::RemovePhoto,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.remove_photo_now(window, cx);
    }
}

/// Whether the file at `path` is named like a picture the photo can be made from.
fn is_picture(path: &Path) -> bool {
    path.extension().is_some_and(|extension| {
        PHOTO_EXTENSIONS.contains(&extension.to_string_lossy().to_lowercase().as_str())
    })
}
