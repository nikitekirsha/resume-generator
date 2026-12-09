//! An agent as the tests play it: it connects to the running agent server on 127.0.0.1 with the
//! token from the connection file, says who it is and calls tools.

#![allow(dead_code)] // each test file uses a part of this

use std::io::{BufRead as _, BufReader, Write as _};
use std::net::TcpStream;
use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};

pub struct Agent {
    reader: BufReader<TcpStream>,
    writer: TcpStream,
    next_id: u64,
}

impl Agent {
    /// Connects to the server whose connection file is in `folder` and introduces itself as
    /// `name`.
    pub fn connect(folder: &Path, name: &str) -> Self {
        let info = rg_mcp::connection::read(folder).unwrap();
        let stream = TcpStream::connect(("127.0.0.1", info.port)).unwrap();
        // A safety net against a hung test, not an assertion about speed.
        stream
            .set_read_timeout(Some(Duration::from_secs(60)))
            .unwrap();
        let mut writer = stream.try_clone().unwrap();
        writer
            .write_all(format!("{}\n", info.token).as_bytes())
            .unwrap();
        let mut agent = Self {
            reader: BufReader::new(stream),
            writer,
            next_id: 0,
        };
        agent.request(
            "initialize",
            &json!({
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": { "name": name, "version": "1.0" },
            }),
        );
        agent.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        agent
    }

    fn send(&mut self, message: &Value) {
        let mut line = message.to_string();
        line.push('\n');
        self.writer.write_all(line.as_bytes()).unwrap();
    }

    fn request(&mut self, method: &str, params: &Value) -> Value {
        self.next_id += 1;
        let id = self.next_id;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        loop {
            let mut line = String::new();
            assert!(
                self.reader.read_line(&mut line).unwrap() > 0,
                "the server answered"
            );
            let message: Value = serde_json::from_str(&line).unwrap();
            if message["id"] == json!(id) {
                return message;
            }
        }
    }

    /// Calls `tool`; whether it failed and what it said.
    pub fn call(&mut self, tool: &str, arguments: &Value) -> (bool, Value) {
        let answer = self.request(
            "tools/call",
            &json!({ "name": tool, "arguments": arguments }),
        );
        let result = &answer["result"];
        let text = result["content"][0]["text"].as_str().unwrap_or_default();
        let value = serde_json::from_str(text).unwrap_or_else(|_| json!(text));
        (result["isError"] == json!(true), value)
    }

    /// Proposes to change the text of each bullet in `bullets` of `resume`.
    pub fn propose_bullets(&mut self, resume: &str, bullets: &[(&str, &str)]) -> (bool, Value) {
        let changes: Vec<Value> = bullets
            .iter()
            .map(|(bullet, text)| {
                json!({
                    "kind": "set_field",
                    "title": format!("Reword a bullet to \"{text}\""),
                    "reason": "Says what it achieved.",
                    "node": bullet,
                    "field": "bullet",
                    "text": text,
                })
            })
            .collect();
        self.call(
            "propose_changes",
            &json!({ "resume_id": resume, "changes": changes }),
        )
    }
}
