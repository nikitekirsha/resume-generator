//! Helpers shared by the unit tests.

use crate::fixtures::alex_morgan;
use crate::id::{IdSource, NodeId, SeededIds};
use crate::lang::LangTag;
use crate::resume::Resume;
use crate::section::{Bullet, Entry, Section, SectionBody, SectionKind};
use crate::text::Text;

pub fn lang(s: &str) -> LangTag {
    s.parse().unwrap()
}

pub fn fixture() -> Resume {
    alex_morgan()
}

/// Ids that cannot collide with the fixture's.
pub fn new_ids() -> SeededIds {
    SeededIds::new(777)
}

pub fn new_id() -> NodeId {
    new_ids().next_id()
}

pub fn section(resume: &Resume, kind: SectionKind) -> &Section {
    resume.sections.iter().find(|s| s.kind == kind).unwrap()
}

pub fn entries(resume: &Resume, kind: SectionKind) -> &[Entry] {
    match &section(resume, kind).body {
        SectionBody::Entries(entries) => entries,
        _ => panic!("not an entries section"),
    }
}

/// The experience entry of an organization, by its English name.
pub fn job<'a>(resume: &'a Resume, organization: &str) -> &'a Entry {
    entries(resume, SectionKind::Experience)
        .iter()
        .find(|e| e.organization.get(&lang("en")) == Some(organization))
        .unwrap()
}

pub fn version_id(resume: &Resume, name: &str) -> NodeId {
    resume
        .versions
        .iter()
        .find(|v| v.name == name)
        .unwrap()
        .id
        .clone()
}

pub fn new_bullet(english: &str) -> Bullet {
    Bullet {
        id: new_id(),
        text: Text::of(&lang("en"), english),
    }
}
