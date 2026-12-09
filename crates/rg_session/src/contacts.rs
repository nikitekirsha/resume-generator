//! A contact as the contact popover edits it: its kind and the text typed for it, read into
//! what the document stores.

use std::borrow::Cow;

use rg_i18n::tr;
use rg_model::{
    Contact, LangTag, LinkKind, NodeId, calling_code, format_phone_international, is_email_address,
    is_web_address, leading_calling_code, main_region_of_calling_code, parse_phone_input,
};

use crate::change::Change;
use crate::error::Result;
use crate::intent::{ContactValue, Intent, NewContact, NewContent};
use crate::session::Session;

/// What a contact the popover adds or edits is. Text, such as a place, is added here and then
/// edited on the page like any other text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContactKind {
    /// An email address.
    Email,
    /// A phone number.
    Phone,
    /// A link.
    Link,
    /// Text in the language of the page, such as a city or "open to relocation".
    Text,
}

/// A contact as typed: its kind, the text and, for a phone number without a country code, the
/// region it is read in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContactInput {
    /// The kind.
    pub kind: ContactKind,
    /// What was typed.
    pub value: String,
    /// The region a phone number is read in, an ISO 3166 code such as `DE`.
    pub region: Option<String>,
}

impl ContactInput {
    /// The popover's text for a stored contact: a phone number in international form. `None`
    /// for text, which is edited on the page.
    pub fn of(contact: &Contact) -> Option<Self> {
        let (kind, value, region) = match contact {
            Contact::Location { .. } => return None,
            Contact::Email { address, .. } => (ContactKind::Email, address.clone(), None),
            Contact::Phone { number, region, .. } => (
                ContactKind::Phone,
                format_phone_international(number),
                region.clone(),
            ),
            Contact::Link { url, .. } => (ContactKind::Link, url.clone(), None),
        };
        Some(Self {
            kind,
            value,
            region,
        })
    }

    /// Whether nothing but spaces was typed.
    pub fn is_blank(&self) -> bool {
        self.value.trim().is_empty()
    }

    /// Whether the text is a value of its kind: an email address, a valid phone number, a web
    /// address; any text is text.
    pub fn is_valid(&self) -> bool {
        let value = self.value.trim();
        match self.kind {
            ContactKind::Email => is_email_address(value),
            ContactKind::Phone => parse_phone_input(value, self.region.as_deref())
                .number
                .is_some(),
            ContactKind::Link => is_web_address(value),
            ContactKind::Text => !value.is_empty(),
        }
    }

    /// Why the text is not a value of its kind; `None` when it is one or nothing was typed.
    pub fn problem(&self) -> Option<Cow<'static, str>> {
        if self.is_blank() || self.is_valid() {
            return None;
        }
        Some(match self.kind {
            ContactKind::Email => tr("Not an email address, like name@example.com"),
            ContactKind::Phone => tr("Not a valid phone number"),
            ContactKind::Link => tr("Not a web address, like github.com/name"),
            ContactKind::Text => return None,
        })
    }

    /// The phone number as the field shows it once it is a valid number: in international
    /// form ("0151 23456789" in Germany is "+49 1512 3456789"). `None` for other kinds and
    /// while the text is not a number yet.
    pub fn formatted(&self) -> Option<String> {
        if self.kind != ContactKind::Phone {
            return None;
        }
        let phone = parse_phone_input(&self.value, self.region.as_deref());
        phone.number.map(|_| phone.display)
    }

    /// The country a phone number typed with its calling code names, when it is not the region
    /// already chosen: the number's own country once it is a valid number ("+7 727..." is
    /// Kazakhstan), else the main country of its calling code ("+7 9" is Russia). `None` for
    /// other kinds, for text without `+`, and for a code the chosen region shares.
    pub fn named_region(&self) -> Option<String> {
        if self.kind != ContactKind::Phone {
            return None;
        }
        let chosen = self.region.as_deref();
        let phone = parse_phone_input(self.value.trim(), None);
        let named = if phone.number.is_some() {
            phone.region?
        } else {
            let code = leading_calling_code(&self.value)?;
            if chosen.and_then(calling_code) == Some(code) {
                return None;
            }
            main_region_of_calling_code(code)?.to_owned()
        };
        (!chosen.is_some_and(|chosen| chosen.eq_ignore_ascii_case(&named))).then_some(named)
    }

    /// What was typed, read again as a number of `region`: a number written with the calling
    /// code of the region chosen before loses that code, and the rest is read in `region`.
    /// Text without the old code stays as typed.
    pub fn in_region(&self, region: &str) -> Self {
        let national = (self.kind == ContactKind::Phone)
            .then(|| self.national_text())
            .flatten();
        let value = match national {
            Some(national) => {
                let phone = parse_phone_input(&national, Some(region));
                if phone.number.is_some() {
                    phone.display
                } else {
                    national
                }
            }
            None => self.value.clone(),
        };
        Self {
            kind: self.kind,
            value,
            region: Some(region.to_owned()),
        }
    }

    /// The typed text after the calling code of the chosen region, when it begins with it.
    fn national_text(&self) -> Option<String> {
        let code = self.region.as_deref().and_then(calling_code)?;
        let rest = self.value.trim().strip_prefix('+')?.trim_start();
        let rest = rest.strip_prefix(&code.to_string())?;
        Some(
            rest.trim_start_matches(|c: char| c.is_whitespace() || c == '-')
                .to_owned(),
        )
    }

    /// The contact to add, or `None` while the text is not a value of its kind.
    fn new_contact(&self) -> Option<NewContact> {
        if !self.is_valid() {
            return None;
        }
        let value = self.value.trim().to_owned();
        Some(match self.kind {
            ContactKind::Email => NewContact::Email(value),
            ContactKind::Phone => {
                let phone = parse_phone_input(&value, self.region.as_deref());
                NewContact::Phone {
                    number: phone.number?,
                    region: phone.region,
                }
            }
            ContactKind::Link => NewContact::Link {
                kind: LinkKind::of_url(&value),
                url: value,
            },
            ContactKind::Text => NewContact::Location(value),
        })
    }

    /// The new value of a contact of the same kind.
    fn contact_value(&self) -> Option<ContactValue> {
        Some(match self.new_contact()? {
            NewContact::Email(address) => ContactValue::Email(address),
            NewContact::Phone { number, region } => ContactValue::Phone { number, region },
            NewContact::Link { kind, url } => ContactValue::Link { kind, url },
            NewContact::Location(_) => return None,
        })
    }
}

