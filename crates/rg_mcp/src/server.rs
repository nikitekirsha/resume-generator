//! The listener: accepts connections on 127.0.0.1, checks the token and serves the tools.

use std::net::{Ipv4Addr, SocketAddr, TcpListener as StdListener};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use rg_i18n::trf;
use rg_session::{ProposalEvent, Subscription, Workspace};
use rmcp::ServiceExt;
use tokio::io::AsyncReadExt;
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::{Builder, Runtime};

use crate::activity::{Activity, AgentInfo};
use crate::connection::{self, ConnectionInfo};
use crate::events::{ActivityEntry, AgentEvent, EventSink};
use crate::handler::AgentHandler;
use crate::tools::Tools;

/// How long a new connection may take to send its token.
const TOKEN_TIMEOUT: Duration = Duration::from_secs(5);

/// The longest token line accepted; the real one is 64 characters.
const MAX_TOKEN_LINE: usize = 128;

/// How long the server waits after a failed accept before the next one, at first and at most.
const ACCEPT_PAUSE_FIRST: Duration = Duration::from_millis(10);
const ACCEPT_PAUSE_LAST: Duration = Duration::from_secs(1);

/// Why the server could not start.
#[derive(Debug, thiserror::Error)]
pub enum ServerError {
    /// The socket or the connection file could not be set up.
    #[error("the agent server could not start: {0}")]
    Io(#[from] std::io::Error),
}

impl ServerError {
    /// The failure as the person reads it, in the interface language.
    pub fn message(&self) -> String {
        match self {
            Self::Io(source) => trf(
                "The agent server could not start: {reason}",
                &[("reason", source)],
            ),
        }
    }
}

/// What Settings shows of a running server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerStatus {
    /// The port on 127.0.0.1.
    pub port: u16,
    /// The agents seen, most recently seen first.
    pub agents: Vec<AgentInfo>,
    /// The recorded calls, newest first, at most 200.
    pub activity: Vec<ActivityEntry>,
}

/// The agent server while it is on. Dropping it, or [`AgentServer::stop`], closes every
/// connection and removes the connection file.
pub struct AgentServer {
    workspace: Arc<Workspace>,
    folder: PathBuf,
    /// The token of the connection file this server wrote.
    token: String,
    port: u16,
    activity: Arc<Activity>,
    events: EventSink,
    runtime: Option<Runtime>,
    subscription: Subscription,
}

impl AgentServer {
    /// Starts listening on a free port of 127.0.0.1 (never another interface), writes the
    /// connection file into `folder` and serves the tools on `workspace` to every connection
    /// that starts with the token. `events` hears what happens; it must not block.
    pub fn start(
        workspace: Arc<Workspace>,
        folder: &Path,
        events: EventSink,
    ) -> Result<Self, ServerError> {
        let listener = StdListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))?;
        listener.set_nonblocking(true)?;
        let port = listener.local_addr()?.port();
        let info = ConnectionInfo::new(port);
        connection::write(folder, &info)?;
        let runtime = match Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("agent-server")
            .enable_all()
            .build()
        {
            Ok(runtime) => runtime,
            Err(error) => {
                connection::remove(folder, &info.token);
                return Err(error.into());
            }
        };
        let activity = Arc::new(Activity::default());
        let tools = Arc::new(Tools::new(
            Arc::clone(&workspace),
            Arc::clone(&activity),
            Arc::clone(&events),
        ));
        let subscription = workspace.subscribe_proposals(proposal_listener(
            Arc::clone(&activity),
            Arc::clone(&events),
        ));
        runtime.spawn(accept_loop(
            listener,
            info.token.clone(),
            tools,
            Arc::clone(&activity),
            Arc::clone(&events),
        ));
        events(AgentEvent::ServerStarted { port });
        Ok(Self {
            workspace,
            folder: folder.to_path_buf(),
            token: info.token,
            port,
            activity,
            events,
            runtime: Some(runtime),
            subscription,
        })
    }

    /// The port on 127.0.0.1.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// The address the server listens on: always `127.0.0.1`.
    pub fn address(&self) -> SocketAddr {
        SocketAddr::from((Ipv4Addr::LOCALHOST, self.port))
    }

    /// The port, the agents seen and the recorded calls.
    pub fn status(&self) -> ServerStatus {
        ServerStatus {
            port: self.port,
            agents: self.activity.agents(),
            activity: self.activity.entries(),
        }
    }

    /// Stops the server: closes the connections and removes the connection file.
    pub fn stop(self) {
        drop(self);
    }
}

impl Drop for AgentServer {
    fn drop(&mut self) {
        self.workspace.unsubscribe_proposals(self.subscription);
        connection::remove(&self.folder, &self.token);
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
        }
        (self.events)(AgentEvent::ServerStopped);
    }
}

