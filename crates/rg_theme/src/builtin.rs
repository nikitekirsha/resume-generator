//! The 13 built-in themes, embedded as JSON.

use std::sync::OnceLock;

use serde::Deserialize;

use crate::fit::FitBounds;
use crate::layout::LayoutSwitches;
use crate::theme::Theme;
use crate::tokens::Tokens;

/// A built-in theme file.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BuiltinFile {
    id: String,
    name: String,
    description: String,
    tokens: Tokens,
    layout: LayoutSwitches,
    #[serde(default)]
    fit: FitBounds,
}

macro_rules! theme_files {
    ($($id:literal),+ $(,)?) => {
        [$(include_str!(concat!("../themes/", $id, ".json"))),+]
    };
}

const FILES: [&str; 13] = theme_files![
    "standard",
    "classic",
    "minimal",
    "compact",
    "graphite",
    "accent",
    "timeline",
    "mono",
    "editorial",
    "portfolio",
    "chips",
    "ruled",
    "cards",
];

/// The built-in themes and, by the same index, their descriptions.
struct Builtins {
    themes: Vec<Theme>,
    descriptions: Vec<String>,
}

fn parse_all() -> Builtins {
    let (themes, descriptions) = FILES
        .iter()
        .map(|source| {
            // The files are embedded and covered by tests; a failure here is a build defect.
            let file: BuiltinFile =
                serde_json::from_str(source).expect("embedded theme file is valid");
            let theme = Theme {
                id: file.id,
                name: file.name,
                tokens: file.tokens,
                layout: file.layout,
                fit: file.fit,
                sections: std::collections::BTreeMap::new(),
            };
            (theme, file.description)
        })
        .unzip();
    Builtins {
        themes,
        descriptions,
    }
}

fn builtins() -> &'static Builtins {
    static BUILTINS: OnceLock<Builtins> = OnceLock::new();
    BUILTINS.get_or_init(parse_all)
}

/// The built-in themes in display order: Standard, Classic, Minimal, Compact, Graphite, Accent,
/// Timeline, Mono, Editorial, Portfolio, Chips, Ruled, Cards. Parsed once.
pub fn builtin() -> &'static [Theme] {
    &builtins().themes
}

/// How the built-in theme with this id looks and what it suits, in English: one or two
/// sentences for someone choosing a theme without seeing it.
pub fn builtin_description(id: &str) -> Option<&'static str> {
    let all = builtins();
    let index = all.themes.iter().position(|theme| theme.id == id)?;
    all.descriptions.get(index).map(String::as_str)
}

/// The built-in theme with this id.
pub fn builtin_by_id(id: &str) -> Option<&'static Theme> {
    builtin().iter().find(|theme| theme.id == id)
}
