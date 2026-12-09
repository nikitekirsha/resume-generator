//! The design of a version in the words agents use: the name of every value of the Design tab
//! and of "Customize theme", reading those names back with errors that list what is allowed,
//! a version's design as it stands, and every option to choose from.

use std::ops::RangeInclusive;

use rg_fonts::{Family, FamilyClass};
use rg_model::{Accent, AccentName, Density, FontChoice, PageSize, ThemeRef, VersionDesign};
use rg_theme::{
    BulletGlyph, Color, EntryStyle, HeaderLayout, HeadingChoice, HeadingStyle, LINE_HEIGHT_RANGE,
    SECTION_GAP_RANGE, builtin, builtin_by_id, builtin_description,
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
const HEADINGS: [(&str, HeadingChoice); 4] = [
    ("rule", HeadingChoice::Rule),
    ("caps", HeadingChoice::Caps),
    ("standard", HeadingChoice::Standard),
    ("chip", HeadingChoice::Chip),
];
/// The bullet markers of "Customize theme" by name.
const BULLETS: [(&str, BulletGlyph); 2] = [("dot", BulletGlyph::Dot), ("dash", BulletGlyph::Dash)];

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
    /// Whether the photo is printed.
    pub photo_visible: bool,
    /// The heading style; `None` for a style "Customize theme" does not offer.
    pub heading: Option<&'static str>,
    /// `dot` or `dash`.
    pub bullet: &'static str,
    /// The gap between sections, in points, to two decimals.
    pub section_gap: f64,
    /// The line height of bullets, as a multiple of the font size, to two decimals.
    pub line_height: f64,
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
        photo_visible: design.photo_visible,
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
        assert!(message(read_heading("bar").map(drop)).contains("rule, caps, standard, chip"));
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
    }
}
