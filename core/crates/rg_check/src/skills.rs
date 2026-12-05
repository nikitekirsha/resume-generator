//! Skills that nothing in the resume backs up.

use std::collections::HashSet;

use rg_i18n::{tr, trf, trn};
use rg_model::FieldKind;

use crate::check::Findings;
use crate::content::Located;
use crate::finding::{Finding, Rule, Target};
use crate::tokens::{Token, contains_phrase, tokenize};
use crate::vocabulary::{TermId, vocabulary};

/// What a skill name is matched against: the vocabulary terms and the words of one text.
struct Evidence {
    terms: HashSet<TermId>,
    tokens: Vec<Token>,
}

impl Evidence {
    fn of(text: &str) -> Self {
        let tokens = tokenize(text);
        let terms = vocabulary()
            .find_in(&tokens)
            .into_iter()
            .map(|f| f.term)
            .collect();
        Self { terms, tokens }
    }
}

/// Skills the version lists that no other text of the version mentions: not a bullet, a
/// description, an entry's keywords, the summary or the headline. A skill counts as mentioned
/// when the text names the same vocabulary term ("Postgres" backs "PostgreSQL") or contains the
/// skill's words. Nothing is reported when the version has no other text at all, because then
/// every skill would be reported.
pub(crate) fn check_skills(content: &[Located], out: &mut Findings) {
    let backing: Vec<Evidence> = content
        .iter()
        .filter(|l| l.visible && !matches!(l.field.field, FieldKind::Skill))
        .map(|l| Evidence::of(&l.text))
        .collect();
    if backing.is_empty() {
        return;
    }
    let mut seen = HashSet::new();
    let mut names = Vec::new();
    let mut targets = Vec::new();
    for skill in content
        .iter()
        .filter(|l| l.visible && l.field.field == FieldKind::Skill)
    {
        if !seen.insert(skill.text.to_lowercase()) {
            continue;
        }
        let own = Evidence::of(&skill.text);
        let backed = backing.iter().any(|text| {
            !own.terms.is_disjoint(&text.terms) || contains_phrase(&text.tokens, &own.tokens)
        });
        if !backed {
            names.push(skill.text.clone());
            targets.push(Target::Field(skill.field.clone()));
        }
    }
    if names.is_empty() {
        return;
    }
    let (title, detail) = match names.as_slice() {
        [one] => (
            trf("{skill} is listed in Skills only", &[("skill", one)]),
            tr("Back it with a bullet, or drop it."),
        ),
        [a, b] => (
            trf(
                "{a} and {b} are listed in Skills only",
                &[("a", a), ("b", b)],
            ),
            tr("Back them with bullets, or drop them."),
        ),
        [a, b, c] => (
            trf(
                "{a}, {b} and {c} are listed in Skills only",
                &[("a", a), ("b", b), ("c", c)],
            ),
            tr("Back them with bullets, or drop them."),
        ),
        many => (
            trn(
                many.len() as u64,
                "{count} skill is listed in Skills only",
                "{count} skills are listed in Skills only",
                &[],
            ),
            tr("Back them with bullets, or drop them."),
        ),
    };
    out.hints
        .push(Finding::new(Rule::SkillsOnlyInSkills, title, detail).with_targets(targets));
}
