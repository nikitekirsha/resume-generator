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

fn parse_all() -> Vec<Theme> {
    FILES
        .iter()
        .map(|source| {
            // The files are embedded and covered by tests; a failure here is a build defect.
            let file: BuiltinFile =
                serde_json::from_str(source).expect("embedded theme file is valid");
            Theme {
                id: file.id,
                name: file.name,
                tokens: file.tokens,
                layout: file.layout,
                fit: file.fit,
            }
        })
        .collect()
}

/// The built-in themes in display order: Standard, Classic, Minimal, Compact, Graphite, Accent,
/// Timeline, Mono, Editorial, Portfolio, Chips, Ruled, Cards. Parsed once.
pub fn builtin() -> &'static [Theme] {
    static THEMES: OnceLock<Vec<Theme>> = OnceLock::new();
    THEMES.get_or_init(parse_all)
}

/// The built-in theme with this id.
pub fn builtin_by_id(id: &str) -> Option<&'static Theme> {
    builtin().iter().find(|theme| theme.id == id)
}
