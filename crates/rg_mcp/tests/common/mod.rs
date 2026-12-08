//! A temp workspace with the sample resume, a running agent server and a bare JSON-RPC client.

#![allow(dead_code)] // each test file uses a part of this
#![allow(clippy::needless_pass_by_value)] // call sites build the JSON in place

use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rg_mcp::{AgentEvent, AgentServer, connection};
use rg_model::fixtures::alex_morgan;
use rg_model::{NodeId, SeededIds};
use rg_session::{AgentMode, Workspace};
use rg_store::TestClock;
use serde_json::{Value, json};
use tempfile::TempDir;

pub struct Env {
    pub dir: TempDir,
    pub workspace: Arc<Workspace>,
    pub resume: NodeId,
    pub events: Arc<Mutex<Vec<AgentEvent>>>,
    pub server: Option<AgentServer>,
}

pub fn env() -> Env {
    let dir = tempfile::tempdir().unwrap();
    let clock = TestClock::new("2026-11-21T12:00:00Z".parse().unwrap());
    let workspace = Workspace::open(dir.path().join("data"), clock)
        .unwrap()
        .with_id_source(SeededIds::new(77));
    let resume = workspace.create_from_draft(alex_morgan()).unwrap();
    let mut settings = workspace.settings();
    settings.export.pdf_folder = Some(dir.path().join("pdf").display().to_string());
    workspace.set_settings(&settings);
    Env {
        workspace: Arc::new(workspace),
        resume,
        events: Arc::default(),
        server: None,
        dir,
    }
}

impl Env {
    pub fn folder(&self) -> std::path::PathBuf {
        self.dir.path().join("support")
    }

    pub fn start(&mut self) {
        let events = Arc::clone(&self.events);
        let server = AgentServer::start(
            Arc::clone(&self.workspace),
            &self.folder(),
            Arc::new(move |event| events.lock().unwrap().push(event)),
        )
        .unwrap();
        self.server = Some(server);
    }

    pub fn set_mode(&self, mode: AgentMode) {
        let mut settings = self.workspace.settings();
        settings.agents.mode = mode;
        self.workspace.set_settings(&settings);
    }

    /// Connects, sends the token and runs the MCP handshake as `name`.
    pub fn agent(&self, name: &str) -> Client {
        let mut client = Client::connect(&self.folder());
        client.initialize(name);
        client
    }

    pub fn events(&self) -> Vec<AgentEvent> {
        self.events.lock().unwrap().clone()
    }
}

pub struct Client {
    reader: BufReader<TcpStream>,
    writer: TcpStream,
    next_id: u64,
}

impl Client {
    /// Connects with the token from the connection file in `folder`.
    pub fn connect(folder: &Path) -> Self {
        let info = connection::read(folder).unwrap();
        Self::connect_with(info.port, &format!("{}\n", info.token))
    }

    /// Connects and sends `first_line` as it is.
    pub fn connect_with(port: u16, first_line: &str) -> Self {
        let stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        // A safety net against a hung test, not an assertion about speed.
        stream
            .set_read_timeout(Some(Duration::from_secs(60)))
            .unwrap();
        let mut writer = stream.try_clone().unwrap();
        writer.write_all(first_line.as_bytes()).unwrap();
        Self {
            reader: BufReader::new(stream),
            writer,
            next_id: 0,
        }
    }

    pub fn send(&mut self, message: &Value) {
        let mut line = message.to_string();
        line.push('\n');
        self.writer.write_all(line.as_bytes()).unwrap();
    }

    /// The next line, or `None` when the server closed the connection.
    pub fn read_line(&mut self) -> Option<Value> {
        let mut line = String::new();
        match self.reader.read_line(&mut line) {
            Ok(0) | Err(_) => None,
            Ok(_) => Some(serde_json::from_str(&line).unwrap()),
        }
    }

    pub fn request(&mut self, method: &str, params: Value) -> Value {
        self.next_id += 1;
        let id = self.next_id;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        loop {
            let message = self.read_line().expect("the server answered");
            if message["id"] == json!(id) {
                return message;
            }
        }
    }

    pub fn initialize(&mut self, name: &str) -> Value {
        let answer = self.request("initialize", initialize_params(name));
        self.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        answer
    }

    /// Calls a tool; returns whether it failed and what it said (parsed when it is JSON).
    pub fn call(&mut self, tool: &str, arguments: Value) -> (bool, Value) {
        let answer = self.request(
            "tools/call",
            json!({ "name": tool, "arguments": arguments }),
        );
        let result = &answer["result"];
        let text = result["content"][0]["text"].as_str().unwrap_or_default();
        let value = serde_json::from_str(text).unwrap_or_else(|_| json!(text));
        (result["isError"] == json!(true), value)
    }
}

pub fn initialize_params(name: &str) -> Value {
    json!({
        "protocolVersion": "2025-06-18",
        "capabilities": {},
        "clientInfo": { "name": name, "version": "1.0" },
    })
}
