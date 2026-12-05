//! The strings layout generates itself: default section titles, month names, "Present".

use rg_model::{DateEnd, DateRange, DateStyle, LangTag, PartialDate, SectionKind};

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
    /// Spanish.
    Es,
    /// French.
    Fr,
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
            "es" => Self::Es,
            "fr" => Self::Fr,
            _ => Self::En,
        }
    }

    /// The title of a section that has no title of its own.
    pub fn default_title(self, kind: SectionKind) -> &'static str {
        let (en, de, ru, es, fr) = match kind {
            SectionKind::Summary => ("Summary", "Profil", "О себе", "Perfil", "Profil"),
            SectionKind::Experience => (
                "Experience",
                "Berufserfahrung",
                "Опыт работы",
                "Experiencia",
                "Expérience professionnelle",
            ),
            SectionKind::Education => (
                "Education",
                "Ausbildung",
                "Образование",
                "Formación",
                "Formation",
            ),
            SectionKind::Skills => (
                "Skills",
                "Kenntnisse",
                "Навыки",
                "Habilidades",
                "Compétences",
            ),
            SectionKind::Languages => ("Languages", "Sprachen", "Языки", "Idiomas", "Langues"),
            SectionKind::Projects => ("Projects", "Projekte", "Проекты", "Proyectos", "Projets"),
            SectionKind::Certifications => (
                "Certifications",
                "Zertifikate",
                "Сертификаты",
                "Certificaciones",
                "Certifications",
            ),
            SectionKind::Publications => (
                "Publications",
                "Veröffentlichungen",
                "Публикации",
                "Publicaciones",
                "Publications",
            ),
            SectionKind::Volunteering => (
                "Volunteering",
                "Ehrenamt",
                "Волонтёрство",
                "Voluntariado",
                "Bénévolat",
            ),
            SectionKind::Awards => (
                "Awards",
                "Auszeichnungen",
                "Награды",
                "Premios",
                "Distinctions",
            ),
            SectionKind::TextBlock => (
                "Additional information",
                "Weitere Angaben",
                "Дополнительно",
                "Información adicional",
                "Informations complémentaires",
            ),
            SectionKind::ItemList => ("Other", "Sonstiges", "Прочее", "Otros", "Autres"),
        };
        match self {
            Self::En => en,
            Self::De => de,
            Self::Ru => ru,
            Self::Es => es,
            Self::Fr => fr,
        }
    }

    /// The end of a range that has not ended.
    pub fn present(self) -> &'static str {
        match self {
            Self::En => "Present",
            Self::De => "heute",
            Self::Ru => "н. в.",
            Self::Es => "actualidad",
            Self::Fr => "aujourd’hui",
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
        const ES: [&str; 12] = [
            "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sept", "oct", "nov", "dic",
        ];
        const FR: [&str; 12] = [
            "janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.",
            "nov.", "déc.",
        ];
        let names = match self {
            Self::En => &EN,
            Self::De => &DE,
            Self::Ru => &RU,
            Self::Es => &ES,
            Self::Fr => &FR,
        };
        names
            .get(usize::from(month.saturating_sub(1)))
            .copied()
            .unwrap_or_default()
    }

    fn long_month(self, month: u8) -> &'static str {
        const EN: [&str; 12] = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];
        const DE: [&str; 12] = [
            "Januar",
            "Februar",
            "M\u{e4}rz",
            "April",
            "Mai",
            "Juni",
            "Juli",
            "August",
            "September",
            "Oktober",
            "November",
            "Dezember",
        ];
        const RU: [&str; 12] = [
            "январь",
            "февраль",
            "март",
            "апрель",
            "май",
            "июнь",
            "июль",
            "август",
            "сентябрь",
            "октябрь",
            "ноябрь",
            "декабрь",
        ];
        const ES: [&str; 12] = [
            "enero",
            "febrero",
            "marzo",
            "abril",
            "mayo",
            "junio",
            "julio",
            "agosto",
            "septiembre",
            "octubre",
            "noviembre",
            "diciembre",
        ];
        const FR: [&str; 12] = [
            "janvier",
            "février",
            "mars",
            "avril",
            "mai",
            "juin",
            "juillet",
            "août",
            "septembre",
            "octobre",
            "novembre",
            "décembre",
        ];
        let names = match self {
            Self::En => &EN,
            Self::De => &DE,
            Self::Ru => &RU,
            Self::Es => &ES,
            Self::Fr => &FR,
        };
        names
            .get(usize::from(month.saturating_sub(1)))
            .copied()
            .unwrap_or_default()
    }

    /// A date as printed in `style`: "Mar 2021", "March 2021", "03/2021", "2021-03"; a date
    /// without a month is the year in every style.
    pub fn format_date(self, date: PartialDate, style: DateStyle) -> String {
        let Some(month) = date.month else {
            return date.year.to_string();
        };
        match style {
            DateStyle::ShortMonth => format!("{} {}", self.month(month), date.year),
            DateStyle::LongMonth => format!("{} {}", self.long_month(month), date.year),
            DateStyle::SlashNumeric => format!("{month:02}/{}", date.year),
            DateStyle::IsoNumeric => format!("{}-{month:02}", date.year),
        }
    }

    /// The dates of an entry as printed in `style` ("Mar 2021 – Present", "2012 – 2016"); empty when the
    /// entry has none.
    pub fn format_range(self, range: &DateRange, style: DateStyle) -> String {
        let start = range.start.map(|d| self.format_date(d, style));
        let end = match range.end {
            DateEnd::None => None,
            DateEnd::Date(date) => Some(self.format_date(date, style)),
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
        assert_eq!(Language::from_code("es-MX"), Language::Es);
        assert_eq!(Language::from_code("fr"), Language::Fr);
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
            Language::En.format_range(&range, DateStyle::ShortMonth),
            "Mar 2021 \u{2013} Present"
        );
        assert_eq!(
            Language::De.format_range(&range, DateStyle::ShortMonth),
            "Mär 2021 \u{2013} heute"
        );
        assert_eq!(
            Language::Ru.format_range(&range, DateStyle::ShortMonth),
            "мар 2021 \u{2013} н. в."
        );
        assert_eq!(
            Language::Es.format_range(&range, DateStyle::ShortMonth),
            "mar 2021 \u{2013} actualidad"
        );
        assert_eq!(
            Language::Fr.format_range(&range, DateStyle::LongMonth),
            "mars 2021 \u{2013} aujourd\u{2019}hui"
        );
        let years = DateRange {
            start: Some(date(2012, None)),
            end: DateEnd::Date(date(2016, None)),
        };
        assert_eq!(
            Language::En.format_range(&years, DateStyle::ShortMonth),
            "2012 \u{2013} 2016"
        );
    }

    #[test]
    fn a_range_with_one_end_prints_that_end_and_an_empty_range_prints_nothing() {
        let only_start = DateRange {
            start: Some(date(2020, Some(1))),
            end: DateEnd::None,
        };
        assert_eq!(
            Language::En.format_range(&only_start, DateStyle::ShortMonth),
            "Jan 2020"
        );
        let only_end = DateRange {
            start: None,
            end: DateEnd::Date(date(2016, None)),
        };
        assert_eq!(
            Language::En.format_range(&only_end, DateStyle::ShortMonth),
            "2016"
        );
        assert_eq!(
            Language::En.format_range(&DateRange::default(), DateStyle::ShortMonth),
            ""
        );
    }

    #[test]
    fn every_date_style_prints_months_in_english_and_german() {
        let march = date(2021, Some(3));
        let expected = [
            (DateStyle::ShortMonth, "Mar 2021", "M\u{e4}r 2021"),
            (DateStyle::LongMonth, "March 2021", "M\u{e4}rz 2021"),
            (DateStyle::SlashNumeric, "03/2021", "03/2021"),
            (DateStyle::IsoNumeric, "2021-03", "2021-03"),
        ];
        for (style, english, german) in expected {
            assert_eq!(Language::En.format_date(march, style), english);
            assert_eq!(Language::De.format_date(march, style), german);
        }
        assert_eq!(
            Language::Ru.format_date(march, DateStyle::LongMonth),
            "март 2021"
        );
    }

    #[test]
    fn a_year_without_a_month_is_the_year_in_every_style() {
        for style in [
            DateStyle::ShortMonth,
            DateStyle::LongMonth,
            DateStyle::SlashNumeric,
            DateStyle::IsoNumeric,
        ] {
            assert_eq!(Language::En.format_date(date(2016, None), style), "2016");
        }
    }

    #[test]
    fn numeric_styles_keep_the_open_end_word_of_the_language() {
        let range = DateRange {
            start: Some(date(2021, Some(3))),
            end: DateEnd::Present,
        };
        assert_eq!(
            Language::En.format_range(&range, DateStyle::IsoNumeric),
            "2021-03 \u{2013} Present"
        );
        assert_eq!(
            Language::De.format_range(&range, DateStyle::SlashNumeric),
            "03/2021 \u{2013} heute"
        );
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
            for language in [
                Language::En,
                Language::De,
                Language::Ru,
                Language::Es,
                Language::Fr,
            ] {
                assert_ne!(language.default_title(kind), "");
            }
        }
    }
}