/// The kind of a stored contact as the popover offers it.
fn kind_of(contact: &Contact) -> ContactKind {
    match contact {
        Contact::Location { .. } => ContactKind::Text,
        Contact::Email { .. } => ContactKind::Email,
        Contact::Phone { .. } => ContactKind::Phone,
        Contact::Link { .. } => ContactKind::Link,
    }
}

/// The country of a resume written in `lang`: the region its tag names (`ru-RU`), or the one
/// country the language belongs to (`ru` is Russia, `ka` Georgia). `None` for languages spoken
/// in many countries, such as English, Spanish or German.
pub fn country_of_language(lang: &LangTag) -> Option<String> {
    let tag = lang.as_str();
    if let Some((_, region)) = tag.split_once('-') {
        return Some(region.to_owned());
    }
    LANGUAGE_COUNTRIES
        .iter()
        .find(|(language, _)| *language == tag)
        .map(|(_, country)| (*country).to_owned())
}

/// Languages spoken mainly in one country, and that country.
const LANGUAGE_COUNTRIES: &[(&str, &str)] = &[
    ("az", "AZ"),
    ("be", "BY"),
    ("bg", "BG"),
    ("bs", "BA"),
    ("cs", "CZ"),
    ("da", "DK"),
    ("et", "EE"),
    ("fi", "FI"),
    ("he", "IL"),
    ("hr", "HR"),
    ("hu", "HU"),
    ("hy", "AM"),
    ("id", "ID"),
    ("is", "IS"),
    ("it", "IT"),
    ("ja", "JP"),
    ("ka", "GE"),
    ("kk", "KZ"),
    ("ko", "KR"),
    ("ky", "KG"),
    ("lt", "LT"),
    ("lv", "LV"),
    ("mk", "MK"),
    ("mn", "MN"),
    ("nb", "NO"),
    ("nn", "NO"),
    ("no", "NO"),
    ("pl", "PL"),
    ("ro", "RO"),
    ("ru", "RU"),
    ("sk", "SK"),
    ("sl", "SI"),
    ("sq", "AL"),
    ("sr", "RS"),
    ("th", "TH"),
    ("tr", "TR"),
    ("uk", "UA"),
    ("uz", "UZ"),
    ("vi", "VN"),
];

impl Session {
    /// The country a phone number of the contact `contact` (a new one when `None`) is read in:
    /// the one stored on it, else the country of the resume's language, else `fallback` (the
    /// region from the settings).
    pub fn phone_region(&self, contact: Option<&NodeId>, fallback: &str) -> String {
        let stored = contact
            .and_then(|id| self.contact(id))
            .and_then(|contact| match contact {
                Contact::Phone { region, .. } => region,
                _ => None,
            });
        stored
            .or_else(|| country_of_language(&self.resume().languages.primary))
            .unwrap_or_else(|| fallback.to_owned())
    }

