//! A small interpreter of page content streams: it follows the text state and reports every
//! shown character with its position, width, size and weight.

use std::cell::Cell;
use std::collections::BTreeMap;

use lopdf::content::{Content, Operation};
use lopdf::{DecompressError, Dictionary, Document, Object, ObjectId};

use super::font::Font;

/// A shown piece of text: one character code, or a ligature the font maps to several letters.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Glyph {
    pub text: String,
    /// Left edge of the glyph in page space, in points.
    pub x0: f32,
    /// Right edge of the glyph's advance (without word or letter spacing).
    pub x1: f32,
    /// Distance of the baseline from the top of the page's coordinate system (larger is lower).
    pub y: f32,
    /// Font size in points as printed.
    pub size: f32,
    pub bold: bool,
}

type Matrix = [f32; 6];

const IDENTITY: Matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// `a` applied first, then `b`.
fn multiply(a: &Matrix, b: &Matrix) -> Matrix {
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4],
        a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}

fn translate(x: f32, y: f32) -> Matrix {
    [1.0, 0.0, 0.0, 1.0, x, y]
}

fn matrix_operands(operands: &[Object]) -> Option<Matrix> {
    let mut m = IDENTITY;
    if operands.len() < 6 {
        return None;
    }
    for (slot, operand) in m.iter_mut().zip(operands) {
        *slot = operand.as_float().ok()?;
    }
    Some(m)
}

struct TextState {
    tm: Matrix,
    line_matrix: Matrix,
    font: Option<Vec<u8>>,
    size: f32,
    char_spacing: f32,
    word_spacing: f32,
    scale: f32,
    leading: f32,
    rise: f32,
}

impl Default for TextState {
    fn default() -> Self {
        Self {
            tm: IDENTITY,
            line_matrix: IDENTITY,
            font: None,
            size: 0.0,
            char_spacing: 0.0,
            word_spacing: 0.0,
            scale: 1.0,
            leading: 0.0,
            rise: 0.0,
        }
    }
}

/// The fonts and form `XObject`s a content stream can name.
struct Scope<'a> {
    fonts: BTreeMap<Vec<u8>, Font<'a>>,
    forms: BTreeMap<Vec<u8>, ObjectId>,
}

/// Forms inside forms are followed this deep.
const MAX_FORM_DEPTH: usize = 6;

/// How much work reading one document may take, shared by its pages and every form they draw,
/// however deep: a form that draws itself many times uses up the budget instead of multiplying
/// the work, and a stream is unpacked only as far as the bytes left, so one that would unpack to
/// more is never held in memory. A resume needs a small part of it; a document that uses it up
/// is read no further, and [`Budget::ran_out`] says so.
pub(super) struct Budget {
    glyphs: Cell<usize>,
    operations: Cell<usize>,
    content_bytes: Cell<usize>,
    ran_out: Cell<bool>,
}

/// The most content one document's pages and forms may unpack to, together.
pub(super) const CONTENT_BYTES: usize = 64 * 1024 * 1024;

impl Budget {
    /// The budget of one document.
    pub(super) fn of_document() -> Self {
        Self::new(200_000, 2_000_000, CONTENT_BYTES)
    }

    pub(super) fn new(glyphs: usize, operations: usize, content_bytes: usize) -> Self {
        Self {
            glyphs: Cell::new(glyphs),
            operations: Cell::new(operations),
            content_bytes: Cell::new(content_bytes),
            ran_out: Cell::new(false),
        }
    }

    /// Takes `amount` from `left`; `false` when not that much is left, which ends the reading.
    fn spend(&self, left: &Cell<usize>, amount: usize) -> bool {
        let rest = left.get().checked_sub(amount);
        left.set(rest.unwrap_or(0));
        if rest.is_none() {
            self.ran_out.set(true);
        }
        rest.is_some()
    }

    fn glyph(&self) -> bool {
        self.spend(&self.glyphs, 1)
    }

    fn operation(&self) -> bool {
        self.spend(&self.operations, 1)
    }

    /// Unpacks a stream with `unpack`, which may produce at most the content bytes left, and
    /// takes what it produced from them. `None` when the stream cannot be read, or would unpack
    /// to more than is left, which ends the reading.
    fn content(&self, unpack: impl FnOnce(usize) -> lopdf::Result<Vec<u8>>) -> Option<Vec<u8>> {
        match unpack(self.content_bytes.get()) {
            Ok(content) => self
                .spend(&self.content_bytes, content.len())
                .then_some(content),
            Err(lopdf::Error::Decompress(DecompressError::MemoryLimitExceeded { .. })) => {
                self.content_bytes.set(0);
                self.ran_out.set(true);
                None
            }
            Err(_) => None,
        }
    }

