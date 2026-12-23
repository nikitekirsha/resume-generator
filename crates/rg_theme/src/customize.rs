//! Adapting a theme: the Customize panel, the accent, the density and the font of a version.

use std::ops::RangeInclusive;

use rg_fonts::{Family, bundled, match_face};

use crate::builtin::builtin_by_id;
use crate::color::Color;
use crate::layout::{
    BulletGlyph, ContactsLayout, EntryPart, EntryParts, EntryStyle, HeaderLayout, HeaderRule,
    HeadingStyle, LinkDisplay, PartColor, PartStyle, SectionOverrides, TextCase,
};
use crate::theme::Theme;
use crate::tokens::{AccentRole, ColorToken};

/// Accepted section gaps of the Customize panel, in points.
pub const SECTION_GAP_RANGE: RangeInclusive<f32> = 0.0..=40.0;
/// Accepted line heights of the Customize panel, as multiples of the font size.
pub const LINE_HEIGHT_RANGE: RangeInclusive<f32> = 1.0..=2.0;
/// Accepted gaps between entries, in points.
pub const ENTRY_GAP_RANGE: RangeInclusive<f32> = 0.0..=24.0;
/// Accepted gaps above a part of an entry, in points.
pub const PART_GAP_RANGE: RangeInclusive<f32> = 0.0..=16.0;
/// Accepted sizes of the body text, in points.
pub const TEXT_SIZE_RANGE: RangeInclusive<f32> = 7.0..=12.0;
/// Accepted sizes of the name, in points.
pub const NAME_SIZE_RANGE: RangeInclusive<f32> = 14.0..=36.0;
/// Accepted sizes of section titles, in points.
pub const HEADING_SIZE_RANGE: RangeInclusive<f32> = 7.0..=18.0;
/// Accepted left and right page margins, in points.
pub const SIDE_MARGIN_RANGE: RangeInclusive<f32> = 18.0..=72.0;
/// Accepted top page margins, in points; the bottom margin moves in proportion.
pub const TOP_MARGIN_RANGE: RangeInclusive<f32> = 18.0..=72.0;
/// How far toward white the fill of a card is from the accent, in a theme that had no cards.
const CARD_TINT: f32 = 0.95;

/// `parts` with every gap inside [`PART_GAP_RANGE`] and none for the title, which has the gap
/// between entries above it.
fn clamped_parts(mut parts: EntryParts) -> EntryParts {
    for part in EntryPart::ALL {
        let style = parts.get_mut(part);
        style.gap_above =
            within(style.gap_above, &PART_GAP_RANGE).filter(|_| part != EntryPart::Title);
    }
    parts
}

/// `value` inside `range`; `None` for a number that is not finite.
fn within(value: Option<f32>, range: &RangeInclusive<f32>) -> Option<f32> {
    value
        .filter(|value| value.is_finite())
        .map(|value| value.clamp(*range.start(), *range.end()))
}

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
    /// A thin bar before the title.
    Bar,
    /// The title centered over a rule as wide as the page.
    Centered,
}

/// Where the header's text stands. A header on a tinted block keeps its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderAlign {
    /// At the start of the line.
    Left,
    /// Centered.
    Centered,
}

/// What stands between contacts in a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContactSeparator {
    /// A middle dot.
    Dot,
    /// A vertical bar.
    Bar,
    /// A bullet.
    Bullet,
}

impl ContactSeparator {
    const ALL: [Self; 3] = [Self::Dot, Self::Bar, Self::Bullet];

