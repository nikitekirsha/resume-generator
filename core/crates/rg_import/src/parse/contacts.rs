//! Emails, phone numbers, links and places in the contact lines of a header.

use phonenumber::country::Id as Region;
use rg_model::LinkKind;

use super::util::{split_label, split_outside_brackets, word_count};

/// A contact as read from text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ParsedContact {
    Location(String),
    Email(String),
    Phone {
        /// E.164.
        number: String,
        region: Option<String>,
    },
    Link {
        kind: LinkKind,
        url: String,
    },
}

/// Where a phone number without a country code is assumed to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PhoneRegion {
    Germany,
    Russia,
    /// English text: the United States, then the United Kingdom.
    English,
}

/// What a contact line held.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct ContactLine {
    pub contacts: Vec<ParsedContact>,
    /// Pieces that looked like a contact but could not be read (a phone number that is not one).
    pub unread: Vec<String>,
}

const STRONG_SEPARATORS: &[char] = &[
    '|', '\u{b7}', '\u{2022}', '\t', ';', '\u{2023}', '\u{2219}', '\u{25cf}',
];

const LABELS: &[&str] = &[
    "email",
    "e-mail",
    "mail",
    "e-mail address",
    "tel",
    "tel.",
    "phone",
    "mobile",
    "mob",
    "cell",
    "telefon",
    "handy",
    "телефон",
    "тел",
    "почта",
    "linkedin",
    "github",
    "web",
    "website",
    "homepage",
    "portfolio",
    "url",
    "address",
    "adresse",
    "адрес",
    "location",
    "xing",
    "telegram",
];

const TLDS: &[&str] = &[
    "com", "org", "net", "io", "dev", "de", "ru", "co", "me", "app", "ai", "eu", "uk", "us",
    "info", "tech", "ch", "at", "fr", "nl", "pro", "xyz", "blog", "site", "online", "page",
    "cloud", "design", "work", "su", "ua", "by", "kz", "es", "it", "pl", "se", "no", "dk", "fi",
    "cz", "ca", "au", "in", "jp", "cn",
];

