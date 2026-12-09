use pretty_assertions::assert_eq;

use super::*;

#[test]
fn tags_map_to_the_interface_languages_and_others_are_english() {
    assert_eq!(supported("de-AT"), "de");
    assert_eq!(supported("pt"), "pt-BR");
    assert_eq!(supported("zh_CN"), "zh-Hans");
    assert_eq!(supported("nl"), "en");
    assert_eq!(supported(""), "en");
}

#[test]
fn plural_categories_follow_each_language() {
    let ru: Vec<_> = [1, 2, 5, 11, 21, 22, 25]
        .iter()
        .map(|n| plural_category("ru", *n))
        .collect();
    assert_eq!(ru, ["one", "few", "many", "many", "one", "few", "many"]);
    assert_eq!(plural_category("pl", 22), "few");
    assert_eq!(plural_category("pl", 21), "many");
    assert_eq!(plural_category("fr", 0), "one");
    assert_eq!(plural_category("en", 0), "other");
    assert_eq!(plural_category("ja", 1), "other");
}

#[test]
fn every_catalog_parses_and_holds_strings_or_plural_forms() {
    for (code, text) in CATALOGS {
        let catalog: Catalog = serde_json::from_str(text)
            .unwrap_or_else(|error| panic!("{code}.json does not parse: {error}"));
        for (key, value) in &catalog {
            match value {
                Value::String(_) => {}
                Value::Object(forms) => assert!(
                    forms.values().all(Value::is_string) && !forms.is_empty(),
                    "{code}: the plural {key:?} has no forms"
                ),
                _ => panic!("{code}: {key:?} is neither a text nor plural forms"),
            }
        }
    }
}

#[test]
fn english_texts_are_their_own_translation_and_placeholders_are_filled() {
    assert_eq!(tr("Add a bullet"), "Add a bullet");
    assert_eq!(
        trf("Renamed to {name}", &[("name", &"Senior")]),
        "Renamed to Senior"
    );
    assert_eq!(trn(1, "{count} change", "{count} changes", &[]), "1 change");
    assert_eq!(
        trn(3, "{count} change", "{count} changes", &[]),
        "3 changes"
    );
}

#[test]
fn a_value_that_reads_like_a_placeholder_stays_as_given() {
    assert_eq!(
        trf(
            "{before} → {after}",
            &[("before", &"{after}"), ("after", &"Senior")]
        ),
        "{after} → Senior"
    );
    assert_eq!(
        trf("Renamed to {name}", &[("other", &"x")]),
        "Renamed to {name}",
        "a placeholder without a value stays"
    );
    assert_eq!(trf("{ {name}", &[("name", &"A")]), "{ A");
}

#[test]
fn every_interface_language_has_its_own_name() {
    let names: std::collections::HashSet<&str> =
        LANGUAGES.iter().map(|tag| native_name(tag)).collect();
    assert_eq!(names.len(), LANGUAGES.len());
    assert_eq!(native_name("pt"), "Português (Brasil)");
}
