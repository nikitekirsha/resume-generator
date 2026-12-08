//! The page of a resume in the interface.
//!
//! A page is painted from the scene the core lays out, with the window's own primitives: glyphs
//! from the bundled font files registered with the text system ([`register_fonts`]), so the glyph
//! ids of the scene name the same glyphs as in the PDF; rectangles as quads; rules and ellipses as
//! paths. It is sharp at every zoom.

mod fonts;
mod paint;

use std::sync::Arc;

use gpui_kit::{Div, ParentElement as _, Styled as _, canvas, div, px};
use rg_scene::Page;

pub use fonts::{FontError, PageFonts, register_fonts};
pub use paint::paint_page;

/// `page` at `zoom` pixels per point, taking exactly the page's size.
pub fn page_view(page: Arc<Page>, zoom: f32) -> Div {
    let (width, height) = (px(page.size.width * zoom), px(page.size.height * zoom));
    div().w(width).h(height).flex_none().child(
        canvas(
            |_, _, _| {},
            move |bounds, (), window, cx| paint_page(&page, bounds.origin, zoom, window, cx),
        )
        .size_full(),
    )
}