    /// Stores what the contact popover holds: a new contact at the end of the contact line
    /// when `contact` is `None`, else the contact's new value, or a contact of another kind in
    /// its place. `None` when the text is not a value of its kind; nothing changes then.
    pub fn save_contact(
        &mut self,
        contact: Option<&NodeId>,
        input: &ContactInput,
    ) -> Result<Option<Change>> {
        let stored = contact.and_then(|id| self.contact(id));
        let intent = match (contact, stored) {
            (Some(id), Some(stored)) if kind_of(&stored) == input.kind => {
                input.contact_value().map(|value| Intent::SetContact {
                    contact: id.clone(),
                    value,
                })
            }
            (Some(id), Some(_)) => input.new_contact().map(|with| Intent::ReplaceContact {
                contact: id.clone(),
                with,
            }),
            _ => input.new_contact().map(|contact| Intent::Insert {
                content: NewContent::Contact(contact),
                index: None,
            }),
        };
        intent.map(|intent| self.apply(intent)).transpose()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(kind: ContactKind, value: &str) -> ContactInput {
        ContactInput {
            kind,
            value: value.to_owned(),
            region: Some("DE".to_owned()),
        }
    }

    #[test]
    fn a_link_is_a_linkedin_or_github_profile_by_its_address() {
        let kind = |url: &str| match input(ContactKind::Link, url).new_contact() {
            Some(NewContact::Link { kind, .. }) => kind,
            other => panic!("{other:?}"),
        };
        assert_eq!(kind("linkedin.com/in/alexmorgan"), LinkKind::LinkedIn);
        assert_eq!(kind("https://www.github.com/amorgan"), LinkKind::GitHub);
        assert_eq!(kind("alexmorgan.dev"), LinkKind::Website);
    }

    #[test]
    fn a_phone_is_read_in_its_region_before_it_is_stored() {
        assert_eq!(
            input(ContactKind::Phone, "0151 23456789").new_contact(),
            Some(NewContact::Phone {
                number: "+4915123456789".to_owned(),
                region: Some("DE".to_owned()),
            })
        );
        assert_eq!(
            input(ContactKind::Phone, "0151 2").new_contact(),
            None,
            "a half-typed number is not stored"
        );
    }

    #[test]
    fn a_valid_phone_number_is_shown_in_international_form() {
        assert_eq!(
            input(ContactKind::Phone, "0151 23456789")
                .formatted()
                .as_deref(),
            Some("+49 1512 3456789")
        );
        assert_eq!(input(ContactKind::Phone, "0151").formatted(), None);
        assert_eq!(input(ContactKind::Email, "a@b.example").formatted(), None);
    }

    #[test]
    fn a_value_that_is_not_of_its_kind_says_why_and_a_blank_one_says_nothing() {
        assert!(input(ContactKind::Email, "alex@").problem().is_some());
        assert!(input(ContactKind::Link, "not a link").problem().is_some());
        assert_eq!(input(ContactKind::Email, "  ").problem(), None);
        assert_eq!(input(ContactKind::Email, "a@b.example").problem(), None);
    }

    #[test]
    fn a_stored_phone_shows_in_international_form_and_a_place_has_no_popover() {
        let phone = Contact::Phone {
            id: NodeId::contacts(),
            number: "+4915123456789".to_owned(),
            region: Some("DE".to_owned()),
        };
        let shown = ContactInput::of(&phone).expect("a phone");
        assert_eq!(shown.kind, ContactKind::Phone);
        assert_eq!(shown.value, "+49 1512 3456789");
        let place = Contact::Location {
            id: NodeId::contacts(),
            text: rg_model::Text::default(),
        };
        assert_eq!(ContactInput::of(&place), None);
    }

    fn phone(value: &str, region: &str) -> ContactInput {
        ContactInput {
            kind: ContactKind::Phone,
            value: value.to_owned(),
            region: Some(region.to_owned()),
        }
    }

    #[test]
    fn a_resume_language_names_its_country_when_it_belongs_to_one() {
        let country = |tag: &str| country_of_language(&LangTag::parse(tag).expect("a tag"));
        assert_eq!(country("ru").as_deref(), Some("RU"));
        assert_eq!(country("uk").as_deref(), Some("UA"));
        assert_eq!(country("ka").as_deref(), Some("GE"));
        assert_eq!(country("en-GB").as_deref(), Some("GB"));
        assert_eq!(country("en"), None);
        assert_eq!(country("es"), None);
        assert_eq!(country("de"), None);
    }

    #[test]
    fn a_number_typed_with_its_calling_code_names_its_country() {
        assert_eq!(phone("+7 9", "GE").named_region().as_deref(), Some("RU"));
        assert_eq!(phone("+1 415", "RU").named_region().as_deref(), Some("US"));
        assert_eq!(
            phone("+7 9", "KZ").named_region(),
            None,
            "a country sharing the code stays chosen"
        );
        assert_eq!(
            phone("+7 727 258 3333", "RU").named_region().as_deref(),
            Some("KZ")
        );
        assert_eq!(phone("555 12", "GE").named_region(), None);
        assert_eq!(phone("+995 555", "GE").named_region(), None);
    }

    #[test]
    fn choosing_a_country_reads_the_typed_number_again() {
        let georgian = phone("+995 912 345 678", "GE");
        let russian = georgian.in_region("RU");
        assert_eq!(russian.region.as_deref(), Some("RU"));
        assert_eq!(russian.value, "912 345 678", "the old code is dropped");
        let typed = phone("8 912 345 67 89", "GE").in_region("RU");
        assert_eq!(typed.value, "8 912 345 67 89", "text without a code stays");
        assert_eq!(typed.formatted().as_deref(), Some("+7 912 345-67-89"));
        let complete = phone("+995 9123456789", "GE").in_region("RU");
        assert_eq!(complete.value, "+7 912 345-67-89");
    }
}
