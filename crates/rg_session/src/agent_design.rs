//! The design of a version in the words agents use: the name of every value of the Design tab
//! and of "Customize theme", reading those names back with errors that list what is allowed,
//! a version's design as it stands, and every option to choose from.

use std::ops::RangeInclusive;

use rg_fonts::{Family, FamilyClass};
use rg_model::{Accent, AccentName, Density, FontChoice, PageSize, ThemeRef, VersionDesign};
use rg_theme::{
    BulletGlyph, Color, ContactSeparator, ContactsLayout, ENTRY_GAP_RANGE, EntryPart, EntryParts,
    EntryStyle, HEADING_SIZE_RANGE, HeaderAlign, HeaderLayout, HeadingChoice, HeadingStyle,
    LINE_HEIGHT_RANGE, LinkDisplay, NAME_SIZE_RANGE, PART_GAP_RANGE, PartColor, SECTION_GAP_RANGE,
    SIDE_MARGIN_RANGE, SectionOverrides, TEXT_SIZE_RANGE, TOP_MARGIN_RANGE, builtin, builtin_by_id,
    builtin_description,
};
use serde::Serialize;

use crate::error::{Result, SessionError};
use crate::pipeline::base_theme;

/// The accents by name, with the swatch each stands for.
const ACCENTS: [(&str, AccentName, rg_theme::Accent); 4] = [
    ("violet", AccentName::Violet, rg_theme::Accent::Violet),
    ("blue", AccentName::Blue, rg_theme::Accent::Blue),
    ("teal", AccentName::Teal, rg_theme::Accent::Teal),
    ("orange", AccentName::Orange, rg_theme::Accent::Orange),
];
/// The accent that keeps the theme's own color.
const THEME_ACCENT: &str = "default";
/// The paper sizes by name.
const PAPERS: [(&str, PageSize); 2] = [("a4", PageSize::A4), ("letter", PageSize::UsLetter)];
/// The densities by name.
const DENSITIES: [(&str, Density); 2] =
    [("regular", Density::Regular), ("compact", Density::Compact)];
/// The font that keeps the theme's own families.
const THEME_FONT: &str = "default";
/// The heading styles of "Customize theme" by name.
const HEADINGS: [(&str, HeadingChoice); 6] = [
    ("rule", HeadingChoice::Rule),
    ("caps", HeadingChoice::Caps),
    ("standard", HeadingChoice::Standard),
    ("chip", HeadingChoice::Chip),
    ("bar", HeadingChoice::Bar),
    ("centered", HeadingChoice::Centered),
];
/// The bullet markers of "Customize theme" by name.
const BULLETS: [(&str, BulletGlyph); 2] = [("dot", BulletGlyph::Dot), ("dash", BulletGlyph::Dash)];
/// The places of the header's text by name.
const HEADERS: [(&str, HeaderAlign); 2] = [
    ("left", HeaderAlign::Left),
    ("centered", HeaderAlign::Centered),
];
/// The arrangements of the contacts by name.
const CONTACTS: [(&str, ContactsLayout); 3] = [
    ("row", ContactsLayout::Row),
    ("lines", ContactsLayout::Lines),
    ("columns", ContactsLayout::Columns),
];
/// The separators of contacts in a row by name.
const SEPARATORS: [(&str, ContactSeparator); 3] = [
    ("dot", ContactSeparator::Dot),
    ("bar", ContactSeparator::Bar),
    ("bullet", ContactSeparator::Bullet),
];
/// The ways to print a link contact by name.
const LINKS: [(&str, LinkDisplay); 2] =
    [("full", LinkDisplay::Full), ("short", LinkDisplay::Short)];
