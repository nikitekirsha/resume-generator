//! Applying ops and computing their inverses.

use std::collections::HashSet;

use crate::error::OpError;
use crate::field::FieldRef;
use crate::id::NodeId;
use crate::lang::LangTag;
use crate::node::{Location, NodeData, ParentRef};
use crate::op::{NodeValue, Op, TextScope};
use crate::resume::{Contact, Resume, is_plain_file_name};
use crate::section::SectionBody;
use crate::styled_text::StyledText;
use crate::validate::check_version;
use crate::version::{Version, VersionPatch};

/// Validates `op` against `resume`, applies it, and returns the op that undoes it. On error the
/// document is unchanged.
pub fn apply(resume: &mut Resume, op: Op) -> Result<Op, OpError> {
    match op {
        Op::SetText {
            field,
            lang,
            scope,
            value,
        } => set_text(resume, field, lang, scope, value),
        Op::SetValue { node, value } => set_value(resume, &node, value),
        Op::Insert {
            parent,
            index,
            node,
        } => insert(resume, &parent, index, node),
        Op::Remove { node } => remove(resume, &node),
        Op::Move {
            node,
            parent,
            index,
        } => move_node(resume, &node, &parent, index),
        Op::SetIncluded {
            version,
            node,
            included,
        } => set_included(resume, &version, node, included),
        Op::SetShownInLanguage { lang, node, shown } => {
            set_shown_in_language(resume, lang, node, shown)
        }
        Op::SetVersion { version, patch } => set_version(resume, &version, patch),
        Op::CreateVersion { version, index } => create_version(resume, version, index),
        Op::RemoveVersion { version } => remove_version(resume, &version),
        Op::MoveVersion { version, index } => move_version(resume, &version, index),
        Op::AddLanguage { lang, index } => add_language(resume, lang, index),
        Op::RemoveLanguage { lang } => remove_language(resume, lang),
        Op::SetPrimaryLanguage { lang } => set_primary_language(resume, lang),
        Op::Sequence { ops } => Ok(Op::Sequence {
            ops: apply_all(resume, ops)?,
        }),
    }
}

/// Applies ops in order, all or nothing, and returns the ops that undo them, in the order they
/// must be applied (the last op is undone first).
pub fn apply_all(resume: &mut Resume, ops: Vec<Op>) -> Result<Vec<Op>, OpError> {
    let mut inverses = Vec::with_capacity(ops.len());
    for op in ops {
        match apply(resume, op) {
            Ok(inverse) => inverses.push(inverse),
            Err(error) => {
                for inverse in inverses.into_iter().rev() {
                    let restored = apply(resume, inverse);
                    debug_assert!(restored.is_ok(), "an inverse always applies");
                }
                return Err(error);
            }
        }
    }
    inverses.reverse();
    Ok(inverses)
}

fn locate(resume: &Resume, id: &NodeId) -> Result<Location, OpError> {
    resume
        .locate(id)
        .ok_or_else(|| OpError::UnknownNode(id.clone()))
}

fn version_index(resume: &Resume, id: &NodeId) -> Result<usize, OpError> {
    resume
        .versions
        .iter()
        .position(|v| &v.id == id)
        .ok_or_else(|| OpError::UnknownVersion(id.clone()))
}

fn check_language(resume: &Resume, lang: &LangTag) -> Result<(), OpError> {
    if resume.languages.contains(lang) {
        Ok(())
    } else {
        Err(OpError::UnknownLanguage(lang.clone()))
    }
}

