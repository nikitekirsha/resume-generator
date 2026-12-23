//! The theme type and its validation.

use std::collections::BTreeMap;

use rg_fonts::find;
use serde::{Deserialize, Serialize};

use crate::error::ThemeError;
use crate::fit::FitBounds;
use crate::layout::{EntryPart, EntryParts, LayoutSwitches, SectionOverrides};
use crate::tokens::Tokens;

/// The widest letter spacing a theme may use, in ems.
pub const MAX_LETTER_SPACING_EM: f32 = 0.08;

/// A resume theme: tokens plus layout switches.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Theme {
    /// Stable identifier: lowercase letters, digits and hyphens ("accent").
    pub id: String,
    /// Display name ("Accent").
    pub name: String,
    /// Fonts, sizes, colors and spacing.
    pub tokens: Tokens,
    /// How the page is built.
    pub layout: LayoutSwitches,
    /// How far "fit to one page" may shrink spacing and type; files without it use the default.
    #[serde(default)]
    pub fit: FitBounds,
    /// What sections of one kind do differently from the rest of the theme, by the kind's name
    /// (`experience`, `projects`, `text_block`). A theme without any leaves this out.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sections: BTreeMap<String, SectionOverrides>,
}

impl Theme {
    /// The same theme under another identity, for "Save as".
    pub fn renamed(&self, id: &str, name: &str) -> Self {
        Self {
            id: id.to_owned(),
            name: name.to_owned(),
            ..self.clone()
        }
    }

    /// Checks that the theme can be laid out: identity, finite non-negative lengths, positive
    /// sizes and line heights, an opaque page, tints in range, and every face an exact bundled
    /// font file.
    pub fn validate(&self) -> Result<(), ThemeError> {
        self.check_identity()?;
        self.check_numbers()?;
        self.check_colors()?;
        self.check_fonts()?;
        self.check_letter_spacing()?;
        self.check_separators()?;
        self.check_fit()
    }

    fn fail(&self, field: &str, reason: &str) -> ThemeError {
        ThemeError {
            theme: self.id.clone(),
            field: field.to_owned(),
            reason: reason.to_owned(),
        }
    }

    fn check_identity(&self) -> Result<(), ThemeError> {
        if self.id.is_empty()
            || !self
                .id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        {
            return Err(self.fail("id", "must be lowercase letters, digits and hyphens"));
        }
        if self.name.trim().is_empty() {
            return Err(self.fail("name", "must not be empty"));
        }
        Ok(())
    }

    fn check_numbers(&self) -> Result<(), ThemeError> {
        let t = &self.tokens;
        let positive = [
            ("tokens.sizes.name", t.sizes.name),
            ("tokens.sizes.headline", t.sizes.headline),
            ("tokens.sizes.contacts", t.sizes.contacts),
            ("tokens.sizes.heading", t.sizes.heading),
            ("tokens.sizes.entry_title", t.sizes.entry_title),
            ("tokens.sizes.meta", t.sizes.meta),
            ("tokens.sizes.body", t.sizes.body),
            ("tokens.line_heights.body", t.line_heights.body),
            ("tokens.line_heights.bullets", t.line_heights.bullets),
            ("tokens.header.rule_width", t.header.rule_width),
            ("tokens.heading.rule_width", t.heading.rule_width),
            ("tokens.heading.bar_width", t.heading.bar_width),
            (
                "tokens.entry.timeline_line_width",
                t.entry.timeline_line_width,
            ),
            (
                "tokens.entry.timeline_dot_diameter",
                t.entry.timeline_dot_diameter,
            ),
            ("tokens.header.photo_size", t.header.photo_size),
        ];
        for (field, value) in positive {
            if !(value.is_finite() && value > 0.0) {
                return Err(self.fail(field, "must be a positive number"));
            }
        }
        let not_negative = [
            ("tokens.spacing.page_top", t.spacing.page_top),
            ("tokens.spacing.page_bottom", t.spacing.page_bottom),
            ("tokens.spacing.page_x", t.spacing.page_x),
            ("tokens.spacing.section_gap", t.spacing.section_gap),
            ("tokens.spacing.entry_gap", t.spacing.entry_gap),
            (
                "tokens.spacing.entry_separation",
                t.spacing.entry_separation,
            ),
            ("tokens.spacing.heading_gap", t.spacing.heading_gap),
            (
                "tokens.spacing.heading_inner_gap",
                t.spacing.heading_inner_gap,
            ),
            ("tokens.spacing.header_gap", t.spacing.header_gap),
            ("tokens.spacing.entry_inner_gap", t.spacing.entry_inner_gap),
            ("tokens.spacing.bullets_top", t.spacing.bullets_top),
            ("tokens.spacing.bullet_gap", t.spacing.bullet_gap),
            ("tokens.spacing.keywords_top", t.spacing.keywords_top),
            ("tokens.header.padding_top", t.header.padding_top),
            ("tokens.header.padding_right", t.header.padding_right),
            ("tokens.header.padding_bottom", t.header.padding_bottom),
            ("tokens.header.padding_left", t.header.padding_left),
            ("tokens.header.radius", t.header.radius),
            ("tokens.header.photo_radius", t.header.photo_radius),
            ("tokens.header.photo_gap", t.header.photo_gap),
            ("tokens.heading.bar_gap", t.heading.bar_gap),
            ("tokens.heading.chip_padding_x", t.heading.chip_padding_x),
            ("tokens.heading.chip_padding_y", t.heading.chip_padding_y),
            ("tokens.heading.chip_radius", t.heading.chip_radius),
            ("tokens.entry.card_padding_x", t.entry.card_padding_x),
            ("tokens.entry.card_padding_y", t.entry.card_padding_y),
            ("tokens.entry.card_radius", t.entry.card_radius),
            ("tokens.entry.timeline_indent", t.entry.timeline_indent),
            ("tokens.entry.timeline_dot_top", t.entry.timeline_dot_top),
            (
                "tokens.entry.timeline_dot_ring_width",
                t.entry.timeline_dot_ring_width,
            ),
            ("tokens.entry.bullet_indent", t.entry.bullet_indent),
        ];
        for (field, value) in not_negative {
            if !(value.is_finite() && value >= 0.0) {
                return Err(self.fail(field, "must be a number that is not negative"));
            }
        }
        for (field, value) in [
            ("tokens.letter_spacing.name", t.letter_spacing.name),
            ("tokens.letter_spacing.headline", t.letter_spacing.headline),
            ("tokens.letter_spacing.heading", t.letter_spacing.heading),
        ] {
            if !value.is_finite() {
                return Err(self.fail(field, "must be a number"));
            }
        }
        if let Some(dash) = t.header.rule_dash
            && !dash.iter().all(|d| d.is_finite() && *d > 0.0)
        {
            return Err(self.fail("tokens.header.rule_dash", "dash and gap must be positive"));
        }
        self.check_sections()
    }