fn is_email(text: &str) -> bool {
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

/// A link written with a scheme, with `www.`, or as a host with a known ending.
fn is_link(text: &str) -> bool {
    if text.contains(char::is_whitespace) || text.contains('@') {
        return false;
    }
    let lower = text.to_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("www.") {
        return true;
    }
    let host = lower.split(['/', '?', '#']).next().unwrap_or_default();
    let mut labels = host.rsplit('.');
    let tld = labels.next().unwrap_or_default();
    // "ASP.NET" is a product, not a host.
    let written_tld = text
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default()
        .rsplit('.')
        .next()
        .unwrap_or_default();
    if written_tld.chars().any(char::is_uppercase) {
        return false;
    }
    host.contains('.')
        && !host.starts_with('.')
        && !host.ends_with('.')
        && TLDS.contains(&tld)
        && labels.clone().next().is_some()
        && labels.all(|l| !l.is_empty() && l.chars().all(|c| c.is_alphanumeric() || c == '-'))
}

fn link_kind(url: &str) -> LinkKind {
    let lower = url.to_lowercase();
    let host = lower
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_start_matches("www.");
    if host.starts_with("linkedin.") {
        LinkKind::LinkedIn
    } else if host.starts_with("github.") {
        LinkKind::GitHub
    } else {
        LinkKind::Website
    }
}

/// Reads a phone number; `None` when the text is not a valid number.
fn parse_phone(text: &str, region: PhoneRegion) -> Option<ParsedContact> {
    let digits = text.chars().filter(char::is_ascii_digit).count();
    let allowed = text
        .chars()
        .all(|c| c.is_ascii_digit() || " +-()./\u{2013}".contains(c));
    if !(7..=15).contains(&digits) || !allowed {
        return None;
    }
    let text = match text.strip_prefix("00") {
        Some(rest) => format!("+{rest}"),
        None => text.to_owned(),
    };
    let regions: &[Option<Region>] = match (text.starts_with('+'), region) {
        (true, _) => &[None],
        (false, PhoneRegion::Germany) => &[Some(Region::DE)],
        (false, PhoneRegion::Russia) => &[Some(Region::RU)],
        (false, PhoneRegion::English) => &[Some(Region::US), Some(Region::GB)],
    };
    regions.iter().find_map(|region| {
        let number = phonenumber::parse(*region, &text).ok()?;
        number.is_valid().then(|| ParsedContact::Phone {
            number: number.format().mode(phonenumber::Mode::E164).to_string(),
            region: number.country().id().map(|id| id.as_ref().to_owned()),
        })
    })
}

fn strip_contact_label(piece: &str) -> &str {
    match split_label(piece) {
        Some((label, rest)) if LABELS.contains(&label.to_lowercase().as_str()) => rest,
        _ => piece,
    }
}

fn read_piece(piece: &str, region: PhoneRegion, out: &mut ContactLine) -> bool {
    let piece = strip_contact_label(piece)
        .trim()
        .trim_matches(|c: char| matches!(c, '<' | '>' | ',' | ';'));
    if piece.is_empty() {
        return true;
    }
    if is_email(piece) {
        out.contacts.push(ParsedContact::Email(piece.to_owned()));
    } else if let Some(phone) = parse_phone(piece, region) {
        out.contacts.push(phone);
    } else if is_link(piece) {
        let url = piece.trim_end_matches(['.', ',', ';', ')']);
        out.contacts.push(ParsedContact::Link {
            kind: link_kind(url),
            url: url.to_owned(),
        });
    } else {
        return false;
    }
    true
}

/// Whether `piece` is a contact value of any kind other than a place.
fn is_value(piece: &str, region: PhoneRegion) -> bool {
    let mut scratch = ContactLine::default();
    let value = strip_contact_label(piece).trim();
    !value.is_empty() && read_piece(value, region, &mut scratch) && !scratch.contacts.is_empty()
}

/// Whether a line holds at least one email, phone number or link.
pub(crate) fn has_contact_value(line: &str, region: PhoneRegion) -> bool {
    split_pieces(line).iter().any(|p| is_value(p, region))
}

fn split_pieces(line: &str) -> Vec<String> {
    let mut pieces = Vec::new();
    for part in split_outside_brackets(line, STRONG_SEPARATORS) {
        let by_comma = split_outside_brackets(part, &[',']);
        // "Berlin, Germany" is one place; commas split only between contact values.
        let has_value = by_comma.iter().any(|p| {
            let p = strip_contact_label(p);
            is_email(p) || is_link(p)
        });
        if has_value {
            pieces.extend(by_comma.into_iter().map(str::to_owned));
        } else {
            pieces.push(part.to_owned());
        }
    }
    pieces
}

/// Reads the contacts of one line: values separated by `·`, `|`, tabs, semicolons or commas.
/// A piece that is not an email, phone number or link is a place when it is short and has no
/// digits.
pub(crate) fn parse_contact_line(line: &str, region: PhoneRegion) -> ContactLine {
    let mut out = ContactLine::default();
    for piece in split_pieces(line) {
        if read_piece(&piece, region, &mut out) {
            continue;
        }
        let value = strip_contact_label(&piece).trim();
        let digits = value.chars().filter(char::is_ascii_digit).count();
        if word_count(value) <= 6 && digits == 0 && value.chars().any(char::is_alphabetic) {
            out.contacts.push(ParsedContact::Location(value.to_owned()));
        } else if value.chars().filter(char::is_ascii_digit).count() >= 5 && word_count(value) <= 6
        {
            // A postal address or a number that is not valid.
            if digits >= 7 && !value.chars().any(char::is_alphabetic) {
                out.unread.push(value.to_owned());
            } else {
                out.contacts.push(ParsedContact::Location(value.to_owned()));
            }
        } else {
            out.unread.push(value.to_owned());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const REGION: PhoneRegion = PhoneRegion::Germany;

    #[test]
    fn a_contact_line_gives_place_email_phone_and_links() {
        let line = parse_contact_line(
            "Berlin, Germany \u{b7} alex.morgan@example.com \u{b7} +49 1512 3456789 \u{b7} linkedin.com/in/alexmorgan \u{b7} github.com/amorgan",
            REGION,
        );
        assert_eq!(
            line.contacts,
            [
                ParsedContact::Location("Berlin, Germany".to_owned()),
                ParsedContact::Email("alex.morgan@example.com".to_owned()),
                ParsedContact::Phone {
                    number: "+4915123456789".to_owned(),
                    region: Some("DE".to_owned())
                },
                ParsedContact::Link {
                    kind: LinkKind::LinkedIn,
                    url: "linkedin.com/in/alexmorgan".to_owned()
                },
                ParsedContact::Link {
                    kind: LinkKind::GitHub,
                    url: "github.com/amorgan".to_owned()
                },
            ]
        );
        assert_eq!(line.unread, Vec::<String>::new());
    }

    #[test]
    fn labels_and_commas_between_values_are_understood() {
        let line = parse_contact_line(
            "Email: a@b.de, Tel.: 0151 23456789, www.example.dev",
            REGION,
        );
        assert_eq!(line.contacts.len(), 3);
        assert!(matches!(line.contacts[1], ParsedContact::Phone { .. }));
    }

    #[test]
    fn product_names_with_a_dot_are_not_links() {
        assert!(!is_link("Node.js"));
        assert!(!is_link("ASP.NET"));
        assert!(is_link("alexmorgan.dev"));
        assert!(is_link("https://example.com/a"));
    }

    #[test]
    fn a_number_that_is_not_valid_is_left_unread() {
        let line = parse_contact_line("+49 12", REGION);
        assert_eq!(line.contacts, vec![]);
        assert_eq!(line.unread.len(), 1);
    }

    #[test]
    fn numbers_without_a_country_code_use_the_region_of_the_text() {
        let line = parse_contact_line("0151 23456789", REGION);
        assert_eq!(
            line.contacts,
            [ParsedContact::Phone {
                number: "+4915123456789".to_owned(),
                region: Some("DE".to_owned())
            }]
        );
    }
}
