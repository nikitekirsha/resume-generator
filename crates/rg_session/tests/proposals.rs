//! Proposals of agents: planning, review, preview on the page and applying.

mod common;

use std::sync::{Arc, Mutex};

use common::{Env, env, job, lang, section_id, version_id};
use pretty_assertions::assert_eq;
use rg_model::{NodeId, SectionKind};
use rg_session::{
    AgentMode, BulletGlyph, ChangeAction, ChangeKind, Decision, DesignPatch, EntryFields,
    HeadingChoice, Intent, Mark, Placement, ProposalEvent, ProposalRequest, ProposalStatus,
    ProposedChange, SessionError, Submission, ThemeCustomization,
};
use serde_json::{Value, json};

const AGENT: &str = "Test Agent";

fn change(title: &str, action: ChangeAction) -> ProposedChange {
    ProposedChange {
        title: title.to_owned(),
        reason: format!("{title}, because it reads better."),
        language: None,
        reference: None,
        action,
    }
}

/// A `set_design` change with the settings of `fields`.
fn design(fields: Value) -> ChangeAction {
    let mut fields = fields;
    fields["kind"] = json!("set_design");
    serde_json::from_value(fields).unwrap()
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
        dry_run: false,
        append: false,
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
            version: None,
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
            replaced: None,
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
    assert_eq!(
        shown.details,
        [
            format!("Now: {before}"),
            "Proposed: Cut cost by 85%".to_owned()
        ]
    );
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
        .proposal_page(&sample.resume, &sample.senior, None)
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
                    version: None,
                },
            )],
        ))
        .unwrap();
    let page = env
        .workspace
        .proposal_page(&sample.resume, &sample.senior, None)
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
                        version: None,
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
    assert_eq!(session.undo_label(), Some("Test Agent: 2 of 3 changes"));
    let states = session.history().unwrap();
    assert_eq!(states.len(), 1);
    assert_eq!(
        states[0].detail.as_deref(),
        Some("Test Agent: 2 of 3 changes")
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
    assert_eq!(states[0].detail.as_deref(), Some("Test Agent: 2 changes"));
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
        .proposal_page(&sample.resume, &sample.senior, None)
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
    let Submission::Pending { id: first, .. } = env
        .workspace
        .submit_proposal(request(&sample, vec![set_bullet(&sample, "First")]))
        .unwrap()
    else {
        panic!("expected it to wait");
    };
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
    let Submission::Pending {
        id: second,
        changes: 2,
        replaced: Some(replaced),
        ..
    } = second
    else {
        panic!("expected it to wait in place of the first");
    };
    assert_eq!(replaced, first);
    let pending = env.workspace.pending_proposals();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].changes, 2);
    assert_eq!(
        env.workspace.proposal_status(AGENT, first),
        Some(ProposalStatus::Replaced { by: second })
    );
}

