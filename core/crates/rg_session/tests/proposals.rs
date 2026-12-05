//! Proposals of agents: planning, review, preview on the page and applying.

mod common;

use std::sync::{Arc, Mutex};

use common::{Env, env, job, lang, section_id, version_id};
use pretty_assertions::assert_eq;
use rg_model::{NodeId, SectionKind};
use rg_session::{
    AgentMode, ChangeAction, ChangeKind, Decision, EntryFields, Mark, ProposalEvent,
    ProposalRequest, ProposedChange, SessionError, Submission,
};

const AGENT: &str = "Test Agent";

fn change(title: &str, action: ChangeAction) -> ProposedChange {
    ProposedChange {
        title: title.to_owned(),
        reason: format!("{title}, because it reads better."),
        language: None,
        action,
    }
}

fn set_mode(env: &Env, mode: AgentMode) {
    let mut settings = env.workspace.settings();
    settings.agents.mode = mode;
    env.workspace.set_settings(&settings);
}

struct Sample {
    resume: NodeId,
    senior: NodeId,
    bullet: NodeId,
    other_bullet: NodeId,
    brightpath: NodeId,
    experience: NodeId,
}

fn sample(env: &Env) -> Sample {
    let session = env.open_sample();
    let resume = session.resume();
    let northwind = job(resume, "Northwind Logistics");
    Sample {
        resume: resume.id.clone(),
        senior: version_id(resume, "Senior"),
        bullet: northwind.bullets[0].id.clone(),
        other_bullet: northwind.bullets[1].id.clone(),
        brightpath: job(resume, "Brightpath").id.clone(),
        experience: section_id(resume, SectionKind::Experience),
    }
}

fn request(sample: &Sample, changes: Vec<ProposedChange>) -> ProposalRequest {
    ProposalRequest {
        agent: AGENT.to_owned(),
        resume: sample.resume.clone(),
        version: Some(sample.senior.clone()),
        language: None,
        changes,
        note: None,
    }
}

fn set_bullet(sample: &Sample, text: &str) -> ProposedChange {
    change(
        "Lead with the result",
        ChangeAction::SetField {
            node: sample.bullet.to_string(),
            field: "bullet".to_owned(),
            text: text.to_owned(),
            own_to_version: false,
        },
    )
}

fn text_of(env: &Env, sample: &Sample) -> String {
    let resume = env.workspace.resume_copy(&sample.resume).unwrap();
    resume
        .sections
        .iter()
        .filter_map(|s| match &s.body {
            rg_model::SectionBody::Entries(e) => Some(e),
            _ => None,
        })
        .flatten()
        .flat_map(|e| e.bullets.iter())
        .find(|b| b.id == sample.bullet)
        .and_then(|b| b.text.get(&lang("en")).map(str::to_owned))
        .unwrap_or_default()
}

#[test]
fn a_proposal_in_ask_first_mode_waits_and_changes_nothing() {
    let env = env();
    let sample = sample(&env);
    let before = text_of(&env, &sample);
    let submission = env
        .workspace
        .submit_proposal(request(
            &sample,
            vec![set_bullet(&sample, "Cut cost by 85%")],
        ))
        .unwrap();
    assert!(matches!(
        submission,
        Submission::Pending {
            changes: 1,
            replaced: false,
            ..
        }
    ));
    assert_eq!(text_of(&env, &sample), before);
    let review = env
        .workspace
        .proposal_review(&sample.resume)
        .unwrap()
        .unwrap();
    assert_eq!(review.agent, AGENT);
    assert_eq!(review.version_name, "Senior");
    let shown = &review.changes[0];
    assert_eq!(shown.kind, ChangeKind::SetField);
    assert_eq!(shown.title, "Lead with the result");
    assert_eq!(shown.before.as_deref(), Some(before.as_str()));
    assert_eq!(shown.after.as_deref(), Some("Cut cost by 85%"));
    assert_eq!(shown.decision, Decision::Pending);
    assert_eq!(shown.stale, None);
}

