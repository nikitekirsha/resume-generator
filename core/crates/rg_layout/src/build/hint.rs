//! The hints the editor shows in place of empty fields.

use rg_model::{FieldKind, SectionKind};

/// The hint of the dates of an entry that has none.
pub(super) const DATES: &str = "Dates";

/// The hint of the contact line while there is no contact.
pub(super) const CONTACTS: &str = "Add email, phone or link";

/// The hint of an empty field of `kind`, named by what it means in the section that holds it;
/// `None` for the fields that have no text of their own (a section's title falls back to the
/// name of its kind).
pub(super) fn field(kind: FieldKind, section: Option<SectionKind>) -> Option<&'static str> {
    use SectionKind::{
        Awards, Certifications, Education, Experience, Projects, Publications, Summary, TextBlock,
        Volunteering,
    };
    Some(match kind {
        FieldKind::Name => "Your name",
        FieldKind::Headline => "Headline",
        FieldKind::Prose => match section {
            Some(Summary) => "Write a short summary",
            Some(TextBlock) | None => "Write here",
            Some(_) => "Text",
        },
        FieldKind::Title => match section {
            Some(Experience | Volunteering) => "Role",
            Some(Education) => "Degree",
            Some(Projects) => "Project",
            Some(Certifications) => "Certificate",
            Some(Awards) => "Award",
            Some(_) | None => "Title",
        },
        FieldKind::Organization => match section {
            Some(Experience) => "Company",
            Some(Education) => "School",
            Some(Certifications | Awards) => "Issuer",
            Some(Publications) => "Publisher",
            Some(_) | None => "Organization",
        },
        FieldKind::Place => "Place",
        FieldKind::Description => "Description",
        FieldKind::Bullet => "Bullet",
        FieldKind::Keyword => "Keyword",
        FieldKind::GroupLabel => "Group",
        FieldKind::Skill => "Skill",
        FieldKind::Language => "Language",
        FieldKind::Level => "Level",
        FieldKind::Item => "Item",
        FieldKind::Location => "Location",
        FieldKind::SectionTitle | FieldKind::KeywordsLabel => return None,
    })
}
