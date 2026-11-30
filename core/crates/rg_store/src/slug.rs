//! File names derived from resume names.

const MAX_SLUG_LEN: usize = 60;
const FALLBACK: &str = "resume";

/// Names that cannot be used as a file stem: ours (`index.json`, `library.json`) and the ones Windows reserves.
pub(crate) fn is_reserved(slug: &str) -> bool {
    matches!(slug, "index" | "library" | "con" | "prn" | "aux" | "nul")
        || ["com", "lpt"].iter().any(|prefix| {
            slug.strip_prefix(prefix)
                .is_some_and(|n| matches!(n.as_bytes(), [b'1'..=b'9']))
        })
}

/// Lowercase ASCII words of `name` joined by `-`: "Инженер данных" becomes "inzhener-dannykh".
/// A name without letters or digits gives "resume".
pub fn slugify(name: &str) -> String {
    let mut slug = String::new();
    let mut word_break = false;
    for c in deunicode::deunicode(name).chars() {
        if c.is_ascii_alphanumeric() {
            if word_break && !slug.is_empty() {
                slug.push('-');
            }
            word_break = false;
            slug.push(c.to_ascii_lowercase());
        } else {
            word_break = true;
        }
    }
    slug.truncate(MAX_SLUG_LEN);
    let slug = slug.trim_end_matches('-');
    if slug.is_empty() {
        FALLBACK.to_owned()
    } else {
        slug.to_owned()
    }
}

/// `base`, or the first of `base-2`, `base-3`, ... that `taken` does not claim.
pub(crate) fn first_free(base: &str, taken: impl Fn(&str) -> bool) -> String {
    (1..=u32::MAX)
        .map(|n| match n {
            1 => base.to_owned(),
            n => format!("{base}-{n}"),
        })
        .find(|candidate| !taken(candidate))
        .unwrap_or_else(|| format!("{base}-{}", u32::MAX))
}

/// Whether a file stem is `slug` or `slug-<n>`, the names a resume with this slug may keep.
pub(crate) fn stem_belongs_to(stem: &str, slug: &str) -> bool {
    stem == slug
        || stem
            .strip_prefix(slug)
            .and_then(|rest| rest.strip_prefix('-'))
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_are_lowercase_ascii_words_joined_by_dashes() {
        assert_eq!(slugify("Data engineer"), "data-engineer");
        assert_eq!(slugify("  Platform · Stripe!! "), "platform-stripe");
        assert_eq!(slugify("Инженер данных"), "inzhener-dannykh");
        assert_eq!(slugify("Müller – Ärztin"), "muller-arztin");
        assert_eq!(slugify("***"), "resume");
        assert_eq!(slugify(""), "resume");
    }

    #[test]
    fn long_names_are_cut_without_a_trailing_dash() {
        let slug = slugify(&"word ".repeat(30));
        assert!(slug.len() <= MAX_SLUG_LEN && !slug.ends_with('-'));
    }

    #[test]
    fn the_first_free_name_gets_the_smallest_counter() {
        let taken = ["a", "a-2", "a-4"];
        assert_eq!(first_free("a", |c| taken.contains(&c)), "a-3");
        assert_eq!(first_free("b", |c| taken.contains(&c)), "b");
    }

    #[test]
    fn reserved_stems_are_recognized() {
        assert!(is_reserved("index") && is_reserved("library") && is_reserved("con"));
        assert!(is_reserved("com3"));
        assert!(!is_reserved("com10") && !is_reserved("data-engineer"));
    }

    #[test]
    fn a_stem_belongs_to_its_slug_with_an_optional_counter() {
        assert!(stem_belongs_to("data", "data"));
        assert!(stem_belongs_to("data-2", "data"));
        assert!(!stem_belongs_to("data-engineer", "data"));
        assert!(!stem_belongs_to("data-", "data"));
        assert!(!stem_belongs_to("data", "data-2"));
    }
}
