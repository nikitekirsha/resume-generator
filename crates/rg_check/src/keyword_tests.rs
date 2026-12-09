//! Keyword extraction, the match against a version and "Fit to the job".

use std::collections::BTreeSet;

use pretty_assertions::assert_eq;
use rg_model::{
    History, JobChange, JobTarget, NodeId, Op, Resume, SectionBody, VersionPatch, apply_all,
};

use crate::testing::{add_bullet, de, edit, en, entry, senior, skill_id, version_id};
use crate::{KeywordMatch, fit_to_job, match_job, search_vocabulary};

const DESIGN_JOB: &str = "Staff Data Engineer — Logistics Platform. You will own batch and streaming \
    pipelines, Airflow, Terraform, dbt and Spark...";

fn match_in_senior(job: &str) -> KeywordMatch {
    let (resume, version) = senior();
    match_job(job, &resume, &version, &en())
}

fn names(hits: &[crate::KeywordHit]) -> Vec<&str> {
    hits.iter().map(|h| h.keyword.as_str()).collect()
}

/// A resume with no content of its own: every keyword of a job is missing from it.
fn all_keywords(job: &str) -> Vec<String> {
    let m = match_in_senior(job);
    m.in_version
        .iter()
        .chain(&m.elsewhere)
        .chain(&m.missing)
        .map(|h| h.keyword.clone())
        .collect()
}

// Extraction

#[test]
fn aliases_plurals_punctuation_and_multi_word_terms_are_found() {
    let cases: [(&str, &[&str]); 12] = [
        (
            "Postgres, k8s and CI/CD",
            &["PostgreSQL", "Kubernetes", "CI/CD"],
        ),
        ("PostgreSQL (postgres)", &["PostgreSQL"]),
        ("machine-learning, Machine Learning", &["Machine Learning"]),
        (
            "microservices & data pipelines",
            &["Microservices", "Data Pipeline"],
        ),
        (
            "Node.js/React.js; TypeScript",
            &["Node.js", "React", "TypeScript"],
        ),
        ("C++, C# and .NET", &["C++", "C#", ".NET"]),
        ("We use Go, not go to market", &["Go", "Go-to-Market"]),
        (
            "PySpark jobs on AWS (Amazon Web Services)",
            &["Apache Spark", "AWS"],
        ),
        ("SQL, SQLs and sql", &["SQL"]),
        ("Figma, Sketch & Adobe XD", &["Figma", "Sketch", "Adobe XD"]),
        (
            "Financial modelling, budgeting, IFRS",
            &["Financial Modeling", "Budgeting", "IFRS"],
        ),
        ("Scrum/Kanban teams, OKRs", &["Scrum", "Kanban", "OKRs"]),
    ];
    for (text, expected) in cases {
        let found: Vec<_> = {
            let m = match_in_senior(text);
            let mut all: Vec<_> = m
                .in_version
                .iter()
                .chain(&m.elsewhere)
                .chain(&m.missing)
                .collect();
            all.sort_by_key(|h| {
                text.to_lowercase()
                    .find(&h.keyword.to_lowercase())
                    .unwrap_or(usize::MAX)
            });
            all.iter().map(|h| h.keyword.clone()).collect()
        };
        let mut expected: Vec<_> = expected.iter().map(|s| (*s).to_owned()).collect();
        let mut found = found;
        expected.sort();
        found.sort();
        assert_eq!(found, expected, "{text}");
    }
}

#[test]
fn german_and_english_posts_with_english_tech_terms_give_the_same_keywords() {
    let german = "Data Engineer (m/w/d) bei Beispiel GmbH. Wir suchen Erfahrung mit Python, SQL und \
        Kubernetes sowie Kenntnisse in Apache Kafka, Docker und Terraform.";
    let english = "Data Engineer (m/f/d) at Example Inc. We want experience with Python, SQL and \
        Kubernetes plus knowledge of Apache Kafka, Docker and Terraform.";
    let mut a = all_keywords(german);
    let mut b = all_keywords(english);
    a.sort();
    b.sort();
    assert_eq!(
        a,
        [
            "Apache Kafka",
            "Docker",
            "Kubernetes",
            "Python",
            "SQL",
            "Terraform"
        ]
    );
    assert_eq!(a, b);
}

