//! What the inspector does beyond reading views: ignoring and including keywords, "Fit to the
//! job", the parser's plain text, and the Customize panel with theme files.

use std::path::Path;

use rg_model::ThemeRef;
use rg_session::{DesignPatch, Intent, base_theme};
use rg_theme::{
    BulletGlyph, HeadingChoice, LINE_HEIGHT_RANGE, SECTION_GAP_RANGE, Theme, ThemeCustomization,
};

use super::error::BridgeError;
use super::session::ResumeSession;
use super::views::{ChangeView, count};

/// The "Section headings" choices of the Customize panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeadingChoiceView {
    /// A rule after the title.
    Rule,
    /// Capital letters, no rule.
    Caps,
    /// The title as written, no rule.
    Standard,
    /// A filled pill.
    Chip,
}

impl From<HeadingChoice> for HeadingChoiceView {
    fn from(choice: HeadingChoice) -> Self {
        match choice {
            HeadingChoice::Rule => Self::Rule,
            HeadingChoice::Caps => Self::Caps,
            HeadingChoice::Standard => Self::Standard,
            HeadingChoice::Chip => Self::Chip,
        }
    }
}

impl From<HeadingChoiceView> for HeadingChoice {
    fn from(choice: HeadingChoiceView) -> Self {
        match choice {
            HeadingChoiceView::Rule => Self::Rule,
            HeadingChoiceView::Caps => Self::Caps,
            HeadingChoiceView::Standard => Self::Standard,
            HeadingChoiceView::Chip => Self::Chip,
        }
    }
}

/// The marker in front of a bullet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BulletView {
    /// A round dot.
    Dot,
    /// An en dash.
    Dash,
}

impl From<BulletGlyph> for BulletView {
    fn from(glyph: BulletGlyph) -> Self {
        match glyph {
            BulletGlyph::Dot => Self::Dot,
            BulletGlyph::Dash => Self::Dash,
        }
    }
}

impl From<BulletView> for BulletGlyph {
    fn from(glyph: BulletView) -> Self {
        match glyph {
            BulletView::Dot => Self::Dot,
            BulletView::Dash => Self::Dash,
        }
    }
}

/// The Customize panel's values for the open version's theme.
#[derive(Debug, Clone, PartialEq)]
pub struct CustomizationView {
    /// The name of the theme being customized.
    pub theme_name: String,
    /// The heading style; `None` when the theme's own style is not one of the four choices.
    pub heading: Option<HeadingChoiceView>,
    /// The bullet marker.
    pub bullet: BulletView,
    /// The gap between sections, in points.
    pub section_gap: f32,
    /// The smallest section gap.
    pub section_gap_min: f32,
    /// The largest section gap.
    pub section_gap_max: f32,
    /// The line height of bullets, as a multiple of the font size.
    pub line_height: f32,
    /// The smallest line height.
    pub line_height_min: f32,
    /// The largest line height.
    pub line_height_max: f32,
}

/// Customize panel values to change; `None` keeps the current value.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CustomizationPatchView {
    /// The heading style.
    pub heading: Option<HeadingChoiceView>,
    /// The bullet marker.
    pub bullet: Option<BulletView>,
    /// The gap between sections, in points.
    pub section_gap: Option<f32>,
    /// The line height of bullets.
    pub line_height: Option<f32>,
}

/// What "Fit to the job" did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FitToJobView {
    /// The change, for the history labels.
    pub change: ChangeView,
    /// How many bullets were unticked; zero when there was nothing to untick.
    pub unticked: u32,
}

impl ResumeSession {
    /// Marks a keyword of the job post as not relevant (or counts it again).
    pub fn ignore_keyword(
        &self,
        keyword: String,
        ignored: bool,
    ) -> Result<ChangeView, BridgeError> {
        self.apply(Intent::IgnoreKeyword { keyword, ignored })
    }

    /// Shows the hidden content that carries `keyword` in the open version.
    pub fn include_keyword(&self, keyword: String) -> Result<ChangeView, BridgeError> {
        self.apply(Intent::ShowKeyword { keyword })
    }

