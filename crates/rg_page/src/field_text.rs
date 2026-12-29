//! The text of the field being edited on the page, with its selection and the text an input
//! method is composing, and the moves of the caret over the page's lines.

use std::ops::Range;

use rg_model::{StyledText, TextStyle};
use rg_scene::hit::{TextPosition, hit_test, line_edge, line_move, offset_near};
use rg_scene::{Document, Point, SourceTarget};

use crate::text;

/// A move of the caret.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    /// A character to the left.
    Left,
    /// A character to the right.
    Right,
    /// A word to the left.
    WordLeft,
    /// A word to the right.
    WordRight,
    /// The start of the line.
    LineStart,
    /// The end of the line.
    LineEnd,
    /// The line above.
    Up,
    /// The line below.
    Down,
    /// The start of the field.
    Start,
    /// The end of the field.
    End,
}

/// What a delete key takes away when nothing is selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deletion {
    /// The character before the caret.
    Backward,
    /// The character after the caret.
    Forward,
    /// The word before the caret.
    WordBackward,
    /// The word after the caret.
    WordForward,
    /// Everything between the start of the line and the caret.
    ToLineStart,
}

/// Where the field is on the laid-out page: the document and the source its runs show.
#[derive(Clone, Copy)]
pub struct FieldOnPage<'a> {
    /// The laid-out pages.
    pub document: &'a Document,
    /// What the field's runs show.
    pub target: &'a SourceTarget,
}

impl FieldOnPage<'_> {
    /// The position in the field nearest to `point` (points from the corner of page `page`).
    pub fn offset_near(&self, page: usize, point: Point) -> Option<usize> {
        offset_near(self.document, self.target, page, point).map(to_usize)
    }

    /// The position under `point` when it is this field's text.
    pub fn offset_at(&self, page: usize, point: Point) -> Option<usize> {
        hit_test(self.document, page, point)
            .filter(|hit| &hit.target == self.target)
            .map(|hit| to_usize(hit.offset))
    }

    /// The page and rectangle of the caret before byte `offset`.
    pub fn caret(&self, offset: usize) -> Option<(usize, rg_scene::Rect)> {
        rg_scene::hit::caret(
            self.document,
            &TextPosition {
                target: self.target.clone(),
                offset: to_u32(offset),
            },
        )
    }

    /// Every line of the field's text, blank ones included, with their pages; the hint of an
    /// empty field is not its text.
    pub fn lines(&self) -> Vec<(usize, rg_scene::Rect)> {
        rg_scene::hit::runs_of(self.document, self.target)
            .filter(|(_, run)| {
                run.source
                    .as_ref()
                    .is_some_and(|source| !source.placeholder)
            })
            .map(|(page, run)| (page, run.bounds()))
            .collect()
    }

    /// The rectangles of the text `range`, one per line, with their pages.
    pub fn range(&self, range: &Range<usize>) -> Vec<(usize, rg_scene::Rect)> {
        rg_scene::hit::selection(
            self.document,
            self.target,
            to_u32(range.start),
            to_u32(range.end),
        )
    }
}

/// The text of a field as the person sees it while editing, ahead of the page while the page
/// is laid out again. The selection runs from `anchor`, the end that stays, to `head`, where
/// the caret is; `marked` is the text an input method is composing. Offsets are bytes.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FieldText {
    text: StyledText,
    anchor: usize,
    head: usize,
    marked: Option<Range<usize>>,
    /// The x the caret keeps while it moves up and down through lines of different lengths.
    goal: Option<f32>,
    /// Whether what is typed next is bold, when bold was switched at the caret.
    typing_bold: Option<bool>,
}

impl FieldText {
    /// `text` with the selection `selection`, which is kept within the text.
    pub fn new(text: impl Into<StyledText>, selection: Range<usize>) -> Self {
        let mut field = Self {
            text: text.into(),
            ..Self::default()
        };
        field.select(selection.start, selection.end);
        field
    }

    /// The text.
    pub fn text(&self) -> &StyledText {
        &self.text
    }

