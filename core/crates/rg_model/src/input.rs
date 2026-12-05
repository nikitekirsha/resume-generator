//! Parsing and formatting of values typed into small pickers.

use crate::date::PartialDate;
use crate::error::ParseError;

/// What a typed date means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateInput {
    /// A year, with a month when one was typed.
    Date(PartialDate),
    /// "now", "present" or "today": a range that has not ended.
    Present,
}

const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

/// Parses a typed date. Accepted forms, in any letter case:
/// `mar 21`, `Mar 2021`, `march 2021`, `3/21`, `3/2021`, `03.2021`, `2021-03`, `2021`, and
/// `now` / `present` / `today` for [`DateInput::Present`]. Separators are spaces, `/`, `.`, `-`
/// and `,`. Month names are English, in full or as three letters.
///
/// A two-digit year `yy` is read as 20yy when `yy` is at most the last two digits of the year of
/// `today` plus five, and as 19yy otherwise: in 2026, `31` is 2031 and `32` is 1932. Four-digit
/// years must be 1900..=2100. A bare two-digit number is not a date.
pub fn parse_date(input: &str, today: PartialDate) -> Result<DateInput, ParseError> {
    let text = input.trim().to_lowercase();
    if text.is_empty() {
        return Err(ParseError::EmptyDate);
    }
    if matches!(text.as_str(), "now" | "present" | "today") {
        return Ok(DateInput::Present);
    }
    let unrecognized = || ParseError::UnrecognizedDate(input.trim().to_owned());
    let parts: Vec<&str> = text
        .split([' ', '/', '.', '-', ','])
        .filter(|p| !p.is_empty())
        .collect();
    let (month, year) = match parts.as_slice() {
        [year] if is_digits(year) && year.len() == 4 => (None, parse_year(year, today)?),
        [first, second] if is_digits(first) && first.len() == 4 && is_digits(second) => {
            (Some(parse_month(second)?), parse_year(first, today)?)
        }
        [first, second] => (Some(parse_month(first)?), parse_year(second, today)?),
        _ => return Err(unrecognized()),
    };
    Ok(DateInput::Date(PartialDate { year, month }))
}

/// A phone number as it is printed on a resume: international format with the country code and
/// the national grouping ("+4915123456789" becomes "+49 1512 3456789").
///
/// The number is stored as E.164. Text that is not a number the `phonenumber` crate can parse
/// comes back unchanged, so a typo never makes the page lose the contact.
pub fn format_phone_international(e164: &str) -> String {
    phonenumber::parse(None, e164).map_or_else(
        |_| e164.to_owned(),
        |number| {
            number
                .format()
                .mode(phonenumber::Mode::International)
                .to_string()
        },
    )
}

/// The international calling code of a number stored as E.164 ("+4915123456789" is 49), or
/// `None` for text that is not a number the `phonenumber` crate can parse.
pub fn phone_calling_code(e164: &str) -> Option<u16> {
    phonenumber::parse(None, e164)
        .ok()
        .map(|number| number.code().value())
}

/// A phone number as typed: how to show it, and what to store when it is a number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhoneInput {
    /// What the field shows: the international format once the text is a valid number, the
    /// text as typed before that.
    pub display: String,
    /// The number in E.164 form, `None` while the text is not a valid number.
    pub number: Option<String>,
    /// The ISO 3166 region the number belongs to, when known.
    pub region: Option<String>,
}

/// Reads a phone number typed into the contact field. A number that starts with `+` carries its
/// own country; any other is read in `region` (an ISO 3166 code such as `DE`: "0151 2345 6789"
/// is a German number there). Text that is not a valid number is returned as typed, with no
/// number, so the field never loses what the person is writing.
pub fn parse_phone_input(text: &str, region: Option<&str>) -> PhoneInput {
    let typed = || PhoneInput {
        display: text.to_owned(),
        number: None,
        region: None,
    };
    let default =
        region.and_then(|code| code.to_uppercase().parse::<phonenumber::country::Id>().ok());
    let Ok(number) = phonenumber::parse(default, text.trim()) else {
        return typed();
    };
    if !phonenumber::is_valid(&number) {
        return typed();
    }
    PhoneInput {
        display: number
            .format()
            .mode(phonenumber::Mode::International)
            .to_string(),
        number: Some(number.format().mode(phonenumber::Mode::E164).to_string()),
        region: number.country().id().map(|id| format!("{id:?}")),
    }
}

