//! The agent server and the review of what agents propose.

use std::path::Path;
use std::sync::Arc;

use rg_mcp::{ActivityEntry, AgentEvent, AgentInfo, AgentServer, paths};
use rg_session::{
    Applied, ChangeKind, ChangeMark, ChangeReview, Decision, Mark, ProposalReview, ProposalSummary,
    ReviewOutcome,
};

use super::error::BridgeError;
use super::library::Library;
use super::views::{count, number, parse_id};
use crate::frb_generated::StreamSink;

/// One recorded call of an agent, or a decision about its proposal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentActivityView {
    /// When, in milliseconds since 1970.
    pub time_unix_ms: i64,
    /// The agent's name.
    pub agent: String,
    /// The tool: `get_resume`.
    pub tool: String,
    /// "`get_resume` Senior", "propose 6 changes", "accepted 5, rejected 1".
    pub summary: String,
}

impl From<ActivityEntry> for AgentActivityView {
    fn from(entry: ActivityEntry) -> Self {
        Self {
            time_unix_ms: entry.time.as_millisecond(),
            agent: entry.agent,
            tool: entry.tool,
            summary: entry.summary,
        }
    }
}

/// An agent the server has seen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentView {
    /// The name it gave when it connected.
    pub name: String,
    /// Whether it has a connection open now.
    pub connected: bool,
    /// When it last did something, in milliseconds since 1970.
    pub last_seen_unix_ms: i64,
}

impl From<AgentInfo> for AgentView {
    fn from(agent: AgentInfo) -> Self {
        Self {
            connected: agent.connections > 0,
            name: agent.name,
            last_seen_unix_ms: agent.last_seen.as_millisecond(),
        }
    }
}

/// Whether the agent server runs, and what the Agents settings show of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentServerView {
    /// Whether the server listens.
    pub on: bool,
    /// The port on 127.0.0.1 while it does.
    pub port: Option<u32>,
    /// The agents seen, most recently seen first.
    pub agents: Vec<AgentView>,
    /// The last 200 calls, newest first.
    pub activity: Vec<AgentActivityView>,
}

impl AgentServerView {
    fn off() -> Self {
        Self {
            on: false,
            port: None,
            agents: Vec::new(),
            activity: Vec::new(),
        }
    }

    fn of(server: &AgentServer) -> Self {
        let status = server.status();
        Self {
            on: true,
            port: Some(u32::from(status.port)),
            agents: status.agents.into_iter().map(AgentView::from).collect(),
            activity: status
                .activity
                .into_iter()
                .map(AgentActivityView::from)
                .collect(),
        }
    }
}

/// What an [`AgentEventView`] reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentEventKindView {
    /// The server listens (`port`).
    ServerStarted,
    /// The server stopped.
    ServerStopped,
    /// An agent connected (`agent`).
    AgentConnected,
    /// An agent's last connection closed (`agent`).
    AgentDisconnected,
    /// A call or a decision was recorded (`activity`).
    Activity,
    /// A proposal waits for review (`resume_id`, `agent`, `version_id`, `changes`).
    ProposalArrived,
    /// A pending proposal was replaced or partly decided (same fields).
    ProposalUpdated,
    /// Every change was decided or the proposal was applied (`accepted`, `rejected` too).
    ProposalResolved,
    /// A resume was changed by an agent: reload its views (`resume_id`, `revision`).
    ResumeChanged,
    /// An agent left a pending import for review (`import_id`, `agent`).
    ImportCreated,
    /// An agent created a blank resume (`resume_id`, `agent`).
    ResumeCreated,
}

/// One message of the agent event stream. `kind` says which of the other fields are set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentEventView {
    /// What happened.
    pub kind: AgentEventKindView,
    /// The port, for `ServerStarted`.
    pub port: Option<u32>,
    /// The agent's name.
    pub agent: Option<String>,
    /// The resume.
    pub resume_id: Option<String>,
    /// The version of a proposal.
    pub version_id: Option<String>,
    /// How many changes a proposal has.
    pub changes: Option<u32>,
    /// How many changes were accepted.
    pub accepted: Option<u32>,
    /// How many changes were rejected.
    pub rejected: Option<u32>,
    /// The document revision of the open session, for `ResumeChanged`.
    pub revision: Option<i64>,
    /// The pending import, for `ImportCreated`.
    pub import_id: Option<String>,
    /// The entry, for `Activity`.
    pub activity: Option<AgentActivityView>,
}

