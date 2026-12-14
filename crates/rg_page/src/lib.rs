//! The page of a resume in the interface.
//!
//! A page is painted from the scene the core lays out, with the window's own primitives: glyphs
//! from the bundled font files registered with the text system ([`register_fonts`]), so the glyph
//! ids of the scene name the same glyphs as in the PDF, and from the fonts found on the system
//! that the text system resolves to the same file (others are filled from their outlines); rectangles as quads; rules and ellipses as
//! paths; pictures as images, decoded once. It is sharp at every zoom.
//!
//! Text is edited in place: [`FieldText`] holds the text of the field being edited with its
//! selection and the text an input method composes, and moves the caret over the lines the
//! page shows; [`TextMarks`] are the caret, the selection and the field's outline painted over
//! the page; [`keys`] are the keys of editing text.

mod field_text;
mod fonts;
mod images;
pub mod keys;
mod marks;
mod paint;
mod text;

pub use field_text::{Deletion, FieldOnPage, FieldText, Motion};
pub use fonts::{FontError, PageFont, PageFonts, register_fonts};
pub use marks::{TextMarks, paint_marks, scaled};
pub use paint::paint_page;
