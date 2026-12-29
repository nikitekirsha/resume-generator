//! Behavior of layout: contacts, pagination, fit to one page, links, languages, hit testing.

// Pixel rows and block counts are small numbers; the casts only convert between number types.
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]

mod common;

use std::collections::BTreeSet;

use common::{lay_out, options, resolved, sample_resume, themes};
use rg_layout::{Language, LayoutOptions, Layouter};
use rg_model::resolve::{ResolvedBody, ResolvedContactValue, ResolvedSection};
use rg_model::{PageSize, ResolvedResume, SectionKind};
use rg_scene::hit::hit_test;
use rg_scene::{Document, Item, ItemRef, Point, Role, SourceTarget, TextRun, ValueKind, validate};
use rg_theme::{Theme, builtin_by_id};

fn standard() -> &'static Theme {
    builtin_by_id("standard").unwrap()
}

fn text_runs(document: &Document) -> Vec<(usize, &TextRun)> {
    document
        .pages
        .iter()
        .enumerate()
        .flat_map(|(page, p)| {
            p.items.iter().filter_map(move |item| match item {
                Item::Text(run) => Some((page, run)),
                _ => None,
            })
        })
        .collect()
}

/// The page of every content text run in structure order, with its role.
fn ordered_runs(document: &Document) -> Vec<(Role, ItemRef, &TextRun)> {
    let mut out = Vec::new();
    document.structure.walk_items(&mut |node, item| {
        if let Item::Text(run) = &document.pages[item.page as usize].items[item.item as usize] {
            out.push((node.role, item, run));
        }
    });
    out
}

/// A long resume: the experience entries repeated and a long text block after them.
fn long_resume() -> ResolvedResume {
    long_resume_with_text(4)
}

/// The same with text blocks of `text_repeat` copies of the summary.
fn long_resume_with_text(text_repeat: usize) -> ResolvedResume {
    let resume = sample_resume();
    let mut resolved = resolved(&resume, "en");
    let experience = resolved
        .sections
        .iter_mut()
        .find(|s| s.kind == SectionKind::Experience)
        .unwrap();
    if let ResolvedBody::Entries(entries) = &mut experience.body {
        let original = entries.clone();
        for _ in 0..5 {
            entries.extend(original.clone());
        }
    }
    let summary = resolved
        .sections
        .iter()
        .find(|s| s.kind == SectionKind::Summary)
        .unwrap()
        .clone();
    for _ in 0..4 {
        let mut block: ResolvedSection = summary.clone();
        if let ResolvedBody::Prose(text) = &mut block.body {
            text.text = text.text.repeat(text_repeat).into();
        }
        block.kind = SectionKind::TextBlock;
        block.title = None;
        resolved.sections.push(block);
    }
    resolved
}

#[test]
fn contacts_wrap_only_between_contacts_and_a_separator_stays_at_the_end_of_a_line() {
    let resume = sample_resume();
    let resolved = resolved(&resume, "en");
    let mut theme = standard().clone();
    // A content width of about 190 pt: no two long contacts fit one line.
    theme.tokens.spacing.page_x = (595.0 - 190.0) / 2.0;
    let laid = lay_out(&mut Layouter::new(), &resolved, &theme, PageSize::A4, "en");
    assert_eq!(validate(&laid.document), Ok(()));

    let mut contacts_lines = BTreeSet::new();
    let mut spans = 0;
    // The header is the first section of the document.
    laid.document
        .structure
        .child_nodes()
        .next()
        .unwrap()
        .walk(&mut |node| {
            if node.role != Role::Span {
                return;
            }
            spans += 1;
            let lines: BTreeSet<i32> = node
                .own_items()
                .filter_map(|item| {
                    match &laid.document.pages[item.page as usize].items[item.item as usize] {
                        Item::Text(run) => Some((run.origin.y * 100.0).round() as i32),
                        _ => None,
                    }
                })
                .collect();
            assert_eq!(
                lines.len(),
                1,
                "a contact is on one line: {:?}",
                node.own_items()
                    .filter_map(|i| common::run_text(&laid.document, i))
                    .collect::<Vec<_>>()
            );
            contacts_lines.extend(lines);
        });
    assert_eq!(spans, 5);
    assert!(
        contacts_lines.len() >= 3,
        "the contacts wrap onto several lines"
    );

    // The first run on every contact line is a contact, never a separator.
    for &line in &contacts_lines {
        let first = text_runs(&laid.document)
            .into_iter()
            .filter(|(page, _)| *page == 0)
            .map(|(_, run)| run)
            .filter(|run| (run.origin.y * 100.0).round() as i32 == line)
            .min_by(|a, b| a.origin.x.total_cmp(&b.origin.x))
            .unwrap();
        assert!(first.source.is_some(), "line starts with {:?}", first.text);
    }
    // A separator that ends a line is followed by a line break, so at least one line ends with one.
    let separators_at_end = contacts_lines.iter().filter(|&&line| {
        text_runs(&laid.document)
            .into_iter()
            .filter(|(page, _)| *page == 0)
            .map(|(_, run)| run)
            .filter(|run| (run.origin.y * 100.0).round() as i32 == line)
            .max_by(|a, b| a.origin.x.total_cmp(&b.origin.x))
            .is_some_and(|last| last.source.is_none() && last.text.contains('\u{00B7}'))
    });
    assert!(separators_at_end.count() >= 2);
}

#[test]
fn a_long_resume_paginates_with_valid_structure_and_no_repeated_header() {
    let laid = Layouter::new().layout(&long_resume(), standard(), PageSize::A4, &options("en"));
    assert!(laid.document.pages.len() >= 3);
    assert_eq!(laid.report.pages, laid.document.pages.len());
    assert_eq!(validate(&laid.document), Ok(()));
    let name_runs = text_runs(&laid.document)
        .into_iter()
        .filter(|(_, run)| run.text == "Alex Morgan")
        .count();
    assert_eq!(name_runs, 1);
    // Every page below the margins, and every page has content.
    let theme = standard();
    for page in &laid.document.pages {
        let bottom = page.size.height - theme.tokens.spacing.page_bottom;
        for item in &page.items {
            if let Item::Text(run) = item {
                assert!(
                    run.origin.y <= bottom + 0.5,
                    "{:?} below the margin",
                    run.text
                );
            }
        }
        assert!(page.items.iter().any(|i| matches!(i, Item::Text(_))));
    }
}

