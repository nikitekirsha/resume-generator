//! Painting a scene page with the window's own primitives.

use gpui_kit::{
    App, BorderStyle, Bounds, Corners, Edges, FillOptions, FillRule, GlyphId, Hsla, PathBuilder,
    PathStyle, Pixels, Point, Rgba, Window, fill, point, px, quad, size, transparent_black,
};
use rg_fonts::PathCommand;
use rg_scene::{
    Color, EllipseItem, ImageItem, Images, Item, LineItem, Page, RectItem, Stroke, TextRun,
};

use crate::fonts::{PageFont, PageFonts};
use crate::images::{free_let_go, render_image};

/// The color of a hint standing in an empty field: readable on the white sheet, clearly not
/// the field's text.
const HINT: Rgba = Rgba {
    r: 0.6,
    g: 0.6,
    b: 0.63,
    a: 1.,
};

/// How far a quarter of an ellipse's control points sit from its corner, as a share of a radius.
const KAPPA: f32 = 0.552_284_8;

/// Paints `page` with its top-left corner at `origin`, `zoom` pixels per point: a white sheet,
/// then its items in order, with the pictures its image items name from `images` (decoded the
/// first time they show; a missing one paints nothing).
pub fn paint_page(
    page: &Page,
    images: &Images,
    origin: Point<Pixels>,
    zoom: f32,
    window: &mut Window,
    cx: &mut App,
) {
    free_let_go(window, cx);
    let painter = Painter { origin, zoom };
    window.paint_quad(fill(
        Bounds::new(
            origin,
            size(px(page.size.width * zoom), px(page.size.height * zoom)),
        ),
        Hsla::white(),
    ));
    for item in &page.items {
        match item {
            Item::Text(run) => painter.text(run, window, cx),
            Item::Rect(rect) => painter.rect(rect, window),
            Item::Line(line) => painter.line(line, window),
            Item::Ellipse(ellipse) => painter.ellipse(ellipse, window),
            Item::Link(_) => {}
            Item::Image(image) => painter.image(image, images, window),
        }
    }
}

struct Painter {
    origin: Point<Pixels>,
    zoom: f32,
}

impl Painter {
    fn at(&self, x: f32, y: f32) -> Point<Pixels> {
        point(
            self.origin.x + px(x * self.zoom),
            self.origin.y + px(y * self.zoom),
        )
    }

    fn bounds(&self, rect: &rg_scene::Rect) -> Bounds<Pixels> {
        Bounds::new(
            self.at(rect.x, rect.y),
            size(px(rect.width * self.zoom), px(rect.height * self.zoom)),
        )
    }

    fn text(&self, run: &TextRun, window: &mut Window, cx: &App) {
        let Some(fonts) = cx.try_global::<PageFonts>() else {
            return;
        };
        let hint = run.source.as_ref().is_some_and(|source| source.placeholder);
        let color = if hint { HINT.into() } else { hsla(run.color) };
        match fonts.get(run.font, cx) {
            PageFont::Glyphs(font) => {
                let font_size = px(run.size * self.zoom);
                for glyph in &run.glyphs {
                    let origin = self.at(glyph.x, run.origin.y + glyph.dy);
                    // A glyph the atlas cannot hold is left out rather than stopping the page.
                    let _ = window.paint_glyph(
                        origin,
                        font,
                        GlyphId(u32::from(glyph.id)),
                        font_size,
                        color,
                    );
                }
            }
            PageFont::Outlines => {
                let units = f32::from(rg_fonts::units_per_em(run.font));
                if units == 0.0 {
                    return;
                }
                let scale = run.size / units;
                for glyph in &run.glyphs {
                    let commands = fonts.outline(run.font, glyph.id);
                    let baseline = run.origin.y + glyph.dy;
                    let to_page =
                        |x: f32, y: f32| self.at(glyph.x + x * scale, baseline - y * scale);
                    fill_outline(&commands, to_page, color, window);
                }
            }
        }
    }

    fn rect(&self, rect: &RectItem, window: &mut Window) {
        let bounds = self.bounds(&rect.rect);
        // A radius past half the shorter side means a pill; the quad shader wants it clamped.
        let r = &rect.rect;
        let radius = px(rect.radius.min(r.width.min(r.height) / 2.0) * self.zoom);
        let background = rect.fill.map_or_else(transparent_black, hsla);
        match rect.stroke {
            Some(stroke) if stroke.dash.is_some() => {
                window.paint_quad(quad(
                    bounds,
                    radius,
                    background,
                    Edges::default(),
                    transparent_black(),
                    BorderStyle::Solid,
                ));
                let inset = stroke.width / 2.0;
                let corners = [
                    (r.x + inset, r.y + inset),
                    (r.x + r.width - inset, r.y + inset),
                    (r.x + r.width - inset, r.y + r.height - inset),
                    (r.x + inset, r.y + r.height - inset),
                    (r.x + inset, r.y + inset),
                ];
                self.stroke_polyline(&corners, stroke, window);
            }
            stroke => window.paint_quad(quad(
                bounds,
                Corners::all(radius),
                background,
                Edges::all(px(stroke.map_or(0.0, |s| s.width) * self.zoom)),
                stroke.map_or_else(transparent_black, |s| hsla(s.color)),
                BorderStyle::Solid,
            )),
        }
    }

