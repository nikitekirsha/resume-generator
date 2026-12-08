//! Errors of the theme crate.

/// Why a theme is not usable.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("theme {theme:?}: {field}: {reason}")]
pub struct ThemeError {
    /// Id of the theme that failed validation.
    pub theme: String,
    /// The token or switch that is wrong, for example `tokens.sizes.body`.
    pub field: String,
    /// What is wrong with it.
    pub reason: String,
}

/// Why a theme file could not be read.
#[derive(Debug, thiserror::Error)]
pub enum ThemeFileError {
    /// Not JSON, or not shaped like a theme file.
    #[error("not a theme file: {0}")]
    Malformed(#[from] serde_json::Error),
    /// The file was written by a newer version of the application.
    #[error("theme file format {found} is newer than the supported format {supported}")]
    UnsupportedVersion {
        /// Version the file declares.
        found: u64,
        /// Newest version this build reads.
        supported: u32,
    },
    /// The file parses but describes a theme that cannot be used.
    #[error(transparent)]
    Invalid(#[from] ThemeError),
}