impl AgentEventView {
    fn of(kind: AgentEventKindView) -> Self {
        Self {
            kind,
            port: None,
            agent: None,
            resume_id: None,
            version_id: None,
            changes: None,
            accepted: None,
            rejected: None,
            revision: None,
            import_id: None,
            activity: None,
        }
    }
}

impl From<AgentEvent> for AgentEventView {
    fn from(event: AgentEvent) -> Self {
        use AgentEventKindView as Kind;
        match event {
            AgentEvent::ServerStarted { port } => Self {
                port: Some(u32::from(port)),
                ..Self::of(Kind::ServerStarted)
            },
            AgentEvent::ServerStopped => Self::of(Kind::ServerStopped),
            AgentEvent::AgentConnected { agent } => Self {
                agent: Some(agent),
                ..Self::of(Kind::AgentConnected)
            },
            AgentEvent::AgentDisconnected { agent } => Self {
                agent: Some(agent),
                ..Self::of(Kind::AgentDisconnected)
            },
            AgentEvent::Activity(entry) => Self {
                activity: Some(entry.into()),
                ..Self::of(Kind::Activity)
            },
            AgentEvent::ProposalArrived {
                resume,
                agent,
                version,
                changes,
            } => Self {
                resume_id: Some(resume.to_string()),
                agent: Some(agent),
                version_id: Some(version.to_string()),
                changes: Some(count(changes)),
                ..Self::of(Kind::ProposalArrived)
            },
            AgentEvent::ProposalUpdated {
                resume,
                agent,
                version,
                changes,
            } => Self {
                resume_id: Some(resume.to_string()),
                agent: Some(agent),
                version_id: Some(version.to_string()),
                changes: Some(count(changes)),
                ..Self::of(Kind::ProposalUpdated)
            },
            AgentEvent::ProposalResolved {
                resume,
                agent,
                version,
                accepted,
                rejected,
            } => Self {
                resume_id: Some(resume.to_string()),
                agent: Some(agent),
                version_id: Some(version.to_string()),
                accepted: Some(count(accepted)),
                rejected: Some(count(rejected)),
                ..Self::of(Kind::ProposalResolved)
            },
            AgentEvent::ResumeChanged { resume, revision } => Self {
                resume_id: Some(resume.to_string()),
                revision: Some(number(revision)),
                ..Self::of(Kind::ResumeChanged)
            },
            AgentEvent::ResumeCreated { resume, agent } => Self {
                resume_id: Some(resume.to_string()),
                agent: Some(agent),
                ..Self::of(Kind::ResumeCreated)
            },
            AgentEvent::ImportCreated { id, agent } => Self {
                import_id: Some(id.to_string()),
                agent: Some(agent),
                ..Self::of(Kind::ImportCreated)
            },
        }
    }
}

/// The command an agent runs to reach the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BridgeCommandView {
    /// The absolute path of the `resume-generator` executable.
    pub program: String,
    /// Its arguments: `mcp` and, in development, `--folder <folder>`.
    pub args: Vec<String>,
    /// The whole line, quoted where it has spaces, for display and copying.
    pub line: String,
    /// Whether the executable exists; a development build has none until it is built with
    /// `cargo build -p rg_mcp`.
    pub exists: bool,
}

/// The command line an agent's configuration needs: the `AppImage` itself when the app runs from
/// one (`APPIMAGE` names it; its mount point changes on every run), the bridge next to the
/// app's executable, else (a development build, which passes its data `development_folder`) the cargo target.
/// `None` when neither is known. `search_from` is where to look for the repository, such as the
/// working directory.
pub fn agent_bridge_command(
    app_executable: String,
    development_folder: Option<String>,
    search_from: String,
) -> Option<BridgeCommandView> {
    let command = match std::env::var_os("APPIMAGE").filter(|image| !image.is_empty()) {
        Some(image) => paths::appimage_command(Path::new(&image)),
        None => paths::bridge_command(
            Path::new(&app_executable),
            development_folder.as_deref().map(Path::new),
            Path::new(&search_from),
        )?,
    };
    Some(BridgeCommandView {
        line: command.line(),
        program: command.program.display().to_string(),
        args: command.args,
        exists: command.exists,
    })
}