/// The entry styles by name.
const ENTRIES: [(&str, EntryStyle); 3] = [
    ("plain", EntryStyle::Plain),
    ("timeline", EntryStyle::Timeline),
    ("cards", EntryStyle::Card),
];
/// The parts of an entry by name.
const PARTS: [(&str, EntryPart); 5] = [
    ("title", EntryPart::Title),
    ("place", EntryPart::Place),
    ("description", EntryPart::Description),
    ("bullets", EntryPart::Bullets),
    ("keywords", EntryPart::Keywords),
];
/// The colors of a part of an entry by name.
const PART_COLORS: [(&str, PartColor); 3] = [
    ("text", PartColor::Ink),
    ("grey", PartColor::Muted),
    ("accent", PartColor::Accent),
];

fn names<T>(list: &[(&'static str, T)]) -> String {
    list.iter()
        .map(|(name, _)| *name)
        .collect::<Vec<_>>()
        .join(", ")
}

fn by_name<T: Copy>(list: &[(&'static str, T)], text: &str, what: &str) -> Result<T> {
    let wanted = text.trim().to_lowercase();
    list.iter()
        .find(|(name, _)| *name == wanted)
        .map(|(_, value)| *value)
        .ok_or_else(|| {
            SessionError::NotApplicable(format!("{text:?} is not a {what}; use {}", names(list)))
        })
}

fn name_of<T: PartialEq>(list: &[(&'static str, T)], value: &T) -> &'static str {
    list.iter()
        .find(|(_, known)| known == value)
        .map_or("", |(name, _)| name)
}

/// The built-in theme `text` names, by its id.
pub(crate) fn read_theme(text: &str) -> Result<String> {
    let id = text.trim().to_lowercase();
    if builtin_by_id(&id).is_some() {
        return Ok(id);
    }
    let known: Vec<&str> = builtin().iter().map(|t| t.id.as_str()).collect();
    Err(SessionError::NotApplicable(format!(
        "there is no theme {id:?}; the themes are {}",
        known.join(", ")
    )))
}

/// The accent `text` names: `default`, a swatch's name or a `#RRGGBB` color.
pub(crate) fn read_accent(text: &str) -> Result<Accent> {
    let wanted = text.trim().to_lowercase();
    if wanted == THEME_ACCENT {
        return Ok(Accent::ThemeDefault);
    }
    if let Some((_, name, _)) = ACCENTS.iter().find(|(known, _, _)| *known == wanted) {
        return Ok(Accent::Named(*name));
    }
    let custom = Accent::Custom(wanted.to_uppercase());
    if custom.is_valid() {
        return Ok(custom);
    }
    Err(SessionError::NotApplicable(format!(
        "{text:?} is not an accent; use {THEME_ACCENT}, {} or a color like #7C3AED",
        ACCENTS.map(|(name, _, _)| name).join(", ")
    )))
}

/// The paper size `text` names: `a4` or `letter`.
pub(crate) fn read_paper(text: &str) -> Result<PageSize> {
    by_name(&PAPERS, text, "paper size")
}

/// The density `text` names: `regular` or `compact`.
pub(crate) fn read_density(text: &str) -> Result<Density> {
    by_name(&DENSITIES, text, "density")
}

/// The font `text` names: `default` for the theme's own, or a bundled family.
pub(crate) fn read_font(text: &str) -> Result<FontChoice> {
    if text.trim().eq_ignore_ascii_case(THEME_FONT) {
        return Ok(FontChoice::ThemeDefault);
    }
    Family::parse(text)
        .map(|family| FontChoice::Family(family.name().to_owned()))
        .ok_or_else(|| {
            let families: Vec<&str> = Family::ALL.iter().map(|f| f.name()).collect();
            SessionError::NotApplicable(format!(
                "{text:?} is not a font; use {THEME_FONT} or one of {}",
                families.join(", ")
            ))
        })
}

/// The heading style `text` names: `rule`, `caps`, `standard` or `chip`.
pub(crate) fn read_heading(text: &str) -> Result<HeadingChoice> {
    by_name(&HEADINGS, text, "heading style")
}

/// The bullet marker `text` names: `dot` or `dash`.
pub(crate) fn read_bullet(text: &str) -> Result<BulletGlyph> {
    by_name(&BULLETS, text, "bullet")
}

/// The place of the header's text `text` names: `left` or `centered`.
pub(crate) fn read_header(text: &str) -> Result<HeaderAlign> {
    by_name(&HEADERS, text, "place of the header")
}

/// The arrangement of the contacts `text` names: `row`, `lines` or `columns`.
pub(crate) fn read_contacts(text: &str) -> Result<ContactsLayout> {
    by_name(&CONTACTS, text, "arrangement of the contacts")
}

/// The separator of contacts `text` names: `dot`, `bar` or `bullet`.
pub(crate) fn read_separator(text: &str) -> Result<ContactSeparator> {
    by_name(&SEPARATORS, text, "separator of contacts")
}

/// The way to print link contacts `text` names: `full` or `short`.
pub(crate) fn read_links(text: &str) -> Result<LinkDisplay> {
    by_name(&LINKS, text, "way to print links")
}

/// The entry style `text` names: `plain`, `timeline` or `cards`.
pub(crate) fn read_entries(text: &str) -> Result<EntryStyle> {
    by_name(&ENTRIES, text, "entry style")
}

/// The part of an entry `text` names: `title`, `place`, `description`, `bullets` or
/// `keywords`.
pub(crate) fn read_part(text: &str) -> Result<EntryPart> {
    by_name(&PARTS, text, "part of an entry")
}

/// The color of a part of an entry `text` names: `text`, `grey` or `accent`.
pub(crate) fn read_part_color(text: &str) -> Result<PartColor> {
    by_name(&PART_COLORS, text, "color of a part")
}

/// The parts of `parts` that say something, as an agent reads them.
fn part_states(parts: &EntryParts) -> Vec<PartState> {
    PARTS
        .iter()
        .map(|(name, part)| (name, parts.get(*part)))
        .filter(|(_, style)| style.color.is_some() || style.gap_above.is_some())
        .map(|(name, style)| PartState {
            part: name,
            color: style.color.map(|color| name_of(&PART_COLORS, &color)),
            gap_above: style.gap_above.map(two_decimals),
        })
        .collect()
}

/// A part of an entry as an agent reads it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PartState {
    /// `title`, `place`, `description`, `bullets` or `keywords`.
    pub part: &'static str,
    /// `text`, `grey` or `accent`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<&'static str>,
    /// The space above it, in points; the title has none of its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gap_above: Option<f64>,
}

/// `value` of setting `name` when it lies in `range`; refused with the range otherwise.
pub(crate) fn read_in_range(name: &str, value: f32, range: &RangeInclusive<f32>) -> Result<f32> {
    if value.is_finite() && range.contains(&value) {
        Ok(value)
    } else {
        Err(SessionError::NotApplicable(format!(
            "{name} {value} is outside {} to {}",
            range.start(),
            range.end()
        )))
    }
}

/// The name of an accent as agents write it.
fn accent_name(accent: &Accent) -> String {
    match accent {
        Accent::ThemeDefault => THEME_ACCENT.to_owned(),
        Accent::Named(name) => ACCENTS
            .iter()
            .find(|(_, known, _)| known == name)
            .map_or_default(|(text, _, _)| (*text).to_owned()),
        Accent::Custom(hex) => hex.clone(),
    }
}

/// The design of a version as an agent reads it: every setting by the name `set_design`
/// takes, and the theme's "Customize theme" values.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DesignState {
    /// The theme's id: a built-in id, or the id of a customized or imported theme.
    pub theme: String,
    /// The theme's name.
    pub theme_name: String,
    /// Whether the theme was customized or imported rather than used as built in.
    pub custom_theme: bool,
    /// `default`, a swatch's name or a `#RRGGBB` color.
    pub accent: String,
    /// `a4` or `letter`.
    pub paper: &'static str,
    /// `regular` or `compact`.
    pub density: &'static str,
    /// `default` or a family's name.
    pub font: String,
    /// Whether spacing and type shrink until the resume fits one page.
    pub fit_to_one_page: bool,
    /// The heading style; `None` for a style "Customize theme" does not offer.
    pub heading: Option<&'static str>,
    /// `dot` or `dash`.
    pub bullet: &'static str,
    /// The gap between sections, in points, to two decimals.
    pub section_gap: f64,
    /// The line height of bullets, as a multiple of the font size, to two decimals.
    pub line_height: f64,
    /// Whether the version shows the resume's photo, when it has one.
    pub photo: bool,
    /// `left` or `centered`; `None` for a header on a tinted block, which keeps its place.
    pub header: Option<&'static str>,
    /// `row`, `lines` or `columns`.
    pub contacts: &'static str,
    /// `dot`, `bar` or `bullet`; `None` for a separator of the theme's own.
    pub contact_separator: Option<&'static str>,
    /// `full` or `short`.
    pub links: &'static str,
    /// `plain`, `timeline` or `cards`.
    pub entries: &'static str,
    /// The gap between entries, in points.
    pub entry_gap: f64,
    /// The parts of an entry (title, place, description, bullets, keywords line), each with
    /// its color and the space above it.
    pub entry_parts: Vec<PartState>,
    /// The size of the body text, in points.
    pub text_size: f64,
    /// The size of the name, in points.
    pub name_size: f64,
    /// The size of section titles, in points.
    pub heading_size: f64,
    /// The left and right page margins, in points.
    pub side_margin: f64,
    /// The top page margin, in points.
    pub top_margin: f64,
    /// What sections of one kind do differently from the rest, by the kind's name; left out
    /// when every section follows the theme.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sections: Vec<SectionState>,
}

/// What sections of one kind do differently from the rest of the page.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SectionState {
    /// The kind of section: `experience`, `projects`.
    pub section: String,
    /// Its entry style.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entries: Option<&'static str>,
    /// Its bullet marker.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bullet: Option<&'static str>,
    /// The gap above it, in points.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section_gap: Option<f64>,
    /// The gap between its entries, in points.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entry_gap: Option<f64>,
    /// What the parts of its entries do differently.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub entry_parts: Vec<PartState>,
}

fn section_state(kind: &str, overrides: SectionOverrides) -> SectionState {
    SectionState {
        section: kind.to_owned(),
        entries: overrides.entries.map(|style| name_of(&ENTRIES, &style)),
        bullet: overrides.bullet.map(|bullet| name_of(&BULLETS, &bullet)),
        section_gap: overrides.gap_above.map(two_decimals),
        entry_gap: overrides.entry_gap.map(two_decimals),
        entry_parts: part_states(&overrides.parts),
    }
}

/// `value` to two decimals, as an agent reads a number: 1.45 rather than 1.4500000476837158.
fn two_decimals(value: f32) -> f64 {
    (f64::from(value) * 100.0).round() / 100.0
}

/// `design` as an agent reads it.
pub fn design_state(design: &VersionDesign) -> DesignState {
    let theme = base_theme(design);
    let choices = theme.customization();
    DesignState {
        custom_theme: matches!(design.theme, ThemeRef::Custom(_)),
        theme: theme.id.clone(),
        theme_name: theme.name.clone(),
        accent: accent_name(&design.accent),
        paper: name_of(&PAPERS, &design.page),
        density: name_of(&DENSITIES, &design.density),
        font: match &design.font {
            FontChoice::ThemeDefault => THEME_FONT.to_owned(),
            FontChoice::Family(name) => name.clone(),
        },
        fit_to_one_page: design.fit_to_one_page,
        heading: choices.heading.map(|heading| name_of(&HEADINGS, &heading)),
        bullet: name_of(&BULLETS, &choices.bullet.unwrap_or(theme.layout.bullet)),
        section_gap: two_decimals(
            choices
                .section_gap
                .unwrap_or(theme.tokens.spacing.section_gap),
        ),
        line_height: two_decimals(
            choices
                .line_height
                .unwrap_or(theme.tokens.line_heights.bullets),
        ),
        photo: design.photo_visible,
        header: choices.header.map(|header| name_of(&HEADERS, &header)),
        contacts: name_of(&CONTACTS, &theme.layout.contacts),
        contact_separator: choices
            .separator
            .map(|separator| name_of(&SEPARATORS, &separator)),
        links: name_of(&LINKS, &theme.layout.contact_links),
        entries: name_of(&ENTRIES, &theme.layout.entry_style),
        entry_gap: two_decimals(theme.tokens.spacing.entry_gap),
        entry_parts: part_states(&theme.parts()),
        text_size: two_decimals(theme.tokens.sizes.body),
        name_size: two_decimals(theme.tokens.sizes.name),
        heading_size: two_decimals(theme.tokens.sizes.heading),
        side_margin: two_decimals(theme.tokens.spacing.page_x),
        top_margin: two_decimals(theme.tokens.spacing.page_top),
        sections: theme
            .sections
            .iter()
            .map(|(kind, overrides)| section_state(kind, *overrides))
            .collect(),
    }
}

/// A built-in theme as an agent chooses it: what it is called, how it looks and what it suits.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ThemeOption {
    /// The id `set_design` takes.
    pub id: String,
    /// The name the Design tab shows.
    pub name: String,
    /// How it looks and what it suits.
    pub description: String,
    /// The family of the name and the headings.
    pub heading_font: &'static str,
    /// The family of the body text.
    pub text_font: &'static str,
    /// `serif`, `sans-serif` or `monospace`: the body text's letterforms.
    pub letterforms: &'static str,
    /// How the name block is arranged.
    pub header: HeaderLayout,
    /// How section titles are drawn.
    pub headings: HeadingStyle,
    /// How entries are set apart.
    pub entries: EntryStyle,
    /// The theme's own accent color.
    pub accent: Color,
}

/// An option of a setting with what it does.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NamedOption {
    /// The value `set_design` takes.
    pub name: &'static str,
    /// What it does.
    pub description: &'static str,
}

/// An accent `set_design` takes by name.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AccentOption {
    /// The name.
    pub name: &'static str,
    /// Its color.
    pub color: Color,
}

/// A font family `set_design` takes.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FontOption {
    /// The family's name.
    pub name: &'static str,
    /// `serif`, `sans-serif` or `monospace`.
    pub letterforms: &'static str,
}

