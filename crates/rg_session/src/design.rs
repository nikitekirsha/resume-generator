//! What the Design tab shows for the open version: its design, the theme's name in the
//! interface language, the themes and fonts to choose from, and the Customize panel's values;
//! and how the review reads a proposed design change.

use rg_fonts::Family;
use rg_i18n::{tr, trf};
use rg_model::{Accent, AccentName, Density, FontChoice, PageSize, ThemeRef, VersionDesign};
use rg_theme::{BulletGlyph, HeadingChoice, Theme, ThemeCustomization, builtin};

use crate::intent::DesignPatch;
use crate::pipeline::base_theme;
use crate::session::Session;

/// A built-in theme as the theme select lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeChoice {
    /// The theme's id, as a version stores it.
    pub id: String,
    /// Its name in the interface language.
    pub name: String,
}

/// The Customize panel's values for the open version's theme. Every choice is filled in but the
/// heading, which is `None` for a style the panel does not offer.
#[derive(Debug, Clone, PartialEq)]
pub struct Customization {
    /// The name of the theme being customized, in the interface language.
    pub theme_name: String,
    /// The current choices.
    pub choices: ThemeCustomization,
}

/// The built-in themes in the order the theme select lists them.
pub fn built_in_themes() -> Vec<ThemeChoice> {
    builtin()
        .iter()
        .map(|theme| ThemeChoice {
            id: theme.id.clone(),
            name: built_in_name(&theme.id, &theme.name),
        })
        .collect()
}

/// The font families a version can use instead of its theme's font.
pub fn font_families() -> Vec<&'static str> {
    Family::ALL.iter().map(|family| family.name()).collect()
}

/// The name of a built-in theme in the interface language; `english` for a theme not known
/// here.
fn built_in_name(id: &str, english: &str) -> String {
    match id {
        "standard" => tr("Standard"),
        "classic" => tr("Classic"),
        "minimal" => tr("Minimal"),
        "compact" => tr("Compact"),
        "graphite" => tr("Graphite"),
        "accent" => tr("Accent"),
        "timeline" => tr("Timeline"),
        "mono" => tr("Mono"),
        "editorial" => tr("Editorial"),
        "portfolio" => tr("Portfolio"),
        "chips" => tr("Chips"),
        "ruled" => tr("Ruled"),
        "cards" => tr("Cards"),
        _ => return english.to_owned(),
    }
    .into_owned()
}

/// The name of the theme `design` uses: a built-in theme's, also once customized, in the
/// interface language; an imported theme's as its file names it.
fn theme_name(design: &VersionDesign) -> String {
    let theme = base_theme(design);
    built_in_name(&theme.id, &theme.name)
}

/// A setting of the Design tab or of "Customize theme" that a design change sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesignSetting {
    /// The theme.
    Theme,
    /// The accent color.
    Accent,
    /// The paper size.
    Paper,
    /// The density.
    Density,
    /// The font.
    Font,
    /// Fit to one page.
    FitToOnePage,
    /// Whether the photo is printed.
    Photo,
    /// The section heading style.
    Heading,
    /// The bullet marker.
    Bullet,
    /// The gap between sections.
    SectionGap,
    /// The line height of bullets.
    LineHeight,
}

impl DesignSetting {
    /// Every setting, in the Design tab's order and then the Customize panel's.
    pub const ALL: [Self; 11] = [
        Self::Theme,
        Self::Accent,
        Self::Paper,
        Self::Density,
        Self::Font,
        Self::FitToOnePage,
        Self::Photo,
        Self::Heading,
        Self::Bullet,
        Self::SectionGap,
        Self::LineHeight,
    ];

    /// The settings `patch` and `customization` set, in the Design tab's order.
    pub(crate) fn set_by(patch: &DesignPatch, customization: &ThemeCustomization) -> Vec<Self> {
        [
            (Self::Theme, patch.theme.is_some()),
            (Self::Accent, patch.accent.is_some()),
            (Self::Paper, patch.page.is_some()),
            (Self::Density, patch.density.is_some()),
            (Self::Font, patch.font.is_some()),
            (Self::FitToOnePage, patch.fit_to_one_page.is_some()),
            (Self::Photo, patch.photo_visible.is_some()),
            (Self::Heading, customization.heading.is_some()),
            (Self::Bullet, customization.bullet.is_some()),
            (Self::SectionGap, customization.section_gap.is_some()),
            (Self::LineHeight, customization.line_height.is_some()),
        ]
        .into_iter()
        .filter_map(|(setting, set)| set.then_some(setting))
        .collect()
    }