    fn check_sections(&self) -> Result<(), ThemeError> {
        let part_gaps = |parts: &EntryParts| {
            EntryPart::ALL
                .into_iter()
                .filter_map(|part| parts.get(part).gap_above)
                .collect::<Vec<_>>()
        };
        let valid = |gap: &f32| gap.is_finite() && *gap >= 0.0;
        if !part_gaps(&self.layout.parts).iter().all(valid) {
            return Err(self.fail("layout.parts", "gaps must be numbers that are not negative"));
        }
        for (kind, section) in &self.sections {
            let gaps = [section.gap_above, section.entry_gap];
            if !gaps
                .into_iter()
                .flatten()
                .chain(part_gaps(&section.parts))
                .all(|gap| valid(&gap))
            {
                return Err(self.fail(
                    &format!("sections.{kind}"),
                    "gaps must be numbers that are not negative",
                ));
            }
        }
        Ok(())
    }

    fn check_colors(&self) -> Result<(), ThemeError> {
        let t = &self.tokens;
        if t.colors.paper.a != 255 {
            return Err(self.fail("tokens.colors.paper", "must be opaque"));
        }
        if t.accent_roles
            .iter()
            .any(|role| !(0.0..=1.0).contains(&role.tint))
        {
            return Err(self.fail("tokens.accent_roles", "tint must be between 0 and 1"));
        }
        Ok(())
    }

    fn check_fonts(&self) -> Result<(), ThemeError> {
        for face in self.tokens.fonts.faces() {
            if find(*face).is_none() {
                return Err(self.fail(
                    "tokens.fonts",
                    &format!(
                        "{} {}{} is not a bundled font",
                        face.family.name(),
                        face.weight,
                        if face.italic { " italic" } else { "" }
                    ),
                ));
            }
        }
        Ok(())
    }

    fn check_separators(&self) -> Result<(), ThemeError> {
        let l = &self.layout;
        for (field, separator) in [
            ("layout.contact_separator", &l.contact_separator),
            ("layout.language_separator", &l.language_separator),
            ("layout.skills_label_separator", &l.skills_label_separator),
            ("layout.skills_item_separator", &l.skills_item_separator),
        ] {
            if separator.is_empty() {
                return Err(self.fail(field, "must not be empty"));
            }
        }
        Ok(())
    }

    /// Letter spacing above this many ems makes text extractors split words into letters.
    fn check_letter_spacing(&self) -> Result<(), ThemeError> {
        let t = &self.tokens;
        for (field, spacing, size) in [
            (
                "tokens.letter_spacing.name",
                t.letter_spacing.name,
                t.sizes.name,
            ),
            (
                "tokens.letter_spacing.headline",
                t.letter_spacing.headline,
                t.sizes.headline,
            ),
            (
                "tokens.letter_spacing.heading",
                t.letter_spacing.heading,
                t.sizes.heading,
            ),
        ] {
            if spacing > MAX_LETTER_SPACING_EM * size + 1e-4 {
                return Err(self.fail(
                    field,
                    "must not exceed 0.08 em: wider spacing splits words for text extractors",
                ));
            }
        }
        Ok(())
    }

    fn check_fit(&self) -> Result<(), ThemeError> {
        let fit = &self.fit;
        for (field, value) in [
            ("fit.min_spacing_scale", fit.min_spacing_scale),
            ("fit.min_font_scale", fit.min_font_scale),
        ] {
            if !(value.is_finite() && value > 0.0 && value <= 1.0) {
                return Err(self.fail(field, "must be a number above 0 and at most 1"));
            }
        }
        Ok(())
    }
}
