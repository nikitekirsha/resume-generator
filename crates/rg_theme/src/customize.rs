//! Adapting a theme: the Customize panel, the accent, the density and the font of a version.

use std::ops::RangeInclusive;

use rg_fonts::{Family, bundled, match_face};

use crate::builtin::builtin_by_id;
use crate::color::Color;
use crate::layout::{BulletGlyph, HeadingStyle, TextCase};
use crate::theme::Theme;

/// Accepted section gaps of the Customize panel, in points.
pub const SECTION_GAP_RANGE: RangeInclusive<f32> = 0.0..=40.0;
/// Accepted line heights of the Customize panel, as multiples of the font size.
pub const LINE_HEIGHT_RANGE: RangeInclusive<f32> = 1.0..=2.0;

/// The accent a version asks for. "Theme default" is not an accent: the version simply does not
/// apply one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Accent {
    /// Violet swatch, `#5B4BD1`.
    Violet,
    /// Blue swatch, `#2F6BDB`.
    Blue,
    /// Teal swatch, `#1F8A7A`.
    Teal,
    /// Orange (rust) swatch, `#C2581C`.
    Orange,
    /// Any color the user picked.
    Custom(Color),
}

impl Accent {
    /// The color of the accent. Swatch colors are those of the Accent control.
    pub fn color(self) -> Color {
        match self {
            Self::Violet => Color::rgb(0x5B, 0x4B, 0xD1),
            Self::Blue => Color::rgb(0x2F, 0x6B, 0xDB),
            Self::Teal => Color::rgb(0x1F, 0x8A, 0x7A),
            Self::Orange => Color::rgb(0xC2, 0x58, 0x1C),
            Self::Custom(color) => color,
        }
    }
}

/// Spacing density of a version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Density {
    /// The theme as designed.
    Regular,
    /// Smaller type and tighter spacing, see [`Theme::with_density`].
    Compact,
}

/// The "Section headings" choices of the Customize panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeadingChoice {
    /// A rule after the title.
    Rule,
    /// Capital letters, no rule.
    Caps,
    /// The title as written, no rule.
    Standard,
    /// A filled pill.
    Chip,
}

/// What the Customize panel can change. Every field is optional: `None` keeps the theme's value.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ThemeCustomization {
    /// Section heading style.
    pub heading: Option<HeadingChoice>,
    /// Bullet marker.
    pub bullet: Option<BulletGlyph>,
    /// Gap between sections, in points; clamped to [`SECTION_GAP_RANGE`].
    pub section_gap: Option<f32>,
    /// Line height of bullets as a multiple of the font size, clamped to [`LINE_HEIGHT_RANGE`].
    pub line_height: Option<f32>,
}

impl Theme {
    /// The Customize panel's choices as this theme currently has them, the inverse of
    /// [`Theme::customized`]. `heading` is `None` for styles the panel does not offer (bar,
    /// centered, or plain titles in lower case).
    pub fn customization(&self) -> ThemeCustomization {
        let heading = match (self.layout.heading_style, self.layout.heading_case) {
            (HeadingStyle::Rule, _) => Some(HeadingChoice::Rule),
            (HeadingStyle::Chip, _) => Some(HeadingChoice::Chip),
            (HeadingStyle::Plain, TextCase::Upper) => Some(HeadingChoice::Caps),
            (HeadingStyle::Plain, TextCase::AsWritten) => Some(HeadingChoice::Standard),
            _ => None,
        };
        ThemeCustomization {
            heading,
            bullet: Some(self.layout.bullet),
            section_gap: Some(self.tokens.spacing.section_gap),
            line_height: Some(self.tokens.line_heights.bullets),
        }
    }