    /// The selection from its start to its end, whichever way it was made.
    pub fn selection(&self) -> Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }

    /// Where the caret is: the moving end of the selection.
    pub fn head(&self) -> usize {
        self.head
    }

    /// The end of the selection that stays when it is extended.
    pub fn anchor(&self) -> usize {
        self.anchor
    }

    /// Whether the selection is empty.
    pub fn is_collapsed(&self) -> bool {
        self.anchor == self.head
    }

    /// The text being composed by an input method.
    pub fn marked(&self) -> Option<Range<usize>> {
        self.marked.clone()
    }

    /// The selected text with its styles.
    pub fn selected(&self) -> StyledText {
        self.text.slice(self.selection()).unwrap_or_default()
    }

    /// Whether the selected text is bold, or what is typed at the caret would be.
    pub fn is_bold(&self) -> bool {
        let selection = self.selection();
        if selection.is_empty() {
            self.typing_style(&selection).bold
        } else {
            self.text.is_bold(&selection)
        }
    }

    /// Makes the selected text bold, or no longer bold; with nothing selected, what is typed
    /// next. Returns whether the text changed.
    pub fn toggle_bold(&mut self) -> bool {
        let selection = self.selection();
        let bold = !self.is_bold();
        if selection.is_empty() {
            self.typing_bold = Some(bold);
            return false;
        }
        self.text.set_bold(&selection, bold);
        true
    }

    /// The address of the first link the selection touches.
    pub fn link(&self) -> Option<&str> {
        self.text
            .link_in(&self.selection())
            .map(|(_, address)| address)
    }

    /// Links the selected text to `address`, or takes its links away. A selection inside a link
    /// means the whole link.
    pub fn set_link(&mut self, address: Option<&str>) {
        let selection = self.selection();
        let range = self
            .text
            .link_in(&selection)
            .map(|(link, _)| link)
            .filter(|link| {
                address.is_none() || link.start <= selection.start && selection.end <= link.end
            })
            .map_or(selection.clone(), |link| {
                link.start.min(selection.start)..link.end.max(selection.end)
            });
        self.text.set_link(&range, address);
    }

    /// The style of text typed over `range`.
    fn typing_style(&self, range: &Range<usize>) -> TextStyle {
        let mut style = self.text.typing_style(range);
        style.bold = self.typing_bold.unwrap_or(style.bold);
        style
    }

    /// Selects from `anchor` to `head`, both kept within the text and on character boundaries;
    /// composing ends.
    pub fn select(&mut self, anchor: usize, head: usize) {
        self.anchor = self.boundary(anchor);
        self.head = self.boundary(head);
        self.marked = None;
        self.goal = None;
        self.typing_bold = None;
    }

    /// Puts the caret at `at` with nothing selected.
    pub fn collapse(&mut self, at: usize) {
        self.select(at, at);
    }

    /// Takes `text` as the field's text after it changed elsewhere (an undo); the caret stays
    /// where it was as far as the new text allows.
    pub fn reset(&mut self, text: StyledText) {
        let at = self.head;
        self.text = text;
        self.collapse(at);
    }

    /// Replaces `range` with `with`, in the style typing there has, and puts the caret after it.
    pub fn replace(&mut self, range: Range<usize>, with: &str) {
        let range = self.boundary(range.start)..self.boundary(range.end);
        let mut typed = StyledText::default();
        typed.push(with, self.typing_style(&range));
        self.replace_styled(range, &typed);
    }

    /// Replaces `range` with `with`, styles and all, and puts the caret after it.
    pub fn replace_styled(&mut self, range: Range<usize>, with: &StyledText) {
        let range = self.boundary(range.start)..self.boundary(range.end);
        self.text.replace(range.clone(), with);
        self.collapse(range.start + with.len());
    }

    /// Replaces the selection with `with`.
    pub fn replace_selection(&mut self, with: &str) {
        self.replace(self.selection(), with);
    }

    /// Deletes what `deletion` names, or the selection when there is one. Returns whether the
    /// text changed.
    pub fn delete(&mut self, deletion: Deletion, field: Option<FieldOnPage<'_>>) -> bool {
        if !self.is_collapsed() {
            self.replace_selection("");
            return true;
        }
        let at = self.head;
        let other = match deletion {
            Deletion::Backward => text::previous_character(&self.text, at),
            Deletion::Forward => text::next_character(&self.text, at),
            Deletion::WordBackward => text::previous_word_start(&self.text, at),
            Deletion::WordForward => text::next_word_end(&self.text, at),
            Deletion::ToLineStart => line_edge_of(field, at, false).unwrap_or(0),
        };
        if other == at {
            return false;
        }
        self.replace(at.min(other)..at.max(other), "");
        true
    }

    /// Moves the caret as `motion` says; with `extend` the selection grows from its anchor.
    /// Left and right without `extend` first collapse a selection to its side.
    pub fn move_caret(&mut self, motion: Motion, extend: bool, field: Option<FieldOnPage<'_>>) {
        let selection = self.selection();
        if !extend && !self.is_collapsed() && matches!(motion, Motion::Left | Motion::Right) {
            let at = if motion == Motion::Left {
                selection.start
            } else {
                selection.end
            };
            self.collapse(at);
            return;
        }
        let at = self.head;
        let mut goal = None;
        let to = match motion {
            Motion::Left => text::previous_character(&self.text, at),
            Motion::Right => text::next_character(&self.text, at),
            Motion::WordLeft => text::previous_word_start(&self.text, at),
            Motion::WordRight => text::next_word_end(&self.text, at),
            Motion::LineStart => line_edge_of(field, at, false).unwrap_or(0),
            Motion::LineEnd => line_edge_of(field, at, true).unwrap_or(self.text.len()),
            Motion::Start => 0,
            Motion::End => self.text.len(),
            Motion::Up | Motion::Down => {
                let down = motion == Motion::Down;
                let edge = if down { self.text.len() } else { 0 };
                let moved = field.and_then(|field| {
                    line_move(field.document, field.target, to_u32(at), down, self.goal)
                });
                goal = moved.map(|moved| moved.goal);
                moved.and_then(|moved| moved.offset).map_or(edge, to_usize)
            }
        };
        let anchor = if extend { self.anchor } else { to };
        self.select(anchor, to);
        self.goal = goal;
    }

    /// Selects the whole text.
    pub fn select_all(&mut self) {
        self.select(0, self.text.len());
    }

    /// What `clicks` presses at `at` select: the caret there, the word around it, or the whole
    /// text.
    pub fn click(&mut self, at: usize, clicks: usize) {
        match clicks {
            0 | 1 => self.collapse(at),
            2 => {
                let word = text::word_at(&self.text, self.boundary(at));
                self.select(word.start, word.end);
            }
            _ => self.select_all(),
        }
    }

    /// The text of the UTF-16 `range`, the unit input methods count in; `adjusted` gets the
    /// range actually returned.
    pub fn text_for_utf16(
        &self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
    ) -> String {
        let bytes = self.range_from_utf16(&range);
        *adjusted = Some(self.range_to_utf16(&bytes));
        self.text[bytes].to_owned()
    }

    /// Inserts `text` in place of the UTF-16 `range`, or of the text being composed, or of the
    /// selection; composing ends.
    pub fn insert(&mut self, range: Option<Range<usize>>, text: &str) {
        let range = self.input_range(range);
        self.replace(range, text);
    }

    /// Puts the input method's `text` in place of the UTF-16 `range`, or of the text being
    /// composed, or of the selection, and marks it as composed; `selected` is the selection
    /// within `text` in UTF-16 units (the caret after it when `None`).
    pub fn compose(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
    ) {
        let range = self.input_range(range);
        self.replace(range.clone(), text);
        let start = range.start;
        if !text.is_empty() {
            self.marked = Some(start..start + text.len());
        }
        if let Some(selected) = selected {
            let inside = |unit: usize| start + utf16_to_byte(text, unit);
            self.anchor = inside(selected.start);
            self.head = inside(selected.end);
        }
    }

    /// Ends composing and keeps the composed text.
    pub fn unmark(&mut self) {
        self.marked = None;
    }

    /// `range` in bytes as UTF-16 units.
    pub fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.to_utf16(range.start)..self.to_utf16(range.end)
    }

    /// The UTF-16 `range` in bytes.
    pub fn range_from_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.from_utf16(range.start)..self.from_utf16(range.end)
    }

    /// Byte `offset` as UTF-16 units.
    pub fn to_utf16(&self, offset: usize) -> usize {
        self.text[..self.boundary(offset)].encode_utf16().count()
    }

    /// UTF-16 `units` from the start as a byte offset.
    pub fn from_utf16(&self, units: usize) -> usize {
        utf16_to_byte(&self.text, units)
    }

    fn input_range(&self, range: Option<Range<usize>>) -> Range<usize> {
        range
            .map(|range| self.range_from_utf16(&range))
            .or_else(|| self.marked.clone())
            .unwrap_or_else(|| self.selection())
    }

    /// `at` within the text, moved back to a character boundary.
    fn boundary(&self, at: usize) -> usize {
        let mut at = at.min(self.text.len());
        while !self.text.is_char_boundary(at) {
            at -= 1;
        }
        at
    }
}

