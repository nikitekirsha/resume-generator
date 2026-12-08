//! Intents about versions and their job posts.

use rg_i18n::tr;
use std::collections::BTreeSet;

use rg_model::{CoalesceKey, JobChange, JobTarget, NodeId, Op, Version, VersionPatch};

use crate::edit::{Context, Edit, Prepared};
use crate::error::{Result, SessionError};
use crate::intent::VersionStart;
use crate::tree::includable_nodes;

fn known<'a>(cx: &'a Context<'_>, id: &NodeId) -> Result<&'a Version> {
    cx.resume
        .version(id)
        .ok_or_else(|| SessionError::UnknownVersion(id.clone()))
}

fn needs_name(name: &str) -> Result<&str> {
    let name = name.trim();
    if name.is_empty() {
        Err(SessionError::NotApplicable(
            tr("A version needs a name").into_owned(),
        ))
    } else {
        Ok(name)
    }
}

fn job_target(text: &str) -> Option<JobTarget> {
    let text = text.trim();
    (!text.is_empty()).then(|| JobTarget {
        text: text.to_owned(),
        ignored_keywords: BTreeSet::new(),
    })
}

fn add(cx: &Context<'_>, version: Version, label: &str) -> Prepared {
    let id = version.id.clone();
    let mut edit = Edit::new(
        label,
        vec![Op::CreateVersion {
            version,
            index: cx.resume.versions.len(),
        }],
    )
    .creating(vec![id.clone()]);
    edit.open_version = Some(id);
    Prepared::of(edit)
}

/// "New version": from everything, from another version or from a blank page.
pub(crate) fn create(
    cx: &mut Context<'_>,
    name: &str,
    start: &VersionStart,
    job_text: Option<&str>,
) -> Result<Prepared> {
    let name = needs_name(name)?;
    let mut version = Version::new(cx.ids.next_id(), name);
    match start {
        VersionStart::Everything => {}
        VersionStart::Like(source) => {
            let source = known(cx, source)?;
            version.excluded.clone_from(&source.excluded);
            version.overrides = source.overrides.clone();
            version.design = source.design.clone();
        }
        VersionStart::Blank => {
            version.excluded = includable_nodes(cx.resume).into_iter().collect();
        }
    }
    version.job = job_text.and_then(job_target);
    Ok(add(cx, version, &tr("New version")))
}

/// "Duplicate version": everything of the source, the job post included.
pub(crate) fn duplicate(cx: &mut Context<'_>, source: &NodeId) -> Result<Prepared> {
    let mut version = known(cx, source)?.clone();
    version.name = format!("{} copy", version.name);
    version.id = cx.ids.next_id();
    Ok(add(cx, version, &tr("Duplicate version")))
}

/// Moves a version in front of `before`, or to the end when there is none; nothing changes when
/// it would stay where it is.
pub(crate) fn move_before(
    cx: &Context<'_>,
    version: NodeId,
    before: Option<&NodeId>,
) -> Result<Prepared> {
    let versions = &cx.resume.versions;
    let from = versions
        .iter()
        .position(|v| v.id == version)
        .ok_or_else(|| SessionError::UnknownVersion(version.clone()))?;
    let index = match before {
        None => versions.len() - 1,
        Some(other) => {
            let target = versions
                .iter()
                .position(|v| &v.id == other)
                .ok_or_else(|| SessionError::UnknownVersion(other.clone()))?;
            if from < target { target - 1 } else { target }
        }
    };
    if index == from {
        return Ok(Prepared::unchanged());
    }
    Ok(Prepared::of(Edit::new(
        tr("Move version"),
        vec![Op::MoveVersion { version, index }],
    )))
}

/// Deletes a version; the neighbour opens when the open version goes.
pub(crate) fn remove(cx: &Context<'_>, version: NodeId) -> Result<Prepared> {
    known(cx, &version)?;
    let versions = &cx.resume.versions;
    if versions.len() == 1 {
        return Err(SessionError::LastVersion);
    }
    let index = versions
        .iter()
        .position(|v| v.id == version)
        .unwrap_or_default();
    let mut edit = Edit::new(tr("Delete version"), vec![Op::RemoveVersion { version }]);
    if versions[index].id == *cx.version {
        let neighbour = if index == 0 { 1 } else { index - 1 };
        edit.open_version = Some(versions[neighbour].id.clone());
    }
    Ok(Prepared::of(edit))
}

/// Renames a version; typing the name is one undo step.
pub(crate) fn rename(cx: &Context<'_>, version: NodeId, name: &str) -> Result<Prepared> {
    let name = needs_name(name)?;
    if known(cx, &version)?.name == name {
        return Ok(Prepared::unchanged());
    }
    let key = CoalesceKey::new(format!("rename-version:{version}"));
    Ok(Prepared::of(
        Edit::new(
            tr("Rename version"),
            vec![Op::SetVersion {
                version,
                patch: VersionPatch {
                    name: Some(name.to_owned()),
                    ..VersionPatch::default()
                },
            }],
        )
        .coalescing(key),
    ))
}

/// Sets or clears the job post of the open version, keeping the ignored keywords.
pub(crate) fn set_job_text(cx: &Context<'_>, text: &str) -> Result<Prepared> {
    let version = known(cx, cx.version)?;
    let change = match job_target(text) {
        None if version.job.is_none() => return Ok(Prepared::unchanged()),
        None => JobChange::Clear,
        Some(mut target) => {
            if let Some(job) = &version.job {
                if job.text == target.text {
                    return Ok(Prepared::unchanged());
                }
                target.ignored_keywords.clone_from(&job.ignored_keywords);
            }
            JobChange::Set(target)
        }
    };
    Ok(Prepared::of(
        Edit::new(tr("Edit job post"), vec![job_op(cx.version, change)])
            .coalescing(CoalesceKey::new(format!("job:{}", cx.version))),
    ))
}

/// Marks a keyword of the job post as ignored, or counts it again.
pub(crate) fn ignore_keyword(cx: &Context<'_>, keyword: &str, ignored: bool) -> Result<Prepared> {
    let mut job = known(cx, cx.version)?
        .job
        .clone()
        .ok_or(SessionError::NoJobText)?;
    let keyword = keyword.trim().to_lowercase();
    let changed = if ignored {
        job.ignored_keywords.insert(keyword)
    } else {
        job.ignored_keywords.remove(&keyword)
    };
    if !changed {
        return Ok(Prepared::unchanged());
    }
    let label = if ignored {
        "Ignore keyword"
    } else {
        "Count keyword"
    };
    Ok(Prepared::of(Edit::new(
        label,
        vec![job_op(cx.version, JobChange::Set(job))],
    )))
}

fn job_op(version: &NodeId, change: JobChange) -> Op {
    Op::SetVersion {
        version: version.clone(),
        patch: VersionPatch {
            job: Some(change),
            ..VersionPatch::default()
        },
    }
}
