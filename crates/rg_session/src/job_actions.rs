//! The job post of the open version and the intents of the inspector: showing what a keyword
//! needs and customizing the theme.

use rg_check::match_job;
use rg_i18n::tr;
use rg_model::{CoalesceKey, NodeId, Op, ParentRef, ThemeRef, VersionPatch};
use rg_theme::{Theme, ThemeCustomization};

use crate::edit::{Context, Edit, Prepared, set_included};
use crate::error::{Result, SessionError};
use crate::pipeline::base_theme;
use crate::session::Session;
use crate::tree::{includable_kind, place_of};

impl Session {
    /// The job post of the open version; empty when it has none.
    pub fn job_text(&self) -> &str {
        self.resume
            .version(&self.version)
            .and_then(|version| version.job.as_ref())
            .map_or("", |job| job.text.as_str())
    }
}

/// "Include" on a keyword that only hidden content has: shows the first hidden node that carries
/// it, with what it sits in, as one undo step.
pub(crate) fn show_keyword(cx: &Context<'_>, keyword: &str) -> Result<Prepared> {
    let job = cx
        .resume
        .version(cx.version)
        .ok_or_else(|| SessionError::UnknownVersion(cx.version.clone()))?
        .job
        .as_ref()
        .filter(|job| !job.text.trim().is_empty())
        .ok_or(SessionError::NoJobText)?;
    let found = match_job(&job.text, cx.resume, cx.version, cx.lang);
    let wanted = keyword.trim().to_lowercase();
    let node = found
        .elsewhere
        .iter()
        .find(|hit| hit.keyword.to_lowercase() == wanted)
        .and_then(|hit| hit.hidden_nodes.iter().find_map(|node| showable(cx, node)))
        .ok_or_else(|| {
            SessionError::NotApplicable(format!("{keyword} is not hidden in this version"))
        })?;
    let prepared = set_included(cx, &node, true)?;
    Ok(match prepared.edit {
        Some(mut edit) => {
            edit.label = tr("Include keyword").into_owned();
            Prepared::of(edit)
        }
        None => prepared,
    })
}

/// The node to show so that the text of `node` shows: the node itself when a version can hide
/// it, else what holds it (the entry of a keyword, the group of a skill, the section of an item).
fn showable(cx: &Context<'_>, node: &NodeId) -> Option<NodeId> {
    if includable_kind(cx.resume, node).is_some() {
        return Some(node.clone());
    }
    match place_of(cx.resume, node)?.parent {
        ParentRef::EntryKeywords { entry } => Some(entry),
        ParentRef::GroupSkills { group } => Some(group),
        ParentRef::SectionBody { section } => Some(section),
        _ => None,
    }
}

/// The Customize panel: the version's theme becomes a custom theme with the choices applied.
/// Dragging a slider is one undo step.
pub(crate) fn customize_theme(
    cx: &Context<'_>,
    customization: &ThemeCustomization,
) -> Result<Prepared> {
    change_theme(cx, |theme| theme.customized(customization))
}

/// Gives the open version the theme `change` makes of its own, as a custom theme stored in
/// the version. Changes of one version in a row are one undo step.
pub(crate) fn change_theme(
    cx: &Context<'_>,
    change: impl FnOnce(&Theme) -> Theme,
) -> Result<Prepared> {
    let version = cx
        .resume
        .version(cx.version)
        .ok_or_else(|| SessionError::UnknownVersion(cx.version.clone()))?;
    let base = base_theme(&version.design);
    let customized = change(&base);
    if customized == base {
        return Ok(Prepared::unchanged());
    }
    let id = if customized.id.starts_with("custom-") {
        customized.id.clone()
    } else {
        format!("custom-{}", customized.id)
    };
    let customized = customized.renamed(&id, &customized.name);
    let file = customized
        .to_file_value()
        .map_err(|error| SessionError::NotApplicable(error.to_string()))?;
    let op = Op::SetVersion {
        version: cx.version.clone(),
        patch: VersionPatch {
            theme: Some(ThemeRef::Custom(file)),
            ..VersionPatch::default()
        },
    };
    Ok(Prepared::of(
        Edit::new(tr("Customize theme"), vec![op])
            .coalescing(CoalesceKey::new(format!("customize:{}", cx.version))),
    ))
}