    /// The theme with the Customize panel's choices applied.
    ///
    /// Heading choices: `Rule` sets the rule style and `Chip` the chip style, both keeping the
    /// theme's letter case; `Caps` sets plain titles in upper case; `Standard` plain titles as
    /// written. The line height sets the bullets' line height and moves the body line height by
    /// the same factor, so the proportion between them stays. Non-finite numbers are ignored.
    pub fn customized(&self, customization: &ThemeCustomization) -> Self {
        let mut theme = self.clone();
        match customization.heading {
            Some(HeadingChoice::Rule) => theme.layout.heading_style = HeadingStyle::Rule,
            Some(HeadingChoice::Chip) => theme.layout.heading_style = HeadingStyle::Chip,
            Some(HeadingChoice::Caps) => {
                theme.layout.heading_style = HeadingStyle::Plain;
                theme.layout.heading_case = TextCase::Upper;
            }
            Some(HeadingChoice::Standard) => {
                theme.layout.heading_style = HeadingStyle::Plain;
                theme.layout.heading_case = TextCase::AsWritten;
            }
            None => {}
        }
        if let Some(bullet) = customization.bullet {
            theme.layout.bullet = bullet;
        }
        if let Some(gap) = customization.section_gap.filter(|g| g.is_finite()) {
            theme.tokens.spacing.section_gap =
                gap.clamp(*SECTION_GAP_RANGE.start(), *SECTION_GAP_RANGE.end());
        }
        if let Some(height) = customization.line_height.filter(|h| h.is_finite()) {
            let height = height.clamp(*LINE_HEIGHT_RANGE.start(), *LINE_HEIGHT_RANGE.end());
            let lines = &mut theme.tokens.line_heights;
            lines.body *= height / lines.bullets;
            lines.bullets = height;
        }
        theme
    }

    /// The theme with the accent applied.
    ///
    /// The theme lists in `tokens.accent_roles` which color tokens follow its accent: those that
    /// equal the accent (headline, headings, period, header bar, the accent itself)
    /// and those that are a tint of it (rules, header and card fills). Each followed token becomes
    /// the new accent, mixed toward white by its tint; alpha is kept. Ink, muted text, contacts
    /// and the page never change. Applying an accent twice gives the same result as applying the
    /// second one.
    pub fn with_accent(&self, accent: Accent) -> Self {
        let color = accent.color();
        let mut theme = self.clone();
        for role in &self.tokens.accent_roles {
            let current = theme.tokens.colors.get(role.token);
            let new = color.tinted(role.tint).with_alpha(current.a);
            theme.tokens.colors.set(role.token, new);
        }
        theme
    }

    /// The theme with every font family replaced.
    ///
    /// Each text role keeps its weight and slant as far as the family allows: the nearest
    /// available file is used (`rg_fonts::match_face`), so a theme always names exact files.
    pub fn with_font_family(&self, family: Family) -> Self {
        let mut theme = self.clone();
        for face in theme.tokens.fonts.faces_mut() {
            // `match_face` always names a bundled file.
            if let Some(data) = bundled(match_face(family, face.weight, face.italic)) {
                face.family = data.family;
                face.weight = data.weight;
                face.italic = data.italic;
            }
        }
        theme
    }

    /// The theme at the given density.
    ///
    /// `Regular` is the theme itself. `Compact` scales every font size and its letter spacing,
    /// the side margins, the section gap and the entry gap by the ratio the built-in Compact theme
    /// has to the built-in Standard theme for that token (for example body 11.7/12.4, section gap
    /// 10.5/15.5). Applied to Standard it therefore yields Compact's own numbers; applied to any
    /// other theme it gives the same relative tightening. Line heights, top and bottom margins and
    /// small inner gaps do not change.
    pub fn with_density(&self, density: Density) -> Self {
        let Density::Compact = density else {
            return self.clone();
        };
        let (Some(standard), Some(compact)) = (builtin_by_id("standard"), builtin_by_id("compact"))
        else {
            return self.clone();
        };
        let ratio = |compact: f32, standard: f32| compact / standard;
        let (s, c) = (&standard.tokens, &compact.tokens);
        let mut theme = self.clone();
        let t = &mut theme.tokens;

        let name = ratio(c.sizes.name, s.sizes.name);
        let headline = ratio(c.sizes.headline, s.sizes.headline);
        let heading = ratio(c.sizes.heading, s.sizes.heading);
        t.sizes.name *= name;
        t.sizes.headline *= headline;
        t.sizes.contacts *= ratio(c.sizes.contacts, s.sizes.contacts);
        t.sizes.heading *= heading;
        t.sizes.entry_title *= ratio(c.sizes.entry_title, s.sizes.entry_title);
        t.sizes.meta *= ratio(c.sizes.meta, s.sizes.meta);
        t.sizes.body *= ratio(c.sizes.body, s.sizes.body);
        t.letter_spacing.name *= name;
        t.letter_spacing.headline *= headline;
        t.letter_spacing.heading *= heading;
        t.spacing.page_x *= ratio(c.spacing.page_x, s.spacing.page_x);
        t.spacing.section_gap *= ratio(c.spacing.section_gap, s.spacing.section_gap);
        t.spacing.entry_gap *= ratio(c.spacing.entry_gap, s.spacing.entry_gap);
        theme
    }
}
