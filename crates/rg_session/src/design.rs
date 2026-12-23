//! What the Design tab shows for the open version: its design, the theme's name in the
//! interface language, the themes and fonts to choose from, and the Customize panel's values;
//! and how the review reads a proposed design change.

use rg_fonts::Family;
use rg_i18n::{tr, trf};
use rg_model::{Accent, AccentName, Density, FontChoice, PageSize, ThemeRef, VersionDesign};
use rg_theme::{
    BulletGlyph, ContactSeparator, ContactsLayout, EntryPart, EntryStyle, HeaderAlign,
    HeadingChoice, LinkDisplay, PartColor, Theme, ThemeCustomization, builtin,
};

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
    /// The section heading style.
    Heading,
    /// The bullet marker.
    Bullet,
    /// The gap between sections.
    SectionGap,
    /// The line height of bullets.
    LineHeight,
    /// Whether the version shows the photo.
    Photo,
    /// Where the header's text stands.
    Header,
    /// How the contacts are arranged.
    Contacts,
    /// What stands between contacts in a row.
    Separator,
    /// How the address of a link contact is printed.
    Links,
    /// How entries are set apart.
    Entries,
    /// The gap between entries.
    EntryGap,
    /// The color of a part of an entry.
    PartColor(EntryPart),
    /// The gap above a part of an entry.
    PartGap(EntryPart),
    /// The size of the body text.
    TextSize,
    /// The size of the name.
    NameSize,
    /// The size of section titles.
    HeadingSize,
    /// The left and right page margins.
    SideMargin,
    /// The top page margin.
    TopMargin,
}

impl DesignSetting {
    /// Every setting, in the Design tab's order and then the Customize panel's.
    pub fn all() -> Vec<Self> {
        let parts = |setting: fn(EntryPart) -> Self| EntryPart::ALL.into_iter().map(setting);
        [
            Self::Theme,
            Self::Accent,
            Self::Paper,
            Self::Density,
            Self::Font,
            Self::FitToOnePage,
            Self::Photo,
            Self::Header,
            Self::Contacts,
            Self::Separator,
            Self::Links,
            Self::NameSize,
            Self::Heading,
            Self::HeadingSize,
            Self::Entries,
            Self::EntryGap,
            Self::Bullet,
        ]
        .into_iter()
        .chain(parts(Self::PartColor))
        .chain(parts(Self::PartGap))
        .chain([
            Self::TextSize,
            Self::LineHeight,
            Self::SectionGap,
            Self::SideMargin,
            Self::TopMargin,
        ])
        .collect()
    }

    /// The settings `patch` and `customization` set, in the Design tab's order.
    pub(crate) fn set_by(patch: &DesignPatch, customization: &ThemeCustomization) -> Vec<Self> {
        let c = customization;
        let part = |part: EntryPart| c.parts.get(part);
        let all = Self::all();
        all.into_iter()
            .filter(|setting| match setting {
                Self::Theme => patch.theme.is_some(),
                Self::Accent => patch.accent.is_some(),
                Self::Paper => patch.page.is_some(),
                Self::Density => patch.density.is_some(),
                Self::Font => patch.font.is_some(),
                Self::FitToOnePage => patch.fit_to_one_page.is_some(),
                Self::Photo => patch.photo_visible.is_some(),
                Self::Header => c.header.is_some(),
                Self::Contacts => c.contacts.is_some(),
                Self::Separator => c.separator.is_some(),
                Self::Links => c.links.is_some(),
                Self::NameSize => c.name_size.is_some(),
                Self::Heading => c.heading.is_some(),
                Self::HeadingSize => c.heading_size.is_some(),
                Self::Entries => c.entries.is_some(),
                Self::EntryGap => c.entry_gap.is_some(),
                Self::Bullet => c.bullet.is_some(),
                Self::PartColor(which) => part(*which).color.is_some(),
                Self::PartGap(which) => part(*which).gap_above.is_some(),
                Self::TextSize => c.text_size.is_some(),
                Self::LineHeight => c.line_height.is_some(),
                Self::SectionGap => c.section_gap.is_some(),
                Self::SideMargin => c.side_margin.is_some(),
                Self::TopMargin => c.top_margin.is_some(),
            })
            .collect()
    }