#[test]
fn a_heading_never_ends_a_page_and_an_entry_head_stays_with_its_first_line() {
    let laid = Layouter::new().layout(&long_resume(), standard(), PageSize::A4, &options("en"));
    let runs = ordered_runs(&laid.document);
    let mut checked = 0;
    for (index, (role, item, _)) in runs.iter().enumerate() {
        if matches!(role, Role::H2 | Role::H3) {
            // The heading's own last run, then the next run of anything else.
            let next = runs[index + 1..]
                .iter()
                .find(|(next_role, ..)| next_role != role)
                .unwrap();
            assert_eq!(
                next.1.page, item.page,
                "{:?} is alone at the end of a page",
                runs[index].2.text
            );
            checked += 1;
        }
    }
    assert!(checked > 20);
}

#[test]
fn a_paragraph_that_splits_across_pages_keeps_two_lines_on_each_side() {
    let mut split_paragraphs = 0;
    for text_repeat in 3..=9 {
        let laid = Layouter::new().layout(
            &long_resume_with_text(text_repeat),
            standard(),
            PageSize::A4,
            &options("en"),
        );
        laid.document.structure.walk(&mut |node| {
            if node.role != Role::P || node.own_items().count() < 4 {
                return;
            }
            let mut lines_per_page: Vec<(u32, usize)> = Vec::new();
            for item in node.own_items() {
                match lines_per_page.last_mut() {
                    Some((page, count)) if *page == item.page => *count += 1,
                    _ => lines_per_page.push((item.page, 1)),
                }
            }
            if lines_per_page.len() > 1 {
                split_paragraphs += 1;
                assert!(
                    lines_per_page.iter().all(|(_, count)| *count >= 2),
                    "{lines_per_page:?}"
                );
            }
        });
    }
    assert!(split_paragraphs >= 1, "some paragraph should split");
}

fn body_size(document: &Document) -> f32 {
    text_runs(document)
        .into_iter()
        .find(|(_, run)| run.text.starts_with("Data engineer with"))
        .map(|(_, run)| run.size)
        .unwrap()
}

/// The sample resume with `jobs` experience entries (the three jobs repeated).
fn resume_with_jobs(jobs: usize) -> ResolvedResume {
    let resume = sample_resume();
    let mut resolved = resolved(&resume, "en");
    let experience = resolved
        .sections
        .iter_mut()
        .find(|s| s.kind == SectionKind::Experience)
        .unwrap();
    if let ResolvedBody::Entries(entries) = &mut experience.body {
        let original = entries.clone();
        while entries.len() < jobs {
            entries.extend(original.clone());
        }
        entries.truncate(jobs);
    }
    resolved
}

fn fitting(resolved: &ResolvedResume) -> rg_layout::Layout {
    let options = LayoutOptions {
        fit_to_one_page: true,
        ..options("en")
    };
    Layouter::new().layout(resolved, standard(), PageSize::A4, &options)
}

#[test]
fn fit_to_one_page_shrinks_spacing_before_type_and_stays_within_the_bounds() {
    // Two copies of the jobs overflow one page by a little.
    let resolved = resume_with_jobs(8);
    let natural = Layouter::new().layout(&resolved, standard(), PageSize::A4, &options("en"));
    assert_eq!(natural.report.pages, 2);
    assert_eq!(natural.report.fit, None);

    let fitted = fitting(&resolved);
    assert_eq!(fitted.report.pages, 1);
    assert_eq!(fitted.report.fit, Some(true));
    assert_eq!(validate(&fitted.document), Ok(()));
    // Spacing alone was enough: the type keeps the theme's size.
    assert_eq!(body_size(&fitted.document), standard().tokens.sizes.body);
    // The top margin shrank, but not below the bound.
    let top = text_runs(&fitted.document)[0].1.origin.y - text_runs(&fitted.document)[0].1.ascent;
    let page_top = standard().tokens.spacing.page_top;
    assert!(top < page_top && top >= page_top * standard().fit.min_spacing_scale - 0.01);
}

#[test]
fn fit_to_one_page_shrinks_type_when_spacing_is_not_enough() {
    // Three copies need smaller type as well.
    let resolved = resume_with_jobs(10);
    let fitted = fitting(&resolved);
    assert_eq!(fitted.report.fit, Some(true), "{:?}", fitted.report);
    assert_eq!(fitted.report.pages, 1);
    let theme = standard();
    let size = body_size(&fitted.document);
    assert!(size < theme.tokens.sizes.body);
    assert!(size >= theme.tokens.sizes.body * theme.fit.min_font_scale - 0.001);
}

#[test]
fn content_that_cannot_fit_returns_the_smallest_layout_and_reports_it() {
    let resolved = resume_with_jobs(36);
    let fitted = fitting(&resolved);
    assert_eq!(fitted.report.fit, Some(false));
    assert!(fitted.report.pages > 1);
    let theme = standard();
    let size = body_size(&fitted.document);
    assert!((size - theme.tokens.sizes.body * theme.fit.min_font_scale).abs() < 0.001);
}

#[test]
fn content_that_fits_is_not_changed_by_fit_to_one_page() {
    let resume = sample_resume();
    let resolved = resolved(&resume, "en");
    let mut layouter = Layouter::new();
    let plain = layouter.layout(&resolved, standard(), PageSize::A4, &options("en"));
    let fit = LayoutOptions {
        fit_to_one_page: true,
        ..options("en")
    };
    let fitted = layouter.layout(&resolved, standard(), PageSize::A4, &fit);
    assert_eq!(fitted.report.fit, Some(true));
    assert_eq!(fitted.document, plain.document);
}

#[test]
fn the_center_of_every_glyph_maps_back_to_the_start_of_its_cluster() {
    let resume = sample_resume();
    let resolved = resolved(&resume, "en");
    let mut layouter = Layouter::new();
    let mut checked = 0;
    for theme in themes() {
        let laid = lay_out(&mut layouter, &resolved, theme, PageSize::A4, "en");
        for (page, item) in laid
            .document
            .pages
            .iter()
            .enumerate()
            .flat_map(|(p, page)| page.items.iter().map(move |item| (p, item)))
        {
            let Item::Text(run) = item else { continue };
            let Some(source) = &run.source else { continue };
            if source.range.end - source.range.start != u32::try_from(run.text.len()).unwrap() {
                continue;
            }
            let mut previous: Option<std::ops::Range<u32>> = None;
            for glyph in &run.glyphs {
                if glyph.advance <= 0.0 || previous.as_ref() == Some(&glyph.cluster) {
                    continue;
                }
                previous = Some(glyph.cluster.clone());
                let point = Point::new(
                    glyph.x + glyph.advance * 0.25,
                    run.origin.y - run.ascent / 2.0,
                );
                let hit = hit_test(&laid.document, page, point)
                    .unwrap_or_else(|| panic!("{} {:?} not hit", theme.id, run.text));
                assert_eq!(hit.target, source.target, "{} {:?}", theme.id, run.text);
                assert_eq!(
                    hit.offset,
                    source.range.start + glyph.cluster.start,
                    "{} {:?}",
                    theme.id,
                    run.text
                );
                checked += 1;
            }
        }
    }
    assert!(checked > 10_000);
}