/// The start (`end` false) or the end of the line of `field` that holds `at`.
fn line_edge_of(field: Option<FieldOnPage<'_>>, at: usize, end: bool) -> Option<usize> {
    let field = field?;
    line_edge(field.document, field.target, to_u32(at), end).map(to_usize)
}

/// The byte offset after `units` UTF-16 units of `text`, or its length.
fn utf16_to_byte(text: &str, units: usize) -> usize {
    let mut counted = 0;
    for (offset, character) in text.char_indices() {
        if counted >= units {
            return offset;
        }
        counted += character.len_utf16();
    }
    text.len()
}

/// A scene offset, which fits any field's text.
fn to_usize(offset: u32) -> usize {
    usize::try_from(offset).unwrap_or(usize::MAX)
}

/// A text offset as the scene counts it; texts of fields are far below 4 GB.
fn to_u32(offset: usize) -> u32 {
    u32::try_from(offset).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_replaces_the_selection_and_leaves_the_caret_after_it() {
        let mut field = FieldText::new("Led a team", 4..5);
        field.insert(None, "the");
        assert_eq!(field.text().as_str(), "Led the team");
        assert_eq!(field.selection(), 7..7);
    }

    #[test]
    fn composed_text_is_replaced_by_the_committed_text_once() {
        let mut field = FieldText::new("Tokyo ", 6..6);
        field.compose(None, "とう", None);
        assert_eq!(field.marked(), Some(6..12));
        field.compose(None, "東", None);
        assert_eq!(field.text().as_str(), "Tokyo 東");
        field.insert(None, "東京");
        assert_eq!(field.text().as_str(), "Tokyo 東京");
        assert_eq!(field.marked(), None);
        assert_eq!(field.to_utf16(field.head()), 8);
    }

    #[test]
    fn utf16_ranges_map_to_bytes_and_back() {
        let field = FieldText::new("a😀b", 0..0);
        assert_eq!(field.range_from_utf16(&(1..3)), 1..5);
        assert_eq!(field.range_to_utf16(&(1..5)), 1..3);
        let mut adjusted = None;
        assert_eq!(field.text_for_utf16(3..4, &mut adjusted), "b");
        assert_eq!(adjusted, Some(3..4));
    }

    #[test]
    fn left_and_right_collapse_a_selection_before_they_move() {
        let mut field = FieldText::new("abcdef", 2..4);
        field.move_caret(Motion::Left, false, None);
        assert_eq!(field.selection(), 2..2);
        field.move_caret(Motion::WordRight, true, None);
        assert_eq!(field.selection(), 2..6);
        assert_eq!(field.anchor(), 2);
        field.move_caret(Motion::Right, false, None);
        assert_eq!(field.selection(), 6..6);
    }

    #[test]
    fn deleting_takes_the_selection_or_the_character_before() {
        let mut field = FieldText::new("Led a team", 10..10);
        assert!(field.delete(Deletion::WordBackward, None));
        assert_eq!(field.text().as_str(), "Led a ");
        assert!(field.delete(Deletion::Backward, None));
        assert_eq!(field.text().as_str(), "Led a");
        field.collapse(0);
        assert!(
            !field.delete(Deletion::Backward, None),
            "nothing before the start"
        );
    }

    fn bold(text: &str, range: Range<usize>) -> StyledText {
        let mut styled = StyledText::from(text);
        styled.set_bold(&range, true);
        styled
    }

    #[test]
    fn bold_is_switched_on_and_off_for_the_selection_which_stays_selected() {
        let mut field = FieldText::new("Cut costs", 4..9);
        assert!(field.toggle_bold());
        assert_eq!(field.text(), &bold("Cut costs", 4..9));
        assert!(field.is_bold());
        assert_eq!(field.selection(), 4..9);
        assert!(field.toggle_bold());
        assert_eq!(field.text(), &StyledText::from("Cut costs"));
    }

    #[test]
    fn bold_switched_at_the_caret_goes_to_what_is_typed_next() {
        let mut field = FieldText::new("Cut ", 4..4);
        assert!(!field.toggle_bold(), "the text itself stays");
        field.insert(None, "c");
        field.insert(None, "osts");
        assert_eq!(field.text(), &bold("Cut costs", 4..9));
        field.toggle_bold();
        field.insert(None, " now");
        assert_eq!(field.text(), &bold("Cut costs now", 4..9));
        field.toggle_bold();
        field.collapse(1);
        assert!(!field.is_bold(), "moving the caret forgets the switch");
    }

    #[test]
    fn a_link_is_set_on_the_selection_and_changed_and_removed_as_a_whole() {
        let mut field = FieldText::new("See my site now", 4..11);
        field.set_link(Some("alex.dev"));
        field.select(7, 8);
        assert_eq!(field.link(), Some("alex.dev"));
        field.set_link(Some("alex.io"));
        assert_eq!(field.text().link_in(&(4..5)), Some((4..11, "alex.io")));
        field.set_link(None);
        assert_eq!(field.text(), &StyledText::from("See my site now"));
    }

    #[test]
    fn clicks_select_a_caret_a_word_or_everything() {
        let mut field = FieldText::new("Built a pipeline", 0..0);
        field.click(10, 2);
        assert_eq!(field.selected().as_str(), "pipeline");
        field.click(3, 3);
        assert_eq!(field.selection(), 0..16);
        field.click(3, 1);
        assert_eq!(field.selection(), 3..3);
    }
}
