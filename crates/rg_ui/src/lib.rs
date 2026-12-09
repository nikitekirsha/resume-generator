//! The interface kit as every screen uses it: the dark theme with its sizes ([`init`]) and the
//! layout helpers that hold the spacing and text roles, so screens compose kit components inside
//! them instead of choosing their own, and the choices of a select with its search ([`Choices`]).
//!
//! Text has four roles. Title is `text_base` semibold; Body is `text_sm`, which the window root
//! sets; Caption is `text_xs` in the muted color; Section is Caption in semibold. Spacing uses 4,
//! 8, 12, 16 and 24 pixels only.

mod choice;
mod layout;
mod theme;

pub use choice::{Choice, Choices, rank};

pub use layout::{
    FLOATING_HOVER, buttons, caption, card, choice_row, code, dialog_body, empty_state,
    floating_button, heading, hover_border, panel, problem, section, stack, switch_row, title,
};
pub use theme::{FONT_SIZE, init};