    /// Whether anything is left to read with.
    fn left(&self) -> bool {
        self.glyphs.get() > 0 && self.operations.get() > 0 && self.content_bytes.get() > 0
    }

    /// Whether the reading stopped before the end because the budget ran out.
    pub(super) fn ran_out(&self) -> bool {
        self.ran_out.get()
    }
}

fn deref_dict<'a>(doc: &'a Document, object: &'a Object) -> Option<&'a Dictionary> {
    doc.dereference(object).ok()?.1.as_dict().ok()
}

impl<'a> Scope<'a> {
    /// The scope of a resource dictionary.
    fn new(doc: &'a Document, resources: &'a Dictionary) -> Self {
        let fonts = resources
            .get(b"Font")
            .ok()
            .and_then(|o| deref_dict(doc, o))
            .map_or_default(|dict| {
                dict.iter()
                    .filter_map(|(name, font)| {
                        deref_dict(doc, font).map(|d| (name.clone(), Font::new(doc, d)))
                    })
                    .collect()
            });
        let forms = resources
            .get(b"XObject")
            .ok()
            .and_then(|o| deref_dict(doc, o))
            .map_or_default(|dict| {
                dict.iter()
                    .filter_map(|(name, object)| {
                        object.as_reference().ok().map(|id| (name.clone(), id))
                    })
                    .collect()
            });
        Self { fonts, forms }
    }

    /// The scope of a page: its own resources and the ones it inherits.
    fn of_page(doc: &'a Document, page: ObjectId) -> Self {
        let mut scope = Self {
            fonts: BTreeMap::new(),
            forms: BTreeMap::new(),
        };
        let Ok((own, inherited)) = doc.get_page_resources(page) else {
            return scope;
        };
        let dictionaries = own.into_iter().chain(
            inherited
                .iter()
                .filter_map(|id| doc.get_dictionary(*id).ok()),
        );
        for resources in dictionaries {
            let found = Self::new(doc, resources);
            for (name, font) in found.fonts {
                scope.fonts.entry(name).or_insert(font);
            }
            for (name, id) in found.forms {
                scope.forms.entry(name).or_insert(id);
            }
        }
        scope
    }
}

struct Interpreter<'a, 'f> {
    doc: &'a Document,
    scope: &'f Scope<'a>,
    budget: &'f Budget,
    depth: usize,
    ctm: Matrix,
    stack: Vec<Matrix>,
    text: TextState,
    glyphs: Vec<Glyph>,
}

impl Interpreter<'_, '_> {
    fn next_line(&mut self, tx: f32, ty: f32) {
        self.text.line_matrix = multiply(&translate(tx, ty), &self.text.line_matrix);
        self.text.tm = self.text.line_matrix;
    }

    fn show(&mut self, bytes: &[u8]) {
        let Some(font) = self
            .text
            .font
            .as_ref()
            .and_then(|name| self.scope.fonts.get(name))
        else {
            return;
        };
        for code in font.codes(bytes) {
            let state = &self.text;
            let trm = multiply(
                &multiply(
                    &[
                        state.size * state.scale,
                        0.0,
                        0.0,
                        state.size,
                        0.0,
                        state.rise,
                    ],
                    &state.tm,
                ),
                &self.ctm,
            );
            let page_matrix = multiply(&state.tm, &self.ctm);
            let advance = code.width / 1000.0 * state.size;
            let horizontal = (page_matrix[0].powi(2) + page_matrix[1].powi(2)).sqrt();
            let vertical = (page_matrix[2].powi(2) + page_matrix[3].powi(2)).sqrt();
            let rotated = page_matrix[1].abs() > 0.1 * page_matrix[0].abs().max(f32::EPSILON);
            if !code.text.is_empty() && !rotated && !code.text.trim().is_empty() {
                if !self.budget.glyph() {
                    return;
                }
                self.glyphs.push(Glyph {
                    text: code.text.clone(),
                    x0: trm[4],
                    x1: trm[4] + advance * state.scale * horizontal,
                    y: -trm[5],
                    size: state.size * vertical,
                    bold: font.bold,
                });
            } else if !code.text.is_empty() && !rotated {
                // A space: it only separates words, which the geometry finds again.
            }
            let spacing = state.char_spacing
                + if code.is_space {
                    state.word_spacing
                } else {
                    0.0
                };
            let tx = (advance + spacing) * state.scale;
            self.text.tm = multiply(&translate(tx, 0.0), &self.text.tm);
        }
    }

