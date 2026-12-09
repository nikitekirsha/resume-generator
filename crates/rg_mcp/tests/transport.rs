//! The socket: token, connection file, loopback only, several clients.

mod common;

use common::{Client, env};
use rg_mcp::{AgentEvent, connection};
use serde_json::json;

#[test]
fn a_wrong_token_closes_the_connection() {
    let mut env = env();
    env.start();
    let port = env.server.as_ref().unwrap().port();
    let mut client = Client::connect_with(port, &format!("{}\n", "0".repeat(64)));
    assert_eq!(client.read_line(), None);
}

#[test]
fn a_connection_that_starts_with_mcp_instead_of_the_token_is_closed() {
    let mut env = env();
    env.start();
    let port = env.server.as_ref().unwrap().port();
    let first = json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} });
    let mut client = Client::connect_with(port, &format!("{first}\n"));
    assert_eq!(client.read_line(), None);
}

#[test]
fn a_token_that_is_too_long_closes_the_connection() {
    let mut env = env();
    env.start();
    let port = env.server.as_ref().unwrap().port();
    let mut client = Client::connect_with(port, &format!("{}\n", "a".repeat(1000)));
    assert_eq!(client.read_line(), None);
}

#[cfg(unix)]
#[test]
fn the_connection_file_is_readable_by_its_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    let mut env = env();
    env.start();
    let mode = std::fs::metadata(connection::path_in(&env.folder()))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn the_connection_file_names_the_port_a_256_bit_token_and_the_process_and_goes_on_stop() {
    let mut env = env();
    env.start();
    let info = connection::read(&env.folder()).unwrap();
    assert_eq!(info.port, env.server.as_ref().unwrap().port());
    assert_eq!(info.token.len(), 64);
    assert!(info.token.bytes().all(|b| b.is_ascii_hexdigit()));
    assert_eq!(info.pid, std::process::id());
    assert_eq!(info.protocol_version, connection::PROTOCOL_VERSION);
    env.server.take().unwrap().stop();
    assert!(!connection::path_in(&env.folder()).exists());
    assert!(env.events().contains(&AgentEvent::ServerStopped));
}

#[test]
fn a_server_that_stops_leaves_the_connection_file_of_a_server_started_after_it() {
    let mut env = env();
    env.start();
    let first = env.server.take().unwrap();
    env.start();
    let second = connection::read(&env.folder()).unwrap();
    first.stop();
    assert_eq!(connection::read(&env.folder()).unwrap(), second);
    env.server.take().unwrap().stop();
    assert!(!connection::path_in(&env.folder()).exists());
}

#[test]
fn every_start_makes_a_new_token() {
    let mut env = env();
    env.start();
    let first = connection::read(&env.folder()).unwrap().token;
    env.server.take().unwrap().stop();
    env.start();
    assert_ne!(connection::read(&env.folder()).unwrap().token, first);
}

#[test]
fn the_server_listens_on_the_loopback_interface_only() {
    let mut env = env();
    env.start();
    let address = env.server.as_ref().unwrap().address();
    assert!(address.ip().is_loopback());
    assert_eq!(address.ip().to_string(), "127.0.0.1");
}

#[test]
fn after_stop_nothing_listens() {
    let mut env = env();
    env.start();
    let port = env.server.as_ref().unwrap().port();
    env.server.take().unwrap().stop();
    // The runtime shuts down in the background; the listener is gone once it has.
    let mut closed = false;
    for _ in 0..200 {
        if std::net::TcpStream::connect(("127.0.0.1", port)).is_err() {
            closed = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(closed, "the port still accepts connections");
}

#[test]
fn several_agents_can_be_connected_at_once() {
    let mut env = env();
    env.start();
    let mut first = env.agent("First");
    let mut second = env.agent("Second");
    let (a, _) = first.call("list_resumes", json!({}));
    let (b, _) = second.call("list_resumes", json!({}));
    assert!(!a && !b);
    let status = env.server.as_ref().unwrap().status();
    let mut names: Vec<&str> = status.agents.iter().map(|a| a.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["First", "Second"]);
}

#[test]
fn an_agent_leaving_is_reported() {
    let mut env = env();
    env.start();
    let agent = env.agent("Leaver");
    drop(agent);
    for _ in 0..200 {
        if env
            .events()
            .iter()
            .any(|e| matches!(e, AgentEvent::AgentDisconnected { agent } if agent == "Leaver"))
        {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    panic!("no disconnect event");
}
