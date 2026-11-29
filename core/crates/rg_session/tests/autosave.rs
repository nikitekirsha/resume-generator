//! Autosave timing, the save status and conflicts.

mod common;

use std::fs;

use common::{Env, content, env, job};
use pretty_assertions::assert_eq;
use rg_model::{FieldKind, FieldRef, NodeId};
use rg_session::{
    DateField, DiskCheck, Flush, Intent, SaveStatus, Session, SessionError, TextTarget,
};

fn edit(session: &mut Session, text: &str) {
    let bullet = job(session.resume(), "Clinic Labs").bullets[0].id.clone();
    session
        .apply(Intent::SetText {
            field: FieldRef::new(bullet, FieldKind::Bullet),
            value: text.to_owned(),
            target: TextTarget::Shared,
        })
        .unwrap();
}

fn on_disk(env: &Env, id: &NodeId) -> rg_model::Resume {
    env.workspace.open_session(id).unwrap().resume().clone()
}

fn bullet_text(resume: &rg_model::Resume) -> String {
    job(resume, "Clinic Labs").bullets[0]
        .text
        .get(&"en".parse().unwrap())
        .unwrap()
        .to_owned()
}

#[test]
fn a_clean_session_has_nothing_to_save() {
    let env = env();
    let mut session = env.open_sample();
    assert_eq!(session.flush_if_due(env.advance_ms(60_000)), Flush::NotDue);
    assert_eq!(session.save_now(env.now()), Flush::NotDue);
    assert_eq!(session.save_status(env.now()), SaveStatus::Saved);
}

#[test]
fn a_change_is_saved_300_ms_after_it_and_not_before() {
    let env = env();
    let mut session = env.open_sample();
    let id = session.resume().id.clone();
    edit(&mut session, "Written while the test ran");
    assert_eq!(session.flush_if_due(env.advance_ms(299)), Flush::NotDue);
    assert_ne!(
        bullet_text(&on_disk(&env, &id)),
        "Written while the test ran"
    );
    assert_eq!(session.flush_if_due(env.advance_ms(1)), Flush::Saved);
    assert_eq!(
        bullet_text(&on_disk(&env, &id)),
        "Written while the test ran"
    );
    assert_eq!(session.save_status(env.now()), SaveStatus::Saved);
    assert_eq!(session.flush_if_due(env.advance_ms(5_000)), Flush::NotDue);
}

#[test]
fn typing_without_a_pause_is_saved_within_a_second_of_the_first_change() {
    let env = env();
    let mut session = env.open_sample();
    let id = session.resume().id.clone();
    let mut saved_at = None;
    for step in 0..15 {
        edit(&mut session, &format!("typing {step}"));
        if session.flush_if_due(env.now()) == Flush::Saved {
            saved_at = Some(step * 100);
            break;
        }
        env.advance_ms(100);
    }
    assert_eq!(saved_at, Some(1000), "the first change was at 0 ms");
    assert_eq!(bullet_text(&on_disk(&env, &id)), "typing 10");
}

#[test]
fn a_save_stamps_modified_with_the_clock() {
    let env = env();
    let mut session = env.open_sample();
    env.advance_ms(5_000);
    edit(&mut session, "x");
    session.save_now(env.advance_ms(10));
    assert_eq!(session.resume().modified, env.now());
}

#[test]
fn saving_is_shown_only_when_a_save_has_run_for_400_ms() {
    let env = env();
    let mut session = env.open_sample();
    edit(&mut session, "slow disk");
    let begun = env.advance_ms(300);
    let job = session.begin_save(begun, false).expect("the save is due");
    assert!(
        session.begin_save(begun, true).is_none(),
        "one save at a time"
    );
    assert_eq!(session.save_status(env.advance_ms(399)), SaveStatus::Saved);
    assert_eq!(session.save_status(env.advance_ms(1)), SaveStatus::Saving);
    let report = job.run();
    assert_eq!(session.finish_save(report, env.now()), Flush::Saved);
    assert_eq!(session.save_status(env.now()), SaveStatus::Saved);
}

#[test]
fn a_change_made_while_a_save_runs_is_saved_by_the_next_one() {
    let env = env();
    let mut session = env.open_sample();
    let id = session.resume().id.clone();
    edit(&mut session, "first");
    let job = session.begin_save(env.advance_ms(300), false).unwrap();
    env.advance_ms(50);
    edit(&mut session, "second");
    assert_eq!(session.finish_save(job.run(), env.now()), Flush::Saved);
    assert_eq!(bullet_text(&on_disk(&env, &id)), "first");
    assert_eq!(session.flush_if_due(env.advance_ms(300)), Flush::Saved);
    assert_eq!(bullet_text(&on_disk(&env, &id)), "second");
}

#[cfg(unix)]
mod read_only_folder {
    use std::os::unix::fs::PermissionsExt;

    use super::{Env, Flush, SaveStatus, bullet_text, edit, env, fs, on_disk};
    use pretty_assertions::assert_eq;

