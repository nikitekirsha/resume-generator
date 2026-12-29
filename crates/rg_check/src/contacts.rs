//! Contact rules: an email, a phone with a country code, a profile or portfolio link, valid
//! addresses.

use rg_model::resolve::{ResolvedBody, ResolvedContactValue, ResolvedResume};

use crate::address::{PhoneState, is_valid_email, is_valid_url, phone_state};
use crate::check::Findings;
use rg_i18n::{tr, trf, trn};

use crate::finding::{Finding, MissingContact, Rule, Target};

pub(crate) fn check_contacts(resume: &ResolvedResume, out: &mut Findings) {
    let mut has_email = false;
    let mut has_profile = false;
    let mut emails = 0;
    let mut phones = 0;
    let mut links = 0;
    let mut phones_without_code = Vec::new();

    for contact in &resume.contacts {
        let node = Target::Node(contact.id.clone());
        match &contact.value {
            ResolvedContactValue::Location { .. } => {}
            ResolvedContactValue::Email { address } => {
                has_email = true;
                if is_valid_email(address) {
                    emails += 1;
                } else {
                    out.errors.push(
                        Finding::new(
                            Rule::InvalidEmail,
                            tr("Fix the email address"),
                            trf(
                                "\"{address}\" is not an email address.",
                                &[("address", address)],
                            ),
                        )
                        .with_targets(vec![node]),
                    );
                }
            }
            ResolvedContactValue::Phone { number, region } => {
                match phone_state(number, region.as_deref()) {
                    PhoneState::Good => phones += 1,
                    PhoneState::NoCountryCode => {
                        phones += 1;
                        phones_without_code.push(node);
                    }
                    PhoneState::Invalid => out.errors.push(
                        Finding::new(
                            Rule::InvalidPhone,
                            tr("Fix the phone number"),
                            trf("\"{number}\" is not a phone number.", &[("number", number)]),
                        )
                        .with_targets(vec![node]),
                    ),
                }
            }
            ResolvedContactValue::Link { url, .. } => {
                has_profile = true;
                if is_valid_url(url) {
                    links += 1;
                } else {
                    out.errors.push(invalid_link(url, node));
                }
            }
        }
    }

    for section in &resume.sections {
        let ResolvedBody::Entries(entries) = &section.body else {
            continue;
        };
        for entry in entries {
            if let Some(url) = entry.link.as_deref().filter(|u| !is_valid_url(u)) {
                out.errors
                    .push(invalid_link(url, Target::Node(entry.id.clone())));
            }
        }
    }

    for text in resume.texts() {
        for url in text.text.links().filter(|u| !is_valid_url(u)) {
            out.errors
                .push(invalid_link(url, Target::Field(text.field.clone())));
        }
    }

    contact_hints(has_email, has_profile, phones_without_code, out);
    if let Some(pass) = contacts_found(emails, phones, links) {
        out.passes.push(pass);
    }
}

fn contact_hints(
    has_email: bool,
    has_profile: bool,
    phones_without_code: Vec<Target>,
    out: &mut Findings,
) {
    if !has_email {
        out.hints.push(
            Finding::new(
                Rule::NoEmail,
                tr("No email in the contacts"),
                tr("Screening tools file contacts from it."),
            )
            .with_targets(vec![Target::NewContact(MissingContact::Email)]),
        );
    }
    if !phones_without_code.is_empty() {
        out.hints.push(
            Finding::new(
                Rule::PhoneWithoutCountryCode,
                tr("The phone number has no country code"),
                tr("Start it with + and the country, as in +49. Forms abroad reject the rest."),
            )
            .with_targets(phones_without_code),
        );
    }
    if !has_profile {
        out.hints.push(
            Finding::new(
                Rule::NoProfileLink,
                tr("No link to a profile or portfolio"),
                tr("Recruiters look you up. Add the profile used where you apply (LinkedIn, hh.ru, XING), GitHub or a portfolio."),
            )
            .with_targets(vec![Target::NewContact(MissingContact::ProfileLink)]),
        );
    }
}

fn contacts_found(emails: usize, phones: usize, links: usize) -> Option<Finding> {
    let mut found = Vec::new();
    if emails > 0 {
        found.push(tr("email").into_owned());
    }
    if phones > 0 {
        found.push(tr("phone").into_owned());
    }
    if links > 0 {
        found.push(trn(links as u64, "{count} link", "{count} links", &[]));
    }
    (!found.is_empty()).then(|| {
        Finding::new(
            Rule::ContactsFound,
            trf(
                "Contacts found: {contacts}",
                &[("contacts", &found.join(", "))],
            ),
            "",
        )
    })
}

fn invalid_link(url: &str, target: Target) -> Finding {
    Finding::new(
        Rule::InvalidLink,
        tr("Fix a link"),
        if url.trim().is_empty() {
            tr("A link has no address.").into_owned()
        } else {
            trf("\"{url}\" is not a web address.", &[("url", &url)])
        },
    )
    .with_targets(vec![target])
}
