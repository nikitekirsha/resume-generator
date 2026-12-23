//! What a proposed change does, in words: the label and the lines the review shows for it, so
//! that a change reads the same in its card on the page and in the Agent tab.

use rg_check::language_name;
use rg_i18n::{tr, trf, trn};
use rg_model::{LangTag, NodeId, Resume};

use crate::design::DesignChange;
use crate::proposal::{ChangeKind, PlannedChange, describe_node};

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
        ChangeKind::UseSharedText => tr("Back to shared"),
        ChangeKind::RenameVersion => tr("Rename version"),
        ChangeKind::RemoveVersion => tr("Delete version"),
        ChangeKind::MoveVersion => tr("Move version"),
        ChangeKind::SetJobPost => tr("Job post"),
        ChangeKind::RemoveLanguage => tr("Remove language"),
        ChangeKind::HideInLanguage => tr("Hidden in a language"),
        ChangeKind::ShowInLanguage => tr("Shown in a language"),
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
        | ChangeKind::RenameVersion
        | ChangeKind::SetContact => replaced(before, after),
        ChangeKind::UseSharedText => {
            let texts = match (before, change.ops.len()) {
                (Some(own), 1) => std::iter::once(trf("Now: {value}", &[("value", &own)]))
                    .chain(after.map(|text| trf("Shared: {value}", &[("value", &text)])))
                    .collect(),
                (_, count) => vec![trn(
                    count as u64,
                    "{count} own text goes back to the shared one",
                    "{count} own texts go back to the shared ones",
                    &[],
                )],
            };
            texts
                .into_iter()
                .chain(std::iter::once(version_line(proposed, &change.version)))
                .collect()
        }
        ChangeKind::SetJobPost => replaced(before, after)
            .into_iter()
            .chain(std::iter::once(version_line(proposed, &change.version)))
            .collect(),
        ChangeKind::SetSectionDisplay => {
            let named = |name: Option<&str>| name.map(display_words);
            replaced(named(before).as_deref(), named(after).as_deref())
        }
        ChangeKind::AddEntry
        | ChangeKind::AddBullet
        | ChangeKind::AddItem
        | ChangeKind::AddContact
        | ChangeKind::AddSection => after.map(str::to_owned).into_iter().collect(),
        ChangeKind::Remove
        | ChangeKind::Move
        | ChangeKind::RemoveVersion
        | ChangeKind::MoveVersion => before.map(str::to_owned).into_iter().collect(),
        ChangeKind::HideInVersion | ChangeKind::ShowInVersion => before
            .map(str::to_owned)
            .into_iter()
            .chain(std::iter::once(version_line(proposed, &change.version)))
            .collect(),
        ChangeKind::SetDesign => {
            let design = change.design.as_ref();
            // A change for one kind of section says which, in the words of its heading.
            let section = design
                .and_then(|design| design.section.as_deref())
                .and_then(|kind| {
                    proposed
                        .sections
                        .iter()
                        .find(|section| section.kind.name() == kind)
                })
                .and_then(|section| {
                    describe_node(proposed, &section.id, &proposed.languages.primary)
                })
                .map(|name| trf("Section: {name}", &[("name", &name)]));
            section
                .into_iter()
                .chain(
                    design
                        .map_or_default(DesignChange::readable)
                        .iter()
                        .map(crate::design::SettingChange::line),
                )
                .collect()
        }
        ChangeKind::HideInLanguage | ChangeKind::ShowInLanguage => before
            .map(str::to_owned)
            .into_iter()
            .chain(
                after
                    .and_then(|tag| tag.parse::<LangTag>().ok())
                    .map(|tag| trf("Language: {name}", &[("name", &language_name(&tag))])),
            )
            .collect(),
        ChangeKind::AddLanguage | ChangeKind::SetPrimaryLanguage | ChangeKind::RemoveLanguage => {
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

/// "Version: Senior", the version a change is for.
fn version_line(resume: &Resume, id: &NodeId) -> String {
    trf("Version: {name}", &[("name", &version_name(resume, id))])
}

/// The name of version `id` in `resume`; the id when it has none.
fn version_name(resume: &Resume, id: &NodeId) -> String {
    resume
        .version(id)
        .map_or_else(|| id.to_string(), |version| version.name.clone())
}
