//! Resume themes as data.
//!
//! A [`Theme`] is a set of [`Tokens`] (fonts, sizes, colors, spacing, every number the layout
//! needs, all in PDF points) and a few [`LayoutSwitches`] (heading style, header layout, how
//! entries look). Layout code reads a theme and contains no design constants of its
//! own. The 13 built-in themes are embedded as JSON ([`builtin`]), each with a description of
//! how it looks ([`builtin_description`]).
//!
//! A theme can be adapted without leaving the data model: [`Theme::customized`] applies the
//! choices of the Customize panel, [`Theme::with_accent`], [`Theme::with_density`] and
//! [`Theme::with_font_family`] apply the per-version design settings, and a theme survives a trip
//! through a file ([`Theme::to_file_json`], [`Theme::from_file_json`]).

mod builtin;
mod color;
mod customize;
mod error;
mod file;
mod fit;
mod layout;
mod theme;
mod tokens;

pub use builtin::{builtin, builtin_by_id, builtin_description};
pub use color::{Color, ColorParseError};
pub use customize::{
    Accent, ContactSeparator, Density, ENTRY_GAP_RANGE, HEADING_SIZE_RANGE, HeaderAlign,
    HeadingChoice, LINE_HEIGHT_RANGE, NAME_SIZE_RANGE, PART_GAP_RANGE, SECTION_GAP_RANGE,
    SIDE_MARGIN_RANGE, TEXT_SIZE_RANGE, TOP_MARGIN_RANGE, ThemeCustomization,
};
pub use error::{ThemeError, ThemeFileError};
pub use file::FILE_FORMAT_VERSION;
pub use fit::FitBounds;
pub use layout::{
    BulletGlyph, ContactsLayout, EntryPart, EntryParts, EntryStyle, HeaderLayout, HeaderRule,
    HeadingStyle, LinkDisplay, PartColor, PartStyle, SectionOverrides, TextCase,
};
pub use theme::{MAX_LETTER_SPACING_EM, Theme};
pub use tokens::{
    AccentRole, ColorToken, Colors, EntryTokens, Fonts, HeaderTokens, HeadingTokens, LetterSpacing,
    LineHeights, Sizes, Spacing, Tokens,
};
