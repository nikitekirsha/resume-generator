//! Words the parser recognizes: section headings, month names, open range ends, language levels,
//! and the vocabulary of skills used to propose groups. English, German and Russian.

use rg_model::SectionKind;

/// Section headings by kind, lowercase, without a trailing colon.
const HEADINGS: &[(SectionKind, &[&str])] = &[
    (
        SectionKind::Summary,
        &[
            "summary",
            "professional summary",
            "career summary",
            "executive summary",
            "profile",
            "professional profile",
            "personal profile",
            "about",
            "about me",
            "objective",
            "career objective",
            "personal statement",
            "overview",
            "profil",
            "kurzprofil",
            "berufsprofil",
            "zusammenfassung",
            "über mich",
            "persönliches profil",
            "о себе",
            "обо мне",
            "цель",
            "профиль",
            "краткая информация",
            "кратко обо мне",
        ],
    ),
    (
        SectionKind::Experience,
        &[
            "experience",
            "work experience",
            "professional experience",
            "relevant experience",
            "employment",
            "employment history",
            "work history",
            "career history",
            "career",
            "professional background",
            "berufserfahrung",
            "berufliche erfahrung",
            "beruflicher werdegang",
            "werdegang",
            "arbeitserfahrung",
            "praktische erfahrung",
            "praxiserfahrung",
            "опыт работы",
            "опыт",
            "трудовая деятельность",
            "места работы",
            "карьера",
        ],
    ),
    (
        SectionKind::Education,
        &[
            "education",
            "education and training",
            "education & training",
            "academic background",
            "academic qualifications",
            "studies",
            "ausbildung",
            "bildung",
            "bildungsweg",
            "studium",
            "akademischer werdegang",
            "schulbildung",
            "образование",
        ],
    ),
    (
        SectionKind::Skills,
        &[
            "skills",
            "technical skills",
            "key skills",
            "core skills",
            "core competencies",
            "competencies",
            "expertise",
            "technologies",
            "tech stack",
            "tools",
            "skills & tools",
            "kenntnisse",
            "fähigkeiten",
            "kompetenzen",
            "it-kenntnisse",
            "edv-kenntnisse",
            "technische fähigkeiten",
            "technische kenntnisse",
            "навыки",
            "ключевые навыки",
            "технические навыки",
            "компетенции",
            "технологии",
        ],
    ),
    (
        SectionKind::Languages,
        &[
            "languages",
            "language skills",
            "sprachen",
            "sprachkenntnisse",
            "языки",
            "знание языков",
            "владение языками",
        ],
    ),
    (
        SectionKind::Projects,
        &[
            "projects",
            "personal projects",
            "selected projects",
            "side projects",
            "open source",
            "projekte",
            "проекты",
        ],
    ),
    (
        SectionKind::Certifications,
        &[
            "certifications",
            "certificates",
            "licenses",
            "licenses & certifications",
            "licenses and certifications",
            "courses",
            "training",
            "zertifikate",
            "zertifizierungen",
            "weiterbildung",
            "fortbildungen",
            "сертификаты",
            "курсы",
        ],
    ),
    (
        SectionKind::Publications,
        &[
            "publications",
            "papers",
            "talks",
            "publikationen",
            "veröffentlichungen",
            "публикации",
        ],
    ),
    (
        SectionKind::Volunteering,
        &[
            "volunteering",
            "volunteer experience",
            "volunteer work",
            "community",
            "ehrenamt",
            "ehrenamtliche tätigkeit",
            "волонтёрство",
            "волонтерство",
        ],
    ),
    (
        SectionKind::Awards,
        &[
            "awards",
            "honors",
            "honours",
            "honors & awards",
            "achievements",
            "auszeichnungen",
            "ehrungen",
            "preise",
            "награды",
            "достижения",
        ],
    ),
    (
        SectionKind::ItemList,
        &[
            "interests",
            "hobbies",
            "interests & hobbies",
            "interessen",
            "hobbys",
            "hobbies und interessen",
            "интересы",
            "хобби",
        ],
    ),
    (
        SectionKind::TextBlock,
        &[
            "additional information",
            "additional",
            "other",
            "references",
            "weitere angaben",
            "zusätzliche informationen",
            "sonstiges",
            "referenzen",
            "дополнительно",
            "дополнительная информация",
            "рекомендации",
        ],
    ),
];

