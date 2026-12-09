//! The languages of a resume as the title bar and the languages dialog show them.

use rg_check::{RESUME_LANGUAGES, language_name};
use rg_i18n::trn;
use rg_model::{FieldRef, LangTag, resolve, untranslated_fields};

use crate::session::Session;

/// One language of the resume.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanguageStatus {
    /// The language.
    pub lang: LangTag,
    /// Whether it is the main language, which holds the original texts.
    pub primary: bool,
    /// Whether "Export all versions" includes it.
    pub exported: bool,
    /// How many texts of the open version it lacks; always 0 for the main language.
    pub untranslated: usize,
}

/// How many texts the banner of the untranslated texts quotes.
const QUOTED_TEXTS: usize = 3;
/// The longest a quoted text is, in characters, with the ellipsis.
const QUOTED_LENGTH: usize = 28;

/// A text that prints in the main language because the open language has none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UntranslatedText {
    /// The field to translate.
    pub field: FieldRef,
    /// The text as it prints now, in the main language.
    pub text: String,
}

impl Session {
    /// The languages of the resume, the main one first, with their export flag and how many
    /// texts of the open version each lacks.
    pub fn language_statuses(&self) -> Vec<LanguageStatus> {
        let languages = &self.resume.languages;
        languages
            .all()
            .map(|lang| {
                let primary = *lang == languages.primary;
                LanguageStatus {
                    lang: lang.clone(),
                    primary,
                    exported: languages.exported.contains(lang),
                    untranslated: if primary {
                        0
                    } else {
                        untranslated_fields(&self.resume, &self.version, lang).len()
                    },
                }
            })
            .collect()
    }

    /// The texts the open language lacks, in reading order, each with the text that prints in
    /// its place. Empty for the main language.
    pub fn untranslated_texts(&self) -> Vec<UntranslatedText> {
        if self.lang == self.resume.languages.primary {
            return Vec::new();
        }
        resolve(&self.resume, &self.version, &self.lang)
            .untranslated()
            .into_iter()
            .map(|text| UntranslatedText {
                field: text.field.clone(),
                text: text.text.clone(),
            })
            .collect()
    }

    /// The untranslated text the review goes to after `after`: the next one in reading order,
    /// the first one at the start and after the last one. `None` when nothing is missing.
    pub fn next_untranslated(&self, after: Option<&FieldRef>) -> Option<FieldRef> {
        let fields: Vec<FieldRef> = self
            .untranslated_texts()
            .into_iter()
            .map(|text| text.field)
            .collect();
        let next = after
            .and_then(|after| fields.iter().position(|field| field == after))
            .map_or(0, |index| (index + 1) % fields.len());
        fields.into_iter().nth(next)
    }

    /// The languages "Add a language" offers: the common ones the resume does not have yet.
    pub fn addable_languages(&self) -> Vec<LangTag> {
        RESUME_LANGUAGES
            .iter()
            .filter_map(|tag| LangTag::parse(tag).ok())
            .filter(|lang| !self.resume.languages.contains(lang))
            .collect()
    }

    /// What the banner over the page says while the open language lacks texts: how many, and
    /// the first ones quoted: `2 texts are not translated to German: "Led the team", "Python"`.
    /// `None` when nothing is missing.
    pub fn untranslated_message(&self) -> Option<String> {
        let texts = self.untranslated_texts();
        if texts.is_empty() {
            return None;
        }
        let quoted: Vec<String> = texts
            .iter()
            .map(|text| text.text.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|text| !text.is_empty())
            .take(QUOTED_TEXTS)
            .map(|text| format!("\"{}\"", shortened(&text)))
            .collect();
        let more = if texts.len() > quoted.len() && !quoted.is_empty() {
            ", ..."
        } else {
            ""
        };
        let list = if quoted.is_empty() {
            String::new()
        } else {
            format!(": {}{more}", quoted.join(", "))
        };
        Some(trn(
            texts.len() as u64,
            "{count} text is not translated to {language}{list}",
            "{count} texts are not translated to {language}{list}",
            &[("language", &language_name(&self.lang)), ("list", &list)],
        ))
    }
}

/// `text` cut to [`QUOTED_LENGTH`] characters with an ellipsis.
fn shortened(text: &str) -> String {
    if text.chars().count() <= QUOTED_LENGTH {
        return text.to_owned();
    }
    let kept: String = text.chars().take(QUOTED_LENGTH - 3).collect();
    format!("{}...", kept.trim_end())
}
