//! The tokens of a theme. Lengths are PDF points, line heights are multiples of the font size,
//! colors are sRGB.

use rg_fonts::Face;
use serde::{Deserialize, Serialize};

use crate::color::Color;

macro_rules! colors {
    ($($(#[doc = $doc:literal])+ $field:ident => $variant:ident,)+) => {
        /// The colors of a theme.
        #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct Colors {
            $($(#[doc = $doc])+ pub $field: Color,)+
        }

        /// Names a field of [`Colors`].
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum ColorToken {
            $($(#[doc = $doc])+ $variant,)+
        }

        impl Colors {
            /// The color a token names.
            pub fn get(&self, token: ColorToken) -> Color {
                match token { $(ColorToken::$variant => self.$field,)+ }
            }

            /// Replaces the color a token names.
            pub fn set(&mut self, token: ColorToken, color: Color) {
                match token { $(ColorToken::$variant => self.$field = color,)+ }
            }
        }
    };
}

colors! {
    /// Page background.
    paper => Paper,
    /// Body text.
    ink => Ink,
    /// Secondary text: places.
    muted => Muted,
    /// The theme's accent; other tokens that follow it are listed in `accent_roles`.
    accent => Accent,
    /// The name.
    name => Name,
    /// The headline under the name.
    headline => Headline,
    /// The contact line.
    contacts => Contacts,
    /// Section titles (for the chip style the chip's own text color is `heading_chip_text`).
    heading => Heading,
    /// The rule of a section title.
    heading_rule => HeadingRule,
    /// The bar of the `bar` heading style.
    heading_bar => HeadingBar,
    /// The pill behind a chip heading.
    heading_chip_fill => HeadingChipFill,
    /// The text inside a chip heading.
    heading_chip_text => HeadingChipText,
    /// The rule that closes the header (bottom or left); transparent when there is none.
    header_rule => HeaderRule,
    /// The block behind the header; transparent unless the header is a block.
    header_fill => HeaderFill,
    /// The card behind an entry; transparent unless entries are cards.
    card_fill => CardFill,
    /// Dates.
    period => Period,
    /// The vertical line of the timeline entry style.
    timeline_line => TimelineLine,
    /// The dot of the timeline entry style.
    timeline_dot => TimelineDot,
}

/// A color token that follows the accent: when the accent changes, the token becomes the accent
/// mixed toward white by `tint` (0 is the accent itself).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccentRole {
    /// The token that follows the accent.
    pub token: ColorToken,
    /// How far toward white, 0 to 1.
    pub tint: f32,
}

/// The font of every text role; a [`Face`] names an exact bundled file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fonts {
    /// The name.
    pub name: Face,
    /// The headline.
    pub headline: Face,
    /// Section titles.
    pub heading: Face,
    /// The contact line.
    pub contacts: Face,
    /// Body text, bullets, skills and languages.
    pub body: Face,
    /// The title line of an entry.
    pub entry_title: Face,
    /// Dates.
    pub meta: Face,
    /// The place of an entry.
    pub place: Face,
}

impl Fonts {
    /// Every role's face, for checks and bulk edits.
    pub fn faces_mut(&mut self) -> [&mut Face; 8] {
        [
            &mut self.name,
            &mut self.headline,
            &mut self.heading,
            &mut self.contacts,
            &mut self.body,
            &mut self.entry_title,
            &mut self.meta,
            &mut self.place,
        ]
    }

    /// Every role's face.
    pub fn faces(&self) -> [&Face; 8] {
        [
            &self.name,
            &self.headline,
            &self.heading,
            &self.contacts,
            &self.body,
            &self.entry_title,
            &self.meta,
            &self.place,
        ]
    }
}

/// Font sizes in points.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sizes {
    /// The name.
    pub name: f32,
    /// The headline.
    pub headline: f32,
    /// The contact line.
    pub contacts: f32,
    /// Section titles.
    pub heading: f32,
    /// The title line of an entry.
    pub entry_title: f32,
    /// Dates and places.
    pub meta: f32,
    /// Body text, bullets, skills and languages.
    pub body: f32,
}

/// Extra space after every letter, in points; negative tightens.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LetterSpacing {
    /// The name.
    pub name: f32,
    /// The headline.
    pub headline: f32,
    /// Section titles.
    pub heading: f32,
}

/// Line heights as multiples of the font size. Text not listed here uses the font's own line
/// height (ascent, descent and line gap from `rg_fonts`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LineHeights {
    /// Summary and skills text.
    pub body: f32,
    /// Bullets.
    pub bullets: f32,
}