/// The kind of section a heading names, if it is a known heading.
pub(crate) fn heading_kind(heading: &str) -> Option<SectionKind> {
    let normalized = normalize_heading(heading);
    HEADINGS
        .iter()
        .find(|(_, words)| words.contains(&normalized.as_str()))
        .map(|(kind, _)| *kind)
}

/// The heading in lowercase without decoration, trailing colon and letter spacing
/// (`E X P E R I E N C E` becomes `experience`).
pub(crate) fn normalize_heading(text: &str) -> String {
    let trimmed = text.trim().trim_matches(|c: char| {
        matches!(
            c,
            ':' | '-' | '\u{2013}' | '\u{2014}' | '_' | '=' | '*' | '#' | '.' | '\u{2022}'
        ) || c.is_whitespace()
    });
    let tokens: Vec<&str> = trimmed.split_whitespace().collect();
    let spaced = tokens.len() >= 4 && tokens.iter().all(|t| t.chars().count() == 1);
    let joined = if spaced {
        tokens.concat()
    } else {
        tokens.join(" ")
    };
    joined.to_lowercase()
}

const MONTHS: [[&str; 3]; 12] = [
    ["january", "januar", "января"],
    ["february", "februar", "февраля"],
    ["march", "märz", "марта"],
    ["april", "april", "апреля"],
    ["may", "mai", "мая"],
    ["june", "juni", "июня"],
    ["july", "juli", "июля"],
    ["august", "august", "августа"],
    ["september", "september", "сентября"],
    ["october", "oktober", "октября"],
    ["november", "november", "ноября"],
    ["december", "dezember", "декабря"],
];

const RUSSIAN_NOMINATIVE: [&str; 12] = [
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

/// The month (1..=12) a word names, in full or abbreviated, in English, German or Russian.
pub(crate) fn month_number(word: &str) -> Option<u8> {
    let w = word.to_lowercase();
    let w = w.trim_end_matches('.');
    if w.chars().count() < 3 {
        return None;
    }
    let matches = |full: &str| {
        full == w || (w.chars().count() >= 3 && full.starts_with(w) && w.chars().count() <= 4)
    };
    for (i, names) in MONTHS.iter().enumerate() {
        let month = u8::try_from(i + 1).ok()?;
        if names.iter().any(|n| matches(n))
            || matches(RUSSIAN_NOMINATIVE[i])
            || (month == 3 && (w == "mär" || w == "maerz"))
            || (month == 9 && w == "sept")
        {
            return Some(month);
        }
    }
    None
}

/// How many tokens from the start of `tokens` form an open range end ("Present", "bis heute",
/// "по настоящее время", "н. в."), if they do. Dots are tokens of their own.
pub(crate) fn present_tokens_at<'a>(tokens: impl Iterator<Item = &'a str>) -> Option<usize> {
    let lowered: Vec<String> = tokens.take(5).map(str::to_lowercase).collect();
    let at = |i: usize| lowered.get(i).map(String::as_str);
    match at(0)? {
        "present" | "now" | "current" | "today" | "ongoing" | "heute" | "aktuell" | "gegenwart"
        | "jetzt" | "сейчас" | "нв" => Some(1),
        "настоящее" => Some(if at(1) == Some("время") { 2 } else { 1 }),
        "to" if at(1) == Some("date") => Some(2),
        "bis" if at(1) == Some("heute") => Some(2),
        "по" if at(1) == Some("настоящее") => {
            Some(if at(2) == Some("время") { 3 } else { 2 })
        }
        "н" if at(1) == Some(".") && at(2) == Some("в") => {
            Some(if at(3) == Some(".") { 4 } else { 3 })
        }
        _ => None,
    }
}

const LEVELS: &[&str] = &[
    "native",
    "fluent",
    "advanced",
    "intermediate",
    "upper intermediate",
    "upper-intermediate",
    "basic",
    "beginner",
    "elementary",
    "proficient",
    "professional",
    "professional working",
    "full professional",
    "conversational",
    "mother tongue",
    "bilingual",
    "muttersprache",
    "fließend",
    "fliessend",
    "verhandlungssicher",
    "sehr gut",
    "gut",
    "grundkenntnisse",
    "grundlagen",
    "fortgeschritten",
    "mittelstufe",
    "родной",
    "свободно",
    "свободное владение",
    "продвинутый",
    "средний",
    "базовый",
    "начальный",
    "разговорный",
    "a1",
    "a2",
    "b1",
    "b2",
    "c1",
    "c2",
];