    /// Runs a form `XObject`: its content is drawn with its own matrix and resources.
    fn form(&mut self, name: &[u8]) {
        if self.depth >= MAX_FORM_DEPTH {
            return;
        }
        if !self.budget.left() {
            self.budget.ran_out.set(true);
            return;
        }
        let Some(id) = self.scope.forms.get(name) else {
            return;
        };
        let Ok(Object::Stream(stream)) = self.doc.get_object(*id) else {
            return;
        };
        if stream.dict.get(b"Subtype").and_then(Object::as_name).ok() != Some(b"Form") {
            return;
        }
        let matrix = stream
            .dict
            .get(b"Matrix")
            .ok()
            .and_then(|o| o.as_array().ok())
            .and_then(|a| matrix_operands(a))
            .unwrap_or(IDENTITY);
        let Some(content) = self
            .budget
            .content(|left| stream.decompressed_content_with_limit(left))
        else {
            return;
        };
        let Ok(Content { operations }) = Content::decode(&content) else {
            return;
        };
        let own = stream
            .dict
            .get(b"Resources")
            .ok()
            .and_then(|o| deref_dict(self.doc, o))
            .map(|resources| Scope::new(self.doc, resources));
        let mut inner = Interpreter {
            doc: self.doc,
            scope: own.as_ref().unwrap_or(self.scope),
            budget: self.budget,
            depth: self.depth + 1,
            ctm: multiply(&matrix, &self.ctm),
            stack: Vec::new(),
            text: TextState::default(),
            glyphs: Vec::new(),
        };
        inner.run(&operations);
        self.glyphs.append(&mut inner.glyphs);
    }

    /// Runs `operations` while the budget lasts.
    fn run(&mut self, operations: &[Operation]) {
        for operation in operations {
            if !self.budget.operation() {
                return;
            }
            self.operation(operation);
        }
    }