    /// The separator as a theme stores it, spaces included.
    pub fn text(self) -> &'static str {
        match self {
            Self::Dot => "  \u{00B7}  ",
            Self::Bar => "  |  ",
            Self::Bullet => "  \u{2022}  ",
        }
    }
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
    /// Where the header's text stands.
    pub header: Option<HeaderAlign>,
    /// How the contacts are arranged.
    pub contacts: Option<ContactsLayout>,
    /// What stands between contacts in a row.
    pub separator: Option<ContactSeparator>,
    /// How the address of a link contact is printed.
    pub links: Option<LinkDisplay>,
    /// How entries are set apart.
    pub entries: Option<EntryStyle>,
    /// The colors of the parts of an entry and the gaps above them, in points, clamped to
    /// [`PART_GAP_RANGE`]; a part or a value left out stays.
    pub parts: EntryParts,
    /// Gap between entries, in points; clamped to [`ENTRY_GAP_RANGE`].
    pub entry_gap: Option<f32>,
    /// Size of the body text, in points; clamped to [`TEXT_SIZE_RANGE`].
    pub text_size: Option<f32>,
    /// Size of the name, in points; clamped to [`NAME_SIZE_RANGE`].
    pub name_size: Option<f32>,
    /// Size of section titles, in points; clamped to [`HEADING_SIZE_RANGE`].
    pub heading_size: Option<f32>,
    /// Left and right page margin, in points; clamped to [`SIDE_MARGIN_RANGE`].
    pub side_margin: Option<f32>,
    /// Top page margin, in points; clamped to [`TOP_MARGIN_RANGE`].
    pub top_margin: Option<f32>,
}

impl Theme {
    /// The Customize panel's choices as this theme currently has them, the inverse of
    /// [`Theme::customized`]. `heading` is `None` for plain titles in lower case, `header` for
    /// a header on a block and `separator` for one the panel does not offer.
    pub fn customization(&self) -> ThemeCustomization {
        let heading = match (self.layout.heading_style, self.layout.heading_case) {
            (HeadingStyle::Rule, _) => Some(HeadingChoice::Rule),
            (HeadingStyle::Chip, _) => Some(HeadingChoice::Chip),
            (HeadingStyle::Bar, _) => Some(HeadingChoice::Bar),
            (HeadingStyle::Centered, _) => Some(HeadingChoice::Centered),
            (HeadingStyle::Plain, TextCase::Upper) => Some(HeadingChoice::Caps),
            (HeadingStyle::Plain, TextCase::AsWritten) => Some(HeadingChoice::Standard),
            (HeadingStyle::Plain, TextCase::Lower) => None,
        };
        let header = match self.layout.header_layout {
            HeaderLayout::Left => Some(HeaderAlign::Left),
            HeaderLayout::Centered => Some(HeaderAlign::Centered),
            HeaderLayout::Block => None,
        };
        let (layout, t) = (&self.layout, &self.tokens);
        ThemeCustomization {
            heading,
            bullet: Some(layout.bullet),
            section_gap: Some(t.spacing.section_gap),
            line_height: Some(t.line_heights.bullets),
            header,
            contacts: Some(layout.contacts),
            separator: ContactSeparator::ALL
                .into_iter()
                .find(|separator| separator.text() == layout.contact_separator),
            links: Some(layout.contact_links),
            entries: Some(layout.entry_style),
            parts: self.parts(),
            entry_gap: Some(t.spacing.entry_gap),
            text_size: Some(t.sizes.body),
            name_size: Some(t.sizes.name),
            heading_size: Some(t.sizes.heading),
            side_margin: Some(t.spacing.page_x),
            top_margin: Some(t.spacing.page_top),
        }
    }