/// What a change of a proposal does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProposalChangeKindView {
    /// A text was replaced.
    SetField,
    /// An entry was added.
    AddEntry,
    /// A bullet was added.
    AddBullet,
    /// A node is deleted.
    Remove,
    /// A node moves.
    Move,
    /// A node is hidden in a version.
    HideInVersion,
    /// A node is shown in a version.
    ShowInVersion,
    /// A version is added.
    CreateVersion,
    /// A theme changes.
    SetTheme,
    /// A language is added.
    AddLanguage,
    /// The main language changes.
    SetPrimaryLanguage,
    /// A contact is added.
    AddContact,
    /// A section is added.
    AddSection,
    /// The dates of an entry change.
    SetDates,
    /// A skill, group, language, list item or keyword is added.
    AddItem,
    /// The resume is renamed.
    RenameResume,
}

impl From<ChangeKind> for ProposalChangeKindView {
    fn from(kind: ChangeKind) -> Self {
        match kind {
            ChangeKind::SetField => Self::SetField,
            ChangeKind::AddEntry => Self::AddEntry,
            ChangeKind::AddBullet => Self::AddBullet,
            ChangeKind::Remove => Self::Remove,
            ChangeKind::Move => Self::Move,
            ChangeKind::HideInVersion => Self::HideInVersion,
            ChangeKind::ShowInVersion => Self::ShowInVersion,
            ChangeKind::CreateVersion => Self::CreateVersion,
            ChangeKind::SetTheme => Self::SetTheme,
            ChangeKind::AddLanguage => Self::AddLanguage,
            ChangeKind::SetPrimaryLanguage => Self::SetPrimaryLanguage,
            ChangeKind::AddContact => Self::AddContact,
            ChangeKind::AddSection => Self::AddSection,
            ChangeKind::SetDates => Self::SetDates,
            ChangeKind::AddItem => Self::AddItem,
            ChangeKind::RenameResume => Self::RenameResume,
        }
    }
}

/// What the person decided about a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProposalDecisionView {
    /// Not decided yet.
    Pending,
    /// To be applied.
    Accepted,
    /// To be left out.
    Rejected,
}

impl From<Decision> for ProposalDecisionView {
    fn from(decision: Decision) -> Self {
        match decision {
            Decision::Pending => Self::Pending,
            Decision::Accepted => Self::Accepted,
            Decision::Rejected => Self::Rejected,
        }
    }
}

/// One change of a pending proposal, as the review popover shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProposalChangeView {
    /// Position in the proposal, from 0.
    pub index: u32,
    /// What it does.
    pub kind: ProposalChangeKindView,
    /// The agent's title: "Lead with the result".
    pub title: String,
    /// The agent's reason: "Added the -85% figure from your Northwind notes."
    pub reason: String,
    /// The node the page shows it at.
    pub target_node_id: Option<String>,
    /// The text before the change, where there is one.
    pub before: Option<String>,
    /// The text after the change, where there is one.
    pub after: Option<String>,
    /// What was decided.
    pub decision: ProposalDecisionView,
    /// Why it can no longer be accepted: the document changed under it.
    pub stale: Option<String>,
}

impl From<ChangeReview> for ProposalChangeView {
    fn from(change: ChangeReview) -> Self {
        Self {
            index: count(change.index),
            kind: change.kind.into(),
            title: change.title,
            reason: change.reason,
            target_node_id: change.target.map(|node| node.to_string()),
            before: change.before,
            after: change.after,
            decision: change.decision.into(),
            stale: change.stale,
        }
    }
}