#[test]
fn cyrillic_text_in_the_classic_theme_is_set_in_pt_serif_and_latin_text_stays_in_gelasio() {
    let resume = sample_resume();
    let mut resolved = resolved(&resume, "en");
    resolved.header.headline.text = "Старший инженер данных".into();
    let theme = builtin_by_id("classic").unwrap();
    let laid = Layouter::new().layout(&resolved, theme, PageSize::A4, &options("en"));
    assert_eq!(validate(&laid.document), Ok(()));
    let runs = text_runs(&laid.document);
    let headline = runs
        .iter()
        .find(|(_, run)| run.text.starts_with("Старший"))
        .unwrap()
        .1;
    let family = |run: &TextRun| rg_fonts::bundled(run.font).unwrap().family;
    assert_eq!(family(headline), rg_fonts::Family::PtSerif);
    assert!(headline.glyphs.iter().all(|g| g.id != 0));
    let name = runs
        .iter()
        .find(|(_, run)| run.text == "Alex Morgan")
        .unwrap()
        .1;
    assert_eq!(family(name), rg_fonts::Family::Gelasio);
}

#[test]
fn contacts_and_entry_links_are_link_areas_with_mailto_tel_and_https_targets() {
    let resume = sample_resume();
    // "Platform · Stripe" shows the project with a link.
    let platform = resume.versions[1].id.clone();
    let resolved = rg_model::resolve(&resume, &platform, &rg_model::LangTag::parse("en").unwrap());
    let laid = Layouter::new().layout(&resolved, standard(), PageSize::UsLetter, &options("en"));
    let urls: Vec<&str> = laid
        .document
        .pages
        .iter()
        .flat_map(|p| &p.items)
        .filter_map(|item| match item {
            Item::Link(link) => Some(link.url.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        urls,
        [
            "mailto:alex.morgan@example.com",
            "tel:+4915123456789",
            "https://linkedin.com/in/alexmorgan",
            "https://github.com/amorgan",
            "https://github.com/amorgan/dbt-contracts",
        ]
    );
    // The phone is printed in international format.
    assert!(
        text_runs(&laid.document)
            .iter()
            .any(|(_, r)| r.text == "+49 1512 3456789")
    );
}

#[test]
fn default_section_titles_and_dates_are_generated_text_in_the_layout_language() {
    let resume = sample_resume();
    let mut resolved = resolved(&resume, "en");
    for section in &mut resolved.sections {
        section.title = None;
    }
    let mut layouter = Layouter::new();
    for (code, experience, present) in [
        ("en", "Experience", "Present"),
        ("de", "Berufserfahrung", "heute"),
        ("ru", "Опыт работы", "н. в."),
        ("es", "Experiencia", "actualidad"),
        ("fr", "Expérience professionnelle", "aujourd'hui"),
        ("pt-BR", "Experiência profissional", "atual"),
        ("uk", "Досвід роботи", "дотепер"),
        ("ja", "職務経歴", "現在"),
        ("nl", "Experience", "Present"),
    ] {
        let laid = layouter.layout(
            &resolved,
            standard(),
            PageSize::A4,
            &LayoutOptions {
                language: Language::from_code(code),
                ..LayoutOptions::default()
            },
        );
        let runs = text_runs(&laid.document);
        let title = runs.iter().find(|(_, r)| r.text == experience).unwrap().1;
        assert!(title.source.as_ref().unwrap().generated, "{code}");
        let dates = runs
            .iter()
            .find(|(_, r)| r.text.ends_with(present))
            .unwrap()
            .1;
        let source = dates.source.as_ref().unwrap();
        assert!(source.generated);
        assert!(matches!(
            source.target,
            SourceTarget::Value {
                value: ValueKind::Dates,
                ..
            }
        ));
    }
}

#[test]
fn a_case_transform_keeps_the_source_range_of_the_text_it_changes() {
    let resume = sample_resume();
    let resolved = resolved(&resume, "en");
    let ruled = builtin_by_id("ruled").unwrap();
    let laid = Layouter::new().layout(&resolved, ruled, PageSize::A4, &options("en"));
    let name = text_runs(&laid.document)
        .into_iter()
        .map(|(_, r)| r)
        .find(|r| r.text == "ALEX MORGAN")
        .unwrap();
    assert_eq!(name.source.as_ref().unwrap().range, 0..11);
}

#[test]
fn every_decoration_is_an_artifact_and_content_nodes_hold_only_text_and_links() {
    let resume = sample_resume();
    let resolved = resolved(&resume, "en");
    let mut layouter = Layouter::new();
    for theme in themes() {
        let laid = lay_out(&mut layouter, &resolved, theme, PageSize::A4, "en");
        let document = &laid.document;
        laid.document.structure.walk_items(&mut |node, item| {
            let item = &document.pages[item.page as usize].items[item.item as usize];
            if matches!(item, Item::Rect(_) | Item::Line(_) | Item::Ellipse(_)) {
                assert_eq!(node.role, Role::Artifact, "{}: {item:?}", theme.id);
            }
            if let Item::Text(run) = item
                && (run.text.contains('\u{00B7}') || run.text.trim() == "\u{2022}")
                && !run.text.contains(char::is_alphanumeric)
            {
                assert!(
                    matches!(node.role, Role::Artifact | Role::Label),
                    "{}: {:?}",
                    theme.id,
                    run.text
                );
            }
        });
        // Every vector item of the page is in the structure.
        let in_structure = document.structure.items().len();
        let items: usize = document.pages.iter().map(|p| p.items.len()).sum();
        assert_eq!(in_structure, items, "{}", theme.id);
    }
}

#[test]
fn bullets_are_labels_with_the_theme_glyph_in_front_of_an_indented_body() {
    let resume = sample_resume();
    let resolved = resolved(&resume, "en");
    let theme = standard();
    let laid = Layouter::new().layout(&resolved, theme, PageSize::A4, &options("en"));
    let runs = ordered_runs(&laid.document);
    let (_, _, marker) = runs.iter().find(|(role, ..)| *role == Role::Label).unwrap();
    assert_eq!(marker.text, "\u{2022}");
    assert!(marker.source.is_none());
    let (_, _, body) = runs
        .iter()
        .find(|(role, ..)| *role == Role::ListBody)
        .unwrap();
    assert!(
        (body.origin.x - marker.origin.x - theme.tokens.entry.bullet_indent).abs() < 0.01,
        "bullet text is indented by the theme's bullet indent"
    );
}

#[test]
fn the_mono_theme_draws_its_dashed_header_rule_as_one_dashed_line_in_an_artifact() {
    let resume = sample_resume();
    let resolved = resolved(&resume, "en");
    let theme = builtin_by_id("mono").unwrap();
    let laid = Layouter::new().layout(&resolved, theme, PageSize::A4, &options("en"));
    let lines: Vec<&rg_scene::LineItem> = laid.document.pages[0]
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Line(line) => Some(line),
            _ => None,
        })
        .collect();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].stroke.dash, theme.tokens.header.rule_dash);
    assert!(lines[0].stroke.dash.is_some());
    assert!(
        (lines[0].to.x - lines[0].from.x - 595.28 + 2.0 * theme.tokens.spacing.page_x).abs() < 0.5
    );
    let mut under_artifact = false;
    laid.document.structure.walk_items(&mut |node, item| {
        if matches!(
            laid.document.pages[item.page as usize].items[item.item as usize],
            Item::Line(_)
        ) {
            under_artifact = node.role == Role::Artifact;
        }
    });
    assert!(under_artifact);
}

