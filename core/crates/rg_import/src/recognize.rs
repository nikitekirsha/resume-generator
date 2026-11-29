//! The live counter of the paste dialog.

use rg_model::SectionKind;

use crate::language::detect;
use crate::line::lines_from_text;
use crate::parse::model::ParsedBody;
use crate::parse::{Context, parse};

/// What the text recognizes so far: "142 words · 6 sections and 2 jobs recognized so far".
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Recognition {
    /// Words in the text.
    pub words: usize,
    /// Sections found (headings and the summary of a header without a heading).
    pub sections: usize,
    /// Jobs: entries of the experience sections.
    pub jobs: usize,
}

/// Counts what the importer would recognize in `text`. A pure function of the text, cheap enough
/// to call on every keystroke or paste (the work is linear in the length of the text).
pub fn recognize(text: &str) -> Recognition {
    let lines = lines_from_text(text);
    let words = text.split_whitespace().count();
    if lines.is_empty() {
        return Recognition::default();
    }
    let context = Context {
        // Two-digit years do not change what is recognized, only how it is read.
        today: rg_model::PartialDate {
            year: 2026,
            month: Some(1),
        },
        language: detect(text),
    };
    let parsed = parse(&lines, context);
    let jobs = parsed
        .sections
        .iter()
        .filter(|s| s.kind == SectionKind::Experience)
        .map(|s| match &s.body {
            ParsedBody::Entries(entries) => entries.len(),
            _ => 0,
        })
        .sum();
    Recognition {
        words,
        sections: parsed.sections.len(),
        jobs,
    }
}