fn set_text(
    resume: &mut Resume,
    field: FieldRef,
    lang: LangTag,
    scope: TextScope,
    value: Option<StyledText>,
) -> Result<Op, OpError> {
    if !field.field.is_styled() && value.as_ref().is_some_and(StyledText::is_styled) {
        return Err(OpError::PlainField(field));
    }
    check_language(resume, &lang)?;
    let location = resume.locate_field(&field)?;
    let previous = match &scope {
        TextScope::Shared => {
            let mut slot = resume
                .slot_mut(location, field.field)
                .ok_or_else(|| OpError::FieldMismatch(field.clone()))?;
            let previous = slot.get_raw(&lang);
            slot.set(&lang, value);
            previous
        }
        TextScope::Version(id) => {
            let v = version_index(resume, id)?;
            let overrides = &mut resume.versions[v].overrides;
            let previous = overrides
                .get(&field)
                .and_then(|t| t.get_raw(&lang))
                .cloned();
            let text = overrides.entry(field.clone()).or_default();
            match value {
                Some(v) => text.set(lang.clone(), v),
                None => {
                    text.remove(&lang);
                }
            }
            if text.is_empty() {
                overrides.remove(&field);
            }
            previous
        }
    };
    Ok(Op::SetText {
        field,
        lang,
        scope,
        value: previous,
    })
}

fn set_value(resume: &mut Resume, node: &NodeId, value: NodeValue) -> Result<Op, OpError> {
    let location = locate(resume, node)?;
    let mismatch = || OpError::ValueMismatch(location.kind().name());
    let previous = match (location, value) {
        (Location::Entry(s, e), NodeValue::Dates(dates)) => {
            dates
                .validate()
                .map_err(|e| OpError::InvalidValue(e.to_string()))?;
            let entry = resume
                .entries_mut(s)
                .and_then(|v| v.get_mut(e))
                .ok_or_else(mismatch)?;
            NodeValue::Dates(std::mem::replace(&mut entry.dates, dates))
        }
        (Location::Entry(s, e), NodeValue::EntryLink(link)) => {
            let entry = resume
                .entries_mut(s)
                .and_then(|v| v.get_mut(e))
                .ok_or_else(mismatch)?;
            NodeValue::EntryLink(std::mem::replace(&mut entry.link, link))
        }
        (Location::Entry(s, e), NodeValue::OwnEntryLink { lang, link }) => {
            check_language(resume, &lang)?;
            let entry = resume
                .entries_mut(s)
                .and_then(|v| v.get_mut(e))
                .ok_or_else(mismatch)?;
            let previous = match link {
                Some(link) => entry.own_links.insert(lang.clone(), link),
                None => entry.own_links.remove(&lang),
            };
            NodeValue::OwnEntryLink {
                lang,
                link: previous,
            }
        }
        (Location::Contact(i), value) => match (&mut resume.contacts[i], value) {
            (Contact::Email { address, .. }, NodeValue::EmailAddress(new)) => {
                NodeValue::EmailAddress(std::mem::replace(address, new))
            }
            (
                Contact::Phone { number, region, .. },
                NodeValue::PhoneNumber {
                    number: n,
                    region: r,
                },
            ) => NodeValue::PhoneNumber {
                number: std::mem::replace(number, n),
                region: std::mem::replace(region, r),
            },
            (Contact::Link { kind, url, .. }, NodeValue::LinkTarget { kind: k, url: u }) => {
                NodeValue::LinkTarget {
                    kind: std::mem::replace(kind, k),
                    url: std::mem::replace(url, u),
                }
            }
            _ => return Err(mismatch()),
        },
        (Location::Header, NodeValue::Photo(photo)) => {
            if let Some(photo) = &photo
                && !is_plain_file_name(&photo.file)
            {
                return Err(OpError::InvalidValue(format!(
                    "{:?} is not a plain file name",
                    photo.file
                )));
            }
            NodeValue::Photo(std::mem::replace(&mut resume.header.photo, photo))
        }
        (Location::Section(s), NodeValue::ItemsDisplay(display)) => {
            let settings = &mut resume.sections[s].settings;
            NodeValue::ItemsDisplay(std::mem::replace(&mut settings.items, display))
        }
        (Location::Resume, NodeValue::ResumeName(name)) => {
            NodeValue::ResumeName(std::mem::replace(&mut resume.name, name))
        }
        (Location::Resume, NodeValue::ExportedLanguages(exported)) => {
            if let Some(lang) = exported.iter().find(|l| !resume.languages.contains(l)) {
                return Err(OpError::UnknownLanguage(lang.clone()));
            }
            NodeValue::ExportedLanguages(std::mem::replace(
                &mut resume.languages.exported,
                exported,
            ))
        }
        _ => return Err(mismatch()),
    };
    Ok(Op::SetValue {
        node: node.clone(),
        value: previous,
    })
}

