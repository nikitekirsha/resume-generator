//! The strings layout generates itself: default section titles, month names, "Present".

use rg_model::{DateEnd, DateRange, LangTag, PartialDate, SectionKind};

/// A language layout has strings for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Language {
    /// English; also the language of every tag layout does not know.
    #[default]
    En,
    /// German.
    De,
    /// Russian.
    Ru,
}

impl Language {
    /// The language of a tag: `en`, `de` and `ru` (with any region); anything else is English.
    pub fn from_tag(tag: &LangTag) -> Self {
        Self::from_code(tag.as_str())
    }

    /// The language of a tag written as text (`"de"`, `"de-AT"`, `"pt-BR"`); unknown is English.
    pub fn from_code(code: &str) -> Self {
        let primary = code.split(['-', '_']).next().unwrap_or_default();
        match primary.to_ascii_lowercase().as_str() {
            "de" => Self::De,
            "ru" => Self::Ru,
            _ => Self::En,
        }
    }

    /// The title of a section that has no title of its own.
    pub fn default_title(self, kind: SectionKind) -> &'static str {
        let (en, de, ru) = match kind {
            SectionKind::Summary => ("Summary", "Profil", "О себе"),
            SectionKind::Experience => ("Experience", "Berufserfahrung", "Опыт работы"),
            SectionKind::Education => ("Education", "Ausbildung", "Образование"),
            SectionKind::Skills => ("Skills", "Kenntnisse", "Навыки"),
            SectionKind::Languages => ("Languages", "Sprachen", "Языки"),
            SectionKind::Projects => ("Projects", "Projekte", "Проекты"),
            SectionKind::Certifications => ("Certifications", "Zertifikate", "Сертификаты"),
            SectionKind::Publications => ("Publications", "Veröffentlichungen", "Публикации"),
            SectionKind::Volunteering => ("Volunteering", "Ehrenamt", "Волонтёрство"),
            SectionKind::Awards => ("Awards", "Auszeichnungen", "Награды"),
            SectionKind::TextBlock => {
                ("Additional information", "Weitere Angaben", "Дополнительно")
            }
            SectionKind::ItemList => ("Other", "Sonstiges", "Прочее"),
        };
        match self {
            Self::En => en,
            Self::De => de,
            Self::Ru => ru,
        }
    }

    /// The end of a range that has not ended.
    pub fn present(self) -> &'static str {
        match self {
            Self::En => "Present",
            Self::De => "heute",
            Self::Ru => "н. в.",
        }
    }

    fn month(self, month: u8) -> &'static str {
        const EN: [&str; 12] = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        const DE: [&str; 12] = [
            "Jan", "Feb", "Mär", "Apr", "Mai", "Jun", "Jul", "Aug", "Sep", "Okt", "Nov", "Dez",
        ];
        const RU: [&str; 12] = [
            "янв", "фев", "мар", "апр", "май", "июн", "июл", "авг", "сен", "окт", "ноя", "дек",
        ];
        let names = match self {
            Self::En => &EN,
            Self::De => &DE,
            Self::Ru => &RU,
        };
        names
            .get(usize::from(month.saturating_sub(1)))
            .copied()
            .unwrap_or_default()
    }

    /// A date as printed: "Mar 2021" or "2021".
    pub fn format_date(self, date: PartialDate) -> String {
        match date.month {
            Some(month) => format!("{} {}", self.month(month), date.year),
            None => date.year.to_string(),
        }
    }

    /// The dates of an entry as printed ("Mar 2021 – Present", "2012 – 2016"); empty when the
    /// entry has none.
    pub fn format_range(self, range: &DateRange) -> String {
        let start = range.start.map(|d| self.format_date(d));
        let end = match range.end {
            DateEnd::None => None,
            DateEnd::Date(date) => Some(self.format_date(date)),
            DateEnd::Present => Some(self.present().to_owned()),
        };
        match (start, end) {
            (Some(start), Some(end)) => format!("{start} \u{2013} {end}"),
            (Some(text), None) | (None, Some(text)) => text,
            (None, None) => String::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: u16, month: Option<u8>) -> PartialDate {
        PartialDate { year, month }
    }

    #[test]
    fn unknown_languages_are_english_and_regions_are_ignored() {
        assert_eq!(Language::from_code("de-AT"), Language::De);
        assert_eq!(Language::from_code("RU"), Language::Ru);
        assert_eq!(Language::from_code("pt-BR"), Language::En);
        assert_eq!(Language::from_code(""), Language::En);
    }

    #[test]
    fn ranges_print_months_years_and_the_open_end_in_the_language() {
        let range = DateRange {
            start: Some(date(2021, Some(3))),
            end: DateEnd::Present,
        };
        assert_eq!(
            Language::En.format_range(&range),
            "Mar 2021 \u{2013} Present"
        );
        assert_eq!(Language::De.format_range(&range), "Mär 2021 \u{2013} heute");
        assert_eq!(Language::Ru.format_range(&range), "мар 2021 \u{2013} н. в.");
        let years = DateRange {
            start: Some(date(2012, None)),
            end: DateEnd::Date(date(2016, None)),
        };
        assert_eq!(Language::En.format_range(&years), "2012 \u{2013} 2016");
    }

    #[test]
    fn a_range_with_one_end_prints_that_end_and_an_empty_range_prints_nothing() {
        let only_start = DateRange {
            start: Some(date(2020, Some(1))),
            end: DateEnd::None,
        };
        assert_eq!(Language::En.format_range(&only_start), "Jan 2020");
        let only_end = DateRange {
            start: None,
            end: DateEnd::Date(date(2016, None)),
        };
        assert_eq!(Language::En.format_range(&only_end), "2016");
        assert_eq!(Language::En.format_range(&DateRange::default()), "");
    }

    #[test]
    fn every_section_kind_has_a_title_in_every_language() {
        use SectionKind::*;
        for kind in [
            Summary,
            Experience,
            Education,
            Skills,
            Languages,
            Projects,
            Certifications,
            Publications,
            Volunteering,
            Awards,
            TextBlock,
            ItemList,
        ] {
            for language in [Language::En, Language::De, Language::Ru] {
                assert_ne!(language.default_title(kind), "");
            }
        }
    }
}
