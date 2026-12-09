//! Hints that come from the laid-out pages.

use rg_model::FieldRef;

use rg_i18n::{tr, trn};

use crate::finding::{Finding, Rule, Target};
use crate::report::CheckReport;

/// Pages beyond this many are reported.
const MAX_PAGES: usize = 2;

/// Characters listed in the title of the unprintable-characters error; more are counted only.
const LISTED_CHARACTERS: usize = 8;

/// The facts of a layout the check needs. `rg_layout::LayoutReport` has them all: build this
/// from its `pages`, `overflowing_fields` and unprintable characters and texts. The check does
/// not depend on the layout crate, so it can run (and be tested) without fonts, and the layout
/// can be skipped when only the content is checked.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LayoutFacts {
    /// Number of pages.
    pub pages: usize,
    /// Fields with a word or a contact wider than its line.
    pub overflowing_fields: Vec<FieldRef>,
    /// Characters no font can print, each once, in reading order.
    pub unprintable_characters: Vec<char>,
    /// The texts that hold them, in reading order.
    pub unprintable_targets: Vec<Target>,
}

/// Adds the findings that need the laid-out pages to `report` (characters no font prints, too
/// many pages, text wider than the page) and recomputes its score. Findings from an earlier call
/// are replaced, so it can be called after every layout.
pub fn check_layout(report: &mut CheckReport, layout: &LayoutFacts) {
    report.remove_rules(&[
        Rule::UnprintableCharacters,
        Rule::TooManyPages,
        Rule::OverflowingText,
    ]);
    if !layout.unprintable_characters.is_empty() {
        let n = layout.unprintable_characters.len();
        let mut listed: Vec<String> = layout
            .unprintable_characters
            .iter()
            .take(LISTED_CHARACTERS)
            .map(char::to_string)
            .collect();
        if n > LISTED_CHARACTERS {
            listed.push("\u{2026}".to_owned());
        }
        report.errors.push(
            Finding::new(
                Rule::UnprintableCharacters,
                trn(
                    n as u64,
                    "{count} character can't be printed: {characters}",
                    "{count} characters can't be printed: {characters}",
                    &[("characters", &listed.join(" "))],
                ),
                tr("Emoji, and characters no font on this computer has, can't go into the PDF. Remove or replace them."),
            )
            .with_targets(layout.unprintable_targets.clone()),
        );
    }
    if layout.pages > MAX_PAGES {
        report.hints.push(Finding::new(
            Rule::TooManyPages,
            trn(
                layout.pages as u64,
                "The resume runs to {count} page",
                "The resume runs to {count} pages",
                &[],
            ),
            tr("Most readers stop after two. Hide the oldest entries, or use Fit to the job."),
        ));
    }
    if !layout.overflowing_fields.is_empty() {
        let n = layout.overflowing_fields.len();
        report.hints.push(
            Finding::new(
                Rule::OverflowingText,
                trn(
                    n as u64,
                    "{count} text is wider than the page",
                    "{count} texts are wider than the page",
                    &[],
                ),
                tr("A long link or an unbroken word runs past the margin. Shorten it."),
            )
            .with_targets(
                layout
                    .overflowing_fields
                    .iter()
                    .cloned()
                    .map(Target::Field)
                    .collect(),
            ),
        );
    }
    report.refresh();
}
