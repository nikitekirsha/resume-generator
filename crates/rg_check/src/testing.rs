//! Helpers shared by the unit tests: the sample resume and small edits of it through ops.

use std::sync::atomic::{AtomicU64, Ordering};

use rg_model::fixtures::alex_morgan;
use rg_model::{
    DateEnd, DateRange, Entry, FieldKind, FieldRef, IdSource, LangTag, NodeData, NodeId, NodeValue,
    Op, ParentRef, PartialDate, Resume, SectionBody, SectionKind, SeededIds, Text, TextScope,
    apply,
};

use crate::finding::{Finding, Rule};
use crate::report::CheckReport;

/// The date the tests pretend it is.
pub const TODAY: PartialDate = PartialDate {
    year: 2026,
    month: Some(11),
};

pub fn en() -> LangTag {
    "en".parse().unwrap()
}

pub fn de() -> LangTag {
    "de".parse().unwrap()
}

pub fn month(year: u16, month: u8) -> PartialDate {
    PartialDate {
        year,
        month: Some(month),
    }
}

pub fn year(year: u16) -> PartialDate {
    PartialDate { year, month: None }
}

/// A new id that is not in the sample resume.
pub fn new_id() -> NodeId {
    static NEXT: AtomicU64 = AtomicU64::new(9000);
    SeededIds::new(NEXT.fetch_add(1, Ordering::Relaxed)).next_id()
}

/// The sample resume and the id of its version "Senior".
pub fn senior() -> (Resume, NodeId) {
    let resume = alex_morgan();
    let id = version_id(&resume, "Senior");
    (resume, id)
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

pub fn check_at_today(resume: &Resume, version: &NodeId, lang: &LangTag) -> CheckReport {
    crate::check_at(resume, version, lang, TODAY)
}

pub fn rules(findings: &[Finding]) -> Vec<Rule> {
    findings.iter().map(|f| f.rule).collect()
}

pub fn hint(report: &CheckReport, rule: Rule) -> Option<&Finding> {
    report.hints.iter().find(|f| f.rule == rule)
}

pub fn error(report: &CheckReport, rule: Rule) -> Option<&Finding> {
    report.errors.iter().find(|f| f.rule == rule)
}

/// Applies `op` and panics when the document refuses it.
pub fn edit(resume: &mut Resume, op: Op) {
    apply(resume, op).unwrap();
}

/// The entry of an organization, by its English name.
pub fn entry<'a>(resume: &'a Resume, organization: &str) -> &'a Entry {
    resume
        .sections
        .iter()
        .filter_map(|s| match &s.body {
            SectionBody::Entries(entries) => Some(entries),
            _ => None,
        })
        .flatten()
        .find(|e| e.organization.get(&en()) == Some(organization))
        .unwrap()
}

pub fn section_id(resume: &Resume, kind: SectionKind) -> NodeId {
    resume
        .sections
        .iter()
        .find(|s| s.kind == kind)
        .unwrap()
        .id
        .clone()
}

/// Removes the shared text of `field` in every language.
pub fn clear_text(resume: &mut Resume, node: &NodeId, kind: FieldKind) {
    for lang in [en(), de()] {
        edit(
            resume,
            Op::SetText {
                field: FieldRef::new(node.clone(), kind),
                lang,
                scope: TextScope::Shared,
                value: None,
            },
        );
    }
}

pub fn set_english(resume: &mut Resume, node: &NodeId, kind: FieldKind, value: &str) {
    edit(
        resume,
        Op::SetText {
            field: FieldRef::new(node.clone(), kind),
            lang: en(),
            scope: TextScope::Shared,
            value: Some(value.to_owned()),
        },
    );
}

pub fn set_dates(
    resume: &mut Resume,
    organization: &str,
    start: Option<PartialDate>,
    end: DateEnd,
) {
    let node = entry(resume, organization).id.clone();
    edit(
        resume,
        Op::SetValue {
            node,
            value: NodeValue::Dates(DateRange { start, end }),
        },
    );
}

/// Adds a bullet with an English text to an entry; returns its id.
pub fn add_bullet(resume: &mut Resume, organization: &str, text: &str) -> NodeId {
    let entry_id = entry(resume, organization).id.clone();
    let id = new_id();
    edit(
        resume,
        Op::Insert {
            parent: ParentRef::EntryBullets { entry: entry_id },
            index: 0,
            node: NodeData::Bullet(rg_model::Bullet {
                id: id.clone(),
                text: Text::of(&en(), text),
            }),
        },
    );
    id
}

/// The ids of the skills of the sample, by English name.
pub fn skill_id(resume: &Resume, name: &str) -> NodeId {
    resume
        .sections
        .iter()
        .filter_map(|s| match &s.body {
            SectionBody::SkillGroups(groups) => Some(groups),
            _ => None,
        })
        .flatten()
        .flat_map(|g| &g.skills)
        .find(|s| s.name.get(&en()) == Some(name))
        .unwrap()
        .id
        .clone()
}
