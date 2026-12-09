//! Saved states: marking with ⌘S, restoring as an undoable change.

mod common;

use common::{content, env, job, lang, section_id};
use pretty_assertions::assert_eq;
use rg_model::{FieldKind, FieldRef, SectionKind};
use rg_session::{Flush, Intent, NewContent, SessionError, TextTarget};
use rg_store::SnapshotReason;

fn scramble(session: &mut rg_session::Session) {
    let bullet = job(session.resume(), "Clinic Labs").bullets[0].id.clone();
    session
        .apply(Intent::SetText {
            field: FieldRef::new(bullet, FieldKind::Bullet),
            value: "Changed after the mark".into(),
            target: TextTarget::Shared,
        })
        .unwrap();
    let education = section_id(session.resume(), SectionKind::Education);
    session.apply(Intent::Remove { node: education }).unwrap();
    session
        .apply(Intent::RenameResume {
            name: "Renamed".into(),
        })
        .unwrap();
    session
        .apply(Intent::AddLanguage { lang: lang("fr") })
        .unwrap();
    session
        .apply(Intent::Insert {
            content: NewContent::Contact(rg_session::NewContact::Email("new@example.com".into())),
            index: Some(0),
        })
        .unwrap();
    session
        .apply(Intent::SetPrimaryLanguage { lang: lang("de") })
        .unwrap();
}

#[test]
fn marking_a_state_keeps_it_in_the_history_with_its_label() {
    let env = env();
    let mut session = env.open_sample();
    let id = session.mark_state().unwrap();
    let states = session.history().unwrap();
    assert_eq!(states.len(), 1);
    assert_eq!(states[0].id, id);
    assert_eq!(states[0].reason, SnapshotReason::Marked);
    assert_eq!(
        states[0].detail, None,
        "the reason is stored, not its wording"
    );
}

#[test]
fn restoring_a_state_brings_its_content_back_as_one_undoable_change() {
    let env = env();
    let mut session = env.open_sample();
    let original = content(session.resume());
    let marked = session.mark_state().unwrap();
    scramble(&mut session);
    let scrambled = content(session.resume());
    assert_ne!(scrambled, original);

    let change = session.restore(&marked).unwrap();
    assert_eq!(change.label.as_deref(), Some("Restore state"));
    assert!(change.document_changed && change.layout_invalidated);
    assert_eq!(content(session.resume()), original);
    assert_eq!(session.undo_label(), Some("Restore state"));
    assert_eq!(session.undo_tooltip(), "Undo restore state");

    session.undo().unwrap();
    assert_eq!(session.redo_tooltip(), "Redo restore state");
    assert_eq!(
        content(session.resume()),
        scrambled,
        "undo returns to the state before"
    );
    session.redo().unwrap();
    assert_eq!(content(session.resume()), original);
}

#[test]
fn the_state_before_a_restore_is_kept_in_the_history() {
    let env = env();
    let mut session = env.open_sample();
    let marked = session.mark_state().unwrap();
    scramble(&mut session);
    session.restore(&marked).unwrap();
    let reasons: Vec<_> = session
        .history()
        .unwrap()
        .iter()
        .map(|s| s.reason)
        .collect();
    assert_eq!(reasons.len(), 2);
    assert!(reasons.contains(&SnapshotReason::Marked));
    assert!(reasons.contains(&SnapshotReason::BeforeRestore));
    // The kept state is the scrambled one: restoring it from the history brings it back.
    let before = session
        .history()
        .unwrap()
        .into_iter()
        .find(|s| s.reason == SnapshotReason::BeforeRestore)
        .unwrap();
    session.restore(&before.id).unwrap();
    assert_eq!(session.resume().name, "Renamed");
}

#[test]
fn a_restored_state_is_saved_like_any_change() {
    let env = env();
    let mut session = env.open_sample();
    let id = session.resume().id.clone();
    let marked = session.mark_state().unwrap();
    scramble(&mut session);
    assert_eq!(session.save_now(env.advance_ms(300)), Flush::Saved);
    session.restore(&marked).unwrap();
    assert_eq!(session.flush_if_due(env.advance_ms(300)), Flush::Saved);
    let on_disk = env.workspace.open_session(&id).unwrap();
    assert_eq!(content(on_disk.resume()), content(session.resume()));
    assert_eq!(on_disk.resume().name, "Data engineer");
}

#[test]
fn restoring_keeps_the_open_version_and_language_when_they_still_exist() {
    let env = env();
    let mut session = env.open_sample();
    let marked = session.mark_state().unwrap();
    session.select_language(&lang("de")).unwrap();
    session.restore(&marked).unwrap();
    assert_eq!(session.language(), &lang("de"));
    scramble(&mut session);
    session.select_language(&lang("fr")).unwrap();
    session.restore(&marked).unwrap();
    assert_eq!(
        session.language(),
        &lang("en"),
        "French is gone in the restored state"
    );
}

#[test]
fn restoring_a_state_that_does_not_exist_changes_nothing() {
    let env = env();
    let mut session = env.open_sample();
    let before = content(session.resume());
    let error = session
        .restore(&rg_store::SnapshotId::new("nope"))
        .unwrap_err();
    assert!(matches!(error, SessionError::Store(_)));
    assert_eq!(content(session.resume()), before);
    assert!(!session.can_undo());
    assert_eq!(session.history().unwrap(), vec![]);
}

fn rename(session: &mut rg_session::Session, name: &str) {
    session
        .apply(Intent::RenameResume { name: name.into() })
        .unwrap();
}

#[test]
fn ten_minutes_of_editing_keep_the_state_on_its_own_once() {
    let env = env();
    let mut session = env.open_sample();
    rename(&mut session, "First");
    let started = env.now();
    env.advance_ms(9 * 60 * 1000);
    rename(&mut session, "Second");
    assert_eq!(session.keep_state_if_due(env.now()).unwrap(), None);
    env.advance_ms(60 * 1000);
    let kept = session.keep_state_if_due(env.now()).unwrap();
    assert!(kept.is_some(), "ten minutes after {started}");
    let states = session.history().unwrap();
    assert_eq!(states.len(), 1);
    assert_eq!(states[0].reason, SnapshotReason::Autosaved);
    assert_eq!(
        session.keep_state_if_due(env.now()).unwrap(),
        None,
        "nothing changed since"
    );
    rename(&mut session, "Third");
    env.advance_ms(rg_session::AUTOSAVED_EVERY_MS - 1);
    assert_eq!(session.keep_state_if_due(env.now()).unwrap(), None);
}

#[test]
fn closing_keeps_the_state_only_when_it_changed_since_the_state_kept_last() {
    let env = env();
    let mut session = env.open_sample();
    assert_eq!(session.keep_state_on_close().unwrap(), None, "unchanged");

    rename(&mut session, "Marked");
    session.mark_state().unwrap();
    assert_eq!(
        session.keep_state_on_close().unwrap(),
        None,
        "⌘S kept it already"
    );

    session
        .apply(Intent::AddLanguage { lang: lang("fr") })
        .unwrap();
    session.undo().unwrap();
    assert_eq!(
        session.keep_state_on_close().unwrap(),
        None,
        "undo brought the kept state back"
    );

    env.advance_ms(1000);
    rename(&mut session, "Changed");
    assert!(session.keep_state_on_close().unwrap().is_some());
    let reasons: Vec<_> = session
        .history()
        .unwrap()
        .iter()
        .map(|state| state.reason)
        .collect();
    assert_eq!(reasons, [SnapshotReason::Autosaved, SnapshotReason::Marked]);
}