/// Whether `text` is an email address: `name@host.tld` with no spaces.
pub fn is_email_address(text: &str) -> bool {
    let Some((local, domain)) = text.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && !domain.contains('@')
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !text.contains(char::is_whitespace)
        && local
            .chars()
            .all(|c| c.is_alphanumeric() || "._%+-".contains(c))
        && domain
            .chars()
            .all(|c| c.is_alphanumeric() || ".-".contains(c))
}

/// Whether `text` is a web address: a host with a dot and a top-level domain of letters,
/// with or without a scheme and a path (`github.com/alex`, `https://alex.dev`).
pub fn is_web_address(text: &str) -> bool {
    let text = text.trim();
    if text.contains(char::is_whitespace) {
        return false;
    }
    let lower = text.to_lowercase();
    let rest = ["https://", "http://"]
        .iter()
        .find_map(|scheme| lower.strip_prefix(scheme))
        .unwrap_or(&lower);
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = host.split_once(':').map_or(host, |(host, _)| host);
    if host.contains('@') {
        return false;
    }
    let labels: Vec<&str> = host.split('.').collect();
    let Some(tld) = labels.last() else {
        return false;
    };
    labels.len() >= 2
        && tld.chars().count() >= 2
        && tld.chars().all(char::is_alphabetic)
        && labels
            .iter()
            .all(|l| !l.is_empty() && l.chars().all(|c| c.is_alphanumeric() || c == '-'))
}

fn is_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

fn parse_month(s: &str) -> Result<u8, ParseError> {
    let invalid = || ParseError::InvalidMonth(s.to_owned());
    if is_digits(s) {
        return s
            .parse::<u8>()
            .ok()
            .filter(|m| (1..=12).contains(m))
            .ok_or_else(invalid);
    }
    let position = MONTHS
        .iter()
        .position(|name| *name == s || (s.len() == 3 && name.starts_with(s)))
        .ok_or_else(invalid)?;
    u8::try_from(position + 1).map_err(|_| invalid())
}