#[test]
fn cards_and_timelines_are_drawn_as_a_rounded_fill_and_a_line_with_dots() {
    let resume = sample_resume();
    let resolved = resolved(&resume, "en");
    let mut layouter = Layouter::new();
    let cards = lay_out(
        &mut layouter,
        &resolved,
        builtin_by_id("cards").unwrap(),
        PageSize::A4,
        "en",
    );
    let rounded = cards.document.pages[0]
        .items
        .iter()
        .filter(|item| matches!(item, Item::Rect(r) if r.radius > 0.0 && r.fill.is_some()))
        .count();
    assert_eq!(
        rounded, 3,
        "one card per job, none for the plain education line"
    );
    let timeline = lay_out(
        &mut layouter,
        &resolved,
        builtin_by_id("timeline").unwrap(),
        PageSize::A4,
        "en",
    );
    let items = &timeline.document.pages[0].items;
    let dots = items
        .iter()
        .filter(|i| matches!(i, Item::Ellipse(_)))
        .count();
    let lines = items.iter().filter(|i| matches!(i, Item::Line(_))).count();
    assert_eq!(
        (dots, lines),
        (3, 3),
        "three entries, each with a dot and a line"
    );
}

#[test]
fn the_line_of_a_timeline_runs_from_the_first_dot_through_the_gaps_between_entries() {
    let resume = sample_resume();
    let resolved = resolved(&resume, "en");
    let mut layouter = Layouter::new();
    let theme = builtin_by_id("timeline").unwrap();
    let laid = lay_out(&mut layouter, &resolved, theme, PageSize::A4, "en");
    let items = &laid.document.pages[0].items;
    let lines: Vec<(f32, f32)> = items
        .iter()
        .filter_map(|item| match item {
            Item::Line(line) => Some((line.from.y, line.to.y)),
            _ => None,
        })
        .collect();
    let dots: Vec<(f32, f32)> = items
        .iter()
        .filter_map(|item| match item {
            Item::Ellipse(dot) => Some((dot.rect.y, dot.rect.bottom())),
            _ => None,
        })
        .collect();
    assert_eq!((lines.len(), dots.len()), (3, 3));
    let middle = f32::midpoint(dots[0].0, dots[0].1);
    assert!(
        (lines[0].0 - middle).abs() < 0.01,
        "the line starts in the middle of the first dot, with nothing above it"
    );
    for pair in lines.windows(2) {
        assert!(
            (pair[1].0 - pair[0].1).abs() < 0.01,
            "each entry's line starts where the one above ends: {pair:?}"
        );
    }
    for (dot, line) in dots.iter().zip(&lines).skip(1) {
        assert!(line.0 < dot.0 && line.1 > dot.1, "the dot lies on its line");
    }
}

#[test]
fn a_word_wider_than_its_column_breaks_at_the_column_edge() {
    let resume = sample_resume();
    let mut resolved = resolved(&resume, "en");
    resolved.header.headline.text = "Supercalifragilisticexpialidocious".repeat(4).into();
    let laid = Layouter::new().layout(&resolved, standard(), PageSize::A4, &options("en"));
    assert_eq!(laid.report.overflowing_fields, vec![]);
    let page = &laid.document.pages[0];
    let right = page.size.width - standard().tokens.spacing.page_x;
    let field = SourceTarget::Field {
        field: resolved.header.headline.field.clone(),
    };
    let headline: Vec<&TextRun> = page
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Text(run) if run.source.as_ref().is_some_and(|s| s.target == field) => Some(run),
            _ => None,
        })
        .collect();
    let lines: BTreeSet<i64> = headline
        .iter()
        .map(|run| run.origin.y.round() as i64)
        .collect();
    assert!(lines.len() >= 2, "the word runs on over several lines");
    for run in headline {
        for glyph in &run.glyphs {
            assert!(glyph.x + glyph.advance <= right + 0.5, "inside the column");
        }
    }
}

#[test]
fn a_contact_wider_than_its_line_is_reported_as_an_overflowing_field() {
    let resume = sample_resume();
    let mut resolved = resolved(&resume, "en");
    let field = resolved
        .contacts
        .iter_mut()
        .find_map(|contact| match &mut contact.value {
            ResolvedContactValue::Location { text } => {
                text.text = "Llanfairpwllgwyngyll".repeat(8).into();
                Some(text.field.clone())
            }
            _ => None,
        })
        .expect("the sample has a place");
    let laid = Layouter::new().layout(&resolved, standard(), PageSize::A4, &options("en"));
    assert_eq!(laid.report.overflowing_fields, vec![field]);
}

/// Words of the sample resume as the status bar counts them (bullets and separators are not
/// words).
const WORDS_IN_DESIGN_RESUME: usize = 195;

#[test]
fn the_report_counts_pages_and_the_words_of_the_content_but_not_of_decoration() {
    let resume = sample_resume();
    let resolved = resolved(&resume, "en");
    let laid = Layouter::new().layout(&resolved, standard(), PageSize::A4, &options("en"));
    let text = common::reading_order(&laid.document);
    assert_eq!(laid.report.words, rg_model::count_words(&text));
    assert_eq!(laid.report.words, WORDS_IN_DESIGN_RESUME);
    assert_eq!(laid.report.pages, 1);
    assert_eq!(laid.report.fit, None);
}

