//! The strings layout generates itself: default section titles, month names, "Present".

use rg_model::{DateEnd, DateRange, DateStyle, LangTag, PartialDate, SectionKind};

/// A language layout has strings for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Language {
    /// English; also the language of every tag layout does not know.
    #[default]
    En,
    /// Spanish.
    Es,
    /// Portuguese, as written in Brazil.
    Pt,
    /// French.
    Fr,
    /// German.
    De,
    /// Italian.
    It,
    /// Russian.
    Ru,
    /// Ukrainian.
    Uk,
    /// Polish.
    Pl,
    /// Turkish.
    Tr,
    /// Chinese, simplified.
    Zh,
    /// Japanese.
    Ja,
}

/// The strings of one language.
struct Strings {
    /// Default section titles in the order of [`title_index`].
    titles: [&'static str; 12],
    present: &'static str,
    short_months: [&'static str; 12],
    long_months: [&'static str; 12],
    /// Dates are written "2021年3月" (year, then month with its sign), not "Mar 2021".
    year_first: bool,
}

const EN: Strings = Strings {
    titles: [
        "Summary",
        "Experience",
        "Education",
        "Skills",
        "Languages",
        "Projects",
        "Certifications",
        "Publications",
        "Volunteering",
        "Awards",
        "Additional information",
        "Other",
    ],
    present: "Present",
    short_months: [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ],
    long_months: [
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
    ],
    year_first: false,
};

const ES: Strings = Strings {
    titles: [
        "Perfil",
        "Experiencia",
        "Formación",
        "Habilidades",
        "Idiomas",
        "Proyectos",
        "Certificaciones",
        "Publicaciones",
        "Voluntariado",
        "Premios",
        "Información adicional",
        "Otros",
    ],
    present: "actualidad",
    short_months: [
        "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sept", "oct", "nov", "dic",
    ],
    long_months: [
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
    ],
    year_first: false,
};

const PT: Strings = Strings {
    titles: [
        "Resumo",
        "Experiência profissional",
        "Formação acadêmica",
        "Habilidades",
        "Idiomas",
        "Projetos",
        "Certificações",
        "Publicações",
        "Trabalho voluntário",
        "Prêmios",
        "Informações adicionais",
        "Outros",
    ],
    present: "atual",
    short_months: [
        "jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez",
    ],
    long_months: [
        "janeiro",
        "fevereiro",
        "março",
        "abril",
        "maio",
        "junho",
        "julho",
        "agosto",
        "setembro",
        "outubro",
        "novembro",
        "dezembro",
    ],
    year_first: false,
};

const FR: Strings = Strings {
    titles: [
        "Profil",
        "Expérience professionnelle",
        "Formation",
        "Compétences",
        "Langues",
        "Projets",
        "Certifications",
        "Publications",
        "Bénévolat",
        "Distinctions",
        "Informations complémentaires",
        "Autres",
    ],
    present: "aujourd'hui",
    short_months: [
        "janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.",
        "déc.",
    ],
    long_months: [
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
    ],
    year_first: false,
};

const DE: Strings = Strings {
    titles: [
        "Profil",
        "Berufserfahrung",
        "Ausbildung",
        "Kenntnisse",
        "Sprachen",
        "Projekte",
        "Zertifikate",
        "Veröffentlichungen",
        "Ehrenamt",
        "Auszeichnungen",
        "Weitere Angaben",
        "Sonstiges",
    ],
    present: "heute",
    short_months: [
        "Jan", "Feb", "Mär", "Apr", "Mai", "Jun", "Jul", "Aug", "Sep", "Okt", "Nov", "Dez",
    ],
    long_months: [
        "Januar",
        "Februar",
        "März",
        "April",
        "Mai",
        "Juni",
        "Juli",
        "August",
        "September",
        "Oktober",
        "November",
        "Dezember",
    ],
    year_first: false,
};

const IT: Strings = Strings {
    titles: [
        "Profilo",
        "Esperienza professionale",
        "Istruzione",
        "Competenze",
        "Lingue",
        "Progetti",
        "Certificazioni",
        "Pubblicazioni",
        "Volontariato",
        "Premi",
        "Informazioni aggiuntive",
        "Altro",
    ],
    present: "oggi",
    short_months: [
        "gen", "feb", "mar", "apr", "mag", "giu", "lug", "ago", "set", "ott", "nov", "dic",
    ],
    long_months: [
        "gennaio",
        "febbraio",
        "marzo",
        "aprile",
        "maggio",
        "giugno",
        "luglio",
        "agosto",
        "settembre",
        "ottobre",
        "novembre",
        "dicembre",
    ],
    year_first: false,
};

const RU: Strings = Strings {
    titles: [
        "О себе",
        "Опыт работы",
        "Образование",
        "Навыки",
        "Языки",
        "Проекты",
        "Сертификаты",
        "Публикации",
        "Волонтёрство",
        "Награды",
        "Дополнительно",
        "Прочее",
    ],
    present: "н. в.",
    short_months: [
        "янв", "фев", "мар", "апр", "май", "июн", "июл", "авг", "сен", "окт", "ноя", "дек",
    ],
    long_months: [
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
    ],
    year_first: false,
};

const UK: Strings = Strings {
    titles: [
        "Про себе",
        "Досвід роботи",
        "Освіта",
        "Навички",
        "Мови",
        "Проєкти",
        "Сертифікати",
        "Публікації",
        "Волонтерство",
        "Нагороди",
        "Додатково",
        "Інше",
    ],
    present: "дотепер",
    short_months: [
        "січ", "лют", "бер", "кві", "тра", "чер", "лип", "сер", "вер", "жов", "лис", "гру",
    ],
    long_months: [
        "січень",
        "лютий",
        "березень",
        "квітень",
        "травень",
        "червень",
        "липень",
        "серпень",
        "вересень",
        "жовтень",
        "листопад",
        "грудень",
    ],
    year_first: false,
};

const PL: Strings = Strings {
    titles: [
        "Podsumowanie",
        "Doświadczenie zawodowe",
        "Wykształcenie",
        "Umiejętności",
        "Języki",
        "Projekty",
        "Certyfikaty",
        "Publikacje",
        "Wolontariat",
        "Nagrody",
        "Informacje dodatkowe",
        "Inne",
    ],
    present: "obecnie",
    short_months: [
        "sty", "lut", "mar", "kwi", "maj", "cze", "lip", "sie", "wrz", "paź", "lis", "gru",
    ],
    long_months: [
        "styczeń",
        "luty",
        "marzec",
        "kwiecień",
        "maj",
        "czerwiec",
        "lipiec",
        "sierpień",
        "wrzesień",
        "październik",
        "listopad",
        "grudzień",
    ],
    year_first: false,
};

const TR: Strings = Strings {
    titles: [
        "Özet",
        "İş deneyimi",
        "Eğitim",
        "Yetenekler",
        "Diller",
        "Projeler",
        "Sertifikalar",
        "Yayınlar",
        "Gönüllü çalışmalar",
        "Ödüller",
        "Ek bilgiler",
        "Diğer",
    ],
    present: "günümüz",
    short_months: [
        "Oca", "Şub", "Mar", "Nis", "May", "Haz", "Tem", "Ağu", "Eyl", "Eki", "Kas", "Ara",
    ],
    long_months: [
        "Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim",
        "Kasım", "Aralık",
    ],
    year_first: false,
};

/// Month numbers with their sign, "1月" to "12月"; Chinese and Japanese write months alike.
const CJK_MONTHS: [&str; 12] = [
    "1月", "2月", "3月", "4月", "5月", "6月", "7月", "8月", "9月", "10月", "11月", "12月",
];

const ZH: Strings = Strings {
    titles: [
        "个人简介",
        "工作经历",
        "教育背景",
        "技能",
        "语言能力",
        "项目经历",
        "证书",
        "出版物",
        "志愿者经历",
        "荣誉奖项",
        "补充信息",
        "其他",
    ],
    present: "至今",
    short_months: CJK_MONTHS,
    long_months: CJK_MONTHS,
    year_first: true,
};

const JA: Strings = Strings {
    titles: [
        "職務要約",
        "職務経歴",
        "学歴",
        "スキル",
        "語学",
        "プロジェクト",
        "資格",
        "論文・著作",
        "ボランティア活動",
        "受賞歴",
        "補足情報",
        "その他",
    ],
    present: "現在",
    short_months: CJK_MONTHS,
    long_months: CJK_MONTHS,
    year_first: true,
};

/// Where the default title of `kind` is in [`Strings::titles`].
fn title_index(kind: SectionKind) -> usize {
    match kind {
        SectionKind::Summary => 0,
        SectionKind::Experience => 1,
        SectionKind::Education => 2,
        SectionKind::Skills => 3,
        SectionKind::Languages => 4,
        SectionKind::Projects => 5,
        SectionKind::Certifications => 6,
        SectionKind::Publications => 7,
        SectionKind::Volunteering => 8,
        SectionKind::Awards => 9,
        SectionKind::TextBlock => 10,
        SectionKind::ItemList => 11,
    }
}

impl Language {
    /// Every language, English first.
    pub const ALL: [Self; 12] = [
        Self::En,
        Self::Es,
        Self::Pt,
        Self::Fr,
        Self::De,
        Self::It,
        Self::Ru,
        Self::Uk,
        Self::Pl,
        Self::Tr,
        Self::Zh,
        Self::Ja,
    ];

    /// The language of a tag, with any region or script; anything unknown is English.
    pub fn from_tag(tag: &LangTag) -> Self {
        Self::from_code(tag.as_str())
    }

    /// The language of a tag written as text (`"de"`, `"de-AT"`, `"pt-BR"`); unknown is English.
    pub fn from_code(code: &str) -> Self {
        let primary = code.split(['-', '_']).next().unwrap_or_default();
        match primary.to_ascii_lowercase().as_str() {
            "es" => Self::Es,
            "pt" => Self::Pt,
            "fr" => Self::Fr,
            "de" => Self::De,
            "it" => Self::It,
            "ru" => Self::Ru,
            "uk" => Self::Uk,
            "pl" => Self::Pl,
            "tr" => Self::Tr,
            "zh" => Self::Zh,
            "ja" => Self::Ja,
            _ => Self::En,
        }
    }

    fn strings(self) -> &'static Strings {
        match self {
            Self::En => &EN,
            Self::Es => &ES,
            Self::Pt => &PT,
            Self::Fr => &FR,
            Self::De => &DE,
            Self::It => &IT,
            Self::Ru => &RU,
            Self::Uk => &UK,
            Self::Pl => &PL,
            Self::Tr => &TR,
            Self::Zh => &ZH,
            Self::Ja => &JA,
        }
    }

    /// The title of a section that has no title of its own.
    pub fn default_title(self, kind: SectionKind) -> &'static str {
        self.strings().titles[title_index(kind)]
    }

    /// The end of a range that has not ended.
    pub fn present(self) -> &'static str {
        self.strings().present
    }

