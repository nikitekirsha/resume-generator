//! Each tool, through MCP JSON-RPC over the real socket, against a temp workspace.

mod common;

use common::env;
use pretty_assertions::assert_eq;
use rg_mcp::AgentEvent;
use rg_session::AgentMode;
use serde_json::{Value, json};

fn by_name<'a>(items: &'a Value, name: &str) -> &'a Value {
    items
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["name"] == json!(name))
        .unwrap_or_else(|| panic!("no {name} in {items}"))
}

#[test]
fn the_server_lists_the_twelve_tools_with_generated_schemas() {
    let mut env = env();
    env.start();
    let mut agent = env.agent("Test Agent");
    let answer = agent.request("tools/list", json!({}));
    let tools = &answer["result"]["tools"];
    let mut names: Vec<&str> = tools
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "check_screening",
            "create_resume",
            "export_pdf",
            "get_proposal",
            "get_resume",
            "list_designs",
            "list_resumes",
            "propose_changes",
            "render_page",
            "search_vocabulary",
            "withdraw_proposal",
        ]
    );
    let schema = by_name(tools, "propose_changes")["inputSchema"].to_string();
    for word in [
        "changes",
        "title",
        "reason",
        "set_field",
        "add_entry",
        "create_version",
        "ref",
        "dry_run",
        "section_title",
        "set_design",
        "fit_to_one_page",
        "line_height",
        "contacts",
        "part_color",
        "section_reset",
        "use_shared_text",
        "hide_in_language",
        "remove_version",
        "set_job_post",
    ] {
        assert!(schema.contains(word), "{word} is in the schema: {schema}");
    }
}

#[test]
fn list_resumes_gives_ids_versions_scores_and_languages() {
    let mut env = env();
    env.start();
    let mut agent = env.agent("Test Agent");
    let (failed, result) = agent.call("list_resumes", json!({}));
    assert!(!failed);
    let resume = &result["resumes"][0];
    assert_eq!(resume["id"], json!(env.resume));
    assert_eq!(resume["name"], json!("Data engineer"));
    assert_eq!(resume["languages"], json!(["en", "de"]));
    let versions = resume["versions"].as_array().unwrap();
    assert!(versions.iter().any(|v| v["name"] == json!("Senior")));
    assert!(versions.iter().all(|v| v["score"].as_u64().unwrap() <= 100));
}

