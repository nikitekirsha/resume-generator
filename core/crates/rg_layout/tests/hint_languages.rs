//! The hints of empty fields in the interface language. A test binary of its own: it changes the
//! language of the whole process.

mod common;

use common::{options, resolved, sample_resume};
use rg_layout::{LayoutOptions, Layouter};
use rg_model::PageSize;
use rg_scene::{Item, SourceTarget};
use rg_theme::builtin_by_id;

/// The hint of the emptied name with the interface in `language`.
fn name_hint(language: &str) -> Option<String> {
    rg_i18n::set_language(language);
    let mut resume = resolved(&sample_resume(), "en");
    resume.header.name.text.clear();
    let name = resume.header.name.field.clone();
    let options = LayoutOptions {
        placeholders: true,
        ..options("en")
    };
    let laid = Layouter::new().layout(&resume, builtin_by_id("standard")?, PageSize::A4, &options);
    laid.document
        .pages
        .iter()
        .flat_map(|page| &page.items)
        .find_map(|item| match item {
            Item::Text(run) => run.source.as_ref().and_then(|source| {
                let is_name =
                    matches!(&source.target, SourceTarget::Field { field } if *field == name);
                (source.placeholder && is_name).then(|| run.text.clone())
            }),
            _ => None,
        })
}

#[test]
fn hints_follow_the_interface_language_and_are_english_where_the_font_lacks_its_script() {
    assert_eq!(name_hint("ru").as_deref(), Some("Ваше имя"));
    assert_eq!(name_hint("ja").as_deref(), Some("Your name"));
    rg_i18n::set_language("en");
}
