//! What the extractor needs to know about a PDF font: how bytes become Unicode text, how wide
//! each code is, and whether the face is bold.

use std::collections::HashMap;

use lopdf::{Dictionary, Document, Encoding, Object};

/// Width of a code the font does not list, in thousandths of an em: about the average letter.
const FALLBACK_WIDTH: f32 = 500.0;

/// The most a font's `ToUnicode` map may unpack to; real ones take a few kilobytes.
const MAX_TO_UNICODE_BYTES: usize = 4 * 1024 * 1024;

/// A font as the page uses it.
pub(super) struct Font<'a> {
    /// Codes are two bytes (a composite font with an identity-style encoding).
    two_byte: bool,
    encoding: Option<Encoding<'a>>,
    widths: HashMap<u32, f32>,
    default_width: f32,
    pub bold: bool,
}

/// One character code of a shown string.
pub(super) struct Code {
    /// Its Unicode text, empty when the font cannot say.
    pub text: String,
    /// Advance in thousandths of an em.
    pub width: f32,
    /// Whether it is the single-byte code 32, which word spacing applies to.
    pub is_space: bool,
}

impl<'a> Font<'a> {
    /// Reads the font dictionary.
    pub fn new(doc: &'a Document, dict: &'a Dictionary) -> Self {
        let composite = dict
            .get(b"Subtype")
            .and_then(Object::as_name)
            .is_ok_and(|n| n == b"Type0");
        let base_name = dict
            .get(b"BaseFont")
            .and_then(Object::as_name)
            .map_or_default(|n| String::from_utf8_lossy(n).to_lowercase());
        let encoding = dict
            .get_font_encoding_with_limit(doc, MAX_TO_UNICODE_BYTES)
            .ok();
        let (widths, default_width, descriptor_bold) = if composite {
            composite_widths(doc, dict)
        } else {
            simple_widths(doc, dict)
        };
        let bold = [
            "bold",
            "black",
            "heavy",
            "semibold",
            "demibold",
            "extrabold",
        ]
        .iter()
        .any(|w| base_name.contains(w))
            || descriptor_bold;
        Self {
            two_byte: composite,
            encoding,
            widths,
            default_width,
            bold,
        }
    }

    /// Splits a shown string into codes.
    pub fn codes(&self, bytes: &[u8]) -> Vec<Code> {
        let step = if self.two_byte { 2 } else { 1 };
        bytes
            .chunks(step)
            .map(|chunk| {
                let code = chunk.iter().fold(0u32, |acc, b| acc * 256 + u32::from(*b));
                let text = self.decode(chunk);
                Code {
                    text,
                    width: self
                        .widths
                        .get(&code)
                        .copied()
                        .unwrap_or(self.default_width),
                    is_space: !self.two_byte && code == 32,
                }
            })
            .collect()
    }

    fn decode(&self, chunk: &[u8]) -> String {
        let text = match &self.encoding {
            Some(encoding) => encoding.bytes_to_string(chunk).unwrap_or_default(),
            // No encoding at all: Latin-1 is the best guess for a single byte.
            None if !self.two_byte => chunk.iter().map(|b| char::from(*b)).collect(),
            None => String::new(),
        };
        text.chars()
            .filter(|c| *c != '\u{fffd}' && !c.is_control())
            .collect()
    }
}

/// A non-negative whole number in a width array: a character code.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // checked to be in range
fn code_of(n: f32) -> Option<u32> {
    (n >= 0.0 && n <= f32::from(u16::MAX)).then_some(n as u32)
}

fn number(object: &Object) -> Option<f32> {
    object.as_float().ok()
}

fn deref<'a>(doc: &'a Document, object: &'a Object) -> Option<&'a Object> {
    doc.dereference(object).ok().map(|(_, o)| o)
}

fn descriptor_is_bold(doc: &Document, font: &Dictionary) -> bool {
    let Some(descriptor) = font
        .get_deref(b"FontDescriptor", doc)
        .ok()
        .and_then(|o| o.as_dict().ok())
    else {
        return false;
    };
    let force_bold = descriptor
        .get(b"Flags")
        .ok()
        .and_then(|o| o.as_i64().ok())
        .is_some_and(|flags| flags & 0x4_0000 != 0);
    let heavy = descriptor
        .get(b"FontWeight")
        .ok()
        .and_then(number)
        .is_some_and(|w| w >= 600.0);
    force_bold || heavy
}

fn simple_widths(doc: &Document, font: &Dictionary) -> (HashMap<u32, f32>, f32, bool) {
    let mut widths = HashMap::new();
    let first = font
        .get(b"FirstChar")
        .ok()
        .and_then(|o| o.as_i64().ok())
        .and_then(|n| u32::try_from(n).ok())
        .unwrap_or(0);
    if let Some(array) = font
        .get_deref(b"Widths", doc)
        .ok()
        .and_then(|o| o.as_array().ok())
    {
        for (offset, width) in array.iter().enumerate() {
            if let (Some(w), Ok(offset)) =
                (deref(doc, width).and_then(number), u32::try_from(offset))
            {
                widths.insert(first + offset, w);
            }
        }
    }
    let missing = font
        .get_deref(b"FontDescriptor", doc)
        .ok()
        .and_then(|o| o.as_dict().ok())
        .and_then(|d| d.get(b"MissingWidth").ok())
        .and_then(number)
        .filter(|w| *w > 0.0)
        .unwrap_or(FALLBACK_WIDTH);
    (widths, missing, descriptor_is_bold(doc, font))
}

fn composite_widths(doc: &Document, font: &Dictionary) -> (HashMap<u32, f32>, f32, bool) {
    let descendant = font
        .get_deref(b"DescendantFonts", doc)
        .ok()
        .and_then(|o| o.as_array().ok())
        .and_then(|a| a.first())
        .and_then(|o| deref(doc, o))
        .and_then(|o| o.as_dict().ok());
    let Some(descendant) = descendant else {
        return (HashMap::new(), 1000.0, descriptor_is_bold(doc, font));
    };
    let default = descendant
        .get(b"DW")
        .ok()
        .and_then(number)
        .unwrap_or(1000.0);
    let mut widths = HashMap::new();
    if let Some(array) = descendant
        .get_deref(b"W", doc)
        .ok()
        .and_then(|o| o.as_array().ok())
    {
        let mut i = 0;
        while i < array.len() {
            let Some(first) = deref(doc, &array[i]).and_then(number).and_then(code_of) else {
                break;
            };
            match array.get(i + 1).and_then(|o| deref(doc, o)) {
                Some(Object::Array(list)) => {
                    for (offset, width) in list.iter().enumerate() {
                        if let (Some(w), Ok(offset)) =
                            (deref(doc, width).and_then(number), u32::try_from(offset))
                        {
                            widths.insert(first + offset, w);
                        }
                    }
                    i += 2;
                }
                Some(last) => {
                    let (Some(last), Some(w)) = (
                        number(last).and_then(code_of),
                        array
                            .get(i + 2)
                            .and_then(|o| deref(doc, o))
                            .and_then(number),
                    ) else {
                        break;
                    };
                    for code in first..=last.min(first + 0xFFFF) {
                        widths.insert(code, w);
                    }
                    i += 3;
                }
                None => break,
            }
        }
    }
    let bold = descriptor_is_bold(doc, descendant) || descriptor_is_bold(doc, font);
    (widths, default, bold)
}
