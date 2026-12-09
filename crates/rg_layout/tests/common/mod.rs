//! Shared helpers of the layout tests.

#![allow(dead_code)] // each test file uses a part of this

use std::fmt::Write;

use rg_layout::{Language, Layout, LayoutOptions, Layouter};
use rg_model::fixtures::alex_morgan;
use rg_model::{LangTag, NodeId, PageSize, ResolvedResume, Resume, SectionBody, resolve};
use rg_scene::{Document, Item, ItemRef, Role, StructChild, StructNode};
use rg_theme::{Theme, builtin};

pub fn senior(resume: &Resume) -> NodeId {
    resume.versions[0].id.clone()
}

pub fn resolved(resume: &Resume, lang: &str) -> ResolvedResume {
    resolve(resume, &senior(resume), &LangTag::parse(lang).unwrap())
}

pub fn options(lang: &str) -> LayoutOptions {
    LayoutOptions {
        language: Language::from_code(lang),
        ..LayoutOptions::default()
    }
}

pub fn lay_out(
    layouter: &mut Layouter,
    resolved: &ResolvedResume,
    theme: &Theme,
    page: PageSize,
    lang: &str,
) -> Layout {
    layouter.layout(resolved, theme, page, &options(lang))
}

pub fn themes() -> &'static [Theme] {
    builtin()
}

/// The sample resume: Summary, three jobs, Skills, Education, Languages (the
/// fixture's "Senior" version, which also shows the Brightpath job).
pub fn sample_resume() -> Resume {
    let mut resume = alex_morgan();
    let en = LangTag::parse("en").unwrap();
    let brightpath = resume
        .sections
        .iter()
        .find_map(|section| match &section.body {
            SectionBody::Entries(entries) => entries
                .iter()
                .find(|entry| entry.organization.get(&en) == Some("Brightpath")),
            _ => None,
        })
        .map(|entry| entry.id.clone())
        .unwrap();
    resume.versions[0].excluded.remove(&brightpath);
    resume
}

/// The text of one run of the document.
pub fn run_text(document: &Document, item: rg_scene::ItemRef) -> Option<&str> {
    match &document.pages[item.page as usize].items[item.item as usize] {
        Item::Text(run) => Some(&run.text),
        _ => None,
    }
}

/// Text runs of content nodes (not artifacts) in structure order, concatenated.
pub fn reading_order(document: &Document) -> String {
    let mut out = String::new();
    document.structure.walk_items(&mut |node, item| {
        if node.role == Role::Artifact {
            return;
        }
        if let Some(text) = run_text(document, item) {
            out.push_str(text);
            out.push('\n');
        }
    });
    out
}

/// The structure as an indented outline with the text of every run in reading order; artifact
/// text is quoted. A node that holds only items is one line (`P ["text"] links=1`); a node with
/// child nodes is its role followed by its children in order, with the items it shows itself
/// between them as `- ["text"]` lines.
pub fn outline(document: &Document) -> String {
    /// The texts and link count of a run of items, as `["a", "b"] links=1`.
    fn items_shown(document: &Document, items: &[ItemRef]) -> String {
        let texts: Vec<&str> = items
            .iter()
            .filter_map(|item| run_text(document, *item))
            .collect();
        let links = items
            .iter()
            .filter(|item| {
                matches!(
                    document.pages[item.page as usize].items[item.item as usize],
                    Item::Link(_)
                )
            })
            .count();
        let mut shown = String::new();
        if !texts.is_empty() {
            write!(shown, " {texts:?}").unwrap();
        }
        if links > 0 {
            write!(shown, " links={links}").unwrap();
        }
        shown
    }

    fn visit(document: &Document, node: &StructNode, depth: usize, out: &mut String) {
        let indent = "  ".repeat(depth);
        if node.child_nodes().next().is_none() {
            let items: Vec<ItemRef> = node.own_items().collect();
            let shown = items_shown(document, &items);
            if node.role == Role::Artifact && !shown.contains('[') {
                writeln!(out, "{indent}Artifact x{}", items.len()).unwrap();
            } else {
                writeln!(out, "{indent}{:?}{shown}", node.role).unwrap();
            }
            return;
        }
        writeln!(out, "{indent}{:?}", node.role).unwrap();
        let mut pending: Vec<ItemRef> = Vec::new();
        let flush = |pending: &mut Vec<ItemRef>, out: &mut String| {
            if !pending.is_empty() {
                let shown = items_shown(document, pending);
                writeln!(out, "{indent}  -{shown}").unwrap();
                pending.clear();
            }
        };
        for child in &node.children {
            match child {
                StructChild::Item(item) => pending.push(*item),
                StructChild::Node(child) => {
                    flush(&mut pending, out);
                    visit(document, child, depth + 1, out);
                }
            }
        }
        flush(&mut pending, out);
    }
    let mut out = String::new();
    visit(document, &document.structure, 0, &mut out);
    out
}
