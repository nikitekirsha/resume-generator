//! Mirrored views for the inspector and the title bar: design, languages, what is included, the
//! job and its keyword match, the screening check and the exported file.

use rg_check::{CheckReport, Finding, KeywordMatch, Target};
use rg_fonts::Family;
use rg_model::{
    Accent, AccentName, Density, FontChoice, PageSize, Resume, ThemeRef, VersionDesign,
};
use rg_session::{DesignPatch, IncludedNode, IncludedTree, Session};
use rg_theme::builtin;

use super::views::count;

/// A built-in theme the design can pick.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeOption {
    /// The theme's id, for example `standard`.
    pub id: String,
    /// The name shown in the select.
    pub name: String,
}

/// The built-in themes in display order.
pub fn built_in_themes() -> Vec<ThemeOption> {
    builtin()
        .iter()
        .map(|theme| ThemeOption {
            id: theme.id.clone(),
            name: builtin_theme_name(&theme.id, &theme.name),
        })
        .collect()
}

/// The name of the built-in theme `id` in the interface language; `english` for one this list
/// does not know.
fn builtin_theme_name(id: &str, english: &str) -> String {
    match id {
        "standard" => rg_i18n::tr("Standard"),
        "classic" => rg_i18n::tr("Classic"),
        "minimal" => rg_i18n::tr("Minimal"),
        "compact" => rg_i18n::tr("Compact"),
        "graphite" => rg_i18n::tr("Graphite"),
        "accent" => rg_i18n::tr("Accent"),
        "timeline" => rg_i18n::tr("Timeline"),
        "mono" => rg_i18n::tr("Mono"),
        "editorial" => rg_i18n::tr("Editorial"),
        "portfolio" => rg_i18n::tr("Portfolio"),
        "chips" => rg_i18n::tr("Chips"),
        "ruled" => rg_i18n::tr("Ruled"),
        "cards" => rg_i18n::tr("Cards"),
        _ => return english.to_owned(),
    }
    .into_owned()
}

/// The bundled font families a version can use instead of its theme's font.
pub fn bundled_fonts() -> Vec<String> {
    Family::ALL
        .iter()
        .map(|family| family.name().to_owned())
        .collect()
}

/// Paper size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageSizeView {
    /// 210 x 297 mm.
    A4,
    /// 8.5 x 11 in.
    UsLetter,
}

impl From<PageSize> for PageSizeView {
    fn from(page: PageSize) -> Self {
        match page {
            PageSize::A4 => Self::A4,
            PageSize::UsLetter => Self::UsLetter,
        }
    }
}

impl From<PageSizeView> for PageSize {
    fn from(page: PageSizeView) -> Self {
        match page {
            PageSizeView::A4 => Self::A4,
            PageSizeView::UsLetter => Self::UsLetter,
        }
    }
}

/// Spacing density.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DensityView {
    /// Regular spacing.
    Regular,
    /// Tighter spacing.
    Compact,
}

impl From<Density> for DensityView {
    fn from(density: Density) -> Self {
        match density {
            Density::Regular => Self::Regular,
            Density::Compact => Self::Compact,
        }
    }
}

impl From<DensityView> for Density {
    fn from(density: DensityView) -> Self {
        match density {
            DensityView::Regular => Self::Regular,
            DensityView::Compact => Self::Compact,
        }
    }
}

/// The accent of a version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccentView {
    /// The theme's own accent.
    ThemeDefault,
    /// Violet.
    Violet,
    /// Blue.
    Blue,
    /// Teal.
    Teal,
    /// Orange.
    Orange,
    /// A color typed as hex; see [`DesignView::custom_accent`].
    Custom,
}

impl From<&Accent> for AccentView {
    fn from(accent: &Accent) -> Self {
        match accent {
            Accent::ThemeDefault => Self::ThemeDefault,
            Accent::Named(AccentName::Violet) => Self::Violet,
            Accent::Named(AccentName::Blue) => Self::Blue,
            Accent::Named(AccentName::Teal) => Self::Teal,
            Accent::Named(AccentName::Orange) => Self::Orange,
            Accent::Custom(_) => Self::Custom,
        }
    }
}