/// Checks that the offered subtree can be stored: kinds, body of sections, dates, unused ids.
fn check_new_node(resume: &Resume, data: &NodeData) -> Result<(), OpError> {
    let invalid_dates = |dates: &crate::date::DateRange| {
        dates
            .validate()
            .map_err(|e| OpError::InvalidValue(e.to_string()))
    };
    match data {
        NodeData::Section(section) => {
            if section.kind.body_kind() != section.body.kind() {
                return Err(OpError::BodyMismatch);
            }
            if let SectionBody::Entries(entries) = &section.body {
                entries
                    .iter()
                    .try_for_each(|entry| invalid_dates(&entry.dates))?;
            }
        }
        NodeData::Entry(entry) => invalid_dates(&entry.dates)?,
        _ => {}
    }
    let mut used: HashSet<NodeId> = resume.nodes().into_iter().map(|(id, _)| id).collect();
    for id in data.ids() {
        if id.is_well_known() || !used.insert(id.clone()) {
            return Err(OpError::DuplicateId(id));
        }
    }
    Ok(())
}

fn insert(
    resume: &mut Resume,
    parent: &ParentRef,
    index: usize,
    node: NodeData,
) -> Result<Op, OpError> {
    let (len, accepts) = resume.list_info(parent)?;
    if accepts != node.kind() {
        return Err(OpError::ParentMismatch {
            child: node.kind().name(),
        });
    }
    if index > len {
        return Err(OpError::IndexOutOfRange { index, len });
    }
    check_new_node(resume, &node)?;
    let id = node.id().clone();
    resume
        .put(parent, index, node)
        .ok_or(OpError::ParentMismatch { child: "node" })?;
    Ok(Op::Remove { node: id })
}

fn remove(resume: &mut Resume, node: &NodeId) -> Result<Op, OpError> {
    let location = locate(resume, node)?;
    let (parent, index) = resume
        .parent_of(location)
        .ok_or(OpError::NotMovable(location.kind()))?;
    let data = resume
        .take(location)
        .ok_or(OpError::NotMovable(location.kind()))?;
    let mut restore = vec![Op::Insert {
        parent,
        index,
        node: data.clone(),
    }];
    restore.extend(detach_from_versions(resume, &data.ids()));
    restore.extend(detach_from_languages(resume, &data.ids()));
    Ok(Op::Sequence { ops: restore })
}

/// Drops `ids` from what every language leaves out; returns the ops that restore them.
fn detach_from_languages(resume: &mut Resume, ids: &[NodeId]) -> Vec<Op> {
    let mut restore = Vec::new();
    for (lang, hidden) in &mut resume.languages.hidden {
        for id in ids {
            if hidden.remove(id) {
                restore.push(Op::SetShownInLanguage {
                    lang: lang.clone(),
                    node: id.clone(),
                    shown: false,
                });
            }
        }
    }
    resume
        .languages
        .hidden
        .retain(|_, hidden| !hidden.is_empty());
    restore
}

/// Drops `ids` from every version's exclusions and overrides; returns the ops that restore them.
fn detach_from_versions(resume: &mut Resume, ids: &[NodeId]) -> Vec<Op> {
    let mut restore = Vec::new();
    for version in &mut resume.versions {
        for id in ids {
            if version.excluded.remove(id) {
                restore.push(Op::SetIncluded {
                    version: version.id.clone(),
                    node: id.clone(),
                    included: false,
                });
            }
        }
        let keys: Vec<FieldRef> = version
            .overrides
            .keys()
            .filter(|f| ids.contains(&f.node))
            .cloned()
            .collect();
        for field in keys {
            if let Some(text) = version.overrides.remove(&field) {
                for (lang, s) in text.iter() {
                    restore.push(Op::SetText {
                        field: field.clone(),
                        lang: lang.clone(),
                        scope: TextScope::Version(version.id.clone()),
                        value: Some(s.clone()),
                    });
                }
            }
        }
    }
    restore
}

