//! The keys of editing text on the page: moving the caret, selecting, deleting and the
//! clipboard. The keys that mean something for the document (Return, Tab) are the
//! application's.

use gpui_kit::{Action, actions};

use crate::field_text::{Deletion, Motion};

actions!(
    page_text,
    [
        /// Selects the whole text of the field.
        SelectAll,
        /// Copies the selection.
        Copy,
        /// Copies the selection and deletes it.
        Cut,
        /// Inserts the text on the clipboard.
        Paste,
    ]
);

/// Moves the caret; with `select` the selection grows instead.
#[derive(Debug, Clone, PartialEq, Action)]
#[action(namespace = page_text, no_json)]
pub struct MoveCaret {
    /// Where to.
    pub to: Motion,
    /// Whether the selection grows.
    pub select: bool,
}

/// Deletes the selection, or what the key names when nothing is selected.
#[derive(Debug, Clone, PartialEq, Action)]
#[action(namespace = page_text, no_json)]
pub struct Delete(pub Deletion);

/// The default keys of editing text: on a Mac ⌥ moves and deletes by word and ⌘ by line and to
/// the ends of the field; elsewhere Ctrl moves and deletes by word and goes to the ends.
pub fn text_keys() -> Vec<(&'static str, Box<dyn Action>)> {
    let mut keys = shared_keys();
    keys.extend(if cfg!(target_os = "macos") {
        mac_keys()
    } else {
        other_keys()
    });
    keys
}

fn moves(
    keys: &'static str,
    selecting: &'static str,
    to: Motion,
) -> [(&'static str, Box<dyn Action>); 2] {
    [
        (keys, Box::new(MoveCaret { to, select: false })),
        (selecting, Box::new(MoveCaret { to, select: true })),
    ]
}

fn shared_keys() -> Vec<(&'static str, Box<dyn Action>)> {
    let mut keys: Vec<(&'static str, Box<dyn Action>)> = vec![
        ("backspace", Box::new(Delete(Deletion::Backward))),
        ("shift-backspace", Box::new(Delete(Deletion::Backward))),
        ("delete", Box::new(Delete(Deletion::Forward))),
        ("secondary-a", Box::new(SelectAll)),
        ("secondary-c", Box::new(Copy)),
        ("secondary-x", Box::new(Cut)),
        ("secondary-v", Box::new(Paste)),
    ];
    keys.extend(moves("left", "shift-left", Motion::Left));
    keys.extend(moves("right", "shift-right", Motion::Right));
    keys.extend(moves("up", "shift-up", Motion::Up));
    keys.extend(moves("down", "shift-down", Motion::Down));
    keys.extend(moves("home", "shift-home", Motion::LineStart));
    keys.extend(moves("end", "shift-end", Motion::LineEnd));
    keys
}

fn mac_keys() -> Vec<(&'static str, Box<dyn Action>)> {
    let mut keys: Vec<(&'static str, Box<dyn Action>)> = vec![
        ("alt-backspace", Box::new(Delete(Deletion::WordBackward))),
        ("alt-delete", Box::new(Delete(Deletion::WordForward))),
        ("cmd-backspace", Box::new(Delete(Deletion::ToLineStart))),
    ];
    keys.extend(moves("alt-left", "alt-shift-left", Motion::WordLeft));
    keys.extend(moves("alt-right", "alt-shift-right", Motion::WordRight));
    keys.extend(moves("cmd-left", "cmd-shift-left", Motion::LineStart));
    keys.extend(moves("cmd-right", "cmd-shift-right", Motion::LineEnd));
    keys.extend(moves("cmd-up", "cmd-shift-up", Motion::Start));
    keys.extend(moves("cmd-down", "cmd-shift-down", Motion::End));
    keys
}

fn other_keys() -> Vec<(&'static str, Box<dyn Action>)> {
    let mut keys: Vec<(&'static str, Box<dyn Action>)> = vec![
        ("ctrl-backspace", Box::new(Delete(Deletion::WordBackward))),
        ("ctrl-delete", Box::new(Delete(Deletion::WordForward))),
    ];
    keys.extend(moves("ctrl-left", "ctrl-shift-left", Motion::WordLeft));
    keys.extend(moves("ctrl-right", "ctrl-shift-right", Motion::WordRight));
    keys.extend(moves("ctrl-home", "ctrl-shift-home", Motion::Start));
    keys.extend(moves("ctrl-end", "ctrl-shift-end", Motion::End));
    keys
}
