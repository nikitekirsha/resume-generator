//! `resume-generator` opens the application; `resume-generator mcp` is the stdio bridge an agent
//! launches to reach the running application's agent server.

// A release build on Windows opens no console window; an agent's pipes still reach the bridge.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::process::ExitCode;

const USAGE: &str = "usage: resume-generator [mcp]";

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    match (args.next(), args.next()) {
        (None, _) => rg_app::run(),
        (Some(command), None) if command == rg_mcp::command::SUBCOMMAND => rg_app::run_bridge(),
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}
