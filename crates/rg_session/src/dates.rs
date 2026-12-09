//! Dates as a person types them: "mar 21", "3/2021", "now", or a month picked and a year typed,
//! and why a text is not stored.

use rg_i18n::tr;
use rg_model::{DateEnd, DateError, DateInput, DateRange, ParseError, PartialDate, parse_date};

use crate::intent::DateField;

/// Why a typed date is not stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum DateProblem {
    /// "now" was typed for a start.
    #[error("{}", tr("A job cannot start \"now\". Type the month and year."))]
    StartsNow,
    /// The year is not four digits from 1900 to 2100.
    #[error("{}", tr("Type the year with four digits, from 1900 to 2100."))]
    Year,
    /// The text is not a date at all.
    #[error("{}", tr("Type a date like \"mar 21\", \"3/2021\" or \"2021\"."))]
    NotADate,
    /// The end would come before the start.
    #[error("{}", tr("The end cannot come before the start."))]
    EndBeforeStart,
}

/// Reads what was typed for the start or the end of an entry's dates, `today` being the month
/// two-digit years are read against. An empty text is no date (`None`); "now" means the end
/// has not come yet and is refused for a start.
pub fn read_date(
    field: DateField,
    text: &str,
    today: PartialDate,
) -> Result<Option<DateInput>, DateProblem> {
    if text.trim().is_empty() {
        return Ok(None);
    }
    match parse_date(text, today) {
        Ok(DateInput::Present) if field == DateField::Start => Err(DateProblem::StartsNow),
        Ok(input) => Ok(Some(input)),
        Err(ParseError::InvalidYear(_)) => Err(DateProblem::Year),
        Err(ParseError::UnrecognizedDate(typed)) if typed.bytes().all(|b| b.is_ascii_digit()) => {
            Err(DateProblem::Year)
        }
        Err(_) => Err(DateProblem::NotADate),
    }
}

/// Reads a start and an end typed side by side into the dates of an entry, as [`read_date`]
/// reads each: an empty text leaves that date out, "now" only ends a range, and the end cannot
/// come before the start.
pub fn read_dates(start: &str, end: &str, today: PartialDate) -> Result<DateRange, DateProblem> {
    let start = match read_date(DateField::Start, start, today)? {
        Some(DateInput::Date(date)) => Some(date),
        Some(DateInput::Present) => return Err(DateProblem::StartsNow),
        None => None,
    };
    let end = match read_date(DateField::End, end, today)? {
        Some(DateInput::Date(date)) => DateEnd::Date(date),
        Some(DateInput::Present) => DateEnd::Present,
        None => DateEnd::None,
    };
    let range = DateRange { start, end };
    range.validate().map_err(|error| match error {
        DateError::EndBeforeStart => DateProblem::EndBeforeStart,
        DateError::InvalidMonth => DateProblem::NotADate,
    })?;
    Ok(range)
}

/// The texts that [`read_dates`] reads back into `dates`: "3/2021" or "2021" for a date, "now"
/// for an end that has not come.
pub fn dates_text(dates: &DateRange) -> (String, String) {
    let text = |date: &PartialDate| date_text(date.month, &date.year.to_string());
    let start = dates.start.as_ref().map_or_else(String::new, text);
    let end = match &dates.end {
        DateEnd::None => String::new(),
        DateEnd::Date(date) => text(date),
        DateEnd::Present => "now".to_owned(),
    };
    (start, end)
}

/// The text a month picked from a list and the year field make together: a four-digit year
/// with the month (`3/2021`, or `2021` without a month). Anything else typed into the year
/// field is passed on as typed, so a whole date ("mar 21", "now") can be typed there and a
/// year of another length is refused by [`read_date`].
pub fn date_text(month: Option<u8>, year: &str) -> String {
    let year = year.trim();
    let four_digits = year.len() == 4 && year.bytes().all(|b| b.is_ascii_digit());
    match month {
        Some(month) if four_digits => format!("{month}/{year}"),
        _ => year.to_owned(),
    }
}

