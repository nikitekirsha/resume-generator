//! Drawing scene items onto PDF pages.

use std::collections::HashMap;

use krilla::action::LinkAction;
use krilla::annotation::{Annotation, LinkAnnotation, Target};
use krilla::color::rgb;
use krilla::geom::{PathBuilder, Point, Rect, Size, Transform};
use krilla::image::Image;
use krilla::num::NormalizedF32;
use krilla::page::Page;
use krilla::paint::{Fill, Stroke, StrokeDash};
use krilla::surface::Surface;
use krilla::tagging::{Artifact, ArtifactType, ContentTag, Identifier, SpanTag};
use krilla::text::{Font, GlyphId, KrillaGlyph};
use rg_scene::item::{EllipseItem, ImageItem, LineItem, LinkItem, RectItem, TextRun};
use rg_scene::{Color, FontId, Images, Item, ItemRef};

use super::is_shape;
use crate::error::ExportError;

/// Bézier control-point distance for a quarter circle, as a fraction of the radius.
const KAPPA: f32 = 0.552_284_8;

/// Draws pages and remembers the marked-content identifier of every tagged item.
pub(super) struct Painter<'a> {
    clickable_links: bool,
    fonts: HashMap<FontId, Font>,
    identifiers: HashMap<ItemRef, Identifier>,
    images: &'a Images,
    /// Pictures read so far by key, embedded once however often they are drawn; `None` for one
    /// that is missing or not a readable JPEG.
    pictures: HashMap<String, Option<Image>>,
}

impl<'a> Painter<'a> {
    pub(super) fn new(clickable_links: bool, images: &'a Images) -> Self {
        Self {
            clickable_links,
            fonts: HashMap::new(),
            identifiers: HashMap::new(),
            images,
            pictures: HashMap::new(),
        }
    }

    /// The identifiers of tagged content and annotations, by scene item.
    pub(super) fn identifiers(&self) -> &HashMap<ItemRef, Identifier> {
        &self.identifiers
    }

    /// Draws one page: shapes in scene order, then text in structure order, then links (every
    /// annotation is tagged, as PDF/UA requires).
    /// `owners` tells for each item the structure mentions whether it is real content.
    pub(super) fn paint_page(
        &mut self,
        page: &mut Page,
        page_number: u32,
        items: &[Item],
        text_order: &[ItemRef],
        owners: &HashMap<ItemRef, bool>,
    ) -> Result<(), ExportError> {
        let item_ref = |index: usize| ItemRef {
            page: page_number,
            item: u32::try_from(index).unwrap_or(u32::MAX),
        };
        let is_content = |reference: ItemRef| owners.get(&reference).copied().unwrap_or(false);

        let mut surface = page.surface();
        for (index, item) in items.iter().enumerate().filter(|(_, item)| is_shape(item)) {
            let reference = item_ref(index);
            let picture = match item {
                Item::Image(image) => match self.picture(&image.image) {
                    Some(picture) => Some(picture),
                    None => continue,
                },
                _ => None,
            };
            let identifier = begin(&mut surface, is_content(reference));
            match item {
                Item::Rect(rect) => draw_rect(&mut surface, rect, reference)?,
                Item::Line(line) => draw_line(&mut surface, line, reference)?,
                Item::Ellipse(ellipse) => draw_ellipse(&mut surface, ellipse, reference)?,
                Item::Image(image) => {
                    if let Some(picture) = picture {
                        draw_image(&mut surface, image, picture, reference)?;
                    }
                }
                Item::Text(_) | Item::Link(_) => {}
            }
            surface.end_tagged();
            self.remember(reference, identifier, is_content(reference));
        }
        for reference in text_order.iter().filter(|r| r.page == page_number) {
            let Some(Item::Text(run)) = items.get(reference.item as usize) else {
                continue;
            };
            let content = is_content(*reference);
            let font = self.font(run.font)?;
            let identifier = if content {
                surface.start_tagged(ContentTag::Span(SpanTag::empty()))
            } else {
                begin(&mut surface, false)
            };
            draw_text(&mut surface, run, &font, *reference)?;
            surface.end_tagged();
            self.remember(*reference, identifier, content);
        }
        surface.finish();

        if self.clickable_links {
            for (index, item) in items.iter().enumerate() {
                if let Item::Link(link) = item {
                    let reference = item_ref(index);
                    let annotation = link_annotation(link, reference)?;
                    let identifier = page.add_tagged_annotation(annotation);
                    self.identifiers.insert(reference, identifier);
                }
            }
        }
        Ok(())
    }

    fn remember(&mut self, reference: ItemRef, identifier: Identifier, content: bool) {
        if content {
            self.identifiers.insert(reference, identifier);
        }
    }

    /// The picture named `key`, read once.
    fn picture(&mut self, key: &str) -> Option<Image> {
        let images = self.images;
        self.pictures
            .entry(key.to_owned())
            .or_insert_with(|| {
                let bytes = images.shared_jpeg(key)?;
                Image::from_jpeg(bytes.into(), true).ok()
            })
            .clone()
    }