    /// The theme with the Customize panel's choices applied.
    ///
    /// Heading choices: `Rule`, `Chip`, `Bar` and `Centered` set that style, keeping the
    /// theme's letter case; `Caps` sets plain titles in upper case; `Standard` plain titles as
    /// written. The line height sets the bullets' line height and moves the body line height by
    /// the same factor, so the proportion between them stays. Non-finite numbers are ignored.
    ///
    /// The header's place is left alone on a block. A centered header takes a rule under it in
    /// place of a bar at its side. Cards get a fill from the accent in a theme that had none.
    /// The text size moves every text but the name and the section titles in proportion; a
    /// size takes its letter spacing along. The top margin moves the bottom one in proportion.
    pub fn customized(&self, customization: &ThemeCustomization) -> Self {
        let mut theme = self.clone();
        theme.apply_header(customization);
        theme.apply_sizes(customization);
        theme.apply_spacing(customization);
        if let Some(style) = customization.entries {
            theme.set_entry_style(style);
        }
        theme.layout.parts = theme
            .layout
            .parts
            .merged(clamped_parts(customization.parts));
        match customization.heading {
            Some(HeadingChoice::Rule) => theme.layout.heading_style = HeadingStyle::Rule,
            Some(HeadingChoice::Chip) => theme.layout.heading_style = HeadingStyle::Chip,
            Some(HeadingChoice::Bar) => theme.layout.heading_style = HeadingStyle::Bar,
            Some(HeadingChoice::Centered) => theme.layout.heading_style = HeadingStyle::Centered,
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

    fn apply_header(&mut self, customization: &ThemeCustomization) {
        let on_block = self.layout.header_layout == HeaderLayout::Block;
        match customization.header.filter(|_| !on_block) {
            Some(HeaderAlign::Left) => self.layout.header_layout = HeaderLayout::Left,
            Some(HeaderAlign::Centered) => {
                self.layout.header_layout = HeaderLayout::Centered;
                if self.layout.header_rule == HeaderRule::Left {
                    // The bar's room goes with it, and the rule gets the room the built-in
                    // themes give a rule under the header.
                    self.layout.header_rule = HeaderRule::Bottom;
                    self.tokens.header.padding_left = self.tokens.header.padding_right;
                    if let Some(standard) = builtin_by_id("standard") {
                        let below = standard.tokens.header.padding_bottom;
                        let padding = &mut self.tokens.header.padding_bottom;
                        *padding = padding.max(below);
                    }
                }
            }
            None => {}
        }
        if let Some(contacts) = customization.contacts {
            self.layout.contacts = contacts;
        }
        if let Some(separator) = customization.separator {
            separator
                .text()
                .clone_into(&mut self.layout.contact_separator);
        }
        if let Some(links) = customization.links {
            self.layout.contact_links = links;
        }
    }

    fn apply_sizes(&mut self, customization: &ThemeCustomization) {
        let t = &mut self.tokens;
        if let Some(size) = within(customization.text_size, &TEXT_SIZE_RANGE) {
            let factor = size / t.sizes.body;
            t.sizes.body = size;
            for other in [
                &mut t.sizes.entry_title,
                &mut t.sizes.meta,
                &mut t.sizes.contacts,
                &mut t.sizes.headline,
                &mut t.letter_spacing.headline,
            ] {
                *other *= factor;
            }
        }
        if let Some(size) = within(customization.name_size, &NAME_SIZE_RANGE) {
            t.letter_spacing.name *= size / t.sizes.name;
            t.sizes.name = size;
        }
        if let Some(size) = within(customization.heading_size, &HEADING_SIZE_RANGE) {
            t.letter_spacing.heading *= size / t.sizes.heading;
            t.sizes.heading = size;
        }
    }

    fn apply_spacing(&mut self, customization: &ThemeCustomization) {
        let s = &mut self.tokens.spacing;
        if let Some(gap) = within(customization.entry_gap, &ENTRY_GAP_RANGE) {
            s.entry_gap = gap;
        }
        if let Some(margin) = within(customization.side_margin, &SIDE_MARGIN_RANGE) {
            s.page_x = margin;
        }
        if let Some(margin) = within(customization.top_margin, &TOP_MARGIN_RANGE) {
            s.page_bottom = if s.page_top > 0.0 {
                s.page_bottom * margin / s.page_top
            } else {
                margin
            };
            s.page_top = margin;
        }
    }

    /// Sets how entries are set apart. Cards need a fill, which a theme without cards leaves
    /// transparent: it becomes a light tint of the accent and follows the accent from then
    /// on. Cards separate by their own padding, the other styles by the space the built-in
    /// themes put above an entry.
    fn set_entry_style(&mut self, style: EntryStyle) {
        self.layout.entry_style = style;
        let t = &mut self.tokens;
        if style == EntryStyle::Card {
            t.spacing.entry_separation = 0.0;
            if t.colors.card_fill.a == 0 {
                t.colors.card_fill = t.colors.accent.tinted(CARD_TINT);
                t.accent_roles.push(AccentRole {
                    token: ColorToken::CardFill,
                    tint: CARD_TINT,
                });
            }
        } else if t.spacing.entry_separation <= 0.0
            && let Some(standard) = builtin_by_id("standard")
        {
            t.spacing.entry_separation = standard.tokens.spacing.entry_separation;
        }
    }

    /// What sections of kind `kind` (`experience`, `projects`) do differently from the rest of
    /// the theme, when anything.
    pub fn section(&self, kind: &str) -> SectionOverrides {
        self.sections.get(kind).copied().unwrap_or_default()
    }

    /// The theme with `overrides` laid over what sections of kind `kind` already do
    /// differently; gaps are clamped like the theme's own.
    pub fn with_section(&self, kind: &str, overrides: SectionOverrides) -> Self {
        let mut theme = self.clone();
        let merged = theme.section(kind).merged(SectionOverrides {
            gap_above: within(overrides.gap_above, &SECTION_GAP_RANGE),
            entry_gap: within(overrides.entry_gap, &ENTRY_GAP_RANGE),
            parts: clamped_parts(overrides.parts),
            ..overrides
        });
        if merged.is_empty() {
            theme.sections.remove(kind);
        } else {
            theme.sections.insert(kind.to_owned(), merged);
        }
        theme
    }

    /// The theme with sections of kind `kind` following it in everything again.
    pub fn without_section(&self, kind: &str) -> Self {
        let mut theme = self.clone();
        theme.sections.remove(kind);
        theme
    }

    /// The theme sections of kind `kind` are laid out with: this one with what that kind does
    /// differently.
    pub fn for_section(&self, kind: &str) -> Self {
        let overrides = self.section(kind);
        let mut theme = self.clone();
        if let Some(style) = overrides.entries {
            theme.set_entry_style(style);
        }
        if let Some(bullet) = overrides.bullet {
            theme.layout.bullet = bullet;
        }
        theme.layout.parts = theme.layout.parts.merged(overrides.parts);
        if let Some(gap) = overrides.gap_above {
            theme.tokens.spacing.section_gap = gap;
        }
        if let Some(gap) = overrides.entry_gap {
            theme.tokens.spacing.entry_gap = gap;
        }
        theme
    }

    /// The look of `part` of an entry: what the theme's parts say, else what its tokens give
    /// it. The title has no gap of its own.
    pub fn part(&self, part: EntryPart) -> PartStyle {
        let spacing = &self.tokens.spacing;
        let (color, gap) = match part {
            EntryPart::Title => (PartColor::Ink, None),
            EntryPart::Place => (PartColor::Muted, Some(spacing.entry_inner_gap)),
            EntryPart::Description => (PartColor::Ink, Some(spacing.entry_inner_gap)),
            EntryPart::Bullets => (
                PartColor::Ink,
                Some(spacing.entry_inner_gap + spacing.bullets_top),
            ),
            EntryPart::Keywords => (PartColor::Muted, Some(spacing.keywords_top)),
        };
        let own = self.layout.parts.get(part);
        PartStyle {
            color: own.color.or(Some(color)),
            gap_above: gap.map(|gap| own.gap_above.unwrap_or(gap)),
        }
    }

    /// The look of every part of an entry, see [`Theme::part`].
    pub fn parts(&self) -> EntryParts {
        let mut parts = EntryParts::default();
        for part in EntryPart::ALL {
            *parts.get_mut(part) = self.part(part);
        }
        parts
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