#[test]
fn the_preview_page_shows_additions_and_edits_and_keeps_removals_with_their_blocks() {
    let env = env();
    let sample = sample(&env);
    let changes = vec![
        set_bullet(&sample, "Cut warehouse cost by 85%"),
        change(
            "Drop the old job",
            ChangeAction::Remove {
                node: sample.other_bullet.to_string(),
            },
        ),
        change(
            "Hide in Senior",
            ChangeAction::HideInVersion {
                node: sample.bullet.to_string(),
                version: version_id(
                    &env.workspace.resume_copy(&sample.resume).unwrap(),
                    "Startup",
                )
                .to_string(),
            },
        ),
    ];
    env.workspace
        .submit_proposal(request(&sample, changes))
        .unwrap();
    let page = env
        .workspace
        .proposal_page(&sample.resume)
        .unwrap()
        .unwrap();
    let text = rg_export::plain_text(&page.document);
    assert!(text.contains("Cut warehouse cost by 85%"), "{text}");
    let removed = env
        .workspace
        .resume_copy(&sample.resume)
        .unwrap()
        .sections
        .iter()
        .filter_map(|s| match &s.body {
            rg_model::SectionBody::Entries(e) => Some(e),
            _ => None,
        })
        .flatten()
        .flat_map(|e| e.bullets.iter())
        .find(|b| b.id == sample.other_bullet)
        .and_then(|b| b.text.get(&lang("en")).map(str::to_owned))
        .unwrap();
    assert!(
        text.contains(&removed),
        "the removed bullet is still on the page"
    );
    let marks = &page.marks;
    assert_eq!(marks[0].mark, Mark::Changed);
    assert_ne!(marks[0].rects.len(), 0);
    assert_eq!(marks[1].mark, Mark::Removed);
    assert_ne!(marks[1].rects.len(), 0);
    assert_eq!(marks[2].mark, Mark::Other);
    assert_eq!(marks[2].rects.len(), 0);
}

#[test]
fn a_change_to_the_headline_is_marked_on_its_line_across_the_column() {
    let env = env();
    let sample = sample(&env);
    let headline = "Staff Data Engineer";
    env.workspace
        .submit_proposal(request(
            &sample,
            vec![change(
                "Name the level",
                ChangeAction::SetField {
                    node: NodeId::header().to_string(),
                    field: "headline".to_owned(),
                    text: headline.to_owned(),
                    own_to_version: false,
                },
            )],
        ))
        .unwrap();
    let page = env
        .workspace
        .proposal_page(&sample.resume)
        .unwrap()
        .unwrap();
    let mark = &page.marks[0];
    assert_eq!(mark.mark, Mark::Changed);
    assert_eq!(mark.rects.len(), 1);
    let rect = mark.rects[0].rect;
    let run = page.document.pages[0]
        .items
        .iter()
        .find_map(|item| match item {
            rg_scene::Item::Text(run) if run.text == headline => Some(run.bounds()),
            _ => None,
        })
        .unwrap();
    assert_eq!((rect.y, rect.height), (run.y, run.height));
    assert!(
        rect.x <= run.x && rect.right() > run.right(),
        "{rect:?} {run:?}"
    );
}

#[test]
fn accepting_some_and_rejecting_some_is_one_undo_step_and_one_snapshot() {
    let env = env();
    let sample = sample(&env);
    let editor = env.workspace.open_shared_session(&sample.resume).unwrap();
    let before = text_of(&env, &sample);
    env.workspace
        .submit_proposal(request(
            &sample,
            vec![
                set_bullet(&sample, "Cut warehouse cost by 85%"),
                change(
                    "Rename",
                    ChangeAction::SetField {
                        node: "header".to_owned(),
                        field: "name".to_owned(),
                        text: "Alex Morgan, PhD".to_owned(),
                        own_to_version: false,
                    },
                ),
                add_bullet_to(&sample, &env, "Mentored two engineers"),
            ],
        ))
        .unwrap();
    let first = env
        .workspace
        .decide_change(&sample.resume, 0, Decision::Accepted)
        .unwrap();
    assert_eq!(first.applied, None);
    assert!(first.review.is_some(), "still waiting for the others");
    env.workspace
        .decide_change(&sample.resume, 1, Decision::Rejected)
        .unwrap();
    let last = env
        .workspace
        .decide_change(&sample.resume, 2, Decision::Accepted)
        .unwrap();
    let applied = last.applied.expect("applied once everything is decided");
    assert_eq!((applied.accepted, applied.proposed), (2, 3));
    assert_eq!(last.review, None);
    assert_eq!(text_of(&env, &sample), "Cut warehouse cost by 85%");
    let mut session = editor.lock().unwrap();
    assert_eq!(session.undo_label(), Some("2 of 3 changes from Test Agent"));
    let states = session.history().unwrap();
    assert_eq!(states.len(), 1);
    assert_eq!(
        states[0].detail.as_deref(),
        Some("2 of 3 changes from Test Agent")
    );
    session.undo().unwrap();
    assert_eq!(session.undo_label(), None, "one undo step");
    drop(session);
    assert_eq!(text_of(&env, &sample), before);
}

