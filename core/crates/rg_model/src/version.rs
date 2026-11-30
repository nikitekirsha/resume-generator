//! Versions: filters and overrides over the shared content, plus per-version design.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::field::FieldRef;
use crate::id::NodeId;
use crate::text::Text;

/// Which resume theme a version uses.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum ThemeRef {
    /// A built-in theme by id, for example `standard`.
    Builtin(String),
    /// A customized theme. Opaque JSON until `rg_theme` defines the type and replaces this
    /// variant's payload; the model neither validates nor interprets it.
    Custom(serde_json::Value),
}

/// Named accent colors of the design.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccentName {
    /// Violet.
    Violet,
    /// Blue.
    Blue,
    /// Teal.
    Teal,
    /// Orange.
    Orange,
}

/// Accent color of a version.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum Accent {
    /// The theme's own accent.
    #[default]
    ThemeDefault,
    /// One of the named colors.
    Named(AccentName),
    /// A `#RRGGBB` color.
    Custom(String),
}

impl Accent {
    /// Whether a custom color is `#` and six hex digits; other accents are always valid.
    pub fn is_valid(&self) -> bool {
        match self {
            Self::Custom(hex) => {
                hex.len() == 7
                    && hex.starts_with('#')
                    && hex[1..].bytes().all(|b| b.is_ascii_hexdigit())
            }
            _ => true,
        }
    }
}

/// Paper size.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PageSize {
    /// 210 x 297 mm.
    #[default]
    A4,
    /// 8.5 x 11 in.
    UsLetter,
}

/// How dates print on the page.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DateStyle {
    /// "Mar 2021": the short month name.
    #[default]
    ShortMonth,
    /// "March 2021": the full month name.
    LongMonth,
    /// "03/2021".
    SlashNumeric,
    /// "2021-03".
    IsoNumeric,
}

/// Spacing density.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Density {
    /// Regular spacing.
    #[default]
    Regular,
    /// Tighter spacing.
    Compact,
}

/// Font of a version.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum FontChoice {
    /// The theme's own font.
    #[default]
    ThemeDefault,
    /// A font family by name.
    Family(String),
}

/// Design settings of a version.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VersionDesign {
    /// Theme.
    pub theme: ThemeRef,
    /// Accent color.
    pub accent: Accent,
    /// Paper size.
    pub page: PageSize,
    /// Spacing density.
    pub density: Density,
    /// Font.
    pub font: FontChoice,
    /// Search spacing and size so the resume fits one page.
    pub fit_to_one_page: bool,
    /// Whether the photo is printed.
    pub photo_visible: bool,
    /// How dates print; absent means [`DateStyle::ShortMonth`], so files written before the
    /// option existed read unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date_style: Option<DateStyle>,
}

impl VersionDesign {
    /// The style dates print in: the chosen one, or the short month.
    pub fn date_style(&self) -> DateStyle {
        self.date_style.unwrap_or_default()
    }
}

impl Default for VersionDesign {
    fn default() -> Self {
        Self {
            theme: ThemeRef::Builtin("standard".to_owned()),
            accent: Accent::ThemeDefault,
            page: PageSize::A4,
            density: Density::Regular,
            font: FontChoice::ThemeDefault,
            fit_to_one_page: false,
            photo_visible: false,
            date_style: None,
        }
    }
}

/// The job a version is written for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobTarget {
    /// Text of the job post.
    pub text: String,
    /// Keywords the user marked as not relevant.
    pub ignored_keywords: BTreeSet<String>,
}

/// A view of the resume for one job.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Version {
    /// Id.
    pub id: NodeId,
    /// Name, for example "Senior".
    pub name: String,
    /// Sections, entries, bullets, skill groups, contacts (and the contact block) hidden here.
    /// Hiding a node hides everything inside it.
    pub excluded: BTreeSet<NodeId>,
    /// The version's own texts, per language. The version's own headline is the override of
    /// the header's headline field.
    pub overrides: BTreeMap<FieldRef, Text>,
    /// Design settings.
    pub design: VersionDesign,
    /// The targeted job.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job: Option<JobTarget>,
}

impl Version {
    /// A version that shows everything, with the default design.
    pub fn new(id: NodeId, name: &str) -> Self {
        Self {
            id,
            name: name.to_owned(),
            excluded: BTreeSet::new(),
            overrides: BTreeMap::new(),
            design: VersionDesign::default(),
            job: None,
        }
    }
}

/// A change of the job of a version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum JobChange {
    /// Remove the job.
    Clear,
    /// Set the job.
    Set(JobTarget),
}

