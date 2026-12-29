//! The plain text a parser receives.

mod common;

use pretty_assertions::assert_eq;
use rg_export::plain_text;
use rg_model::NodeId;
use rg_scene::{
    Color, Document, ItemRef, Role, SourceTarget, StructChild, StructNode, TextRun, TextSource,
    ValueKind,
};

/// A run of ten point Arimo at the given place.
fn run(x: f32, text: &str) -> TextRun {
    common::plain(common::ARIMO, 10.0, Color::BLACK, x, 60.0, text)
}

/// The run, showing a contact or date value.
fn valued(run: TextRun, value: ValueKind) -> TextRun {
    let end = u32::try_from(run.text.len()).unwrap();
    TextRun {
        source: Some(TextSource {
            target: SourceTarget::Value {
                node: NodeId::contacts(),
                value,
            },
            range: 0..end,
            generated: false,
            placeholder: false,
        }),
        ..run
    }
}

fn document(page: common::PageBuilder, structure: StructNode) -> Document {
    Document {
        pages: vec![page.finish()],
        structure,
        lang: "en".to_owned(),
        title: String::new(),
        author: String::new(),
    }
}

#[test]
fn plain_text_follows_the_dialog_format_in_structure_order() {
    let (document, _) = common::risky_resume();
    assert_eq!(
        plain_text(&document),
        "Alex Morgan\n\
         Senior Data Engineer\n\
         Berlin, Germany | alex.morgan@example.com | +49 151 2345 6789\n\
         linkedin.com/in/alexmorgan\n\
         \n\
         SUMMARY\n\
         Data engineer who owns financial reporting pipelines and certificate workflow tools.\n\
         \n\
         EXPERIENCE\n\
         Senior Data Engineer, Northwind Logistics | Mar 2021 - Present\n\
         - Designed the shipment-tracking warehouse used by operations and billing.\n\
         Data Engineer, Contoso Health | Jan 2018 - Feb 2021\n\
         - Moved 40 nightly jobs to dbt with data contracts; late-data incidents fell by 70%.\n\
         \n\
         SKILLS\n\
         Languages: Python, SQL, Scala, Go\n"
    );
}

#[test]
fn artifacts_and_decoration_never_reach_the_text() {
    let (document, _) = common::risky_resume();
    let text = plain_text(&document);
    assert!(!text.contains('·'));
    assert!(!text.contains('•'));
}

#[test]
fn heading_case_is_the_case_of_the_run_text() {
    let mut page = common::PageBuilder::new();
    let heading = page.add(common::plain(
        common::ARIMO_BOLD,
        12.0,
        Color::BLACK,
        40.0,
        60.0,
        "Skills",
    ));
    let document = Document {
        pages: vec![page.finish()],
        structure: common::node(
            Role::Document,
            &[],
            vec![common::node(Role::H2, &[heading], vec![])],
        ),
        lang: "en".to_owned(),
        title: String::new(),
        author: String::new(),
    };
    assert_eq!(plain_text(&document), "Skills\n");
}

#[test]
fn text_is_read_from_the_structure_not_from_the_page_order() {
    let mut page = common::PageBuilder::new();
    let second = page.add(common::plain(
        common::ARIMO,
        10.0,
        Color::BLACK,
        40.0,
        60.0,
        "second",
    ));
    let first = page.add(common::plain(
        common::ARIMO,
        10.0,
        Color::BLACK,
        40.0,
        80.0,
        "first",
    ));
    let document = Document {
        pages: vec![page.finish()],
        structure: common::node(
            Role::Document,
            &[],
            vec![
                common::node(Role::P, &[first], vec![]),
                common::node(Role::P, &[second], vec![]),
            ],
        ),
        lang: "en".to_owned(),
        title: String::new(),
        author: String::new(),
    };
    assert_eq!(plain_text(&document), "first\nsecond\n");
}

#[test]
fn contacts_are_two_lines_with_the_links_on_the_second() {
    let mut page = common::PageBuilder::new();
    let contacts = [
        ("Berlin, Germany", None),
        ("alex.morgan@example.com", Some(ValueKind::Email)),
        ("+49 1512 3456789", Some(ValueKind::Phone)),
        ("linkedin.com/in/alexmorgan", Some(ValueKind::Link)),
        ("github.com/amorgan", Some(ValueKind::Link)),
    ];
    let mut paragraph = StructNode::new(Role::P);
    for (index, (label, kind)) in contacts.into_iter().enumerate() {
        if index > 0 {
            let separator = page.add(run(40.0, "  \u{00B7}  "));
            paragraph.push_node(common::items(Role::Artifact, [separator]));
        }
        let contact = kind.map_or(run(40.0, label), |kind| valued(run(40.0, label), kind));
        paragraph.push_node(common::items(Role::Span, [page.add(contact)]));
    }
    let document = document(page, common::node(Role::Document, &[], vec![paragraph]));
    assert_eq!(
        plain_text(&document),
        "Berlin, Germany | alex.morgan@example.com | +49 1512 3456789\n\
         linkedin.com/in/alexmorgan | github.com/amorgan\n"
    );
}

#[test]
fn an_entry_heading_reads_title_comma_organization_and_then_the_dates_after_a_bar() {
    let mut page = common::PageBuilder::new();
    let title = page.add(run(40.0, "Senior Data Engineer"));
    let separator = page.add(run(140.0, " \u{00B7} "));
    let organization = page.add(run(150.0, "Northwind Logistics"));
    let dates = page.add(valued(run(400.0, "Mar 2021 - Present"), ValueKind::Dates));
    let mut heading = common::items(Role::H3, [title]);
    heading.push_node(common::items(Role::Artifact, [separator]));
    heading.children.push(StructChild::Item(organization));
    heading.push_node(common::items(Role::Span, [dates]));
    let document = document(page, common::node(Role::Document, &[], vec![heading]));
    assert_eq!(
        plain_text(&document),
        "Senior Data Engineer, Northwind Logistics | Mar 2021 - Present\n"
    );
}