#[test]
fn a_proposal_of_another_agent_is_refused_while_one_waits_with_whose_waits_and_to_ask_the_person() {
    let env = env();
    let sample = sample(&env);
    let mut first = request(&sample, vec![set_bullet(&sample, "First")]);
    first.agent = "claude-code".to_owned();
    env.workspace.submit_proposal(first).unwrap();
    let mut other = request(&sample, vec![set_bullet(&sample, "Second")]);
    other.agent = "Other Agent".to_owned();
    let refused = env.workspace.submit_proposal(other).unwrap_err();
    assert!(
        matches!(&refused, SessionError::ProposalWaiting(agent) if agent == "Claude Code"),
        "{refused:?}"
    );
    let text = refused.to_string();
    assert!(
        text.contains("a proposal from Claude Code is waiting") && text.contains("ask the person"),
        "{text}"
    );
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
    let Submission::Applied { applied, .. } = submission else {
        panic!("expected it to be applied");
    };
    assert_eq!((applied.accepted, applied.proposed), (2, 2));
    assert_eq!(text_of(&env, &sample), "Cut warehouse cost by 85%");
    assert_eq!(env.workspace.pending_proposals(), vec![]);
    let states = env.workspace.saved_states(&sample.resume).unwrap();
    assert_eq!(states.len(), 1);
    assert_eq!(states[0].detail.as_deref(), Some("Test Agent: 2 changes"));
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
            version: None,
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
    assert_eq!(text_of(&env, &sample), "On disk");
    // Open: the change is in the editor's session, saved by its autosave.
    let editor = env.workspace.open_shared_session(&sample.resume).unwrap();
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
            design(json!({
                "version": sample.senior.to_string(),
                "theme": "graphite",
                "accent": "#336699",
            })),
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
            version: None,
        },
    );
    russian_name.language = Some("ru".to_owned());
    let changes = vec![
        change(
            "Add Russian",
            ChangeAction::AddLanguage {
                tag: "ru".to_owned(),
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
                section_title: Some("Licenses".to_owned()),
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
                tag: "ru".to_owned(),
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
fn every_change_with_a_before_and_an_after_reads_in_the_words_the_page_prints() {
    let env = env();
    let sample = sample(&env);
    let name = env.workspace.resume_copy(&sample.resume).unwrap().name;
    let changes = vec![
        change(
            "Fix the dates",
            ChangeAction::SetDates {
                entry: sample.brightpath.to_string(),
                start: Some("2010".to_owned()),
                end: Some("mar 2011".to_owned()),
            },
        ),
        named(
            change(
                "Add volunteering",
                ChangeAction::AddSection {
                    section_type: "volunteering".to_owned(),
                    section_title: None,
                    position: None,
                },
            ),
            "help",
        ),
        change(
            "Drop it again",
            ChangeAction::Remove {
                node: "ref:help".to_owned(),
            },
        ),
        change(
            "Rename",
            ChangeAction::RenameResume {
                name: "Alex, Platform".to_owned(),
            },
        ),
        change(
            "Add Russian",
            ChangeAction::AddLanguage {
                tag: "ru".to_owned(),
            },
        ),
        change(
            "Russian first",
            ChangeAction::SetPrimaryLanguage {
                tag: "ru".to_owned(),
            },
        ),
    ];
    env.workspace
        .submit_proposal(request(&sample, changes))
        .unwrap();
    let review = env
        .workspace
        .proposal_review(&sample.resume)
        .unwrap()
        .unwrap();
    let details: Vec<Vec<String>> = review.changes.iter().map(|c| c.details.clone()).collect();
    assert_eq!(details[0], ["Sep 2016 – May 2018 → 2010 – Mar 2011"]);
    assert_eq!(details[1], ["Volunteering"]);
    assert_eq!(details[2], ["Volunteering"]);
    assert_eq!(details[3], [format!("{name} → Alex, Platform")]);
    assert_eq!(details[5].len(), 1);
    for line in details.iter().flatten() {
        assert!(
            !["Some(", "DateRange", "PartialDate", "{", "::"]
                .iter()
                .any(|debug| line.contains(debug)),
            "{line}"
        );
    }
}

#[test]
fn contacts_change_type_and_go_and_a_section_shows_its_items_as_bullets_as_the_editor_does() {
    let env = env();
    let sample = sample(&env);
    let before = env.workspace.resume_copy(&sample.resume).unwrap();
    let contact = |index: usize| before.contacts[index].id().to_string();
    let skills = section_id(&before, SectionKind::Skills);
    let set_contact = |title: &str, index: usize, value: &str, contact_type: Option<&str>| {
        change(
            title,
            ChangeAction::SetContact {
                contact: contact(index),
                value: value.to_owned(),
                contact_type: contact_type.map(str::to_owned),
                region: None,
            },
        )
    };
    let changes = vec![
        set_contact("Say where", 0, "Hamburg, Germany", None),
        set_contact("New address", 1, "alex@morgan.dev", None),
        set_contact("Site instead", 2, "alexmorgan.dev", Some("link")),
        change("Drop GitHub", ChangeAction::Remove { node: contact(4) }),
        change(
            "Skills as bullets",
            ChangeAction::SetSectionDisplay {
                section: skills.to_string(),
                display: "bullets".to_owned(),
            },
        ),
    ];
    env.workspace
        .submit_proposal(request(&sample, changes))
        .unwrap();
    let review = env
        .workspace
        .proposal_review(&sample.resume)
        .unwrap()
        .unwrap();
    let details: Vec<Vec<String>> = review.changes.iter().map(|c| c.details.clone()).collect();
    assert_eq!(
        details,
        [
            vec!["Berlin, Germany → Hamburg, Germany".to_owned()],
            vec!["alex.morgan@example.com → alex@morgan.dev".to_owned()],
            vec!["+49 1512 3456789 → alexmorgan.dev".to_owned()],
            vec!["github.com/amorgan".to_owned()],
            vec!["In a row → As bullets".to_owned()],
        ]
    );
    assert_eq!(review.changes[0].label, "Contact");
    assert_eq!(review.changes[4].label, "Show the items");

    env.workspace.accept_all(&sample.resume).unwrap();
    let after = env.workspace.resume_copy(&sample.resume).unwrap();
    assert!(matches!(
        &after.contacts[0],
        rg_model::Contact::Location { text, .. } if text.get(&lang("en")) == Some("Hamburg, Germany")
    ));
    assert!(matches!(
        &after.contacts[1],
        rg_model::Contact::Email { address, .. } if address == "alex@morgan.dev"
    ));
    assert!(matches!(
        &after.contacts[2],
        rg_model::Contact::Link { url, .. } if url == "alexmorgan.dev"
    ));
    assert_eq!(after.contacts.len(), before.contacts.len() - 1);
    let skills = after.sections.iter().find(|s| s.id == skills).unwrap();
    assert_eq!(skills.settings.items, rg_model::ItemsDisplay::AsBullets);
}

#[test]
fn a_new_phone_number_reads_in_the_review_as_the_page_prints_it() {
    let env = env();
    let sample = sample(&env);
    let resume = env.workspace.resume_copy(&sample.resume).unwrap();
    let typed = "+4915199887766";
    let printed = rg_model::parse_phone_input(typed, None).display;
    assert_ne!(printed, typed);
    let phone = change(
        "New number",
        ChangeAction::SetContact {
            contact: resume.contacts[2].id().to_string(),
            value: typed.to_owned(),
            contact_type: None,
            region: None,
        },
    );
    env.workspace
        .submit_proposal(request(&sample, vec![phone]))
        .unwrap();
    let review = env
        .workspace
        .proposal_review(&sample.resume)
        .unwrap()
        .unwrap();
    assert_eq!(
        review.changes[0].details,
        [format!("+49 1512 3456789 → {printed}")]
    );
}

#[test]
fn set_field_names_the_fields_a_node_has_and_text_is_a_contacts_only() {
    let env = env();
    let sample = sample(&env);
    let refused = |field: &str| {
        let action = ChangeAction::SetField {
            node: sample.bullet.to_string(),
            field: field.to_owned(),
            text: "Cut cost by 85%".to_owned(),
            own_to_version: false,
            version: None,
        };
        env.workspace
            .submit_proposal(request(&sample, vec![change("Change", action)]))
            .unwrap_err()
            .to_string()
    };
    let text = refused("text");
    assert!(
        text.contains("is a bullet and has no field \"text\"; its fields are bullet"),
        "{text}"
    );
    let title = refused("title");
    assert!(title.contains("its fields are bullet"), "{title}");

    let resume = env.workspace.resume_copy(&sample.resume).unwrap();
    let place = resume.contacts[0].id().to_string();
    let set_place = |field: &str| {
        change(
            "Say where",
            ChangeAction::SetField {
                node: place.clone(),
                field: field.to_owned(),
                text: "Hamburg, Germany".to_owned(),
                own_to_version: false,
                version: None,
            },
        )
    };
    let location = env
        .workspace
        .submit_proposal(request(&sample, vec![set_place("location")]))
        .unwrap_err()
        .to_string();
    assert!(location.contains("its fields are text"), "{location}");
    env.workspace
        .submit_proposal(request(&sample, vec![set_place("text")]))
        .unwrap();
}

#[test]
fn a_section_of_entries_has_no_item_display_and_a_contact_value_must_fit_its_type() {
    let env = env();
    let sample = sample(&env);
    let resume = env.workspace.resume_copy(&sample.resume).unwrap();
    let refused = |action: ChangeAction| {
        env.workspace
            .submit_proposal(request(&sample, vec![change("Change", action)]))
            .unwrap_err()
            .to_string()
    };
    let entries = refused(ChangeAction::SetSectionDisplay {
        section: sample.experience.to_string(),
        display: "bullets".to_owned(),
    });
    assert!(entries.contains("only a section of skills"), "{entries}");
    let email = refused(ChangeAction::SetContact {
        contact: resume.contacts[1].id().to_string(),
        value: "not an address".to_owned(),
        contact_type: None,
        region: None,
    });
    assert!(email.contains("not an email address"), "{email}");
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
fn a_design_change_sets_every_setting_and_customizes_the_theme_as_the_panel_does() {
    let env = env();
    let sample = sample(&env);
    let copy = env.workspace.duplicate(&sample.resume).unwrap();
    set_mode(&env, AgentMode::ApplyAutomatically);
    let all = design(json!({
        "theme": "compact",
        "accent": "teal",
        "paper": "letter",
        "density": "compact",
        "font": "inter",
        "fit_to_one_page": true,
        "heading": "chip",
        "bullet": "dash",
        "section_gap": 8.0,
        "line_height": 1.3,
    }));
    env.workspace
        .submit_proposal(request(&sample, vec![change("Fit on a page", all)]))
        .unwrap();
    let resume = env.workspace.resume_copy(&sample.resume).unwrap();
    let design = &resume.version(&sample.senior).unwrap().design;
    assert_eq!(
        (
            &design.accent,
            design.page,
            design.density,
            &design.font,
            design.fit_to_one_page,
        ),
        (
            &rg_model::Accent::Named(rg_model::AccentName::Teal),
            rg_model::PageSize::UsLetter,
            rg_model::Density::Compact,
            &rg_model::FontChoice::Family("Inter".to_owned()),
            true,
        )
    );

    let mut panel = env.workspace.open_session(&copy).unwrap();
    panel
        .apply(Intent::SetDesign(DesignPatch {
            theme: Some(rg_model::ThemeRef::Builtin("compact".to_owned())),
            ..DesignPatch::default()
        }))
        .unwrap();
    panel
        .apply(Intent::CustomizeTheme(ThemeCustomization {
            heading: Some(HeadingChoice::Chip),
            bullet: Some(BulletGlyph::Dash),
            section_gap: Some(8.0),
            line_height: Some(1.3),
            ..ThemeCustomization::default()
        }))
        .unwrap();
    assert_eq!(design.theme, panel.design().theme);
}

#[test]
fn the_review_reads_a_design_change_setting_by_setting() {
    let env = env();
    let sample = sample(&env);
    let resume = env.workspace.resume_copy(&sample.resume).unwrap();
    let theme = match &resume.version(&sample.senior).unwrap().design.theme {
        rg_model::ThemeRef::Builtin(id) => id.clone(),
        rg_model::ThemeRef::Custom(_) => panic!("the sample uses built-in themes"),
    };
    let compact = design(json!({ "theme": theme, "density": "compact", "paper": "letter" }));
    env.workspace
        .submit_proposal(request(&sample, vec![change("Tighter", compact)]))
        .unwrap();
    let review = env
        .workspace
        .proposal_review(&sample.resume)
        .unwrap()
        .unwrap();
    let shown = &review.changes[0];
    assert_eq!(shown.kind, ChangeKind::SetDesign);
    assert_eq!(
        shown.details,
        ["Paper size: A4 → US Letter", "Density: Regular → Compact"],
        "the theme it already has is left out"
    );

    let gap = design(json!({ "section_gap": 8 }));
    env.workspace
        .submit_proposal(request(&sample, vec![change("Closer sections", gap)]))
        .unwrap();
    let review = env
        .workspace
        .proposal_review(&sample.resume)
        .unwrap()
        .unwrap();
    assert_eq!(review.changes[0].details, ["Section gap: 12 pt → 8 pt"]);
    let unchanged = env.workspace.resume_copy(&sample.resume).unwrap();
    assert_eq!(
        unchanged.version(&sample.senior).unwrap().design,
        resume.version(&sample.senior).unwrap().design
    );
}

#[test]
fn a_design_change_names_the_allowed_values_of_a_setting_it_cannot_read() {
    let env = env();
    let sample = sample(&env);
    let refused = |fields: Value| {
        env.workspace
            .submit_proposal(request(&sample, vec![change("Design", design(fields))]))
            .unwrap_err()
            .to_string()
    };
    let paper = refused(json!({ "paper": "b5" }));
    assert!(
        paper.contains("set_design") && paper.contains("a4, letter"),
        "{paper}"
    );
    assert!(refused(json!({ "density": "tiny" })).contains("regular, compact"));
    assert!(refused(json!({ "heading": "box" })).contains("rule, caps, standard, chip"));
    assert!(refused(json!({ "contacts": "grid" })).contains("row, lines, columns"));
    assert!(refused(json!({ "entries": "boxes" })).contains("plain, timeline, cards"));
    assert!(refused(json!({ "text_size": 20 })).contains("7 to 12"));
    assert!(refused(json!({ "bullet": "star" })).contains("dot, dash"));
    assert!(refused(json!({ "font": "Comic Sans" })).contains("PT Serif"));
    assert!(refused(json!({ "line_height": 3.0 })).contains("1 to 2"));
    assert!(refused(json!({ "section_gap": -1 })).contains("0 to 40"));
    assert!(refused(json!({})).contains("at least one setting"));
    assert!(
        refused(json!({ "section": sample.experience.to_string(), "paper": "letter" }))
            .contains("with a section")
    );
    assert!(refused(json!({ "paper": "a4" })).contains("would not change"));
}

#[test]
fn an_unknown_theme_and_a_bad_date_are_refused_with_a_reason() {
    let env = env();
    let sample = sample(&env);
    let theme = change(
        "Theme",
        design(json!({ "version": sample.senior.to_string(), "theme": "neon" })),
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

fn named(mut change: ProposedChange, reference: &str) -> ProposedChange {
    change.reference = Some(reference.to_owned());
    change
}

#[test]
fn later_changes_address_nodes_earlier_ones_created_by_their_ref() {
    let env = env();
    let sample = sample(&env);
    set_mode(&env, AgentMode::ApplyAutomatically);
    let changes = vec![
        named(
            change(
                "Add volunteering",
                ChangeAction::AddSection {
                    section_type: "volunteering".to_owned(),
                    section_title: None,
                    position: None,
                },
            ),
            "help",
        ),
        named(
            change(
                "Add the food bank",
                ChangeAction::AddEntry {
                    section: "ref:help".to_owned(),
                    position: None,
                    fields: EntryFields {
                        organization: Some("Harbor Food Bank".to_owned()),
                        ..EntryFields::default()
                    },
                    bullets: Vec::new(),
                },
            ),
            "bank",
        ),
        change(
            "Say what it was",
            ChangeAction::AddBullet {
                entry: "ref:bank".to_owned(),
                position: None,
                text: "Delivered groceries every Saturday".to_owned(),
            },
        ),
        named(
            change(
                "A version for charities",
                ChangeAction::CreateVersion {
                    name: "Charities".to_owned(),
                    from: "everything".to_owned(),
                    job_post: None,
                },
            ),
            "charities",
        ),
        change(
            "Warmer theme",
            design(json!({ "version": "ref:charities", "theme": "classic" })),
        ),
    ];
    let submission = env
        .workspace
        .submit_proposal(request(&sample, changes))
        .unwrap();
    let Submission::Applied { created, .. } = submission else {
        panic!("expected it to be applied");
    };
    let named: Vec<(usize, Option<&str>)> = created
        .iter()
        .map(|node| (node.change, node.reference.as_deref()))
        .collect();
    assert_eq!(
        named,
        [
            (0, Some("help")),
            (1, Some("bank")),
            (2, None),
            (3, Some("charities"))
        ]
    );
    let resume = env.workspace.resume_copy(&sample.resume).unwrap();
    let driver = job(&resume, "Harbor Food Bank");
    assert_eq!(driver.id, created[1].id);
    assert_eq!(driver.bullets[0].id, created[2].id);
    let charities = resume.version(&created[3].id).unwrap();
    assert_eq!(charities.name, "Charities");
    assert_eq!(
        charities.design.theme,
        rg_model::ThemeRef::Builtin("classic".to_owned())
    );
}

#[test]
fn a_ref_no_earlier_change_gave_or_one_given_twice_is_refused() {
    let env = env();
    let sample = sample(&env);
    let unknown = change(
        "Add a bullet",
        ChangeAction::AddBullet {
            entry: "ref:nowhere".to_owned(),
            position: None,
            text: "Text".to_owned(),
        },
    );
    let error = env
        .workspace
        .submit_proposal(request(&sample, vec![unknown]))
        .unwrap_err();
    assert!(error.to_string().contains("\"nowhere\""), "{error}");
    let twice = vec![
        named(add_bullet_to(&sample, &env, "One"), "b"),
        named(add_bullet_to(&sample, &env, "Two"), "b"),
    ];
    let error = env
        .workspace
        .submit_proposal(request(&sample, twice))
        .unwrap_err();
    assert!(
        matches!(error, SessionError::InvalidChange { index: 1, .. }),
        "{error}"
    );
    let nothing_created = vec![named(set_bullet(&sample, "Cut cost by 85%"), "edit")];
    let error = env
        .workspace
        .submit_proposal(request(&sample, nothing_created))
        .unwrap_err();
    assert!(error.to_string().contains("creates nothing"), "{error}");
}

#[test]
fn an_agent_cannot_add_a_second_section_of_a_kind_that_appears_once() {
    let env = env();
    let sample = sample(&env);
    let second = change(
        "More projects",
        ChangeAction::AddSection {
            section_type: "projects".to_owned(),
            section_title: None,
            position: None,
        },
    );
    let error = env
        .workspace
        .submit_proposal(request(&sample, vec![second]))
        .unwrap_err();
    assert!(error.to_string().contains("only text and list"), "{error}");
    let free = change(
        "A list",
        ChangeAction::AddSection {
            section_type: "item_list".to_owned(),
            section_title: None,
            position: None,
        },
    );
    set_mode(&env, AgentMode::ApplyAutomatically);
    let submission = env
        .workspace
        .submit_proposal(request(&sample, vec![free.clone(), free]))
        .unwrap();
    assert!(matches!(submission, Submission::Applied { .. }));
}

#[test]
fn a_dry_run_checks_the_changes_keeps_nothing_and_works_in_read_only_mode() {
    let env = env();
    let sample = sample(&env);
    set_mode(&env, AgentMode::ReadOnly);
    let before = text_of(&env, &sample);
    let mut checked = request(
        &sample,
        vec![
            set_bullet(&sample, "Cut cost by 85%"),
            add_bullet_to(&sample, &env, "Extra"),
        ],
    );
    checked.dry_run = true;
    let submission = env.workspace.submit_proposal(checked.clone()).unwrap();
    let Submission::Checked { changes, created } = submission else {
        panic!("expected a check");
    };
    assert_eq!((changes, created.len()), (2, 1));
    assert_eq!(text_of(&env, &sample), before);
    assert_eq!(env.workspace.pending_proposals(), vec![]);
    checked.changes = vec![named(add_bullet_to(&sample, &env, "x"), "")];
    assert!(env.workspace.submit_proposal(checked).is_err());
}

#[test]
fn a_proposal_reads_as_waiting_then_decided_and_its_agent_can_withdraw_it() {
    let env = env();
    let sample = sample(&env);
    let submit = |text: &str| {
        let Submission::Pending { id, .. } = env
            .workspace
            .submit_proposal(request(
                &sample,
                vec![
                    set_bullet(&sample, text),
                    add_bullet_to(&sample, &env, "Extra"),
                ],
            ))
            .unwrap()
        else {
            panic!("expected it to wait");
        };
        id
    };
    let first = submit("Cut cost by 85%");
    env.workspace
        .decide_change(&sample.resume, 0, Decision::Rejected)
        .unwrap();
    let status = env.workspace.proposal_status(AGENT, first).unwrap();
    assert!(matches!(&status, ProposalStatus::Waiting { .. }));
    assert_eq!(status.decided(), (0, 1));
    assert_eq!(env.workspace.proposal_status("Another Agent", first), None);
    env.workspace
        .decide_change(&sample.resume, 1, Decision::Accepted)
        .unwrap();
    let status = env.workspace.proposal_status(AGENT, first).unwrap();
    assert!(matches!(&status, ProposalStatus::Decided { .. }));
    assert_eq!(status.decided(), (1, 1));

    let second = submit("Cut cost by 90%");
    let events = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&events);
    env.workspace.subscribe_proposals(Arc::new(move |event| {
        seen.lock().unwrap().push(event.clone());
    }));
    assert!(matches!(
        env.workspace.withdraw_proposal("Another Agent", second),
        Err(SessionError::NoProposal)
    ));
    env.workspace.withdraw_proposal(AGENT, second).unwrap();
    assert_eq!(env.workspace.pending_proposals(), vec![]);
    assert_eq!(
        env.workspace.proposal_status(AGENT, second),
        Some(ProposalStatus::Withdrawn)
    );
    assert!(
        events
            .lock()
            .unwrap()
            .iter()
            .any(|event| matches!(event, ProposalEvent::Withdrawn { agent, .. } if agent == AGENT))
    );
    assert!(env.workspace.withdraw_proposal(AGENT, second).is_err());
}

#[test]
fn a_link_written_in_another_language_is_its_own_and_an_empty_one_goes_back_to_the_shared() {
    let env = env();
    let sample = sample(&env);
    set_mode(&env, AgentMode::ApplyAutomatically);
    let entry = job(
        &env.workspace.resume_copy(&sample.resume).unwrap(),
        "Clinic Labs",
    )
    .id
    .clone();
    let relink = |language: Option<&str>, text: &str| {
        let mut change = change(
            "Link the work",
            ChangeAction::SetField {
                node: entry.to_string(),
                field: "link".to_owned(),
                text: text.to_owned(),
                own_to_version: false,
                version: None,
            },
        );
        change.language = language.map(str::to_owned);
        env.workspace
            .submit_proposal(request(&sample, vec![change]))
            .unwrap();
        let resume = env.workspace.resume_copy(&sample.resume).unwrap();
        let entry = job(&resume, "Clinic Labs");
        let link = |tag| entry.link_in(&lang(tag)).map(str::to_owned);
        (link("en"), link("de"))
    };
    let some = |link: &str| Some(link.to_owned());
    assert_eq!(
        relink(None, "example.com"),
        (some("example.com"), some("example.com"))
    );
    assert_eq!(
        relink(Some("de"), "example.de"),
        (some("example.com"), some("example.de"))
    );
    assert_eq!(
        relink(None, "example.org"),
        (some("example.org"), some("example.de"))
    );
    assert_eq!(
        relink(Some("de"), ""),
        (some("example.org"), some("example.org"))
    );
}

#[test]
fn an_entry_link_is_set_when_adding_the_entry_and_changed_like_a_field() {
    let env = env();
    let sample = sample(&env);
    set_mode(&env, AgentMode::ApplyAutomatically);
    let add = named(
        change(
            "Add the project",
            ChangeAction::AddEntry {
                section: sample.experience.to_string(),
                position: None,
                fields: EntryFields {
                    organization: Some("Route planner".to_owned()),
                    link: Some("github.com/alex/routes".to_owned()),
                    ..EntryFields::default()
                },
                bullets: Vec::new(),
            },
        ),
        "planner",
    );
    let relink = change(
        "Point to the demo",
        ChangeAction::SetField {
            node: "ref:planner".to_owned(),
            field: "link".to_owned(),
            text: "routes.example.com".to_owned(),
            own_to_version: false,
            version: None,
        },
    );
    env.workspace
        .submit_proposal(request(&sample, vec![add, relink]))
        .unwrap();
    let resume = env.workspace.resume_copy(&sample.resume).unwrap();
    let planner = job(&resume, "Route planner");
    assert_eq!(planner.link.as_deref(), Some("routes.example.com"));

    let unlink = change(
        "Drop the link",
        ChangeAction::SetField {
            node: planner.id.to_string(),
            field: "link".to_owned(),
            text: String::new(),
            own_to_version: false,
            version: None,
        },
    );
    env.workspace
        .submit_proposal(request(&sample, vec![unlink]))
        .unwrap();
    let resume = env.workspace.resume_copy(&sample.resume).unwrap();
    assert_eq!(job(&resume, "Route planner").link, None);

    let not_an_address = change(
        "Link it",
        ChangeAction::SetField {
            node: planner.id.to_string(),
            field: "link".to_owned(),
            text: "my project".to_owned(),
            own_to_version: false,
            version: None,
        },
    );
    let error = env
        .workspace
        .submit_proposal(request(&sample, vec![not_an_address]))
        .unwrap_err();
    assert!(error.to_string().contains("not a web address"), "{error}");
}

#[test]
fn a_field_set_to_the_text_it_has_and_a_hidden_skill_are_refused_with_what_to_do() {
    let env = env();
    let sample = sample(&env);
    let current = text_of(&env, &sample);
    let error = env
        .workspace
        .submit_proposal(request(&sample, vec![set_bullet(&sample, &current)]))
        .unwrap_err();
    assert!(error.to_string().contains("already reads"), "{error}");

    let resume = env.workspace.resume_copy(&sample.resume).unwrap();
    let skill = resume
        .sections
        .iter()
        .find_map(|section| match &section.body {
            rg_model::SectionBody::SkillGroups(groups) => groups[0].skills.first(),
            _ => None,
        })
        .unwrap()
        .id
        .clone();
    let hide = change(
        "Hide the skill",
        ChangeAction::HideInVersion {
            node: skill.to_string(),
            version: sample.senior.to_string(),
        },
    );
    let error = env
        .workspace
        .submit_proposal(request(&sample, vec![hide]))
        .unwrap_err();
    assert!(
        error.to_string().contains("hide the skill's group"),
        "{error}"
    );
}

fn create_version(name: &str) -> ProposedChange {
    change(
        "A version for the job",
        ChangeAction::CreateVersion {
            name: name.to_owned(),
            from: "everything".to_owned(),
            job_post: None,
        },
    )
}

#[test]
fn one_proposal_writes_the_shared_text_and_another_versions_own_text() {
    let env = env();
    let sample = sample(&env);
    set_mode(&env, AgentMode::ApplyAutomatically);
    let tailored = change(
        "Tailor the bullet",
        ChangeAction::SetField {
            node: sample.bullet.to_string(),
            field: "bullet".to_owned(),
            text: "Cut Acme's shipping cost by 85%".to_owned(),
            own_to_version: false,
            version: Some("ref:acme".to_owned()),
        },
    );
    let changes = vec![
        named(create_version("Acme"), "acme"),
        set_bullet(&sample, "Cut shipping cost by 85%"),
        tailored,
    ];
    env.workspace
        .submit_proposal(request(&sample, changes))
        .unwrap();
    let resume = env.workspace.resume_copy(&sample.resume).unwrap();
    let acme = version_id(&resume, "Acme");
    let shown = |version: &NodeId| {
        rg_model::resolve(&resume, version, &lang("en"))
            .texts()
            .into_iter()
            .find(|text| text.field.node == sample.bullet)
            .map(|text| text.text.clone())
            .unwrap()
    };
    assert_eq!(shown(&sample.senior), "Cut shipping cost by 85%");
    assert_eq!(shown(&acme), "Cut Acme's shipping cost by 85%");
}

#[test]
fn appended_changes_join_the_waiting_proposal_and_may_address_its_refs() {
    let env = env();
    let sample = sample(&env);
    let first = request(&sample, vec![named(create_version("Acme"), "acme")]);
    let Submission::Pending { id, .. } = env.workspace.submit_proposal(first).unwrap() else {
        panic!("expected it to wait");
    };
    let mut more = request(
        &sample,
        vec![change(
            "Tailor the bullet",
            ChangeAction::SetField {
                node: sample.bullet.to_string(),
                field: "bullet".to_owned(),
                text: "Cut Acme's shipping cost by 85%".to_owned(),
                own_to_version: true,
                version: Some("ref:acme".to_owned()),
            },
        )],
    );
    more.append = true;
    let submission = env.workspace.submit_proposal(more).unwrap();
    assert!(matches!(
        submission,
        Submission::Pending { id: same, changes: 2, replaced: None, appended: true, .. } if same == id
    ));
    let status = env.workspace.proposal_status(AGENT, id).unwrap();
    let ProposalStatus::Waiting { changes } = status else {
        panic!("expected it to wait");
    };
    let kinds: Vec<_> = changes.iter().map(|c| (c.kind, c.decision)).collect();
    assert_eq!(
        kinds,
        vec![
            (ChangeKind::CreateVersion, Decision::Pending),
            (ChangeKind::SetField, Decision::Pending)
        ]
    );
}

#[test]
fn a_waiting_proposal_tells_each_change_and_what_the_resume_would_become() {
    let env = env();
    let sample = sample(&env);
    let changes = vec![
        named(create_version("Acme"), "acme"),
        set_bullet(&sample, "Cut shipping cost by 85%"),
    ];
    let Submission::Pending { id, created, .. } = env
        .workspace
        .submit_proposal(request(&sample, changes))
        .unwrap()
    else {
        panic!("expected it to wait");
    };
    let acme = created[0].id.clone();
    assert_eq!(
        env.workspace.proposal_creating(&sample.resume, &acme),
        Some(id)
    );
    assert_eq!(
        env.workspace
            .proposal_creating(&sample.resume, &sample.senior),
        None
    );

    let (result, version, _) = env.workspace.proposal_result(AGENT, id).unwrap();
    assert_eq!(version, sample.senior);
    assert!(
        result.version(&acme).is_some(),
        "the new version is in the result"
    );
    assert!(
        env.workspace
            .resume_copy(&sample.resume)
            .unwrap()
            .version(&acme)
            .is_none(),
        "and not in the resume"
    );
    assert!(matches!(
        env.workspace.proposal_result("Another Agent", id),
        Err(SessionError::NoProposal)
    ));

    env.workspace
        .decide_change(&sample.resume, 0, Decision::Accepted)
        .unwrap();
    let ProposalStatus::Waiting { changes } = env.workspace.proposal_status(AGENT, id).unwrap()
    else {
        panic!("expected it to wait");
    };
    assert_eq!(changes[0].decision, Decision::Accepted);
    assert_eq!(changes[1].decision, Decision::Pending);
    assert_eq!(changes[1].title, "Lead with the result");
    assert_eq!(changes[1].stale, None);
}

#[test]
fn a_design_change_draws_the_page_with_the_proposed_design_only_while_it_is_looked_at() {
    let env = env();
    let sample = sample(&env);
    let compact = design(json!({ "theme": "compact", "density": "compact" }));
    env.workspace
        .submit_proposal(request(&sample, vec![change("Tighter", compact)]))
        .unwrap();

    let as_is = env
        .workspace
        .proposal_page(&sample.resume, &sample.senior, None)
        .unwrap()
        .unwrap();
    let proposed = env
        .workspace
        .proposal_page(&sample.resume, &sample.senior, Some(0))
        .unwrap()
        .unwrap();

    assert_eq!(as_is.proposed_design, None);
    assert_eq!(as_is.marks[0].place, Placement::Card);
    assert_ne!(
        as_is.document, proposed.document,
        "the proposed design changes how the page looks"
    );
    let rows = proposed
        .proposed_design
        .expect("the page shows the proposed design");
    let changed: Vec<(String, String, String)> = rows
        .iter()
        .filter_map(|row| {
            row.current
                .clone()
                .map(|current| (row.label.clone(), current, row.value.clone()))
        })
        .collect();
    assert_eq!(
        changed,
        [
            (
                "Theme".to_owned(),
                "Standard".to_owned(),
                "Compact".to_owned()
            ),
            (
                "Density".to_owned(),
                "Regular".to_owned(),
                "Compact".to_owned()
            ),
            // What the other theme brings with it.
            (
                "Name size".to_owned(),
                "19.9 pt".to_owned(),
                "16.9 pt".to_owned()
            ),
            (
                "Heading size".to_owned(),
                "11.6 pt".to_owned(),
                "10.3 pt".to_owned()
            ),
            (
                "Entry gap".to_owned(),
                "9.4 pt".to_owned(),
                "6.2 pt".to_owned()
            ),
            (
                "Text size".to_owned(),
                "9.3 pt".to_owned(),
                "8.8 pt".to_owned()
            ),
            (
                "Section gap".to_owned(),
                "12 pt".to_owned(),
                "8 pt".to_owned()
            ),
            (
                "Side margins".to_owned(),
                "42.8 pt".to_owned(),
                "33.8 pt".to_owned()
            ),
        ]
    );
    assert!(
        rows.iter().all(|row| row.label != "Contacts"),
        "a setting of Customize theme that stays is not listed"
    );
    let review = &proposed.review.changes[0];
    assert_eq!(review.label, "Design");
    assert_eq!(
        review.details,
        ["Theme: Standard → Compact", "Density: Regular → Compact"]
    );

    env.workspace
        .decide_change(&sample.resume, 0, Decision::Rejected)
        .unwrap();
    let unchanged = env.workspace.resume_copy(&sample.resume).unwrap();
    assert_eq!(
        unchanged.version(&sample.senior).unwrap().design.density,
        rg_model::Density::Regular,
        "rejecting leaves the design as it was"
    );
}

#[test]
fn a_change_for_another_version_is_reviewed_in_that_version() {
    let env = env();
    let sample = sample(&env);
    let startup = version_id(
        &env.workspace.resume_copy(&sample.resume).unwrap(),
        "Startup",
    );
    let accent = design(json!({ "version": startup.to_string(), "accent": "teal" }));
    env.workspace
        .submit_proposal(request(&sample, vec![change("Some color", accent)]))
        .unwrap();

    let senior = env
        .workspace
        .proposal_page(&sample.resume, &sample.senior, Some(0))
        .unwrap()
        .unwrap();
    let there = env
        .workspace
        .proposal_page(&sample.resume, &startup, Some(0))
        .unwrap()
        .unwrap();

    let review = &senior.review.changes[0];
    assert_eq!(
        (&review.version, review.version_name.as_str()),
        (&startup, "Startup")
    );
    assert!(review.shows_design);
    assert_eq!(senior.marks[0].place, Placement::OtherVersion);
    assert_eq!(
        senior.proposed_design, None,
        "the open version keeps its look"
    );
    assert_eq!(there.version, startup);
    assert_eq!(there.marks[0].place, Placement::Card);
    assert!(there.proposed_design.is_some());
}

#[test]
fn changes_to_the_resume_and_its_versions_read_in_words() {
    let env = env();
    let sample = sample(&env);
    let changes = vec![
        create_version("Acme"),
        change(
            "Rename",
            ChangeAction::RenameResume {
                name: "Alex Morgan, data".to_owned(),
            },
        ),
        change(
            "Speak French",
            ChangeAction::AddLanguage {
                tag: "fr".to_owned(),
            },
        ),
        change(
            "Lead in German",
            ChangeAction::SetPrimaryLanguage {
                tag: "de".to_owned(),
            },
        ),
        change(
            "Hide in Startup",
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
        .proposal_page(&sample.resume, &sample.senior, None)
        .unwrap()
        .unwrap();

    let words: Vec<(String, Vec<String>)> = page
        .review
        .changes
        .iter()
        .map(|change| (change.label.clone(), change.details.clone()))
        .collect();
    assert_eq!(
        words[0],
        ("New version".to_owned(), vec!["Acme".to_owned()])
    );
    assert_eq!(
        words[1],
        (
            "Resume name".to_owned(),
            vec!["Data engineer → Alex Morgan, data".to_owned()]
        )
    );
    assert_eq!(
        words[2],
        ("New language".to_owned(), vec!["French".to_owned()])
    );
    assert_eq!(
        words[3],
        (
            "Main language".to_owned(),
            vec!["English → German".to_owned()]
        )
    );
    assert_eq!(words[4].0, "Hidden in a version");
    assert_eq!(words[4].1[1], "Version: Startup");
    let places: Vec<Placement> = page.marks.iter().map(|mark| mark.place).collect();
    assert_eq!(
        places,
        [
            Placement::Card,
            Placement::Card,
            Placement::Card,
            Placement::Card,
            Placement::OtherVersion,
        ]
    );
}

#[test]
fn a_text_change_reads_as_the_text_now_and_the_text_proposed_on_its_block() {
    let env = env();
    let sample = sample(&env);
    let before = text_of(&env, &sample);
    env.workspace
        .submit_proposal(request(
            &sample,
            vec![set_bullet(&sample, "Cut cost by 85%")],
        ))
        .unwrap();

    let page = env
        .workspace
        .proposal_page(&sample.resume, &sample.senior, None)
        .unwrap()
        .unwrap();

    let change = &page.review.changes[0];
    assert_eq!(change.label, "Text");
    assert_eq!(
        change.details,
        [
            format!("Now: {before}"),
            "Proposed: Cut cost by 85%".to_owned()
        ]
    );
    assert_eq!(page.marks[0].place, Placement::Blocks);
}

#[test]
fn an_agent_writes_bold_words_and_links_with_marks_and_the_review_shows_them() {
    let env = env();
    let sample = sample(&env);
    set_mode(&env, AgentMode::ApplyAutomatically);
    let marked = "Cut cost by **40%**, see [the case](example.com/case)";
    env.workspace
        .submit_proposal(request(&sample, vec![set_bullet(&sample, marked)]))
        .unwrap();
    assert_eq!(text_of(&env, &sample), "Cut cost by 40%, see the case");
    let resume = env.workspace.resume_copy(&sample.resume).unwrap();
    let text = job(&resume, "Northwind Logistics").bullets[0]
        .text
        .get_raw(&lang("en"))
        .unwrap();
    assert!(text.is_bold(&(12..15)));
    assert_eq!(text.links().collect::<Vec<_>>(), ["example.com/case"]);

    set_mode(&env, AgentMode::AskFirst);
    env.workspace
        .submit_proposal(request(&sample, vec![set_bullet(&sample, "Cut **cost**")]))
        .unwrap();
    let page = env
        .workspace
        .proposal_page(&sample.resume, &sample.senior, None)
        .unwrap()
        .unwrap();
    assert_eq!(
        page.review.changes[0].details,
        [
            format!("Now: {marked}"),
            "Proposed: Cut **cost**".to_owned()
        ]
    );
}

/// A proposal that adds an entry to the experience (`ref` "job") and then a bullet to it.
fn entry_and_its_bullet(sample: &Sample) -> Vec<ProposedChange> {
    vec![
        named(
            change(
                "Add the Acme job",
                ChangeAction::AddEntry {
                    section: sample.experience.to_string(),
                    position: None,
                    fields: EntryFields {
                        title: Some("Engineer".to_owned()),
                        organization: Some("Acme".to_owned()),
                        ..EntryFields::default()
                    },
                    bullets: Vec::new(),
                },
            ),
            "job",
        ),
        change(
            "Say what you shipped",
            ChangeAction::AddBullet {
                entry: "ref:job".to_owned(),
                position: None,
                text: "Shipped the billing service".to_owned(),
            },
        ),
    ]
}

#[test]
fn rejecting_a_change_rejects_the_accepted_changes_that_build_on_it_and_applies_nothing() {
    let env = env();
    let sample = sample(&env);
    let Submission::Pending { id, .. } = env
        .workspace
        .submit_proposal(request(&sample, entry_and_its_bullet(&sample)))
        .unwrap()
    else {
        panic!("expected it to wait");
    };
    let before = env.workspace.resume_copy(&sample.resume).unwrap();
    env.workspace
        .decide_change(&sample.resume, 1, Decision::Accepted)
        .unwrap();
    let outcome = env
        .workspace
        .decide_change(&sample.resume, 0, Decision::Rejected)
        .unwrap();
    assert_eq!(outcome.applied, None);
    assert_eq!(outcome.review, None, "every change is decided");
    let status = env.workspace.proposal_status(AGENT, id).unwrap();
    assert!(
        matches!(&status, ProposalStatus::Decided { .. }),
        "{status:?}"
    );
    assert_eq!(status.decided(), (0, 2));
    assert_eq!(env.workspace.resume_copy(&sample.resume).unwrap(), before);
}

#[test]
fn rejecting_a_change_rejects_the_waiting_changes_that_build_on_it() {
    let env = env();
    let sample = sample(&env);
    let mut changes = entry_and_its_bullet(&sample);
    changes.push(set_bullet(&sample, "Cut cost by 85%"));
    env.workspace
        .submit_proposal(request(&sample, changes))
        .unwrap();
    let outcome = env
        .workspace
        .decide_change(&sample.resume, 0, Decision::Rejected)
        .unwrap();
    let review = outcome.review.expect("the bullet text still waits");
    let decisions: Vec<Decision> = review.changes.iter().map(|c| c.decision).collect();
    assert_eq!(
        decisions,
        [Decision::Rejected, Decision::Rejected, Decision::Pending]
    );
}

#[test]
fn accepting_a_rejected_change_again_gives_the_changes_on_it_their_decisions_back() {
    use Decision::{Accepted, Pending, Rejected};
    let env = env();
    let sample = sample(&env);
    let mut changes = entry_and_its_bullet(&sample);
    changes.push(set_bullet(&sample, "Cut cost by 85%"));
    env.workspace
        .submit_proposal(request(&sample, changes))
        .unwrap();
    let decide = |index: usize, decision: Decision| {
        let outcome = env
            .workspace
            .decide_change(&sample.resume, index, decision)
            .unwrap();
        let review = outcome.review.expect("the bullet text still waits");
        review
            .changes
            .iter()
            .map(|c| c.decision)
            .collect::<Vec<_>>()
    };
    assert_eq!(decide(1, Accepted), [Pending, Accepted, Pending]);
    assert_eq!(decide(0, Rejected), [Rejected, Rejected, Pending]);
    assert_eq!(decide(0, Accepted), [Accepted, Accepted, Pending]);

    assert_eq!(decide(0, Rejected), [Rejected, Rejected, Pending]);
    assert_eq!(decide(1, Rejected), [Rejected, Rejected, Pending]);
    assert_eq!(
        decide(0, Accepted),
        [Accepted, Rejected, Pending],
        "what the person rejected stays rejected"
    );
}

#[test]
fn rejecting_an_entry_rejects_what_later_changes_add_to_it_and_they_cannot_be_accepted_alone() {
    let env = env();
    let sample = sample(&env);
    let Submission::Pending { id, .. } = env
        .workspace
        .submit_proposal(request(&sample, entry_and_its_bullet(&sample)))
        .unwrap()
    else {
        panic!("expected it to wait");
    };
    let keyword = change(
        "Name the stack",
        ChangeAction::AddItem {
            parent: "ref:job".to_owned(),
            text: "Rust".to_owned(),
            level: None,
        },
    );
    let mut appended = request(
        &sample,
        vec![keyword, set_bullet(&sample, "Cut cost by 85%")],
    );
    appended.append = true;
    env.workspace.submit_proposal(appended).unwrap();
    env.workspace
        .decide_change(&sample.resume, 2, Decision::Accepted)
        .unwrap();
    let outcome = env
        .workspace
        .decide_change(&sample.resume, 0, Decision::Rejected)
        .unwrap();
    let review = outcome.review.expect("the bullet text still waits");
    let decisions: Vec<Decision> = review.changes.iter().map(|c| c.decision).collect();
    assert_eq!(
        decisions,
        [
            Decision::Rejected,
            Decision::Rejected,
            Decision::Rejected,
            Decision::Pending
        ]
    );
    let refused = env
        .workspace
        .decide_change(&sample.resume, 2, Decision::Accepted)
        .unwrap_err();
    assert_eq!(
        refused.to_string(),
        "Depends on \"Add the Acme job\", which you rejected"
    );
    env.workspace
        .decide_change(&sample.resume, 3, Decision::Rejected)
        .unwrap();
    let Some(ProposalStatus::Decided { changes }) = env.workspace.proposal_status(AGENT, id) else {
        panic!("every change is decided");
    };
    assert!(changes.iter().all(|c| c.decision == Decision::Rejected));
}

#[test]
fn an_accepted_change_the_resume_moved_away_from_waits_again_and_the_others_stay_decided() {
    let env = env();
    let sample = sample(&env);
    let editor = env.workspace.open_shared_session(&sample.resume).unwrap();
    let remove_other = change(
        "Drop the second bullet",
        ChangeAction::Remove {
            node: sample.other_bullet.to_string(),
        },
    );
    env.workspace
        .submit_proposal(request(
            &sample,
            vec![set_bullet(&sample, "Cut cost by 85%"), remove_other],
        ))
        .unwrap();
    env.workspace
        .decide_change(&sample.resume, 0, Decision::Accepted)
        .unwrap();
    editor
        .lock()
        .unwrap()
        .apply(Intent::Remove {
            node: sample.bullet.clone(),
        })
        .unwrap();
    let failed = env
        .workspace
        .decide_change(&sample.resume, 1, Decision::Rejected)
        .unwrap_err();
    assert!(
        failed
            .to_string()
            .contains("\"Lead with the result\" no longer applies"),
        "{failed}"
    );
    let review = env
        .workspace
        .proposal_review(&sample.resume)
        .unwrap()
        .unwrap();
    assert_eq!(review.changes[0].decision, Decision::Pending);
    assert!(review.changes[0].stale.is_some());
    assert_eq!(review.changes[1].decision, Decision::Rejected, "kept");
    let outcome = env
        .workspace
        .decide_change(&sample.resume, 0, Decision::Rejected)
        .unwrap();
    assert_eq!(outcome.review, None);
}

#[test]
fn appending_keeps_the_decisions_made_on_the_waiting_proposal() {
    let env = env();
    let sample = sample(&env);
    env.workspace
        .submit_proposal(request(
            &sample,
            vec![
                set_bullet(&sample, "Cut cost by 85%"),
                add_bullet_to(&sample, &env, "Extra"),
            ],
        ))
        .unwrap();
    env.workspace
        .decide_change(&sample.resume, 0, Decision::Accepted)
        .unwrap();
    let mut more = request(&sample, vec![add_bullet_to(&sample, &env, "More")]);
    more.append = true;
    env.workspace.submit_proposal(more).unwrap();
    let review = env
        .workspace
        .proposal_review(&sample.resume)
        .unwrap()
        .unwrap();
    let decisions: Vec<Decision> = review.changes.iter().map(|c| c.decision).collect();
    assert_eq!(
        decisions,
        [Decision::Accepted, Decision::Pending, Decision::Pending]
    );
}

#[test]
fn moving_a_resume_to_the_trash_ends_its_proposal_rejected_and_tells_the_agent_why() {
    let env = env();
    let sample = sample(&env);
    let Submission::Pending { id, .. } = env
        .workspace
        .submit_proposal(request(&sample, vec![set_bullet(&sample, "Gone with it")]))
        .unwrap()
    else {
        panic!("the proposal waits");
    };
    let events = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&events);
    env.workspace.subscribe_proposals(Arc::new(move |event| {
        seen.lock().unwrap().push(event.clone());
    }));

    env.workspace.move_to_trash(&sample.resume).unwrap();

    assert_eq!(env.workspace.pending_proposals(), vec![]);
    let Some(ProposalStatus::Decided { changes }) = env.workspace.proposal_status(AGENT, id) else {
        panic!("the proposal ended");
    };
    assert_eq!(changes[0].decision, Decision::Rejected);
    assert!(changes[0].stale.as_deref().unwrap().contains("Trash"));
    assert!(events.lock().unwrap().iter().any(|event| matches!(
        event,
        ProposalEvent::Resolved {
            accepted: 0,
            rejected: 1,
            ..
        }
    )));
    let view = env
        .workspace
        .library_view(rg_session::LibraryFilter::All, "")
        .unwrap();
    assert_eq!((view.counts.trashed, view.counts.proposals), (1, 0));
}

#[test]
fn proposals_waiting_for_review_move_with_the_library() {
    let env = env();
    let sample = sample(&env);
    env.workspace
        .submit_proposal(request(&sample, vec![set_bullet(&sample, "Moved along")]))
        .unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let to = elsewhere.path().join("Moved");
    env.workspace.move_data_folder(&to).unwrap();

    let moved = env.workspace.open_moved(&to).unwrap();

    assert_eq!(moved.pending_proposals().len(), 1);
    moved.accept_all(&sample.resume).unwrap();
    let resume = moved.resume_copy(&sample.resume).unwrap();
    assert!(format!("{resume:?}").contains("Moved along"));
}