#[test]
fn keywords_are_listed_by_how_often_the_post_mentions_them() {
    let m = match_in_senior("SQL first, then Python and Python again, python, SQL, Rust.");
    let counted: Vec<_> = m
        .in_version
        .iter()
        .map(|h| (h.keyword.as_str(), h.mentions))
        .collect();
    assert_eq!(counted, [("Python", 3), ("SQL", 2)]);
    assert_eq!(names(&m.missing), ["Rust"]);
}

#[test]
fn a_post_without_known_terms_has_no_keywords() {
    let m = match_in_senior("We are a friendly team and love cake.");
    assert_eq!(m.total(), 0);
    assert_eq!(m.matched(), 0);
    assert_eq!(match_in_senior("").total(), 0);
}

// Match against the sample

#[test]
fn the_designs_job_post_lacks_staff_in_the_title() {
    let m = match_in_senior(DESIGN_JOB);
    assert_eq!(m.title.job_title, "Staff Data Engineer");
    assert_eq!(m.title.words, ["Staff", "Data", "Engineer"]);
    assert_eq!(m.title.missing, ["Staff"]);
    assert_ne!(m.title.missing, Vec::<String>::new());
}

#[test]
fn the_function_words_of_a_title_in_another_language_are_not_title_words() {
    let cases: [(&str, &[&str]); 4] = [
        (
            "Analista de datos con SQL y Python. Buscamos a alguien.",
            &["Analista", "datos", "SQL", "Python"],
        ),
        (
            "Responsable des données et de la BI (H/F)",
            &["Responsable", "données", "BI"],
        ),
        (
            "Engenheiro de dados para a plataforma",
            &["Engenheiro", "dados", "plataforma"],
        ),
        ("Аналитик данных и BI", &["Аналитик", "данных", "BI"]),
    ];
    for (job, words) in cases {
        let m = match_in_senior(job);
        assert_eq!(m.title.words, words, "{job}");
        for filler in ["con", "de", "y", "des", "et", "la", "para", "a", "и"] {
            assert!(
                !m.title.missing.iter().any(|w| w == filler),
                "{job}: {filler}"
            );
        }
    }
}

#[test]
fn a_headline_with_every_title_word_matches() {
    let (resume, version) = senior();
    let m = match_job(
        "Senior Data Engineer (m/w/d), Berlin. Python.",
        &resume,
        &version,
        &en(),
    );
    assert_eq!(m.title.missing, Vec::<String>::new());
    assert_eq!(m.title.words, ["Senior", "Data", "Engineer"]);
}

#[test]
fn the_title_uses_the_versions_own_headline() {
    let (resume, _) = senior();
    let platform = version_id(&resume, "Platform · Stripe");
    let m = match_job(
        "Data Platform Engineer, Stripe. Build things.",
        &resume,
        &platform,
        &en(),
    );
    assert_eq!(m.title.job_title, "Data Platform Engineer");
    assert_eq!(m.title.missing, Vec::<String>::new());
    let senior_id = version_id(&resume, "Senior");
    let m = match_job(
        "Data Platform Engineer, Stripe. Build things.",
        &resume,
        &senior_id,
        &en(),
    );
    assert_eq!(m.title.missing, ["Platform"]);
}

#[test]
fn job_titles_are_cut_at_the_first_separator_and_labels_are_skipped() {
    let cases = [
        (
            "Job title: Staff Data Engineer\nWe build.",
            "Staff Data Engineer",
        ),
        ("Sr. Data Engineer - Berlin", "Sr. Data Engineer"),
        ("Data Engineer | Remote", "Data Engineer"),
        ("Data Engineer. We are hiring.", "Data Engineer"),
        ("\n\n  Product Manager (Growth)", "Product Manager"),
        (
            "We are a fast growing company that builds logistics software for everyone around",
            "",
        ),
    ];
    for (text, expected) in cases {
        assert_eq!(match_in_senior(text).title.job_title, expected, "{text}");
    }
}

