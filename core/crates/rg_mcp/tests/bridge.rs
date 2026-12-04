//! The `resume-generator mcp` bridge as a child process.

mod common;

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Command, Stdio};

use common::{env, initialize_params};
use serde_json::{Value, json};

fn bridge(folder: &std::path::Path) -> std::process::Child {
    Command::new(env!("CARGO_BIN_EXE_resume-generator"))
        .arg("mcp")
        .arg("--folder")
        .arg(folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

#[test]
fn the_bridge_carries_initialize_and_tools_list_to_the_running_server() {
    let mut env = env();
    env.start();
    let mut child = bridge(&env.folder());
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let mut ask = |stdin: &mut std::process::ChildStdin, message: Value| -> Value {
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
    let mut rest = String::new();
    stdout.read_to_string(&mut rest).unwrap();
    assert_eq!(rest, "", "nothing but MCP messages on stdout");
    assert!(child.wait().unwrap().success());
}

#[test]
fn without_a_running_server_the_bridge_says_so_on_stderr_and_fails() {
    let dir = tempfile::tempdir().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_resume-generator"))
        .arg("mcp")
        .arg("--folder")
        .arg(dir.path())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert_eq!(output.stdout, b"");
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "Resume Generator is not running or its agent server is off. Turn it on in Settings \u{2192} Agents.\n"
    );
}

#[test]
fn a_stale_connection_file_whose_port_refuses_gets_the_same_message() {
    let mut env = env();
    env.start();
    let folder = env.folder();
    // Keep the file, close the server: the port now refuses connections.
    let file = std::fs::read(rg_mcp::connection::path_in(&folder)).unwrap();
    env.server.take().unwrap().stop();
    std::fs::write(rg_mcp::connection::path_in(&folder), file).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_resume-generator"))
        .arg("mcp")
        .arg("--folder")
        .arg(&folder)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .starts_with("Resume Generator is not running")
    );
    assert_eq!(output.stdout, b"");
}

#[test]
fn unknown_arguments_print_the_usage_and_fail() {
    let output = Command::new(env!("CARGO_BIN_EXE_resume-generator"))
        .arg("serve")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(output.stdout, b"");
}