/// The name of month `month` (1 to 12) in the interface language, like "January".
pub fn month_name(month: u8) -> String {
    match month {
        1 => tr("January"),
        2 => tr("February"),
        3 => tr("March"),
        4 => tr("April"),
        5 => tr("May"),
        6 => tr("June"),
        7 => tr("July"),
        8 => tr("August"),
        9 => tr("September"),
        10 => tr("October"),
        11 => tr("November"),
        _ => tr("December"),
    }
    .into_owned()
}

/// The short name of month `month` (1 to 12) in the interface language, like "Jan".
pub fn short_month_name(month: u8) -> String {
    match month {
        1 => tr("Jan"),
        2 => tr("Feb"),
        3 => tr("Mar"),
        4 => tr("Apr"),
        // The key has a space: "May" is also the full name of the month.
        5 => tr("May "),
        6 => tr("Jun"),
        7 => tr("Jul"),
        8 => tr("Aug"),
        9 => tr("Sep"),
        10 => tr("Oct"),
        11 => tr("Nov"),
        _ => tr("Dec"),
    }
    .trim()
    .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TODAY: PartialDate = PartialDate {
        year: 2026,
        month: Some(12),
    };

    fn date(year: u16, month: Option<u8>) -> DateInput {
        DateInput::Date(PartialDate { year, month })
    }

    #[test]
    fn typed_dates_are_read_in_every_accepted_form() {
        let start = |text| read_date(DateField::Start, text, TODAY);
        assert_eq!(start("mar 21"), Ok(Some(date(2021, Some(3)))));
        assert_eq!(start("3/2021"), Ok(Some(date(2021, Some(3)))));
        assert_eq!(start("2019"), Ok(Some(date(2019, None))));
        assert_eq!(start("  "), Ok(None));
    }

    #[test]
    fn now_ends_a_range_but_cannot_start_one() {
        assert_eq!(
            read_date(DateField::End, "now", TODAY),
            Ok(Some(DateInput::Present))
        );
        assert_eq!(
            read_date(DateField::Start, "now", TODAY),
            Err(DateProblem::StartsNow)
        );
    }

    #[test]
    fn a_year_that_is_not_four_digits_in_range_is_refused() {
        for year in ["21", "202", "20211", "1850", "2200", "3/1899"] {
            assert_eq!(
                read_date(DateField::Start, year, TODAY),
                Err(DateProblem::Year),
                "{year}"
            );
        }
        assert_eq!(
            read_date(DateField::Start, "soon", TODAY),
            Err(DateProblem::NotADate)
        );
    }

    #[test]
    fn a_start_and_an_end_are_read_together_and_kept_in_order() {
        let range = read_dates("mar 2021", "now", TODAY).unwrap();
        assert_eq!(
            range.start,
            Some(PartialDate {
                year: 2021,
                month: Some(3)
            })
        );
        assert_eq!(range.end, DateEnd::Present);
        assert_eq!(read_dates("now", "", TODAY), Err(DateProblem::StartsNow));
        assert_eq!(
            read_dates("2021", "2019", TODAY),
            Err(DateProblem::EndBeforeStart)
        );
        assert_eq!(read_dates("2021", "98", TODAY), Err(DateProblem::Year));
        assert_eq!(read_dates("", "", TODAY).unwrap(), DateRange::default());
    }

    #[test]
    fn dates_read_back_from_their_text() {
        let range = read_dates("3/2021", "now", TODAY).unwrap();
        let (start, end) = dates_text(&range);
        assert_eq!((start.as_str(), end.as_str()), ("3/2021", "now"));
        assert_eq!(read_dates(&start, &end, TODAY), Ok(range));
    }

    #[test]
    fn a_picked_month_joins_a_four_digit_year_only() {
        assert_eq!(date_text(Some(3), "2021"), "3/2021");
        assert_eq!(date_text(None, " 2021 "), "2021");
        assert_eq!(date_text(Some(3), "21"), "21");
        assert_eq!(date_text(Some(3), "mar 21"), "mar 21");
        assert_eq!(date_text(Some(3), ""), "");
    }
}
