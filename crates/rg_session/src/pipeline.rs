//! Deriving the page and the check of a version from the document: theme, layout, report.

use std::sync::{Arc, Mutex, PoisonError};

use jiff::Timestamp;
use rg_check::{CheckReport, LayoutFacts, Target, check_at, check_layout};
use rg_fonts::Family;
use rg_layout::{Layout, LayoutOptions, Layouter};
use rg_model::{
    Accent, AccentName, Density, FieldRef, FontChoice, LangTag, NodeId, Resume, ThemeRef,
    VersionDesign, resolve,
};
use rg_scene::{Images, SourceTarget};
use rg_store::Store;
use rg_theme::{Color, Theme, builtin, builtin_by_id};

use crate::time::today;

/// The font context of the layout, shared by the sessions of a workspace: registering the
/// bundled fonts is the expensive part of laying out, so it happens once.
pub(crate) type SharedLayouter = Arc<Mutex<Layouter>>;

pub(crate) fn new_layouter() -> SharedLayouter {
    Arc::new(Mutex::new(Layouter::new()))
}

/// The theme a version's design asks for: the theme itself, then its font, accent and density.
/// A custom theme that cannot be read, or a built-in id that no longer exists, falls back to
/// the first built-in theme (Standard) so the page always shows.
pub(crate) fn theme_for(design: &VersionDesign) -> Theme {
    let mut theme = base_theme(design);
    if let FontChoice::Family(name) = &design.font
        && let Some(family) = Family::parse(name)
    {
        theme = theme.with_font_family(family);
    }
    if let Some(accent) = accent_of(&design.accent) {
        theme = theme.with_accent(accent);
    }
    let density = match design.density {
        rg_model::Density::Regular => rg_theme::Density::Regular,
        Density::Compact => rg_theme::Density::Compact,
    };
    theme.with_density(density)
}

/// The theme a version's design names, before its font, accent and density: the Customize
/// panel edits and "Save as" writes this one. Falls back to Standard like [`theme_for`].
pub fn base_theme(design: &VersionDesign) -> Theme {
    match &design.theme {
        ThemeRef::Builtin(id) => builtin_by_id(id).cloned(),
        ThemeRef::Custom(value) => custom_theme(value),
    }
    .unwrap_or_else(standard_theme)
}

/// Reads a custom theme: a theme file (`{"format_version", "theme"}`) or a bare theme.
pub(crate) fn custom_theme(value: &serde_json::Value) -> Option<Theme> {
    Theme::from_file_json(&value.to_string()).ok().or_else(|| {
        let theme: Theme = serde_json::from_value(value.clone()).ok()?;
        theme.validate().ok().map(|()| theme)
    })
}

fn standard_theme() -> Theme {
    // The built-in themes are embedded and tested to parse; `standard` is the first one.
    builtin()
        .first()
        .cloned()
        .expect("the built-in themes are embedded")
}

fn accent_of(accent: &Accent) -> Option<rg_theme::Accent> {
    match accent {
        Accent::ThemeDefault => None,
        Accent::Named(AccentName::Violet) => Some(rg_theme::Accent::Violet),
        Accent::Named(AccentName::Blue) => Some(rg_theme::Accent::Blue),
        Accent::Named(AccentName::Teal) => Some(rg_theme::Accent::Teal),
        Accent::Named(AccentName::Orange) => Some(rg_theme::Accent::Orange),
        Accent::Custom(hex) => Color::parse(hex).ok().map(rg_theme::Accent::Custom),
    }
}

/// What the editor adds to the page it shows and the exports leave out: a line for the field
/// being edited and a hint for every empty field.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct EditorAids {
    /// The field being edited.
    pub editing: Option<FieldRef>,
    /// Empty fields show a hint.
    pub placeholders: bool,
}

/// The pictures the pages of a resume show: its photo, when its file is in the resume's asset
/// folder and is a readable JPEG. Otherwise none, and the pages are laid out as without a photo.
pub(crate) fn load_images(store: &Store, resume: &Resume) -> Images {
    let mut images = Images::new();
    if let Some(photo) = &resume.header.photo
        && let Ok(bytes) = store.read_asset(&resume.id, &photo.file)
        && rg_photo::is_usable_jpeg(&bytes)
    {
        images.insert_jpeg(photo.file.clone(), bytes);
    }
    images
}

/// Lays out `version` of `resume` in `lang` with its own design. A photo the version shows is
/// laid out only when `images` holds its picture.
pub(crate) fn layout_version(
    layouter: &SharedLayouter,
    resume: &Resume,
    version: &NodeId,
    lang: &LangTag,
    aids: &EditorAids,
    images: &Images,
) -> Layout {
    let mut resolved = resolve(resume, version, lang);
    if resolved
        .header
        .photo
        .as_ref()
        .is_some_and(|photo| !images.contains(&photo.file))
    {
        resolved.header.photo = None;
    }
    let theme = theme_for(&resolved.design);
    let options = LayoutOptions {
        editing: aids.editing.clone(),
        placeholders: aids.placeholders,
        ..LayoutOptions::for_resume(&resolved)
    };
    layouter
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .layout(&resolved, &theme, resolved.design.page, &options)
}

/// The screening check of a version including what the layout adds.
pub(crate) fn check_version(
    resume: &Resume,
    version: &NodeId,
    lang: &LangTag,
    now: Timestamp,
    layout: &rg_layout::LayoutReport,
) -> CheckReport {
    let mut report = check_at(resume, version, lang, today(now));
    check_layout(
        &mut report,
        &LayoutFacts {
            pages: layout.pages,
            overflowing_fields: layout.overflowing_fields.clone(),
            unprintable_characters: layout.unprintable_characters.clone(),
            unprintable_targets: layout
                .unprintable_targets
                .iter()
                .map(|target| match target {
                    SourceTarget::Field { field } => Target::Field(field.clone()),
                    SourceTarget::Value { node, .. } => Target::Node(node.clone()),
                })
                .collect(),
        },
    );
    report
}
