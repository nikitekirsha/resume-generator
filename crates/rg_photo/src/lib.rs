//! The portrait of a resume.
//!
//! Every picture a person chooses, or a JSON copy brings, passes through [`normalize`] before
//! it is stored: a JPEG, PNG or WebP file is decoded within limits of size and pixels, turned
//! upright by its EXIF orientation, cropped to the centered square, scaled down to at most
//! [`MAX_SIDE`] pixels, laid on white where it is transparent and written as a JPEG without
//! metadata. The stored photo is therefore always a small square JPEG, named after its content
//! ([`rg_model::photo_file_name`]), so the PDF can embed it as it is.

use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageError, ImageFormat, ImageReader, Limits, RgbImage};
use rg_model::{Photo, PhotoType, photo_file_name};

/// The largest file accepted, in bytes.
pub const MAX_FILE_BYTES: usize = 40 * 1024 * 1024;
/// The most pixels a picture may have: a phone's 50 megapixels with room to spare.
pub const MAX_PIXELS: u64 = 80_000_000;
/// The widest and tallest picture accepted, in pixels.
const MAX_INPUT_SIDE: u32 = 20_000;
/// The side of the stored square at most, in pixels: 600 pixels over the about 1 inch a theme
/// gives the photo print sharply. Smaller pictures keep their size.
pub const MAX_SIDE: u32 = 600;
/// The JPEG quality of the stored photo.
const QUALITY: u8 = 85;

/// Why a picture cannot be the photo.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PhotoError {
    /// The file is larger than [`MAX_FILE_BYTES`].
    #[error("the picture is {bytes} bytes; at most {MAX_FILE_BYTES} are accepted")]
    FileTooLarge {
        /// Size of the file.
        bytes: usize,
    },
    /// The picture has more pixels than [`MAX_PIXELS`], or a side longer than 20000.
    #[error("the picture has too many pixels")]
    TooManyPixels,
    /// A HEIC or HEIF picture (the iPhone's own format), which is not read.
    #[error("HEIC pictures are not supported; use JPEG, PNG or WebP")]
    Heic,
    /// Not a JPEG, PNG or WebP file.
    #[error("only JPEG, PNG and WebP pictures are supported")]
    UnsupportedFormat,
    /// The file claims a supported format but cannot be decoded.
    #[error("the picture cannot be read: {0}")]
    Unreadable(String),
    /// Writing the JPEG failed.
    #[error("the photo could not be written: {0}")]
    Encode(String),
}

/// A picture ready to store: the JPEG bytes, the name to store them under, and their size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedPhoto {
    /// `photo-<first 8 hex digits of the hash of the bytes>.jpg`.
    pub file_name: String,
    /// The JPEG file.
    pub bytes: Vec<u8>,
    /// Width and height in pixels, at most [`MAX_SIDE`].
    pub side: u32,
}

impl NormalizedPhoto {
    /// The reference the resume's header keeps.
    pub fn reference(&self) -> Photo {
        Photo {
            file: self.file_name.clone(),
            media_type: PhotoType::Jpeg,
        }
    }
}

/// Turns the bytes of a picture into the stored photo; see the crate documentation.
pub fn normalize(bytes: &[u8]) -> Result<NormalizedPhoto, PhotoError> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(PhotoError::FileTooLarge { bytes: bytes.len() });
    }
    let format = accepted_format(bytes)?;
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_INPUT_SIDE);
    limits.max_image_height = Some(MAX_INPUT_SIDE);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(decode_error)?;
    let (width, height) = decoder.dimensions();
    if u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err(PhotoError::TooManyPixels);
    }
    // A missing or damaged EXIF block leaves the picture as it is stored.
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut picture = DynamicImage::from_decoder(decoder).map_err(decode_error)?;
    picture.apply_orientation(orientation);
    let square = centered_square(picture);
    let scaled = if square.width() > MAX_SIDE {
        square.resize_exact(MAX_SIDE, MAX_SIDE, FilterType::CatmullRom)
    } else {
        square
    };
    let rgb = on_white(&scaled);
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, QUALITY)
        .encode_image(&rgb)
        .map_err(|error| PhotoError::Encode(error.to_string()))?;
    Ok(NormalizedPhoto {
        file_name: file_name_of(&jpeg),
        side: rgb.width(),
        bytes: jpeg,
    })
}