    /// Whether the Design tab itself shows the setting, rather than "Customize theme".
    fn on_design_tab(self) -> bool {
        matches!(
            self,
            Self::Theme
                | Self::Accent
                | Self::Paper
                | Self::Density
                | Self::Font
                | Self::FitToOnePage
                | Self::Photo
        )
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
            Self::Heading => tr("Section headings"),
            Self::Bullet => tr("Bullet"),
            Self::SectionGap => tr("Section gap"),
            Self::LineHeight => tr("Line height"),
            Self::Photo => tr("Photo"),
            Self::Header => tr("Header"),
            Self::Contacts => tr("Contacts"),
            Self::Separator => tr("Between contacts"),
            Self::Links => tr("Links"),
            Self::Entries => tr("Entries"),
            Self::EntryGap => tr("Entry gap"),
            Self::PartColor(part) => {
                return format!("{} \u{00B7} {}", part_name(part), tr("Color"));
            }
            Self::PartGap(part) => {
                return format!("{} \u{00B7} {}", part_name(part), tr("Space above"));
            }
            Self::TextSize => tr("Text size"),
            Self::NameSize => tr("Name size"),
            Self::HeadingSize => tr("Heading size"),
            Self::SideMargin => tr("Side margins"),
            Self::TopMargin => tr("Top margin"),
        }
        .into_owned()
    }

    /// The setting's value in `design`, as the Design tab words it: the theme's own, or what
    /// sections of kind `section` do with it.
    fn value(self, design: &VersionDesign, section: Option<&str>) -> String {
        let on_off = |on: bool| if on { tr("On") } else { tr("Off") }.into_owned();
        let theme = base_theme(design);
        let choices = match section {
            Some(kind) => theme.for_section(kind).customization(),
            None => theme.customization(),
        };
        let points = |value: Option<f32>| {
            let value = (value.unwrap_or_default() * 10.0).round() / 10.0;
            trf("{value} pt", &[("value", &value)])
        };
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
            Self::Heading => choices
                .heading
                .map_or_else(|| tr("Theme default").into_owned(), heading_name),
            Self::Photo => on_off(design.photo_visible),
            Self::Header => choices
                .header
                .map_or_else(|| tr("On a block").into_owned(), header_name),
            Self::Contacts => contacts_name(choices.contacts.unwrap_or_default()),
            Self::Separator => choices
                .separator
                .map_or_else(|| tr("Theme default").into_owned(), separator_name),
            Self::Links => links_name(choices.links.unwrap_or_default()),
            Self::Entries => entries_name(choices.entries.unwrap_or(EntryStyle::Plain)),
            Self::PartColor(part) => choices
                .parts
                .get(part)
                .color
                .map_or_default(part_color_name),
            Self::PartGap(part) => points(choices.parts.get(part).gap_above),
            Self::EntryGap => points(choices.entry_gap),
            Self::TextSize => points(choices.text_size),
            Self::NameSize => points(choices.name_size),
            Self::HeadingSize => points(choices.heading_size),
            Self::SideMargin => points(choices.side_margin),
            Self::TopMargin => points(choices.top_margin),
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

/// A section heading style as the Customize panel names it.
pub fn heading_name(heading: HeadingChoice) -> String {
    match heading {
        HeadingChoice::Rule => tr("Rule"),
        HeadingChoice::Caps => tr("Caps"),
        HeadingChoice::Standard => tr("Standard"),
        HeadingChoice::Chip => tr("Chip"),
        HeadingChoice::Bar => tr("Bar"),
        HeadingChoice::Centered => tr("Centered"),
    }
    .into_owned()
}

/// A place of the header's text as the Customize panel names it.
pub fn header_name(header: HeaderAlign) -> String {
    match header {
        HeaderAlign::Left => tr("Left"),
        HeaderAlign::Centered => tr("Centered"),
    }
    .into_owned()
}

/// An arrangement of the contacts as the Customize panel names it.
pub fn contacts_name(contacts: ContactsLayout) -> String {
    match contacts {
        ContactsLayout::Row => tr("Row"),
        ContactsLayout::Lines => tr("Lines"),
        ContactsLayout::Columns => tr("Columns"),
    }
    .into_owned()
}

/// A separator of contacts as the Customize panel names it.
pub fn separator_name(separator: ContactSeparator) -> String {
    match separator {
        ContactSeparator::Dot => tr("· Dot"),
        ContactSeparator::Bar => tr("| Bar"),
        ContactSeparator::Bullet => tr("• Bullet"),
    }
    .into_owned()
}

/// A way to print link contacts as the Customize panel names it.
pub fn links_name(links: LinkDisplay) -> String {
    match links {
        LinkDisplay::Full => tr("Full address"),
        LinkDisplay::Short => tr("Without https://"),
    }
    .into_owned()
}

/// An entry style as the Customize panel names it.
pub fn entries_name(entries: EntryStyle) -> String {
    match entries {
        EntryStyle::Plain => tr("Plain"),
        EntryStyle::Timeline => tr("Timeline"),
        EntryStyle::Card => tr("Cards"),
    }
    .into_owned()
}

/// A part of an entry as the Customize panel names it.
pub fn part_name(part: EntryPart) -> String {
    match part {
        EntryPart::Title => tr("Title"),
        EntryPart::Place => tr("Place"),
        EntryPart::Description => tr("Description"),
        EntryPart::Bullets => tr("Bullets"),
        EntryPart::Keywords => tr("Keywords line"),
    }
    .into_owned()
}

/// A color of a part of an entry as the Customize panel names it.
pub fn part_color_name(color: PartColor) -> String {
    match color {
        PartColor::Ink => tr("As the text"),
        PartColor::Muted => tr("Grey"),
        PartColor::Accent => tr("Accent"),
    }
    .into_owned()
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
    /// The kind of section the change is for, by its name, when it changes what only that
    /// kind does; `None` for a change of the whole page.
    pub section: Option<String>,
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

/// The settings of the Design tab in `proposed`, and those of "Customize theme" that differ
/// from `current`; each with its value in `current` when that differs.
pub(crate) fn design_rows(current: &VersionDesign, proposed: &VersionDesign) -> Vec<DesignRow> {
    DesignSetting::all()
        .into_iter()
        .filter_map(|setting| {
            let value = setting.value(proposed, None);
            let now = setting.value(current, None);
            let changed = now != value;
            (changed || setting.on_design_tab()).then(|| DesignRow {
                setting,
                label: setting.label(),
                current: changed.then_some(now),
                value,
            })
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
                before: setting.value(&self.before, self.section.as_deref()),
                after: setting.value(&self.after, self.section.as_deref()),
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
                ..ThemeCustomization::default()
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
