//! Page layout: a resolved resume and a theme become the pages of an `rg_scene::Document`.
//!
//! Text is shaped and broken into lines with `parley` over the bundled fonts, and fonts installed
//! on the system for characters the bundled ones lack; ligatures are off and there is no
//! hyphenation. Blocks (header, headings, entries, skills, languages) follow
//! the theme's tokens and switches; every distance is a theme token, scaled only by "fit to one
//! page". Pagination keeps headings with what follows and splits paragraphs with at least two
//! lines on each side where possible. The result is deterministic: the same input gives the same
//! document.
//!
//! [`Layouter`] keeps the font context between calls (the registration of the fonts is the
//! expensive part); [`layout`] is the one-shot form.
//!
//! The structure tree (`Document` → `Section` per block → `H1`/`H2`/`H3`/`P`/`List`/...) interleaves
//! items and child nodes in reading order; every decoration is an `Artifact`, including the
//! separators, which sit between the items they separate. Contacts are one `P` with a `Span` and
//! a separator artifact alternating; an entry's `H3` reads title, separator, organization, dates
//! (a `Span`). Link areas are items of the structure node that holds the text they cover. The
//! photo is a `Figure` at the end of the header's `Section`, after its text.

mod build;
mod fit;
mod flow;
mod locale;
mod shaper;

use std::collections::HashMap;

use rg_model::{DateStyle, FieldRef, PageSize, ResolvedResume};
use rg_scene::{Document, Item, Role, Size, SourceTarget};
use rg_theme::Theme;

pub use build::field_hint;
pub use locale::Language;

use build::{BuildFacts, Builder, scene_color};
use flow::{Frame, assemble};
use shaper::Shaper;

/// What layout needs besides the resume, the theme and the page.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LayoutOptions {
    /// The language of the strings layout writes itself: default section titles, month names,
    /// "Present". Unknown languages are English.
    pub language: Language,
    /// How the dates of entries print.
    pub date_style: DateStyle,
    /// Shrink spacing, then type, within the theme's bounds until the content fits one page.
    pub fit_to_one_page: bool,
    /// Whether the version shows its photo. The header then reserves a square for the photo
    /// the resolved header names and draws it as an image item keyed by the photo's file name.
    /// A caller that cannot read the file leaves the photo out of the resolved header, so the
    /// page is laid out as without one.
    pub show_photo: bool,
    /// The field the user is editing. While it has no text it still gets a line and an empty
    /// text run, so the caret has a place; the exports leave it `None`.
    pub editing: Option<FieldRef>,
    /// Give every text field that has no text a run with a hint ("Your name", "Role") in its
    /// own style, so the editor has something to click and the line keeps its place. The hint
    /// runs are marked `placeholder`; the exports and the thumbnails leave this `false`.
    pub placeholders: bool,
}

impl LayoutOptions {
    /// The options a resolved resume asks for: its language and its version's design settings.
    pub fn for_resume(resume: &ResolvedResume) -> Self {
        Self {
            language: Language::from_tag(&resume.lang),
            date_style: resume.design.date_style(),
            fit_to_one_page: resume.design.fit_to_one_page,
            show_photo: resume.design.photo_visible,
            editing: None,
            placeholders: false,
        }
    }
}

/// Facts about a layout that the interface shows or acts on.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutReport {
    /// Number of pages.
    pub pages: usize,
    /// Words of the content in reading order (decorations do not count): "1 page · 412 words".
    pub words: usize,
    /// Whether "fit to one page" succeeded; `None` when it was not asked for.
    pub fit: Option<bool>,
    /// Fields with a word or an unbreakable contact wider than its line.
    pub overflowing_fields: Vec<FieldRef>,
    /// Characters no font can print (an emoji, a script no installed font has), each once, in
    /// reading order. They show as the font's missing-glyph box, and the PDF cannot hold them.
    pub unprintable_characters: Vec<char>,
    /// The texts that hold them, each once, in reading order.
    pub unprintable_targets: Vec<SourceTarget>,
    /// The left and right edge of the text column, in points: the same on every page, also
    /// where a page holds little text.
    pub text_column: (f32, f32),
}

/// A laid-out resume and the facts about it.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    /// The pages and the structure.
    pub document: Document,
    /// Page and word counts, fit result, overflowing fields.
    pub report: LayoutReport,
}

/// Lays out `resume` once. Use a [`Layouter`] to lay out repeatedly.
pub fn layout(
    resume: &ResolvedResume,
    theme: &Theme,
    page: PageSize,
    options: &LayoutOptions,
) -> Document {
    Layouter::new()
        .layout(resume, theme, page, options)
        .document
}

/// Lays out resumes, keeping the registered fonts and shaping buffers between calls.
pub struct Layouter {
    shaper: Shaper,
    phones: HashMap<String, String>,
}

impl Default for Layouter {
    fn default() -> Self {
        Self::new()
    }
}

/// Steps of the binary search for a scale; the bounds are within 0.5, so the result is within
/// 0.002 of the best scale.
const FIT_STEPS: u32 = 8;

impl Layouter {
    /// A layouter with the bundled fonts registered; fonts found on the system are added when
    /// first needed.
    pub fn new() -> Self {
        Self {
            shaper: Shaper::new(),
            phones: HashMap::new(),
        }
    }