fn parse_year(s: &str, today: PartialDate) -> Result<u16, ParseError> {
    let invalid = || ParseError::InvalidYear(s.to_owned());
    if !is_digits(s) {
        return Err(invalid());
    }
    let value: u16 = s.parse().map_err(|_| invalid())?;
    match s.len() {
        2 => Ok(if value <= today.year % 100 + 5 {
            2000 + value
        } else {
            1900 + value
        }),
        4 if (1900..=2100).contains(&value) => Ok(value),
        _ => Err(invalid()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TODAY: PartialDate = PartialDate {
        year: 2026,
        month: Some(11),
    };

    #[allow(clippy::unnecessary_wraps)] // the table's expected values are `Result`s
    fn date(year: u16, month: Option<u8>) -> Result<DateInput, ParseError> {
        Ok(DateInput::Date(PartialDate { year, month }))
    }

    #[test]
    fn a_national_number_is_read_in_the_region_and_shown_internationally() {
        let input = parse_phone_input("0151 23456789", Some("DE"));
        assert_eq!(input.number.as_deref(), Some("+4915123456789"));
        assert_eq!(input.display, "+49 1512 3456789");
        assert_eq!(input.region.as_deref(), Some("DE"));
    }

    #[test]
    fn a_number_with_a_country_code_ignores_the_region() {
        let input = parse_phone_input("+44 20 7946 0958", Some("DE"));
        assert_eq!(input.number.as_deref(), Some("+442079460958"));
        assert_eq!(input.region.as_deref(), Some("GB"));
    }

    #[test]
    fn text_that_is_not_a_number_stays_as_typed() {
        let input = parse_phone_input("0151 2", Some("DE"));
        assert_eq!(input.display, "0151 2");
        assert_eq!(input.number, None);
    }

    #[test]
    fn accepted_forms_parse_to_year_and_month() {
        let cases = [
            ("mar 21", date(2021, Some(3))),
            ("Mar 2021", date(2021, Some(3))),
            ("march 2021", date(2021, Some(3))),
            ("MARCH 2021", date(2021, Some(3))),
            ("3/21", date(2021, Some(3))),
            ("3/2021", date(2021, Some(3))),
            ("03.2021", date(2021, Some(3))),
            ("2021-03", date(2021, Some(3))),
            ("2021-3", date(2021, Some(3))),
            ("  sep, 2016 ", date(2016, Some(9))),
            ("dec 99", date(1999, Some(12))),
            ("2021", date(2021, None)),
            ("1999", date(1999, None)),
            ("now", Ok(DateInput::Present)),
            ("Present", Ok(DateInput::Present)),
            ("TODAY", Ok(DateInput::Present)),
        ];
        for (input, expected) in cases {
            assert_eq!(parse_date(input, TODAY), expected, "{input}");
        }
    }

    #[test]
    fn two_digit_years_switch_century_five_years_after_today() {
        let cases = [
            ("1/00", 2000),
            ("1/31", 2031),
            ("1/32", 1932),
            ("1/99", 1999),
        ];
        for (input, year) in cases {
            assert_eq!(parse_date(input, TODAY), date(year, Some(1)), "{input}");
        }
        let early = PartialDate {
            year: 2003,
            month: None,
        };
        assert_eq!(parse_date("1/08", early), date(2008, Some(1)));
        assert_eq!(parse_date("1/09", early), date(1909, Some(1)));
    }

    #[test]
    fn inputs_that_are_not_dates_are_rejected() {
        let cases = [
            ("", ParseError::EmptyDate),
            ("   ", ParseError::EmptyDate),
            ("hello", ParseError::UnrecognizedDate("hello".into())),
            ("21", ParseError::UnrecognizedDate("21".into())),
            ("mar", ParseError::UnrecognizedDate("mar".into())),
            ("1/2/2021", ParseError::UnrecognizedDate("1/2/2021".into())),
            ("13/2021", ParseError::InvalidMonth("13".into())),
            ("0/21", ParseError::InvalidMonth("0".into())),
            ("foo 2021", ParseError::InvalidMonth("foo".into())),
            ("marc 2021", ParseError::InvalidMonth("marc".into())),
            ("März 2021", ParseError::InvalidMonth("märz".into())),
            ("mar 202", ParseError::InvalidYear("202".into())),
            ("3/1899", ParseError::InvalidYear("1899".into())),
            ("1850", ParseError::InvalidYear("1850".into())),
            ("mar 2021x", ParseError::InvalidYear("2021x".into())),
            ("2021 mar", ParseError::InvalidMonth("2021".into())),
        ];
        for (input, expected) in cases {
            assert_eq!(parse_date(input, TODAY), Err(expected), "{input}");
        }
    }

    #[test]
    fn phone_numbers_print_in_international_format() {
        let cases = [
            ("+4915123456789", "+49 1512 3456789"),
            ("+16502530000", "+1 650-253-0000"),
            ("+442079460958", "+44 20 7946 0958"),
        ];
        for (e164, expected) in cases {
            assert_eq!(format_phone_international(e164), expected, "{e164}");
        }
    }

    #[test]
    fn the_calling_code_is_read_from_the_number() {
        assert_eq!(phone_calling_code("+4915123456789"), Some(49));
        assert_eq!(phone_calling_code("+16502530000"), Some(1));
        assert_eq!(phone_calling_code("call me"), None);
    }

    #[test]
    fn text_that_is_not_a_phone_number_is_printed_as_it_is() {
        for text in ["", "call me", "12345"] {
            assert_eq!(format_phone_international(text), text);
        }
    }

    #[test]
    fn email_addresses_need_a_name_a_host_and_no_spaces() {
        assert!(is_email_address("alex@example.com"));
        assert!(is_email_address("a.b+cv@mail.example.de"));
        assert!(!is_email_address("+1 555 010-99999"));
        assert!(!is_email_address("alex@example"));
        assert!(!is_email_address("alex @example.com"));
    }

    #[test]
    fn web_addresses_need_a_host_with_a_top_level_domain() {
        assert!(is_web_address("github.com/alex"));
        assert!(is_web_address("https://t.me/someone"));
        assert!(is_web_address("http://localhost.dev:8080/a"));
        assert!(!is_web_address("+1 555 010-99999"));
        assert!(!is_web_address("alex@example.com"));
        assert!(!is_web_address("github"));
        assert!(!is_web_address("https://"));
    }
}