/// The design of the open version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesignView {
    /// The built-in theme's id; `None` for a customized theme.
    pub theme_id: Option<String>,
    /// The theme's name; for a customized theme the name of the theme it started from.
    pub theme_name: String,
    /// Paper size.
    pub page: PageSizeView,
    /// Spacing density.
    pub density: DensityView,
    /// Whether the resume is squeezed onto one page.
    pub fit_to_one_page: bool,
    /// The font family chosen instead of the theme's; `None` is the theme's.
    pub font: Option<String>,
    /// The accent.
    pub accent: AccentView,
    /// The `#RRGGBB` color when `accent` is custom.
    pub custom_accent: Option<String>,
}

impl From<&VersionDesign> for DesignView {
    fn from(design: &VersionDesign) -> Self {
        let (theme_id, theme_name) = match &design.theme {
            ThemeRef::Builtin(id) => (
                Some(id.clone()),
                builtin()
                    .iter()
                    .find(|theme| &theme.id == id)
                    .map_or_else(|| id.clone(), |theme| builtin_theme_name(id, &theme.name)),
            ),
            ThemeRef::Custom(_) => (None, rg_session::base_theme(design).name),
        };
        Self {
            theme_id,
            theme_name,
            page: design.page.into(),
            density: design.density.into(),
            fit_to_one_page: design.fit_to_one_page,
            font: match &design.font {
                FontChoice::ThemeDefault => None,
                FontChoice::Family(name) => Some(name.clone()),
            },
            accent: (&design.accent).into(),
            custom_accent: match &design.accent {
                Accent::Custom(hex) => Some(hex.clone()),
                _ => None,
            },
        }
    }
}

/// Design settings to change; `None` keeps the current value.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DesignPatchView {
    /// A built-in theme's id.
    pub theme_id: Option<String>,
    /// Paper size.
    pub page: Option<PageSizeView>,
    /// Spacing density.
    pub density: Option<DensityView>,
    /// Fit to one page.
    pub fit_to_one_page: Option<bool>,
    /// A font family; an empty text goes back to the theme's font.
    pub font: Option<String>,
    /// One of the named accents or the theme's own.
    pub accent: Option<AccentView>,
    /// A custom accent as `#RRGGBB`; takes the place of `accent`. A text that is not a color
    /// makes the call fail.
    pub custom_accent: Option<String>,
}

impl DesignPatchView {
    pub(crate) fn into_patch(self) -> DesignPatch {
        DesignPatch {
            theme: self.theme_id.map(ThemeRef::Builtin),
            accent: match self.custom_accent {
                Some(hex) => Some(Accent::Custom(hex)),
                None => self.accent.and_then(|accent| match accent {
                    AccentView::ThemeDefault => Some(Accent::ThemeDefault),
                    AccentView::Violet => Some(Accent::Named(AccentName::Violet)),
                    AccentView::Blue => Some(Accent::Named(AccentName::Blue)),
                    AccentView::Teal => Some(Accent::Named(AccentName::Teal)),
                    AccentView::Orange => Some(Accent::Named(AccentName::Orange)),
                    AccentView::Custom => None,
                }),
            },
            page: self.page.map(Into::into),
            density: self.density.map(Into::into),
            font: self.font.map(|name| {
                if name.is_empty() {
                    FontChoice::ThemeDefault
                } else {
                    FontChoice::Family(name)
                }
            }),
            fit_to_one_page: self.fit_to_one_page,
            photo_visible: None,
        }
    }
}

/// The design of the open version of `session`.
pub(crate) fn design_of(session: &Session) -> DesignView {
    let resume: &Resume = session.resume();
    resume.version(session.version()).map_or_else(
        || (&VersionDesign::default()).into(),
        |v| (&v.design).into(),
    )
}

/// The languages of the resume and the one being edited.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanguagesView {
    /// The open language's tag, for example `en`.
    pub current: String,
    /// The main language's tag.
    pub primary: String,
    /// Every language of the resume, the main one first.
    pub all: Vec<String>,
}

/// The languages of `session`.
pub(crate) fn languages_of(session: &Session) -> LanguagesView {
    let languages = &session.resume().languages;
    LanguagesView {
        current: session.language().as_str().to_owned(),
        primary: languages.primary.as_str().to_owned(),
        all: languages
            .all()
            .map(|lang| lang.as_str().to_owned())
            .collect(),
    }
}

/// The texts the open language lacks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UntranslatedView {
    /// The open language's tag.
    pub language: String,
    /// How many texts print in the main language instead.
    pub count: u32,
}