#[test]
fn keywords_shown_by_the_version_are_in_the_version() {
    let m = match_in_senior(DESIGN_JOB);
    assert_eq!(
        names(&m.in_version),
        [
            "Logistics",
            "Batch Processing",
            "Stream Processing",
            "Apache Airflow",
            "Terraform",
            "dbt",
            "Apache Spark"
        ]
    );
    assert_eq!((m.matched(), m.total()), (7, 7));
    assert!(m.in_version.iter().all(|h| !h.places.is_empty()));
}

/// The sample with Spark only in the hidden Brightpath entry.
fn spark_only_in_brightpath() -> (Resume, NodeId) {
    let (mut resume, version) = senior();
    let spark = skill_id(&resume, "Spark");
    edit(&mut resume, Op::Remove { node: spark });
    add_bullet(
        &mut resume,
        "Brightpath",
        "Prototyped nightly Spark jobs for 3 teams",
    );
    (resume, version)
}

#[test]
fn a_keyword_in_a_hidden_entry_is_elsewhere_and_names_the_entry() {
    let (resume, version) = spark_only_in_brightpath();
    let m = match_job(DESIGN_JOB, &resume, &version, &en());
    assert!(!names(&m.in_version).contains(&"Apache Spark"));
    let spark = m
        .elsewhere
        .iter()
        .find(|h| h.keyword == "Apache Spark")
        .unwrap();
    assert_eq!(spark.places.len(), 1);
    assert_eq!(spark.places[0].label, "Brightpath");
    assert_eq!(
        spark.places[0].target,
        crate::Target::Node(entry(&resume, "Brightpath").id.clone())
    );
}

#[test]
fn a_keyword_elsewhere_names_the_hidden_nodes_that_carry_it() {
    let (resume, version) = spark_only_in_brightpath();
    let m = match_job(DESIGN_JOB, &resume, &version, &en());
    let spark = m
        .elsewhere
        .iter()
        .find(|h| h.keyword == "Apache Spark")
        .unwrap();
    let brightpath = entry(&resume, "Brightpath");
    let mut own: Vec<&NodeId> = vec![&brightpath.id];
    own.extend(brightpath.bullets.iter().map(|b| &b.id));
    own.extend(brightpath.keywords.iter().map(|k| &k.id));
    assert!(
        spark
            .hidden_nodes
            .first()
            .is_some_and(|node| own.contains(&node))
    );
    assert!(spark.hidden_nodes.iter().all(|node| own.contains(&node)));
    assert!(m.in_version.iter().all(|h| h.hidden_nodes.is_empty()));
}

#[test]
fn showing_the_entry_moves_the_keyword_into_the_version() {
    let (mut resume, version) = spark_only_in_brightpath();
    let brightpath = entry(&resume, "Brightpath").id.clone();
    edit(
        &mut resume,
        Op::SetIncluded {
            version: version.clone(),
            node: brightpath,
            included: true,
        },
    );
    let m = match_job(DESIGN_JOB, &resume, &version, &en());
    let spark = m
        .in_version
        .iter()
        .find(|h| h.keyword == "Apache Spark")
        .unwrap();
    assert_eq!(spark.places[0].label, "Brightpath");
    assert!(m.elsewhere.iter().all(|h| h.keyword != "Apache Spark"));
}

#[test]
fn a_keyword_nowhere_in_the_resume_is_missing() {
    let m = match_in_senior("Experience with Rust and Databricks.");
    assert_eq!(names(&m.missing), ["Rust", "Databricks"]);
    assert!(m.missing.iter().all(|h| h.places.is_empty()));
    assert_eq!(m.matched(), 0);
    assert_eq!(m.total(), 2);
}