    fn month(names: &[&'static str; 12], month: u8) -> &'static str {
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
        let strings = self.strings();
        let named = |names| {
            let name = Self::month(names, month);
            if strings.year_first {
                format!("{}年{name}", date.year)
            } else {
                format!("{name} {}", date.year)
            }
        };
        match style {
            DateStyle::ShortMonth => named(&strings.short_months),
            DateStyle::LongMonth => named(&strings.long_months),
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
        assert_eq!(Language::from_code("pt-BR"), Language::Pt);
        assert_eq!(Language::from_code("zh-Hans"), Language::Zh);
        assert_eq!(Language::from_code("nl"), Language::En);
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
            "mars 2021 \u{2013} aujourd'hui"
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
    fn chinese_and_japanese_write_the_year_before_the_month() {
        let range = DateRange {
            start: Some(date(2021, Some(3))),
            end: DateEnd::Present,
        };
        assert_eq!(
            Language::Zh.format_range(&range, DateStyle::ShortMonth),
            "2021年3月 \u{2013} 至今"
        );
        assert_eq!(
            Language::Ja.format_date(date(2019, Some(11)), DateStyle::LongMonth),
            "2019年11月"
        );
        assert_eq!(
            Language::Ja.format_date(date(2019, Some(11)), DateStyle::IsoNumeric),
            "2019-11"
        );
    }

    #[test]
    fn every_language_has_twelve_month_names_and_an_open_end() {
        for language in Language::ALL {
            let strings = language.strings();
            assert_ne!(strings.present, "");
            for month in 1..=12 {
                assert_ne!(Language::month(&strings.short_months, month), "");
                assert_ne!(Language::month(&strings.long_months, month), "");
            }
        }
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
            for language in Language::ALL {
                assert_ne!(language.default_title(kind), "");
            }
        }
    }
}