    fn operation(&mut self, op: &Operation) {
        let n = |i: usize| op.operands.get(i).and_then(|o| o.as_float().ok());
        match op.operator.as_str() {
            "Do" => {
                if let Some(Ok(name)) = op.operands.first().map(Object::as_name) {
                    self.form(name);
                }
            }
            "q" => self.stack.push(self.ctm),
            "Q" => {
                if let Some(ctm) = self.stack.pop() {
                    self.ctm = ctm;
                }
            }
            "cm" => {
                if let Some(m) = matrix_operands(&op.operands) {
                    self.ctm = multiply(&m, &self.ctm);
                }
            }
            "BT" => {
                self.text.tm = IDENTITY;
                self.text.line_matrix = IDENTITY;
            }
            "Tf" => {
                if let Some(Ok(name)) = op.operands.first().map(Object::as_name) {
                    self.text.font = Some(name.to_vec());
                }
                self.text.size = n(1).unwrap_or(self.text.size);
            }
            "Tc" => self.text.char_spacing = n(0).unwrap_or(0.0),
            "Tw" => self.text.word_spacing = n(0).unwrap_or(0.0),
            "Tz" => self.text.scale = n(0).unwrap_or(100.0) / 100.0,
            "TL" => self.text.leading = n(0).unwrap_or(0.0),
            "Ts" => self.text.rise = n(0).unwrap_or(0.0),
            "Td" => self.next_line(n(0).unwrap_or(0.0), n(1).unwrap_or(0.0)),
            "TD" => {
                self.text.leading = -n(1).unwrap_or(0.0);
                self.next_line(n(0).unwrap_or(0.0), n(1).unwrap_or(0.0));
            }
            "Tm" => {
                if let Some(m) = matrix_operands(&op.operands) {
                    self.text.tm = m;
                    self.text.line_matrix = m;
                }
            }
            "T*" => self.next_line(0.0, -self.text.leading),
            "Tj" => {
                if let Some(Ok(bytes)) = op.operands.first().map(Object::as_str) {
                    self.show(bytes);
                }
            }
            "'" => {
                self.next_line(0.0, -self.text.leading);
                if let Some(Ok(bytes)) = op.operands.first().map(Object::as_str) {
                    self.show(bytes);
                }
            }
            "\"" => {
                self.text.word_spacing = n(0).unwrap_or(0.0);
                self.text.char_spacing = n(1).unwrap_or(0.0);
                self.next_line(0.0, -self.text.leading);
                if let Some(Ok(bytes)) = op.operands.get(2).map(Object::as_str) {
                    self.show(bytes);
                }
            }
            "TJ" => {
                let Some(Ok(array)) = op.operands.first().map(Object::as_array) else {
                    return;
                };
                for item in array {
                    match item {
                        Object::String(bytes, _) => self.show(bytes),
                        other => {
                            if let Ok(adjust) = other.as_float() {
                                let tx = -adjust / 1000.0 * self.text.size * self.text.scale;
                                self.text.tm = multiply(&translate(tx, 0.0), &self.text.tm);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

/// Every character a page shows, in the order the content stream shows it, as far as `budget`
/// reaches.
pub(super) fn page_glyphs(doc: &Document, page: ObjectId, budget: &Budget) -> Vec<Glyph> {
    let scope = Scope::of_page(doc, page);
    let Some(content) = budget.content(|left| doc.get_page_content_with_limit(page, left)) else {
        return Vec::new();
    };
    let Ok(Content { operations }) = Content::decode(&content) else {
        return Vec::new();
    };
    let mut interpreter = Interpreter {
        doc,
        scope: &scope,
        budget,
        depth: 0,
        ctm: IDENTITY,
        stack: Vec::new(),
        text: TextState::default(),
        glyphs: Vec::new(),
    };
    interpreter.run(&operations);
    interpreter.glyphs
}

#[cfg(test)]
mod tests {
    use lopdf::{Stream, dictionary};

    use super::*;

    /// A page that shows "Jane" and then a form that shows "x" and draws itself 20 times: read in
    /// full that is 20^6 forms.
    fn self_drawing_form() -> (Document, ObjectId) {
        let mut doc = Document::with_version("1.5");
        let font = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
            "Encoding" => "WinAnsiEncoding",
        });
        let form = doc.new_object_id();
        let mut operations = vec![
            Operation::new("BT", vec![]),
            Operation::new("Tf", vec!["F1".into(), 10.into()]),
            Operation::new("Tj", vec![Object::string_literal("x")]),
            Operation::new("ET", vec![]),
        ];
        operations.extend((0..20).map(|_| Operation::new("Do", vec!["Fm".into()])));
        let resources = dictionary! {
            "Font" => dictionary! { "F1" => font },
            "XObject" => dictionary! { "Fm" => form },
        };
        doc.objects.insert(
            form,
            Object::Stream(Stream::new(
                dictionary! {
                    "Type" => "XObject",
                    "Subtype" => "Form",
                    "Resources" => resources.clone(),
                },
                Content { operations }.encode().unwrap(),
            )),
        );
        let page_content = Content {
            operations: vec![
                Operation::new("BT", vec![]),
                Operation::new("Tf", vec!["F1".into(), 10.into()]),
                Operation::new("Tj", vec![Object::string_literal("Jane")]),
                Operation::new("ET", vec![]),
                Operation::new("Do", vec!["Fm".into()]),
            ],
        };
        let content = doc.add_object(Stream::new(dictionary! {}, page_content.encode().unwrap()));
        let pages = doc.new_object_id();
        let page = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages,
            "Contents" => content,
            "Resources" => resources,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
        });
        doc.objects.insert(
            pages,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![page.into()],
                "Count" => 1,
            }),
        );
        (doc, page)
    }

    #[test]
    fn forms_that_draw_themselves_share_one_budget_with_the_page() {
        let (doc, page) = self_drawing_form();
        let budget = Budget::new(500, 5_000, 1 << 20);
        let glyphs = page_glyphs(&doc, page, &budget);
        assert!(glyphs.len() <= 500, "{} glyphs", glyphs.len());
        assert_eq!(
            glyphs
                .iter()
                .take(4)
                .map(|g| g.text.as_str())
                .collect::<String>(),
            "Jane"
        );
        assert!(!budget.left());
        assert!(budget.ran_out());
    }

    #[test]
    fn a_stream_that_unpacks_to_more_than_is_left_is_not_read() {
        let (mut doc, page) = self_drawing_form();
        let text = Content {
            operations: vec![
                Operation::new("BT", vec![]),
                Operation::new("Tf", vec!["F1".into(), 10.into()]),
                Operation::new("Tj", vec![Object::string_literal("x".repeat(4_000))]),
                Operation::new("ET", vec![]),
            ],
        };
        let mut stream = Stream::new(dictionary! {}, text.encode().unwrap());
        stream.compress().unwrap();
        assert!(
            stream.content.len() < 1_000,
            "{} bytes",
            stream.content.len()
        );
        let content = doc.add_object(stream);
        doc.get_dictionary_mut(page)
            .unwrap()
            .set("Contents", content);
        let budget = Budget::new(500_000, 5_000, 1_000);
        assert_eq!(page_glyphs(&doc, page, &budget), []);
        assert!(budget.ran_out());
    }

    #[test]
    fn a_page_read_after_the_budget_ran_out_shows_nothing() {
        let (doc, page) = self_drawing_form();
        let budget = Budget::new(500, 5_000, 1 << 20);
        page_glyphs(&doc, page, &budget);
        assert_eq!(page_glyphs(&doc, page, &budget), []);
    }
}