/// Whether `text` names a level of language proficiency.
pub(crate) fn is_level(text: &str) -> bool {
    let t = text
        .trim()
        .trim_matches(|c| matches!(c, '(' | ')' | ',' | '.'))
        .to_lowercase();
    LEVELS.contains(&t.as_str()) || t.starts_with("level ") || t.starts_with("niveau ")
}

const LANGUAGE_NAMES: &[&str] = &[
    "english",
    "german",
    "russian",
    "french",
    "spanish",
    "italian",
    "portuguese",
    "dutch",
    "polish",
    "ukrainian",
    "chinese",
    "mandarin",
    "japanese",
    "korean",
    "arabic",
    "turkish",
    "hindi",
    "swedish",
    "norwegian",
    "danish",
    "finnish",
    "czech",
    "greek",
    "hebrew",
    "romanian",
    "hungarian",
    "bulgarian",
    "serbian",
    "croatian",
    "latvian",
    "lithuanian",
    "estonian",
    "englisch",
    "deutsch",
    "russisch",
    "französisch",
    "spanisch",
    "italienisch",
    "portugiesisch",
    "niederländisch",
    "polnisch",
    "ukrainisch",
    "chinesisch",
    "japanisch",
    "türkisch",
    "arabisch",
    "английский",
    "немецкий",
    "русский",
    "французский",
    "испанский",
    "итальянский",
    "китайский",
    "украинский",
    "польский",
    "японский",
    "турецкий",
];

/// Whether `text` is the name of a spoken language.
pub(crate) fn is_language_name(text: &str) -> bool {
    LANGUAGE_NAMES.contains(&text.trim().to_lowercase().as_str())
}

/// Words that mark the title of a position.
const TITLE_WORDS: &[&str] = &[
    "engineer",
    "developer",
    "manager",
    "analyst",
    "director",
    "designer",
    "consultant",
    "architect",
    "specialist",
    "lead",
    "head",
    "officer",
    "scientist",
    "intern",
    "internship",
    "assistant",
    "administrator",
    "coordinator",
    "researcher",
    "teacher",
    "lecturer",
    "founder",
    "bsc",
    "msc",
    "ba",
    "ma",
    "phd",
    "mba",
    "bachelor",
    "master",
    "diploma",
    "diplom",
    "entwickler",
    "ingenieur",
    "leiter",
    "berater",
    "referent",
    "analyst",
    "praktikant",
    "werkstudent",
    "студент",
    "инженер",
    "разработчик",
    "менеджер",
    "аналитик",
    "директор",
    "руководитель",
    "специалист",
    "бакалавр",
    "магистр",
    "стажёр",
    "стажер",
];

/// Words that mark the name of an organization.
const ORGANIZATION_WORDS: &[&str] = &[
    "gmbh",
    "ag",
    "inc",
    "inc.",
    "llc",
    "ltd",
    "ltd.",
    "corp",
    "corp.",
    "co.",
    "se",
    "kg",
    "university",
    "universität",
    "universitat",
    "college",
    "school",
    "institute",
    "institut",
    "hochschule",
    "academy",
    "akademie",
    "company",
    "group",
    "bank",
    "labs",
    "technologies",
    "systems",
    "solutions",
    "consulting",
    "университет",
    "институт",
    "академия",
    "школа",
    "колледж",
    "компания",
    "ооо",
    "зао",
    "оао",
    "ип",
];

fn words_of(text: &str) -> impl Iterator<Item = String> {
    // "B.Sc." is one word, "bsc".
    text.replace('.', "")
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .into_iter()
}

/// Whether the text reads like the title of a position or a degree.
pub(crate) fn looks_like_title(text: &str) -> bool {
    words_of(text).any(|w| TITLE_WORDS.contains(&w.as_str()))
}

/// Whether the text reads like the name of a company or a school.
pub(crate) fn looks_like_organization(text: &str) -> bool {
    words_of(text).any(|w| ORGANIZATION_WORDS.contains(&w.as_str()))
}

/// A group of skills with a label in each language.
#[derive(Debug, Clone, Copy)]
pub(crate) struct SkillCategory {
    pub english: &'static str,
    pub german: &'static str,
    pub russian: &'static str,
    members: &'static [&'static str],
}

