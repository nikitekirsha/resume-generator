//! A software rasterizer for scene pages.
//!
//! It paints the same display list the screen painter and the PDF writer consume, with glyph
//! outlines from `rg_fonts` and `tiny-skia`, and pictures decoded from the [`Images`] that come
//! with the page, each once per picture painted. It serves library thumbnails and the page
//! pictures agents ask for; the application paints pages with its own painter.

use std::collections::HashMap;

use rg_fonts::{FontId, GlyphId, PathCommand, outline, units_per_em};
use rg_scene::{
    Color, EllipseItem, ImageItem, Images, Item, LineItem, Page, Rect, RectItem, Stroke, TextRun,
};
use tiny_skia::{
    FillRule, FilterQuality, IntSize, LineCap, Paint, Path, PathBuilder, Pattern, Pixmap,
    PixmapMut, SpreadMode, Stroke as SkiaStroke, StrokeDash, Transform,
};

/// Why a page could not be painted.
#[derive(Debug, thiserror::Error)]
pub enum RasterError {
    /// The picture would have more pixels than memory can address.
    #[error("a picture of {width} by {height} pixels is too large")]
    TooLarge {
        /// Width in pixels.
        width: u32,
        /// Height in pixels.
        height: u32,
    },
    /// The picture could not be written as a PNG.
    #[error("the picture could not be written as a PNG: {0}")]
    Png(String),
}

/// Paints `page` at `scale` pixels per point (4/3 gives 96 dpi pixels) on a white
/// sheet, with the pictures its image items name from `images`. A page too small to hold one
/// pixel is painted as one pixel. A picture that is missing or cannot be decoded is left out.
pub fn render_page(page: &Page, images: &Images, scale: f32) -> Result<Pixmap, RasterError> {
    let width = pixels(page.size.width * scale);
    let height = pixels(page.size.height * scale);
    let mut pixmap = Pixmap::new(width, height).ok_or(RasterError::TooLarge { width, height })?;
    pixmap.fill(tiny_skia::Color::WHITE);
    let mut painter = Painter {
        pixmap: pixmap.as_mut(),
        scale,
        outlines: HashMap::new(),
        images,
        decoded: HashMap::new(),
    };
    for item in &page.items {
        painter.paint(item);
    }
    Ok(pixmap)
}

/// The page as a PNG file.
pub fn render_png(page: &Page, images: &Images, scale: f32) -> Result<Vec<u8>, RasterError> {
    render_page(page, images, scale)?
        .encode_png()
        .map_err(|error| RasterError::Png(error.to_string()))
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the value is rounded up and clamped to at least one pixel"
)]
fn pixels(value: f32) -> u32 {
    value.ceil().max(1.0) as u32
}

struct Painter<'a> {
    pixmap: PixmapMut<'a>,
    scale: f32,
    outlines: HashMap<(FontId, GlyphId), Vec<PathCommand>>,
    images: &'a Images,
    /// Pictures decoded for this page by key; `None` for one that cannot be.
    decoded: HashMap<String, Option<Pixmap>>,
}

