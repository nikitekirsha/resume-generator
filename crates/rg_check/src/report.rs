//! The result of the check and its score.

use serde::Serialize;

use crate::finding::{Finding, Rule};

/// The most the hints can take off the score.
const MAX_HINT_PENALTY: u32 = 35;
/// The highest score a resume with errors can have.
const ERROR_CAP: u32 = 60;
/// What each error takes off the cap.
const ERROR_STEP: u32 = 3;

/// The score from the number of errors and the total weight of the hints.
///
/// Without errors it is 100 minus the hints' weights, never below 65 (the penalty is limited to
/// 35 points). Errors cap the score at 60 minus 3 per error, so a resume that cannot be exported
/// is always below any that can, and every further error lowers it. Passes add nothing, so the
/// score only measures what is wrong. The result is a pure function of its two inputs.
pub fn score_for(errors: usize, hint_weight: u32) -> u8 {
    let base = 100 - hint_weight.min(MAX_HINT_PENALTY);
    let score = if errors == 0 {
        base
    } else {
        let errors = u32::try_from(errors).unwrap_or(u32::MAX);
        base.min(ERROR_CAP.saturating_sub(ERROR_STEP.saturating_mul(errors)))
    };
    u8::try_from(score).unwrap_or(100)
}

/// The screening check of one version in one language.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CheckReport {
    /// 0 to 100, see [`score_for`].
    pub score: u8,
    /// Whether the PDF can be exported: there are no errors.
    pub ready: bool,
    /// Problems that block export.
    pub errors: Vec<Finding>,
    /// Things that could be better.
    pub hints: Vec<Finding>,
    /// Things that are fine.
    pub passes: Vec<Finding>,
}

impl CheckReport {
    pub(crate) fn new(errors: Vec<Finding>, hints: Vec<Finding>, passes: Vec<Finding>) -> Self {
        let mut report = Self {
            score: 0,
            ready: true,
            errors,
            hints,
            passes,
        };
        report.refresh();
        report
    }

    /// Orders the findings by rule and recomputes `score` and `ready` from them.
    pub(crate) fn refresh(&mut self) {
        for list in [&mut self.errors, &mut self.hints, &mut self.passes] {
            list.sort_by_key(|f| f.rule);
        }
        self.ready = self.errors.is_empty();
        let weight = self.hints.iter().map(|f| f.rule.weight()).sum();
        self.score = score_for(self.errors.len(), weight);
    }

    pub(crate) fn remove_rules(&mut self, rules: &[Rule]) {
        self.hints.retain(|f| !rules.contains(&f.rule));
    }

    /// The status line of the inspector: "Ready to send" or "Not ready to export".
    pub fn status_title(&self) -> &'static str {
        if self.ready {
            "Ready to send"
        } else {
            "Not ready to export"
        }
    }

    /// The sentence after the status: "Hints, not rules. 2 things could be better." or
    /// "2 errors block the PDF, 3 hints".
    pub fn status_detail(&self) -> String {
        let hints = self.hints.len();
        if self.ready {
            return match hints {
                0 => "Hints, not rules. Nothing to improve.".to_owned(),
                1 => "Hints, not rules. 1 thing could be better.".to_owned(),
                n => format!("Hints, not rules. {n} things could be better."),
            };
        }
        let errors = self.errors.len();
        let errors = if errors == 1 {
            "1 error blocks the PDF".to_owned()
        } else {
            format!("{errors} errors block the PDF")
        };
        match hints {
            0 => errors,
            1 => format!("{errors}, 1 hint"),
            n => format!("{errors}, {n} hints"),
        }
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    #[test]
    fn a_clean_resume_scores_100_and_the_design_examples_score_as_drawn() {
        assert_eq!(score_for(0, 0), 100);
        assert_eq!(score_for(0, 8), 92);
        assert_eq!(score_for(2, 12), 54);
    }

    #[test]
    fn hints_never_take_more_than_their_limit() {
        assert_eq!(score_for(0, 500), 65);
    }

    #[test]
    fn errors_cap_the_score_below_any_resume_without_errors() {
        assert_eq!(score_for(1, 0), 57);
        assert_eq!(score_for(20, 0), 0);
        assert!(score_for(1, 0) < score_for(0, u32::MAX));
    }

    #[test]
    fn more_errors_never_raise_the_score_and_more_hint_weight_never_either() {
        for weight in 0..80 {
            for errors in 0..25 {
                assert!(score_for(errors + 1, weight) <= score_for(errors, weight));
                assert!(score_for(errors, weight + 1) <= score_for(errors, weight));
            }
        }
    }

    #[test]
    fn status_lines_follow_the_design() {
        let finding = |rule| Finding::new(rule, "", "");
        let ready = CheckReport::new(
            vec![],
            vec![finding(Rule::NoEmail), finding(Rule::NoProfileLink)],
            vec![],
        );
        assert_eq!(ready.status_title(), "Ready to send");
        assert_eq!(
            ready.status_detail(),
            "Hints, not rules. 2 things could be better."
        );
        let blocked = CheckReport::new(
            vec![finding(Rule::NoName), finding(Rule::NoSections)],
            vec![
                finding(Rule::NoEmail),
                finding(Rule::NoProfileLink),
                finding(Rule::NoHeadline),
            ],
            vec![],
        );
        assert_eq!(blocked.status_title(), "Not ready to export");
        assert_eq!(blocked.status_detail(), "2 errors block the PDF, 3 hints");
    }
}