impl SkillCategory {
    /// The label in a language (`en`, `de`, `ru`).
    pub fn label(&self, code: &str) -> &'static str {
        match code {
            "de" => self.german,
            "ru" => self.russian,
            _ => self.english,
        }
    }
}

/// Categories in the order a proposed grouping lists them.
pub(crate) const SKILL_CATEGORIES: &[SkillCategory] = &[
    SkillCategory {
        english: "Languages",
        german: "Sprachen",
        russian: "Языки",
        members: &[
            "python",
            "sql",
            "scala",
            "go",
            "golang",
            "java",
            "kotlin",
            "rust",
            "c",
            "c++",
            "c#",
            "ruby",
            "php",
            "swift",
            "r",
            "bash",
            "shell",
            "perl",
            "haskell",
            "elixir",
            "dart",
            "typescript",
            "javascript",
            "js",
            "ts",
            "matlab",
            "julia",
            "lua",
            "groovy",
            "objective-c",
        ],
    },
    SkillCategory {
        english: "Frontend",
        german: "Frontend",
        russian: "Фронтенд",
        members: &[
            "react",
            "vue",
            "angular",
            "svelte",
            "html",
            "css",
            "sass",
            "scss",
            "tailwind",
            "next.js",
            "nuxt",
            "redux",
            "webpack",
            "vite",
            "flutter",
            "react native",
            "jquery",
        ],
    },
    SkillCategory {
        english: "Backend",
        german: "Backend",
        russian: "Бэкенд",
        members: &[
            "django",
            "flask",
            "fastapi",
            "spring",
            "spring boot",
            "node.js",
            "node",
            "express",
            "rails",
            "laravel",
            ".net",
            "asp.net",
            "graphql",
            "rest",
            "grpc",
            "nestjs",
            "gin",
        ],
    },
    SkillCategory {
        english: "Data",
        german: "Daten",
        russian: "Данные",
        members: &[
            "spark",
            "flink",
            "kafka",
            "dbt",
            "airflow",
            "snowflake",
            "bigquery",
            "hadoop",
            "hive",
            "presto",
            "trino",
            "databricks",
            "redshift",
            "pandas",
            "numpy",
            "etl",
            "elt",
            "dagster",
            "prefect",
            "beam",
            "looker",
            "tableau",
            "power bi",
            "pytorch",
            "tensorflow",
            "scikit-learn",
            "kinesis",
            "pubsub",
            "airbyte",
            "fivetran",
            "delta lake",
            "iceberg",
        ],
    },
    SkillCategory {
        english: "Databases",
        german: "Datenbanken",
        russian: "Базы данных",
        members: &[
            "postgresql",
            "postgres",
            "mysql",
            "mongodb",
            "redis",
            "elasticsearch",
            "cassandra",
            "oracle",
            "sqlite",
            "dynamodb",
            "clickhouse",
            "mariadb",
            "neo4j",
            "sql server",
        ],
    },
    SkillCategory {
        english: "Cloud",
        german: "Cloud",
        russian: "Облако",
        members: &[
            "aws",
            "gcp",
            "azure",
            "terraform",
            "docker",
            "kubernetes",
            "k8s",
            "helm",
            "ansible",
            "cloudformation",
            "lambda",
            "ec2",
            "s3",
            "openshift",
            "pulumi",
            "cloud run",
        ],
    },
    SkillCategory {
        english: "Tools",
        german: "Werkzeuge",
        russian: "Инструменты",
        members: &[
            "git",
            "github",
            "gitlab",
            "jira",
            "confluence",
            "jenkins",
            "ci/cd",
            "linux",
            "grafana",
            "prometheus",
            "datadog",
            "bitbucket",
            "figma",
            "postman",
            "vim",
            "make",
            "bazel",
            "github actions",
            "gitlab ci",
            "circleci",
            "sentry",
        ],
    },
];

/// The category of a skill, if the vocabulary knows it.
pub(crate) fn skill_category(skill: &str) -> Option<&'static SkillCategory> {
    let key = skill.trim().to_lowercase();
    SKILL_CATEGORIES
        .iter()
        .find(|c| c.members.contains(&key.as_str()))
}

/// The label of the group for skills the vocabulary does not know.
pub(crate) fn other_skills_label(code: &str) -> &'static str {
    match code {
        "de" => "Weitere",
        "ru" => "Другое",
        _ => "Other",
    }
}
