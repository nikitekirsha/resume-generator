//! Reading a written PDF back with `lopdf`.

// PDF numbers are small and well-formed in files this crate wrote, so the casts cannot narrow.
#![allow(
    dead_code,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]

use std::collections::HashMap;

use lopdf::{Dictionary, Document, Object};

/// Follows references until a direct object.
pub fn resolve<'a>(doc: &'a Document, object: &'a Object) -> &'a Object {
    match object {
        Object::Reference(id) => doc.get_object(*id).expect("dangling reference"),
        other => other,
    }
}

pub fn dict<'a>(doc: &'a Document, object: &'a Object) -> &'a Dictionary {
    match resolve(doc, object) {
        Object::Dictionary(dict) => dict,
        Object::Stream(stream) => &stream.dict,
        other => panic!("not a dictionary: {other:?}"),
    }
}

fn number(object: &Object) -> f32 {
    match object {
        Object::Integer(i) => *i as f32,
        Object::Real(r) => *r,
        other => panic!("not a number: {other:?}"),
    }
}

/// Whether `key` of the dictionary is the name `value`.
pub fn is_named(dict: &Dictionary, key: &[u8], value: &[u8]) -> bool {
    dict.get(key)
        .and_then(Object::as_name)
        .is_ok_and(|name| name == value)
}

/// Every font dictionary in the file.
pub fn fonts(doc: &Document) -> Vec<&Dictionary> {
    doc.objects
        .values()
        .filter_map(|object| match object {
            Object::Dictionary(dict) if is_named(dict, b"Type", b"Font") => Some(dict),
            _ => None,
        })
        .collect()
}

pub fn subtype(dict: &Dictionary) -> &[u8] {
    dict.get(b"Subtype")
        .and_then(Object::as_name)
        .unwrap_or(b"")
}

/// The extracted text of page 1, trimmed, without empty lines.
pub fn extracted_lines(doc: &Document) -> Vec<String> {
    let pages: Vec<u32> = doc.get_pages().keys().copied().collect();
    doc.extract_text(&pages)
        .expect("text extraction")
        .lines()
        .map(|line| line.trim().to_owned())
        .filter(|line| !line.is_empty())
        .collect()
}

/// One shown string: where its glyphs sit according to the content stream.
#[derive(Debug, Clone, PartialEq)]
pub struct ShownRun {
    pub baseline: f32,
    pub xs: Vec<f32>,
}

/// Glyph origins of every `TJ`/`Tj` of a page, computed from the text matrix, the font size, the
/// widths in the font's `/W` array and the `TJ` adjustments.
pub fn shown_runs(doc: &Document, page_number: u32) -> Vec<ShownRun> {
    let page_id = doc.get_pages()[&page_number];
    let fonts = doc.get_page_fonts(page_id).expect("page fonts");
    let widths: HashMap<Vec<u8>, (HashMap<u16, f32>, f32)> = fonts
        .into_iter()
        .map(|(name, font)| (name, cid_widths(doc, font)))
        .collect();
    let content = doc
        .get_and_decode_page_content(page_id)
        .expect("page content");
    let mut size = 0.0;
    let mut font_name = Vec::new();
    let mut matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    let mut runs = Vec::new();
    for operation in &content.operations {
        match operation.operator.as_str() {
            "Tf" => {
                font_name = operation.operands[0].as_name().unwrap().to_vec();
                size = number(&operation.operands[1]);
            }
            "Tm" => {
                for (slot, operand) in matrix.iter_mut().zip(&operation.operands) {
                    *slot = number(operand);
                }
            }
            "TJ" | "Tj" => {
                let (table, default) = &widths[&font_name];
                let mut x = matrix[4];
                let mut xs = Vec::new();
                let parts = match &operation.operands[0] {
                    Object::Array(parts) => parts.clone(),
                    single => vec![single.clone()],
                };
                for part in &parts {
                    match part {
                        Object::String(bytes, _) => {
                            for pair in bytes.chunks(2) {
                                let cid = u16::from_be_bytes([pair[0], pair[1]]);
                                xs.push(x);
                                x += table.get(&cid).unwrap_or(default) / 1000.0 * size;
                            }
                        }
                        adjustment => x -= number(adjustment) / 1000.0 * size,
                    }
                }
                runs.push(ShownRun {
                    baseline: matrix[5],
                    xs,
                });
            }
            _ => {}
        }
    }
    runs
}

/// Glyph widths by CID of a Type 0 font and the default width.
fn cid_widths(doc: &Document, font: &Dictionary) -> (HashMap<u16, f32>, f32) {
    let descendants = resolve(doc, font.get(b"DescendantFonts").unwrap())
        .as_array()
        .unwrap();
    let cid_font = dict(doc, &descendants[0]);
    let default = cid_font.get(b"DW").map_or(1000.0, number);
    let mut table = HashMap::new();
    if let Ok(w) = cid_font.get(b"W") {
        let entries = resolve(doc, w).as_array().unwrap();
        let mut index = 0;
        while index < entries.len() {
            let first = number(&entries[index]) as u16;
            match resolve(doc, &entries[index + 1]) {
                Object::Array(list) => {
                    for (offset, width) in list.iter().enumerate() {
                        table.insert(first + offset as u16, number(width));
                    }
                    index += 2;
                }
                last => {
                    let last = number(last) as u16;
                    let width = number(&entries[index + 2]);
                    for cid in first..=last {
                        table.insert(cid, width);
                    }
                    index += 3;
                }
            }
        }
    }
    (table, default)
}
