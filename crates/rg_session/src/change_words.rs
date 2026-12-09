//! What a proposed change does, in words: the label and the lines the review shows for it, so
//! that a change reads the same in its card on the page and in the Agent tab.

use rg_check::language_name;
use rg_i18n::{tr, trf};
use rg_model::{LangTag, NodeId, Resume};

use crate::design::DesignChange;
use crate::proposal::{ChangeKind, PlannedChange};

/// The kind of a change as the review names it: "Design", "New version".
pub(crate) fn label(kind: ChangeKind) -> String {
    match kind {
        ChangeKind::SetField => tr("Text"),
        ChangeKind::SetDates => tr("Dates"),
        ChangeKind::AddEntry => tr("New entry"),
        ChangeKind::AddBullet => tr("New bullet"),
        ChangeKind::AddItem => tr("New item"),
        ChangeKind::AddContact => tr("New contact"),
        ChangeKind::AddSection => tr("New section"),
        ChangeKind::Remove => tr("Removal"),
        ChangeKind::Move => tr("New place"),
        ChangeKind::HideInVersion => tr("Hidden in a version"),
        ChangeKind::ShowInVersion => tr("Shown in a version"),
        ChangeKind::CreateVersion => tr("New version"),
        ChangeKind::SetDesign => tr("Design"),
        ChangeKind::AddLanguage => tr("New language"),
        ChangeKind::SetPrimaryLanguage => tr("Main language"),
        ChangeKind::RenameResume => tr("Resume name"),
        ChangeKind::SetContact => tr("Contact"),
        ChangeKind::SetSectionDisplay => tr("Show the items"),
    }
    .into_owned()
}

/// What `change` changes, a line each: "Density: Regular → Compact". `proposed` is the resume
/// with the whole proposal applied, where every version a change names has its name.
pub(crate) fn details(change: &PlannedChange, proposed: &Resume) -> Vec<String> {
    let before = change
        .before
        .as_deref()
        .filter(|text| !text.trim().is_empty());
    let after = change
        .after
        .as_deref()
        .filter(|text| !text.trim().is_empty());
    match change.kind {
        // A text can be long: what it says now and what it would say, a line each.
        ChangeKind::SetField => before
            .map(|text| trf("Now: {value}", &[("value", &text)]))
            .into_iter()
            .chain(after.map(|text| trf("Proposed: {value}", &[("value", &text)])))
            .collect(),
        ChangeKind::SetDates
        | ChangeKind::RenameResume
        | ChangeKind::CreateVersion
        | ChangeKind::SetContact => replaced(before, after),
        ChangeKind::SetSectionDisplay => {
            let named = |name: Option<&str>| name.map(display_words);
            replaced(named(before).as_deref(), named(after).as_deref())
        }
        ChangeKind::AddEntry
        | ChangeKind::AddBullet
        | ChangeKind::AddItem
        | ChangeKind::AddContact
        | ChangeKind::AddSection => after.map(str::to_owned).into_iter().collect(),
        ChangeKind::Remove | ChangeKind::Move => before.map(str::to_owned).into_iter().collect(),
        ChangeKind::HideInVersion | ChangeKind::ShowInVersion => before
            .map(str::to_owned)
            .into_iter()
            .chain(std::iter::once(trf(
                "Version: {name}",
                &[("name", &version_name(proposed, &change.version))],
            )))
            .collect(),
        ChangeKind::SetDesign => change
            .design
            .as_ref()
            .map_or_default(DesignChange::readable)
            .iter()
            .map(crate::design::SettingChange::line)
            .collect(),
        ChangeKind::AddLanguage | ChangeKind::SetPrimaryLanguage => {
            let named = |tag: Option<&str>| {
                tag.and_then(|tag| tag.parse::<LangTag>().ok())
                    .map(|tag| language_name(&tag))
            };
            replaced(named(before).as_deref(), named(after).as_deref())
        }
    }
}

/// A display of a section's items, by the name a change gives it, as the section settings
/// name it.
fn display_words(name: &str) -> String {
    match name {
        "bullets" => tr("As bullets"),
        _ => tr("In a row"),
    }
    .into_owned()
}

/// "before → after", or only what comes when nothing was there.
fn replaced(before: Option<&str>, after: Option<&str>) -> Vec<String> {
    match (before, after) {
        (Some(before), Some(after)) => vec![trf(
            "{before} → {after}",
            &[("before", &before), ("after", &after)],
        )],
        (None, Some(after)) => vec![after.to_owned()],
        (Some(before), None) => vec![before.to_owned()],
        (None, None) => Vec::new(),
    }
}

/// The name of version `id` in `resume`; the id when it has none.
fn version_name(resume: &Resume, id: &NodeId) -> String {
    resume
        .version(id)
        .map_or_else(|| id.to_string(), |version| version.name.clone())
}
