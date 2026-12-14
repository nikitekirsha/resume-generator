//! Laid-out resume pages.
//!
//! A [`Document`] is what layout produces and what both the screen painter and the PDF writer
//! consume, so the two cannot drift: the same glyph ids at the same positions. Units are PDF
//! points; the origin of a page is its top-left corner and y grows downwards.
//!
//! Text runs remember where their text came from ([`TextSource`]), which is enough to map a
//! click to a field and an offset ([`hit`]) and back to caret and selection rectangles.
//!
//! Pictures are named by key; their bytes come beside the document in [`Images`].

pub mod geometry;
pub mod hit;
mod images;
pub mod item;
pub mod structure;
mod validate;

pub use geometry::{Color, Point, Rect, Size};
pub use images::Images;
pub use item::{
    EllipseItem, FontId, Glyph, ImageItem, Item, LineItem, LinkItem, RectItem, SourceTarget,
    Stroke, TextRun, TextSource, ValueKind,
};
pub use structure::{ItemRef, Role, StructChild, StructNode};
pub use validate::{SceneError, validate};

use serde::{Deserialize, Serialize};

/// A laid-out document: its pages and its logical structure.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Document {
    /// The pages in order.
    pub pages: Vec<Page>,
    /// The logical structure: reading order and roles of the page content, used for PDF tags
    /// and plain-text export.
    pub structure: StructNode,
    /// Language of the content (BCP 47 tag).
    pub lang: String,
    /// Document title for metadata ("Alex Morgan – Senior Data Engineer").
    pub title: String,
    /// Author for metadata (the person's name).
    pub author: String,
}

/// One page: its size and its items in painting order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Page {
    /// Page size in points (A4 is 595.28 × 841.89).
    pub size: Size,
    /// Items in painting order: later items paint over earlier ones.
    pub items: Vec<Item>,
}