/// The name a stored photo with these bytes has.
pub fn file_name_of(bytes: &[u8]) -> String {
    let hash = blake3::hash(bytes).to_hex();
    photo_file_name(&hash.as_str()[..8])
}

/// Whether `bytes` look like a stored photo: a JPEG file whose header reads, of a size within
/// the limits. The page, the thumbnails and the PDF use a photo file only when it does.
pub fn is_usable_jpeg(bytes: &[u8]) -> bool {
    if bytes.len() > MAX_FILE_BYTES || image::guess_format(bytes).ok() != Some(ImageFormat::Jpeg) {
        return false;
    }
    let reader = ImageReader::with_format(Cursor::new(bytes), ImageFormat::Jpeg);
    reader.into_decoder().is_ok_and(|decoder| {
        let (width, height) = decoder.dimensions();
        width > 0 && height > 0 && u64::from(width) * u64::from(height) <= MAX_PIXELS
    })
}

/// The format of a picture, when it is one that is read; HEIC is named, so the person learns
/// why their phone's picture is refused.
fn accepted_format(bytes: &[u8]) -> Result<ImageFormat, PhotoError> {
    if is_heif(bytes) {
        return Err(PhotoError::Heic);
    }
    match image::guess_format(bytes) {
        Ok(format @ (ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP)) => Ok(format),
        _ => Err(PhotoError::UnsupportedFormat),
    }
}

/// An ISO base media file (`ftyp` box) of a HEIF brand.
fn is_heif(bytes: &[u8]) -> bool {
    const BRANDS: [&[u8]; 8] = [
        b"heic", b"heix", b"hevc", b"hevx", b"heim", b"heis", b"mif1", b"msf1",
    ];
    bytes.get(4..8) == Some(b"ftyp".as_slice())
        && bytes
            .get(8..12)
            .is_some_and(|brand| BRANDS.contains(&brand))
}

fn decode_error(error: ImageError) -> PhotoError {
    match error {
        ImageError::Limits(_) => PhotoError::TooManyPixels,
        ImageError::Unsupported(_) => PhotoError::UnsupportedFormat,
        other => PhotoError::Unreadable(other.to_string()),
    }
}

/// The largest square around the picture's center.
fn centered_square(picture: DynamicImage) -> DynamicImage {
    let (width, height) = (picture.width(), picture.height());
    let side = width.min(height);
    if width == height {
        return picture;
    }
    picture.crop_imm((width - side) / 2, (height - side) / 2, side, side)
}

/// The picture without transparency: what shows through is white, as on the page.
fn on_white(picture: &DynamicImage) -> RgbImage {
    if !picture.color().has_alpha() {
        return picture.to_rgb8();
    }
    let rgba = picture.to_rgba8();
    let mut rgb = RgbImage::new(rgba.width(), rgba.height());
    for (from, to) in rgba.pixels().zip(rgb.pixels_mut()) {
        let alpha = u16::from(from.0[3]);
        for channel in 0..3 {
            let value = u16::from(from.0[channel]);
            // Rounded straight-alpha blend over white; the result is at most 255.
            let blended = (value * alpha + 255 * (255 - alpha) + 127) / 255;
            to.0[channel] = u8::try_from(blended).unwrap_or(u8::MAX);
        }
    }
    rgb
}

#[cfg(test)]
mod tests {
    use image::codecs::png::PngEncoder;
    use image::{ImageEncoder, Rgb, Rgba, RgbaImage};

    use super::*;

    fn jpeg_of(picture: &RgbImage) -> Vec<u8> {
        let mut out = Vec::new();
        JpegEncoder::new_with_quality(&mut out, 95)
            .encode_image(picture)
            .unwrap();
        out
    }