    fn font(&mut self, id: FontId) -> Result<Font, ExportError> {
        if let Some(font) = self.fonts.get(&id) {
            return Ok(font.clone());
        }
        let font =
            Font::new(rg_fonts::font_bytes(id).into(), 0).ok_or_else(|| super::font_error(id))?;
        self.fonts.insert(id, font.clone());
        Ok(font)
    }
}

/// Starts marked content: a tagged shape for real content, an artifact otherwise.
fn begin(surface: &mut Surface, content: bool) -> Identifier {
    if content {
        surface.start_tagged(ContentTag::Other)
    } else {
        surface.start_tagged(ContentTag::Artifact(Artifact::with_kind(
            ArtifactType::Layout,
        )))
    }
}

fn paint_of(color: Color) -> (rgb::Color, NormalizedF32) {
    (
        rgb::Color::new(color.r, color.g, color.b),
        NormalizedF32::new(f32::from(color.a) / 255.0).unwrap_or(NormalizedF32::ONE),
    )
}

fn fill_of(color: Color) -> Fill {
    let (paint, opacity) = paint_of(color);
    Fill {
        paint: paint.into(),
        opacity,
        rule: krilla::paint::FillRule::default(),
    }
}

fn stroke_of(stroke: rg_scene::Stroke) -> Stroke {
    let (paint, opacity) = paint_of(stroke.color);
    Stroke {
        paint: paint.into(),
        width: stroke.width,
        opacity,
        dash: stroke.dash.map(|[on, off]| StrokeDash {
            array: vec![on, off],
            offset: 0.0,
        }),
        ..Stroke::default()
    }
}

fn draw_text(
    surface: &mut Surface,
    run: &TextRun,
    font: &Font,
    reference: ItemRef,
) -> Result<(), ExportError> {
    if run.glyphs.is_empty() {
        return Ok(());
    }
    if run.size <= 0.0 {
        return Err(ExportError::Geometry(reference));
    }
    // krilla advances glyph by glyph, so the advance of each glyph is the distance to the next
    // one's absolute x: positions in the PDF are then exactly the scene's.
    let glyphs: Vec<KrillaGlyph> = run
        .glyphs
        .iter()
        .enumerate()
        .map(|(index, glyph)| {
            let next_x = run
                .glyphs
                .get(index + 1)
                .map_or(glyph.x + glyph.advance, |n| n.x);
            KrillaGlyph {
                glyph_id: GlyphId::new(u32::from(glyph.id)),
                text_range: glyph.cluster.start as usize..glyph.cluster.end as usize,
                x_advance: (next_x - glyph.x) / run.size,
                x_offset: 0.0,
                y_offset: -glyph.dy / run.size,
                y_advance: 0.0,
                location: None,
            }
        })
        .collect();
    surface.set_fill(Some(fill_of(run.color)));
    surface.set_stroke(None);
    for part in split_at_large_adjustments(&glyphs, run.font) {
        let Some(first) = run.glyphs.get(part.start) else {
            continue;
        };
        surface.draw_glyphs(
            Point::from_xy(first.x, run.origin.y),
            &glyphs[part],
            font.clone(),
            &run.text,
            run.size,
            false,
        );
    }
    Ok(())
}

/// A glyph pair whose distance differs from the font's own advance by at least this many ems is
/// drawn as two text objects, each at its exact position. Inside one `TJ` array the difference
/// becomes a number, and readers such as `pypdf` take a number of about a third of an em as a
/// word gap, so a strong kerning pair ("Te" in PT Sans) would read "T e".
const LARGE_ADJUSTMENT: f32 = 0.1;

/// The ranges of glyphs that share one text object: the run is cut after every glyph whose
/// advance to the next differs from the font's by [`LARGE_ADJUSTMENT`] or more.
fn split_at_large_adjustments(glyphs: &[KrillaGlyph], font: FontId) -> Vec<std::ops::Range<usize>> {
    let units = f32::from(rg_fonts::units_per_em(font)).max(1.0);
    let mut parts = Vec::new();
    let mut start = 0;
    for (index, glyph) in glyphs
        .iter()
        .enumerate()
        .take(glyphs.len().saturating_sub(1))
    {
        let natural = rg_fonts::advance(font, glyph.glyph_id.to_u32())
            .map_or(glyph.x_advance, |width| width / units);
        if (glyph.x_advance - natural).abs() >= LARGE_ADJUSTMENT {
            parts.push(start..index + 1);
            start = index + 1;
        }
    }
    parts.push(start..glyphs.len());
    parts
}

fn rect_of(rect: rg_scene::Rect, reference: ItemRef) -> Result<Rect, ExportError> {
    Rect::from_xywh(rect.x, rect.y, rect.width, rect.height).ok_or(ExportError::Geometry(reference))
}

