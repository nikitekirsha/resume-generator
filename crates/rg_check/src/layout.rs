//! Hints that come from the laid-out pages.

use rg_model::FieldRef;

use rg_i18n::{tr, trn};

use crate::finding::{Finding, Rule, Target};
use crate::report::CheckReport;

/// Pages beyond this many are reported.
const MAX_PAGES: usize = 2;

/// The facts of a layout the check needs. `rg_layout::LayoutReport` has both: build this from its
/// `pages` and `overflowing_fields`. The check does not depend on the layout crate, so it can run
/// (and be tested) without fonts, and the layout can be skipped when only the content is checked.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LayoutFacts {
    /// Number of pages.
    pub pages: usize,
    /// Fields with a word or a contact wider than its line.
    pub overflowing_fields: Vec<FieldRef>,
}

/// Adds the page-count and overflow hints for `layout` to `report` and recomputes its score.
/// Hints from an earlier call are replaced, so it can be called after every layout.
pub fn check_layout(report: &mut CheckReport, layout: &LayoutFacts) {
    report.remove_rules(&[Rule::TooManyPages, Rule::OverflowingText]);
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