    fn set_mode(env: &Env, mode: u32) {
        fs::set_permissions(env.dir.path(), fs::Permissions::from_mode(mode)).unwrap();
    }

    fn folder_is_writable_anyway(env: &Env) -> bool {
        let probe = env.dir.path().join("probe");
        let writable = fs::write(&probe, "x").is_ok();
        let _ = fs::remove_file(probe);
        writable
    }

    #[test]
    fn a_folder_that_cannot_be_written_shows_could_not_save_and_retry_recovers() {
        let env = env();
        let mut session = env.open_sample();
        let id = session.resume().id.clone();
        edit(&mut session, "kept on the page");
        set_mode(&env, 0o555);
        if folder_is_writable_anyway(&env) {
            set_mode(&env, 0o755);
            return; // running as root: the folder cannot be made read-only
        }
        let outcome = session.flush_if_due(env.advance_ms(300));
        assert_eq!(outcome, Flush::CouldNotSave);
        let SaveStatus::CouldNotSave { reason } = session.save_status(env.now()) else {
            panic!("{:?}", session.save_status(env.now()));
        };
        assert_ne!(reason, "");
        assert_eq!(bullet_text(session.resume()), "kept on the page");
        assert_eq!(
            session.flush_if_due(env.advance_ms(60_000)),
            Flush::NotDue,
            "no retry loop"
        );

        set_mode(&env, 0o755);
        assert_eq!(session.save_now(env.advance_ms(1)), Flush::Saved);
        assert_eq!(session.save_status(env.now()), SaveStatus::Saved);
        assert_eq!(bullet_text(&on_disk(&env, &id)), "kept on the page");
    }

    #[test]
    fn a_new_change_after_a_failure_tries_again_on_its_own() {
        let env = env();
        let mut session = env.open_sample();
        edit(&mut session, "one");
        set_mode(&env, 0o555);
        if folder_is_writable_anyway(&env) {
            set_mode(&env, 0o755);
            return;
        }
        assert_eq!(
            session.flush_if_due(env.advance_ms(300)),
            Flush::CouldNotSave
        );
        set_mode(&env, 0o755);
        edit(&mut session, "two");
        assert_eq!(session.flush_if_due(env.advance_ms(300)), Flush::Saved);
        assert_eq!(session.save_status(env.now()), SaveStatus::Saved);
    }
}

/// Two windows on one resume: `a` and `b`, with `b` having saved an edit.
fn two_windows(env: &Env) -> (Session, Session, NodeId) {
    let mut a = env.open_sample();
    let id = a.resume().id.clone();
    let mut b = env.workspace.open_session(&id).unwrap();
    edit(&mut b, "typed in the other window");
    assert_eq!(b.save_now(env.advance_ms(1000)), Flush::Saved);
    // The first window changes something else.
    env.advance_ms(1000);
    let version = a.version().clone();
    a.apply(Intent::RenameVersion {
        version,
        name: "Renamed here".into(),
    })
    .unwrap();
    (a, b, id)
}

#[test]
fn saving_over_a_file_changed_elsewhere_reports_changed_in_another_window() {
    let env = env();
    let (mut a, _b, _id) = two_windows(&env);
    assert_eq!(a.flush_if_due(env.advance_ms(300)), Flush::ChangedElsewhere);
    let SaveStatus::ChangedElsewhere { disk } = a.save_status(env.now()) else {
        panic!("{:?}", a.save_status(env.now()));
    };
    assert_eq!((disk.disk_changes, disk.my_changes), (1, 1));
    assert!(disk.modified > disk.mine_modified);
    assert_eq!(
        a.flush_if_due(env.advance_ms(60_000)),
        Flush::NotDue,
        "saving waits for the choice"
    );
    assert_eq!(a.save_now(env.now()), Flush::NotDue);
}

#[test]
fn keeping_this_copy_overwrites_the_file_and_keeps_the_other_copy_in_the_history() {
    let env = env();
    let (mut a, _b, id) = two_windows(&env);
    a.flush_if_due(env.advance_ms(300));
    a.resolve_keep_mine().unwrap();
    assert_eq!(a.save_status(env.now()), SaveStatus::Saved);
    let disk = on_disk(&env, &id);
    assert_eq!(disk.versions[0].name, "Renamed here");
    assert_ne!(bullet_text(&disk), "typed in the other window");
    let states = a.history().unwrap();
    assert_eq!(states.len(), 1);
    assert_eq!(states[0].reason, rg_store::SnapshotReason::ChangedElsewhere);
    let kept = env.workspace.saved_states(&id).unwrap().remove(0);
    assert_eq!(kept.id, states[0].id);
    assert_eq!(a.flush_if_due(env.advance_ms(5_000)), Flush::NotDue);
}