/// The values a number of "Customize theme" accepts.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RangeOption {
    /// The smallest value.
    pub min: f32,
    /// The largest value.
    pub max: f32,
    /// What the number measures.
    pub unit: &'static str,
}

/// What "Customize theme" adjusts.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CustomizeOptions {
    /// What it does to the theme.
    pub description: &'static str,
    /// The section heading styles.
    pub heading: Vec<NamedOption>,
    /// The bullet markers.
    pub bullet: Vec<NamedOption>,
    /// The gap between sections.
    pub section_gap: RangeOption,
    /// The line height of bullets.
    pub line_height: RangeOption,
    /// Where the header's text stands.
    pub header: Vec<NamedOption>,
    /// How the contacts are arranged.
    pub contacts: Vec<NamedOption>,
    /// What stands between contacts in a row.
    pub contact_separator: Vec<NamedOption>,
    /// How the address of a link contact is printed.
    pub links: Vec<NamedOption>,
    /// How entries are set apart.
    pub entries: Vec<NamedOption>,
    /// The gap between entries.
    pub entry_gap: RangeOption,
    /// The parts of an entry `part` names.
    pub part: Vec<NamedOption>,
    /// The colors `part_color` gives a part.
    pub part_color: Vec<NamedOption>,
    /// The gap `part_gap` puts above a part.
    pub part_gap: RangeOption,
    /// The size of the body text.
    pub text_size: RangeOption,
    /// The size of the name.
    pub name_size: RangeOption,
    /// The size of section titles.
    pub heading_size: RangeOption,
    /// The left and right page margins.
    pub side_margin: RangeOption,
    /// The top page margin.
    pub top_margin: RangeOption,
    /// How one kind of section is set apart from the rest.
    pub section: &'static str,
}