fn add_bullet_to(sample: &Sample, env: &Env, text: &str) -> ProposedChange {
    let resume = env.workspace.resume_copy(&sample.resume).unwrap();
    let entry = job(&resume, "Northwind Logistics").id.clone();
    change(
        "Add a bullet",
        ChangeAction::AddBullet {
            entry: entry.to_string(),
            position: None,
            text: text.to_owned(),
        },
    )
}

#[test]
fn accept_all_applies_everything_at_once_and_names_the_count() {
    let env = env();
    let sample = sample(&env);
    env.workspace
        .submit_proposal(request(
            &sample,
            vec![
                set_bullet(&sample, "Cut warehouse cost by 85%"),
                add_bullet_to(&sample, &env, "Mentored two engineers"),
            ],
        ))
        .unwrap();
    let outcome = env.workspace.accept_all(&sample.resume).unwrap();
    assert_eq!(outcome.applied.unwrap().accepted, 2);
    let states = env.workspace.saved_states(&sample.resume).unwrap();
    assert_eq!(
        states[0].detail.as_deref(),
        Some("2 changes from Test Agent")
    );
    assert_eq!(env.workspace.proposal_review(&sample.resume).unwrap(), None);
}

#[test]
fn reject_all_applies_nothing() {
    let env = env();
    let sample = sample(&env);
    let before = text_of(&env, &sample);
    env.workspace
        .submit_proposal(request(
            &sample,
            vec![set_bullet(&sample, "Something else")],
        ))
        .unwrap();
    let outcome = env.workspace.reject_all(&sample.resume).unwrap();
    assert_eq!(outcome.applied, None);
    assert_eq!(outcome.review, None);
    assert_eq!(text_of(&env, &sample), before);
    assert_eq!(env.workspace.saved_states(&sample.resume).unwrap(), vec![]);
}

#[test]
fn a_change_the_document_moved_away_from_is_stale_and_cannot_be_accepted() {
    let env = env();
    let sample = sample(&env);
    let editor = env.workspace.open_shared_session(&sample.resume).unwrap();
    env.workspace
        .submit_proposal(request(&sample, vec![set_bullet(&sample, "New words")]))
        .unwrap();
    editor
        .lock()
        .unwrap()
        .apply(rg_session::Intent::Remove {
            node: sample.bullet.clone(),
        })
        .unwrap();
    let review = env
        .workspace
        .proposal_review(&sample.resume)
        .unwrap()
        .unwrap();
    assert!(review.changes[0].stale.is_some());
    let refused = env
        .workspace
        .decide_change(&sample.resume, 0, Decision::Accepted);
    assert!(matches!(refused, Err(SessionError::StaleChange(_))));
    let page = env
        .workspace
        .proposal_page(&sample.resume)
        .unwrap()
        .unwrap();
    assert_eq!(page.marks[0].rects.len(), 0);
    let outcome = env.workspace.accept_all(&sample.resume).unwrap();
    assert_eq!(outcome.applied, None, "the stale change is left out");
}