    fn png_of(picture: &RgbaImage) -> Vec<u8> {
        let mut out = Vec::new();
        PngEncoder::new(&mut out)
            .write_image(
                picture.as_raw(),
                picture.width(),
                picture.height(),
                image::ExtendedColorType::Rgba8,
            )
            .unwrap();
        out
    }

    /// A picture whose left half is red and right half blue.
    fn halves(width: u32, height: u32) -> RgbImage {
        RgbImage::from_fn(width, height, |x, _| {
            if x < width / 2 {
                Rgb([255, 0, 0])
            } else {
                Rgb([0, 0, 255])
            }
        })
    }

    /// A JPEG with an EXIF block that asks for `orientation` (1 to 8).
    fn with_orientation(jpeg: &[u8], orientation: u8) -> Vec<u8> {
        let mut exif = Vec::new();
        exif.extend_from_slice(&[0xFF, 0xE1, 0x00, 0x22]);
        exif.extend_from_slice(b"Exif\0\0");
        exif.extend_from_slice(b"MM\0\x2A\0\0\0\x08");
        exif.extend_from_slice(&[0x00, 0x01]);
        exif.extend_from_slice(&[0x01, 0x12, 0x00, 0x03, 0x00, 0x00, 0x00, 0x01]);
        exif.extend_from_slice(&[0x00, orientation, 0x00, 0x00]);
        exif.extend_from_slice(&[0x00, 0x00, 0x00, 0x00]);
        let mut out = jpeg[..2].to_vec();
        out.extend_from_slice(&exif);
        out.extend_from_slice(&jpeg[2..]);
        out
    }

    fn decoded(photo: &NormalizedPhoto) -> RgbImage {
        image::load_from_memory_with_format(&photo.bytes, ImageFormat::Jpeg)
            .unwrap()
            .to_rgb8()
    }

    fn is_red(pixel: Rgb<u8>) -> bool {
        pixel.0[0] > 200 && pixel.0[2] < 60
    }

    fn is_blue(pixel: Rgb<u8>) -> bool {
        pixel.0[2] > 200 && pixel.0[0] < 60
    }

    #[test]
    fn a_wide_picture_is_cropped_to_its_centered_square() {
        // 120 × 40: a red third, a green third, a blue third; the square is the green middle.
        let picture = RgbImage::from_fn(120, 40, |x, _| match x {
            0..40 => Rgb([255, 0, 0]),
            40..80 => Rgb([0, 255, 0]),
            _ => Rgb([0, 0, 255]),
        });
        let photo = normalize(&jpeg_of(&picture)).unwrap();
        let out = decoded(&photo);
        assert_eq!((out.width(), out.height(), photo.side), (40, 40, 40));
        for (x, y) in [(2, 2), (37, 2), (20, 37)] {
            let pixel = out.get_pixel(x, y);
            assert!(pixel.0[1] > 200 && pixel.0[0] < 60, "{x},{y}: {pixel:?}");
        }
    }

    #[test]
    fn the_exif_orientation_turns_the_picture_upright_before_the_crop() {
        // Stored 80 × 40 with red left and blue right; orientation 6 means "turn 90° clockwise
        // to show", so it shows 40 × 80 with red on top and blue below.
        let jpeg = with_orientation(&jpeg_of(&halves(80, 40)), 6);
        let out = decoded(&normalize(&jpeg).unwrap());
        assert_eq!((out.width(), out.height()), (40, 40));
        assert!(is_red(*out.get_pixel(20, 3)), "{:?}", out.get_pixel(20, 3));
        assert!(
            is_blue(*out.get_pixel(20, 36)),
            "{:?}",
            out.get_pixel(20, 36)
        );

        let plain = decoded(&normalize(&jpeg_of(&halves(80, 40))).unwrap());
        assert!(is_red(*plain.get_pixel(3, 20)) && is_blue(*plain.get_pixel(36, 20)));
    }

    #[test]
    fn a_large_picture_is_scaled_down_to_the_largest_side_and_a_small_one_is_kept() {
        let large = normalize(&jpeg_of(&halves(1500, 1000))).unwrap();
        assert_eq!(large.side, MAX_SIDE);
        assert_eq!(decoded(&large).dimensions(), (MAX_SIDE, MAX_SIDE));
        let small = normalize(&jpeg_of(&halves(64, 64))).unwrap();
        assert_eq!(decoded(&small).dimensions(), (64, 64));
    }