fn draw_rect(
    surface: &mut Surface,
    item: &RectItem,
    reference: ItemRef,
) -> Result<(), ExportError> {
    // The outline is drawn inside the rectangle, so the path runs along its middle.
    let inset = item.stroke.map_or(0.0, |s| s.width / 2.0);
    let rect = rg_scene::Rect::new(
        item.rect.x + inset,
        item.rect.y + inset,
        (item.rect.width - 2.0 * inset).max(0.0),
        (item.rect.height - 2.0 * inset).max(0.0),
    );
    let mut builder = PathBuilder::new();
    let radius = (item.radius - inset)
        .max(0.0)
        .min(rect.width / 2.0)
        .min(rect.height / 2.0);
    if radius > 0.0 {
        rounded_rect(&mut builder, rect, radius);
    } else {
        builder.push_rect(rect_of(rect, reference)?);
    }
    let path = builder.finish().ok_or(ExportError::Geometry(reference))?;
    surface.set_fill(item.fill.map(fill_of));
    surface.set_stroke(item.stroke.map(stroke_of));
    surface.draw_path(&path);
    Ok(())
}

/// The picture stretched over the item's rectangle, clipped to its rounded corners.
fn draw_image(
    surface: &mut Surface,
    item: &ImageItem,
    picture: Image,
    reference: ItemRef,
) -> Result<(), ExportError> {
    let rect = item.rect;
    let size = Size::from_wh(rect.width, rect.height).ok_or(ExportError::Geometry(reference))?;
    let radius = item
        .radius
        .max(0.0)
        .min(rect.width / 2.0)
        .min(rect.height / 2.0);
    let mut builder = PathBuilder::new();
    if radius > 0.0 {
        rounded_rect(&mut builder, rect, radius);
    } else {
        builder.push_rect(rect_of(rect, reference)?);
    }
    let clip = builder.finish().ok_or(ExportError::Geometry(reference))?;
    surface.push_clip_path(&clip, &krilla::paint::FillRule::NonZero);
    surface.push_transform(&Transform::from_translate(rect.x, rect.y));
    surface.draw_image(picture, size);
    surface.pop();
    surface.pop();
    Ok(())
}

fn rounded_rect(builder: &mut PathBuilder, rect: rg_scene::Rect, radius: f32) {
    let (left, top, right, bottom) = (rect.x, rect.y, rect.right(), rect.bottom());
    let handle = radius * KAPPA;
    builder.move_to(left + radius, top);
    builder.line_to(right - radius, top);
    builder.cubic_to(
        right - radius + handle,
        top,
        right,
        top + radius - handle,
        right,
        top + radius,
    );
    builder.line_to(right, bottom - radius);
    builder.cubic_to(
        right,
        bottom - radius + handle,
        right - radius + handle,
        bottom,
        right - radius,
        bottom,
    );
    builder.line_to(left + radius, bottom);
    builder.cubic_to(
        left + radius - handle,
        bottom,
        left,
        bottom - radius + handle,
        left,
        bottom - radius,
    );
    builder.line_to(left, top + radius);
    builder.cubic_to(
        left,
        top + radius - handle,
        left + radius - handle,
        top,
        left + radius,
        top,
    );
    builder.close();
}

fn draw_line(
    surface: &mut Surface,
    item: &LineItem,
    reference: ItemRef,
) -> Result<(), ExportError> {
    let mut builder = PathBuilder::new();
    builder.move_to(item.from.x, item.from.y);
    builder.line_to(item.to.x, item.to.y);
    let path = builder.finish().ok_or(ExportError::Geometry(reference))?;
    surface.set_fill(None);
    surface.set_stroke(Some(stroke_of(item.stroke)));
    surface.draw_path(&path);
    Ok(())
}

fn draw_ellipse(
    surface: &mut Surface,
    item: &EllipseItem,
    reference: ItemRef,
) -> Result<(), ExportError> {
    let rect = item.rect;
    let (rx, ry) = (rect.width / 2.0, rect.height / 2.0);
    let (cx, cy) = (rect.x + rx, rect.y + ry);
    let mut builder = PathBuilder::new();
    builder.move_to(cx + rx, cy);
    builder.cubic_to(
        cx + rx,
        cy + ry * KAPPA,
        cx + rx * KAPPA,
        cy + ry,
        cx,
        cy + ry,
    );
    builder.cubic_to(
        cx - rx * KAPPA,
        cy + ry,
        cx - rx,
        cy + ry * KAPPA,
        cx - rx,
        cy,
    );
    builder.cubic_to(
        cx - rx,
        cy - ry * KAPPA,
        cx - rx * KAPPA,
        cy - ry,
        cx,
        cy - ry,
    );
    builder.cubic_to(
        cx + rx * KAPPA,
        cy - ry,
        cx + rx,
        cy - ry * KAPPA,
        cx + rx,
        cy,
    );
    builder.close();
    let path = builder.finish().ok_or(ExportError::Geometry(reference))?;
    surface.set_fill(item.fill.map(fill_of));
    surface.set_stroke(item.stroke.map(stroke_of));
    surface.draw_path(&path);
    Ok(())
}

fn link_annotation(link: &LinkItem, reference: ItemRef) -> Result<Annotation, ExportError> {
    let rect = rect_of(link.rect, reference)?;
    let action = LinkAction::new(link.url.clone());
    Ok(Annotation::new_link(
        LinkAnnotation::new(rect, Target::Action(action.into())),
        Some(link.url.clone()),
    ))
}