fn option(name: &'static str, description: &'static str) -> NamedOption {
    NamedOption { name, description }
}

fn range(range: &RangeInclusive<f32>, unit: &'static str) -> RangeOption {
    RangeOption {
        min: *range.start(),
        max: *range.end(),
        unit,
    }
}

/// Everything `set_design` can choose from.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DesignOptions {
    /// The built-in themes in the Design tab's order.
    pub themes: Vec<ThemeOption>,
    /// The accents by name; `set_design` also takes any `#RRGGBB` color.
    pub accents: Vec<AccentOption>,
    /// The bundled font families; `default` keeps the theme's own.
    pub fonts: Vec<FontOption>,
    /// The paper sizes.
    pub paper: Vec<NamedOption>,
    /// The densities.
    pub density: Vec<NamedOption>,
    /// What "fit to one page" does.
    pub fit_to_one_page: &'static str,
    /// What "Customize theme" adjusts.
    pub customize: CustomizeOptions,
}

fn letterforms(family: Family) -> &'static str {
    match family.class() {
        FamilyClass::Serif => "serif",
        FamilyClass::Sans => "sans-serif",
        FamilyClass::Mono => "monospace",
    }
}

/// The built-in themes with how each looks.
fn theme_options() -> Vec<ThemeOption> {
    builtin()
        .iter()
        .map(|theme| {
            let fonts = &theme.tokens.fonts;
            ThemeOption {
                id: theme.id.clone(),
                name: theme.name.clone(),
                description: builtin_description(&theme.id)
                    .unwrap_or_default()
                    .to_owned(),
                heading_font: fonts.heading.family.name(),
                text_font: fonts.body.family.name(),
                letterforms: letterforms(fonts.body.family),
                header: theme.layout.header_layout,
                headings: theme.layout.heading_style,
                entries: theme.layout.entry_style,
                accent: theme.tokens.colors.accent,
            }
        })
        .collect()
}

