//! What an intent, an undo or a restore did, for the bridge to forward to the interface.

use rg_i18n::tr;
use rg_model::NodeId;

/// The outcome of one action on a session.
// The flags are forwarded one by one to the interface; a state machine would only hide them.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Change {
    /// The document revision after the action. It grows by one for every change of the
    /// document, undo and redo included, and is what cached views are keyed by.
    pub document_revision: u64,
    /// Whether the document changed. False for an intent that turned out to be a no-op, for a
    /// date that is kept as a draft and for switching version or language.
    pub document_changed: bool,
    /// Whether the open version or language changed (a new version is opened by creating it;
    /// undoing its creation opens another one).
    pub selection_changed: bool,
    /// The page must be laid out again; [`Session::page`](crate::Session::page) does it lazily.
    pub layout_invalidated: bool,
    /// The screening check, the keyword match and the scores in the outline must be read again.
    pub check_invalidated: bool,
    /// The label of the undo step the action made, undid or redid, such as "Move section".
    pub label: Option<String>,
    /// Ids of the nodes the action created, in order, so the editor can focus the first one.
    pub created: Vec<NodeId>,
    /// How many things the action touched: bullets unticked by "Fit to the job", ops of an
    /// agent proposal.
    pub affected: usize,
    /// Label of the step undo would revert.
    pub undo_label: Option<String>,
    /// Label of the step redo would reapply.
    pub redo_label: Option<String>,
}

impl Change {
    /// The tooltip of the undo button: "Undo move section".
    pub fn undo_tooltip(&self) -> Option<String> {
        self.undo_label
            .as_deref()
            .map(|label| tooltip(&tr("Undo {action}"), label))
    }

    /// The tooltip of the redo button: "Redo move section".
    pub fn redo_tooltip(&self) -> Option<String> {
        self.redo_label
            .as_deref()
            .map(|label| tooltip(&tr("Redo {action}"), label))
    }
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