    /// Lays out `resume` with `theme` on `page`.
    pub fn layout(
        &mut self,
        resume: &ResolvedResume,
        theme: &Theme,
        page: PageSize,
        options: &LayoutOptions,
    ) -> Layout {
        let size = page_size(page);
        self.shaper.set_language(resume.lang.as_str());
        let (document, facts, fit) = if options.fit_to_one_page {
            self.fit(resume, theme, size, options)
        } else {
            let (document, facts) = self.build(resume, theme, size, options, 1.0, 1.0);
            (document, facts, None)
        };
        let mut unprintable_characters = Vec::new();
        let mut unprintable_targets = Vec::new();
        for (ch, target) in facts.unprintable {
            if !unprintable_characters.contains(&ch) {
                unprintable_characters.push(ch);
            }
            if let Some(target) = target
                && !unprintable_targets.contains(&target)
            {
                unprintable_targets.push(target);
            }
        }
        let report = LayoutReport {
            pages: document.pages.len(),
            words: count_words(&document),
            fit,
            overflowing_fields: facts.overflowing,
            unprintable_characters,
            unprintable_targets,
            text_column: (
                theme.tokens.spacing.page_x,
                size.width - theme.tokens.spacing.page_x,
            ),
        };
        Layout { document, report }
    }

    /// The largest scales that make the content fit one page within the theme's bounds: first
    /// spacing is shrunk, then, if that is not enough, the type with spacing at its minimum.
    fn fit(
        &mut self,
        resume: &ResolvedResume,
        theme: &Theme,
        size: Size,
        options: &LayoutOptions,
    ) -> (Document, BuildFacts, Option<bool>) {
        let bounds = theme.fit;
        let attempt = |layouter: &mut Self, spacing: f32, font: f32| {
            layouter.build(resume, theme, size, options, spacing, font)
        };
        let fits = |document: &Document| document.pages.len() <= 1;

        let natural = attempt(self, 1.0, 1.0);
        if fits(&natural.0) {
            return (natural.0, natural.1, Some(true));
        }
        let tightest_spacing = attempt(self, bounds.min_spacing_scale, 1.0);
        let (best, spacing_axis) = if fits(&tightest_spacing.0) {
            (tightest_spacing, true)
        } else {
            let smallest = attempt(self, bounds.min_spacing_scale, bounds.min_font_scale);
            if !fits(&smallest.0) {
                return (smallest.0, smallest.1, Some(false));
            }
            (smallest, false)
        };
        // `low` fits, `high` does not.
        let (mut low, mut high) = if spacing_axis {
            (bounds.min_spacing_scale, 1.0)
        } else {
            (bounds.min_font_scale, 1.0)
        };
        let mut best = best;
        for _ in 0..FIT_STEPS {
            let middle = f32::midpoint(low, high);
            let result = if spacing_axis {
                attempt(self, middle, 1.0)
            } else {
                attempt(self, bounds.min_spacing_scale, middle)
            };
            if fits(&result.0) {
                low = middle;
                best = result;
            } else {
                high = middle;
            }
        }
        (best.0, best.1, Some(true))
    }

    fn build(
        &mut self,
        resume: &ResolvedResume,
        theme: &Theme,
        size: Size,
        options: &LayoutOptions,
        spacing: f32,
        font: f32,
    ) -> (Document, BuildFacts) {
        let scaled = fit::scaled(theme, spacing, font);
        // What a kind of section does differently is laid over the theme before the fit
        // scales it, so its own gaps shrink with the rest.
        let section_themes: Vec<(String, Theme)> = theme
            .sections
            .keys()
            .map(|kind| {
                let own = fit::scaled(&theme.for_section(kind), spacing, font);
                (kind.clone(), own)
            })
            .collect();
        let mut builder = Builder::new(
            &scaled,
            options.language,
            options.date_style,
            size.width,
            &mut self.shaper,
            &mut self.phones,
            options.editing.clone(),
        );
        builder.placeholders = options.placeholders;
        builder.photo = options.show_photo;
        builder.section_themes = &section_themes;
        let (flow, facts) = builder.build(resume);
        let t = &scaled.tokens;
        let frame = Frame {
            size,
            top: t.spacing.page_top,
            bottom: t.spacing.page_bottom,
            paper: scene_color(t.colors.paper),
        };
        let name = &resume.header.name.text;
        let headline = &resume.header.headline.text;
        let title = if headline.is_empty() {
            name.to_string()
        } else {
            format!("{name} \u{2013} {headline}")
        };
        let document = assemble(flow, &frame, resume.lang.as_str(), title, name.to_string());
        (document, facts)
    }
}

fn page_size(page: PageSize) -> Size {
    match page {
        PageSize::A4 => Size::A4,
        PageSize::UsLetter => Size::US_LETTER,
    }
}

/// Words of the content text in structure order; decoration is skipped. Runs that continue each
/// other in the source (a line break at a space, a font change inside a word) are one text.
fn count_words(document: &Document) -> usize {
    let mut words = 0;
    let mut pending = String::new();
    let mut previous: Option<(&rg_scene::SourceTarget, u32)> = None;
    document.structure.walk_items(&mut |node, item| {
        if node.role == Role::Artifact {
            return;
        }
        let Some(Item::Text(run)) = document
            .pages
            .get(item.page as usize)
            .and_then(|page| page.items.get(item.item as usize))
        else {
            return;
        };
        if run.source.as_ref().is_some_and(|source| source.placeholder) {
            return;
        }
        let continues = match (&run.source, previous) {
            (Some(source), Some((target, end))) => {
                &source.target == target && source.range.start == end
            }
            _ => false,
        };
        if !continues {
            words += rg_model::count_words(&pending);
            pending.clear();
        }
        pending.push_str(&run.text);
        previous = run.source.as_ref().map(|s| (&s.target, s.range.end));
    });
    words + rg_model::count_words(&pending)
}