/// The places of the header's text.
fn header_options() -> Vec<NamedOption> {
    vec![
        option("left", "The name, headline and contacts at the left."),
        option(
            "centered",
            "Centered; a bar beside the header becomes a rule under it. A header on a \
             tinted block keeps its place.",
        ),
    ]
}

/// The arrangements of the contacts.
fn contacts_options() -> Vec<NamedOption> {
    vec![
        option(
            "row",
            "One after another with a separator, wrapping between contacts.",
        ),
        option(
            "lines",
            "One contact on each line: for many or long contacts.",
        ),
        option(
            "columns",
            "In two columns, read row by row: half the height of lines.",
        ),
    ]
}

/// The parts of an entry that take a color and a gap of their own.
fn part_options() -> Vec<NamedOption> {
    vec![
        option("title", "The title line: the title and the organization."),
        option("place", "The line of the place and the entry's link."),
        option("description", "The description."),
        option("bullets", "The bullets."),
        option(
            "keywords",
            "The keywords line under an entry: its tools, its stack. Grey and apart from the \
             bullets unless set otherwise.",
        ),
    ]
}

/// The ways to print a link contact.
fn links_options() -> Vec<NamedOption> {
    vec![
        option("full", "The address as stored, https:// included."),
        option(
            "short",
            "Without https://, www. and a trailing slash; the link still opens the \
             whole address.",
        ),
    ]
}

