//! Theme files of the Customize panel: saving the open version's theme and importing one.

use std::path::Path;

use rg_i18n::trf;
use rg_model::ThemeRef;
use rg_theme::Theme;

use crate::change::Change;
use crate::error::{Result, SessionError};
use crate::intent::{DesignPatch, Intent};
use crate::pipeline::base_theme;
use crate::session::Session;

impl Session {
    /// Writes the open version's theme, customizations included, to a theme file at `path`.
    /// A non-empty `name` renames the theme in the file.
    pub fn save_theme_file(&self, path: &Path, name: &str) -> Result<()> {
        let theme = self.open_theme();
        let name = name.trim();
        let theme = if name.is_empty() {
            theme
        } else {
            theme.renamed(&theme_id(name), name)
        };
        std::fs::write(path, theme.to_file_json()).map_err(|error| {
            SessionError::ThemeFile(trf(
                "Could not write the theme file: {error}",
                &[("error", &error)],
            ))
        })
    }

    /// Reads the theme file at `path` and makes it the open version's theme, as one undo step.
    pub fn import_theme_file(&mut self, path: &Path) -> Result<Change> {
        let text = std::fs::read_to_string(path).map_err(|error| {
            SessionError::ThemeFile(trf(
                "Could not read the theme file: {error}",
                &[("error", &error)],
            ))
        })?;
        let theme = Theme::from_file_json(&text).map_err(|error| {
            SessionError::ThemeFile(trf("Not a theme file: {error}", &[("error", &error)]))
        })?;
        let value = serde_json::from_str(&theme.to_file_json())
            .map_err(|error| SessionError::ThemeFile(error.to_string()))?;
        self.apply(Intent::SetDesign(DesignPatch {
            theme: Some(ThemeRef::Custom(value)),
            ..DesignPatch::default()
        }))
    }

    /// The open version's theme with its customizations.
    fn open_theme(&self) -> Theme {
        let design = self
            .resume()
            .version(self.version())
            .map(|version| version.design.clone())
            .unwrap_or_default();
        base_theme(&design)
    }
}

/// A theme id from a name: lowercase letters and digits, one hyphen between words.
fn theme_id(name: &str) -> String {
    let words: Vec<String> = name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
        .collect();
    if words.is_empty() {
        "custom".to_owned()
    } else {
        words.join("-")
    }
}

#[cfg(test)]
mod tests {
    use super::theme_id;

    #[test]
    fn a_theme_name_becomes_a_valid_theme_id() {
        assert_eq!(theme_id("My Theme (2026)!"), "my-theme-2026");
        assert_eq!(theme_id("  ·  "), "custom");
    }
}