/// Distances between page parts, in points.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spacing {
    /// Page margin above the header.
    pub page_top: f32,
    /// Page margin below the last section.
    pub page_bottom: f32,
    /// Left and right page margin.
    pub page_x: f32,
    /// Between sections.
    pub section_gap: f32,
    /// Between entries; also between an entry section's title and its first entry (Experience and
    /// Education alike).
    pub entry_gap: f32,
    /// Between a section title and its content (text, skills, languages).
    pub heading_gap: f32,
    /// Inside a title: between the text and its rule or bar.
    pub heading_inner_gap: f32,
    /// Between the name, the headline and the contact line.
    pub header_gap: f32,
    /// Extra space above every entry after the first, on top of `entry_gap`. Zero for cards, which
    /// separate by their own padding.
    pub entry_separation: f32,
    /// Between the lines of an entry (title, place, bullets).
    pub entry_inner_gap: f32,
    /// Above the first bullet of an entry.
    pub bullets_top: f32,
    /// Between bullets.
    pub bullet_gap: f32,
    /// Above the keywords line of an entry, so that it does not read as one more bullet.
    #[serde(
        default = "default_keywords_top",
        skip_serializing_if = "is_default_keywords_top"
    )]
    pub keywords_top: f32,
}

// Theme files written before the keywords line had a gap of its own get this one, and a file
// that keeps it leaves it out.
fn default_keywords_top() -> f32 {
    4.5
}

#[allow(clippy::trivially_copy_pass_by_ref)] // the signature serde asks for
fn is_default_keywords_top(value: &f32) -> bool {
    (*value - default_keywords_top()).abs() < f32::EPSILON
}

/// Numbers of the header.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeaderTokens {
    /// Padding above the name.
    pub padding_top: f32,
    /// Padding right of the text.
    pub padding_right: f32,
    /// Padding under the contact line, before the rule.
    pub padding_bottom: f32,
    /// Padding left of the text (the space after a left bar).
    pub padding_left: f32,
    /// Corner radius of a block header; 0 otherwise.
    pub radius: f32,
    /// Thickness of the header rule.
    pub rule_width: f32,
    /// Dash and gap lengths of the header rule; `None` for a solid rule.
    pub rule_dash: Option<[f32; 2]>,
    /// Side of the square photo box, when the version shows a photo.
    #[serde(default = "default_photo_size")]
    pub photo_size: f32,
    /// Corner radius of the photo; half its side makes a circle.
    #[serde(default = "default_photo_radius")]
    pub photo_radius: f32,
    /// Space between the photo and the text of the header.
    #[serde(default = "default_photo_gap")]
    pub photo_gap: f32,
}

// Theme files written before photos were drawn have no photo tokens: they get about an inch,
// round, with a gap like the header's own.
fn default_photo_size() -> f32 {
    72.0
}

fn default_photo_radius() -> f32 {
    36.0
}

fn default_photo_gap() -> f32 {
    18.0
}

/// Numbers of section titles. Chip and bar numbers are set in every theme so that a theme can be
/// switched to those styles.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeadingTokens {
    /// Thickness of the title rule.
    pub rule_width: f32,
    /// Thickness of the bar of the bar style.
    pub bar_width: f32,
    /// Space between the bar and the title.
    pub bar_gap: f32,
    /// Horizontal padding inside a chip.
    pub chip_padding_x: f32,
    /// Vertical padding inside a chip.
    pub chip_padding_y: f32,
    /// Corner radius of a chip; larger than half its height makes a pill.
    pub chip_radius: f32,
}

/// Numbers of entries. Card and timeline numbers are set in every theme so that a theme can be
/// switched to those styles.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EntryTokens {
    /// Horizontal padding inside a card.
    pub card_padding_x: f32,
    /// Vertical padding inside a card.
    pub card_padding_y: f32,
    /// Corner radius of a card.
    pub card_radius: f32,
    /// Space between the timeline line and the entry's text.
    pub timeline_indent: f32,
    /// Thickness of the timeline line.
    pub timeline_line_width: f32,
    /// Diameter of the timeline dot; the dot is centered on the line.
    pub timeline_dot_diameter: f32,
    /// Distance from the entry's top to the top of the dot.
    pub timeline_dot_top: f32,
    /// Stroke of the hollow dots (every entry but the first).
    pub timeline_dot_ring_width: f32,
    /// Distance from the bullet marker's left edge to the bullet text.
    pub bullet_indent: f32,
}

/// All numbers, fonts and colors of a theme.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tokens {
    /// Colors.
    pub colors: Colors,
    /// Color tokens that follow the accent, see [`crate::Theme::with_accent`].
    pub accent_roles: Vec<AccentRole>,
    /// Fonts.
    pub fonts: Fonts,
    /// Font sizes.
    pub sizes: Sizes,
    /// Letter spacing.
    pub letter_spacing: LetterSpacing,
    /// Line heights.
    pub line_heights: LineHeights,
    /// Page and block spacing.
    pub spacing: Spacing,
    /// Header numbers.
    pub header: HeaderTokens,
    /// Section title numbers.
    pub heading: HeadingTokens,
    /// Entry numbers.
    pub entry: EntryTokens,
}
