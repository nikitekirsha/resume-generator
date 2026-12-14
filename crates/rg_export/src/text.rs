//! Plain-text export: the text a parser receives, in structure order.

use std::borrow::Cow;

use rg_scene::{
    Document, Item, ItemRef, Role, SourceTarget, StructChild, StructNode, ValueKind, item::TextRun,
};

/// Joins the spans of one line: the contacts of a kind, the dates after an entry's title.
const SPAN_SEPARATOR: &str = " | ";

/// Joins the text parts of one block that a decoration separates: an entry's title and its
/// organization, a place and its link.
const PART_SEPARATOR: &str = ", ";

/// The document as plain text in reading order, in the format of the "What a parser receives"
/// dialog.
///
/// The text comes from the runs as they are drawn (case transforms included), so a heading is
/// uppercase exactly when the theme draws it uppercase; nothing is re-cased here. Every block
/// node (name, headline, heading, paragraph, entry heading) is one line, built from the runs the
/// node shows itself and its spans. Runs that a separator artifact divides ("Title · Organization")
/// are joined with `", "`, then the spans follow joined with `" | "`, which gives
/// "Title, Organization | Dates" (the en dash of the dates is written as a hyphen). A paragraph
/// of contacts is two lines: everything that is not a link (location, email, phone) and then the
/// links (`LinkedIn`, GitHub, websites), told apart by the kind of value the runs show. A list item
/// is `- ` and its body; the bullet label is dropped. A section heading is preceded by a blank line. Artifact nodes (rules, separators,
/// dots) are skipped, so a separator such as "  ·  " never reaches the text, and so are figures
/// (the photo).
pub fn plain_text(document: &Document) -> String {
    let mut lines = Vec::new();
    emit(document, &document.structure, &mut lines);
    let mut text = lines.join("\n");
    if !text.is_empty() {
        text.push('\n');
    }
    text
}

/// The inline text of one node and everything below it; used for heading titles in tags too.
pub(crate) fn node_text(document: &Document, node: &StructNode) -> String {
    inline(document, node, &|_| false)
}

fn emit(document: &Document, node: &StructNode, lines: &mut Vec<String>) {
    match node.role {
        // A parser reads no pictures.
        Role::Artifact | Role::Figure => {}
        Role::Document | Role::Section | Role::List | Role::ListBody | Role::Label => {
            let mut own = String::new();
            for child in &node.children {
                match child {
                    StructChild::Item(item) => own.push_str(&run_text(document, *item)),
                    StructChild::Node(child) => {
                        push_line(lines, std::mem::take(&mut own).trim().to_owned());
                        emit(document, child, lines);
                    }
                }
            }
            push_line(lines, own.trim().to_owned());
        }
        Role::H2 => {
            let text = node_text(document, node);
            if !text.is_empty() {
                if !lines.is_empty() {
                    lines.push(String::new());
                }
                lines.push(text);
            }
        }
        Role::ListItem => {
            let text = inline(document, node, &|child| child.role == Role::Label);
            if !text.is_empty() {
                lines.push(format!("- {text}"));
            }
        }
        Role::P => paragraph(document, node, lines),
        Role::H1 | Role::H3 | Role::Span => push_line(lines, node_text(document, node)),
    }
}

/// A paragraph is one line, except that its link spans go on a line of their own after the rest.
fn paragraph(document: &Document, node: &StructNode, lines: &mut Vec<String>) {
    let (link_spans, other_spans): (Vec<&StructNode>, Vec<&StructNode>) = node
        .child_nodes()
        .filter(|child| child.role != Role::Artifact)
        .partition(|child| shows_link(document, child));
    let mut first = vec![parts(document, node)];
    first.extend(other_spans.iter().map(|span| node_text(document, span)));
    push_line(lines, join(first));
    push_line(
        lines,
        join(
            link_spans
                .iter()
                .map(|span| node_text(document, span))
                .collect(),
        ),
    );
}

/// Whether the node shows a link value (a website or profile address).
fn shows_link(document: &Document, node: &StructNode) -> bool {
    node.items()
        .into_iter()
        .any(|item| lookup(document, item).is_some_and(|run| shows(run, ValueKind::Link)))
}

fn push_line(lines: &mut Vec<String>, text: String) {
    if !text.is_empty() {
        lines.push(text);
    }
}

/// The runs a node shows directly, as parts: consecutive runs are one part, and a separator
/// artifact starts the next one. The parts are joined with `", "`.
fn parts(document: &Document, node: &StructNode) -> String {
    let mut parts = Vec::new();
    let mut current = String::new();
    for child in &node.children {
        match child {
            StructChild::Item(item) => current.push_str(&run_text(document, *item)),
            StructChild::Node(child) if child.role == Role::Artifact => {
                parts.push(std::mem::take(&mut current));
            }
            StructChild::Node(_) => {}
        }
    }
    parts.push(current);
    parts
        .iter()
        .map(|part| part.trim())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(PART_SEPARATOR)
}

/// The node's own text followed by the text of each child that is not skipped, joined with the
/// span separator. Artifact children are always skipped.
fn inline(document: &Document, node: &StructNode, skip: &dyn Fn(&StructNode) -> bool) -> String {
    let mut pieces = vec![parts(document, node)];
    for child in node.child_nodes() {
        if child.role != Role::Artifact && !skip(child) {
            pieces.push(inline(document, child, &|_| false));
        }
    }
    join(pieces)
}

fn join(pieces: Vec<String>) -> String {
    pieces
        .into_iter()
        .filter(|piece| !piece.is_empty())
        .collect::<Vec<_>>()
        .join(SPAN_SEPARATOR)
}

fn lookup(document: &Document, item_ref: ItemRef) -> Option<&TextRun> {
    match document
        .pages
        .get(item_ref.page as usize)?
        .items
        .get(item_ref.item as usize)?
    {
        Item::Text(run) => Some(run),
        _ => None,
    }
}

/// The text of a run, empty for an item that is not text. The en dash of a date range is a
/// hyphen, as in the dialog: plain text is meant for forms and assistants that expect ASCII.
fn run_text(document: &Document, item_ref: ItemRef) -> Cow<'_, str> {
    let Some(run) = lookup(document, item_ref) else {
        return Cow::Borrowed("");
    };
    if shows(run, ValueKind::Dates) {
        Cow::Owned(run.text.replace('\u{2013}', "-"))
    } else {
        Cow::Borrowed(run.text.as_str())
    }
}

/// Whether the run shows a value of this kind.
fn shows(run: &TextRun, kind: ValueKind) -> bool {
    matches!(
        &run.source,
        Some(source) if matches!(&source.target, SourceTarget::Value { value, .. } if *value == kind)
    )
}
