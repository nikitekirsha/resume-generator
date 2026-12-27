//! The pictures of the first pages on the cards, painted away from the window's thread.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use gpui_kit::{AppContext as _, Context, Image, ImageFormat};
use rg_session::LibraryItem;

use super::{Library, THUMBNAIL_WIDTH};
use crate::data::AppData;

/// Pixels per point of the thumbnails: sharp on a display with twice the pixels.
const PIXEL_DENSITY: f32 = 2.;

/// The thumbnails painted so far, by resume and the time it was saved.
#[derive(Default)]
pub struct Thumbnails {
    painted: HashMap<String, Arc<Image>>,
    painting: HashSet<String>,
}

impl Thumbnails {
    /// The thumbnail of `item`, once it is painted.
    pub fn get(&self, item: &LibraryItem) -> Option<Arc<Image>> {
        self.painted.get(&key(item)?).cloned()
    }

    /// Starts painting the thumbnails the cards lack.
    pub fn request(&mut self, items: &[LibraryItem], cx: &mut Context<Library>) {
        for item in items {
            let (Some(key), LibraryItem::Resume(resume)) = (key(item), item) else {
                continue;
            };
            if self.painted.contains_key(&key) || !self.painting.insert(key.clone()) {
                continue;
            }
            let workspace = cx.global::<AppData>().workspace().clone();
            let id = resume.id.clone();
            // The width is a whole number of pixels.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let width = (THUMBNAIL_WIDTH * PIXEL_DENSITY) as u32;
            let painting = cx.background_spawn(async move { workspace.thumbnail(&id, width) });
            cx.spawn(async move |library, cx| {
                let png = painting.await;
                library
                    .update(cx, |library, cx| {
                        library.thumbnails.painting.remove(&key);
                        // A resume whose page cannot be painted keeps the empty sheet.
                        if let Ok(png) = png {
                            library
                                .thumbnails
                                .painted
                                .insert(key, Arc::new(Image::from_bytes(ImageFormat::Png, png)));
                            cx.notify();
                        }
                    })
                    .ok();
            })
            .detach();
        }
    }
}

/// A resume's thumbnail changes when it is saved.
fn key(item: &LibraryItem) -> Option<String> {
    match item {
        LibraryItem::Resume(resume) => Some(format!("{}@{}", resume.id, resume.modified)),
        LibraryItem::Damaged { .. } => None,
    }
}
