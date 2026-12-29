//! What the button of a check finding does: the step the editor takes to fix the problem, from
//! the finding's first target.

use rg_check::{Finding, MissingContact, Rule, Target};
use rg_model::{BodyKind, FieldRef, NodeId};

use crate::contacts::{ContactInput, ContactKind};
use crate::session::Session;

/// The step the editor takes when a finding's button is pressed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FindingStep {
    /// Put the caret in this text.
    Edit(FieldRef),
    /// Open the popover of this contact.
    EditContact(NodeId),
    /// Open the dates of this entry.
    EditDates(NodeId),
    /// Open the link of this entry.
    EditEntryLink(NodeId),
    /// Add an empty entry, group, language or item to this section and edit it.
    AddTo(NodeId),
    /// Open the popover of a new contact, filled in as this draft.
    AddContact(ContactInput),
    /// Show what the open version includes.
    ShowIncluded,
    /// Show this node's place on the page; it has no text to edit.
    Show(NodeId),
    /// Show the photo's controls, where it is hidden, replaced or removed.
    ShowPhoto,
}

impl ContactInput {
    /// What the popover of a new `missing` contact starts with: an empty email address or link.
    pub fn draft(missing: MissingContact) -> Self {
        let (kind, value) = match missing {
            MissingContact::Email => (ContactKind::Email, ""),
            MissingContact::ProfileLink => (ContactKind::Link, ""),
        };
        Self {
            kind,
            value: value.to_owned(),
            region: None,
        }
    }
}

impl Session {
    /// The step the button of `finding` takes; `None` when the finding has nowhere to go.
    pub fn finding_step(&self, finding: &Finding) -> Option<FindingStep> {
        let target = finding.targets.first()?;
        if finding.rule == Rule::PhotoShown {
            return Some(FindingStep::ShowPhoto);
        }
        let node = match target {
            Target::NewContact(missing) => {
                return Some(FindingStep::AddContact(ContactInput::draft(*missing)));
            }
            Target::Field(field) => &field.node,
            Target::Node(node) => node,
        };
        if self.resume.version(node).is_some() {
            return Some(FindingStep::ShowIncluded);
        }
        if self.contact(node).is_some() {
            return Some(FindingStep::EditContact(node.clone()));
        }
        if is_about_dates(finding.rule) && self.entry_dates(node).is_ok() {
            return Some(FindingStep::EditDates(node.clone()));
        }
        if finding.rule == Rule::InvalidLink
            && matches!(target, Target::Node(_))
            && self.entry_link(node).is_ok()
        {
            return Some(FindingStep::EditEntryLink(node.clone()));
        }
        if finding.rule == Rule::EmptySection
            && self
                .section_info(node)
                .is_some_and(|info| info.body != BodyKind::Prose)
        {
            return Some(FindingStep::AddTo(node.clone()));
        }
        Some(match self.field_to_open(target) {
            Some(field) => FindingStep::Edit(field),
            None => FindingStep::Show(node.clone()),
        })
    }
}

/// Whether `rule` is about an entry's dates, which its dates popover fixes.
fn is_about_dates(rule: Rule) -> bool {
    matches!(
        rule,
        Rule::MissingDates
            | Rule::InconsistentDateFormats
            | Rule::OverlappingDates
            | Rule::FutureDates
    )
}