/// A pending proposal of an agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProposalView {
    /// Identifies the proposal.
    pub id: String,
    /// The agent's name.
    pub agent: String,
    /// The resume.
    pub resume_id: String,
    /// The resume's title in the library.
    pub resume_name: String,
    /// The version the changes are for.
    pub version_id: String,
    /// That version's name.
    pub version_name: String,
    /// The language of the texts.
    pub language: String,
    /// The agent's note.
    pub note: Option<String>,
    /// When it arrived, in milliseconds since 1970.
    pub created_unix_ms: i64,
    /// The changes, in order.
    pub changes: Vec<ProposalChangeView>,
}

impl From<ProposalReview> for ProposalView {
    fn from(review: ProposalReview) -> Self {
        Self {
            id: review.id.to_string(),
            agent: review.agent,
            resume_id: review.resume.to_string(),
            resume_name: review.resume_name,
            version_id: review.version.to_string(),
            version_name: review.version_name,
            language: review.language.as_str().to_owned(),
            note: review.note,
            created_unix_ms: review.created.as_millisecond(),
            changes: review.changes.into_iter().map(Into::into).collect(),
        }
    }
}

/// A pending proposal in a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProposalSummaryView {
    /// Identifies the proposal.
    pub id: String,
    /// The agent's name.
    pub agent: String,
    /// The resume.
    pub resume_id: String,
    /// The version.
    pub version_id: String,
    /// How many changes it has.
    pub changes: u32,
    /// When it arrived, in milliseconds since 1970.
    pub created_unix_ms: i64,
}

impl From<ProposalSummary> for ProposalSummaryView {
    fn from(summary: ProposalSummary) -> Self {
        Self {
            id: summary.id.to_string(),
            agent: summary.agent,
            resume_id: summary.resume.to_string(),
            version_id: summary.version.to_string(),
            changes: count(summary.changes),
            created_unix_ms: summary.created.as_millisecond(),
        }
    }
}

/// Accepted changes that were applied to a resume.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppliedChangesView {
    /// How many changes were accepted.
    pub accepted: u32,
    /// How many the agent proposed.
    pub proposed: u32,
    /// The document revision of the open session after the change.
    pub revision: i64,
    /// The label of the undo step ("6 changes from Claude Code").
    pub undo_label: Option<String>,
}

impl From<Applied> for AppliedChangesView {
    fn from(applied: Applied) -> Self {
        Self {
            accepted: count(applied.accepted),
            proposed: count(applied.proposed),
            revision: number(applied.revision),
            undo_label: applied.undo_label,
        }
    }
}

/// What a decision of the review did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProposalOutcomeView {
    /// Set once every change is decided and some were accepted: they were applied as one undo
    /// step and the open editor must reload.
    pub applied: Option<AppliedChangesView>,
    /// The proposal as it stands; `None` once every change is decided.
    pub proposal: Option<ProposalView>,
}

impl From<ReviewOutcome> for ProposalOutcomeView {
    fn from(outcome: ReviewOutcome) -> Self {
        Self {
            applied: outcome.applied.map(Into::into),
            proposal: outcome.review.map(Into::into),
        }
    }
}

/// How the page marks a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProposalMarkView {
    /// A new block: green bar and tint.
    Added,
    /// A block with changed text: green bar and tint.
    Changed,
    /// A block that goes: red bar and tint.
    Removed,
    /// A block that moves.
    Moved,
    /// No block on the page (a theme, a new version, a node hidden in another version).
    Other,
}

impl From<Mark> for ProposalMarkView {
    fn from(mark: Mark) -> Self {
        match mark {
            Mark::Added => Self::Added,
            Mark::Changed => Self::Changed,
            Mark::Removed => Self::Removed,
            Mark::Moved => Self::Moved,
            Mark::Other => Self::Other,
        }
    }
}

/// A block of a change on a page, in points of the page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProposalRectView {
    /// Zero-based page index.
    pub page: u32,
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width.
    pub width: f32,
    /// Height.
    pub height: f32,
}

/// How one change shows on the page.
#[derive(Debug, Clone, PartialEq)]
pub struct ProposalMarkedChangeView {
    /// The change's index in the proposal.
    pub index: u32,
    /// How to mark it.
    pub mark: ProposalMarkView,
    /// Its blocks; empty for a change without one.
    pub rects: Vec<ProposalRectView>,
}