    fn image(&self, item: &ImageItem, images: &Images, window: &mut Window) {
        let Some(picture) = render_image(images, &item.image) else {
            return;
        };
        let bounds = self.bounds(&item.rect);
        let r = &item.rect;
        let radius = px(item.radius.max(0.0).min(r.width.min(r.height) / 2.0) * self.zoom);
        // A picture the atlas cannot hold is left out rather than stopping the page.
        let _ = window.paint_image(bounds, bounds, Corners::all(radius), picture, 0, false);
    }

    fn line(&self, line: &LineItem, window: &mut Window) {
        self.stroke_polyline(
            &[(line.from.x, line.from.y), (line.to.x, line.to.y)],
            line.stroke,
            window,
        );
    }

    fn stroke_polyline(&self, points: &[(f32, f32)], stroke: Stroke, window: &mut Window) {
        let mut builder = PathBuilder::stroke(px(stroke.width * self.zoom));
        if let Some([dash, gap]) = stroke.dash {
            builder = builder.dash_array(&[px(dash * self.zoom), px(gap * self.zoom)]);
        }
        for (index, (x, y)) in points.iter().enumerate() {
            if index == 0 {
                builder.move_to(self.at(*x, *y));
            } else {
                builder.line_to(self.at(*x, *y));
            }
        }
        if let Ok(path) = builder.build() {
            window.paint_path(path, hsla(stroke.color));
        }
    }

    fn ellipse(&self, ellipse: &EllipseItem, window: &mut Window) {
        if let Some(color) = ellipse.fill {
            let mut builder = PathBuilder::fill();
            self.ellipse_path(&ellipse.rect, &mut builder);
            if let Ok(path) = builder.build() {
                window.paint_path(path, hsla(color));
            }
        }
        if let Some(stroke) = ellipse.stroke {
            let mut builder = PathBuilder::stroke(px(stroke.width * self.zoom));
            self.ellipse_path(&ellipse.rect, &mut builder);
            if let Ok(path) = builder.build() {
                window.paint_path(path, hsla(stroke.color));
            }
        }
    }

    fn ellipse_path(&self, rect: &rg_scene::Rect, builder: &mut PathBuilder) {
        let (rx, ry) = (rect.width / 2.0, rect.height / 2.0);
        let (cx, cy) = (rect.x + rx, rect.y + ry);
        let (kx, ky) = (rx * KAPPA, ry * KAPPA);
        builder.move_to(self.at(cx + rx, cy));
        let quarters = [
            ((cx + rx, cy + ky), (cx + kx, cy + ry), (cx, cy + ry)),
            ((cx - kx, cy + ry), (cx - rx, cy + ky), (cx - rx, cy)),
            ((cx - rx, cy - ky), (cx - kx, cy - ry), (cx, cy - ry)),
            ((cx + kx, cy - ry), (cx + rx, cy - ky), (cx + rx, cy)),
        ];
        for (a, b, to) in quarters {
            builder.cubic_bezier_to(self.at(to.0, to.1), self.at(a.0, a.1), self.at(b.0, b.1));
        }
        builder.close();
    }
}

/// Fills a glyph outline; `to_page` takes a point in font units to the window.
fn fill_outline(
    commands: &[PathCommand],
    to_page: impl Fn(f32, f32) -> Point<Pixels>,
    color: Hsla,
    window: &mut Window,
) {
    if commands.is_empty() {
        return;
    }
    // Glyph contours may overlap; the font's winding decides what is inside.
    let mut builder = PathBuilder::fill().with_style(PathStyle::Fill(FillOptions {
        fill_rule: FillRule::NonZero,
    }));
    for command in commands {
        match *command {
            PathCommand::MoveTo(x, y) => builder.move_to(to_page(x, y)),
            PathCommand::LineTo(x, y) => builder.line_to(to_page(x, y)),
            PathCommand::QuadTo(cx, cy, x, y) => builder.curve_to(to_page(x, y), to_page(cx, cy)),
            PathCommand::CubicTo(c1x, c1y, c2x, c2y, x, y) => {
                builder.cubic_bezier_to(to_page(x, y), to_page(c1x, c1y), to_page(c2x, c2y));
            }
            PathCommand::Close => {
                builder.close();
            }
        }
    }
    if let Ok(path) = builder.build() {
        window.paint_path(path, color);
    }
}

/// A scene color as the window's.
fn hsla(color: Color) -> Hsla {
    Rgba {
        r: f32::from(color.r) / 255.0,
        g: f32::from(color.g) / 255.0,
        b: f32::from(color.b) / 255.0,
        a: f32::from(color.a) / 255.0,
    }
    .into()
}