/// Layout of the fixture in release mode; run with
/// `cargo test -p rg_layout --release --test behavior -- --ignored --nocapture`.
#[test]
#[ignore = "timing, meaningful only in release mode"]
fn benchmark_laying_out_the_fixture() {
    let resume = sample_resume();
    let resolved = resolved(&resume, "en");
    let mut layouter = Layouter::new();
    let _ = layouter.layout(&resolved, standard(), PageSize::A4, &options("en"));
    let runs = 200;
    let start = std::time::Instant::now();
    for _ in 0..runs {
        let _ = layouter.layout(&resolved, standard(), PageSize::A4, &options("en"));
    }
    let each = start.elapsed() / runs;
    println!("layout of the fixture: {each:?} per run");
    assert!(each < std::time::Duration::from_millis(8));
}

/// The kinds of a node's children in reading order: `item`, or the role of the child node.
fn child_kinds(node: &rg_scene::StructNode) -> Vec<String> {
    node.children
        .iter()
        .map(|child| match child {
            rg_scene::StructChild::Item(_) => "item".to_owned(),
            rg_scene::StructChild::Node(node) => format!("{:?}", node.role),
        })
        .collect()
}

#[test]
fn separators_sit_between_the_items_they_separate_in_every_theme_and_language() {
    let resume = sample_resume();
    let mut layouter = Layouter::new();
    for theme in themes() {
        for lang in ["en", "de"] {
            let laid = lay_out(
                &mut layouter,
                &resolved(&resume, lang),
                theme,
                PageSize::A4,
                lang,
            );
            let (mut headings, mut rows) = (0, 0);
            laid.document.structure.walk(&mut |node| {
                let kinds = child_kinds(node);
                match node.role {
                    // Title, separator, organization, dates; a missing part leaves the rest.
                    Role::H3 => {
                        headings += 1;
                        assert_eq!(
                            kinds,
                            ["item", "Artifact", "item", "Span"],
                            "{} {lang}: {}",
                            theme.id,
                            common::reading_order(&laid.document)
                        );
                    }
                    // Contacts and languages: a span, then a separator and a span each.
                    Role::P if kinds.contains(&"Span".to_owned()) => {
                        rows += 1;
                        for (index, kind) in kinds.iter().enumerate() {
                            let expected = if index % 2 == 0 { "Span" } else { "Artifact" };
                            assert_eq!(kind, expected, "{} {lang}: {kinds:?}", theme.id);
                        }
                        assert_eq!(kinds.len() % 2, 1, "ends with an item: {kinds:?}");
                    }
                    _ => {}
                }
            });
            assert_eq!(headings, 4, "{} {lang}", theme.id);
            assert_eq!(rows, 2, "contacts and languages: {} {lang}", theme.id);
        }
    }
}

#[test]
fn a_separator_is_drawn_between_the_runs_it_separates_on_the_line() {
    let resume = sample_resume();
    let laid = Layouter::new().layout(
        &resolved(&resume, "en"),
        standard(),
        PageSize::A4,
        &options("en"),
    );
    let runs = ordered_runs(&laid.document);
    let at = |text: &str| {
        runs.iter()
            .position(|(_, _, run)| run.text == text)
            .unwrap()
    };
    let (_, _, location) = runs[at("Berlin, Germany")];
    let (role, _, separator) = runs[at("Berlin, Germany") + 1];
    let (_, _, email) = runs[at("Berlin, Germany") + 2];
    assert_eq!(role, Role::Artifact);
    assert!(separator.text.contains('\u{00B7}'));
    assert_eq!(email.text, "alex.morgan@example.com");
    assert!(location.origin.x < separator.origin.x && separator.origin.x < email.origin.x);
}

/// The first bullet of the first entry of `resolved` with its text removed; returns its field.
fn blank_first_bullet(resolved: &mut ResolvedResume) -> rg_model::FieldRef {
    for section in &mut resolved.sections {
        if let ResolvedBody::Entries(entries) = &mut section.body
            && let Some(bullet) = entries.iter_mut().find_map(|e| e.bullets.first_mut())
        {
            bullet.text.text = "".into();
            return bullet.text.field.clone();
        }
    }
    panic!("the resume has a bullet");
}

fn runs_of_field<'a>(document: &'a Document, field: &rg_model::FieldRef) -> Vec<&'a TextRun> {
    text_runs(document)
        .into_iter()
        .map(|(_, run)| run)
        .filter(|run| {
            matches!(
                run.source.as_ref().map(|s| &s.target),
                Some(SourceTarget::Field { field: f }) if f == field
            )
        })
        .collect()
}

#[test]
fn an_empty_field_being_edited_keeps_a_line_with_an_empty_run_the_caret_can_use() {
    let mut resolved = resolved(&sample_resume(), "en");
    let field = blank_first_bullet(&mut resolved);
    let mut layouter = Layouter::new();
    let plain = lay_out(&mut layouter, &resolved, standard(), PageSize::A4, "en");
    assert_eq!(runs_of_field(&plain.document, &field).len(), 0);

    let editing = LayoutOptions {
        editing: Some(field.clone()),
        ..options("en")
    };
    let laid = layouter.layout(&resolved, standard(), PageSize::A4, &editing);
    validate(&laid.document).unwrap();
    let runs = runs_of_field(&laid.document, &field);
    assert_eq!(runs.len(), 1);
    let run = runs[0];
    assert!(run.text.is_empty() && run.glyphs.is_empty());
    assert!(run.ascent + run.descent > 0.0);
    let source = run.source.as_ref().unwrap();
    assert_eq!(source.range, 0..0);
    let position = rg_scene::hit::TextPosition {
        target: source.target.clone(),
        offset: 0,
    };
    assert!(rg_scene::hit::caret(&laid.document, &position).is_some());
}

#[test]
fn the_field_being_edited_does_not_change_the_layout_of_fields_that_have_text() {
    let resolved = resolved(&sample_resume(), "en");
    let mut layouter = Layouter::new();
    let plain = lay_out(&mut layouter, &resolved, standard(), PageSize::A4, "en");
    let field = resolved.header.name.field.clone();
    let editing = LayoutOptions {
        editing: Some(field),
        ..options("en")
    };
    let laid = layouter.layout(&resolved, standard(), PageSize::A4, &editing);
    assert_eq!(laid.document, plain.document);
}