    #[test]
    fn transparency_is_laid_on_white_and_the_result_is_a_jpeg_named_after_its_bytes() {
        let picture = RgbaImage::from_fn(30, 30, |x, _| {
            if x < 15 {
                Rgba([0, 0, 0, 0])
            } else {
                Rgba([0, 0, 255, 255])
            }
        });
        let photo = normalize(&png_of(&picture)).unwrap();
        assert_eq!(
            image::guess_format(&photo.bytes).unwrap(),
            ImageFormat::Jpeg
        );
        assert_eq!(photo.file_name, file_name_of(&photo.bytes));
        assert!(rg_model::is_photo_file_name(&photo.file_name));
        assert_eq!(photo.reference().media_type, PhotoType::Jpeg);
        let out = decoded(&photo);
        let white = out.get_pixel(3, 15);
        assert!(white.0.iter().all(|c| *c > 240), "{white:?}");
        assert!(is_blue(*out.get_pixel(26, 15)));
    }

    #[test]
    fn a_webp_picture_is_accepted() {
        let picture = RgbaImage::from_pixel(20, 10, Rgba([255, 0, 0, 255]));
        let mut webp = Vec::new();
        image::codecs::webp::WebPEncoder::new_lossless(&mut webp)
            .write_image(picture.as_raw(), 20, 10, image::ExtendedColorType::Rgba8)
            .unwrap();
        assert_eq!(normalize(&webp).unwrap().side, 10);
    }

    #[test]
    fn the_stored_photo_has_no_metadata() {
        let jpeg = with_orientation(&jpeg_of(&halves(80, 40)), 6);
        let photo = normalize(&jpeg).unwrap();
        assert!(!photo.bytes.windows(4).any(|w| w == b"Exif"));
        assert!(is_usable_jpeg(&photo.bytes));
    }

    #[test]
    fn garbage_heic_and_other_formats_are_refused_with_their_reason() {
        assert_eq!(
            normalize(b"not a picture"),
            Err(PhotoError::UnsupportedFormat)
        );
        assert_eq!(normalize(&[]), Err(PhotoError::UnsupportedFormat));
        let mut heic = vec![0, 0, 0, 24];
        heic.extend_from_slice(b"ftypheic\0\0\0\0mif1heic");
        assert_eq!(normalize(&heic), Err(PhotoError::Heic));
        let gif = b"GIF89a\x01\x00\x01\x00\x00\x00\x00;";
        assert_eq!(normalize(gif), Err(PhotoError::UnsupportedFormat));
        let mut cut = jpeg_of(&halves(40, 40));
        cut.truncate(cut.len() / 3);
        assert!(matches!(normalize(&cut), Err(PhotoError::Unreadable(_))));
        assert!(!is_usable_jpeg(b"not a picture"));
    }

    #[test]
    fn a_file_or_a_picture_beyond_the_limits_is_refused_before_it_is_decoded() {
        let huge = vec![0; MAX_FILE_BYTES + 1];
        assert_eq!(
            normalize(&huge),
            Err(PhotoError::FileTooLarge {
                bytes: MAX_FILE_BYTES + 1
            })
        );
        // A PNG header that claims 30000 × 30000 pixels, with no pixels behind it.
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        png.extend_from_slice(&30_000_u32.to_be_bytes());
        png.extend_from_slice(&30_000_u32.to_be_bytes());
        png.extend_from_slice(&[8, 6, 0, 0, 0]);
        let crc = png_crc(&png[12..]);
        png.extend_from_slice(&crc.to_be_bytes());
        assert_eq!(normalize(&png), Err(PhotoError::TooManyPixels));
    }

    /// The CRC-32 a PNG chunk ends with.
    fn png_crc(bytes: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFF_u32;
        for byte in bytes {
            crc ^= u32::from(*byte);
            for _ in 0..8 {
                crc = if crc & 1 == 1 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    }
}