/// Changes to the name, design and job of a version; absent fields stay as they are.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VersionPatch {
    /// New name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// New theme.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<ThemeRef>,
    /// New accent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent: Option<Accent>,
    /// New paper size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageSize>,
    /// New density.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub density: Option<Density>,
    /// New font.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font: Option<FontChoice>,
    /// New fit-to-one-page setting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fit_to_one_page: Option<bool>,
    /// New photo visibility.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub photo_visible: Option<bool>,
    /// New job.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job: Option<JobChange>,
}

impl VersionPatch {
    /// Writes the changes into `version`.
    pub(crate) fn apply_to(self, version: &mut Version) {
        if let Some(name) = self.name {
            version.name = name;
        }
        let design = &mut version.design;
        if let Some(theme) = self.theme {
            design.theme = theme;
        }
        if let Some(accent) = self.accent {
            design.accent = accent;
        }
        if let Some(page) = self.page {
            design.page = page;
        }
        if let Some(density) = self.density {
            design.density = density;
        }
        if let Some(font) = self.font {
            design.font = font;
        }
        if let Some(fit) = self.fit_to_one_page {
            design.fit_to_one_page = fit;
        }
        if let Some(visible) = self.photo_visible {
            design.photo_visible = visible;
        }
        match self.job {
            Some(JobChange::Clear) => version.job = None,
            Some(JobChange::Set(job)) => version.job = Some(job),
            None => {}
        }
    }

    /// The patch that restores the fields this patch touches in `version`.
    pub(crate) fn inverse_for(&self, version: &Version) -> Self {
        let design = &version.design;
        Self {
            name: self.name.as_ref().map(|_| version.name.clone()),
            theme: self.theme.as_ref().map(|_| design.theme.clone()),
            accent: self.accent.as_ref().map(|_| design.accent.clone()),
            page: self.page.map(|_| design.page),
            density: self.density.map(|_| design.density),
            font: self.font.as_ref().map(|_| design.font.clone()),
            fit_to_one_page: self.fit_to_one_page.map(|_| design.fit_to_one_page),
            photo_visible: self.photo_visible.map(|_| design.photo_visible),
            job: self.job.as_ref().map(|_| match &version.job {
                Some(job) => JobChange::Set(job.clone()),
                None => JobChange::Clear,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accent_hex_must_be_hash_and_six_digits() {
        for ok in ["#000000", "#aB09fF"] {
            assert!(Accent::Custom(ok.into()).is_valid(), "{ok}");
        }
        for bad in ["", "#fff", "000000", "#00000g", "#0000000", "#ééé"] {
            assert!(!Accent::Custom(bad.into()).is_valid(), "{bad}");
        }
        assert!(Accent::ThemeDefault.is_valid());
        assert!(Accent::Named(AccentName::Teal).is_valid());
    }

    #[test]
    fn default_design_is_standard_a4_regular() {
        let design = VersionDesign::default();
        assert_eq!(design.theme, ThemeRef::Builtin("standard".into()));
        assert_eq!(design.accent, Accent::ThemeDefault);
        assert_eq!(design.page, PageSize::A4);
        assert_eq!(design.density, Density::Regular);
        assert_eq!(design.font, FontChoice::ThemeDefault);
        assert!(!design.fit_to_one_page && !design.photo_visible);
    }

    #[test]
    fn a_design_without_a_date_style_reads_as_the_short_month_and_stays_unwritten() {
        let design = VersionDesign::default();
        let json = serde_json::to_value(&design).unwrap();
        assert!(json.get("date_style").is_none());
        let read: VersionDesign = serde_json::from_value(json).unwrap();
        assert_eq!(read.date_style(), DateStyle::ShortMonth);
    }

    #[test]
    fn a_chosen_date_style_survives_json() {
        for style in [
            DateStyle::ShortMonth,
            DateStyle::LongMonth,
            DateStyle::SlashNumeric,
            DateStyle::IsoNumeric,
        ] {
            let design = VersionDesign {
                date_style: Some(style),
                ..VersionDesign::default()
            };
            let json = serde_json::to_value(&design).unwrap();
            let read: VersionDesign = serde_json::from_value(json).unwrap();
            assert_eq!(read.date_style(), style);
        }
    }

    #[test]
    fn patch_inverse_restores_the_touched_fields_only() {
        let mut version = Version::new(NodeId::header(), "Senior");
        let before = version.clone();
        let patch = VersionPatch {
            name: Some("Lead".into()),
            density: Some(Density::Compact),
            job: Some(JobChange::Set(JobTarget {
                text: "post".into(),
                ignored_keywords: BTreeSet::new(),
            })),
            ..VersionPatch::default()
        };
        let inverse = patch.inverse_for(&version);
        assert_eq!(inverse.page, None);
        patch.apply_to(&mut version);
        assert_ne!(version, before);
        inverse.apply_to(&mut version);
        assert_eq!(version, before);
    }
}
