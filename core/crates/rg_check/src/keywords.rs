//! Matching a job post against a version: which keywords it has, which exist elsewhere in the
//! resume, which are missing, and whether the headline matches the job title.

use std::collections::{BTreeMap, HashMap, HashSet};

use rg_model::{FieldKind, FieldRef, LangTag, NodeId, Resume};
use serde::Serialize;

use crate::content::{Place, content, effective_text, version_or_default};
use crate::tokens::{Token, tokenize};
use crate::vocabulary::{Category, TermId, vocabulary};

/// A job title longer than this many words is a sentence, not a title.
const MAX_TITLE_WORDS: usize = 8;

/// Words of a job title that say nothing about the job.
const TITLE_STOPWORDS: &[&str] = &[
    "a", "an", "and", "at", "bei", "d", "der", "die", "das", "f", "fuer", "für", "for", "gn", "i",
    "im", "in", "m", "mfd", "mwd", "fmd", "wmd", "of", "oder", "or", "the", "to", "und", "w",
    "with", "x",
];

/// A keyword of the job post and where the resume has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct KeywordHit {
    /// The canonical spelling, for example "PostgreSQL" for "Postgres".
    pub keyword: String,
    /// The kind of term.
    pub category: Category,
    /// How many times the job post mentions it; the more, the more it weighs.
    pub mentions: usize,
    /// Where the resume has it: for a keyword in the version, the places the version shows; for
    /// one elsewhere, the places that are hidden in the version ("Spark · in “Brightpath”");
    /// empty for a keyword the resume lacks.
    pub places: Vec<Place>,
    /// For a keyword elsewhere: the nodes whose texts carry it and are hidden (a bullet, an
    /// entry, a skill, a keyword), in document order. Showing the first one makes the version
    /// have the keyword; empty for the other lists.
    pub hidden_nodes: Vec<NodeId>,
    #[serde(skip)]
    pub(crate) term: TermId,
}

/// How the version's headline compares with the title of the job.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TitleMatch {
    /// The title found in the post, for example "Staff Data Engineer"; empty when the post has
    /// no recognizable title.
    pub job_title: String,
    /// The words of that title, without filler words.
    pub words: Vec<String>,
    /// The words the version's headline lacks, for example `Staff`.
    pub missing: Vec<String>,
}

impl TitleMatch {
    /// Whether the headline has every word of the job title (also when there is no title).
    pub fn is_match(&self) -> bool {
        self.missing.is_empty()
    }
}

/// The result of matching a job post against a version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct KeywordMatch {
    /// The language the version was read in.
    pub lang: LangTag,
    /// The title comparison.
    pub title: TitleMatch,
    /// Keywords the version shows ("Matches · 18"), most mentioned first.
    pub in_version: Vec<KeywordHit>,
    /// Keywords only in content the version hides ("You have it, but not in this version").
    pub elsewhere: Vec<KeywordHit>,
    /// Keywords the resume does not have at all ("Not in the resume").
    pub missing: Vec<KeywordHit>,
    /// Keywords the user marked as not relevant; they are not counted.
    pub ignored: Vec<KeywordHit>,
}

impl KeywordMatch {
    /// The keywords in the version: the 18 of "18 of 26 keywords are in this version".
    pub fn matched(&self) -> usize {
        self.in_version.len()
    }

    /// The keywords that count: the 26. Ignored keywords are not part of it.
    pub fn total(&self) -> usize {
        self.in_version.len() + self.elsewhere.len() + self.missing.len()
    }

    /// The keywords that count, whether or not the version has them.
    pub(crate) fn terms(&self) -> HashSet<TermId> {
        self.in_version
            .iter()
            .chain(&self.elsewhere)
            .chain(&self.missing)
            .map(|hit| hit.term)
            .collect()
    }
}

