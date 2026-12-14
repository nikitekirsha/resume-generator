//! Pictures of the page, decoded once and kept for the frames that follow.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use gpui_kit::RenderImage;
use rg_scene::Images;

/// Decoded pictures kept at most; more empties the cache. A page shows one portrait, so a few
/// windows with a few resumes stay within it.
const KEPT: usize = 16;

/// Decoded pictures by key; `None` for one that cannot be decoded. Keys name content (a photo
/// file is named after its bytes), so an entry never goes stale.
type Decoded = HashMap<String, Option<Arc<RenderImage>>>;

fn decoded() -> &'static Mutex<Decoded> {
    static DECODED: OnceLock<Mutex<Decoded>> = OnceLock::new();
    DECODED.get_or_init(|| Mutex::new(HashMap::new()))
}

/// The picture named `key`, decoded the first time a page shows it.
pub(crate) fn render_image(images: &Images, key: &str) -> Option<Arc<RenderImage>> {
    let mut cache = decoded().lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(found) = cache.get(key) {
        return found.clone();
    }
    let image = images.jpeg(key).and_then(decode);
    if cache.len() >= KEPT {
        cache.clear();
    }
    cache.insert(key.to_owned(), image.clone());
    image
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

    #[test]
    fn a_picture_is_decoded_once_and_a_broken_one_is_remembered_as_missing() {
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new(&mut jpeg)
            .encode_image(&image::RgbImage::from_pixel(4, 4, image::Rgb([255, 0, 0])))
            .unwrap();
        let mut images = Images::new();
        images.insert_jpeg("photo-aaaaaaa1.jpg", jpeg);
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
        assert!(render_image(&images, "photo-aaaaaaa3.jpg").is_none());
    }
}