#[test]
fn a_hidden_skill_group_counts_as_hidden() {
    let (mut resume, version) = senior();
    let group = match &resume
        .sections
        .iter()
        .find(|s| matches!(s.body, SectionBody::SkillGroups(_)))
        .unwrap()
        .body
    {
        SectionBody::SkillGroups(groups) => groups[2].id.clone(),
        _ => unreachable!(),
    };
    edit(
        &mut resume,
        Op::SetIncluded {
            version: version.clone(),
            node: group,
            included: false,
        },
    );
    let m = match_job("Kubernetes", &resume, &version, &en());
    assert_eq!(names(&m.elsewhere), ["Kubernetes"]);
}

#[test]
fn texts_are_matched_in_the_language_being_checked_with_fallback() {
    let (resume, version) = senior();
    let m = match_job("Python", &resume, &version, &de());
    assert_eq!(names(&m.in_version), ["Python"]);
    assert_eq!(m.lang, de());
}

// Ignored keywords

fn ignore(resume: &mut Resume, version: &NodeId, keywords: &[&str]) {
    edit(
        resume,
        Op::SetVersion {
            version: version.clone(),
            patch: VersionPatch {
                job: Some(JobChange::Set(JobTarget {
                    text: DESIGN_JOB.to_owned(),
                    ignored_keywords: keywords
                        .iter()
                        .map(|k| (*k).to_owned())
                        .collect::<BTreeSet<_>>(),
                })),
                ..VersionPatch::default()
            },
        },
    );
}

#[test]
fn an_ignored_keyword_is_listed_apart_and_not_counted() {
    let (mut resume, version) = senior();
    let before = match_job("Rust, Databricks, Python", &resume, &version, &en());
    ignore(&mut resume, &version, &["rust"]);
    let after = match_job("Rust, Databricks, Python", &resume, &version, &en());
    assert_eq!(names(&after.ignored), ["Rust"]);
    assert_eq!(after.total(), before.total() - 1);
    assert_eq!(after.matched(), before.matched());
    assert_eq!(after.missing.len(), before.missing.len() - 1);
}

#[test]
fn ignoring_a_missing_keyword_never_lowers_the_match() {
    let (mut resume, version) = senior();
    let before = match_job(DESIGN_JOB, &resume, &version, &en());
    let mut ignored = Vec::new();
    for hit in &before.missing {
        ignored.push(hit.keyword.to_lowercase());
        let refs: Vec<&str> = ignored.iter().map(String::as_str).collect();
        ignore(&mut resume, &version, &refs);
        let after = match_job(DESIGN_JOB, &resume, &version, &en());
        assert!(after.matched() >= before.matched());
        assert!(after.matched() * before.total() >= before.matched() * after.total());
        assert_eq!(after.total() + ignored.len(), before.total());
    }
}

#[test]
fn ignored_keywords_are_compared_without_case() {
    let (mut resume, version) = senior();
    ignore(&mut resume, &version, &["DBT", "apache spark"]);
    let m = match_job(DESIGN_JOB, &resume, &version, &en());
    let mut ignored = names(&m.ignored);
    ignored.sort_unstable();
    assert_eq!(ignored, ["Apache Spark", "dbt"]);
}

// Fit to the job

fn included_bullets(resume: &Resume, version: &NodeId, organization: &str) -> usize {
    let hidden = &resume.version(version).unwrap().excluded;
    entry(resume, organization)
        .bullets
        .iter()
        .filter(|b| !hidden.contains(&b.id))
        .count()
}

