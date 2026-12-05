//! Texts made in English whatever the interface language. A test binary of its own: it changes
//! the language of the whole process.

use rg_i18n::{in_english, set_language, tr};

#[test]
fn texts_made_in_english_ignore_the_interface_language_only_while_they_are_made() {
    set_language("de");
    assert_eq!(in_english(|| tr("Place")), "Place");
    assert_eq!(tr("Place"), "Ort");
    set_language("en");
}
