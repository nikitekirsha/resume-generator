//! The fixture resume laid out with every built-in theme, page size and language.

mod common;

use std::fmt::Write as _;
use std::path::PathBuf;

use common::{lay_out, outline, reading_order, resolved, sample_resume, themes};
use pretty_assertions::assert_eq;
use rg_layout::Layouter;
use rg_model::PageSize;
use rg_scene::{Item, validate};

fn snapshot_path(theme: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/snapshots")
        .join(format!("{theme}.txt"))
}

#[test]
fn every_theme_page_size_and_language_gives_a_valid_one_page_document_starting_with_the_name() {
    let resume = sample_resume();
    let mut layouter = Layouter::new();
    for lang in ["en", "de"] {
        let resolved = resolved(&resume, lang);
        for theme in themes() {
            for page in [PageSize::A4, PageSize::UsLetter] {
                let laid = lay_out(&mut layouter, &resolved, theme, page, lang);
                let label = format!("{} {page:?} {lang}", theme.id);
                assert_eq!(validate(&laid.document), Ok(()), "{label}");
                assert_eq!(laid.document.pages.len(), 1, "{label}");
                assert_eq!(laid.report.pages, 1, "{label}");
                assert_eq!(laid.document.lang, lang, "{label}");
                let first_text = laid.document.pages[0]
                    .items
                    .iter()
                    .find_map(|item| match item {
                        Item::Text(run) => Some(run.text.as_str()),
                        _ => None,
                    });
                assert_eq!(
                    first_text.map(str::to_lowercase),
                    Some("alex morgan".to_owned()),
                    "{label}"
                );
                assert!(laid.report.overflowing_fields.is_empty(), "{label}");
            }
        }
    }
}

#[test]
fn reading_order_does_not_depend_on_the_page_size() {
    let resume = sample_resume();
    let resolved = resolved(&resume, "en");
    let mut layouter = Layouter::new();
    for theme in themes() {
        let a4 = lay_out(&mut layouter, &resolved, theme, PageSize::A4, "en");
        let letter = lay_out(&mut layouter, &resolved, theme, PageSize::UsLetter, "en");
        // Line breaks differ with the width; the words and their order do not.
        let words = |text: String| text.split_whitespace().collect::<Vec<_>>().join(" ");
        assert_eq!(
            words(reading_order(&a4.document)),
            words(reading_order(&letter.document)),
            "{}",
            theme.id
        );
    }
}

/// The structure outline of every theme in English and German equals the checked-in snapshot.
/// After an intended change, regenerate with `RG_UPDATE_SNAPSHOTS=1 cargo test -p rg_layout
/// --test themes` and review the diff.
#[test]
fn the_structure_and_reading_order_of_every_theme_match_the_snapshot() {
    let resume = sample_resume();
    let mut layouter = Layouter::new();
    for theme in themes() {
        let mut actual = String::new();
        for lang in ["en", "de"] {
            let laid = lay_out(
                &mut layouter,
                &resolved(&resume, lang),
                theme,
                PageSize::A4,
                lang,
            );
            writeln!(actual, "== {lang}\n{}", outline(&laid.document)).unwrap();
        }
        let path = snapshot_path(&theme.id);
        if std::env::var_os("RG_UPDATE_SNAPSHOTS").is_some() {
            std::fs::write(&path, &actual).unwrap();
        }
        let expected = std::fs::read_to_string(&path).unwrap_or_default();
        assert_eq!(
            expected, actual,
            "{}: run with RG_UPDATE_SNAPSHOTS=1",
            theme.id
        );
    }
}

#[test]
fn layout_is_deterministic() {
    let resume = sample_resume();
    let resolved = resolved(&resume, "en");
    for theme in themes() {
        let first = lay_out(&mut Layouter::new(), &resolved, theme, PageSize::A4, "en");
        let mut reused = Layouter::new();
        let _ = lay_out(
            &mut reused,
            &resolved,
            themes().last().unwrap(),
            PageSize::A4,
            "en",
        );
        let second = lay_out(&mut reused, &resolved, theme, PageSize::A4, "en");
        assert_eq!(first, second, "{}", theme.id);
    }
}
