//! The static table of bundled font files.

use serde::{Deserialize, Serialize};

use crate::family::{Face, Family};

/// Identifier of a bundled font file.
///
/// The numbering is part of the scene format and never changes: families in the order Arimo,
/// Gelasio, Inter, PT Sans, PT Serif, Cousine; inside a family by weight, upright before italic
/// (Regular, Italic, Bold, Bold Italic; Inter: Light, Regular, Italic, Medium, Bold, Bold
/// Italic). New files are appended at the end. A `FontId` can only name a font that exists.
///
/// In serialized scenes it is the bare number; reading a number no font has is an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(into = "u16", try_from = "u16")]
pub struct FontId(u16);

/// A font number that no bundled font has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("no bundled font has number {0}")]
pub struct UnknownFontId(pub u16);

impl From<FontId> for u16 {
    fn from(id: FontId) -> Self {
        id.0
    }
}

impl TryFrom<u16> for FontId {
    type Error = UnknownFontId;

    fn try_from(raw: u16) -> Result<Self, Self::Error> {
        Self::from_raw(raw).ok_or(UnknownFontId(raw))
    }
}

impl FontId {
    /// The integer written to scenes.
    pub fn raw(self) -> u16 {
        self.0
    }

    /// Reads an id from a scene; `None` when no font has this number.
    pub fn from_raw(raw: u16) -> Option<Self> {
        (usize::from(raw) < FONTS.len()).then_some(Self(raw))
    }
}

/// One bundled font file.
#[derive(Debug)]
pub struct FontData {
    /// Identifier of the file.
    pub id: FontId,
    /// Family it belongs to.
    pub family: Family,
    /// CSS weight of the file.
    pub weight: u16,
    /// Whether the file is italic.
    pub italic: bool,
    /// The TrueType file.
    pub bytes: &'static [u8],
}

macro_rules! font_table {
    ($(($index:expr, $family:ident, $weight:expr, $italic:expr, $path:expr)),+ $(,)?) => {
        static FONTS: [FontData; font_table!(@count $($index),+)] = [
            $(FontData {
                id: FontId($index),
                family: Family::$family,
                weight: $weight,
                italic: $italic,
                bytes: include_bytes!(concat!("../fonts/", $path)),
            }),+
        ];
    };
    (@count $($x:expr),+) => { <[()]>::len(&[$(font_table!(@unit $x)),+]) };
    (@unit $x:expr) => { () };
}

font_table![
    (0, Arimo, 400, false, "Arimo/Arimo-Regular.ttf"),
    (1, Arimo, 400, true, "Arimo/Arimo-Italic.ttf"),
    (2, Arimo, 700, false, "Arimo/Arimo-Bold.ttf"),
    (3, Arimo, 700, true, "Arimo/Arimo-BoldItalic.ttf"),
    (4, Gelasio, 400, false, "Gelasio/Gelasio-Regular.ttf"),
    (5, Gelasio, 400, true, "Gelasio/Gelasio-Italic.ttf"),
    (6, Gelasio, 700, false, "Gelasio/Gelasio-Bold.ttf"),
    (7, Gelasio, 700, true, "Gelasio/Gelasio-BoldItalic.ttf"),
    (8, Inter, 300, false, "Inter/Inter-Light.ttf"),
    (9, Inter, 400, false, "Inter/Inter-Regular.ttf"),
    (10, Inter, 400, true, "Inter/Inter-Italic.ttf"),
    (11, Inter, 500, false, "Inter/Inter-Medium.ttf"),
    (12, Inter, 700, false, "Inter/Inter-Bold.ttf"),
    (13, Inter, 700, true, "Inter/Inter-BoldItalic.ttf"),
    (14, PtSans, 400, false, "PTSans/PTSans-Regular.ttf"),
    (15, PtSans, 400, true, "PTSans/PTSans-Italic.ttf"),
    (16, PtSans, 700, false, "PTSans/PTSans-Bold.ttf"),
    (17, PtSans, 700, true, "PTSans/PTSans-BoldItalic.ttf"),
    (18, PtSerif, 400, false, "PTSerif/PTSerif-Regular.ttf"),
    (19, PtSerif, 400, true, "PTSerif/PTSerif-Italic.ttf"),
    (20, PtSerif, 700, false, "PTSerif/PTSerif-Bold.ttf"),
    (21, PtSerif, 700, true, "PTSerif/PTSerif-BoldItalic.ttf"),
    (22, Cousine, 400, false, "Cousine/Cousine-Regular.ttf"),
    (23, Cousine, 400, true, "Cousine/Cousine-Italic.ttf"),
    (24, Cousine, 700, false, "Cousine/Cousine-Bold.ttf"),
    (25, Cousine, 700, true, "Cousine/Cousine-BoldItalic.ttf"),
];

/// The font file with this id.
pub fn font(id: FontId) -> &'static FontData {
    &FONTS[usize::from(id.0)]
}

/// Every bundled font file, in id order.
pub fn fonts() -> &'static [FontData] {
    &FONTS
}

/// The file that is exactly this face, if the family has it.
pub fn find(face: Face) -> Option<FontId> {
    FONTS
        .iter()
        .find(|data| {
            data.family == face.family && data.weight == face.weight && data.italic == face.italic
        })
        .map(|data| data.id)
}
