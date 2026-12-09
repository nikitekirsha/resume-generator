//! The agent server: the MCP tools of Resume Generator over a local socket, and the stdio bridge
//! an agent launches to reach it.
//!
//! - [`AgentServer`] runs in the app process while the agent server is on. It listens on
//!   `127.0.0.1` on a free port, writes the [`connection`] file with the port and a secret
//!   token, and serves the [`tools`] to every connection that starts with the token.
//! - [`relay`] is the bridge, the app's `mcp` subcommand ([`command`]): it copies standard input
//!   and output to that socket.
//! - Agents never write directly: `propose_changes` hands the changes to `rg_session`, which
//!   keeps them for the person's review or applies them by the mode in the settings.

mod activity;
mod args;
pub mod command;
pub mod connection;
mod describe;
mod events;
mod handler;
pub mod relay;
mod server;
mod tools;

pub use activity::{ACTIVITY_LIMIT, Activity, AgentInfo};
pub use args::{
    CheckScreeningArgs, CreateResumeArgs, ExportPdfArgs, GetResumeArgs, ImportTextArgs,
    ProposeChangesArgs, RenderPageArgs, SearchVocabularyArgs,
};
pub use events::{ActivityEntry, AgentEvent, EventSink};
pub use server::{AgentServer, ServerError, ServerStatus};
pub use tools::{ToolError, ToolOutput, ToolResult, Tools};
