//! What the check says: rules, findings and where to jump to.

use rg_model::{FieldRef, NodeId};
use serde::Serialize;

/// Where the interface sends the user when a finding's "Open" button is pressed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    /// A text on the page: the editor focuses it.
    Field(FieldRef),
    /// A node without a text of its own (a contact, an entry, a section, the header, the version
    /// whose "What's included" tree holds the problem).
    Node(NodeId),
}

/// How serious a rule is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    /// Blocks the PDF.
    Error,
    /// Worth fixing; never blocks.
    Hint,
    /// Checked and fine.
    Pass,
}

/// Every rule of the screening check, in the order findings are listed. Each rule's reason is
/// stated on its variant; "research" refers to `docs/research/ats-screening.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Rule {
    /// Error: the header has no name. Every parser and every reader looks for the name first
    /// (research: name present, first line).
    NoName,
    /// Error: the version shows no section; the PDF would be empty.
    NoSections,
    /// Error: an email address that cannot be an address. A form or a parser would drop it.
    InvalidEmail,
    /// Error: a phone number the phone number library cannot parse.
    InvalidPhone,
    /// Error: a contact link or an entry link that is not a web address.
    InvalidLink,

    /// Hint: no email among the contacts. Parsers file contacts by email first.
    NoEmail,
    /// Hint: a phone number without a country code. Research: phone with country code; a number
    /// without one is ambiguous to a recruiter abroad and to form validators.
    PhoneWithoutCountryCode,
    /// Hint: no `LinkedIn` link. Recruiters look for it; it is soft because it is not required.
    NoLinkedIn,
    /// Hint: no headline under the name. Parsers and readers take the headline as the target job
    /// title, and keyword matching compares the job's title with it.
    NoHeadline,
    /// Hint: bullets without a figure. Results with numbers read stronger to people.
    BulletsWithoutNumbers,
    /// Hint: skills that no bullet, description or summary mentions. Skills with no evidence are
    /// what keyword stuffing looks like, and what an interviewer asks about first.
    SkillsOnlyInSkills,
    /// Hint: an experience entry without a complete date range. Research: every job has a
    /// complete date range; parsers build the timeline from it.
    MissingDates,
    /// Hint: a section mixes dates with months and dates with years only. Research: consistent
    /// format across entries.
    InconsistentDateFormats,
    /// Hint: entries are not in reverse chronological order, which is what readers and parsers
    /// expect.
    NotNewestFirst,
    /// Hint: two jobs overlap by more than three months, which reads as a mistake in a timeline.
    OverlappingDates,
    /// Hint: a date lies in the future (an end date, or a start date; the end of an education
    /// entry is allowed, it is an expected graduation).
    FutureDates,
    /// Hint: a shown section has no content; an empty heading confuses parsers and readers.
    EmptySection,
    /// Hint: texts that print in the primary language because this language has none.
    UntranslatedTexts,
    /// Hint: more than two pages. Added by [`check_layout`](crate::check_layout).
    TooManyPages,
    /// Hint: text wider than its line (a long link, an unbroken word). Added by
    /// [`check_layout`](crate::check_layout).
    OverflowingText,
    /// Hint: a photo is shown. Research: no photo by default; many screening systems ignore it
    /// and some employers prefer none.
    PhotoShown,
    /// Hint: bullets longer than 240 characters (about three lines) are skimmed, not read.
    LongBullets,

    /// Pass: text is real text in a single column. Always true: every theme has one column and
    /// the PDF writer embeds text with a text map (research: text layer, single column).
    SelectableText,
    /// Pass: at least one contact was found. Lists what was found.
    ContactsFound,
    /// Pass: dated entries have all dates, in one format, newest first.
    DatesConsistent,
}

impl Rule {
    /// Whether the rule is an error, a hint or a pass.
    pub fn severity(self) -> Severity {
        match self {
            Self::NoName
            | Self::NoSections
            | Self::InvalidEmail
            | Self::InvalidPhone
            | Self::InvalidLink => Severity::Error,
            Self::SelectableText | Self::ContactsFound | Self::DatesConsistent => Severity::Pass,
            _ => Severity::Hint,
        }
    }

    /// Points a hint takes off the score; zero for errors (they cap the score instead) and
    /// passes (they never add).
    pub fn weight(self) -> u32 {
        match self {
            Self::NoEmail => 10,
            Self::MissingDates | Self::TooManyPages => 6,
            Self::UntranslatedTexts => 5,
            Self::PhoneWithoutCountryCode
            | Self::BulletsWithoutNumbers
            | Self::SkillsOnlyInSkills
            | Self::NotNewestFirst
            | Self::FutureDates => 4,
            Self::NoHeadline
            | Self::InconsistentDateFormats
            | Self::OverlappingDates
            | Self::EmptySection
            | Self::OverflowingText
            | Self::PhotoShown => 3,
            Self::NoLinkedIn | Self::LongBullets => 2,
            _ => 0,
        }
    }
}

/// One line of the check: a rule that fired (or passed), what to tell the user and where to go.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    /// The rule.
    pub rule: Rule,
    /// The headline of the card, for example "3 bullets have no numbers".
    pub title: String,
    /// The advice under it; empty for passes.
    pub detail: String,
    /// What the "Open" button jumps to, first target first; empty when there is nothing to open.
    pub targets: Vec<Target>,
}

impl Finding {
    pub(crate) fn new(rule: Rule, title: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            rule,
            title: title.into(),
            detail: detail.into(),
            targets: Vec::new(),
        }
    }

    pub(crate) fn with_targets(mut self, targets: Vec<Target>) -> Self {
        self.targets = targets;
        self
    }
}

/// "1 bullet", "3 bullets".
pub(crate) fn count_of(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}