/// Turns what happens to proposals into events, and decisions into activity.
fn proposal_listener(activity: Arc<Activity>, events: EventSink) -> rg_session::ProposalListener {
    Arc::new(move |event| match event.clone() {
        ProposalEvent::Arrived {
            resume,
            agent,
            version,
            changes,
        } => events(AgentEvent::ProposalArrived {
            resume,
            agent,
            version,
            changes,
        }),
        ProposalEvent::Updated {
            resume,
            agent,
            version,
            changes,
        } => events(AgentEvent::ProposalUpdated {
            resume,
            agent,
            version,
            changes,
        }),
        ProposalEvent::Resolved {
            resume,
            agent,
            version,
            accepted,
            rejected,
        } => {
            let entry = ActivityEntry {
                time: jiff::Timestamp::now(),
                agent: agent.clone(),
                tool: "propose_changes".to_owned(),
                summary: trf(
                    "Accepted {accepted}, rejected {rejected}",
                    &[("accepted", &accepted), ("rejected", &rejected)],
                ),
            };
            activity.record(entry.clone());
            events(AgentEvent::Activity(entry));
            events(AgentEvent::ProposalResolved {
                resume,
                agent,
                version,
                accepted,
                rejected,
            });
        }
        // The review only needs to know the proposal is gone; the withdrawal itself is logged
        // as the agent's tool call.
        ProposalEvent::Withdrawn {
            resume,
            agent,
            version,
        } => events(AgentEvent::ProposalResolved {
            resume,
            agent,
            version,
            accepted: 0,
            rejected: 0,
        }),
        ProposalEvent::ResumeChanged { resume, revision } => {
            events(AgentEvent::ResumeChanged { resume, revision });
        }
    })
}

async fn accept_loop(
    listener: StdListener,
    token: String,
    tools: Arc<Tools>,
    activity: Arc<Activity>,
    events: EventSink,
) {
    let Ok(listener) = TcpListener::from_std(listener) else {
        return;
    };
    let mut pause = ACCEPT_PAUSE_FIRST;
    loop {
        let Ok((stream, _)) = listener.accept().await else {
            // An error that persists (no file descriptors left) would fail every accept at
            // once: wait, longer each time, rather than spin.
            tokio::time::sleep(pause).await;
            pause = (pause * 2).min(ACCEPT_PAUSE_LAST);
            continue;
        };
        pause = ACCEPT_PAUSE_FIRST;
        tokio::spawn(serve_connection(
            stream,
            token.clone(),
            Arc::clone(&tools),
            Arc::clone(&activity),
            Arc::clone(&events),
        ));
    }
}

/// Reads the first line; the connection is closed unless it is the token.
async fn token_matches(stream: &mut TcpStream, token: &str) -> bool {
    let read = async {
        let mut line = Vec::new();
        loop {
            // One byte at a time: nothing past the newline may be consumed, it is MCP.
            let byte = stream.read_u8().await.ok()?;
            if byte == b'\n' {
                return Some(line);
            }
            if line.len() >= MAX_TOKEN_LINE {
                return None;
            }
            line.push(byte);
        }
    };
    let Ok(Some(mut line)) = tokio::time::timeout(TOKEN_TIMEOUT, read).await else {
        return false;
    };
    if line.last() == Some(&b'\r') {
        line.pop();
    }
    same_secret(&line, token.as_bytes())
}

/// Compares without stopping at the first difference.
fn same_secret(given: &[u8], expected: &[u8]) -> bool {
    let mut difference = given.len() ^ expected.len();
    for (a, b) in given.iter().zip(expected) {
        difference |= usize::from(a ^ b);
    }
    difference == 0
}

async fn serve_connection(
    mut stream: TcpStream,
    token: String,
    tools: Arc<Tools>,
    activity: Arc<Activity>,
    events: EventSink,
) {
    if !token_matches(&mut stream, &token).await {
        return;
    }
    let handler = AgentHandler::new(tools, Arc::clone(&activity), Arc::clone(&events));
    let Ok(service) = handler.clone().serve(tokio::io::split(stream)).await else {
        return;
    };
    let _ = service.waiting().await;
    let agent = handler.agent();
    if activity.disconnected(&agent) {
        events(AgentEvent::AgentDisconnected { agent });
    }
}

#[cfg(test)]
mod tests {
    use super::same_secret;

    #[test]
    fn a_secret_matches_only_when_equal() {
        assert!(same_secret(b"abc", b"abc"));
        assert!(!same_secret(b"abd", b"abc"));
        assert!(!same_secret(b"ab", b"abc"));
        assert!(!same_secret(b"", b"abc"));
    }
}
