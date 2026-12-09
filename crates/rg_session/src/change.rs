//! What an intent, an undo or a restore did, for the interface to show.

use rg_model::NodeId;

/// The outcome of one action on a session.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Change {
    /// The document revision after the action. It grows by one for every change of the
    /// document, undo and redo included, and is what cached views are keyed by.
    pub document_revision: u64,
    /// Ids of the nodes the action created, in order, so the editor can focus the first one.
    pub created: Vec<NodeId>,
    /// How many things the action touched: bullets unticked by "Fit to the job", ops of an
    /// agent proposal.
    pub affected: usize,
    /// Label of the step undo would revert.
    pub undo_label: Option<String>,
}

/// `template` ("Undo {action}") with the label: in English with its first letter in lower case,
/// "Undo move section"; other languages keep the label as it is.
pub(crate) fn tooltip(template: &str, label: &str) -> String {
    let mut chars = label.chars();
    let action = match chars.next() {
        Some(first) if rg_i18n::language() == "en" => {
            format!("{}{}", first.to_lowercase(), chars.as_str())
        }
        _ => label.to_owned(),
    };
    template.replace("{action}", &action).trim().to_owned()
}