/// One row of the "Included in" tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncludedNodeView {
    /// The node's id.
    pub id: String,
    /// Its text.
    pub label: String,
    /// Whether the open version has its box ticked.
    pub ticked: bool,
    /// Whether it is shown: ticked, and so is everything around it.
    pub shown: bool,
    /// How deep it sits: 0 for a section.
    pub depth: u32,
}

/// The "Included in" tree of the open version, flattened in display order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncludedTreeView {
    /// The open version's name.
    pub version_name: String,
    /// How many of the nodes the version shows.
    pub shown: u32,
    /// How many there are.
    pub total: u32,
    /// The rows.
    pub nodes: Vec<IncludedNodeView>,
}

impl From<IncludedTree> for IncludedTreeView {
    fn from(tree: IncludedTree) -> Self {
        fn flatten(nodes: Vec<IncludedNode>, depth: u32, out: &mut Vec<IncludedNodeView>) {
            for node in nodes {
                out.push(IncludedNodeView {
                    id: node.id.to_string(),
                    label: node.label,
                    ticked: node.ticked,
                    shown: node.shown,
                    depth,
                });
                flatten(node.children, depth + 1, out);
            }
        }
        let mut nodes = Vec::new();
        flatten(tree.sections, 0, &mut nodes);
        Self {
            version_name: tree.version_name,
            shown: count(tree.shown),
            total: count(tree.total),
            nodes,
        }
    }
}

/// A keyword the resume has only in content the open version hides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HiddenKeywordView {
    /// The keyword.
    pub keyword: String,
    /// Where the resume has it, for example "Brightpath".
    pub place: String,
}

/// The job post matched against the open version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeywordMatchView {
    /// Keywords the version shows.
    pub matched: u32,
    /// The keywords the version shows, most mentioned first.
    pub matched_keywords: Vec<String>,
    /// Keywords that count.
    pub total: u32,
    /// The words of the job's title the headline lacks.
    pub title_missing: Vec<String>,
    /// Keywords the resume lacks.
    pub missing: Vec<String>,
    /// Keywords only hidden content has.
    pub elsewhere: Vec<HiddenKeywordView>,
}

impl From<&KeywordMatch> for KeywordMatchView {
    fn from(found: &KeywordMatch) -> Self {
        Self {
            matched: count(found.matched()),
            matched_keywords: found
                .in_version
                .iter()
                .map(|hit| hit.keyword.clone())
                .collect(),
            total: count(found.total()),
            title_missing: found.title.missing.clone(),
            missing: found
                .missing
                .iter()
                .map(|hit| hit.keyword.clone())
                .collect(),
            elsewhere: found
                .elsewhere
                .iter()
                .map(|hit| HiddenKeywordView {
                    keyword: hit.keyword.clone(),
                    place: hit
                        .places
                        .first()
                        .map(|place| place.label.clone())
                        .unwrap_or_default(),
                })
                .collect(),
        }
    }
}

/// One line of the screening check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FindingView {
    /// The headline.
    pub title: String,
    /// The advice under it; empty for passes.
    pub detail: String,
    /// The id of the node "Open" jumps to; `None` when there is nothing to open.
    pub target: Option<String>,
}

impl From<&Finding> for FindingView {
    fn from(finding: &Finding) -> Self {
        Self {
            title: finding.title.clone(),
            detail: finding.detail.clone(),
            target: finding.targets.first().map(|target| match target {
                Target::Field(field) => field.node.to_string(),
                Target::Node(node) => node.to_string(),
            }),
        }
    }
}

/// The screening check of the open version with its findings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckReportView {
    /// 0 to 100.
    pub score: u8,
    /// Whether the PDF can be exported.
    pub ready: bool,
    /// Problems that block the export.
    pub errors: Vec<FindingView>,
    /// Things that could be better.
    pub hints: Vec<FindingView>,
    /// Things that are fine.
    pub passes: Vec<FindingView>,
}

impl From<&CheckReport> for CheckReportView {
    fn from(report: &CheckReport) -> Self {
        let views = |findings: &[Finding]| findings.iter().map(FindingView::from).collect();
        Self {
            score: report.score,
            ready: report.ready,
            errors: views(&report.errors),
            hints: views(&report.hints),
            passes: views(&report.passes),
        }
    }
}

/// A file written to disk that is not a PDF: the JSON copy of a resume.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportedFileView {
    /// The file's name.
    pub file_name: String,
    /// The full path.
    pub path: String,
}

/// A PDF written to disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportedPdfView {
    /// The file's name.
    pub file_name: String,
    /// The full path.
    pub path: String,
}
