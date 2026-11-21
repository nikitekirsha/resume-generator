//! Partial dates and date ranges of entries.

use serde::{Deserialize, Serialize};

/// Why a date or range cannot be stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum DateError {
    /// The month is not between 1 and 12.
    #[error("the month must be between 1 and 12")]
    InvalidMonth,
    /// The end is before the start.
    #[error("the end is before the start")]
    EndBeforeStart,
}

/// A year with an optional month; resumes rarely carry exact days.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartialDate {
    /// Calendar year.
    pub year: u16,
    /// Month 1..=12, or none for a year only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub month: Option<u8>,
}

impl PartialDate {
    /// A date; the month must be 1..=12.
    pub fn new(year: u16, month: Option<u8>) -> Result<Self, DateError> {
        let date = Self { year, month };
        date.validate().map(|()| date)
    }

    /// Checks the month range.
    pub fn validate(&self) -> Result<(), DateError> {
        match self.month {
            Some(m) if !(1..=12).contains(&m) => Err(DateError::InvalidMonth),
            _ => Ok(()),
        }
    }

    /// Whether `self` is not later than `other`. A missing month matches every month of its year.
    pub fn is_not_after(&self, other: &Self) -> bool {
        match (self.year.cmp(&other.year), self.month, other.month) {
            (std::cmp::Ordering::Equal, Some(a), Some(b)) => a <= b,
            (ordering, _, _) => ordering.is_le(),
        }
    }
}

/// How a range ends.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DateEnd {
    /// No end is shown.
    #[default]
    None,
    /// Ended at a date.
    Date(PartialDate),
    /// Still going; printed as "Present".
    Present,
}

/// The dates of an entry.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DateRange {
    /// Start, if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<PartialDate>,
    /// End.
    #[serde(default)]
    pub end: DateEnd,
}

impl DateRange {
    /// Checks months and that the start is not after the end.
    pub fn validate(&self) -> Result<(), DateError> {
        if let Some(start) = &self.start {
            start.validate()?;
        }
        if let DateEnd::Date(end) = &self.end {
            end.validate()?;
            if self.start.is_some_and(|start| !start.is_not_after(end)) {
                return Err(DateError::EndBeforeStart);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: u16, month: Option<u8>) -> PartialDate {
        PartialDate { year, month }
    }

    #[test]
    fn months_outside_one_to_twelve_are_invalid() {
        assert_eq!(
            PartialDate::new(2021, Some(0)),
            Err(DateError::InvalidMonth)
        );
        assert_eq!(
            PartialDate::new(2021, Some(13)),
            Err(DateError::InvalidMonth)
        );
        assert!(PartialDate::new(2021, Some(12)).is_ok());
        assert!(PartialDate::new(2021, None).is_ok());
    }

    #[test]
    fn ranges_require_start_not_after_end() {
        let range = |start, end| DateRange {
            start,
            end: DateEnd::Date(end),
        };
        let cases = [
            (
                range(Some(date(2020, Some(5))), date(2021, Some(1))),
                Ok(()),
            ),
            (
                range(Some(date(2021, Some(1))), date(2021, Some(1))),
                Ok(()),
            ),
            (
                range(Some(date(2021, Some(2))), date(2021, Some(1))),
                Err(DateError::EndBeforeStart),
            ),
            (
                range(Some(date(2022, None)), date(2021, Some(12))),
                Err(DateError::EndBeforeStart),
            ),
            (range(Some(date(2021, Some(12))), date(2021, None)), Ok(())),
            (range(None, date(2021, None)), Ok(())),
        ];
        for (range, expected) in cases {
            assert_eq!(range.validate(), expected, "{range:?}");
        }
    }

    #[test]
    fn open_ranges_are_valid() {
        let start = Some(date(2021, Some(3)));
        assert_eq!(
            DateRange {
                start,
                end: DateEnd::Present
            }
            .validate(),
            Ok(())
        );
        assert_eq!(
            DateRange {
                start,
                end: DateEnd::None
            }
            .validate(),
            Ok(())
        );
    }
}