impl From<ChangeMark> for ProposalMarkedChangeView {
    fn from(mark: ChangeMark) -> Self {
        Self {
            index: count(mark.index),
            mark: mark.mark.into(),
            rects: mark
                .rects
                .into_iter()
                .map(|r| ProposalRectView {
                    page: count(r.page),
                    x: r.rect.x,
                    y: r.rect.y,
                    width: r.rect.width,
                    height: r.rect.height,
                })
                .collect(),
        }
    }
}

/// The page of a proposal under review, with the marks to paint over it.
#[derive(Debug, Clone, PartialEq)]
pub struct ProposalPageView {
    /// The proposal.
    pub proposal: ProposalView,
    /// The page with the proposal's additions and edits applied and its removals still present,
    /// as the `rg_scene` JSON `rg_page` reads.
    pub scene_json: String,
    /// Number of pages.
    pub pages: u32,
    /// How each change is marked, in the order of the changes.
    pub marks: Vec<ProposalMarkedChangeView>,
}

impl Library {
    /// Turns the agent server on: it listens on a free port of 127.0.0.1 and writes its
    /// connection file into `folder` (the app's support folder, `.devdata` in a debug build).
    /// `events` receives what the server and the proposals do until the server stops. Starting a
    /// running server does nothing.
    pub fn start_agent_server(
        &self,
        folder: String,
        events: StreamSink<AgentEventView>,
    ) -> Result<AgentServerView, BridgeError> {
        let mut slot = self.agent_server_slot()?;
        if let Some(server) = slot.as_ref() {
            return Ok(AgentServerView::of(server));
        }
        let server = AgentServer::start(
            Arc::clone(&self.workspace),
            Path::new(&folder),
            Arc::new(move |event| {
                let _ = events.add(event.into());
            }),
        )
        .map_err(|error| BridgeError::core(error.to_string()))?;
        let view = AgentServerView::of(&server);
        *slot = Some(server);
        Ok(view)
    }

    /// Turns the agent server off: connections close and the connection file goes. Pending
    /// proposals stay for review.
    pub fn stop_agent_server(&self) -> Result<(), BridgeError> {
        let server = self.agent_server_slot()?.take();
        drop(server);
        Ok(())
    }

    /// Whether the agent server runs, its port, the agents seen and the recent activity.
    pub fn agent_server_status(&self) -> Result<AgentServerView, BridgeError> {
        Ok(self
            .agent_server_slot()?
            .as_ref()
            .map_or_else(AgentServerView::off, AgentServerView::of))
    }

    /// The pending proposals of all resumes, oldest first.
    pub fn pending_proposals(&self) -> Vec<ProposalSummaryView> {
        self.workspace
            .pending_proposals()
            .into_iter()
            .map(Into::into)
            .collect()
    }

    /// The pending proposal of a resume with the decisions so far; `None` when there is none.
    pub fn proposal(&self, resume_id: String) -> Result<Option<ProposalView>, BridgeError> {
        Ok(self
            .workspace
            .proposal_review(&parse_id(&resume_id)?)?
            .map(Into::into))
    }

    /// Accepts or rejects one change. When it was the last undecided one the accepted changes
    /// are applied together as one undo step; the outcome says so. A change the document no
    /// longer allows cannot be accepted (kind `Core`, the message says why).
    pub fn decide_proposal_change(
        &self,
        resume_id: String,
        index: u32,
        accept: bool,
    ) -> Result<ProposalOutcomeView, BridgeError> {
        let decision = if accept {
            Decision::Accepted
        } else {
            Decision::Rejected
        };
        Ok(self
            .workspace
            .decide_change(&parse_id(&resume_id)?, index as usize, decision)?
            .into())
    }

    /// Accepts every change that still applies and applies them as one undo step.
    pub fn accept_all_proposal_changes(
        &self,
        resume_id: String,
    ) -> Result<ProposalOutcomeView, BridgeError> {
        Ok(self.workspace.accept_all(&parse_id(&resume_id)?)?.into())
    }