    /// "Fit to the job": unticks the bullets without the job's keywords as one undo step.
    pub fn fit_to_job(&self) -> Result<FitToJobView, BridgeError> {
        let change = self.lock()?.apply(Intent::FitToJob)?;
        Ok(FitToJobView {
            unticked: count(change.affected),
            change: change.into(),
        })
    }

    /// The open version as plain text in reading order: what a parser receives from the PDF.
    pub fn plain_text(&self) -> Result<String, BridgeError> {
        Ok(self.lock()?.plain_text())
    }

    /// The Customize panel's values for the open version's theme.
    pub fn customization(&self) -> Result<CustomizationView, BridgeError> {
        let session = self.lock()?;
        let theme = open_theme(&session);
        let shown = theme.customization();
        Ok(CustomizationView {
            theme_name: theme.name.clone(),
            heading: shown.heading.map(Into::into),
            bullet: shown.bullet.unwrap_or(BulletGlyph::Dot).into(),
            section_gap: shown.section_gap.unwrap_or_default(),
            section_gap_min: *SECTION_GAP_RANGE.start(),
            section_gap_max: *SECTION_GAP_RANGE.end(),
            line_height: shown.line_height.unwrap_or(1.0),
            line_height_min: *LINE_HEIGHT_RANGE.start(),
            line_height_max: *LINE_HEIGHT_RANGE.end(),
        })
    }

    /// Applies Customize panel choices; the version's theme becomes a custom theme. Dragging a
    /// slider is one undo step.
    pub fn customize(&self, patch: CustomizationPatchView) -> Result<ChangeView, BridgeError> {
        self.apply(Intent::CustomizeTheme(ThemeCustomization {
            heading: patch.heading.map(Into::into),
            bullet: patch.bullet.map(Into::into),
            section_gap: patch.section_gap,
            line_height: patch.line_height,
        }))
    }

    /// Writes the open version's theme, customizations included, to a theme file at `path`
    /// under the name `name`.
    pub fn save_theme(&self, path: String, name: String) -> Result<(), BridgeError> {
        let theme = open_theme(&*self.lock()?);
        let name = name.trim();
        let theme = if name.is_empty() {
            theme
        } else {
            theme.renamed(&theme_id(name), name)
        };
        std::fs::write(Path::new(&path), theme.to_file_json()).map_err(|error| {
            BridgeError::core(rg_i18n::trf(
                "Could not write the theme file: {error}",
                &[("error", &error)],
            ))
        })
    }

    /// Reads a theme file and makes it the open version's theme.
    pub fn import_theme(&self, path: String) -> Result<ChangeView, BridgeError> {
        let text = std::fs::read_to_string(Path::new(&path)).map_err(|error| {
            BridgeError::core(rg_i18n::trf(
                "Could not read the theme file: {error}",
                &[("error", &error)],
            ))
        })?;
        let theme = Theme::from_file_json(&text).map_err(|error| {
            BridgeError::core(rg_i18n::trf(
                "Not a theme file: {error}",
                &[("error", &error)],
            ))
        })?;
        let value = serde_json::from_str(&theme.to_file_json())
            .map_err(|error| BridgeError::core(error.to_string()))?;
        self.apply(Intent::SetDesign(DesignPatch {
            theme: Some(ThemeRef::Custom(value)),
            ..DesignPatch::default()
        }))
    }
}

fn open_theme(session: &rg_session::Session) -> Theme {
    let design = session
        .resume()
        .version(session.version())
        .map(|version| version.design.clone())
        .unwrap_or_default();
    base_theme(&design)
}

/// A theme id from a name: lowercase letters and digits, one hyphen between words.
fn theme_id(name: &str) -> String {
    let words: Vec<String> = name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
        .collect();
    if words.is_empty() {
        "custom".to_owned()
    } else {
        words.join("-")
    }
}

#[cfg(test)]
mod tests {
    use super::super::inspector::{AccentView, DesignPatchView};
    use super::super::library::Library;
    use super::*;

    fn open_sample() -> (tempfile::TempDir, ResumeSession) {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let library = Library::open(folder.path().display().to_string()).expect("opens");
        let id = library
            .workspace
            .create_from_draft(rg_model::fixtures::alex_morgan())
            .expect("the sample is valid");
        let session = library.open_session(id.to_string()).expect("opens");
        (folder, session)
    }