impl Painter<'_> {
    fn paint(&mut self, item: &Item) {
        match item {
            Item::Text(run) => self.text(run),
            Item::Rect(rect) => self.rect(rect),
            Item::Line(line) => self.line(line),
            Item::Ellipse(ellipse) => self.ellipse(ellipse),
            Item::Link(_) => {}
            Item::Image(image) => self.image(image),
        }
    }

    /// The picture scaled to fill the item's rectangle, inside its rounded corners.
    fn image(&mut self, item: &ImageItem) {
        let images = self.images;
        let picture = self
            .decoded
            .entry(item.image.clone())
            .or_insert_with(|| images.jpeg(&item.image).and_then(decode));
        let Some(picture) = picture.as_ref() else {
            return;
        };
        let Some(path) = rounded_rect(item.rect, item.radius, self.scale) else {
            return;
        };
        #[allow(clippy::cast_precision_loss)] // pictures are at most a few thousand pixels wide
        let (width, height) = (picture.width() as f32, picture.height() as f32);
        let transform = Transform::from_row(
            item.rect.width * self.scale / width,
            0.0,
            0.0,
            item.rect.height * self.scale / height,
            item.rect.x * self.scale,
            item.rect.y * self.scale,
        );
        let paint = Paint {
            anti_alias: true,
            shader: Pattern::new(
                picture.as_ref(),
                SpreadMode::Pad,
                FilterQuality::Bicubic,
                1.0,
                transform,
            ),
            ..Paint::default()
        };
        self.pixmap.fill_path(
            &path,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }

    fn text(&mut self, run: &TextRun) {
        let units = f32::from(units_per_em(run.font));
        if units == 0.0 {
            return;
        }
        let factor = run.size / units;
        let paint = paint(run.color);
        for glyph in &run.glyphs {
            let commands = self
                .outlines
                .entry((run.font, GlyphId::from(glyph.id)))
                .or_insert_with(|| outline(run.font, GlyphId::from(glyph.id)));
            let mut builder = PathBuilder::new();
            let to_pixels = |x: f32, y: f32| {
                (
                    (glyph.x + x * factor) * self.scale,
                    (run.origin.y + glyph.dy - y * factor) * self.scale,
                )
            };
            for command in commands.iter() {
                match *command {
                    PathCommand::MoveTo(x, y) => {
                        let (x, y) = to_pixels(x, y);
                        builder.move_to(x, y);
                    }
                    PathCommand::LineTo(x, y) => {
                        let (x, y) = to_pixels(x, y);
                        builder.line_to(x, y);
                    }
                    PathCommand::QuadTo(cx, cy, x, y) => {
                        let (cx, cy) = to_pixels(cx, cy);
                        let (x, y) = to_pixels(x, y);
                        builder.quad_to(cx, cy, x, y);
                    }
                    PathCommand::CubicTo(c1x, c1y, c2x, c2y, x, y) => {
                        let (c1x, c1y) = to_pixels(c1x, c1y);
                        let (c2x, c2y) = to_pixels(c2x, c2y);
                        let (x, y) = to_pixels(x, y);
                        builder.cubic_to(c1x, c1y, c2x, c2y, x, y);
                    }
                    PathCommand::Close => builder.close(),
                }
            }
            if let Some(path) = builder.finish() {
                self.pixmap.fill_path(
                    &path,
                    &paint,
                    FillRule::Winding,
                    Transform::identity(),
                    None,
                );
            }
        }
    }

    fn rect(&mut self, item: &RectItem) {
        let Some(path) = rounded_rect(item.rect, item.radius, self.scale) else {
            return;
        };
        if let Some(fill) = item.fill {
            self.fill(&path, fill);
        }
        if let Some(stroke) = item.stroke {
            // The outline is drawn inside the rectangle: inset by half its width.
            let inset = stroke.width / 2.0;
            let inner = Rect::new(
                item.rect.x + inset,
                item.rect.y + inset,
                (item.rect.width - stroke.width).max(0.0),
                (item.rect.height - stroke.width).max(0.0),
            );
            if let Some(path) = rounded_rect(inner, (item.radius - inset).max(0.0), self.scale) {
                self.stroke(&path, stroke);
            }
        }
    }

    fn line(&mut self, item: &LineItem) {
        let mut builder = PathBuilder::new();
        builder.move_to(item.from.x * self.scale, item.from.y * self.scale);
        builder.line_to(item.to.x * self.scale, item.to.y * self.scale);
        if let Some(path) = builder.finish() {
            self.stroke(&path, item.stroke);
        }
    }

    fn ellipse(&mut self, item: &EllipseItem) {
        let rect = item.rect;
        let Some(bounds) = tiny_skia::Rect::from_xywh(
            rect.x * self.scale,
            rect.y * self.scale,
            rect.width * self.scale,
            rect.height * self.scale,
        ) else {
            return;
        };
        let Some(path) = PathBuilder::from_oval(bounds) else {
            return;
        };
        if let Some(fill) = item.fill {
            self.fill(&path, fill);
        }
        if let Some(stroke) = item.stroke {
            self.stroke(&path, stroke);
        }
    }

    fn fill(&mut self, path: &Path, color: Color) {
        self.pixmap.fill_path(
            path,
            &paint(color),
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }

    fn stroke(&mut self, path: &Path, stroke: Stroke) {
        let style = SkiaStroke {
            width: stroke.width * self.scale,
            line_cap: LineCap::Butt,
            dash: stroke.dash.and_then(|[on, off]| {
                StrokeDash::new(vec![on * self.scale, off * self.scale], 0.0)
            }),
            ..SkiaStroke::default()
        };
        self.pixmap.stroke_path(
            path,
            &paint(stroke.color),
            &style,
            Transform::identity(),
            None,
        );
    }
}

/// A JPEG as a picture to paint, opaque.
fn decode(jpeg: &[u8]) -> Option<Pixmap> {
    let rgba = image::load_from_memory_with_format(jpeg, image::ImageFormat::Jpeg)
        .ok()?
        .to_rgba8();
    let size = IntSize::from_wh(rgba.width(), rgba.height())?;
    Pixmap::from_vec(rgba.into_raw(), size)
}

fn paint(color: Color) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(color.r, color.g, color.b, color.a);
    paint.anti_alias = true;
    paint
}