    /// Rejects every change that is not decided yet; changes already accepted are applied.
    pub fn reject_all_proposal_changes(
        &self,
        resume_id: String,
    ) -> Result<ProposalOutcomeView, BridgeError> {
        Ok(self.workspace.reject_all(&parse_id(&resume_id)?)?.into())
    }

    /// The page of the pending proposal of a resume with the additions and edits applied, the
    /// removals still present and the blocks of each change, so the interface only paints marks
    /// and places the popover. `None` when the resume has no pending proposal.
    pub fn proposal_page(
        &self,
        resume_id: String,
    ) -> Result<Option<ProposalPageView>, BridgeError> {
        let Some(page) = self.workspace.proposal_page(&parse_id(&resume_id)?)? else {
            return Ok(None);
        };
        let scene_json = serde_json::to_string(&page.document)
            .map_err(|error| BridgeError::core(error.to_string()))?;
        Ok(Some(ProposalPageView {
            proposal: page.review.into(),
            scene_json,
            pages: count(page.pages),
            marks: page.marks.into_iter().map(Into::into).collect(),
        }))
    }
}

#[cfg(test)]
mod tests {
    use rg_model::{NodeId, SectionBody};
    use rg_session::{ChangeAction, ProposalRequest, ProposedChange};

    use super::*;

    struct Sample {
        _folder: tempfile::TempDir,
        library: Library,
        resume: String,
        bullet: NodeId,
    }

    fn sample() -> Sample {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let library = Library::open(folder.path().display().to_string()).expect("opens");
        let id = library
            .workspace
            .create_from_draft(rg_model::fixtures::alex_morgan())
            .expect("the sample is valid");
        let resume = library.workspace.resume_copy(&id).expect("reads");
        let bullet = resume
            .sections
            .iter()
            .find_map(|s| match &s.body {
                SectionBody::Entries(entries) => entries.first(),
                _ => None,
            })
            .expect("an entry")
            .bullets[0]
            .id
            .clone();
        Sample {
            _folder: folder,
            library,
            resume: id.to_string(),
            bullet,
        }
    }

    fn propose(sample: &Sample, text: &str) {
        let change = ProposedChange {
            title: "Lead with the result".to_owned(),
            reason: "Added the figure.".to_owned(),
            language: None,
            reference: None,
            action: ChangeAction::SetField {
                node: sample.bullet.to_string(),
                field: "bullet".to_owned(),
                text: text.to_owned(),
                own_to_version: false,
            },
        };
        sample
            .library
            .workspace
            .submit_proposal(ProposalRequest {
                agent: "Claude Code".to_owned(),
                resume: parse_id(&sample.resume).expect("an id"),
                version: None,
                language: None,
                changes: vec![change],
                note: Some("Tightened the first bullet.".to_owned()),
                dry_run: false,
            })
            .expect("the proposal is valid");
    }

    #[test]
    fn a_pending_proposal_reads_as_the_review_shows_it() {
        let sample = sample();
        assert_eq!(sample.library.pending_proposals(), Vec::new());
        propose(&sample, "Cut warehouse cost by 85%");
        let summaries = sample.library.pending_proposals();
        assert_eq!(summaries.len(), 1);
        assert_eq!(summaries[0].agent, "Claude Code");
        let proposal = sample
            .library
            .proposal(sample.resume.clone())
            .expect("reads")
            .expect("a proposal is pending");
        assert_eq!(
            proposal.note.as_deref(),
            Some("Tightened the first bullet.")
        );
        let change = &proposal.changes[0];
        assert_eq!(change.kind, ProposalChangeKindView::SetField);
        assert_eq!(change.title, "Lead with the result");
        assert_eq!(change.after.as_deref(), Some("Cut warehouse cost by 85%"));
        assert_eq!(change.decision, ProposalDecisionView::Pending);
        assert_eq!(change.target_node_id, Some(sample.bullet.to_string()));
    }

    #[test]
    fn the_page_of_a_proposal_carries_marks_with_rectangles() {
        let sample = sample();
        propose(&sample, "Cut warehouse cost by 85%");
        let page = sample
            .library
            .proposal_page(sample.resume.clone())
            .expect("lays out")
            .expect("a proposal is pending");
        assert!(page.scene_json.contains("Cut warehouse cost by 85%"));
        assert_eq!(page.marks[0].mark, ProposalMarkView::Changed);
        let rect = page.marks[0].rects[0];
        assert!(rect.width > 0.0 && rect.height > 0.0);
    }