/// What "Customize theme" adjusts, with the values of each.
fn customize_options() -> CustomizeOptions {
    CustomizeOptions {
        description: "Adjusts the theme a version uses, as the Design tab's \"Customize \
                      theme\" does: the version then has a customized theme of its own. \
                      Choosing another theme afterwards drops the adjustments.",
        heading: vec![
            NamedOption {
                name: "rule",
                description: "The title followed by a thin rule.",
            },
            NamedOption {
                name: "caps",
                description: "The title in capitals, no rule.",
            },
            NamedOption {
                name: "standard",
                description: "The title as written, no rule.",
            },
            NamedOption {
                name: "chip",
                description: "The title in a filled pill.",
            },
            option("bar", "A thin bar before the title."),
            option(
                "centered",
                "The title centered over a rule as wide as the page.",
            ),
        ],
        bullet: vec![
            NamedOption {
                name: "dot",
                description: "A round dot.",
            },
            NamedOption {
                name: "dash",
                description: "An en dash.",
            },
        ],
        section_gap: RangeOption {
            min: *SECTION_GAP_RANGE.start(),
            max: *SECTION_GAP_RANGE.end(),
            unit: "points between sections",
        },
        line_height: RangeOption {
            min: *LINE_HEIGHT_RANGE.start(),
            max: *LINE_HEIGHT_RANGE.end(),
            unit: "times the font size, for bullets; body text moves in proportion",
        },
        header: header_options(),
        contacts: contacts_options(),
        contact_separator: vec![
            option("dot", "A middle dot."),
            option("bar", "A vertical bar."),
            option("bullet", "A bullet."),
        ],
        links: links_options(),
        entries: vec![
            option("plain", "Nothing around an entry."),
            option("timeline", "A line at the left with a dot at each entry."),
            option("cards", "Each entry on a tinted rounded card."),
        ],
        entry_gap: range(&ENTRY_GAP_RANGE, "points between entries"),
        part: part_options(),
        part_color: vec![
            option("text", "The body text color."),
            option("grey", "The secondary text color."),
            option("accent", "The accent."),
        ],
        part_gap: range(
            &PART_GAP_RANGE,
            "points above the part; the title has the entry gap above it instead",
        ),
        text_size: range(
            &TEXT_SIZE_RANGE,
            "points, the body text; entry titles, dates, contacts and the headline move in \
             proportion",
        ),
        name_size: range(&NAME_SIZE_RANGE, "points, the name"),
        heading_size: range(&HEADING_SIZE_RANGE, "points, section titles"),
        side_margin: range(&SIDE_MARGIN_RANGE, "points, left and right of the page"),
        top_margin: range(
            &TOP_MARGIN_RANGE,
            "points above the header; the bottom margin moves in proportion",
        ),
        section: "set_design with `section` (a section's id) changes what only sections of \
                  that kind do: entries, bullet, section_gap (the gap above it), entry_gap \
                  and a part of its entries (part with part_color, part_gap). \
                  `section_reset: true` makes the kind follow the theme again.",
    }
}