/// Control-point distance of a cubic curve that approximates a quarter circle, in radii.
const ARC_CONTROL: f32 = 0.552_285;

/// A rectangle with corners of `radius` (limited to half the shorter side), in pixels.
fn rounded_rect(rect: Rect, radius: f32, scale: f32) -> Option<Path> {
    let left = rect.x * scale;
    let top = rect.y * scale;
    let right = left + rect.width * scale;
    let bottom = top + rect.height * scale;
    let bounds = tiny_skia::Rect::from_ltrb(left, top, right, bottom)?;
    let corner = (radius * scale)
        .min((right - left) / 2.0)
        .min((bottom - top) / 2.0)
        .max(0.0);
    if corner <= 0.0 {
        return Some(PathBuilder::from_rect(bounds));
    }
    let handle = corner * (1.0 - ARC_CONTROL);
    let mut path = PathBuilder::new();
    path.move_to(left + corner, top);
    path.line_to(right - corner, top);
    path.cubic_to(
        right - handle,
        top,
        right,
        top + handle,
        right,
        top + corner,
    );
    path.line_to(right, bottom - corner);
    path.cubic_to(
        right,
        bottom - handle,
        right - handle,
        bottom,
        right - corner,
        bottom,
    );
    path.line_to(left + corner, bottom);
    path.cubic_to(
        left + handle,
        bottom,
        left,
        bottom - handle,
        left,
        bottom - corner,
    );
    path.line_to(left, top + corner);
    path.cubic_to(left, top + handle, left + handle, top, left + corner, top);
    path.close();
    path.finish()
}

#[cfg(test)]
mod tests {
    use rg_scene::{Color, Glyph, Point, Size, TextRun};

    use super::*;

    fn page(items: Vec<Item>) -> Page {
        Page {
            size: Size::new(100.0, 50.0),
            items,
        }
    }

    fn pixel(pixmap: &Pixmap, x: u32, y: u32) -> [u8; 4] {
        let p = pixmap.pixel(x, y).unwrap();
        [p.red(), p.green(), p.blue(), p.alpha()]
    }

    #[test]
    fn the_image_covers_the_page_at_the_requested_scale() {
        let pixmap = render_page(&page(Vec::new()), &Images::new(), 2.0).unwrap();
        assert_eq!((pixmap.width(), pixmap.height()), (200, 100));
        assert_eq!(pixel(&pixmap, 10, 10), [255, 255, 255, 255]);
    }

