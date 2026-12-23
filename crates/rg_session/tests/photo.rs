//! The photo of a resume: choosing, replacing, removing, showing it per version, undo, the page
//! and every export, the JSON copy and what happens when its file is gone.

mod common;

use std::fs;

use common::env;
use rg_export::ExportError;
use rg_import::ImportSource;
use rg_model::{PhotoType, is_photo_file_name};
use rg_scene::Item;
use rg_session::{ExportOptions, Session, SessionError};

/// A PNG of `width` × `height` in one color.
fn png(width: u32, height: u32, color: [u8; 3]) -> Vec<u8> {
    let picture = image::RgbImage::from_pixel(width, height, image::Rgb(color));
    let mut out = Vec::new();
    picture
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .unwrap();
    out
}

fn red() -> Vec<u8> {
    png(80, 60, [200, 30, 30])
}

fn blue() -> Vec<u8> {
    png(50, 50, [30, 30, 200])
}

fn photo_file(session: &Session) -> Option<String> {
    session
        .resume()
        .header
        .photo
        .as_ref()
        .map(|p| p.file.clone())
}

fn has_image(session: &mut Session) -> bool {
    session.page().document.pages[0]
        .items
        .iter()
        .any(|item| matches!(item, Item::Image(_)))
}

/// Whether a PDF holds an image.
fn pdf_has_image(bytes: &[u8]) -> bool {
    let doc = lopdf::Document::load_mem(bytes).unwrap();
    doc.objects.values().any(|object| {
        matches!(object, lopdf::Object::Stream(stream)
            if stream.dict.get(b"Subtype").and_then(lopdf::Object::as_name).ok() == Some(b"Image"))
    })
}

#[test]
fn choosing_a_picture_stores_a_square_jpeg_and_shows_it_in_the_open_version_in_one_step() {
    let env = env();
    let mut session = env.open_sample();
    assert!(!has_image(&mut session));
    let view = session.photo();
    assert!(!view.has_photo && !view.shown && view.images.is_empty());

    let change = session.set_photo(&red()).unwrap();
    assert_eq!(change.undo_label.as_deref(), Some("Add photo"));
    let file = photo_file(&session).unwrap();
    assert!(is_photo_file_name(&file));
    assert_eq!(
        session.resume().header.photo.as_ref().unwrap().media_type,
        PhotoType::Jpeg
    );
    let stored = env
        .workspace
        .root()
        .join("assets")
        .join(session.resume().id.as_str())
        .join(&file);
    let picture = image::load_from_memory(&fs::read(stored).unwrap()).unwrap();
    assert_eq!((picture.width(), picture.height()), (60, 60));

    let view = session.photo();
    assert!(view.has_photo && view.shown && !view.unreadable);
    assert!(view.images.jpeg(&file).is_some());
    assert!(has_image(&mut session));

    // One undo takes back both the photo and the version's switch.
    session.undo().unwrap();
    assert_eq!(photo_file(&session), None);
    assert!(!session.photo().shown);
    assert!(!has_image(&mut session));
    session.redo().unwrap();
    assert_eq!(photo_file(&session), Some(file));
}

#[test]
fn replacing_and_removing_keep_the_old_file_so_undo_brings_it_back() {
    let env = env();
    let mut session = env.open_sample();
    session.set_photo(&red()).unwrap();
    let first = photo_file(&session).unwrap();
    let change = session.set_photo(&blue()).unwrap();
    assert_eq!(change.undo_label.as_deref(), Some("Replace photo"));
    let second = photo_file(&session).unwrap();
    assert_ne!(first, second);

    let change = session.remove_photo().unwrap();
    assert_eq!(change.undo_label.as_deref(), Some("Remove photo"));
    assert_eq!(photo_file(&session), None);
    assert!(!has_image(&mut session));
    // The version still asks for the photo; it comes back with it.
    assert!(session.photo().shown);

    session.undo().unwrap();
    assert_eq!(photo_file(&session), Some(second));
    session.undo().unwrap();
    assert_eq!(photo_file(&session), Some(first.clone()));
    assert!(session.photo().images.jpeg(&first).is_some());
    assert!(has_image(&mut session));
}

