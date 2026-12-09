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
    /// A contact the resume does not have: the editor adds one of this kind.
    NewContact(MissingContact),
}

/// A contact the check asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MissingContact {
    /// An email address.
    Email,
    /// A link to a profile or a portfolio.
    ProfileLink,
}

/// Every rule of the screening check, in the order findings are listed. Each rule's reason is
/// stated on its variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Rule {
    /// Error: the header has no name. Every parser and every reader looks for the name first,
    /// on the first line.
    NoName,
    /// Error: the version shows no section; the PDF would be empty.
    NoSections,
    /// Error: an email address that cannot be an address. A form or a parser would drop it.
    InvalidEmail,
    /// Error: a phone number the phone number library cannot parse.
    InvalidPhone,
    /// Error: a contact link or an entry link that is not a web address.
    InvalidLink,
    /// Error: characters no font can print, an emoji or a script no installed font has. The
    /// page shows them as boxes and the PDF cannot hold them. Added by
    /// [`check_layout`](crate::check_layout).
    UnprintableCharacters,

    /// Hint: no email among the contacts. Parsers file contacts by email first.
    NoEmail,
    /// Hint: a phone number without a country code. A number without one is ambiguous to a recruiter abroad and to form validators.
    PhoneWithoutCountryCode,
    /// Hint: no link at all among the contacts. Recruiters look a candidate up; which profile they
    /// use differs by country (`LinkedIn`, hh.ru, XING), so any profile, code or portfolio link counts.
    NoProfileLink,
    /// Hint: no headline under the name. Parsers and readers take the headline as the target job
    /// title, and keyword matching compares the job's title with it.
    NoHeadline,
    /// Hint: bullets without a figure. Results with numbers read stronger to people.
    BulletsWithoutNumbers,
    /// Hint: skills that no bullet, description or summary mentions. Skills with no evidence are
    /// what keyword stuffing looks like, and what an interviewer asks about first.
    SkillsOnlyInSkills,
    /// Hint: an experience entry without a complete date range. Parsers build the timeline
    /// from the date ranges.
    MissingDates,
    /// Hint: a section mixes dates with months and dates with years only, which
    /// reads as careless.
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
    /// Hint: a photo is shown. Many screening systems ignore it
    /// and some employers prefer none.
    PhotoShown,
    /// Hint: bullets longer than 240 characters (about three lines) are skimmed, not read.
    LongBullets,

    /// Pass: text is real text in a single column. Always true: every theme has one column and
    /// the PDF writer embeds text with a text map.
    SelectableText,
    /// Pass: at least one contact was found. Lists what was found.
    ContactsFound,
    /// Pass: dated entries have all dates, in one format, newest first.
    DatesConsistent,
}

impl Rule {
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
            Self::NoProfileLink | Self::LongBullets => 2,
            _ => 0,
        }
    }
}

impl Rule {
    /// Whether the problem is something missing (a name, a contact, dates, a section's content),
    /// so that the finding's button adds it rather than opens what is there.
    pub fn adds_missing(self) -> bool {
        matches!(
            self,
            Self::NoName
                | Self::NoHeadline
                | Self::NoEmail
                | Self::NoProfileLink
                | Self::MissingDates
                | Self::EmptySection
        )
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