#[test]
fn taking_the_other_copy_replaces_this_one_clears_undo_and_keeps_this_copy_in_the_history() {
    let env = env();
    let (mut a, b, id) = two_windows(&env);
    a.flush_if_due(env.advance_ms(300));
    let change = a.resolve_take_disk().unwrap();
    assert!(change.document_changed && change.layout_invalidated);
    assert_eq!(a.save_status(env.now()), SaveStatus::Saved);
    assert_eq!(content(a.resume()), content(b.resume()));
    assert_eq!(bullet_text(a.resume()), "typed in the other window");
    assert!(!a.can_undo());
    assert_eq!(a.history().unwrap().len(), 1);
    assert_eq!(on_disk(&env, &id).versions[0].name, "Senior");
    // The window works normally afterwards.
    edit(&mut a, "after the choice");
    assert_eq!(a.flush_if_due(env.advance_ms(300)), Flush::Saved);
}

#[test]
fn resolving_without_a_conflict_is_an_error() {
    let env = env();
    let mut session = env.open_sample();
    assert!(matches!(
        session.resolve_keep_mine(),
        Err(SessionError::NotApplicable(_))
    ));
    assert!(matches!(
        session.resolve_take_disk(),
        Err(SessionError::NotApplicable(_))
    ));
}

#[test]
fn the_file_watcher_reloads_a_clean_session_and_raises_a_conflict_for_a_dirty_one() {
    let env = env();
    let mut a = env.open_sample();
    let id = a.resume().id.clone();
    assert_eq!(a.check_disk().unwrap(), DiskCheck::Unchanged);

    let mut b = env.workspace.open_session(&id).unwrap();
    edit(&mut b, "from the other window");
    b.save_now(env.advance_ms(1000));
    assert_eq!(a.check_disk().unwrap(), DiskCheck::Reloaded);
    assert_eq!(bullet_text(a.resume()), "from the other window");
    assert!(!a.can_undo());
    assert_eq!(a.check_disk().unwrap(), DiskCheck::Unchanged);

    edit(&mut b, "second edit elsewhere");
    b.save_now(env.advance_ms(1000));
    edit(&mut a, "unsaved here");
    assert_eq!(a.check_disk().unwrap(), DiskCheck::Conflict);
    assert!(matches!(
        a.save_status(env.now()),
        SaveStatus::ChangedElsewhere { .. }
    ));
}

#[test]
fn a_date_that_cannot_be_stored_keeps_the_status_unsaved_until_it_is_fixed() {
    let env = env();
    let mut session = env.open_sample();
    let id = session.resume().id.clone();
    let entry = job(session.resume(), "Clinic Labs").id.clone();
    let date = |session: &mut Session, text: &str| {
        session
            .apply(Intent::SetDate {
                entry: entry.clone(),
                field: DateField::Start,
                text: text.to_owned(),
            })
            .unwrap();
    };
    date(&mut session, "mar 2x");
    assert_eq!(session.save_status(env.now()), SaveStatus::Unsaved);
    // Other edits still reach the disk meanwhile; the draft does not.
    edit(&mut session, "saved despite the draft");
    assert_eq!(session.flush_if_due(env.advance_ms(300)), Flush::Saved);
    assert_eq!(session.save_status(env.now()), SaveStatus::Unsaved);
    assert_eq!(bullet_text(&on_disk(&env, &id)), "saved despite the draft");
    date(&mut session, "mar 2019");
    assert_eq!(session.save_status(env.now()), SaveStatus::Saved);
    assert_eq!(session.drafts(), []);
    assert_eq!(session.flush_if_due(env.advance_ms(300)), Flush::Saved);
    assert!(
        job(&on_disk(&env, &id), "Clinic Labs")
            .dates
            .start
            .is_some()
    );
}

#[test]
fn a_draft_for_a_node_that_undo_removed_is_dropped() {
    let env = env();
    let mut session = env.open_sample();
    let section = common::section_id(session.resume(), rg_model::SectionKind::Experience);
    let change = session
        .apply(Intent::Insert {
            content: rg_session::NewContent::Entry { section },
            index: None,
        })
        .unwrap();
    session
        .apply(Intent::SetDate {
            entry: change.created[0].clone(),
            field: DateField::End,
            text: "never".into(),
        })
        .unwrap();
    assert_eq!(session.drafts().len(), 1);
    session.undo().unwrap();
    session.undo().unwrap();
    assert_eq!(session.drafts(), []);
    assert_eq!(session.save_status(env.now()), SaveStatus::Saved);
}

#[test]
fn undo_and_redo_are_saved_like_any_change() {
    let env = env();
    let mut session = env.open_sample();
    let id = session.resume().id.clone();
    edit(&mut session, "edited");
    session.save_now(env.advance_ms(300));
    session.undo().unwrap();
    assert_eq!(session.flush_if_due(env.advance_ms(300)), Flush::Saved);
    assert_ne!(bullet_text(&on_disk(&env, &id)), "edited");
    session.redo().unwrap();
    assert_eq!(session.flush_if_due(env.advance_ms(300)), Flush::Saved);
    assert_eq!(bullet_text(&on_disk(&env, &id)), "edited");
}