#[test]
fn a_newer_proposal_of_the_same_agent_replaces_the_pending_one() {
    let env = env();
    let sample = sample(&env);
    env.workspace
        .submit_proposal(request(&sample, vec![set_bullet(&sample, "First")]))
        .unwrap();
    let second = env
        .workspace
        .submit_proposal(request(
            &sample,
            vec![
                set_bullet(&sample, "Second"),
                add_bullet_to(&sample, &env, "Extra"),
            ],
        ))
        .unwrap();
    assert!(matches!(
        second,
        Submission::Pending {
            changes: 2,
            replaced: true,
            ..
        }
    ));
    let pending = env.workspace.pending_proposals();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].changes, 2);
}

#[test]
fn a_proposal_of_another_agent_is_refused_while_one_waits() {
    let env = env();
    let sample = sample(&env);
    env.workspace
        .submit_proposal(request(&sample, vec![set_bullet(&sample, "First")]))
        .unwrap();
    let mut other = request(&sample, vec![set_bullet(&sample, "Second")]);
    other.agent = "Other Agent".to_owned();
    let refused = env.workspace.submit_proposal(other).unwrap_err();
    assert!(matches!(refused, SessionError::ProposalWaiting(agent) if agent == AGENT));
}

#[test]
fn apply_automatically_accepts_at_once_as_one_undo_step_with_one_snapshot() {
    let env = env();
    let sample = sample(&env);
    set_mode(&env, AgentMode::ApplyAutomatically);
    let submission = env
        .workspace
        .submit_proposal(request(
            &sample,
            vec![
                set_bullet(&sample, "Cut warehouse cost by 85%"),
                add_bullet_to(&sample, &env, "Mentored two engineers"),
            ],
        ))
        .unwrap();
    let Submission::Applied(applied) = submission else {
        panic!("expected it to be applied");
    };
    assert_eq!((applied.accepted, applied.proposed), (2, 2));
    assert_eq!(text_of(&env, &sample), "Cut warehouse cost by 85%");
    assert_eq!(env.workspace.pending_proposals(), vec![]);
    let states = env.workspace.saved_states(&sample.resume).unwrap();
    assert_eq!(states.len(), 1);
    assert_eq!(
        states[0].detail.as_deref(),
        Some("2 changes from Test Agent")
    );
}

#[test]
fn read_only_mode_refuses_proposals() {
    let env = env();
    let sample = sample(&env);
    set_mode(&env, AgentMode::ReadOnly);
    let refused = env
        .workspace
        .submit_proposal(request(&sample, vec![set_bullet(&sample, "x")]))
        .unwrap_err();
    assert!(matches!(refused, SessionError::AgentsReadOnly));
}

#[test]
fn an_invalid_change_rejects_the_proposal_naming_its_index() {
    let env = env();
    let sample = sample(&env);
    let bad = change(
        "Broken",
        ChangeAction::SetField {
            node: "zzzzzzzzzz".to_owned(),
            field: "bullet".to_owned(),
            text: "x".to_owned(),
            own_to_version: false,
        },
    );
    let error = env
        .workspace
        .submit_proposal(request(&sample, vec![set_bullet(&sample, "ok"), bad]))
        .unwrap_err();
    assert!(
        matches!(
            error,
            SessionError::InvalidChange {
                index: 1,
                kind: "set_field",
                ..
            }
        ),
        "{error}"
    );
    assert!(error.to_string().starts_with("changes[1] (set_field):"));
    assert_eq!(env.workspace.pending_proposals(), vec![]);
}

#[test]
fn a_closed_resume_is_edited_and_saved_and_an_open_one_through_its_session() {
    let env = env();
    let sample = sample(&env);
    set_mode(&env, AgentMode::ApplyAutomatically);
    // Closed: the change is on disk afterwards.
    env.workspace
        .submit_proposal(request(&sample, vec![set_bullet(&sample, "On disk")]))
        .unwrap();
    assert!(!env.workspace.is_open(&sample.resume));
    assert_eq!(text_of(&env, &sample), "On disk");
    // Open: the change is in the editor's session, saved by its autosave.
    let editor = env.workspace.open_shared_session(&sample.resume).unwrap();
    assert!(env.workspace.is_open(&sample.resume));
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    env.workspace.subscribe_proposals(Arc::new(move |event| {
        sink.lock().unwrap().push(event.clone());
    }));
    env.workspace
        .submit_proposal(request(
            &sample,
            vec![set_bullet(&sample, "In the session")],
        ))
        .unwrap();
    assert!(editor.lock().unwrap().can_undo());
    assert_eq!(text_of(&env, &sample), "In the session");
    let revision = editor.lock().unwrap().document_revision();
    assert!(
        events
            .lock()
            .unwrap()
            .contains(&ProposalEvent::ResumeChanged {
                resume: sample.resume.clone(),
                revision,
            })
    );
    drop(editor);
    assert!(!env.workspace.is_open(&sample.resume));
}