#[test]
fn choosing_the_same_picture_again_changes_nothing() {
    let env = env();
    let mut session = env.open_sample();
    let first = session.set_photo(&red()).unwrap();
    let again = session.set_photo(&red()).unwrap();
    assert_eq!(again.document_revision, first.document_revision);
    assert_eq!(
        session.remove_photo().unwrap().undo_label.as_deref(),
        Some("Remove photo")
    );
    let none = session.remove_photo().unwrap();
    assert_eq!(none.undo_label.as_deref(), Some("Remove photo"));
}

#[test]
fn a_version_shows_or_hides_the_photo_on_its_own() {
    let env = env();
    let mut session = env.open_sample();
    session.set_photo(&red()).unwrap();
    let change = session.set_photo_visible(false).unwrap();
    assert_eq!(change.undo_label.as_deref(), Some("Hide photo"));
    assert!(!session.photo().shown && session.photo().has_photo);
    assert!(!has_image(&mut session));
    let unchanged = session.set_photo_visible(false).unwrap();
    assert_eq!(unchanged.document_revision, change.document_revision);
    assert_eq!(
        session
            .set_photo_visible(true)
            .unwrap()
            .undo_label
            .as_deref(),
        Some("Show photo")
    );
    assert!(has_image(&mut session));

    // Another version does not show it until it is switched on there.
    let other = session.resume().versions[1].id.clone();
    session.select_version(&other).unwrap();
    assert!(!session.photo().shown);
    assert!(!has_image(&mut session));
}

#[test]
fn a_picture_that_cannot_be_the_photo_is_refused_in_words_and_changes_nothing() {
    let env = env();
    let mut session = env.open_sample();
    let revision = session.document_revision();
    let mut heic = vec![0, 0, 0, 24];
    heic.extend_from_slice(b"ftypheic\0\0\0\0mif1heic");
    for (bytes, words) in [
        (
            b"not a picture".to_vec(),
            "Choose a JPEG, PNG or WebP picture.",
        ),
        (
            heic,
            "HEIC pictures can't be used. Save the picture as JPEG or PNG and choose it again.",
        ),
    ] {
        let error = session.set_photo(&bytes).unwrap_err();
        assert!(matches!(error, SessionError::Photo(_)));
        assert_eq!(error.message(), words);
    }
    assert_eq!(session.document_revision(), revision);
    let assets = env.workspace.root().join("assets");
    assert!(!assets.join(session.resume().id.as_str()).exists());
}

#[test]
fn the_pdf_the_zip_and_the_thumbnail_include_the_photo_where_the_version_shows_it() {
    let env = env();
    let mut session = env.open_sample();
    let options = ExportOptions::default();
    let without = session.export_pdf(&options).unwrap();
    assert!(!pdf_has_image(&without.bytes));
    session.set_photo(&red()).unwrap();
    let with = session.export_pdf(&options).unwrap();
    assert!(pdf_has_image(&with.bytes));

    let zip = session.export_all_zip(&options).unwrap();
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(zip.bytes)).unwrap();
    let mut with_image = 0;
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        std::io::Read::read_to_end(&mut file, &mut bytes).unwrap();
        with_image += usize::from(pdf_has_image(&bytes));
    }
    // Only the open version shows the photo, in each of the resume's languages.
    assert_eq!(with_image, session.resume().languages.all().count());

    session.save_now(env.now());
    let id = session.resume().id.clone();
    let thumbnail = image::load_from_memory(&env.workspace.thumbnail(&id, 300).unwrap())
        .unwrap()
        .to_rgb8();
    let reddish = thumbnail
        .pixels()
        .filter(|p| p.0[0] > 150 && p.0[1] < 80 && p.0[2] < 80)
        .count();
    assert!(reddish > 50, "the thumbnail shows the red photo: {reddish}");
}