/// Every theme, accent, font, paper size, density and theme adjustment a version can take.
pub fn design_options() -> DesignOptions {
    DesignOptions {
        themes: theme_options(),
        accents: ACCENTS
            .iter()
            .map(|(name, _, swatch)| AccentOption {
                name,
                color: swatch.color(),
            })
            .collect(),
        fonts: Family::ALL
            .iter()
            .map(|family| FontOption {
                name: family.name(),
                letterforms: letterforms(*family),
            })
            .collect(),
        paper: vec![
            NamedOption {
                name: "a4",
                description: "210 x 297 mm, used almost everywhere but North America.",
            },
            NamedOption {
                name: "letter",
                description: "US Letter, 8.5 x 11 in, used in the US and Canada.",
            },
        ],
        density: vec![
            NamedOption {
                name: "regular",
                description: "The theme as designed.",
            },
            NamedOption {
                name: "compact",
                description: "Any theme with smaller type, tighter spacing and narrower side \
                              margins, as much tighter as Compact is than Standard: fits more \
                              on a page.",
            },
        ],
        fit_to_one_page: "Shrinks spacing (to 60%), then type (to 90%), until the resume fits \
                          one page; a resume that still does not fit keeps its pages. The \
                          design's own settings stay as they are.",
        customize: customize_options(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_value_reads_back_from_its_name() {
        assert_eq!(read_paper("Letter").unwrap(), PageSize::UsLetter);
        assert_eq!(read_density(" compact ").unwrap(), Density::Compact);
        assert_eq!(read_heading("chip").unwrap(), HeadingChoice::Chip);
        assert_eq!(read_bullet("dash").unwrap(), BulletGlyph::Dash);
        assert_eq!(
            read_font("pt serif").unwrap(),
            FontChoice::Family("PT Serif".to_owned())
        );
        assert_eq!(read_font("Default").unwrap(), FontChoice::ThemeDefault);
        assert_eq!(
            read_accent("teal").unwrap(),
            Accent::Named(AccentName::Teal)
        );
        assert_eq!(
            read_accent("#7c3aed").unwrap(),
            Accent::Custom("#7C3AED".to_owned())
        );
        assert_eq!(read_theme("Compact").unwrap(), "compact");
    }

    #[test]
    fn a_value_that_is_not_allowed_is_refused_with_the_allowed_ones() {
        let message = |result: Result<()>| result.unwrap_err().to_string();
        assert!(message(read_paper("b5").map(drop)).contains("a4, letter"));
        assert!(message(read_density("tiny").map(drop)).contains("regular, compact"));
        assert!(message(read_heading("box").map(drop)).contains("rule, caps, standard, chip"));
        assert!(message(read_contacts("grid").map(drop)).contains("row, lines, columns"));
        assert!(message(read_entries("boxes").map(drop)).contains("plain, timeline, cards"));
        assert!(message(read_bullet("star").map(drop)).contains("dot, dash"));
        assert!(message(read_font("Comic Sans").map(drop)).contains("Inter"));
        assert!(message(read_accent("pink").map(drop)).contains("violet, blue, teal, orange"));
        assert!(message(read_theme("neon").map(drop)).contains("standard"));
        assert!(
            message(read_in_range("section_gap", 50.0, &SECTION_GAP_RANGE).map(drop))
                .contains("0 to 40")
        );
    }

    #[test]
    fn the_options_list_every_theme_with_its_look_and_every_font() {
        let options = design_options();
        assert_eq!(options.themes.len(), builtin().len());
        assert!(
            options
                .themes
                .iter()
                .all(|theme| !theme.description.is_empty())
        );
        let classic = options.themes.iter().find(|t| t.id == "classic").unwrap();
        assert_eq!(classic.letterforms, "serif");
        assert_eq!(classic.header, HeaderLayout::Centered);
        assert_eq!(options.fonts.len(), Family::ALL.len());
        assert_eq!(options.accents.len(), 4);
    }

    #[test]
    fn a_new_version_reads_as_the_standard_theme_on_a4() {
        let state = design_state(&VersionDesign::default());
        assert_eq!(state.theme, "standard");
        assert!(!state.custom_theme);
        assert_eq!(
            (
                state.paper,
                state.density,
                state.accent.as_str(),
                state.font.as_str()
            ),
            ("a4", "regular", "default", "default")
        );
        assert_eq!(state.heading, Some("rule"));
        assert_eq!(state.bullet, "dot");
        assert_eq!(
            (state.header, state.contacts, state.links, state.entries),
            (Some("left"), "row", "full", "plain")
        );
        let keywords = state.entry_parts.last().unwrap();
        assert_eq!((keywords.part, keywords.color), ("keywords", Some("grey")));
        assert_eq!(state.sections, []);
    }
}
