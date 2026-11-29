//! Helpers shared by the integration tests.

#![allow(dead_code)]

use jiff::Timestamp;
use rg_import::{ImportOptions, ImportSource, import};
use rg_layout::{Language, LayoutOptions, Layouter};
use rg_model::fixtures::alex_morgan;
use rg_model::resolve::{ResolvedResume, resolve};
use rg_model::{IdSource, LangTag, NodeId, PageSize, Resume, SeededIds, Version};
use rg_theme::Theme;

pub fn en() -> LangTag {
    LangTag::parse("en").unwrap()
}

/// The sample resume with a version "Main" that includes everything.
pub fn fixture() -> (Resume, NodeId) {
    let mut resume = alex_morgan();
    let id = SeededIds::new(77).next_id();
    resume.versions.push(Version::new(id.clone(), "Main"));
    (resume, id)
}

pub fn options() -> ImportOptions {
    ImportOptions {
        now: "2026-11-21T12:00:00Z".parse::<Timestamp>().unwrap(),
        language: None,
    }
}

pub fn lay_out(resolved: &ResolvedResume, theme: &Theme) -> rg_scene::Document {
    let options = LayoutOptions {
        language: Language::from_code(resolved.lang.as_str()),
        ..LayoutOptions::default()
    };
    Layouter::new()
        .layout(resolved, theme, PageSize::A4, &options)
        .document
}

pub fn import_source(source: ImportSource) -> rg_import::ImportDraft {
    import(source, &mut SeededIds::new(5), &options()).expect("the source imports")
}

pub fn resolved_main(resume: &Resume) -> ResolvedResume {
    resolved_in(resume, "en")
}

/// The last version of the resume (the one that includes everything) in a language.
pub fn resolved_in(resume: &Resume, lang: &str) -> ResolvedResume {
    let main = resume.versions.last().unwrap().id.clone();
    resolve(resume, &main, &LangTag::parse(lang).unwrap())
}
