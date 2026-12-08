//! Previews of saved states and the language lists of the dialogs.

mod common;

use common::{env, job, lang};
use pretty_assertions::assert_eq;
use rg_model::{FieldKind, FieldRef, NodeKind};
use rg_session::{Intent, SessionError, TextTarget};
use rg_store::SnapshotId;

fn bullet_ids(session: &rg_session::Session, count: usize) -> Vec<rg_model::NodeId> {
    session
        .resume()
        .nodes()
        .into_iter()
        .filter(|(_, kind)| *kind == NodeKind::Bullet)
        .map(|(id, _)| id)
        .take(count)
        .collect()
}

#[test]
fn a_preview_lays_out_the_state_and_counts_what_differs_from_now() {
    let env = env();
    let mut session = env.open_sample();
    let marked = session.mark_state().unwrap();

    let same = session.preview_state(&marked).unwrap();
    assert!(same.differs.is_empty());
    assert_ne!(same.layout.document.pages.len(), 0);

    for bullet in bullet_ids(&session, 2) {
        session
            .apply(Intent::SetText {
                field: FieldRef::new(bullet, FieldKind::Bullet),
                value: "Reworded after the mark".into(),
                target: TextTarget::Shared,
            })
            .unwrap();
    }
    session
        .apply(Intent::RenameVersion {
            version: session.version().clone(),
            name: "Renamed".into(),
        })
        .unwrap();

    let preview = session.preview_state(&marked).unwrap();
    assert_eq!(preview.differs.bullets, 2);
    assert_eq!(preview.differs.versions, 1);
    assert_eq!(
        (preview.differs.entries, preview.differs.skills),
        (0, 0),
        "only the reworded bullets and the renamed version differ"
    );
    let text: String = serde_json::to_string(&preview.layout.document).unwrap();
    assert!(
        !text.contains("Reworded after the mark"),
        "the preview shows the state, not the document as it is now"
    );
}

#[test]
fn a_preview_of_an_unknown_state_is_refused() {
    let env = env();
    let session = env.open_sample();
    assert!(matches!(
        session.preview_state(&SnapshotId::new("no-such-state")),
        Err(SessionError::Store(_))
    ));
}

#[test]
fn languages_list_what_each_lacks_in_the_open_version_and_whether_it_is_exported() {
    let env = env();
    let mut session = env.open_sample();
    session
        .apply(Intent::AddLanguage { lang: lang("fr") })
        .unwrap();
    let statuses = session.language_statuses();
    assert_eq!(
        statuses.iter().map(|s| s.lang.as_str()).collect::<Vec<_>>(),
        ["en", "de", "fr"]
    );
    assert!(statuses[0].primary && statuses[0].exported);
    assert_eq!(statuses[0].untranslated, 0);
    assert!(!statuses[2].primary && !statuses[2].exported);
    assert!(statuses[2].untranslated > 0, "a new language has no texts");

    session.select_language(&lang("fr")).unwrap();
    assert_eq!(
        session.untranslated().unwrap().fields.len(),
        statuses[2].untranslated
    );
}

#[test]
fn untranslated_texts_carry_the_text_that_prints_instead_and_vanish_once_translated() {
    let env = env();
    let mut session = env.open_sample();
    assert!(session.untranslated_texts().is_empty(), "the main language");

    session
        .apply(Intent::AddLanguage { lang: lang("fr") })
        .unwrap();
    session.select_language(&lang("fr")).unwrap();
    let missing = session.untranslated_texts();
    assert_eq!(missing.len(), session.untranslated().unwrap().fields.len());
    let name = missing
        .iter()
        .find(|m| m.field.field == FieldKind::Name)
        .expect("the name has no French text");
    assert_eq!(name.text, "Alex Morgan");

    session
        .apply(Intent::SetText {
            field: name.field.clone(),
            value: "Alexandre Morgan".into(),
            target: TextTarget::Shared,
        })
        .unwrap();
    assert!(
        session
            .untranslated_texts()
            .iter()
            .all(|m| m.field.field != FieldKind::Name)
    );
    let _ = job(session.resume(), "Clinic Labs");
}
