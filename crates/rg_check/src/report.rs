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
        self.errors.retain(|f| !rules.contains(&f.rule));
        self.hints.retain(|f| !rules.contains(&f.rule));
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
}