    #[test]
    fn rectangles_paint_their_fill_and_leave_the_outside_alone() {
        let red = Color::rgb(255, 0, 0);
        let items = vec![Item::Rect(RectItem {
            rect: Rect::new(10.0, 10.0, 20.0, 20.0),
            radius: 0.0,
            fill: Some(red),
            stroke: None,
        })];
        let pixmap = render_page(&page(items), &Images::new(), 1.0).unwrap();
        assert_eq!(pixel(&pixmap, 20, 20), [255, 0, 0, 255]);
        assert_eq!(pixel(&pixmap, 40, 20), [255, 255, 255, 255]);
    }

    #[test]
    fn a_rounded_rectangle_leaves_its_corner_unpainted() {
        let items = vec![Item::Rect(RectItem {
            rect: Rect::new(10.0, 10.0, 30.0, 30.0),
            radius: 10.0,
            fill: Some(Color::BLACK),
            stroke: None,
        })];
        let pixmap = render_page(&page(items), &Images::new(), 1.0).unwrap();
        assert_eq!(pixel(&pixmap, 10, 10), [255, 255, 255, 255]);
        assert_eq!(pixel(&pixmap, 25, 25), [0, 0, 0, 255]);
    }

    #[test]
    fn a_line_and_an_ellipse_are_painted_and_a_link_is_not() {
        let blue = Color::rgb(0, 0, 255);
        let stroke = Stroke::solid(2.0, blue);
        let items = vec![
            Item::Line(LineItem {
                from: Point::new(0.0, 5.0),
                to: Point::new(50.0, 5.0),
                stroke,
            }),
            Item::Ellipse(EllipseItem {
                rect: Rect::new(60.0, 20.0, 20.0, 20.0),
                fill: Some(blue),
                stroke: None,
            }),
            Item::Link(rg_scene::LinkItem {
                rect: Rect::new(0.0, 20.0, 40.0, 20.0),
                url: "https://example.com".into(),
            }),
        ];
        let pixmap = render_page(&page(items), &Images::new(), 1.0).unwrap();
        assert_eq!(pixel(&pixmap, 25, 5), [0, 0, 255, 255]);
        assert_eq!(pixel(&pixmap, 70, 30), [0, 0, 255, 255]);
        assert_eq!(pixel(&pixmap, 20, 30), [255, 255, 255, 255]);
    }

    #[test]
    fn a_dashed_line_paints_its_dashes_and_leaves_the_gaps() {
        let stroke = Stroke {
            dash: Some([10.0, 10.0]),
            ..Stroke::solid(2.0, Color::BLACK)
        };
        let items = vec![Item::Line(LineItem {
            from: Point::new(0.0, 5.0),
            to: Point::new(60.0, 5.0),
            stroke,
        })];
        let pixmap = render_page(&page(items), &Images::new(), 1.0).unwrap();
        assert_eq!(pixel(&pixmap, 5, 5), [0, 0, 0, 255]);
        assert_eq!(pixel(&pixmap, 15, 5), [255, 255, 255, 255]);
        assert_eq!(pixel(&pixmap, 25, 5), [0, 0, 0, 255]);
        assert_eq!(pixel(&pixmap, 35, 5), [255, 255, 255, 255]);
    }

    #[test]
    fn a_dashed_pattern_scales_with_the_page() {
        let stroke = Stroke {
            dash: Some([10.0, 10.0]),
            ..Stroke::solid(2.0, Color::BLACK)
        };
        let items = vec![Item::Line(LineItem {
            from: Point::new(0.0, 5.0),
            to: Point::new(60.0, 5.0),
            stroke,
        })];
        let pixmap = render_page(&page(items), &Images::new(), 2.0).unwrap();
        assert_eq!(pixel(&pixmap, 10, 10), [0, 0, 0, 255]);
        assert_eq!(pixel(&pixmap, 30, 10), [255, 255, 255, 255]);
        assert_eq!(pixel(&pixmap, 50, 10), [0, 0, 0, 255]);
    }