    /// The setting's name in the interface language.
    fn label(self) -> String {
        match self {
            Self::Theme => tr("Theme"),
            Self::Accent => tr("Accent"),
            Self::Paper => tr("Paper size"),
            Self::Density => tr("Density"),
            Self::Font => tr("Font"),
            Self::FitToOnePage => tr("Fit to one page"),
            Self::Photo => tr("Photo"),
            Self::Heading => tr("Section headings"),
            Self::Bullet => tr("Bullet"),
            Self::SectionGap => tr("Section gap"),
            Self::LineHeight => tr("Line height"),
        }
        .into_owned()
    }

    /// The setting's value in `design`, as the Design tab words it.
    fn value(self, design: &VersionDesign) -> String {
        let on_off = |on: bool| if on { tr("On") } else { tr("Off") }.into_owned();
        let choices = base_theme(design).customization();
        match self {
            Self::Theme => match design.theme {
                ThemeRef::Builtin(_) => theme_name(design),
                ThemeRef::Custom(_) => trf("{name} (custom)", &[("name", &theme_name(design))]),
            },
            Self::Accent => match &design.accent {
                Accent::ThemeDefault => tr("Theme default").into_owned(),
                Accent::Named(AccentName::Violet) => tr("Violet").into_owned(),
                Accent::Named(AccentName::Blue) => tr("Blue").into_owned(),
                Accent::Named(AccentName::Teal) => tr("Teal").into_owned(),
                Accent::Named(AccentName::Orange) => tr("Orange").into_owned(),
                Accent::Custom(hex) => hex.clone(),
            },
            Self::Paper => match design.page {
                PageSize::A4 => "A4".to_owned(),
                PageSize::UsLetter => tr("US Letter").into_owned(),
            },
            Self::Density => match design.density {
                Density::Regular => tr("Regular"),
                Density::Compact => tr("Compact"),
            }
            .into_owned(),
            Self::Font => match &design.font {
                FontChoice::ThemeDefault => tr("Theme default").into_owned(),
                FontChoice::Family(name) => name.clone(),
            },
            Self::FitToOnePage => on_off(design.fit_to_one_page),
            Self::Photo => on_off(design.photo_visible),
            Self::Heading => match choices.heading {
                Some(HeadingChoice::Rule) => tr("Rule"),
                Some(HeadingChoice::Caps) => tr("Caps"),
                Some(HeadingChoice::Standard) => tr("Standard"),
                Some(HeadingChoice::Chip) => tr("Chip"),
                None => tr("Theme default"),
            }
            .into_owned(),
            Self::Bullet => match choices.bullet {
                Some(BulletGlyph::Dash) => tr("– Dash"),
                Some(BulletGlyph::Dot) | None => tr("• Dot"),
            }
            .into_owned(),
            Self::SectionGap => {
                let gap = choices.section_gap.unwrap_or_default().round();
                trf("{value} pt", &[("value", &gap)])
            }
            Self::LineHeight => format!("{:.2}", choices.line_height.unwrap_or_default()),
        }
    }
}

/// What a proposed design change does: the settings it sets, with the version's design before
/// and after it.
#[derive(Debug, Clone, PartialEq)]
pub struct DesignChange {
    /// The design before the change.
    pub before: VersionDesign,
    /// The design after it.
    pub after: VersionDesign,
    /// The settings the change sets, in the Design tab's order.
    pub settings: Vec<DesignSetting>,
}

/// One setting of a design change as the review reads it: "Density: Regular → Compact".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingChange {
    /// The setting's name.
    pub setting: String,
    /// Its value before the change.
    pub before: String,
    /// Its value after the change.
    pub after: String,
}

impl SettingChange {
    /// The change as one line: "Density: Regular → Compact".
    pub fn line(&self) -> String {
        trf(
            "{setting}: {before} → {after}",
            &[
                ("setting", &self.setting),
                ("before", &self.before),
                ("after", &self.after),
            ],
        )
    }
}

