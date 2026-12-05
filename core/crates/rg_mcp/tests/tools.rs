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
fn the_server_lists_the_eight_tools_with_generated_schemas() {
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
            "get_resume",
            "import_text",
            "list_resumes",
            "propose_changes",
            "search_vocabulary",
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
fn get_resume_lists_nodes_with_ids_field_names_and_the_plain_text() {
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
    assert!(
        resume["plain_text"]
            .as_str()
            .unwrap()
            .contains("Northwind Logistics")
    );
    assert_eq!(resume["versions"].as_array().unwrap().len(), 3);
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
    assert!(!env.workspace.is_open(&env.resume));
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
    let (failed, error) = agent.call("import_text", json!({ "text": "Jane Doe\nEngineer" }));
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
fn import_text_leaves_a_pending_import_shows_what_it_read_and_creates_no_resume() {
    let mut env = env();
    env.start();
    let mut agent = env.agent("Test Agent");
    let before = env.workspace.library().unwrap().len();
    let (failed, result) = agent.call(
        "import_text",
        json!({ "text": "Jane Doe\nSenior Engineer\njane@example.com\n\nEXPERIENCE\nEngineer, Acme   Mar 2020 - Present\n- Built things\n" }),
    );
    assert!(!failed, "{result}");
    let id = result["import_id"].as_str().unwrap();
    assert!(result["review"].as_str().unwrap().contains("section"));
    let parsed = result["parsed"].to_string();
    assert!(
        parsed.contains("Jane Doe") && parsed.contains("Acme"),
        "{parsed}"
    );
    assert!(result["doubts"].is_array());
    let pending = env.workspace.pending_imports().unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].id().as_str(), id);
    // The library lists the pending import next to the resumes, but no resume was created.
    let resumes = env
        .workspace
        .library()
        .unwrap()
        .into_iter()
        .filter(|item| matches!(item, rg_session::LibraryItem::Resume(_)))
        .count();
    assert_eq!(resumes, before);
    assert!(
        env.events()
            .iter()
            .any(|e| matches!(e, AgentEvent::ImportCreated { .. }))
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
            "accepted 1, rejected 0",
            "propose 1 change",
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
