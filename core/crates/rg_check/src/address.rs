//! Whether an email address, a web address and a phone number can be what they claim to be.
//!
//! The checks are deliberately lenient: they reject text a parser or a form would certainly not
//! accept, and let unusual but possible addresses through.

use phonenumber::country;

/// An email address: one `@`, a local part without spaces, and a domain of dotted labels with a
/// top-level domain of at least two letters.
pub(crate) fn is_valid_email(address: &str) -> bool {
    let address = address.trim();
    let Some((local, domain)) = address.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && !local
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || c == '@')
        && is_valid_host(domain)
}

/// A web address as typed on a resume: optional `http://` or `https://`, then a host with a dot
/// (`linkedin.com/in/alex`), an optional port, path, query and fragment, without spaces.
pub(crate) fn is_valid_url(url: &str) -> bool {
    let url = url.trim();
    if url.is_empty() || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    let rest = ["https://", "http://"]
        .iter()
        .find_map(|scheme| {
            url.get(..scheme.len())
                .filter(|head| head.eq_ignore_ascii_case(scheme))
                .map(|_| &url[scheme.len()..])
        })
        .unwrap_or(url);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = match authority.rsplit_once(':') {
        Some((name, port)) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => name,
        Some(_) => return false,
        None => authority,
    };
    is_valid_host(host)
}

fn is_valid_host(host: &str) -> bool {
    let labels: Vec<&str> = host.split('.').collect();
    labels.len() >= 2
        && labels.iter().all(|label| {
            !label.is_empty()
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label.chars().all(|c| c.is_alphanumeric() || c == '-')
        })
        && labels
            .last()
            .is_some_and(|tld| tld.chars().count() >= 2 && tld.chars().all(char::is_alphabetic))
}

/// What the check finds out about a stored phone number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PhoneState {
    /// A number with a country code that parses.
    Good,
    /// Written without a country code (the number does not start with `+`); fine for a human, but
    /// ambiguous abroad. Includes numbers that parse with the stored region.
    NoCountryCode,
    /// Cannot be a phone number.
    Invalid,
}

/// Classifies `number`, stored as E.164 with an optional ISO 3166 `region`.
pub(crate) fn phone_state(number: &str, region: Option<&str>) -> PhoneState {
    let number = number.trim();
    if number.starts_with('+') {
        return if phonenumber::parse(None, number).is_ok() {
            PhoneState::Good
        } else {
            PhoneState::Invalid
        };
    }
    let digits = number.chars().filter(char::is_ascii_digit).count();
    if digits < 5 {
        return PhoneState::Invalid;
    }
    match region.and_then(|r| r.parse::<country::Id>().ok()) {
        Some(id) if phonenumber::parse(Some(id), number).is_err() => PhoneState::Invalid,
        _ => PhoneState::NoCountryCode,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_that_cannot_be_emails_are_rejected() {
        for good in [
            "alex.morgan@example.com",
            "a+tag@mail.example.co.uk",
            " a@b.io ",
        ] {
            assert!(is_valid_email(good), "{good}");
        }
        for bad in [
            "",
            "alex",
            "alex@",
            "@example.com",
            "alex@example",
            "a b@example.com",
            "a@@b.com",
            "a@exa mple.com",
            "a@example.c",
            "a@-example.com",
            "a@example..com",
        ] {
            assert!(!is_valid_email(bad), "{bad}");
        }
    }

    #[test]
    fn web_addresses_are_accepted_with_or_without_a_scheme() {
        for good in [
            "linkedin.com/in/alexmorgan",
            "https://github.com/amorgan",
            "HTTP://Example.org/a?b=c#d",
            "example.com:8080/x",
            "https://www.example.co.uk",
        ] {
            assert!(is_valid_url(good), "{good}");
        }
        for bad in [
            "",
            "linkedin",
            "localhost",
            "ftp://example.com",
            "mailto:a@b.com",
            "exa mple.com",
            "https://",
            "example.com:abc",
            "https://.com",
        ] {
            assert!(!is_valid_url(bad), "{bad}");
        }
    }

    #[test]
    fn phone_numbers_are_classified_by_country_code_and_parseability() {
        assert_eq!(phone_state("+4915123456789", Some("DE")), PhoneState::Good);
        assert_eq!(phone_state("+16502530000", None), PhoneState::Good);
        assert_eq!(
            phone_state("015123456789", Some("DE")),
            PhoneState::NoCountryCode
        );
        assert_eq!(phone_state("015123456789", None), PhoneState::NoCountryCode);
        assert_eq!(phone_state("+49", None), PhoneState::Invalid);
        assert_eq!(phone_state("call me", Some("DE")), PhoneState::Invalid);
        assert_eq!(phone_state("123", None), PhoneState::Invalid);
        assert_eq!(phone_state("", None), PhoneState::Invalid);
    }
}
