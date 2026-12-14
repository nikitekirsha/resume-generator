//! The photo in the header: where each header layout puts it, what it takes from the text, and
//! that it changes nothing else.

mod common;

use common::{options, reading_order, resolved, sample_resume, themes};
use rg_layout::{Layout, LayoutOptions, Layouter};
use rg_model::{PageSize, Photo, PhotoType, ResolvedResume};
use rg_scene::{Document, ImageItem, Item, Rect, Role, StructNode, TextRun, validate};
use rg_theme::{HeaderLayout, Theme, builtin_by_id};

const PHOTO: &str = "photo-0123abcd.jpg";

fn with_photo(mut resolved: ResolvedResume) -> ResolvedResume {
    resolved.header.photo = Some(Photo {
        file: PHOTO.to_owned(),
        media_type: PhotoType::Jpeg,
    });
    resolved
}

fn showing_photo() -> LayoutOptions {
    LayoutOptions {
        show_photo: true,
        ..options("en")
    }
}

fn lay_out(resolved: &ResolvedResume, theme: &Theme, options: &LayoutOptions) -> Layout {
    Layouter::new().layout(resolved, theme, PageSize::A4, options)
}

fn images(document: &Document) -> Vec<&ImageItem> {
    document
        .pages
        .iter()
        .flat_map(|page| &page.items)
        .filter_map(|item| match item {
            Item::Image(image) => Some(image),
            _ => None,
        })
        .collect()
}

/// The runs of the header: those of the structure's first section.
fn header_runs(document: &Document) -> Vec<&TextRun> {
    let header = document
        .structure
        .child_nodes()
        .find(|node| node.role == Role::Section)
        .unwrap();
    header
        .items()
        .into_iter()
        .filter_map(|item| match &document.pages[0].items[item.item as usize] {
            Item::Text(run) => Some(run),
            _ => None,
        })
        .collect()
}

/// The top of the first section heading, which comes right after the header.
fn first_heading_top(document: &Document) -> f32 {
    let mut top = None;
    document.structure.walk(&mut |node: &StructNode| {
        if node.role == Role::H2 && top.is_none() {
            let item = node.items()[0];
            if let Item::Text(run) = &document.pages[0].items[item.item as usize] {
                top = Some(run.bounds().y);
            }
        }
    });
    top.unwrap()
}

fn overlaps(a: &Rect, b: &Rect) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}

#[test]
fn every_theme_draws_the_photo_as_a_square_of_its_size_that_no_header_text_covers() {
    let resume = sample_resume();
    let resolved = with_photo(resolved(&resume, "en"));
    for theme in themes() {
        let laid = lay_out(&resolved, theme, &showing_photo());
        assert_eq!(validate(&laid.document), Ok(()), "{}", theme.id);
        let found = images(&laid.document);
        assert_eq!(found.len(), 1, "{}", theme.id);
        let photo = found[0];
        let header = &theme.tokens.header;
        assert_eq!(photo.image, PHOTO);
        assert_eq!(photo.alt, "Alex Morgan");
        assert_eq!(photo.radius, header.photo_radius, "{}", theme.id);
        assert!(
            (photo.rect.width - header.photo_size).abs() < 0.01
                && (photo.rect.height - header.photo_size).abs() < 0.01,
            "{}: {:?}",
            theme.id,
            photo.rect
        );
        let page_x = theme.tokens.spacing.page_x;
        assert!(photo.rect.x >= page_x - 0.01, "{}", theme.id);
        assert!(
            photo.rect.right() <= laid.document.pages[0].size.width - page_x + 0.01,
            "{}",
            theme.id
        );
        for run in header_runs(&laid.document) {
            assert!(
                !overlaps(&run.bounds(), &photo.rect),
                "{}: {:?} covers the photo",
                theme.id,
                run.text
            );
        }
        // The header ends below the photo and its padding.
        assert!(
            first_heading_top(&laid.document) >= photo.rect.bottom() + header.padding_bottom,
            "{}",
            theme.id
        );
    }
}

#[test]
fn a_left_aligned_header_puts_the_photo_at_the_end_of_the_line_and_a_centered_one_above_the_name() {
    let resume = sample_resume();
    let resolved = with_photo(resolved(&resume, "en"));
    for theme in themes() {
        let laid = lay_out(&resolved, theme, &showing_photo());
        let photo = images(&laid.document)[0].rect;
        let runs = header_runs(&laid.document);
        let header = &theme.tokens.header;
        let text_right = runs.iter().map(|r| r.bounds().right()).fold(0.0, f32::max);
        let text_top = runs.iter().map(|r| r.bounds().y).fold(f32::MAX, f32::min);
        match theme.layout.header_layout {
            HeaderLayout::Left | HeaderLayout::Block => {
                assert!(
                    text_right <= photo.x - header.photo_gap + 0.01,
                    "{}: text ends at {text_right}, the photo starts at {}",
                    theme.id,
                    photo.x
                );
                let right_edge = laid.document.pages[0].size.width
                    - theme.tokens.spacing.page_x
                    - header.padding_right;
                assert!((photo.right() - right_edge).abs() < 0.01, "{}", theme.id);
                assert!(
                    text_top < photo.bottom(),
                    "{}: the text sits beside",
                    theme.id
                );
            }
            HeaderLayout::Centered => {
                let center = laid.document.pages[0].size.width / 2.0;
                assert!(
                    (photo.x + photo.width / 2.0 - center).abs() < 0.5,
                    "{}",
                    theme.id
                );
                assert!(
                    text_top >= photo.bottom() + header.photo_gap - 0.01,
                    "{}: the name starts below the photo",
                    theme.id
                );
            }
        }
    }
}

