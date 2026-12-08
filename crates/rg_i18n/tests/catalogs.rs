//! The catalogs against the code: every `tr`, `trf` and `trn` call of the core has a translation
//! in every language, and the catalogs hold nothing the code no longer asks for.
//!
//! Run with `UPDATE_CATALOGS=1` to add the keys the catalogs lack (with empty translations) and
//! drop the ones the code no longer uses.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

/// The languages with a catalog: every interface language but English.
const LANGUAGES: [&str; 11] = [
    "es", "pt-BR", "fr", "de", "it", "ru", "uk", "pl", "tr", "zh-Hans", "ja",
];

/// What the code asks the catalogs for: the English `other` form of a plural keys it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Key {
    english: String,
    one: Option<String>,
}

#[test]
fn every_interface_text_is_a_literal_the_catalogs_can_key() {
    let (_, problems) = keys_in_code();
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn every_catalog_translates_every_interface_text() {
    let (keys, _) = keys_in_code();
    let update = std::env::var("UPDATE_CATALOGS").is_ok_and(|v| v == "1");
    let mut errors = Vec::new();
    for language in LANGUAGES {
        let path = crate_dir()
            .join("catalogs")
            .join(format!("{language}.json"));
        let text = fs::read_to_string(&path).unwrap_or_default();
        let catalog: Map<String, Value> = serde_json::from_str(&text).unwrap_or_default();
        if update {
            let updated = updated(&catalog, &keys, language);
            let json = serde_json::to_string_pretty(&updated).expect("a catalog serializes");
            fs::write(&path, format!("{json}\n")).expect("the catalog is writable");
            continue;
        }
        errors.extend(
            catalog_errors(&catalog, &keys, language)
                .into_iter()
                .map(|e| format!("{language}: {e}")),
        );
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn every_phone_region_has_a_name_in_every_language() {
    let codes: Vec<&str> = rg_model::phone_regions().iter().map(|r| r.code).collect();
    let update = std::env::var("UPDATE_CATALOGS").is_ok_and(|v| v == "1");
    let mut errors = Vec::new();
    for language in LANGUAGES {
        let path = crate_dir()
            .join("catalogs")
            .join("regions")
            .join(format!("{language}.json"));
        let text = fs::read_to_string(&path).unwrap_or_default();
        let catalog: Map<String, Value> = serde_json::from_str(&text).unwrap_or_default();
        if update {
            let updated: BTreeMap<&str, Value> = codes
                .iter()
                .map(|code| {
                    let name = catalog
                        .get(*code)
                        .filter(|v| v.is_string())
                        .cloned()
                        .unwrap_or_else(|| Value::String(String::new()));
                    (*code, name)
                })
                .collect();
            let json = serde_json::to_string_pretty(&updated).expect("a catalog serializes");
            fs::write(&path, format!("{json}\n")).expect("the catalog is writable");
            continue;
        }
        for code in &codes {
            if catalog
                .get(*code)
                .and_then(Value::as_str)
                .is_none_or(str::is_empty)
            {
                errors.push(format!("{language}: no name for {code}"));
            }
        }
        for code in catalog.keys() {
            if !codes.contains(&code.as_str()) {
                errors.push(format!("{language}: unknown region {code}"));
            }
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The plural forms a catalog gives for `language`.
fn forms(language: &str) -> &'static [&'static str] {
    match language {
        "ru" | "uk" | "pl" => &["one", "few", "many"],
        "zh-Hans" | "ja" => &["other"],
        _ => &["one", "other"],
    }
}

fn placeholders(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        let after = &rest[start + 1..];
        match after.find('}') {
            Some(end)
                if end > 0
                    && after[..end]
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c == '_') =>
            {
                out.insert(format!("{{{}}}", &after[..end]));
                rest = &after[end + 1..];
            }
            _ => rest = after,
        }
    }
    out
}

fn catalog_errors(catalog: &Map<String, Value>, keys: &[Key], language: &str) -> Vec<String> {
    let mut errors = Vec::new();
    let wanted: BTreeSet<&str> = keys.iter().map(|k| k.english.as_str()).collect();
    for key in catalog.keys() {
        if !wanted.contains(key.as_str()) {
            errors.push(format!("unused: {key}"));
        }
    }
    for key in keys {
        let value = catalog.get(&key.english);
        match &key.one {
            Some(one) => {
                let mut english = placeholders(&key.english);
                english.extend(placeholders(one));
                english.remove("{count}");
                let Some(Value::Object(given)) = value else {
                    errors.push(format!("not plural forms: {}", key.english));
                    continue;
                };
                for form in forms(language) {
                    match given.get(*form).and_then(Value::as_str) {
                        Some(text) if !text.is_empty() => {
                            if !placeholders(text).is_superset(&english) {
                                errors.push(format!(
                                    "placeholders differ in \"{form}\": {}",
                                    key.english
                                ));
                            }
                        }
                        _ => errors.push(format!("no \"{form}\" form: {}", key.english)),
                    }
                }
            }
            None => match value.and_then(Value::as_str) {
                Some(text) if !text.is_empty() => {
                    if placeholders(text) != placeholders(&key.english) {
                        errors.push(format!("placeholders differ: {}", key.english));
                    }
                }
                _ => errors.push(format!("missing: {}", key.english)),
            },
        }
    }
    errors
}

fn updated(catalog: &Map<String, Value>, keys: &[Key], language: &str) -> BTreeMap<String, Value> {
    keys.iter()
        .map(|key| {
            let value = catalog.get(&key.english);
            let value = if key.one.is_some() {
                let given = value.and_then(Value::as_object);
                Value::Object(
                    forms(language)
                        .iter()
                        .map(|form| {
                            let text = given
                                .and_then(|g| g.get(*form))
                                .cloned()
                                .unwrap_or_else(|| Value::String(String::new()));
                            ((*form).to_owned(), text)
                        })
                        .collect(),
                )
            } else {
                value
                    .filter(|v| v.is_string())
                    .cloned()
                    .unwrap_or_else(|| Value::String(String::new()))
            };
            (key.english.clone(), value)
        })
        .collect()
}

/// The keys of every call in the sources of the other crates, and the calls whose English is
/// not a literal.
fn keys_in_code() -> (Vec<Key>, Vec<String>) {
    let crates = crate_dir()
        .parent()
        .expect("the crate is in the crates folder")
        .to_path_buf();
    let mut files = Vec::new();
    for entry in fs::read_dir(&crates).expect("the crates folder is readable") {
        let path = entry.expect("a crate folder").path();
        if path.file_name().is_some_and(|n| n != "rg_i18n") {
            rust_files(&path.join("src"), &mut files);
        }
    }
    files.sort();
    let mut keys: Vec<Key> = Vec::new();
    let mut problems = Vec::new();
    for file in files {
        let source = fs::read_to_string(&file).expect("a source file is readable");
        for (line, call) in Scanner::new(&source).calls() {
            match call {
                Ok(key) => {
                    if !keys.iter().any(|k| k.english == key.english) {
                        keys.push(key);
                    }
                }
                Err(problem) => problems.push(format!("{}:{line}: {problem}", file.display())),
            }
        }
    }
    (keys, problems)
}

fn rust_files(folder: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Finds `tr(`, `trf(` and `trn(` calls in Rust source and reads their literal English.
struct Scanner<'a> {
    source: &'a str,
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Scanner<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            source,
            bytes: source.as_bytes(),
            at: 0,
        }
    }

    fn calls(mut self) -> Vec<(usize, Result<Key, &'static str>)> {
        let mut out = Vec::new();
        let mut index = 0;
        while let Some(found) = self.source[index..].find("tr") {
            let start = index + found;
            index = start + 2;
            let before = start
                .checked_sub(1)
                .map(|i| self.bytes[i])
                .filter(|b| b.is_ascii_alphanumeric() || *b == b'_' || *b == b'.');
            if before.is_some() || self.in_comment(start) {
                continue;
            }
            let name_end = if self.source[start..].starts_with("trn(")
                || self.source[start..].starts_with("trf(")
            {
                start + 3
            } else if self.source[start..].starts_with("tr(") {
                start + 2
            } else {
                continue;
            };
            let plural = &self.source[start..name_end] == "trn";
            self.at = name_end + 1;
            let line = self.source[..start].matches('\n').count() + 1;
            if plural {
                self.skip_argument();
                let one = self.literal();
                self.skip_space();
                let comma = self.take(',');
                let other = self.literal();
                out.push((
                    line,
                    match (one, comma, other) {
                        (Some(one), true, Some(other)) => Ok(Key {
                            english: other,
                            one: Some(one),
                        }),
                        _ => Err("trn needs literal forms"),
                    },
                ));
            } else {
                out.push((
                    line,
                    self.literal()
                        .map(|english| Key { english, one: None })
                        .ok_or("tr and trf need a string literal"),
                ));
            }
        }
        out
    }

    fn in_comment(&self, index: usize) -> bool {
        let start = self.source[..index].rfind('\n').map_or(0, |i| i + 1);
        self.source[start..index].trim_start().starts_with("//")
    }

    fn skip_space(&mut self) {
        while self.at < self.bytes.len() && self.bytes[self.at].is_ascii_whitespace() {
            self.at += 1;
        }
    }

    fn take(&mut self, c: char) -> bool {
        if self.source[self.at..].starts_with(c) {
            self.at += c.len_utf8();
            true
        } else {
            false
        }
    }

    /// Skips the count of `trn`, up to the comma after it.
    fn skip_argument(&mut self) {
        let mut depth = 0i32;
        while self.at < self.bytes.len() {
            match self.bytes[self.at] {
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => depth -= 1,
                b',' if depth == 0 => {
                    self.at += 1;
                    return;
                }
                _ => {}
            }
            self.at += 1;
        }
    }

    /// A plain string literal with its escapes resolved; `None` when the argument is not one.
    fn literal(&mut self) -> Option<String> {
        self.skip_space();
        if !self.take('"') {
            return None;
        }
        let mut out = String::new();
        let mut chars = self.source[self.at..].char_indices();
        while let Some((offset, c)) = chars.next() {
            match c {
                '"' => {
                    self.at += offset + 1;
                    return Some(out);
                }
                '\\' => match chars.next().map(|(_, e)| e) {
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some('"') => out.push('"'),
                    Some('\\') => out.push('\\'),
                    Some('\'') => out.push('\''),
                    Some('u') => {
                        let hex: String = chars
                            .by_ref()
                            .map(|(_, h)| h)
                            .skip_while(|h| *h == '{')
                            .take_while(|h| *h != '}')
                            .collect();
                        out.extend(u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32));
                    }
                    Some('\n') => {
                        // A line continuation drops the line break and the indent after it.
                        let rest = chars.as_str();
                        let skip = rest.len() - rest.trim_start().len();
                        for _ in rest[..skip].chars() {
                            chars.next();
                        }
                    }
                    _ => return None,
                },
                other => out.push(other),
            }
        }
        None
    }
}
