//! Opening a JSON copy: the resume it makes, its photo and the files that are refused.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{Env, content, env};
use pretty_assertions::assert_eq;
use rg_model::fixtures::alex_morgan;
use rg_model::{PageSize, Resume};
use rg_session::{JsonCopyError, SessionError, Settings};

/// A PNG in one color.
fn picture() -> Vec<u8> {
    let picture = image::RgbImage::from_pixel(80, 60, image::Rgb([200, 30, 30]));
    let mut out = Vec::new();
    picture
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .unwrap();
    out
}

/// A library with the sample resume, which has a photo, and the JSON copy of that resume.
fn exported() -> (Env, Resume, PathBuf) {
    let env = env();
    let mut session = env.open_sample();
    session.set_photo(&picture()).unwrap();
    session.save_now(env.now());
    let resume = session.resume().clone();
    let copy = env.workspace.export_json(&resume.id).unwrap();
    (env, resume, copy)
}

fn write(env: &Env, text: &str) -> PathBuf {
    let path = env.dir.path().join("exports").join("copy.json");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, text).unwrap();
    path
}

/// Why `text` is refused; the library stays empty.
fn refusal(text: &str) -> JsonCopyError {
    let env = env();
    let path = write(&env, text);
    let error = env.workspace.open_json_copy(&path).unwrap_err();
    assert_eq!(env.workspace.library().unwrap(), []);
    match error {
        SessionError::JsonCopy(error) => error,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_json_copy_opens_in_another_library_as_the_same_resume_with_its_photo() {
    let (_env, resume, copy) = exported();
    let other = env();

    let id = other.workspace.open_json_copy(&copy).unwrap();

    assert_eq!(id, resume.id);
    let mut session = other.workspace.open_session(&id).unwrap();
    let mut expected = content(&resume);
    expected.created = session.resume().created;
    assert_eq!(content(session.resume()), expected);
    let file = resume.header.photo.unwrap().file;
    assert!(session.photo().images.jpeg(&file).is_some());
}

#[test]
fn a_json_copy_keeps_its_own_design() {
    let env = env();
    let mut settings = Settings::default();
    settings.general.paper_size = PageSize::UsLetter;
    env.workspace.set_settings(&settings);
    let mut resume = alex_morgan();
    resume.versions[0].design.page = PageSize::A4;
    let path = write(&env, &resume.to_json_pretty().unwrap());

    let id = env.workspace.open_json_copy(&path).unwrap();

    let session = env.workspace.open_session(&id).unwrap();
    assert_eq!(session.resume().versions[0].design.page, PageSize::A4);
}

#[test]
fn a_json_copy_without_the_picture_opens_without_the_photo() {
    let (_env, _, copy) = exported();
    let mut value: serde_json::Value = serde_json::from_slice(&fs::read(copy).unwrap()).unwrap();
    value["header"]["photo"]
        .as_object_mut()
        .unwrap()
        .remove("data");
    let other = env();
    let path = write(&other, &value.to_string());

    let id = other.workspace.open_json_copy(&path).unwrap();

    let session = other.workspace.open_session(&id).unwrap();
    assert_eq!(session.resume().header.photo, None);
}

#[test]
fn a_file_that_is_not_a_json_copy_is_refused_with_the_reason() {
    assert!(matches!(
        refusal("Alex Morgan, engineer"),
        JsonCopyError::NotJson(_)
    ));
    assert!(matches!(
        refusal(r#"{"name": "a package"}"#),
        JsonCopyError::NotAResume(_)
    ));
    let mut invalid = alex_morgan();
    invalid.versions[0]
        .excluded
        .insert("aaaaaaaaaa".parse().unwrap());
    assert!(matches!(
        refusal(&invalid.to_json_pretty().unwrap()),
        JsonCopyError::NotAResume(_)
    ));
    let mut newer = serde_json::to_value(alex_morgan()).unwrap();
    newer["schema_version"] = serde_json::json!(99);
    assert!(matches!(
        refusal(&newer.to_string()),
        JsonCopyError::NewerVersion { found: 99, .. }
    ));
}

#[test]
fn a_copy_of_a_resume_in_the_library_is_refused_and_the_resume_keeps_its_photo() {
    let (env, resume, copy) = exported();

    let error = env.workspace.open_json_copy(&copy).unwrap_err();

    assert!(matches!(
        error,
        SessionError::JsonCopy(JsonCopyError::AlreadyInLibrary(id)) if id == resume.id
    ));
    assert_eq!(env.workspace.library().unwrap().len(), 1);
    let mut session = env.workspace.open_session(&resume.id).unwrap();
    let file = resume.header.photo.unwrap().file;
    assert!(session.photo().images.jpeg(&file).is_some());
}

#[test]
fn a_file_that_cannot_be_read_names_the_file() {
    let env = env();
    let error = env
        .workspace
        .open_json_copy(&env.dir.path().join("gone.json"))
        .unwrap_err();
    assert!(error.message().contains("gone.json"), "{}", error.message());
}