#[test]
fn in_a_right_to_left_language_the_photo_moves_to_the_start_of_the_line() {
    let resume = sample_resume();
    let mut resolved = with_photo(resolved(&resume, "en"));
    resolved.lang = rg_model::LangTag::parse("he").unwrap();
    "דנה כהן".clone_into(&mut resolved.header.name.text);
    "מהנדסת תוכנה".clone_into(&mut resolved.header.headline.text);
    let theme = builtin_by_id("standard").unwrap();
    let laid = lay_out(&resolved, theme, &showing_photo());
    let page = &laid.document.pages[0];
    let photo = images(&laid.document)[0].rect;
    let header = &theme.tokens.header;
    assert!((photo.x - (theme.tokens.spacing.page_x + header.padding_left)).abs() < 0.01);
    let runs = header_runs(&laid.document);
    let left = runs.iter().map(|r| r.bounds().x).fold(f32::MAX, f32::min);
    assert!(
        left >= photo.right() + header.photo_gap - 0.01,
        "{left} {photo:?}"
    );
    let name = runs.iter().find(|r| r.text.contains("כהן")).unwrap();
    let right_edge = page.size.width - theme.tokens.spacing.page_x - header.padding_right;
    assert!(
        (name.bounds().right() - right_edge).abs() < 0.5,
        "the name ends at the right"
    );
}

#[test]
fn a_short_header_grows_to_hold_the_photo() {
    let resume = sample_resume();
    let mut resolved = with_photo(resolved(&resume, "en"));
    resolved.header.headline.text.clear();
    resolved.contacts.clear();
    let theme = builtin_by_id("standard").unwrap();
    let without = lay_out(&resolved, theme, &options("en"));
    let with = lay_out(&resolved, theme, &showing_photo());
    let photo = images(&with.document)[0].rect;
    let header = &theme.tokens.header;
    assert!(first_heading_top(&without.document) < photo.bottom());
    assert!(first_heading_top(&with.document) >= photo.bottom() + header.padding_bottom);
}

#[test]
fn the_photo_is_a_figure_read_after_the_header_text_and_the_text_reads_the_same() {
    let resume = sample_resume();
    let plain = resolved(&resume, "en");
    let theme = builtin_by_id("standard").unwrap();
    let without = lay_out(&plain, theme, &options("en"));
    let with = lay_out(&with_photo(plain), theme, &showing_photo());
    let header = with
        .document
        .structure
        .child_nodes()
        .find(|node| node.role == Role::Section)
        .unwrap();
    let roles: Vec<Role> = header
        .child_nodes()
        .map(|node| node.role)
        .filter(|role| *role != Role::Artifact)
        .collect();
    assert_eq!(roles.last(), Some(&Role::Figure), "{roles:?}");
    assert_eq!(
        reading_order(&with.document),
        reading_order(&without.document)
    );
    assert_eq!(with.report.words, without.report.words);
}

#[test]
fn without_the_flag_or_without_a_photo_the_page_is_the_same_as_before() {
    let resume = sample_resume();
    let plain = resolved(&resume, "en");
    let theme = builtin_by_id("classic").unwrap();
    let base = lay_out(&plain, theme, &options("en"));
    let no_photo = lay_out(&plain, theme, &showing_photo());
    let not_shown = lay_out(&with_photo(plain), theme, &options("en"));
    assert_eq!(no_photo.document, base.document);
    assert_eq!(not_shown.document, base.document);
    assert_eq!(images(&base.document).len(), 0);
}

#[test]
fn fit_to_one_page_still_fits_a_resume_with_a_photo() {
    let resume = sample_resume();
    let mut resolved = with_photo(resolved(&resume, "en"));
    // Eight jobs overflow one page by a little.
    if let Some(section) = resolved
        .sections
        .iter_mut()
        .find(|s| s.kind == rg_model::SectionKind::Experience)
        && let rg_model::resolve::ResolvedBody::Entries(entries) = &mut section.body
    {
        let copy = entries.clone();
        while entries.len() < 8 {
            entries.extend(copy.clone());
        }
        entries.truncate(8);
    }
    let theme = builtin_by_id("standard").unwrap();
    let natural = lay_out(&resolved, theme, &showing_photo());
    assert!(natural.report.pages > 1);
    let fitted = lay_out(
        &resolved,
        theme,
        &LayoutOptions {
            fit_to_one_page: true,
            ..showing_photo()
        },
    );
    assert_eq!(fitted.report.fit, Some(true), "{:?}", fitted.report);
    assert_eq!(fitted.report.pages, 1);
    assert_eq!(images(&fitted.document).len(), 1);
}