/// Finds the keywords of `job_text` and says where `resume` has them.
///
/// Keywords are terms of the embedded vocabulary (with aliases, multi-word terms, plural
/// endings and punctuation ignored), listed by how often the post mentions them. A keyword is
/// in the version when a text the version shows has it, elsewhere when only hidden entries,
/// bullets or sections do, and missing otherwise. Keywords in the version's
/// `job.ignored_keywords` (compared in lowercase) are listed apart and not counted. The title
/// of the job is the first line of the post up to a dash, comma, colon, bracket or full stop.
pub fn match_job(
    job_text: &str,
    resume: &Resume,
    version: &NodeId,
    lang: &LangTag,
) -> KeywordMatch {
    let version_data = version_or_default(resume, version);
    let vocabulary = vocabulary();

    let mut mentions: BTreeMap<TermId, usize> = BTreeMap::new();
    let mut order = Vec::new();
    for found in vocabulary.find(job_text) {
        let count = mentions.entry(found.term).or_insert(0);
        if *count == 0 {
            order.push(found.term);
        }
        *count += 1;
    }

    let mut shown: HashMap<TermId, Vec<Place>> = HashMap::new();
    let mut hidden: HashMap<TermId, Vec<Place>> = HashMap::new();
    let mut hidden_nodes: HashMap<TermId, Vec<NodeId>> = HashMap::new();
    for located in content(resume, &version_data, lang) {
        let terms: HashSet<TermId> = vocabulary
            .find(&located.text)
            .into_iter()
            .map(|f| f.term)
            .collect();
        for term in terms.into_iter().filter(|t| mentions.contains_key(t)) {
            if !located.visible {
                let nodes = hidden_nodes.entry(term).or_default();
                if !nodes.contains(&located.field.node) {
                    nodes.push(located.field.node.clone());
                }
            }
            let places = if located.visible {
                &mut shown
            } else {
                &mut hidden
            };
            let list = places.entry(term).or_default();
            if !list.contains(&located.place) {
                list.push(located.place.clone());
            }
        }
    }

    let ignored: HashSet<String> = version_data
        .job
        .as_ref()
        .map(|job| {
            job.ignored_keywords
                .iter()
                .map(|k| k.to_lowercase())
                .collect()
        })
        .unwrap_or_default();

    let mut result = KeywordMatch {
        lang: lang.clone(),
        title: title_match(job_text, resume, &version_data, lang),
        in_version: Vec::new(),
        elsewhere: Vec::new(),
        missing: Vec::new(),
        ignored: Vec::new(),
    };
    for term in order {
        let info = &vocabulary.terms[term];
        let mut hit = KeywordHit {
            keyword: info.name.clone(),
            category: info.category,
            mentions: mentions[&term],
            places: Vec::new(),
            hidden_nodes: Vec::new(),
            term,
        };
        if ignored.contains(&info.name.to_lowercase()) {
            result.ignored.push(hit);
        } else if let Some(places) = shown.remove(&term) {
            hit.places = places;
            result.in_version.push(hit);
        } else if let Some(places) = hidden.remove(&term) {
            hit.places = places;
            hit.hidden_nodes = hidden_nodes.remove(&term).unwrap_or_default();
            result.elsewhere.push(hit);
        } else {
            result.missing.push(hit);
        }
    }
    for list in [
        &mut result.in_version,
        &mut result.elsewhere,
        &mut result.missing,
        &mut result.ignored,
    ] {
        list.sort_by_key(|hit| std::cmp::Reverse(hit.mentions));
    }
    result
}

fn title_match(
    job_text: &str,
    resume: &Resume,
    version: &rg_model::Version,
    lang: &LangTag,
) -> TitleMatch {
    let job_title = job_title(job_text);
    let words = title_words(&job_title);
    let field = FieldRef::new(NodeId::header(), FieldKind::Headline);
    let headline = effective_text(
        version,
        &field,
        &resume.header.headline,
        lang,
        &resume.languages.primary,
    );
    let present: HashSet<String> = tokenize(&headline).into_iter().map(|t| t.stem).collect();
    let missing = words
        .iter()
        .filter(|word| {
            tokenize(word)
                .first()
                .is_none_or(|token| !present.contains(&token.stem))
        })
        .cloned()
        .collect();
    TitleMatch {
        job_title,
        words,
        missing,
    }
}

/// Labels a post may put before its title.
const TITLE_LABELS: &[&str] = &[
    "job title",
    "title",
    "position",
    "role",
    "stelle",
    "jobtitel",
];

/// The title of the post: its first line up to the first dash, bar, comma, colon, bracket, "at"
/// or sentence end. A label such as "Job title:" is skipped. Empty when the result is longer
/// than a title can be.
fn job_title(text: &str) -> String {
    let line = text
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("");
    let line = match line.split_once(':') {
        Some((label, rest)) if TITLE_LABELS.contains(&label.trim().to_lowercase().as_str()) => {
            rest.trim()
        }
        _ => line,
    };
    let mut end = line.len();
    for separator in [
        " — ", " – ", " - ", " | ", ",", ":", "(", " @ ", " at ", " bei ", "; ",
    ] {
        if let Some(at) = line.find(separator) {
            end = end.min(at);
        }
    }
    if let Some(at) = sentence_end(line) {
        end = end.min(at);
    }
    let title = line[..end].trim();
    if title.split_whitespace().count() > MAX_TITLE_WORDS {
        String::new()
    } else {
        title.to_owned()
    }
}

/// The index of a full stop followed by a space that ends a sentence; "Sr. Engineer" does not.
fn sentence_end(line: &str) -> Option<usize> {
    line.match_indices(". ").map(|(at, _)| at).find(|at| {
        let word = line[..*at].rsplit(' ').next().unwrap_or("");
        word.chars().count() > 3
    })
}

fn title_words(title: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    tokenize(title)
        .into_iter()
        .filter(|t| !TITLE_STOPWORDS.contains(&t.stem.as_str()) && seen.insert(t.stem.clone()))
        .map(|Token { raw, .. }| raw)
        .collect()
}
