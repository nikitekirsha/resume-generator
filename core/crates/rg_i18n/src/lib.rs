//! Interface strings in the person's language.
//!
//! The English text is the key: code writes `tr("Add a bullet")`, and the catalog of the chosen
//! language (`catalogs/<code>.json`) maps it to the translation. A text the catalog lacks stays
//! English. Placeholders are named, `{count}`; a plural is keyed by its English `other` form and
//! its translation holds the forms the language uses (`one`, `few`, `many`, `other`).
//!
//! The language is one for the process: the app sets it when it starts and when the person
//! changes it.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{OnceLock, PoisonError, RwLock};

use serde_json::Value;

/// The languages of the interface, as tags; English needs no catalog.
pub const LANGUAGES: [&str; 12] = [
    "en", "es", "pt-BR", "fr", "de", "it", "ru", "uk", "pl", "tr", "zh-Hans", "ja",
];

const CATALOGS: [(&str, &str); 11] = [
    ("es", include_str!("../catalogs/es.json")),
    ("pt-BR", include_str!("../catalogs/pt-BR.json")),
    ("fr", include_str!("../catalogs/fr.json")),
    ("de", include_str!("../catalogs/de.json")),
    ("it", include_str!("../catalogs/it.json")),
    ("ru", include_str!("../catalogs/ru.json")),
    ("uk", include_str!("../catalogs/uk.json")),
    ("pl", include_str!("../catalogs/pl.json")),
    ("tr", include_str!("../catalogs/tr.json")),
    ("zh-Hans", include_str!("../catalogs/zh-Hans.json")),
    ("ja", include_str!("../catalogs/ja.json")),
];

type Catalog = HashMap<String, Value>;

static CURRENT: RwLock<&str> = RwLock::new("en");

fn catalogs() -> &'static HashMap<&'static str, Catalog> {
    static PARSED: OnceLock<HashMap<&'static str, Catalog>> = OnceLock::new();
    PARSED.get_or_init(|| {
        CATALOGS
            .iter()
            .map(|(code, text)| (*code, serde_json::from_str(text).unwrap_or_default()))
            .collect()
    })
}

/// The interface language for a tag: the language itself when the interface has it (`pt` and
/// `pt-PT` are `pt-BR`, `zh` and `zh-CN` are `zh-Hans`), else English.
pub fn supported(tag: &str) -> &'static str {
    let primary = tag
        .split(['-', '_'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    LANGUAGES
        .iter()
        .find(|code| code.split('-').next() == Some(primary.as_str()))
        .copied()
        .unwrap_or("en")
}

/// Sets the interface language; a tag the interface does not have is English.
pub fn set_language(tag: &str) {
    *CURRENT.write().unwrap_or_else(PoisonError::into_inner) = supported(tag);
}

/// The interface language now.
pub fn language() -> &'static str {
    *CURRENT.read().unwrap_or_else(PoisonError::into_inner)
}

fn entry(english: &str) -> Option<&'static Value> {
    catalogs().get(language())?.get(english)
}

/// `english` in the interface language.
pub fn tr(english: &'static str) -> Cow<'static, str> {
    match entry(english) {
        Some(Value::String(text)) if !text.is_empty() => Cow::Borrowed(text.as_str()),
        _ => Cow::Borrowed(english),
    }
}

/// `english` in the interface language with its placeholders filled: `{name}` becomes the
/// value given for `name`.
pub fn trf(english: &'static str, args: &[(&str, &dyn std::fmt::Display)]) -> String {
    fill(&tr(english), args)
}

/// The form of a plural for `count`, keyed by the English `other`; `{count}` is filled with the
/// count and the other placeholders from `args`.
pub fn trn(
    count: u64,
    one: &'static str,
    other: &'static str,
    args: &[(&str, &dyn std::fmt::Display)],
) -> String {
    let category = plural_category(language(), count);
    let text = match entry(other) {
        Some(Value::Object(forms)) => forms
            .get(category)
            .or_else(|| forms.get("other"))
            .and_then(Value::as_str)
            .filter(|text| !text.is_empty())
            .map_or_else(|| english_form(count, one, other), str::to_owned),
        _ => english_form(count, one, other),
    };
    let mut all: Vec<(&str, &dyn std::fmt::Display)> = vec![("count", &count)];
    all.extend_from_slice(args);
    fill(&text, &all)
}

fn english_form(count: u64, one: &str, other: &str) -> String {
    if count == 1 { one } else { other }.to_owned()
}

fn fill(text: &str, args: &[(&str, &dyn std::fmt::Display)]) -> String {
    let mut out = text.to_owned();
    for (name, value) in args {
        out = out.replace(&format!("{{{name}}}"), &value.to_string());
    }
    out
}

/// The plural category of `count` in `language`, as the catalogs name them.
pub fn plural_category(language: &str, count: u64) -> &'static str {
    let ten = count % 10;
    let hundred = count % 100;
    let few = (2..=4).contains(&ten) && !(12..=14).contains(&hundred);
    match language {
        "ru" | "uk" => {
            if ten == 1 && hundred != 11 {
                "one"
            } else if few {
                "few"
            } else {
                "many"
            }
        }
        "pl" => {
            if count == 1 {
                "one"
            } else if few {
                "few"
            } else {
                "many"
            }
        }
        "fr" | "pt-BR" => {
            if count <= 1 {
                "one"
            } else {
                "other"
            }
        }
        "zh-Hans" | "ja" => "other",
        _ => {
            if count == 1 {
                "one"
            } else {
                "other"
            }
        }
    }
}

#[cfg(test)]
mod tests;
