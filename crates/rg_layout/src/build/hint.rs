//! The hints the editor shows in place of empty fields, in the interface language.

use std::borrow::Cow;

use rg_i18n::tr;
use rg_model::{FieldKind, SectionKind};

/// The hint of the dates of an entry that has none.
pub(super) fn dates() -> Cow<'static, str> {
    tr("Dates")
}

/// The hint of the contact line while there is no contact.
pub(super) fn contacts() -> Cow<'static, str> {
    tr("Add email, phone or link")
}

/// The hint of an empty field of `kind`, named by what it means in the section that holds it;
/// `None` for the fields that have no text of their own (a section's title falls back to the
/// name of its kind).
pub(super) fn field(kind: FieldKind, section: Option<SectionKind>) -> Option<Cow<'static, str>> {
    use SectionKind::{
        Awards, Certifications, Education, Experience, Projects, Publications, Summary, TextBlock,
        Volunteering,
    };
    Some(match kind {
        FieldKind::Name => tr("Your name"),
        FieldKind::Headline => tr("Headline"),
        FieldKind::Prose => match section {
            Some(Summary) => tr("Write a short summary"),
            Some(TextBlock) | None => tr("Write here"),
            Some(_) => tr("Text"),
        },
        FieldKind::Title => match section {
            Some(Experience | Volunteering) => tr("Role"),
            Some(Education) => tr("Degree"),
            Some(Projects) => tr("Project"),
            Some(Certifications) => tr("Certificate"),
            Some(Awards) => tr("Award"),
            Some(_) | None => tr("Title"),
        },
        FieldKind::Organization => match section {
            Some(Experience) => tr("Company"),
            Some(Education) => tr("School"),
            Some(Certifications | Awards) => tr("Issuer"),
            Some(Publications) => tr("Publisher"),
            Some(_) | None => tr("Organization"),
        },
        FieldKind::Place => tr("Place"),
        FieldKind::Description => tr("Description"),
        FieldKind::Bullet => tr("Bullet"),
        FieldKind::Keyword => tr("Keyword"),
        FieldKind::GroupLabel => tr("Group"),
        FieldKind::Skill => tr("Skill"),
        FieldKind::Language => tr("Language"),
        FieldKind::Level => tr("Level"),
        FieldKind::Item => tr("Item"),
        FieldKind::Location => tr("Location"),
        FieldKind::SectionTitle | FieldKind::KeywordsLabel => return None,
    })
}
