//! The example resumes a new library starts with.

mod common;

use common::{env, lang};
use pretty_assertions::assert_eq;
use rg_session::LibraryItem;

fn names(items: &[LibraryItem]) -> Vec<String> {
    let mut names: Vec<String> = items
        .iter()
        .filter_map(|item| match item {
            LibraryItem::Resume(resume) => Some(resume.name.clone()),
            LibraryItem::Damaged { .. } => None,
        })
        .collect();
    names.sort();
    names
}

#[test]
fn an_empty_library_gets_the_examples_once() {
    let env = env();

    let added = env.workspace.add_examples_if_empty().unwrap();

    assert_eq!(added.len(), 3);
    assert_eq!(
        names(&env.workspace.library().unwrap()),
        [
            "Example: Backend engineer, German and English",
            "Example: Data analyst, Spanish",
            "Example: Product designer",
        ]
    );
    assert_eq!(env.workspace.add_examples_if_empty().unwrap(), []);
    assert_eq!(env.workspace.library().unwrap().len(), 3);
}

#[test]
fn a_library_with_a_resume_of_its_own_gets_no_examples() {
    let env = env();
    env.workspace.create_blank("Sam", &lang("en")).unwrap();

    assert_eq!(env.workspace.add_examples_if_empty().unwrap(), []);
    assert_eq!(names(&env.workspace.library().unwrap()), ["Sam"]);
}

#[test]
fn every_example_fits_one_page_and_can_be_exported_in_every_version_and_language() {
    let env = env();
    for id in env.workspace.add_examples_if_empty().unwrap() {
        let mut session = env.workspace.open_session(&id).unwrap();
        let resume = session.resume().clone();
        let mut languages = vec![resume.languages.primary.clone()];
        languages.extend(resume.languages.others.iter().cloned());
        assert!(resume.versions.len() >= 2, "{}", resume.name);
        for version in &resume.versions {
            session.select_version(&version.id).unwrap();
            for language in &languages {
                session.select_language(language).unwrap();
                let context = format!("{} · {} · {language}", resume.name, version.name);
                assert_eq!(session.page().report.pages, 1, "{context}");
                let check = session.check();
                assert!(
                    check.ready && check.errors.is_empty(),
                    "{context}: {:?}",
                    check.errors
                );
            }
        }
    }
}