fn move_node(
    resume: &mut Resume,
    node: &NodeId,
    parent: &ParentRef,
    index: usize,
) -> Result<Op, OpError> {
    let location = locate(resume, node)?;
    let kind = location.kind();
    let (old_parent, old_index) = resume
        .parent_of(location)
        .ok_or(OpError::NotMovable(kind))?;
    let (mut len, accepts) = resume.list_info(parent)?;
    if accepts != kind {
        return Err(OpError::ParentMismatch { child: kind.name() });
    }
    if *parent == old_parent {
        len -= 1;
    }
    if index > len {
        return Err(OpError::IndexOutOfRange { index, len });
    }
    let data = resume.take(location).ok_or(OpError::NotMovable(kind))?;
    if resume.put(parent, index, data).is_none() {
        return Err(OpError::ParentMismatch { child: kind.name() });
    }
    Ok(Op::Move {
        node: node.clone(),
        parent: old_parent,
        index: old_index,
    })
}

fn set_included(
    resume: &mut Resume,
    version: &NodeId,
    node: NodeId,
    included: bool,
) -> Result<Op, OpError> {
    let v = version_index(resume, version)?;
    let kind = locate(resume, &node)?.kind();
    if !kind.is_includable() {
        return Err(OpError::NotIncludable(kind));
    }
    let excluded = &mut resume.versions[v].excluded;
    let was_included = if included {
        !excluded.remove(&node)
    } else {
        excluded.insert(node.clone())
    };
    Ok(Op::SetIncluded {
        version: version.clone(),
        node,
        included: was_included,
    })
}

fn set_shown_in_language(
    resume: &mut Resume,
    lang: LangTag,
    node: NodeId,
    shown: bool,
) -> Result<Op, OpError> {
    if !resume.languages.contains(&lang) {
        return Err(OpError::UnknownLanguage(lang));
    }
    let kind = locate(resume, &node)?.kind();
    if !kind.is_includable() {
        return Err(OpError::NotIncludable(kind));
    }
    let hidden = &mut resume.languages.hidden;
    let was_shown = if shown {
        let was_hidden = hidden
            .get_mut(&lang)
            .is_some_and(|nodes| nodes.remove(&node));
        // A language that shows everything keeps no entry.
        hidden.retain(|_, nodes| !nodes.is_empty());
        !was_hidden
    } else {
        hidden.entry(lang.clone()).or_default().insert(node.clone())
    };
    Ok(Op::SetShownInLanguage {
        lang,
        node,
        shown: was_shown,
    })
}

fn set_version(resume: &mut Resume, id: &NodeId, patch: VersionPatch) -> Result<Op, OpError> {
    let v = version_index(resume, id)?;
    if patch.accent.as_ref().is_some_and(|a| !a.is_valid()) {
        return Err(OpError::InvalidValue(
            "the accent must be #RRGGBB".to_owned(),
        ));
    }
    let version = &mut resume.versions[v];
    let inverse = patch.inverse_for(version);
    patch.apply_to(version);
    Ok(Op::SetVersion {
        version: id.clone(),
        patch: inverse,
    })
}

fn create_version(resume: &mut Resume, version: Version, index: usize) -> Result<Op, OpError> {
    if index > resume.versions.len() {
        return Err(OpError::IndexOutOfRange {
            index,
            len: resume.versions.len(),
        });
    }
    if version.id.is_well_known() || resume.nodes().iter().any(|(id, _)| id == &version.id) {
        return Err(OpError::DuplicateId(version.id));
    }
    let mut issues = Vec::new();
    check_version(resume, &version, &mut issues);
    if let Some(issue) = issues.first() {
        return Err(OpError::InvalidValue(issue.to_string()));
    }
    let id = version.id.clone();
    resume.versions.insert(index, version);
    Ok(Op::RemoveVersion { version: id })
}