#[test]
fn fit_to_job_unticks_bullets_without_a_keyword_of_the_job() {
    let (mut resume, version) = senior();
    let job = match_job(DESIGN_JOB, &resume, &version, &en());
    let ops = fit_to_job(&resume, &version, &job);
    // Northwind: the warehouse bullet and the team bullet; Clinic Labs: the warehouse spend.
    assert_eq!(ops.len(), 3);
    assert!(ops.iter().all(
        |op| matches!(op, Op::SetIncluded { included: false, version: v, .. } if *v == version)
    ));
    apply_all(&mut resume, ops).unwrap();
    assert_eq!(
        included_bullets(&resume, &version, "Northwind Logistics"),
        1
    );
    assert_eq!(included_bullets(&resume, &version, "Clinic Labs"), 1);
}

#[test]
fn fit_to_job_leaves_at_least_one_bullet_per_entry() {
    let (mut resume, version) = senior();
    // No bullet of any entry mentions Rust.
    let job = match_job("Rust, Databricks", &resume, &version, &en());
    let ops = fit_to_job(&resume, &version, &job);
    apply_all(&mut resume, ops.clone()).unwrap();
    for organization in ["Northwind Logistics", "Clinic Labs"] {
        assert_eq!(
            included_bullets(&resume, &version, organization),
            1,
            "{organization}"
        );
    }
    assert_eq!(ops.len(), 2 + 1);
    // The first bullet is the one that stays.
    let (original, _) = senior();
    let kept = &entry(&original, "Northwind Logistics").bullets[0].id;
    assert!(!resume.version(&version).unwrap().excluded.contains(kept));
}

#[test]
fn fit_to_job_does_nothing_without_keywords_and_never_touches_hidden_bullets() {
    let (resume, version) = senior();
    let none = match_job("friendly team", &resume, &version, &en());
    assert_eq!(fit_to_job(&resume, &version, &none), vec![]);
    let job = match_job(DESIGN_JOB, &resume, &version, &en());
    let brightpath: Vec<_> = entry(&resume, "Brightpath")
        .bullets
        .iter()
        .map(|b| b.id.clone())
        .collect();
    for op in fit_to_job(&resume, &version, &job) {
        let Op::SetIncluded { node, .. } = op else {
            panic!("unexpected op")
        };
        assert!(!brightpath.contains(&node));
    }
}

#[test]
fn ignored_keywords_do_not_keep_a_bullet() {
    let (mut resume, version) = senior();
    ignore(&mut resume, &version, &["dbt"]);
    let job = match_job("dbt, Kafka", &resume, &version, &en());
    let ops = fit_to_job(&resume, &version, &job);
    let northwind: Vec<_> = entry(&resume, "Northwind Logistics")
        .bullets
        .iter()
        .map(|b| b.id.clone())
        .collect();
    // The dbt bullet no longer counts, so Northwind keeps only its first bullet.
    let unticked: Vec<_> = ops
        .iter()
        .filter_map(|op| match op {
            Op::SetIncluded { node, .. } if northwind.contains(node) => Some(node.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(unticked, [northwind[1].clone(), northwind[2].clone()]);
}

#[test]
fn fitting_is_one_undo_step() {
    let (mut resume, version) = senior();
    let original = resume.clone();
    let job = match_job(DESIGN_JOB, &resume, &version, &en());
    let ops = fit_to_job(&resume, &version, &job);
    let mut history = History::new();
    history
        .apply_group(&mut resume, "Fit to the job".into(), ops, None)
        .unwrap();
    assert_ne!(resume, original);
    history.undo(&mut resume).unwrap();
    assert_eq!(resume, original);
}

#[test]
fn fit_to_job_for_an_unknown_version_does_nothing() {
    let (resume, version) = senior();
    let job = match_job(DESIGN_JOB, &resume, &version, &en());
    assert_eq!(fit_to_job(&resume, &crate::testing::new_id(), &job), vec![]);
}

// Vocabulary

#[test]
fn suggestions_serve_tag_inputs() {
    let found = search_vocabulary("kub", 5);
    assert!(found.iter().any(|s| s.name == "Kubernetes"));
    assert_eq!(search_vocabulary("k8", 5)[0].name, "Kubernetes");
}