#[test]
fn a_photo_whose_file_is_gone_leaves_every_page_and_export_as_without_a_photo() {
    let env = env();
    let mut session = env.open_sample();
    session.set_photo(&red()).unwrap();
    session.save_now(env.now());
    let id = session.resume().id.clone();
    let file = photo_file(&session).unwrap();
    drop(session);
    fs::remove_file(
        env.workspace
            .root()
            .join("assets")
            .join(id.as_str())
            .join(&file),
    )
    .unwrap();

    let mut session = env.workspace.open_session(&id).unwrap();
    let view = session.photo();
    assert!(view.has_photo && view.unreadable && view.images.is_empty());
    assert!(!has_image(&mut session));
    let pdf = session.export_pdf(&ExportOptions::default()).unwrap();
    assert!(!pdf_has_image(&pdf.bytes));
    env.workspace.thumbnail(&id, 200).unwrap();
    let copy = env.workspace.duplicate(&id).unwrap();
    let copy = env.workspace.open_session(&copy).unwrap();
    assert_eq!(copy.resume().header.photo, None);
}

#[test]
fn a_damaged_photo_file_is_treated_as_missing() {
    let env = env();
    let mut session = env.open_sample();
    session.set_photo(&red()).unwrap();
    let id = session.resume().id.clone();
    let file = photo_file(&session).unwrap();
    session.save_now(env.now());
    drop(session);
    let path = env
        .workspace
        .root()
        .join("assets")
        .join(id.as_str())
        .join(&file);
    fs::write(&path, b"garbage").unwrap();
    let mut session = env.workspace.open_session(&id).unwrap();
    assert!(session.photo().unreadable);
    assert!(!has_image(&mut session));
    assert!(!matches!(
        session.export_pdf(&ExportOptions::default()),
        Err(SessionError::Export(ExportError::Pdf(_)))
    ));
}

#[test]
fn a_json_copy_carries_the_photo_and_importing_it_makes_the_same_resume_with_its_photo() {
    let env = env();
    let mut session = env.open_sample();
    session.set_photo(&red()).unwrap();
    let file = photo_file(&session).unwrap();
    let copy = session.export_json().unwrap();
    let text = String::from_utf8(copy.bytes.clone()).unwrap();
    assert!(text.contains("\"data\": \""), "the picture is inside");
    // The resume's own file never holds the picture.
    session.save_now(env.now());
    let id = session.resume().id.clone();
    let stored = fs::read_dir(env.workspace.root())
        .unwrap()
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "json"))
        .map(|entry| fs::read_to_string(entry.path()).unwrap())
        // The index of the library names the resume too: its own file is the one whose id
        // this is.
        .find(|text| {
            serde_json::from_str::<serde_json::Value>(text)
                .is_ok_and(|file| file["id"] == id.as_str())
        })
        .unwrap();
    assert!(stored.contains(&file) && !stored.contains("\"data\""));

    // Into another library: the photo comes along, stored under the same content name.
    let other = common::env();
    let pending = other
        .workspace
        .read_import(
            ImportSource::Json(copy.bytes),
            Some("copy.json"),
            &mut |_| {},
        )
        .unwrap();
    let pages = other.workspace.pending_import_pages(&pending);
    assert!(
        pages[0]
            .items
            .iter()
            .any(|item| matches!(item, Item::Image(_)))
    );
    let created = other.workspace.create_from_import(&pending.id).unwrap();
    let mut imported = other.workspace.open_session(&created).unwrap();
    assert_eq!(
        imported.resume().header.photo,
        session.resume().header.photo
    );
    assert_eq!(imported.resume().sections, session.resume().sections);
    assert!(imported.photo().images.jpeg(&file).is_some());
    assert!(has_image(&mut imported));
}