#[test]
fn changes_cover_entries_moves_versions_and_themes() {
    let env = env();
    let sample = sample(&env);
    set_mode(&env, AgentMode::ApplyAutomatically);
    let changes = vec![
        change(
            "Add a job",
            ChangeAction::AddEntry {
                section: sample.experience.to_string(),
                position: Some(0),
                fields: EntryFields {
                    title: Some("Staff Engineer".to_owned()),
                    organization: Some("Acme".to_owned()),
                    start: Some("mar 2023".to_owned()),
                    end: Some("present".to_owned()),
                    ..EntryFields::default()
                },
                bullets: vec!["Built the thing".to_owned()],
            },
        ),
        change(
            "Move Brightpath up",
            ChangeAction::Move {
                node: sample.brightpath.to_string(),
                before: Some(
                    job(
                        &env.workspace.resume_copy(&sample.resume).unwrap(),
                        "Northwind Logistics",
                    )
                    .id
                    .to_string(),
                ),
            },
        ),
        change(
            "A version for Acme",
            ChangeAction::CreateVersion {
                name: "Acme".to_owned(),
                from: "blank".to_owned(),
                job_post: Some("We need Rust.".to_owned()),
            },
        ),
        change(
            "Calmer theme",
            ChangeAction::SetTheme {
                version: sample.senior.to_string(),
                theme: "graphite".to_owned(),
                accent: Some("#336699".to_owned()),
            },
        ),
    ];
    env.workspace
        .submit_proposal(request(&sample, changes))
        .unwrap();
    let resume = env.workspace.resume_copy(&sample.resume).unwrap();
    assert!(resume.versions.iter().any(|v| v.name == "Acme"));
    let entry = job(&resume, "Acme");
    assert_eq!(entry.bullets.len(), 1);
    assert_eq!(rg_model::validate(&resume).len(), 0);
    let theme = &resume.version(&sample.senior).unwrap().design.theme;
    assert_eq!(*theme, rg_model::ThemeRef::Builtin("graphite".to_owned()));
}

#[test]
fn changes_cover_languages_contacts_sections_dates_items_and_the_name() {
    let env = env();
    let sample = sample(&env);
    set_mode(&env, AgentMode::ApplyAutomatically);
    let before = env.workspace.resume_copy(&sample.resume).unwrap();
    let skills = section_id(&before, SectionKind::Skills);
    let mut russian_name = change(
        "Name in Russian",
        ChangeAction::SetField {
            node: "header".to_owned(),
            field: "name".to_owned(),
            text: "Алекс Морган".to_owned(),
            own_to_version: false,
        },
    );
    russian_name.language = Some("ru".to_owned());
    let changes = vec![
        change(
            "Add Russian",
            ChangeAction::AddLanguage {
                language: "ru".to_owned(),
            },
        ),
        russian_name,
        change(
            "Add LinkedIn",
            ChangeAction::AddContact {
                contact_type: "link".to_owned(),
                value: "linkedin.com/in/alex".to_owned(),
                region: None,
            },
        ),
        change(
            "Add certifications",
            ChangeAction::AddSection {
                section_type: "certifications".to_owned(),
                title: Some("Licenses".to_owned()),
                position: None,
            },
        ),
        change(
            "Fix the dates",
            ChangeAction::SetDates {
                entry: sample.brightpath.to_string(),
                start: Some("2010".to_owned()),
                end: Some("2011".to_owned()),
            },
        ),
        change(
            "Add a skill group",
            ChangeAction::AddItem {
                parent: skills.to_string(),
                text: "Cloud".to_owned(),
                level: None,
            },
        ),
        change(
            "Rename",
            ChangeAction::RenameResume {
                name: "Alex, Russian".to_owned(),
            },
        ),
        change(
            "Russian first",
            ChangeAction::SetPrimaryLanguage {
                language: "ru".to_owned(),
            },
        ),
    ];
    env.workspace
        .submit_proposal(request(&sample, changes))
        .unwrap();
    let resume = env.workspace.resume_copy(&sample.resume).unwrap();
    assert_eq!(resume.languages.primary, lang("ru"));
    assert_eq!(resume.header.name.get(&lang("ru")), Some("Алекс Морган"));
    assert_eq!(resume.contacts.len(), before.contacts.len() + 1);
    assert_eq!(resume.sections.len(), before.sections.len() + 1);
    let dates = job(&resume, "Brightpath").dates;
    assert_eq!(dates.start.map(|d| d.year), Some(2010));
    assert_eq!(resume.name, "Alex, Russian");
    assert_eq!(rg_model::validate(&resume).len(), 0);
}