#[test]
fn get_resume_lists_nodes_with_ids_and_field_names_without_repeating_the_text() {
    let mut env = env();
    env.start();
    let mut agent = env.agent("Test Agent");
    let (_, listed) = agent.call("list_resumes", json!({}));
    let senior = by_name(&listed["resumes"][0]["versions"], "Senior")["id"].clone();
    let (failed, resume) = agent.call(
        "get_resume",
        json!({ "resume_id": env.resume, "version_id": senior }),
    );
    assert!(!failed, "{resume}");
    assert_eq!(resume["version"]["name"], json!("Senior"));
    assert_eq!(resume["header"]["name"]["text"], json!("Alex Morgan"));
    assert_eq!(resume["header"]["name"]["field"], json!("name"));
    let sections = resume["sections"].as_array().unwrap();
    let experience = sections
        .iter()
        .find(|s| s["kind"] == json!("experience"))
        .unwrap();
    let entry = &experience["content"]["entries"][0];
    assert_eq!(entry["organization"]["text"], json!("Northwind Logistics"));
    assert_eq!(entry["organization"]["field"], json!("organization"));
    assert!(entry["bullets"][0]["id"].is_string());
    assert_eq!(entry["bullets"][0]["text"]["field"], json!("bullet"));
    let brightpath = experience["content"]["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["organization"]["text"] == json!("Brightpath"))
        .unwrap();
    assert_eq!(brightpath["included"], json!(false), "Senior hides it");
    assert_eq!(
        entry["organization"],
        json!({ "field": "organization", "text": "Northwind Logistics" }),
        "a text names its field; its node is the entry"
    );
    assert_eq!(
        resume["plain_text"],
        Value::Null,
        "left out unless asked for"
    );
    assert_eq!(resume["versions"].as_array().unwrap().len(), 3);

    let (_, with_text) = agent.call(
        "get_resume",
        json!({ "resume_id": env.resume, "version_id": senior, "plain_text": true }),
    );
    assert!(
        with_text["plain_text"]
            .as_str()
            .unwrap()
            .contains("Northwind Logistics")
    );

    let (failed, one) = agent.call(
        "get_resume",
        json!({ "resume_id": env.resume, "section_id": experience["id"] }),
    );
    assert!(!failed, "{one}");
    assert_eq!(one["section"]["id"], experience["id"]);
    assert_eq!(one["sections"], Value::Null);
    assert_eq!(one["header"], Value::Null);
}

#[test]
fn a_text_contact_is_called_text_as_in_the_editor_and_its_text_is_set_by_that_name() {
    let mut env = env();
    env.start();
    let mut agent = env.agent("Test Agent");
    let (_, resume) = agent.call("get_resume", json!({ "resume_id": env.resume }));
    let place = &resume["contacts"]["items"][0];
    assert_eq!(place["kind"], json!("text"));
    assert_eq!(
        place["text"],
        json!({ "field": "text", "text": "Berlin, Germany" })
    );
    let changes = json!([
        {
            "kind": "set_field", "title": "Move", "reason": "New city.",
            "node": place["id"], "field": "text", "text": "Hamburg, Germany",
        },
        {
            "kind": "add_contact", "title": "Say so", "reason": "Open to moving.",
            "contact_type": "text", "value": "Open to relocation",
        },
    ]);
    let (failed, checked) = agent.call(
        "propose_changes",
        json!({ "resume_id": env.resume, "changes": changes, "dry_run": true }),
    );
    assert!(!failed, "{checked}");
    assert_eq!(checked["status"], json!("checked"));
}

#[test]
fn get_resume_in_german_marks_untranslated_texts() {
    let mut env = env();
    env.start();
    let mut agent = env.agent("Test Agent");
    let (failed, resume) = agent.call(
        "get_resume",
        json!({ "resume_id": env.resume, "language": "de" }),
    );
    assert!(!failed, "{resume}");
    assert_eq!(resume["language"], json!("de"));
    let (failed, error) = agent.call(
        "get_resume",
        json!({ "resume_id": env.resume, "language": "fr" }),
    );
    assert!(failed);
    assert!(
        error.as_str().unwrap().contains("no language fr"),
        "{error}"
    );
}

#[test]
fn a_bad_id_is_an_error_the_agent_can_read() {
    let mut env = env();
    env.start();
    let mut agent = env.agent("Test Agent");
    let (failed, error) = agent.call("get_resume", json!({ "resume_id": "not an id" }));
    assert!(failed);
    assert!(error.as_str().unwrap().contains("list_resumes"), "{error}");
}

#[test]
fn search_vocabulary_finds_terms_and_respects_the_limit() {
    let mut env = env();
    env.start();
    let mut agent = env.agent("Test Agent");
    let (failed, result) = agent.call("search_vocabulary", json!({ "query": "post", "limit": 3 }));
    assert!(!failed);
    let terms = result["terms"].as_array().unwrap();
    assert!(!terms.is_empty() && terms.len() <= 3);
    assert!(
        terms[0]["name"]
            .as_str()
            .unwrap()
            .to_lowercase()
            .starts_with("post")
    );
}

fn bullet_change(env: &common::Env, text: &str) -> (Value, Value) {
    let resume = env.workspace.resume_copy(&env.resume).unwrap();
    let senior = resume
        .versions
        .iter()
        .find(|v| v.name == "Senior")
        .unwrap()
        .id
        .clone();
    let entry = resume
        .sections
        .iter()
        .find_map(|s| match &s.body {
            rg_model::SectionBody::Entries(entries) => entries.first(),
            _ => None,
        })
        .unwrap();
    (
        json!(senior),
        json!({
            "kind": "set_field",
            "title": "Lead with the result",
            "reason": "Added the figure from your notes.",
            "node": entry.bullets[0].id,
            "field": "bullet",
            "text": text,
        }),
    )
}

#[test]
fn propose_changes_waits_for_review_and_changes_nothing() {
    let mut env = env();
    env.start();
    let mut agent = env.agent("Test Agent");
    let (version, change) = bullet_change(&env, "Cut warehouse cost by 85%");
    let (failed, result) = agent.call(
        "propose_changes",
        json!({ "resume_id": env.resume, "version_id": version, "changes": [change] }),
    );
    assert!(!failed, "{result}");
    assert_eq!(result["status"], json!("waiting_for_review"));
    assert!(
        result["message"]
            .as_str()
            .unwrap()
            .contains("waiting for review in the app")
    );
    let review = env.workspace.proposal_review(&env.resume).unwrap().unwrap();
    assert_eq!(review.agent, "Test Agent");
    assert_eq!(review.changes.len(), 1);
    assert!(env.events().iter().any(|e| matches!(
        e,
        AgentEvent::ProposalArrived { agent, changes: 1, .. } if agent == "Test Agent"
    )));
    let after = env.workspace.resume_copy(&env.resume).unwrap();
    assert!(!format!("{after:?}").contains("Cut warehouse cost"));
}

#[test]
fn propose_changes_applies_at_once_in_automatic_mode() {
    let mut env = env();
    env.start();
    env.set_mode(AgentMode::ApplyAutomatically);
    let mut agent = env.agent("Test Agent");
    let (version, change) = bullet_change(&env, "Cut warehouse cost by 85%");
    let (failed, result) = agent.call(
        "propose_changes",
        json!({ "resume_id": env.resume, "version_id": version, "changes": [change] }),
    );
    assert!(!failed, "{result}");
    assert_eq!(result["status"], json!("applied"));
    assert!(
        format!("{:?}", env.workspace.resume_copy(&env.resume).unwrap())
            .contains("Cut warehouse cost")
    );
    assert!(
        env.events()
            .iter()
            .any(|e| matches!(e, AgentEvent::ResumeChanged { .. }))
    );
}

#[test]
fn write_tools_refuse_in_read_only_mode_and_read_tools_still_work() {
    let mut env = env();
    env.start();
    env.set_mode(AgentMode::ReadOnly);
    let mut agent = env.agent("Test Agent");
    let (version, change) = bullet_change(&env, "x");
    let (failed, error) = agent.call(
        "propose_changes",
        json!({ "resume_id": env.resume, "version_id": version, "changes": [change] }),
    );
    assert!(failed);
    assert!(error.as_str().unwrap().contains("read-only"), "{error}");
    let (failed, error) = agent.call(
        "create_resume",
        json!({ "name": "Jane Doe", "language": "en" }),
    );
    assert!(failed);
    assert!(error.as_str().unwrap().contains("read-only"), "{error}");
    let (failed, _) = agent.call("list_resumes", json!({}));
    assert!(!failed);
}

#[test]
fn an_invalid_change_is_rejected_with_its_index_and_nothing_is_stored() {
    let mut env = env();
    env.start();
    let mut agent = env.agent("Test Agent");
    let (version, good) = bullet_change(&env, "fine");
    let bad = json!({
        "kind": "remove", "title": "Drop it", "reason": "Not needed.", "node": "zzzzzzzzzz",
    });
    let (failed, error) = agent.call(
        "propose_changes",
        json!({ "resume_id": env.resume, "version_id": version, "changes": [good, bad] }),
    );
    assert!(failed);
    assert!(
        error.as_str().unwrap().starts_with("changes[1] (remove):"),
        "{error}"
    );
    assert_eq!(env.workspace.pending_proposals(), vec![]);
}

fn good_change(env: &common::Env) -> Value {
    bullet_change(env, "fine").1
}

#[test]
fn a_change_that_cannot_be_read_names_its_index_and_field() {
    let mut env = env();
    env.start();
    let mut agent = env.agent("Test Agent");
    let (version, good) = bullet_change(&env, "fine");
    let no_node = json!({ "kind": "remove", "title": "Drop it", "reason": "Not needed." });
    let (failed, error) = agent.call(
        "propose_changes",
        json!({ "resume_id": env.resume, "version_id": version, "changes": [good, no_node] }),
    );
    assert!(failed);
    let error = error.as_str().unwrap();
    assert!(
        error.starts_with("change 1 (remove) cannot be read") && error.contains("`node`"),
        "{error}"
    );

    let bad_position = json!({
        "kind": "add_bullet", "title": "More", "reason": "Why.", "entry": "abc",
        "text": "x", "position": "first",
    });
    let (failed, error) = agent.call(
        "propose_changes",
        json!({ "resume_id": env.resume, "changes": [bad_position] }),
    );
    assert!(failed);
    let error = error.as_str().unwrap();
    assert!(
        error.starts_with("change 0 (add_bullet) cannot be read in field `position`"),
        "{error}"
    );

    let mut bad_text = good_change(&env);
    bad_text["text"] = json!(5);
    let (failed, error) = agent.call(
        "propose_changes",
        json!({ "resume_id": env.resume, "changes": [bad_text] }),
    );
    assert!(failed);
    let error = error.as_str().unwrap();
    assert!(
        error.starts_with("change 0 (set_field) cannot be read in field `text`"),
        "{error}"
    );
    assert_eq!(env.workspace.pending_proposals(), vec![]);
}

#[test]
fn a_waiting_proposal_is_scored_before_review_and_its_new_version_is_named_as_waiting() {
    let mut env = env();
    env.start();
    let mut agent = env.agent("Test Agent");
    let (_, change) = bullet_change(&env, "Cut warehouse cost by 85%");
    let version = json!({
        "kind": "create_version", "title": "For Acme", "reason": "The job post.",
        "name": "Acme", "ref": "acme",
    });
    let (failed, proposed) = agent.call(
        "propose_changes",
        json!({ "resume_id": env.resume, "changes": [version, change] }),
    );
    assert!(!failed, "{proposed}");
    let proposal = proposed["proposal_id"].clone();
    let acme = proposed["created"][0]["id"].clone();

    for tool in ["export_pdf", "check_screening", "get_resume"] {
        let (failed, error) =
            agent.call(tool, json!({ "resume_id": env.resume, "version_id": acme }));
        assert!(failed, "{tool}");
        assert!(
            error
                .as_str()
                .unwrap()
                .contains(&format!("is in proposal {proposal}, waiting for review")),
            "{tool}: {error}"
        );
    }

    let (failed, report) = agent.call(
        "check_screening",
        json!({ "resume_id": env.resume, "version_id": acme, "proposal_id": proposal }),
    );
    assert!(!failed, "{report}");
    assert_eq!(report["version"]["name"], json!("Acme"));
    assert!(report["score"].as_u64().unwrap() > 0);
    let pointed = report["hints"]
        .as_array()
        .unwrap()
        .iter()
        .chain(report["errors"].as_array().unwrap())
        .any(|finding| finding["nodes"][0]["node"].is_string());
    assert!(pointed, "findings name their nodes: {report}");

    let mut other = env.agent("Other Agent");
    let (failed, _) = other.call(
        "check_screening",
        json!({ "resume_id": env.resume, "proposal_id": proposal }),
    );
    assert!(failed, "another agent's proposal is not checked");
}

#[test]
fn appended_changes_join_the_waiting_proposal_and_each_change_reports_its_status() {
    let mut env = env();
    env.start();
    let mut agent = env.agent("Test Agent");
    let (version, change) = bullet_change(&env, "Cut warehouse cost by 85%");
    let (_, first) = agent.call(
        "propose_changes",
        json!({ "resume_id": env.resume, "version_id": version, "changes": [change] }),
    );
    let section = json!({
        "kind": "add_section", "title": "Add certifications", "reason": "They count.",
        "section_type": "certifications",
    });
    let (failed, second) = agent.call(
        "propose_changes",
        json!({ "resume_id": env.resume, "changes": [section], "append": true }),
    );
    assert!(!failed, "{second}");
    assert_eq!(second["proposal_id"], first["proposal_id"]);
    assert_eq!(second["changes"], json!(2));
    assert_eq!(second["replaced_proposal"], Value::Null);

    env.workspace
        .decide_change(&env.resume, 0, rg_session::Decision::Accepted)
        .unwrap();
    let (_, status) = agent.call(
        "get_proposal",
        json!({ "proposal_id": first["proposal_id"] }),
    );
    let statuses: Vec<&Value> = status["changes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|change| &change["status"])
        .collect();
    assert_eq!(statuses, [&json!("accepted"), &json!("pending")]);
    assert_eq!(status["changes"][1]["kind"], json!("add_section"));
}

#[test]
fn a_change_of_an_unknown_kind_is_a_tool_error_listing_the_kinds() {
    let mut env = env();
    env.start();
    let mut agent = env.agent("Test Agent");
    let answer = agent.request(
        "tools/call",
        json!({ "name": "propose_changes", "arguments": {
            "resume_id": env.resume,
            "changes": [{ "kind": "teleport", "title": "x", "reason": "y" }],
        }}),
    );
    assert_eq!(answer["result"]["isError"], json!(true), "{answer}");
    let text = answer["result"]["content"][0]["text"].as_str().unwrap();
    assert!(
        text.contains("unknown variant `teleport`") && text.contains("set_field"),
        "{text}"
    );
}

#[test]
fn check_screening_reports_the_score_and_findings() {
    let mut env = env();
    env.start();
    let mut agent = env.agent("Test Agent");
    let (failed, report) = agent.call("check_screening", json!({ "resume_id": env.resume }));
    assert!(!failed, "{report}");
    assert!(report["score"].as_u64().unwrap() > 0);
    assert_eq!(report["ready_to_export"], json!(true));
    assert!(report["hints"].is_array() && report["passed"].is_array());
}

#[test]
fn export_pdf_writes_the_file_to_the_settings_folder() {
    let mut env = env();
    env.start();
    let mut agent = env.agent("Test Agent");
    let (failed, result) = agent.call("export_pdf", json!({ "resume_id": env.resume }));
    assert!(!failed, "{result}");
    let path = std::path::PathBuf::from(result["path"].as_str().unwrap());
    assert!(path.starts_with(env.dir.path().join("pdf")));
    assert!(std::fs::read(path).unwrap().starts_with(b"%PDF"));
}

#[test]
fn export_pdf_reads_only_keeps_no_history_and_replaces_no_file() {
    let mut env = env();
    let mut settings = env.workspace.settings();
    settings.export.pdf_folder = None;
    env.workspace.set_settings(&settings);
    env.set_mode(AgentMode::ReadOnly);
    let states = env.workspace.saved_states(&env.resume).unwrap().len();
    env.start();
    let mut agent = env.agent("Test Agent");
    let path = |agent: &mut common::Client| {
        let (failed, result) = agent.call("export_pdf", json!({ "resume_id": env.resume }));
        assert!(!failed, "{result}");
        std::path::PathBuf::from(result["path"].as_str().unwrap())
    };
    let first = path(&mut agent);
    let second = path(&mut agent);
    assert_ne!(first, second, "the second PDF gets a name of its own");
    for path in [&first, &second] {
        assert!(path.starts_with(env.workspace.exports_folder()), "{path:?}");
        assert!(std::fs::read(path).unwrap().starts_with(b"%PDF"));
    }
    assert!(second.to_string_lossy().ends_with(" (2).pdf"), "{second:?}");
    assert_eq!(
        env.workspace.saved_states(&env.resume).unwrap().len(),
        states
    );
}

#[test]
fn export_pdf_is_refused_while_the_check_has_errors() {
    let mut env = env();
    let blank = env
        .workspace
        .create_blank("", &"en".parse().unwrap())
        .unwrap();
    env.start();
    let mut agent = env.agent("Test Agent");
    let (failed, error) = agent.call("export_pdf", json!({ "resume_id": blank }));
    assert!(failed);
    assert!(
        error.as_str().unwrap().contains("not ready to export"),
        "{error}"
    );
}

#[test]
fn create_resume_makes_a_blank_resume_that_propose_changes_fills() {
    let mut env = env();
    env.start();
    env.set_mode(AgentMode::ApplyAutomatically);
    let mut agent = env.agent("Test Agent");
    let (failed, result) = agent.call(
        "create_resume",
        json!({ "name": " Jane Doe ", "language": "de" }),
    );
    assert!(!failed, "{result}");
    let id = rg_model::NodeId::parse(result["resume_id"].as_str().unwrap()).unwrap();
    let resume = env.workspace.resume_copy(&id).unwrap();
    assert_eq!(resume.name, "Jane Doe");
    assert_eq!(resume.languages.primary.as_str(), "de");
    assert_eq!(resume.sections.len(), 0);
    assert!(
        env.events()
            .iter()
            .any(|e| matches!(e, AgentEvent::ResumeCreated { resume, .. } if *resume == id))
    );

    let (failed, result) = agent.call(
        "propose_changes",
        json!({
            "resume_id": id,
            "changes": [{
                "kind": "add_section",
                "title": "Add experience",
                "reason": "The resume needs one.",
                "section_type": "experience",
            }],
        }),
    );
    assert!(!failed, "{result}");
    let resume = env.workspace.resume_copy(&id).unwrap();
    assert_eq!(resume.sections.len(), 1);
}

#[test]
fn create_resume_needs_a_name_and_a_language_tag() {
    let mut env = env();
    env.start();
    let mut agent = env.agent("Test Agent");
    let (failed, error) = agent.call("create_resume", json!({ "name": " ", "language": "en" }));
    assert!(failed);
    assert!(error.as_str().unwrap().contains("name"), "{error}");
    let (failed, error) = agent.call(
        "create_resume",
        json!({ "name": "Jane Doe", "language": "not a tag" }),
    );
    assert!(failed);
    assert!(error.as_str().unwrap().contains("language tag"), "{error}");
}

#[test]
fn a_failed_call_is_logged_in_the_persons_words_and_the_agent_reads_why_in_english() {
    let mut env = env();
    env.start();
    let mut agent = env.agent("Claude Code");
    let mut settings = env.workspace.settings();
    settings.agents.mode = AgentMode::ReadOnly;
    env.workspace.set_settings(&settings);
    let (version, change) = bullet_change(&env, "Cut warehouse cost by 85%");
    let (failed, error) = agent.call(
        "propose_changes",
        json!({ "resume_id": env.resume, "version_id": version, "changes": [change] }),
    );
    assert!(failed);
    assert!(
        error
            .as_str()
            .unwrap()
            .contains("the mode in Settings is read-only"),
        "{error}"
    );
    let (failed, _) = agent.call("render_page", json!({ "resume_id": env.resume, "page": 0 }));
    assert!(failed);
    let status = env.server.as_ref().unwrap().status();
    let summaries: Vec<&str> = status.activity.iter().map(|e| e.summary.as_str()).collect();
    assert_eq!(
        summaries,
        [
            "render_page failed: the request did not fit the resume",
            "propose_changes failed: agents can only read",
        ]
    );
}

#[test]
fn calls_and_decisions_are_logged_with_the_agent_name() {
    let mut env = env();
    env.start();
    let mut agent = env.agent("Claude Code");
    agent.call("list_resumes", json!({}));
    let (version, change) = bullet_change(&env, "Cut warehouse cost by 85%");
    agent.call(
        "propose_changes",
        json!({ "resume_id": env.resume, "version_id": version, "changes": [change] }),
    );
    env.workspace.accept_all(&env.resume).unwrap();
    let status = env.server.as_ref().unwrap().status();
    let summaries: Vec<&str> = status.activity.iter().map(|e| e.summary.as_str()).collect();
    assert_eq!(
        summaries,
        [
            "Accepted 1, rejected 0",
            "Proposed 1 change",
            "list_resumes (1)"
        ]
    );
    assert!(status.activity.iter().all(|e| e.agent == "Claude Code"));
    assert_eq!(status.agents.len(), 1);
    assert_eq!(status.agents[0].name, "Claude Code");
    assert!(
        env.events()
            .iter()
            .any(|e| matches!(e, AgentEvent::AgentConnected { agent } if agent == "Claude Code"))
    );
}

#[test]
fn languages_and_a_section_heading_sent_as_json_keep_apart_from_the_change_s_own_fields() {
    let mut env = env();
    env.start();
    env.set_mode(AgentMode::ApplyAutomatically);
    let mut agent = env.agent("Test Agent");
    let (failed, result) = agent.call(
        "propose_changes",
        json!({
            "resume_id": env.resume,
            "changes": [
                { "kind": "add_language", "title": "Add Russian", "reason": "For a Moscow office.",
                  "tag": "ru" },
                { "kind": "set_field", "title": "Name in Russian", "reason": "Same person.",
                  "language": "ru", "node": "header", "field": "name", "text": "Алекс Морган" },
                { "kind": "add_section", "title": "Add volunteering", "reason": "It shows care.",
                  "section_type": "volunteering", "section_title": "Community work" },
                { "kind": "set_primary_language", "title": "Russian first",
                  "reason": "The posts are in Russian.", "tag": "ru" },
            ],
        }),
    );
    assert!(!failed, "{result}");
    let resume = env.workspace.resume_copy(&env.resume).unwrap();
    assert_eq!(resume.languages.primary.as_str(), "ru");
    let heading = resume
        .sections
        .iter()
        .find(|s| s.kind == rg_model::SectionKind::Volunteering)
        .and_then(|s| s.title.clone())
        .unwrap();
    assert_eq!(heading.get(&"en".parse().unwrap()), Some("Community work"));
}

#[test]
fn created_nodes_come_back_with_their_ids_and_a_ref_names_them_within_the_proposal() {
    let mut env = env();
    env.start();
    let mut agent = env.agent("Test Agent");
    let arguments = json!({
        "resume_id": env.resume,
        "changes": [
            { "kind": "add_section", "title": "Add certifications", "reason": "They count.",
              "section_type": "certifications", "ref": "certifications" },
            { "kind": "add_entry", "title": "Add the planner", "reason": "Real users.",
              "section": "ref:certifications", "fields": { "title": "Route planner",
              "link": "github.com/alex/routes" }, "ref": "planner" },
            { "kind": "add_bullet", "title": "Say what it did", "reason": "A number helps.",
              "entry": "ref:planner", "text": "Used by 40 drivers a day" },
        ],
    });
    let mut checked = arguments.clone();
    checked["dry_run"] = json!(true);
    let (failed, result) = agent.call("propose_changes", checked);
    assert!(!failed, "{result}");
    assert_eq!(result["status"], json!("checked"));
    assert_eq!(env.workspace.pending_proposals(), vec![]);

    let (failed, result) = agent.call("propose_changes", arguments);
    assert!(!failed, "{result}");
    let created = result["created"].as_array().unwrap();
    let refs: Vec<&Value> = created.iter().map(|node| &node["ref"]).collect();
    assert_eq!(
        refs,
        [&json!("certifications"), &json!("planner"), &Value::Null]
    );
    assert_eq!(created[1]["kind"], json!("add_entry"));
    env.workspace.accept_all(&env.resume).unwrap();
    let resume = env.workspace.resume_copy(&env.resume).unwrap();
    let section = resume
        .sections
        .iter()
        .find(|s| json!(s.id) == created[0]["id"])
        .unwrap();
    assert_eq!(section.kind, rg_model::SectionKind::Certifications);
    let rg_model::SectionBody::Entries(entries) = &section.body else {
        panic!("certifications hold entries");
    };
    assert_eq!(json!(entries[0].id), created[1]["id"]);
    assert_eq!(entries[0].link.as_deref(), Some("github.com/alex/routes"));
    assert_eq!(json!(entries[0].bullets[0].id), created[2]["id"]);
}

#[test]
fn a_resume_read_in_a_language_shows_its_own_link_beside_the_shared_one() {
    let mut env = env();
    env.start();
    let mut agent = env.agent("Test Agent");
    let entry = {
        let resume = env.workspace.resume_copy(&env.resume).unwrap();
        resume.entries().next().unwrap().id.clone()
    };
    let link = |language: &str, text: &str| {
        json!({ "kind": "set_field", "title": "Link the work", "reason": "It has a site.",
                "language": language, "node": entry, "field": "link", "text": text })
    };
    let (failed, result) = agent.call(
        "propose_changes",
        json!({ "resume_id": env.resume,
                "changes": [link("en", "example.com"), link("de", "example.de")] }),
    );
    assert!(!failed, "{result}");
    env.workspace.accept_all(&env.resume).unwrap();
    let mut read = |language: &str| {
        let (failed, result) = agent.call(
            "get_resume",
            json!({ "resume_id": env.resume, "language": language }),
        );
        assert!(!failed, "{result}");
        result["sections"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|section| section["content"]["entries"].as_array())
            .flatten()
            .find(|found| found["id"] == json!(entry))
            .cloned()
            .unwrap()
    };
    let english = read("en");
    assert_eq!(english["link"], json!("example.com"));
    assert_eq!(english["own_link"], Value::Null);
    let german = read("de");
    assert_eq!(german["link"], json!("example.de"));
    assert_eq!(german["own_link"], json!(true));
    assert_eq!(german["shared_link"], json!("example.com"));
}

#[test]
fn an_agent_reads_where_its_proposal_stands_and_can_withdraw_it() {
    let mut env = env();
    env.start();
    let mut agent = env.agent("Test Agent");
    let (version, change) = bullet_change(&env, "Cut warehouse cost by 85%");
    let propose = json!({ "resume_id": env.resume, "version_id": version, "changes": [change] });
    let (_, first) = agent.call("propose_changes", propose.clone());
    let (_, second) = agent.call("propose_changes", propose);
    assert_eq!(second["replaced_proposal"], first["proposal_id"]);
    assert!(
        second["message"]
            .as_str()
            .unwrap()
            .contains("replaced your proposal"),
        "{second}"
    );

    let (failed, status) = agent.call(
        "get_proposal",
        json!({ "proposal_id": first["proposal_id"] }),
    );
    assert!(!failed, "{status}");
    assert_eq!(status["status"], json!("replaced"));
    let (_, status) = agent.call(
        "get_proposal",
        json!({ "proposal_id": second["proposal_id"] }),
    );
    assert_eq!(status["status"], json!("waiting_for_review"));

    let mut other = env.agent("Other Agent");
    let (failed, _) = other.call(
        "withdraw_proposal",
        json!({ "proposal_id": second["proposal_id"] }),
    );
    assert!(failed);
    let (failed, result) = agent.call(
        "withdraw_proposal",
        json!({ "proposal_id": second["proposal_id"] }),
    );
    assert!(!failed, "{result}");
    assert_eq!(env.workspace.pending_proposals(), vec![]);
    assert!(env.events().iter().any(|e| matches!(
        e,
        AgentEvent::ProposalResolved {
            accepted: 0,
            rejected: 0,
            ..
        }
    )));
    let (_, status) = agent.call(
        "get_proposal",
        json!({ "proposal_id": second["proposal_id"] }),
    );
    assert_eq!(status["status"], json!("withdrawn"));
}

/// A `set_design` change with the settings of `fields`.
fn design_change(title: &str, fields: Value) -> Value {
    let mut change = fields;
    change["kind"] = json!("set_design");
    change["title"] = json!(title);
    change["reason"] = json!(format!("{title}, so the resume reads better."));
    change
}

/// The pages version `version` prints on, as `get_resume` lists them.
fn pages_of(agent: &mut common::Client, env: &common::Env, version: &Value) -> u64 {
    let (failed, resume) = agent.call("get_resume", json!({ "resume_id": env.resume }));
    assert!(!failed, "{resume}");
    resume["versions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|listed| listed["id"] == *version)
        .unwrap()["pages"]
        .as_u64()
        .unwrap()
}

#[test]
fn list_designs_describes_every_theme_and_the_values_of_every_setting() {
    let mut env = env();
    env.start();
    let mut agent = env.agent("Test Agent");
    let (failed, designs) = agent.call("list_designs", json!({}));
    assert!(!failed, "{designs}");
    let themes = designs["themes"].as_array().unwrap();
    assert_eq!(themes.len(), 13);
    assert!(themes.iter().all(|theme| {
        theme["description"].as_str().is_some_and(|d| d.len() > 40)
            && theme["letterforms"].is_string()
            && theme["headings"].is_string()
    }));
    let compact = by_name_id(themes, "compact");
    assert!(
        compact["description"]
            .as_str()
            .unwrap()
            .contains("one page")
    );
    assert_eq!(by_name_id(themes, "classic")["letterforms"], json!("serif"));
    assert_eq!(designs["paper"][1]["name"], json!("letter"));
    assert_eq!(designs["density"][1]["name"], json!("compact"));
    assert_eq!(designs["accents"][0]["name"], json!("violet"));
    assert!(designs["fonts"].as_array().unwrap().len() >= 5);
    assert_eq!(designs["customize"]["heading"][3]["name"], json!("chip"));
    assert_eq!(designs["customize"]["section_gap"]["max"], json!(40.0));
}

fn by_name_id<'a>(items: &'a [Value], id: &str) -> &'a Value {
    items
        .iter()
        .find(|item| item["id"] == json!(id))
        .unwrap_or_else(|| panic!("no {id}"))
}

#[test]
fn get_resume_shows_each_version_s_design_and_pages() {
    let mut env = env();
    env.start();
    let mut agent = env.agent("Test Agent");
    let (_, resume) = agent.call("get_resume", json!({ "resume_id": env.resume }));
    for version in resume["versions"].as_array().unwrap() {
        let design = &version["design"];
        assert!(design["theme"].is_string(), "{version}");
        assert!(design["paper"] == json!("a4") || design["paper"] == json!("letter"));
        assert!(design["density"].is_string() && design["fit_to_one_page"].is_boolean());
        assert!(design["section_gap"].is_number() && design["bullet"].is_string());
        assert!(version["pages"].as_u64().unwrap() >= 1, "{version}");
    }
}

#[test]
fn a_compact_design_proposed_for_review_shows_fewer_pages_and_its_page_before_it_is_accepted() {
    let mut env = env();
    env.start();
    env.set_mode(AgentMode::ApplyAutomatically);
    let mut agent = env.agent("Test Agent");
    let (_, listed) = agent.call("list_resumes", json!({}));
    let senior = listed["resumes"][0]["versions"][0]["id"].clone();
    let (_, resume) = agent.call("get_resume", json!({ "resume_id": env.resume }));
    let entry = resume["sections"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["kind"] == json!("experience"))
        .unwrap()["content"]["entries"][0]["id"]
        .clone();
    let mut changes: Vec<Value> = (1..=12)
        .map(|n| {
            json!({
                "kind": "add_bullet", "title": format!("Result {n}"), "reason": "A result.",
                "entry": entry,
                "text": format!("Shipped improvement {n} to the routing service, cutting \
                                 delivery delays across three regional warehouses by a third"),
            })
        })
        .collect();
    changes.push(design_change(
        "Roomier",
        json!({ "section_gap": 30, "paper": "letter", "density": "regular" }),
    ));
    let (failed, applied) = agent.call(
        "propose_changes",
        json!({ "resume_id": env.resume, "version_id": senior, "changes": changes }),
    );
    assert!(!failed, "{applied}");
    let before = pages_of(&mut agent, &env, &senior);
    assert!(before >= 2, "the roomy design runs over a page: {before}");

    env.set_mode(AgentMode::AskFirst);
    let compact = design_change(
        "Fit on one page",
        json!({ "theme": "compact", "density": "compact", "fit_to_one_page": true }),
    );
    let (failed, proposed) = agent.call(
        "propose_changes",
        json!({ "resume_id": env.resume, "version_id": senior, "changes": [compact] }),
    );
    assert!(!failed, "{proposed}");
    let proposal = proposed["proposal_id"].clone();
    assert_eq!(
        pages_of(&mut agent, &env, &senior),
        before,
        "nothing applied yet"
    );

    let (failed, report) = agent.call(
        "check_screening",
        json!({ "resume_id": env.resume, "proposal_id": proposal }),
    );
    assert!(!failed, "{report}");
    assert!(report["pages"].as_u64().unwrap() < before, "{report}");

    let answer = agent.request(
        "tools/call",
        json!({ "name": "render_page", "arguments": {
            "resume_id": env.resume, "proposal_id": proposal, "width": 400,
        }}),
    );
    let content = &answer["result"]["content"];
    let facts: Value = serde_json::from_str(content[0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(facts["design"]["theme"], json!("compact"), "{facts}");
    assert_eq!(facts["pages"], report["pages"]);
    assert_eq!(content[1]["type"], json!("image"));
    assert_eq!(content[1]["mimeType"], json!("image/png"));
    let png = content[1]["data"].as_str().unwrap();
    assert!(png.starts_with("iVBORw0KGgo"), "a base64 PNG");

    let (failed, error) = agent.call(
        "render_page",
        json!({ "resume_id": env.resume, "version_id": senior, "page": 9 }),
    );
    assert!(failed);
    assert!(error.as_str().unwrap().contains("prints on"), "{error}");
}

#[test]
fn a_design_setting_that_cannot_be_read_names_the_allowed_values() {
    let mut env = env();
    env.start();
    let mut agent = env.agent("Test Agent");
    let (failed, error) = agent.call(
        "propose_changes",
        json!({ "resume_id": env.resume, "changes": [
            design_change("Smaller", json!({ "density": "tiny" })),
        ]}),
    );
    assert!(failed);
    let text = error.as_str().unwrap();
    assert!(
        text.contains("changes[0]")
            && text.contains("set_design")
            && text.contains("regular, compact"),
        "{text}"
    );
}

fn by_part<'a>(parts: &'a Value, name: &str) -> &'a Value {
    parts
        .as_array()
        .unwrap()
        .iter()
        .find(|part| part["part"] == json!(name))
        .unwrap_or_else(|| panic!("no part {name} in {parts}"))
}

/// The id of version `name` of the test resume.
fn version_id(env: &common::Env, name: &str) -> Value {
    let resume = env.workspace.resume_copy(&env.resume).unwrap();
    json!(
        resume
            .versions
            .iter()
            .find(|version| version.name == name)
            .unwrap()
            .id
    )
}

#[test]
fn own_texts_that_repeat_the_shared_text_are_marked_and_go_back_to_it_in_one_change() {
    let mut env = env();
    env.start();
    env.set_mode(AgentMode::ApplyAutomatically);
    let mut agent = env.agent("Test Agent");
    let (senior, _) = bullet_change(&env, "");
    let resume = env.workspace.resume_copy(&env.resume).unwrap();
    let entry = resume
        .sections
        .iter()
        .find_map(|s| match &s.body {
            rg_model::SectionBody::Entries(entries) => entries.first(),
            _ => None,
        })
        .unwrap();
    let text_of = |bullet: &rg_model::Bullet| {
        bullet
            .text
            .get_raw(&resume.languages.primary)
            .unwrap()
            .to_owned()
    };
    let own = |bullet: &rg_model::Bullet, text: &str| {
        json!({
            "kind": "set_field", "title": "Own text", "reason": "For this version.",
            "node": bullet.id, "field": "bullet", "text": text, "own_to_version": true,
        })
    };
    // One own text repeats the shared text, the other differs from it.
    let (failed, result) = agent.call(
        "propose_changes",
        json!({ "resume_id": env.resume, "version_id": senior, "changes": [
            own(&entry.bullets[0], &text_of(&entry.bullets[0])),
            own(&entry.bullets[1], "Rewritten for senior roles"),
        ]}),
    );
    assert!(!failed, "{result}");

    let (_, read) = agent.call(
        "get_resume",
        json!({ "resume_id": env.resume, "version_id": senior }),
    );
    let bullets = read["sections"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["kind"] == json!("experience"))
        .unwrap()["content"]["entries"][0]["bullets"]
        .clone();
    assert_eq!(bullets[0]["text"]["own_text"], json!(true));
    assert_eq!(bullets[0]["text"]["same_as_shared"], json!(true));
    assert_eq!(bullets[1]["text"]["own_text"], json!(true));
    assert!(bullets[1]["text"].get("same_as_shared").is_none());
    let summary = read["versions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["id"] == senior)
        .unwrap();
    assert_eq!(summary["own_texts"], json!(2));

    let back = |fields: Value| {
        let mut change = json!({
            "kind": "use_shared_text", "title": "Follow the shared text",
            "reason": "The own text repeats it.",
        });
        for (key, value) in fields.as_object().unwrap() {
            change[key] = value.clone();
        }
        json!({ "resume_id": env.resume, "version_id": senior, "changes": [change] })
    };
    let (failed, result) = agent.call("propose_changes", back(json!({ "only_identical": true })));
    assert!(!failed, "{result}");
    let own_fields = |env: &common::Env| {
        let resume = env.workspace.resume_copy(&env.resume).unwrap();
        let version = resume
            .versions
            .iter()
            .find(|v| json!(v.id) == senior)
            .unwrap();
        version.overrides.len()
    };
    assert_eq!(own_fields(&env), 1, "the own text that differs stays");

    let (failed, error) = agent.call("propose_changes", back(json!({ "only_identical": true })));
    assert!(failed);
    assert!(
        error.as_str().unwrap().contains("has no own text there"),
        "{error}"
    );

    let (failed, result) = agent.call(
        "propose_changes",
        back(json!({ "node": entry.id, "all_languages": true })),
    );
    assert!(!failed, "{result}");
    assert_eq!(
        own_fields(&env),
        0,
        "an entry gives back its bullets' own texts"
    );
}

#[test]
fn an_agent_renames_moves_and_deletes_versions_and_sets_a_job_post() {
    let mut env = env();
    env.start();
    env.set_mode(AgentMode::ApplyAutomatically);
    let mut agent = env.agent("Test Agent");
    let senior = version_id(&env, "Senior");
    let change = |kind: &str, fields: Value| {
        let mut change = json!({ "kind": kind, "title": "Versions", "reason": "Tidying up." });
        for (key, value) in fields.as_object().unwrap() {
            change[key] = value.clone();
        }
        change
    };
    let (failed, result) = agent.call(
        "propose_changes",
        json!({ "resume_id": env.resume, "version_id": senior, "changes": [
            change("create_version", json!({ "name": "Draft", "ref": "draft" })),
            change("rename_version", json!({ "version": "ref:draft", "name": "Platform" })),
            change("move_version", json!({ "version": "ref:draft", "before": senior })),
            change("set_job_post", json!({
                "version": "ref:draft",
                "text": "Staff Data Engineer\nWe use Kafka, Airflow and Kubernetes.",
            })),
        ]}),
    );
    assert!(!failed, "{result}");
    let resume = env.workspace.resume_copy(&env.resume).unwrap();
    let position = |name: &str| resume.versions.iter().position(|v| v.name == name).unwrap();
    assert!(position("Platform") < position("Senior"));
    let platform = &resume.versions[position("Platform")];
    assert!(platform.job.as_ref().unwrap().text.contains("Kafka"));

    let (failed, report) = agent.call(
        "check_screening",
        json!({ "resume_id": env.resume, "version_id": platform.id }),
    );
    assert!(!failed, "{report}");
    let job = &report["job_post"];
    assert_eq!(job["job_title"], json!("Staff Data Engineer"));
    assert!(job["keywords_total"].as_u64().unwrap() >= 2, "{job}");

    let (failed, error) = agent.call(
        "propose_changes",
        json!({ "resume_id": env.resume, "version_id": platform.id, "changes": [
            change("remove_version", json!({ "version": platform.id })),
        ]}),
    );
    assert!(failed);
    assert!(
        error.as_str().unwrap().contains("its own version"),
        "{error}"
    );

    let (failed, result) = agent.call(
        "propose_changes",
        json!({ "resume_id": env.resume, "version_id": senior, "changes": [
            change("remove_version", json!({ "version": platform.id })),
        ]}),
    );
    assert!(!failed, "{result}");
    let resume = env.workspace.resume_copy(&env.resume).unwrap();
    assert!(resume.versions.iter().all(|v| v.name != "Platform"));
}

#[test]
fn an_agent_removes_a_language_and_turns_a_list_into_a_text() {
    let mut env = env();
    env.start();
    env.set_mode(AgentMode::ApplyAutomatically);
    let mut agent = env.agent("Test Agent");
    let (failed, result) = agent.call(
        "propose_changes",
        json!({ "resume_id": env.resume, "changes": [
            { "kind": "add_section", "title": "Talks", "reason": "A list of talks.",
              "section_type": "item_list", "section_title": "Talks", "ref": "talks" },
            { "kind": "add_item", "title": "Talk", "reason": "The first talk.",
              "parent": "ref:talks", "text": "Data Council 2024" },
            { "kind": "add_item", "title": "Talk", "reason": "The second talk.",
              "parent": "ref:talks", "text": "Berlin Buzzwords 2023" },
            { "kind": "set_section_display", "title": "As a text", "reason": "Reads better.",
              "section": "ref:talks", "display": "text" },
            { "kind": "remove_language", "title": "No German", "reason": "Not needed.",
              "tag": "de" },
        ]}),
    );
    assert!(!failed, "{result}");
    let resume = env.workspace.resume_copy(&env.resume).unwrap();
    assert!(!resume.languages.all().any(|lang| lang.as_str() == "de"));
    let text = resume
        .sections
        .iter()
        .find_map(|section| match &section.body {
            rg_model::SectionBody::Prose(text)
                if section.kind == rg_model::SectionKind::TextBlock =>
            {
                text.get_raw(&resume.languages.primary)
            }
            _ => None,
        })
        .unwrap();
    assert_eq!(text, "Data Council 2024\nBerlin Buzzwords 2023");
}

#[test]
fn an_agent_arranges_the_contacts_and_gives_one_kind_of_section_its_own_look() {
    let mut env = env();
    env.start();
    env.set_mode(AgentMode::ApplyAutomatically);
    let mut agent = env.agent("Test Agent");
    let senior = version_id(&env, "Senior");
    let (_, options) = agent.call("list_designs", json!({}));
    let customize = &options["customize"];
    assert_eq!(
        by_name(&customize["contacts"], "lines")["name"],
        json!("lines")
    );
    assert_eq!(customize["text_size"]["min"], json!(7.0));
    assert!(
        customize["section"]
            .as_str()
            .unwrap()
            .contains("section_reset")
    );

    let resume = env.workspace.resume_copy(&env.resume).unwrap();
    let experience = resume
        .sections
        .iter()
        .find(|section| section.kind == rg_model::SectionKind::Experience)
        .unwrap()
        .id
        .clone();
    let (failed, result) = agent.call(
        "propose_changes",
        json!({ "resume_id": env.resume, "version_id": senior, "changes": [
            design_change("Contacts under each other", json!({
                "contacts": "lines", "links": "short", "text_size": 10,
                "part": "keywords", "part_color": "text", "part_gap": 8,
            })),
            design_change("Jobs on cards", json!({
                "section": experience, "entries": "cards", "section_gap": 20,
            })),
            design_change("Job titles in the accent", json!({
                "section": experience, "part": "title", "part_color": "accent",
            })),
        ]}),
    );
    assert!(!failed, "{result}");
    let (_, read) = agent.call(
        "get_resume",
        json!({ "resume_id": env.resume, "version_id": senior }),
    );
    let design = read["versions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|version| version["id"] == senior)
        .unwrap()["design"]
        .clone();
    assert_eq!(design["contacts"], json!("lines"), "{design}");
    assert_eq!(design["links"], json!("short"));
    assert_eq!(
        by_part(&design["entry_parts"], "keywords"),
        &json!({ "part": "keywords", "color": "text", "gap_above": 8.0 })
    );
    assert_eq!(
        by_part(&design["entry_parts"], "title"),
        &json!({ "part": "title", "color": "text" }),
        "the page keeps its titles"
    );
    assert_eq!(design["text_size"], json!(10.0));
    assert_eq!(
        design["entries"],
        json!("plain"),
        "the page keeps its entry style"
    );
    assert_eq!(
        design["sections"],
        json!([{
            "section": "experience", "entries": "cards", "section_gap": 20.0,
            "entry_parts": [{ "part": "title", "color": "accent" }],
        }])
    );

    let (failed, result) = agent.call(
        "propose_changes",
        json!({ "resume_id": env.resume, "version_id": senior, "changes": [
            design_change("As the theme", json!({ "section": experience, "section_reset": true })),
        ]}),
    );
    assert!(!failed, "{result}");
    let (_, read) = agent.call(
        "get_resume",
        json!({ "resume_id": env.resume, "version_id": senior }),
    );
    let design = read["versions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|version| version["id"] == senior)
        .unwrap()["design"]
        .clone();
    assert!(design.get("sections").is_none(), "{design}");
}

#[test]
fn an_agent_leaves_a_contact_out_of_one_language_and_shows_it_again() {
    let mut env = env();
    env.start();
    env.set_mode(AgentMode::ApplyAutomatically);
    let mut agent = env.agent("Test Agent");
    let resume = env.workspace.resume_copy(&env.resume).unwrap();
    let phone = resume
        .contacts
        .iter()
        .find(|contact| matches!(contact, rg_model::Contact::Phone { .. }))
        .unwrap()
        .id()
        .clone();
    let change = |kind: &str| {
        json!({ "resume_id": env.resume, "changes": [{
            "kind": kind, "title": "German number", "reason": "Only for Germany.",
            "node": phone, "tag": "de",
        }]})
    };
    let (failed, result) = agent.call("propose_changes", change("hide_in_language"));
    assert!(!failed, "{result}");
    let contact_of = |read: &Value| {
        read["contacts"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|contact| contact["id"] == json!(phone))
            .unwrap()
            .clone()
    };
    let (_, english) = agent.call("get_resume", json!({ "resume_id": env.resume }));
    assert_eq!(contact_of(&english)["hidden_in_languages"], json!(["de"]));
    assert_eq!(contact_of(&english)["included"], json!(true));
    let (_, german) = agent.call(
        "get_resume",
        json!({ "resume_id": env.resume, "language": "de", "plain_text": true }),
    );
    let (_, english) = agent.call(
        "get_resume",
        json!({ "resume_id": env.resume, "plain_text": true }),
    );
    let number = "1512";
    assert!(english["plain_text"].as_str().unwrap().contains(number));
    assert!(!german["plain_text"].as_str().unwrap().contains(number));

    let (failed, result) = agent.call("propose_changes", change("show_in_language"));
    assert!(!failed, "{result}");
    let (_, read) = agent.call("get_resume", json!({ "resume_id": env.resume }));
    assert!(contact_of(&read).get("hidden_in_languages").is_none());
}
