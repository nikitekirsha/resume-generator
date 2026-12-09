//! Saving a theme to a file and loading it back.

use serde::{Deserialize, Serialize};

use crate::error::ThemeFileError;
use crate::theme::Theme;

/// The version written into theme files. Files with a larger version are refused.
pub const FILE_FORMAT_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ThemeFile {
    format_version: u32,
    theme: Theme,
}

impl Theme {
    /// The theme as the text of a theme file: `{"format_version": 1, "theme": {...}}`, pretty
    /// printed.
    pub fn to_file_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(&self.as_file())
    }

    /// The theme as the value of a theme file, for a document that stores the theme inside it.
    /// It is the file read back, so numbers keep the short form the file writes (`1.3`, not the
    /// nearest double of the stored `f32`).
    pub fn to_file_value(&self) -> Result<serde_json::Value, serde_json::Error> {
        serde_json::from_str(&self.to_file_json()?)
    }

    fn as_file(&self) -> ThemeFile {
        ThemeFile {
            format_version: FILE_FORMAT_VERSION,
            theme: self.clone(),
        }
    }

    /// Reads a theme file and validates the theme in it.
    pub fn from_file_json(text: &str) -> Result<Self, ThemeFileError> {
        let value: serde_json::Value = serde_json::from_str(text)?;
        if let Some(found) = value
            .get("format_version")
            .and_then(serde_json::Value::as_u64)
            && found > u64::from(FILE_FORMAT_VERSION)
        {
            return Err(ThemeFileError::UnsupportedVersion {
                found,
                supported: FILE_FORMAT_VERSION,
            });
        }
        let file: ThemeFile = serde_json::from_value(value)?;
        file.theme.validate()?;
        Ok(file.theme)
    }
}