/// One setting of a design a page under review is drawn with, as the Design tab lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesignRow {
    /// Which setting it is.
    pub setting: DesignSetting,
    /// Its name.
    pub label: String,
    /// Its value in the proposed design.
    pub value: String,
    /// Its value now, when the proposal changes it.
    pub current: Option<String>,
}

/// Every setting of `proposed`, each with its value in `current` when that differs.
pub(crate) fn design_rows(current: &VersionDesign, proposed: &VersionDesign) -> Vec<DesignRow> {
    DesignSetting::ALL
        .into_iter()
        .map(|setting| {
            let value = setting.value(proposed);
            let now = setting.value(current);
            DesignRow {
                setting,
                label: setting.label(),
                current: (now != value).then_some(now),
                value,
            }
        })
        .collect()
}

impl DesignChange {
    /// Every setting the change sets that it changes, in the interface language.
    pub fn readable(&self) -> Vec<SettingChange> {
        self.settings
            .iter()
            .map(|setting| SettingChange {
                setting: setting.label(),
                before: setting.value(&self.before),
                after: setting.value(&self.after),
            })
            .filter(|change| change.before != change.after)
            .collect()
    }
}

impl Session {
    /// The design of the open version.
    pub fn design(&self) -> VersionDesign {
        self.resume
            .version(&self.version)
            .map_or_default(|version| version.design.clone())
    }

    /// The name of the open version's theme: a built-in theme's in the interface language, a
    /// customized or imported theme's as it calls itself.
    pub fn theme_name(&self) -> String {
        theme_name(&self.design())
    }

    /// The Customize panel's values for the open version's theme.
    pub fn customization(&self) -> Customization {
        let design = self.design();
        Customization {
            theme_name: theme_name(&design),
            choices: base_theme(&design).customization(),
        }
    }

    /// The open version's theme with its customizations.
    pub(crate) fn open_theme(&self) -> Theme {
        base_theme(&self.design())
    }
}

#[cfg(test)]
mod tests {
    use rg_model::ThemeRef;
    use rg_model::fixtures::alex_morgan;
    use rg_store::TestClock;
    use rg_theme::{BulletGlyph, HeadingChoice};

    use super::*;
    use crate::intent::{DesignPatch, Intent};
    use crate::workspace::Workspace;

    fn session() -> (tempfile::TempDir, Session) {
        let dir = tempfile::tempdir().unwrap();
        let clock = TestClock::new("2026-11-21T12:00:00Z".parse().unwrap());
        let workspace = Workspace::open(dir.path().join("data"), clock).unwrap();
        let id = workspace.create_from_draft(alex_morgan()).unwrap();
        let session = workspace.open_session(&id).unwrap();
        (dir, session)
    }

    #[test]
    fn every_built_in_theme_is_offered_with_a_name() {
        let themes = built_in_themes();
        assert_eq!(themes.len(), builtin().len());
        assert!(themes.iter().all(|theme| !theme.name.is_empty()));
        assert_eq!(themes[0].id, "standard");
    }

    #[test]
    fn the_theme_name_follows_the_theme_the_version_uses() {
        let (_dir, mut session) = session();
        session
            .apply(Intent::SetDesign(DesignPatch {
                theme: Some(ThemeRef::Builtin("ruled".to_owned())),
                ..DesignPatch::default()
            }))
            .unwrap();
        assert_eq!(session.theme_name(), "Ruled");
        assert_eq!(session.customization().theme_name, "Ruled");
    }

    #[test]
    fn a_customized_theme_shows_the_choices_it_was_given() {
        let (_dir, mut session) = session();
        session
            .apply(Intent::CustomizeTheme(ThemeCustomization {
                heading: Some(HeadingChoice::Chip),
                bullet: Some(BulletGlyph::Dash),
                section_gap: Some(20.0),
                line_height: None,
            }))
            .unwrap();
        let choices = session.customization().choices;
        assert_eq!(choices.heading, Some(HeadingChoice::Chip));
        assert_eq!(choices.bullet, Some(BulletGlyph::Dash));
        assert_eq!(choices.section_gap, Some(20.0));
        assert!(matches!(session.design().theme, ThemeRef::Custom(_)));
    }

    #[test]
    fn the_fonts_are_the_bundled_families() {
        assert!(font_families().contains(&"Inter"));
        assert_eq!(font_families().len(), Family::ALL.len());
    }
}
