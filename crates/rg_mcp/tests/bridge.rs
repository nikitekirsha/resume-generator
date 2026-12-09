//! The stdio bridge between an agent and the running app.

mod common;

use std::io::{BufRead, BufReader, Read, Write};

use common::{env, initialize_params};
use rg_mcp::relay::{self, BridgeError};
use serde_json::{Value, json};

#[test]
fn the_bridge_carries_initialize_and_tools_list_to_the_running_server() {
    let mut env = env();
    env.start();
    let folder = env.folder();
    let (input, mut stdin) = std::io::pipe().unwrap();
    let (stdout, output) = std::io::pipe().unwrap();
    let bridge = std::thread::spawn(move || relay::run(&folder, input, output));
    let mut stdout = BufReader::new(stdout);
    let mut ask = |stdin: &mut std::io::PipeWriter, message: Value| -> Value {
        writeln!(stdin, "{message}").unwrap();
        let mut line = String::new();
        stdout.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    };
    let init = ask(
        &mut stdin,
        json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": initialize_params("Bridge Test"),
        }),
    );
    assert!(
        init["result"]["capabilities"]["tools"].is_object(),
        "{init}"
    );
    writeln!(
        stdin,
        "{}",
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })
    )
    .unwrap();
    let tools = ask(
        &mut stdin,
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {} }),
    );
    let names: Vec<&str> = tools["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"propose_changes") && names.contains(&"list_resumes"));
    let listed = ask(
        &mut stdin,
        json!({
            "jsonrpc": "2.0", "id": 3, "method": "tools/call",
            "params": { "name": "list_resumes", "arguments": {} },
        }),
    );
    assert!(
        listed["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Data engineer")
    );
    // Closing standard input ends the session and the bridge.
    drop(stdin);
    drop(ask);
    assert!(bridge.join().unwrap().is_ok());
}

#[test]
fn without_a_running_server_the_bridge_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let mut output = Vec::new();
    let error = relay::run(dir.path(), std::io::empty(), &mut output).unwrap_err();
    assert!(matches!(error, BridgeError::Connect(_)));
    assert_eq!(
        error.to_string(),
        "Resume Generator is not running or its agent server is off. Turn it on in Settings \u{2192} Agents."
    );
    assert_eq!(output, b"");
}

#[test]
fn a_stale_connection_file_whose_port_cannot_be_reached_gets_the_same_message() {
    let mut env = env();
    env.start();
    let folder = env.folder();
    env.server.take().unwrap().stop();
    // A file left behind by a server that is gone. Its old port could be taken by another test's
    // server by now, so the file names a port nothing can listen on.
    rg_mcp::connection::write(&folder, &rg_mcp::connection::ConnectionInfo::new(0)).unwrap();
    let mut output = Vec::new();
    let error = relay::run(&folder, std::io::empty(), &mut output).unwrap_err();
    assert!(
        error
            .to_string()
            .starts_with("Resume Generator is not running")
    );
    let mut rest = String::new();
    output.as_slice().read_to_string(&mut rest).unwrap();
    assert_eq!(rest, "");
}
