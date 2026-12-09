//! What the Design tab shows for the open version: its design, the theme's name in the
//! interface language, the themes and fonts to choose from, and the Customize panel's values.

use rg_fonts::Family;
use rg_i18n::tr;
use rg_model::VersionDesign;
use rg_theme::{Theme, ThemeCustomization, builtin};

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