#[test]
fn a_json_copy_without_the_picture_imports_without_the_photo() {
    let env = env();
    let mut session = env.open_sample();
    session.set_photo(&red()).unwrap();
    let copy = session.export_json().unwrap();
    let mut value: serde_json::Value = serde_json::from_slice(&copy.bytes).unwrap();
    value["header"]["photo"]
        .as_object_mut()
        .unwrap()
        .remove("data");
    let other = common::env();
    let pending = other
        .workspace
        .read_import(
            ImportSource::Json(value.to_string().into_bytes()),
            None,
            &mut |_| {},
        )
        .unwrap();
    let created = other.workspace.create_from_import(&pending.id).unwrap();
    let imported = other.workspace.open_session(&created).unwrap();
    assert_eq!(imported.resume().header.photo, None);
}

#[test]
fn cleaning_up_deletes_a_replaced_photo_once_no_saved_state_names_it() {
    let env = env();
    let mut session = env.open_sample();
    session.set_photo(&red()).unwrap();
    let first = photo_file(&session).unwrap();
    session.save_now(env.now());
    let marked = session.mark_state().unwrap();
    session.set_photo(&blue()).unwrap();
    let second = photo_file(&session).unwrap();
    session.save_now(env.now());
    let id = session.resume().id.clone();
    let assets = env.workspace.root().join("assets").join(id.as_str());

    env.workspace.clean_up().unwrap();
    assert!(assets.join(&first).exists(), "a saved state names it");
    assert!(assets.join(&second).exists());
    session.restore(&marked).unwrap();
    assert_eq!(photo_file(&session), Some(first.clone()));
    assert!(has_image(&mut session));
    session.save_now(env.now());

    // Without the saved states, only the photo the resume shows is kept.
    env.workspace.clear_history().unwrap();
    env.workspace.clean_up().unwrap();
    assert!(assets.join(&first).exists());
    assert!(!assets.join(&second).exists());
}

#[test]
fn a_picture_read_from_its_file_becomes_the_photo_and_a_file_of_another_kind_is_refused() {
    let env = env();
    let mut session = env.open_sample();
    let folder = tempfile::tempdir().unwrap();
    let picture = folder.path().join("portrait.png");
    fs::write(&picture, red()).unwrap();
    let chosen = rg_session::ChosenPhoto::read(&picture).unwrap();
    session.set_chosen_photo(chosen).unwrap();
    assert!(has_image(&mut session));

    let notes = folder.path().join("notes.txt");
    fs::write(&notes, "not a picture").unwrap();
    let error = rg_session::ChosenPhoto::read(&notes).unwrap_err();
    assert_eq!(error.message(), "Choose a JPEG, PNG or WebP picture.");
    let gone = rg_session::ChosenPhoto::read(&folder.path().join("gone.jpg")).unwrap_err();
    assert!(matches!(gone, SessionError::Store(_)), "{gone:?}");
}

#[test]
fn a_saved_state_previews_with_the_photo_it_had_even_after_it_was_replaced() {
    let env = env();
    let mut session = env.open_sample();
    session.set_photo(&red()).unwrap();
    let first = photo_file(&session).unwrap();
    session.save_now(env.now());
    let marked = session.mark_state().unwrap();
    session.set_photo(&blue()).unwrap();

    let preview = session.preview_state(&marked).unwrap();
    assert!(preview.images.jpeg(&first).is_some());
    let shown = preview.layout.document.pages[0]
        .items
        .iter()
        .find_map(|item| match item {
            Item::Image(image) => Some(image.image.clone()),
            _ => None,
        });
    assert_eq!(shown, Some(first));
}

#[test]
fn the_hint_about_a_shown_photo_leads_to_the_photos_controls() {
    let env = env();
    let mut session = env.open_sample();
    session.set_photo(&red()).unwrap();
    let finding = session
        .check()
        .hints
        .iter()
        .find(|finding| finding.rule == rg_session::Rule::PhotoShown)
        .cloned()
        .expect("the check names the photo");
    assert_eq!(
        session.finding_step(&finding),
        Some(rg_session::FindingStep::ShowPhoto)
    );
}
