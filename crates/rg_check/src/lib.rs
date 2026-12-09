//! The screening check: what a screening tool and a recruiter would stumble on in one version of
//! a resume, and how well the version fits a job post.
//!
//! - [`check`] scores a version 0 to 100 and lists errors (they block the PDF), hints and
//!   passes as [`Finding`]s with the texts and jump targets of the inspector.
//! - [`check_layout`] adds the hints that need the laid-out pages.
//! - [`match_job`] extracts the keywords of a job post from the embedded vocabulary and says
//!   which the version has, which only hidden content has and which are missing.
//! - [`fit_to_job`] returns the ops that untick bullets without the job's keywords.
//! - [`search_vocabulary`] suggests terms for tag inputs.
//!
//! The crate reads documents and never changes them; changes come back as ops.

mod address;
mod check;
mod contacts;
mod content;
mod dates;
mod finding;
mod fit;
mod keywords;
mod layout;
mod report;
mod skills;
mod tokens;
mod vocabulary;

pub use check::{RESUME_LANGUAGES, check, check_at, language_name};
pub use content::Place;
pub use finding::{Finding, MissingContact, Rule, Target};
pub use fit::fit_to_job;
pub use keywords::{KeywordHit, KeywordMatch, TitleMatch, match_job};
pub use layout::{LayoutFacts, check_layout};
pub use report::{CheckReport, score_for};
pub use vocabulary::{Category, Suggestion, search_vocabulary, vocabulary_len};

#[cfg(test)]
mod keyword_tests;
#[cfg(test)]
mod rule_tests;
#[cfg(test)]
mod testing;
