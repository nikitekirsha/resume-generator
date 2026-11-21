//! The embedded vocabulary of skills, tools and terms, and finding its terms in text.
//!
//! The vocabulary lives in `data/vocabulary.txt`, one term per line as
//! `category|Canonical|alias;alias`. It serves two purposes: extracting the keywords of a job post
//! and suggesting tags while the user types a skill.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Serialize;

use crate::tokens::{Token, tokenize};

const SOURCE: &str = include_str!("../data/vocabulary.txt");

/// The kind of a vocabulary term.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    /// Programming and markup languages.
    Language,
    /// Web frameworks, libraries and practices.
    Web,
    /// Mobile and game platforms.
    Mobile,
    /// Databases and warehouses.
    Database,
    /// Data engineering, analytics and BI.
    Data,
    /// Machine learning and AI.
    Ai,
    /// Cloud providers and services.
    Cloud,
    /// Infrastructure, delivery and operations.
    Devops,
    /// Security and compliance.
    Security,
    /// Ways of working and engineering practices.
    Method,
    /// General work tools.
    Tool,
    /// Design.
    Design,
    /// Product management.
    Product,
    /// Marketing and sales.
    Marketing,
    /// Finance and accounting.
    Finance,
    /// General business skills.
    Business,
}

impl Category {
    fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "language" => Self::Language,
            "web" => Self::Web,
            "mobile" => Self::Mobile,
            "database" => Self::Database,
            "data" => Self::Data,
            "ai" => Self::Ai,
            "cloud" => Self::Cloud,
            "devops" => Self::Devops,
            "security" => Self::Security,
            "method" => Self::Method,
            "tool" => Self::Tool,
            "design" => Self::Design,
            "product" => Self::Product,
            "marketing" => Self::Marketing,
            "finance" => Self::Finance,
            "business" => Self::Business,
            _ => return None,
        })
    }
}

/// Index of a term in the vocabulary.
pub(crate) type TermId = usize;

/// One name of a term: the words it is matched by.
struct Phrase {
    stems: Vec<String>,
    /// The words as they must be written, for names that are also ordinary words or letters.
    exact: Option<Vec<String>>,
}

pub(crate) struct Term {
    pub name: String,
    pub category: Category,
    /// Alternative names to show in suggestions (exact-case ones included).
    aliases: Vec<String>,
}

pub(crate) struct Vocabulary {
    pub terms: Vec<Term>,
    /// Phrases by their first stem, longest first.
    index: HashMap<String, Vec<(Phrase, TermId)>>,
}

/// A term found in a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Found {
    pub term: TermId,
}

impl Vocabulary {
    fn parse(source: &str) -> Self {
        let mut terms = Vec::new();
        let mut index: HashMap<String, Vec<(Phrase, TermId)>> = HashMap::new();
        for line in source
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
        {
            let mut parts = line.split('|');
            let (Some(category), Some(canonical), Some(aliases)) =
                (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            let Some(category) = Category::parse(category) else {
                continue;
            };
            let id = terms.len();
            let (name, name_exact) = split_exact(canonical);
            let alias_names: Vec<(&str, bool)> = aliases
                .split(';')
                .filter(|a| !a.is_empty())
                .map(split_exact)
                .collect();
            for (text, exact) in
                std::iter::once((name, name_exact)).chain(alias_names.iter().copied())
            {
                let tokens = tokenize(text);
                let Some(first) = tokens.first() else {
                    continue;
                };
                let phrase = Phrase {
                    stems: tokens.iter().map(|t| t.stem.clone()).collect(),
                    exact: exact.then(|| tokens.iter().map(|t| t.raw.clone()).collect()),
                };
                index
                    .entry(first.stem.clone())
                    .or_default()
                    .push((phrase, id));
            }
            terms.push(Term {
                name: name.to_owned(),
                category,
                aliases: alias_names.iter().map(|(a, _)| (*a).to_owned()).collect(),
            });
        }
        for phrases in index.values_mut() {
            phrases.sort_by_key(|(phrase, _)| std::cmp::Reverse(phrase.stems.len()));
        }
        Self { terms, index }
    }

    /// The terms of `text` in reading order, one entry per mention. A mention is the longest
    /// phrase that starts at a word, so "machine learning" is one mention, not two.
    pub fn find(&self, text: &str) -> Vec<Found> {
        self.find_in(&tokenize(text))
    }

    pub fn find_in(&self, tokens: &[Token]) -> Vec<Found> {
        let mut found = Vec::new();
        let mut at = 0;
        while at < tokens.len() {
            let hit = self.index.get(&tokens[at].stem).and_then(|phrases| {
                phrases
                    .iter()
                    .find(|(phrase, _)| matches_at(phrase, &tokens[at..]))
            });
            if let Some((phrase, term)) = hit {
                found.push(Found { term: *term });
                at += phrase.stems.len();
            } else {
                at += 1;
            }
        }
        found
    }
}

fn split_exact(name: &str) -> (&str, bool) {
    name.strip_prefix('=').map_or((name, false), |n| (n, true))
}

fn matches_at(phrase: &Phrase, tokens: &[Token]) -> bool {
    phrase.stems.len() <= tokens.len()
        && phrase.stems.iter().zip(tokens).all(|(s, t)| *s == t.stem)
        && phrase
            .exact
            .as_ref()
            .is_none_or(|exact| exact.iter().zip(tokens).all(|(raw, t)| *raw == t.raw))
}

/// The shared vocabulary, parsed on first use.
pub(crate) fn vocabulary() -> &'static Vocabulary {
    static VOCABULARY: OnceLock<Vocabulary> = OnceLock::new();
    VOCABULARY.get_or_init(|| Vocabulary::parse(SOURCE))
}

