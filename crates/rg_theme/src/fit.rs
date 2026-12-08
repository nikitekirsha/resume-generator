//! How far "fit to one page" may shrink a resume.

use serde::{Deserialize, Serialize};

/// The lower bounds of the two scales "fit to one page" searches, as factors of the theme's own
/// values (1 is the theme as designed).
///
/// Layout first shrinks all spacing down to `min_spacing_scale`, then, if the content still does
/// not fit, the font sizes down to `min_font_scale` (spacing stays at its minimum).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FitBounds {
    /// Smallest factor applied to every distance (margins, gaps, paddings, line heights).
    pub min_spacing_scale: f32,
    /// Smallest factor applied to every font size and letter spacing.
    pub min_font_scale: f32,
}

impl Default for FitBounds {
    fn default() -> Self {
        Self {
            min_spacing_scale: 0.6,
            min_font_scale: 0.9,
        }
    }
}