#[test]
fn the_text_column_is_the_themes_also_on_a_page_with_one_short_line() {
    let mut resolved = long_resume();
    resolved.header.headline.text = "".into();
    resolved.contacts.clear();
    resolved.sections.clear();
    resolved.header.name.text = "Al".into();
    let layout = Layouter::new().layout(&resolved, standard(), PageSize::A4, &options("en"));
    let page_x = standard().tokens.spacing.page_x;
    let width = layout.document.pages[0].size.width;
    assert_eq!(layout.report.text_column, (page_x, width - page_x));
    let (_, name) = text_runs(&layout.document)[0];
    let bounds = name.bounds();
    let (left, right) = layout.report.text_column;
    assert!(
        left <= bounds.x && bounds.right() < right / 4.0,
        "{bounds:?}"
    );
}

/// The text runs of a page that show `target`.
fn runs_of<'a>(page: &'a rg_scene::Page, target: &SourceTarget) -> Vec<&'a TextRun> {
    page.items
        .iter()
        .filter_map(|item| match item {
            Item::Text(run) if run.source.as_ref().is_some_and(|s| &s.target == target) => {
                Some(run)
            }
            _ => None,
        })
        .collect()
}

/// The left and right edge of the glyphs of some runs.
fn extent(runs: &[&TextRun]) -> (f32, f32) {
    let glyphs = runs.iter().flat_map(|run| &run.glyphs);
    let left = glyphs.clone().map(|g| g.x).fold(f32::MAX, f32::min);
    let right = glyphs.map(|g| g.x + g.advance).fold(f32::MIN, f32::max);
    (left, right)
}

#[test]
fn a_resume_in_hebrew_starts_at_the_right_with_bullets_and_dates_mirrored() {
    let resume = sample_resume();
    let mut resolved = resolved(&resume, "en");
    resolved.lang = rg_model::LangTag::parse("he").unwrap();
    resolved.header.name.text = "דנה כהן".into();
    resolved.header.headline.text = "מהנדסת תוכנה".into();
    let experience = resolved
        .sections
        .iter_mut()
        .find(|s| s.kind == SectionKind::Experience)
        .unwrap();
    let ResolvedBody::Entries(entries) = &mut experience.body else {
        panic!("experience holds entries");
    };
    let entry = &mut entries[0];
    entry.title.text = "מהנדסת נתונים בכירה".into();
    entry.bullets[0].text.text = "בניתי מערכת תשלומים".into();
    let (entry_id, title, bullet) = (
        entry.id.clone(),
        entry.title.field.clone(),
        entry.bullets[0].text.field.clone(),
    );
    let theme = standard();
    let laid = Layouter::new().layout(&resolved, theme, PageSize::A4, &options("en"));
    let page = &laid.document.pages[0];
    let right = page.size.width - theme.tokens.spacing.page_x - theme.tokens.header.padding_right;

    let headline = runs_of(
        page,
        &SourceTarget::Field {
            field: resolved.header.headline.field.clone(),
        },
    );
    let (_, headline_right) = extent(&headline);
    assert!(
        (headline_right - right).abs() < 0.5,
        "the headline ends at the right margin: {headline_right} {right}"
    );

    let (title_left, _) = extent(&runs_of(page, &SourceTarget::Field { field: title }));
    let dates = runs_of(
        page,
        &SourceTarget::Value {
            node: entry_id,
            value: ValueKind::Dates,
        },
    );
    let (_, dates_right) = extent(&dates);
    assert!(dates_right < title_left, "the dates are left of the title");

    let bullet_runs = runs_of(page, &SourceTarget::Field { field: bullet });
    let (_, text_right) = extent(&bullet_runs);
    let marker = theme.layout.bullet.character().to_string();
    let baseline = bullet_runs[0].origin.y;
    let marker_run = page
        .items
        .iter()
        .find_map(|item| match item {
            Item::Text(run) if run.text == marker && (run.origin.y - baseline).abs() < 1.0 => {
                Some(run)
            }
            _ => None,
        })
        .expect("the bullet has a marker on its first line");
    assert!(
        marker_run.origin.x > text_right,
        "the marker is right of its text"
    );

    let phone = page
        .items
        .iter()
        .find_map(|item| match item {
            Item::Text(run)
                if run.source.as_ref().is_some_and(|s| {
                    matches!(
                        s.target,
                        SourceTarget::Value {
                            value: ValueKind::Phone,
                            ..
                        }
                    )
                }) =>
            {
                Some(run)
            }
            _ => None,
        })
        .expect("the sample has a phone number");
    assert!(
        phone
            .glyphs
            .windows(2)
            .all(|pair| pair[0].x < pair[1].x && pair[0].cluster.start <= pair[1].cluster.start),
        "the phone number reads from left to right"
    );
}

/// The contact runs of the first page as (text, x, baseline y), in the order they are read.
fn contact_runs(document: &Document, resolved: &ResolvedResume) -> Vec<(String, f32, f32)> {
    let ids: Vec<_> = resolved.contacts.iter().map(|c| c.id.clone()).collect();
    ordered_runs(document)
        .into_iter()
        .filter_map(|(_, _, run)| {
            let node = match &run.source.as_ref()?.target {
                SourceTarget::Field { field } => &field.node,
                SourceTarget::Value { node, .. } => node,
            };
            ids.contains(node)
                .then(|| (run.text.clone(), run.origin.x, run.origin.y))
        })
        .collect()
}

fn with_contacts(theme: &Theme, contacts: rg_theme::ContactsLayout) -> Theme {
    theme.customized(&rg_theme::ThemeCustomization {
        contacts: Some(contacts),
        ..Default::default()
    })
}

#[test]
fn contacts_one_per_line_stand_under_each_other_in_their_order() {
    let resume = sample_resume();
    let resolved = resolved(&resume, "en");
    let mut layouter = Layouter::new();
    for theme in themes() {
        let lines = with_contacts(theme, rg_theme::ContactsLayout::Lines);
        let layout = lay_out(&mut layouter, &resolved, &lines, PageSize::A4, "en");
        assert!(validate(&layout.document).is_ok(), "{}", theme.id);
        let runs = contact_runs(&layout.document, &resolved);
        assert_eq!(runs.len(), resolved.contacts.len(), "{}", theme.id);
        for pair in runs.windows(2) {
            assert!(pair[1].2 > pair[0].2, "{}: {pair:?}", theme.id);
        }
        let row = lay_out(&mut layouter, &resolved, theme, PageSize::A4, "en");
        let separators = |document: &Document| {
            text_runs(document)
                .iter()
                .filter(|(_, run)| run.text.trim() == "\u{00B7}")
                .count()
        };
        assert!(separators(&row.document) > separators(&layout.document));
    }
}

