//! What the agent server tells the app.

use std::sync::Arc;

use jiff::Timestamp;
use rg_model::NodeId;

/// One recorded tool call, for the activity list of Settings and the inspector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityEntry {
    /// When the call happened.
    pub time: Timestamp,
    /// The client name from the agent's `initialize` request; empty when it gave none.
    pub agent: String,
    /// The tool: `get_resume`.
    pub tool: String,
    /// A short line in the interface language: "`get_resume` Senior", "Proposed 6 changes",
    /// "Accepted 5, rejected 1".
    pub summary: String,
}

/// Something that happened in the agent server or to what agents proposed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentEvent {
    /// The server listens on `port`.
    ServerStarted {
        /// The port on 127.0.0.1.
        port: u16,
    },
    /// The server stopped.
    ServerStopped,
    /// An agent finished its `initialize`.
    AgentConnected {
        /// The agent's name.
        agent: String,
    },
    /// An agent's last connection closed.
    AgentDisconnected {
        /// The agent's name.
        agent: String,
    },
    /// A tool call or a decision about a proposal was recorded.
    Activity(ActivityEntry),
    /// A proposal waits for review.
    ProposalArrived {
        /// The resume.
        resume: NodeId,
        /// The agent.
        agent: String,
        /// The version.
        version: NodeId,
        /// How many changes.
        changes: usize,
    },
    /// A pending proposal was replaced or partly decided.
    ProposalUpdated {
        /// The resume.
        resume: NodeId,
        /// The agent.
        agent: String,
        /// The version.
        version: NodeId,
        /// How many changes it has.
        changes: usize,
    },
    /// Every change of a proposal was decided, or it was applied at once.
    ProposalResolved {
        /// The resume.
        resume: NodeId,
        /// The agent.
        agent: String,
        /// The version.
        version: NodeId,
        /// How many changes were accepted.
        accepted: usize,
        /// How many were rejected.
        rejected: usize,
    },
    /// An agent's changes changed a resume; an open editor reloads its views.
    ResumeChanged {
        /// The resume.
        resume: NodeId,
        /// Its document revision in the open session.
        revision: u64,
    },
    /// An agent created a blank resume.
    ResumeCreated {
        /// The resume.
        resume: NodeId,
        /// The agent.
        agent: String,
    },
    /// An agent left a text as a pending import for the person to review.
    ImportCreated {
        /// The pending import.
        id: NodeId,
        /// The agent.
        agent: String,
    },
}

/// Receives the server's events; called on the thread that caused them, so it must not block.
pub type EventSink = Arc<dyn Fn(AgentEvent) + Send + Sync>;
