//! The languages of a resume as the title bar and the languages dialog show them.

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
            .texts()
            .into_iter()
            .filter(|text| text.is_untranslated())
            .map(|text| UntranslatedText {
                field: text.field.clone(),
                text: text.text.clone(),
            })
            .collect()
    }
}