    #[test]
    fn deciding_the_last_change_applies_the_accepted_ones_to_the_open_session() {
        let sample = sample();
        let session = sample
            .library
            .open_session(sample.resume.clone())
            .expect("opens");
        propose(&sample, "Cut warehouse cost by 85%");
        let outcome = sample
            .library
            .decide_proposal_change(sample.resume.clone(), 0, true)
            .expect("decides");
        assert_eq!(outcome.proposal, None);
        let applied = outcome.applied.expect("applied");
        assert_eq!((applied.accepted, applied.proposed), (1, 1));
        assert_eq!(
            applied.undo_label.as_deref(),
            Some("1 change from Claude Code")
        );
        assert!(session.outline().is_ok());
        assert!(
            session
                .page()
                .expect("page")
                .scene_json
                .contains("Cut warehouse cost by 85%")
        );
        assert_eq!(
            sample
                .library
                .proposal(sample.resume.clone())
                .expect("reads"),
            None
        );
    }

    #[test]
    fn rejecting_all_leaves_the_resume_alone_and_a_stale_accept_is_a_core_error() {
        let sample = sample();
        propose(&sample, "First");
        let outcome = sample
            .library
            .reject_all_proposal_changes(sample.resume.clone())
            .expect("rejects");
        assert_eq!((outcome.applied, outcome.proposal), (None, None));
        let refused = sample
            .library
            .decide_proposal_change(sample.resume.clone(), 0, true)
            .expect_err("nothing is pending");
        assert_eq!(refused.kind, super::super::error::BridgeErrorKind::Core);
    }

    #[test]
    fn events_become_views_with_only_their_fields_set() {
        let view = AgentEventView::from(AgentEvent::ResumeChanged {
            resume: NodeId::parse("aaaaaaaaaa").expect("an id"),
            revision: 7,
        });
        assert_eq!(view.kind, AgentEventKindView::ResumeChanged);
        assert_eq!(view.resume_id.as_deref(), Some("aaaaaaaaaa"));
        assert_eq!(view.revision, Some(7));
        assert_eq!(view.agent, None);
        let started = AgentEventView::from(AgentEvent::ServerStarted { port: 4242 });
        assert_eq!(started.port, Some(4242));
    }

    #[test]
    fn a_server_that_was_never_started_reports_off() {
        let sample = sample();
        assert_eq!(
            sample.library.agent_server_status().expect("status"),
            AgentServerView::off()
        );
        sample
            .library
            .stop_agent_server()
            .expect("stopping nothing is fine");
    }

    #[test]
    fn the_bridge_command_names_the_program_and_the_development_folder() {
        let repo = tempfile::tempdir().expect("a temporary folder");
        for file in ["core/Cargo.toml", "apps/desktop/pubspec.yaml"] {
            let path = repo.path().join(file);
            std::fs::create_dir_all(path.parent().expect("a parent")).expect("creates");
            std::fs::write(path, b"").expect("writes");
        }
        let app = repo.path().join("apps/desktop/build/app");
        let data = repo.path().join(".devdata");
        let command = agent_bridge_command(
            app.display().to_string(),
            Some(data.display().to_string()),
            repo.path().display().to_string(),
        )
        .expect("a command");
        let expected = repo
            .path()
            .join("core")
            .join("target")
            .join("debug")
            .join(format!("resume-generator{}", std::env::consts::EXE_SUFFIX));
        assert_eq!(command.program, expected.display().to_string());
        assert_eq!(
            command.args,
            vec![
                "mcp".to_owned(),
                "--folder".to_owned(),
                data.display().to_string()
            ]
        );
        assert!(command.line.contains(" mcp --folder "));
        assert!(!command.exists);
        assert_eq!(
            agent_bridge_command(
                app.display().to_string(),
                None,
                repo.path().display().to_string()
            ),
            None
        );
    }
}