    #[test]
    fn a_theme_name_becomes_a_valid_theme_id() {
        assert_eq!(theme_id("My Theme (2026)!"), "my-theme-2026");
        assert_eq!(theme_id("  ·  "), "custom");
    }

    #[test]
    fn the_parser_text_has_the_name_of_the_resume() {
        let (_folder, session) = open_sample();
        assert!(session.plain_text().expect("text").contains("Alex Morgan"));
    }

    #[test]
    fn fit_to_the_job_reports_how_many_bullets_it_unticked_and_undo_restores_them() {
        let (_folder, session) = open_sample();
        session
            .set_job_text("Data engineer. Airflow, dbt and Terraform.".to_owned())
            .expect("sets the post");
        let shown = |session: &ResumeSession| session.included_tree().expect("tree").shown;
        let before = shown(&session);
        let fitted = session.fit_to_job().expect("fits");
        assert!(fitted.unticked > 0);
        assert_eq!(shown(&session), before - fitted.unticked);
        assert_eq!(fitted.change.undo_label.as_deref(), Some("Fit to the job"));
        session.undo().expect("undoes");
        assert_eq!(shown(&session), before);
    }

    #[test]
    fn an_ignored_keyword_stops_counting_and_counts_again_when_restored() {
        let (_folder, session) = open_sample();
        session
            .set_job_text("Airflow and Terraform".to_owned())
            .expect("sets the post");
        let total = |session: &ResumeSession| {
            session
                .keyword_match()
                .expect("match")
                .expect("a post")
                .total
        };
        let before = total(&session);
        session
            .ignore_keyword("Terraform".to_owned(), true)
            .expect("ignores");
        assert_eq!(total(&session), before - 1);
        session.undo().expect("undoes");
        assert_eq!(total(&session), before);
    }

    #[test]
    fn customizing_keeps_the_theme_name_and_a_saved_theme_file_imports_back() {
        let (folder, session) = open_sample();
        let before = session.design().expect("design");
        session
            .customize(CustomizationPatchView {
                heading: Some(HeadingChoiceView::Chip),
                bullet: Some(BulletView::Dash),
                section_gap: Some(22.0),
                ..CustomizationPatchView::default()
            })
            .expect("customizes");
        let design = session.design().expect("design");
        assert_eq!(design.theme_id, None);
        assert_eq!(design.theme_name, before.theme_name);
        let shown = session.customization().expect("customization");
        assert_eq!(shown.heading, Some(HeadingChoiceView::Chip));
        assert_eq!(shown.bullet, BulletView::Dash);
        assert!((shown.section_gap - 22.0).abs() < 1e-4);

        let path = folder.path().join("mine.json").display().to_string();
        session
            .save_theme(path.clone(), "My chips".to_owned())
            .expect("saves");
        session.undo().expect("undoes");
        assert_eq!(session.design().expect("design").theme_id, before.theme_id);

        session.import_theme(path).expect("imports");
        let imported = session.customization().expect("customization");
        assert_eq!(imported.theme_name, "My chips");
        assert_eq!(imported.heading, Some(HeadingChoiceView::Chip));
    }

    #[test]
    fn a_file_that_is_not_a_theme_is_refused_with_a_message() {
        let (folder, session) = open_sample();
        let path = folder.path().join("nope.json");
        std::fs::write(&path, "{\"hello\": 1}").expect("writes");
        let error = session
            .import_theme(path.display().to_string())
            .expect_err("refused");
        assert!(error.message.starts_with("Not a theme file"));
    }

    #[test]
    fn a_custom_accent_is_a_hex_color_and_anything_else_fails() {
        let (_folder, session) = open_sample();
        session
            .set_design(DesignPatchView {
                custom_accent: Some("#336699".to_owned()),
                ..DesignPatchView::default()
            })
            .expect("sets");
        let design = session.design().expect("design");
        assert_eq!(design.accent, AccentView::Custom);
        assert_eq!(design.custom_accent.as_deref(), Some("#336699"));
        assert!(
            session
                .set_design(DesignPatchView {
                    custom_accent: Some("red".to_owned()),
                    ..DesignPatchView::default()
                })
                .is_err()
        );
    }
}