#[test]
fn a_separator_between_two_items_of_a_row_is_a_comma_in_the_text() {
    let mut page = common::PageBuilder::new();
    let items: Vec<ItemRef> = ["Python", "SQL"]
        .into_iter()
        .map(|label| page.add(run(40.0, label)))
        .collect();
    let separator = page.add(run(80.0, "  \u{00B7}  "));
    let mut row = common::items(Role::P, [items[0]]);
    row.push_node(common::items(Role::Artifact, [separator]));
    row.children.push(StructChild::Item(items[1]));
    let document = document(page, common::node(Role::Document, &[], vec![row]));
    assert_eq!(plain_text(&document), "Python, SQL\n");
}

#[test]
fn a_laid_out_resume_reads_as_the_dialog_shows() {
    let resume = rg_model::fixtures::alex_morgan();
    let resolved = rg_model::resolve(
        &resume,
        &resume.versions[0].id,
        &rg_model::LangTag::parse("en").unwrap(),
    );
    let theme = rg_theme::builtin_by_id("standard").unwrap();
    let layout = rg_layout::Layouter::new().layout(
        &resolved,
        theme,
        rg_model::PageSize::A4,
        &rg_layout::LayoutOptions::for_resume(&resolved),
    );
    let text = plain_text(&layout.document);
    assert!(
        text.starts_with(
            "Alex Morgan\n\
             Senior Data Engineer\n\
             Berlin, Germany | alex.morgan@example.com | +49 1512 3456789\n\
             linkedin.com/in/alexmorgan | github.com/amorgan\n\
             \n\
             Summary\n\
             Data engineer with 8 years"
        ),
        "{text}"
    );
    assert!(
        text.contains(
            "\nSenior Data Engineer, Northwind Logistics | Mar 2021 - Present\nBerlin, Germany\n- "
        ),
        "{text}"
    );
    assert!(!text.contains('\u{00B7}') && !text.contains('\u{2013}'));
}

/// The sample's first two jobs in `lang` with `style`, as plain text.
fn text_with_date_style(lang: &str, style: rg_model::DateStyle) -> String {
    let mut resume = rg_model::fixtures::alex_morgan();
    resume.versions[0].design.date_style = Some(style);
    let resolved = rg_model::resolve(
        &resume,
        &resume.versions[0].id,
        &rg_model::LangTag::parse(lang).unwrap(),
    );
    let theme = rg_theme::builtin_by_id("standard").unwrap();
    let layout = rg_layout::Layouter::new().layout(
        &resolved,
        theme,
        rg_model::PageSize::A4,
        &rg_layout::LayoutOptions::for_resume(&resolved),
    );
    plain_text(&layout.document)
}

#[test]
fn dates_read_in_the_plain_text_in_every_date_style_and_language() {
    use rg_model::DateStyle::{IsoNumeric, LongMonth, ShortMonth, SlashNumeric};
    let expected = [
        (
            ShortMonth,
            "en",
            "Mar 2021 - Present",
            "Jun 2018 - Feb 2021",
        ),
        (
            LongMonth,
            "en",
            "March 2021 - Present",
            "June 2018 - February 2021",
        ),
        (SlashNumeric, "en", "03/2021 - Present", "06/2018 - 02/2021"),
        (IsoNumeric, "en", "2021-03 - Present", "2018-06 - 2021-02"),
        (
            ShortMonth,
            "de",
            "M\u{e4}r 2021 - heute",
            "Jun 2018 - Feb 2021",
        ),
        (
            LongMonth,
            "de",
            "M\u{e4}rz 2021 - heute",
            "Juni 2018 - Februar 2021",
        ),
        (SlashNumeric, "de", "03/2021 - heute", "06/2018 - 02/2021"),
        (IsoNumeric, "de", "2021-03 - heute", "2018-06 - 2021-02"),
    ];
    for (style, lang, current, previous) in expected {
        let text = text_with_date_style(lang, style);
        assert!(
            text.contains(&format!("Northwind Logistics | {current}\n")),
            "{style:?} {lang}: {text}"
        );
        assert!(
            text.contains(&format!("Clinic Labs | {previous}\n")),
            "{style:?} {lang}: {text}"
        );
    }
}

#[test]
fn bold_words_and_links_inside_a_text_leave_no_trace_in_the_plain_text() {
    let resume = rg_model::fixtures::alex_morgan();
    let lang = rg_model::LangTag::parse("en").unwrap();
    let mut resolved = rg_model::resolve(&resume, &resume.versions[0].id, &lang);
    let text = |resolved: &rg_model::ResolvedResume| {
        let theme = rg_theme::builtin_by_id("standard").unwrap();
        let options = rg_layout::LayoutOptions::for_resume(resolved);
        let layout =
            rg_layout::Layouter::new().layout(resolved, theme, rg_model::PageSize::A4, &options);
        plain_text(&layout.document)
    };
    let plain = text(&resolved);
    for section in &mut resolved.sections {
        match &mut section.body {
            rg_model::resolve::ResolvedBody::Prose(prose) => {
                prose.text.set_bold(&(0..4), true);
                prose.text.set_link(&(5..13), Some("example.com"));
            }
            rg_model::resolve::ResolvedBody::Entries(entries) => {
                for bullet in entries.iter_mut().flat_map(|entry| &mut entry.bullets) {
                    bullet.text.text.set_bold(&(2..9), true);
                }
            }
            _ => {}
        }
    }
    assert_eq!(text(&resolved), plain);
}
