//! Pictures of the page, decoded once and kept for the frames that follow.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use gpui_kit::{App, RenderImage, Window};
use rg_scene::Images;

/// Decoded pictures kept at most; more empties the cache. A page shows one portrait, so a few
/// windows with a few resumes stay within it.
const KEPT: usize = 16;

/// Decoded pictures by key, and the ones let go that the windows still hold.
#[derive(Default)]
struct Decoded {
    /// `None` for bytes that cannot be decoded. Keys name content (a photo file is named after
    /// its bytes), so an entry never goes stale.
    pictures: HashMap<String, Option<Arc<RenderImage>>>,
    /// Pictures emptied out of the cache whose textures the windows are still to free.
    let_go: Vec<Arc<RenderImage>>,
}

fn decoded() -> &'static Mutex<Decoded> {
    static DECODED: OnceLock<Mutex<Decoded>> = OnceLock::new();
    DECODED.get_or_init(|| Mutex::new(Decoded::default()))
}

/// The picture named `key`, decoded the first time a page shows it. A key whose bytes `images`
/// lacks paints nothing for now and is asked again next time, when the bytes may have come.
pub(crate) fn render_image(images: &Images, key: &str) -> Option<Arc<RenderImage>> {
    let mut cache = decoded().lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(found) = cache.pictures.get(key) {
        return found.clone();
    }
    let bytes = images.jpeg(key)?;
    let image = decode(bytes);
    if cache.pictures.len() >= KEPT {
        let emptied: Vec<_> = cache
            .pictures
            .drain()
            .filter_map(|(_, image)| image)
            .collect();
        cache.let_go.extend(emptied);
    }
    cache.pictures.insert(key.to_owned(), image.clone());
    image
}

/// Frees the windows' textures of the pictures the cache let go: the window atlas keeps a
/// texture for every picture it painted until it is told to drop it.
pub(crate) fn free_let_go(window: &mut Window, cx: &mut App) {
    let let_go = {
        let mut cache = decoded().lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut cache.let_go)
    };
    for image in let_go {
        cx.drop_image(image, Some(window));
    }
}

/// A JPEG as the window's image: one frame of pixels in the BGRA order it paints.
fn decode(jpeg: &[u8]) -> Option<Arc<RenderImage>> {
    let mut pixels = image::load_from_memory_with_format(jpeg, image::ImageFormat::Jpeg)
        .ok()?
        .to_rgba8();
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new([image::Frame::new(pixels)])))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn red_jpeg() -> Vec<u8> {
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new(&mut jpeg)
            .encode_image(&image::RgbImage::from_pixel(4, 4, image::Rgb([255, 0, 0])))
            .unwrap();
        jpeg
    }

    #[test]
    fn a_picture_is_decoded_once_and_a_broken_one_is_remembered_as_missing() {
        let mut images = Images::new();
        images.insert_jpeg("photo-aaaaaaa1.jpg", red_jpeg());
        images.insert_jpeg("photo-aaaaaaa2.jpg", b"broken".to_vec());
        let first = render_image(&images, "photo-aaaaaaa1.jpg").unwrap();
        let again = render_image(&images, "photo-aaaaaaa1.jpg").unwrap();
        assert!(Arc::ptr_eq(&first, &again));
        let pixel = first.as_bytes(0).unwrap();
        assert!(
            pixel[2] > 200 && pixel[0] < 60,
            "red is in the third byte: {pixel:?}"
        );
        assert!(render_image(&images, "photo-aaaaaaa2.jpg").is_none());
        images.insert_jpeg("photo-aaaaaaa2.jpg", red_jpeg());
        assert!(
            render_image(&images, "photo-aaaaaaa2.jpg").is_none(),
            "bytes that could not be decoded stay missing"
        );
    }

    #[test]
    fn a_picture_painted_before_its_bytes_came_shows_once_they_are_there() {
        let key = "photo-bbbbbbb1.jpg";
        assert!(render_image(&Images::new(), key).is_none());
        let mut images = Images::new();
        images.insert_jpeg(key, red_jpeg());
        assert!(render_image(&images, key).is_some());
    }
}