#[test]
fn contacts_in_two_columns_are_read_row_by_row() {
    let resume = sample_resume();
    let resolved = resolved(&resume, "en");
    let mut layouter = Layouter::new();
    let columns = with_contacts(standard(), rg_theme::ContactsLayout::Columns);
    let layout = lay_out(&mut layouter, &resolved, &columns, PageSize::A4, "en");
    assert!(validate(&layout.document).is_ok());
    let runs = contact_runs(&layout.document, &resolved);
    assert_eq!(runs.len(), resolved.contacts.len());
    // Two to a line: the second starts right of the first on the same baseline, and the
    // third starts the next line under the first.
    assert!((runs[0].2 - runs[1].2).abs() < 0.01, "{runs:?}");
    assert!(runs[1].1 > runs[0].1);
    assert!(runs[2].2 > runs[0].2);
    assert!((runs[2].1 - runs[0].1).abs() < 0.01);
    assert!((runs[3].1 - runs[1].1).abs() < 0.01, "the columns line up");
    let lines = with_contacts(standard(), rg_theme::ContactsLayout::Lines);
    let tall = lay_out(&mut layouter, &resolved, &lines, PageSize::A4, "en");
    let last = |document: &Document| {
        contact_runs(document, &resolved)
            .iter()
            .map(|run| run.2)
            .fold(0.0, f32::max)
    };
    assert!(last(&layout.document) < last(&tall.document));
}

#[test]
fn a_short_link_prints_without_its_scheme_and_opens_the_whole_address() {
    let resume = sample_resume();
    let mut resolved = resolved(&resume, "en");
    let link = resolved
        .contacts
        .iter_mut()
        .find_map(|contact| match &mut contact.value {
            ResolvedContactValue::Link { url, .. } => Some(url),
            _ => None,
        })
        .unwrap();
    *link = "https://www.example.com/in/alex/".to_owned();
    let short = standard().customized(&rg_theme::ThemeCustomization {
        links: Some(rg_theme::LinkDisplay::Short),
        ..Default::default()
    });
    let mut layouter = Layouter::new();
    let texts = |theme: &Theme, layouter: &mut Layouter| {
        let layout = lay_out(layouter, &resolved, theme, PageSize::A4, "en");
        let links: Vec<String> = layout.document.pages[0]
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Link(link) => Some(link.url.clone()),
                _ => None,
            })
            .collect();
        (reading_order_of(&layout.document), links)
    };
    let (full_text, full_links) = texts(standard(), &mut layouter);
    let (short_text, short_links) = texts(&short, &mut layouter);
    assert!(full_text.contains("https://www.example.com/in/alex/"));
    assert!(short_text.contains("example.com/in/alex"));
    assert!(!short_text.contains("https://") && !short_text.contains("alex/"));
    assert_eq!(full_links, short_links);
    assert!(short_links.contains(&"https://www.example.com/in/alex/".to_owned()));
}

fn reading_order_of(document: &Document) -> String {
    ordered_runs(document)
        .into_iter()
        .map(|(_, _, run)| run.text.as_str())
        .collect::<Vec<_>>()
        .join("")
}

#[test]
fn the_keywords_line_stands_apart_from_the_bullets_in_the_secondary_color() {
    let resume = sample_resume();
    let mut resolved = resolved(&resume, "en");
    let experience = resolved
        .sections
        .iter_mut()
        .find(|s| s.kind == SectionKind::Experience)
        .unwrap();
    let ResolvedBody::Entries(entries) = &mut experience.body else {
        panic!("experience holds entries");
    };
    let mut keyword = entries[0].bullets[0].clone();
    keyword.text.text = "Kafka".into();
    entries[0].keywords = vec![keyword];
    let mut layouter = Layouter::new();
    let keyword_run = |theme: &Theme, layouter: &mut Layouter| {
        let layout = lay_out(layouter, &resolved, theme, PageSize::A4, "en");
        let runs = text_runs(&layout.document);
        let (_, run) = runs.iter().find(|(_, run)| run.text == "Kafka").unwrap();
        let above = runs
            .iter()
            .filter(|(_, other)| other.origin.y < run.origin.y)
            .map(|(_, other)| other.origin.y)
            .fold(0.0, f32::max);
        (run.color, run.origin.y - above)
    };
    let theme = standard();
    let (color, gap) = keyword_run(theme, &mut layouter);
    assert_eq!(color.r, theme.tokens.colors.muted.r);
    let ink = theme.customized(&rg_theme::ThemeCustomization {
        parts: rg_theme::EntryParts::only(
            rg_theme::EntryPart::Keywords,
            rg_theme::PartStyle {
                color: Some(rg_theme::PartColor::Ink),
                gap_above: Some(12.0),
            },
        ),
        ..Default::default()
    });
    let (ink_color, wide_gap) = keyword_run(&ink, &mut layouter);
    assert_eq!(ink_color.r, theme.tokens.colors.ink.r);
    assert!(wide_gap > gap + 5.0, "{gap} then {wide_gap}");
}

#[test]
fn a_kind_of_section_is_laid_out_its_own_way_and_the_others_as_the_theme_says() {
    let resume = sample_resume();
    let resolved = resolved(&resume, "en");
    let own = standard().with_section(
        "experience",
        rg_theme::SectionOverrides {
            entries: Some(rg_theme::EntryStyle::Card),
            ..Default::default()
        },
    );
    let mut layouter = Layouter::new();
    let cards = |theme: &Theme, layouter: &mut Layouter| {
        let layout = lay_out(layouter, &resolved, theme, PageSize::A4, "en");
        assert!(validate(&layout.document).is_ok());
        layout
            .document
            .pages
            .iter()
            .flat_map(|page| &page.items)
            .filter(|item| matches!(item, Item::Rect(rect) if rect.radius > 0.0))
            .count()
    };
    assert_eq!(cards(standard(), &mut layouter), 0);
    let experience = resolved
        .sections
        .iter()
        .find(|s| s.kind == SectionKind::Experience)
        .unwrap();
    let ResolvedBody::Entries(entries) = &experience.body else {
        panic!("experience holds entries");
    };
    assert_eq!(cards(&own, &mut layouter), entries.len());
}