#[test]
fn a_contact_that_is_not_of_its_type_and_a_text_in_a_missing_language_are_refused() {
    let env = env();
    let sample = sample(&env);
    let email = change(
        "Add email",
        ChangeAction::AddContact {
            contact_type: "email".to_owned(),
            value: "+1 555 010-99999".to_owned(),
            region: None,
        },
    );
    let error = env
        .workspace
        .submit_proposal(request(&sample, vec![email]))
        .unwrap_err();
    assert!(
        error.to_string().contains("not an email address"),
        "{error}"
    );

    let mut russian = set_bullet(&sample, "Сократил время на 85%");
    russian.language = Some("ru".to_owned());
    let error = env
        .workspace
        .submit_proposal(request(&sample, vec![russian]))
        .unwrap_err();
    assert!(error.to_string().contains("add_language"), "{error}");
}

#[test]
fn an_unknown_theme_and_a_bad_date_are_refused_with_a_reason() {
    let env = env();
    let sample = sample(&env);
    let theme = change(
        "Theme",
        ChangeAction::SetTheme {
            version: sample.senior.to_string(),
            theme: "neon".to_owned(),
            accent: None,
        },
    );
    let error = env
        .workspace
        .submit_proposal(request(&sample, vec![theme]))
        .unwrap_err();
    assert!(error.to_string().contains("standard"), "{error}");
    let entry = change(
        "Job",
        ChangeAction::AddEntry {
            section: sample.experience.to_string(),
            position: None,
            fields: EntryFields {
                start: Some("sometime".to_owned()),
                ..EntryFields::default()
            },
            bullets: Vec::new(),
        },
    );
    let error = env
        .workspace
        .submit_proposal(request(&sample, vec![entry]))
        .unwrap_err();
    assert!(
        matches!(error, SessionError::InvalidChange { index: 0, .. }),
        "{error}"
    );
}

#[test]
fn a_version_can_be_checked_exported_and_read_without_opening_it() {
    let env = env();
    let sample = sample(&env);
    let resume = env.workspace.resume_copy(&sample.resume).unwrap();
    let report = env
        .workspace
        .check_copy(&resume, &sample.senior, &lang("en"))
        .unwrap();
    assert!(report.score > 0);
    let text = env
        .workspace
        .plain_text_copy(&resume, &sample.senior, &lang("en"))
        .unwrap();
    assert!(text.contains("Alex Morgan"));
    let folder = env.dir.path().join("pdfs");
    let path = env
        .workspace
        .export_pdf_copy(&resume, &sample.senior, &lang("en"), &folder)
        .unwrap();
    assert!(std::fs::read(path).unwrap().starts_with(b"%PDF"));
    let missing =
        env.workspace
            .check_copy(&resume, &NodeId::parse("aaaaaaaaaa").unwrap(), &lang("en"));
    assert!(matches!(missing, Err(SessionError::UnknownVersion(_))));
}