    #[test]
    fn a_glyph_is_drawn_from_its_outline_with_y_flipped() {
        let font = rg_fonts::match_face(rg_fonts::Family::Arimo, 700, false);
        let glyph = rg_fonts::glyph_id(font, 'I').unwrap();
        let run = TextRun {
            font,
            size: 40.0,
            color: Color::BLACK,
            origin: Point::new(10.0, 45.0),
            ascent: 36.0,
            descent: 9.0,
            text: "I".into(),
            glyphs: vec![Glyph {
                id: u16::try_from(glyph).unwrap(),
                x: 10.0,
                dy: 0.0,
                advance: 14.0,
                cluster: 0..1,
            }],
            source: None,
        };
        let pixmap = render_page(&page(vec![Item::Text(run)]), &Images::new(), 1.0).unwrap();
        // The stem of a capital I stands on the baseline and rises above it.
        let dark = |y| (0..100).any(|x| pixel(&pixmap, x, y)[0] < 128);
        assert!(dark(44) && dark(20));
        assert!(!dark(47) && !dark(5));
    }

    /// A JPEG of `size` pixels, red on the left half and blue on the right.
    fn halves_jpeg(size: u32) -> Vec<u8> {
        let picture = image::RgbImage::from_fn(size, size, |x, _| {
            if x < size / 2 {
                image::Rgb([255, 0, 0])
            } else {
                image::Rgb([0, 0, 255])
            }
        });
        let mut out = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 95)
            .encode_image(&picture)
            .unwrap();
        out
    }

    fn photo(radius: f32) -> Item {
        Item::Image(ImageItem {
            rect: Rect::new(20.0, 5.0, 40.0, 40.0),
            radius,
            image: "photo-0123abcd.jpg".into(),
            alt: "Alex Morgan".into(),
        })
    }

    #[test]
    fn a_picture_fills_its_rectangle_scaled_and_a_round_one_leaves_its_corners_white() {
        let mut images = Images::new();
        images.insert_jpeg("photo-0123abcd.jpg", halves_jpeg(16));
        let square = render_page(&page(vec![photo(0.0)]), &images, 2.0).unwrap();
        let [r, _, b, _] = pixel(&square, 50, 50);
        assert!(r > 200 && b < 60, "left half is red");
        let [r, _, b, _] = pixel(&square, 110, 50);
        assert!(r < 60 && b > 200, "right half is blue");
        let [r, _, b, _] = pixel(&square, 41, 11);
        assert!(r > 200 && b < 60, "the corner is painted");
        assert_eq!(pixel(&square, 30, 50), [255, 255, 255, 255]);

        let round = render_page(&page(vec![photo(20.0)]), &images, 2.0).unwrap();
        assert_eq!(pixel(&round, 41, 11), [255, 255, 255, 255]);
        let [r, _, b, _] = pixel(&round, 50, 50);
        assert!(r > 200 && b < 60);
    }

    #[test]
    fn a_missing_or_broken_picture_paints_nothing() {
        let blank = render_page(&page(vec![photo(0.0)]), &Images::new(), 1.0).unwrap();
        assert_eq!(pixel(&blank, 40, 25), [255, 255, 255, 255]);
        let mut images = Images::new();
        images.insert_jpeg("photo-0123abcd.jpg", b"not a jpeg".to_vec());
        let broken = render_page(&page(vec![photo(0.0)]), &images, 1.0).unwrap();
        assert_eq!(pixel(&broken, 40, 25), [255, 255, 255, 255]);
    }

    #[test]
    fn png_output_starts_with_the_png_signature() {
        let png = render_png(&page(Vec::new()), &Images::new(), 1.0).unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    }
}