/// A suggestion for a tag input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Suggestion {
    /// The canonical spelling.
    pub name: &'static str,
    /// What kind of term it is.
    pub category: Category,
}

/// The number of terms in the vocabulary.
pub fn vocabulary_len() -> usize {
    vocabulary().terms.len()
}

/// Terms whose name starts with `prefix`, then terms with an alternative name or a word that
/// starts with it, each group in alphabetical order, at most `limit` in all. The comparison
/// ignores case; an empty prefix lists the vocabulary alphabetically.
pub fn search_vocabulary(prefix: &str, limit: usize) -> Vec<Suggestion> {
    let prefix = prefix.trim().to_lowercase();
    let mut ranked: Vec<(u8, String, &'static Term)> = vocabulary()
        .terms
        .iter()
        .filter_map(|term| {
            let name = term.name.to_lowercase();
            let rank = if name.starts_with(&prefix) {
                0
            } else if term
                .aliases
                .iter()
                .any(|a| a.to_lowercase().starts_with(&prefix))
            {
                1
            } else if name.split_whitespace().any(|w| w.starts_with(&prefix)) {
                2
            } else {
                return None;
            };
            Some((rank, name, term))
        })
        .collect();
    ranked.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    ranked
        .into_iter()
        .take(limit)
        .map(|(_, _, term)| Suggestion {
            name: term.name.as_str(),
            category: term.category,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use pretty_assertions::assert_eq;

    use super::*;

    fn names(text: &str) -> Vec<&'static str> {
        vocabulary()
            .find(text)
            .into_iter()
            .map(|f| vocabulary().terms[f.term].name.as_str())
            .collect()
    }

    #[test]
    fn the_vocabulary_has_hundreds_of_terms_in_every_category() {
        assert!(vocabulary_len() >= 450, "{}", vocabulary_len());
        let categories: HashSet<_> = vocabulary().terms.iter().map(|t| t.category).collect();
        assert_eq!(categories.len(), 16);
    }

    #[test]
    fn every_line_of_the_data_file_is_well_formed() {
        let lines = SOURCE
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .count();
        assert_eq!(lines, vocabulary_len());
    }

    #[test]
    fn no_name_belongs_to_two_terms() {
        let mut seen: HashMap<(Vec<String>, Option<Vec<String>>), &str> = HashMap::new();
        for phrases in vocabulary().index.values() {
            for (phrase, id) in phrases {
                let name = vocabulary().terms[*id].name.as_str();
                let key = (phrase.stems.clone(), phrase.exact.clone());
                if let Some(other) = seen.insert(key, name) {
                    assert_eq!(other, name, "{:?}", phrase.stems);
                }
            }
        }
    }

    #[test]
    fn aliases_resolve_to_the_canonical_term() {
        let cases = [
            ("We run Postgres and k8s", vec!["PostgreSQL", "Kubernetes"]),
            ("Experience with PySpark", vec!["Apache Spark"]),
            ("node.js or NodeJS", vec!["Node.js", "Node.js"]),
            ("TF, ReactJS, golang", vec!["React", "Go"]),
        ];
        for (text, expected) in cases {
            assert_eq!(names(text), expected, "{text}");
        }
    }

    #[test]
    fn short_names_that_are_ordinary_words_need_their_exact_case() {
        assert_eq!(names("Experience in Go and R, plus C"), ["Go", "R", "C"]);
        assert_eq!(names("go to market, or r and c"), ["Go-to-Market"]);
    }

    #[test]
    fn the_longest_phrase_wins() {
        assert_eq!(
            names("machine learning on Apache Spark"),
            ["Machine Learning", "Apache Spark"]
        );
        assert_eq!(names("Spring Boot"), ["Spring Boot"]);
    }

    #[test]
    fn plurals_and_punctuation_do_not_matter() {
        assert_eq!(
            names("data pipelines, microservices; CI/CD."),
            ["Data Pipeline", "Microservices", "CI/CD"]
        );
        assert_eq!(names("C++/C#"), ["C++", "C#"]);
    }

    #[test]
    fn suggestions_start_with_names_that_begin_with_the_prefix() {
        let found: Vec<_> = search_vocabulary("py", 10).iter().map(|s| s.name).collect();
        assert_eq!(found, ["pytest", "Python", "PyTorch", "Apache Spark"]);
        let names: Vec<_> = search_vocabulary("postgres", 5)
            .iter()
            .map(|s| s.name)
            .collect();
        assert_eq!(names, ["PostgreSQL"]);
    }

    #[test]
    fn suggestions_respect_the_limit_and_find_inner_words() {
        assert_eq!(search_vocabulary("", 7).len(), 7);
        assert!(
            search_vocabulary("learning", 10)
                .iter()
                .any(|s| s.name == "Machine Learning")
        );
        assert_eq!(search_vocabulary("zzzz", 10).len(), 0);
    }
}