#[test]
fn a_part_of_an_entry_is_drawn_in_its_color_with_its_gap_above() {
    let resume = sample_resume();
    let resolved = resolved(&resume, "en");
    let theme = standard();
    let accent = theme.customized(&rg_theme::ThemeCustomization {
        parts: rg_theme::EntryParts {
            title: rg_theme::PartStyle {
                color: Some(rg_theme::PartColor::Accent),
                gap_above: None,
            },
            bullets: rg_theme::PartStyle {
                color: Some(rg_theme::PartColor::Muted),
                gap_above: Some(16.0),
            },
            ..rg_theme::EntryParts::default()
        },
        ..Default::default()
    });
    let mut layouter = Layouter::new();
    let experience = resolved
        .sections
        .iter()
        .find(|s| s.kind == SectionKind::Experience)
        .unwrap();
    let ResolvedBody::Entries(entries) = &experience.body else {
        panic!("experience holds entries");
    };
    let title = entries[0].title.field.clone();
    let bullet = entries[0].bullets[0].text.field.clone();
    let run_of = |theme: &Theme, field: &rg_model::FieldRef, layouter: &mut Layouter| {
        let layout = lay_out(layouter, &resolved, theme, PageSize::A4, "en");
        let target = SourceTarget::Field {
            field: field.clone(),
        };
        let runs = text_runs(&layout.document);
        let (_, run) = runs
            .iter()
            .find(|(_, run)| run.source.as_ref().is_some_and(|s| s.target == target))
            .unwrap();
        (run.color, run.origin.y)
    };
    let (title_color, _) = run_of(&accent, &title, &mut layouter);
    assert_eq!(title_color.r, theme.tokens.colors.accent.r);
    let (plain_title, _) = run_of(theme, &title, &mut layouter);
    assert_eq!(plain_title.r, theme.tokens.colors.ink.r);

    let (bullet_color, moved) = run_of(&accent, &bullet, &mut layouter);
    let (_, at) = run_of(theme, &bullet, &mut layouter);
    assert_eq!(bullet_color.r, theme.tokens.colors.muted.r);
    assert!(
        moved > at + 5.0,
        "the bullets start lower: {at} then {moved}"
    );
}

/// The sample with its summary replaced by `text`, laid out in `theme`.
fn with_summary(text: rg_model::StyledText, theme: &Theme) -> Document {
    let resume = sample_resume();
    let mut resolved = resolved(&resume, "en");
    let summary = resolved
        .sections
        .iter_mut()
        .find(|s| s.kind == SectionKind::Summary)
        .unwrap();
    let ResolvedBody::Prose(prose) = &mut summary.body else {
        panic!("the summary is a text");
    };
    prose.text = text;
    let laid = Layouter::new().layout(&resolved, theme, PageSize::A4, &options("en"));
    assert_eq!(validate(&laid.document), Ok(()));
    laid.document
}

/// The runs of the summary with where in the field each one starts.
fn summary_runs(document: &Document) -> Vec<(&TextRun, usize)> {
    text_runs(document)
        .into_iter()
        .filter_map(|(_, run)| {
            let source = run.source.as_ref()?;
            let prose = matches!(&source.target, SourceTarget::Field { field }
                if field.field == rg_model::FieldKind::Prose);
            prose.then_some((run, source.range.start as usize))
        })
        .collect()
}

#[test]
fn bold_words_are_runs_of_the_bold_face_that_know_their_place_in_the_text() {
    let words = "Cut the warehouse cost by 40% in a year";
    let mut text = rg_model::StyledText::from(words);
    text.set_bold(&(26..29), true);
    for theme in themes() {
        let document = with_summary(text.clone(), theme);
        let runs = summary_runs(&document);
        let texts: Vec<&str> = runs.iter().map(|(run, _)| run.text.as_str()).collect();
        assert_eq!(texts.concat(), words, "{}", theme.id);
        for (run, start) in &runs {
            assert_eq!(&words[*start..*start + run.text.len()], run.text);
        }
        let bold = runs.iter().find(|(run, _)| run.text == "40%").unwrap().0;
        assert_ne!(bold.font, runs[0].0.font, "{}", theme.id);
        let middle = Point::new(bold.origin.x + bold.width() / 2., bold.origin.y - 2.);
        let hit = hit_test(&document, 0, middle).unwrap();
        assert!((26..=29).contains(&hit.offset), "{}", hit.offset);
    }
}

#[test]
fn a_link_in_a_text_has_one_area_per_line_and_an_underline_outside_the_structure() {
    let words = "See the case study about the warehouse move";
    let mut text = rg_model::StyledText::from(words);
    text.set_link(&(8..18), Some("example.com/case"));
    // A bold word inside the link does not split it.
    text.set_bold(&(13..18), true);
    let document = with_summary(text, standard());
    let links: Vec<_> = document.pages[0]
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Link(link) if link.url == "https://example.com/case" => Some(link.rect),
            _ => None,
        })
        .collect();
    assert_eq!(links.len(), 1, "{links:?}");
    let runs = summary_runs(&document);
    let run = |part: &str| {
        runs.iter()
            .find(|(run, _)| run.text.contains(part))
            .unwrap()
            .0
    };
    assert!((links[0].x - run("case").origin.x).abs() < 0.1);
    let end = run("study").origin.x + run("study").width();
    assert!((links[0].right() - end).abs() < 0.1);

    let baseline = run("case").origin.y;
    let underline = |item: &Item| {
        matches!(item, Item::Rect(rect) if (rect.rect.x - links[0].x).abs() < 0.1
            && rect.rect.y > baseline && rect.rect.y < baseline + 4.)
    };
    assert_eq!(
        document.pages[0]
            .items
            .iter()
            .filter(|i| underline(i))
            .count(),
        1
    );
    document.structure.walk_items(&mut |node, item| {
        if underline(&document.pages[item.page as usize].items[item.item as usize]) {
            assert_eq!(node.role, Role::Artifact);
        }
    });
}

#[test]
fn a_link_that_wraps_has_an_area_on_every_line_it_covers() {
    let words = "warehouse ".repeat(30);
    let words = words.trim_end();
    let mut text = rg_model::StyledText::from(words);
    text.set_link(&(0..words.len()), Some("example.com"));
    let document = with_summary(text, standard());
    let lines: BTreeSet<i32> = summary_runs(&document)
        .iter()
        .map(|(run, _)| run.origin.y.round() as i32)
        .collect();
    let areas = document.pages[0]
        .items
        .iter()
        .filter(|item| matches!(item, Item::Link(link) if link.url == "https://example.com"))
        .count();
    assert!(lines.len() > 1);
    assert_eq!(areas, lines.len());
}