fn remove_version(resume: &mut Resume, id: &NodeId) -> Result<Op, OpError> {
    let index = version_index(resume, id)?;
    let version = resume.versions.remove(index);
    Ok(Op::CreateVersion { version, index })
}

fn move_version(resume: &mut Resume, id: &NodeId, index: usize) -> Result<Op, OpError> {
    let old_index = version_index(resume, id)?;
    let len = resume.versions.len() - 1;
    if index > len {
        return Err(OpError::IndexOutOfRange { index, len });
    }
    let version = resume.versions.remove(old_index);
    resume.versions.insert(index, version);
    Ok(Op::MoveVersion {
        version: id.clone(),
        index: old_index,
    })
}

fn add_language(resume: &mut Resume, lang: LangTag, index: Option<usize>) -> Result<Op, OpError> {
    if resume.languages.contains(&lang) {
        return Err(OpError::LanguageExists(lang));
    }
    let len = resume.languages.others.len();
    let index = index.unwrap_or(len);
    if index > len {
        return Err(OpError::IndexOutOfRange { index, len });
    }
    resume.languages.others.insert(index, lang.clone());
    Ok(Op::RemoveLanguage { lang })
}

fn remove_language(resume: &mut Resume, lang: LangTag) -> Result<Op, OpError> {
    if resume.languages.primary == lang {
        return Err(OpError::PrimaryLanguage(lang));
    }
    let index = resume
        .languages
        .others
        .iter()
        .position(|l| l == &lang)
        .ok_or_else(|| OpError::UnknownLanguage(lang.clone()))?;
    let mut removals = Vec::new();
    for (field, text) in resume.texts() {
        if text.get_raw(&lang).is_some() {
            removals.push(set_none(field, &lang, TextScope::Shared));
        }
    }
    for version in &resume.versions {
        for (field, text) in &version.overrides {
            if text.get_raw(&lang).is_some() {
                removals.push(set_none(
                    field.clone(),
                    &lang,
                    TextScope::Version(version.id.clone()),
                ));
            }
        }
    }
    for entry in resume.entries() {
        if entry.own_links.contains_key(&lang) {
            removals.push(Op::SetValue {
                node: entry.id.clone(),
                value: NodeValue::OwnEntryLink {
                    lang: lang.clone(),
                    link: None,
                },
            });
        }
    }
    let old_exported = resume.languages.exported.clone();
    let text_restore = apply_all(resume, removals)?;
    resume.languages.others.remove(index);
    resume.languages.exported.remove(&lang);
    let hidden = resume.languages.hidden.remove(&lang).unwrap_or_default();
    let mut restore = vec![Op::AddLanguage {
        lang: lang.clone(),
        index: Some(index),
    }];
    restore.extend(hidden.into_iter().map(|node| Op::SetShownInLanguage {
        lang: lang.clone(),
        node,
        shown: false,
    }));
    if old_exported != resume.languages.exported {
        restore.push(Op::SetValue {
            node: resume.id.clone(),
            value: NodeValue::ExportedLanguages(old_exported),
        });
    }
    restore.extend(text_restore);
    Ok(Op::Sequence { ops: restore })
}

fn set_none(field: FieldRef, lang: &LangTag, scope: TextScope) -> Op {
    Op::SetText {
        field,
        lang: lang.clone(),
        scope,
        value: None,
    }
}

fn set_primary_language(resume: &mut Resume, lang: LangTag) -> Result<Op, OpError> {
    if resume.languages.primary == lang {
        return Ok(Op::SetPrimaryLanguage { lang });
    }
    let index = resume
        .languages
        .others
        .iter()
        .position(|l| l == &lang)
        .ok_or_else(|| OpError::UnknownLanguage(lang.clone()))?;
    let old = std::mem::replace(&mut resume.languages.primary, lang);
    resume.languages.others[index] = old.clone();
    Ok(Op::SetPrimaryLanguage { lang: old })
}
