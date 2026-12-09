//! A contact as the contact popover edits it: its kind and the text typed for it, read into
//! what the document stores.

use std::borrow::Cow;

use rg_i18n::tr;
use rg_model::{
    Contact, LinkKind, NodeId, format_phone_international, is_email_address, is_web_address,
    parse_phone_input,
};

use crate::change::Change;
use crate::error::Result;
use crate::intent::{ContactValue, Intent, NewContact, NewContent};
use crate::session::Session;

/// What a contact the popover edits is. A place is text on the page, not a picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContactKind {
    /// An email address.
    Email,
    /// A phone number.
    Phone,
    /// A link.
    Link,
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
    /// for a place.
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
    /// address.
    pub fn is_valid(&self) -> bool {
        let value = self.value.trim();
        match self.kind {
            ContactKind::Email => is_email_address(value),
            ContactKind::Phone => parse_phone_input(value, self.region.as_deref())
                .number
                .is_some(),
            ContactKind::Link => is_web_address(value),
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

/// The kind of a stored contact as the popover offers it; `None` for a place.
fn kind_of(contact: &Contact) -> Option<ContactKind> {
    match contact {
        Contact::Location { .. } => None,
        Contact::Email { .. } => Some(ContactKind::Email),
        Contact::Phone { .. } => Some(ContactKind::Phone),
        Contact::Link { .. } => Some(ContactKind::Link),
    }
}

impl Session {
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
            (Some(id), Some(stored)) if kind_of(&stored) == Some(input.kind) => {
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
}
