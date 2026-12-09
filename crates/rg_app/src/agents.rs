//! The agent server: it runs while the settings say so, tells the rest of the application what
//! agents do, and its dialog shows how to connect an agent.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::DialogFooter;
use gpui_kit::component::form::{field, v_form};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{Sizable as _, v_flex};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, EventEmitter, Global, IntoElement,
    ParentElement as _, Styled as _, Window, px,
};
use jiff::{SignedDuration, Timestamp};
use rg_i18n::{tr, trf, trn};
use rg_mcp::command::{AgentClient, BridgeCommand};
use rg_mcp::{ActivityEntry, AgentEvent, AgentServer, ServerStatus};
use rg_model::NodeId;
use rg_session::AgentMode;
use tokio::sync::mpsc;

use crate::data::AppData;

/// What agents did that the screens react to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentNews {
    /// A resume or an import was created or changed: the library reads its list again.
    LibraryChanged,
    /// A proposal for `resume` arrived, changed or ended: its review reads it again.
    ProposalChanged {
        /// The resume.
        resume: NodeId,
    },
    /// A proposal for `resume` arrived from `agent`.
    ProposalArrived {
        /// The resume.
        resume: NodeId,
        /// The agent.
        agent: String,
    },
    /// An agent's changes changed `resume`: an editor that has it open shows it again.
    ResumeChanged {
        /// The resume.
        resume: NodeId,
    },
    /// An agent created the blank resume `resume`.
    ResumeCreated {
        /// The resume.
        resume: NodeId,
        /// The agent.
        agent: String,
    },
    /// An agent left a text to review as the pending import `id`.
    ImportCreated {
        /// The pending import.
        id: NodeId,
        /// The agent.
        agent: String,
    },
}

/// The running agent server, started and stopped with the "agents" setting.
pub struct Agents {
    server: Option<AgentServer>,
    status: Option<ServerStatus>,
    events: mpsc::UnboundedSender<AgentEvent>,
    problem: Option<String>,
}

impl EventEmitter<AgentNews> for Agents {}

/// The application's one [`Agents`].
pub struct AgentsHandle(pub Entity<Agents>);

impl Global for AgentsHandle {}

impl Agents {
    /// Creates the application's agent server state and starts the server when the settings
    /// have it on.
    pub fn init(cx: &mut App) {
        let agents = cx.new(|cx| {
            let (events, mut heard) = mpsc::unbounded_channel();
            cx.spawn(async move |this, cx| {
                while let Some(event) = heard.recv().await {
                    if this
                        .update(cx, |agents: &mut Agents, cx| agents.hear(event, cx))
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .detach();
            let mut agents = Self {
                server: None,
                status: None,
                events,
                problem: None,
            };
            agents.follow_settings(cx);
            agents
        });
        cx.set_global(AgentsHandle(agents));
    }

    /// The application's agents.
    pub fn of(cx: &App) -> Entity<Self> {
        cx.global::<AgentsHandle>().0.clone()
    }

    /// Whether the server runs.
    pub fn is_on(&self) -> bool {
        self.server.is_some()
    }

    /// The port, the agents seen and what they did, while the server runs.
    pub fn status(&self) -> Option<&ServerStatus> {
        self.status.as_ref()
    }

    /// Why the server could not start or the setting could not be saved, when that happened.
    pub fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }

    /// Turns the server on or off and keeps the choice in the settings.
    pub fn set_on(&mut self, on: bool, cx: &mut Context<Self>) {
        self.problem = cx
            .global::<AppData>()
            .change_settings(|settings| settings.agents.server_on = on)
            .err()
            .map(|error| error.to_string());
        self.follow_settings(cx);
        cx.notify();
    }

    /// What agents may do.
    pub fn mode(cx: &App) -> AgentMode {
        cx.global::<AppData>().settings().agents.mode
    }

    /// Sets what agents may do and keeps it in the settings.
    pub fn set_mode(&mut self, mode: AgentMode, cx: &mut Context<Self>) {
        self.problem = cx
            .global::<AppData>()
            .change_settings(|settings| settings.agents.mode = mode)
            .err()
            .map(|error| error.to_string());
        cx.notify();
    }

    /// Starts or stops the server to match the settings.
    pub fn follow_settings(&mut self, cx: &mut Context<Self>) {
        let data = cx.global::<AppData>();
        let wanted = data.settings().agents.server_on;
        match (wanted, self.server.take()) {
            (true, None) => {
                let sender = self.events.clone();
                let sink = std::sync::Arc::new(move |event| {
                    // The receiver lives as long as the application.
                    let _ = sender.send(event);
                });
                match AgentServer::start(data.workspace().clone(), data.home(), sink) {
                    Ok(server) => {
                        self.status = Some(server.status());
                        self.server = Some(server);
                    }
                    Err(error) => self.problem = Some(error.to_string()),
                }
            }
            (true, Some(server)) => self.server = Some(server),
            (false, Some(server)) => {
                server.stop();
                self.status = None;
            }
            (false, None) => {}
        }
    }

    fn hear(&mut self, event: AgentEvent, cx: &mut Context<Self>) {
        let news = match event {
            AgentEvent::ServerStarted { .. }
            | AgentEvent::AgentConnected { .. }
            | AgentEvent::AgentDisconnected { .. }
            | AgentEvent::Activity(_) => {
                self.status = self.server.as_ref().map(AgentServer::status);
                cx.notify();
                return;
            }
            AgentEvent::ServerStopped => {
                self.status = None;
                cx.notify();
                return;
            }
            AgentEvent::ProposalArrived { resume, agent, .. } => {
                cx.emit(AgentNews::ProposalChanged {
                    resume: resume.clone(),
                });
                AgentNews::ProposalArrived { resume, agent }
            }
            AgentEvent::ProposalUpdated { resume, .. } => AgentNews::ProposalChanged { resume },
            AgentEvent::ProposalResolved { resume, .. } => {
                cx.emit(AgentNews::LibraryChanged);
                AgentNews::ProposalChanged { resume }
            }
            AgentEvent::ResumeChanged { resume, .. } => {
                cx.emit(AgentNews::LibraryChanged);
                AgentNews::ResumeChanged { resume }
            }
            AgentEvent::ResumeCreated { resume, agent } => {
                cx.emit(AgentNews::LibraryChanged);
                AgentNews::ResumeCreated { resume, agent }
            }
            AgentEvent::ImportCreated { id, agent } => {
                cx.emit(AgentNews::LibraryChanged);
                AgentNews::ImportCreated { id, agent }
            }
        };
        cx.emit(news);
    }
}

/// The short names of the three modes, as the inspector's segmented control has them.
pub fn mode_title(mode: AgentMode) -> String {
    match mode {
        AgentMode::AskFirst => tr("Ask first"),
        AgentMode::ApplyAutomatically => tr("Auto-apply"),
        AgentMode::ReadOnly => tr("View only"),
    }
    .into_owned()
}

/// What a mode means for the person, one sentence.
pub fn mode_explanation(mode: AgentMode) -> String {
    match mode {
        AgentMode::AskFirst => tr(
            "Edits arrive as a proposal. You accept or reject each change, and everything stays undoable.",
        ),
        AgentMode::ApplyAutomatically => {
            tr("Edits are applied at once. Each batch is one undo step, with a history snapshot.")
        }
        AgentMode::ReadOnly => {
            tr("Agents can read resumes and run checks, but cannot change anything.")
        }
    }
    .into_owned()
}

/// How long ago an agent was last seen: "just now", "2 min ago", "3 h ago", "4 days ago".
pub fn last_seen_text(now: Timestamp, seen: Timestamp) -> String {
    let ago = now.duration_since(seen).max(SignedDuration::ZERO);
    let minutes = ago.as_secs() / 60;
    let (hours, days) = (minutes / 60, minutes / (60 * 24));
    if minutes < 1 {
        tr("just now").into_owned()
    } else if hours < 1 {
        trf("{count} min ago", &[("count", &minutes)])
    } else if days < 1 {
        trf("{count} h ago", &[("count", &hours)])
    } else {
        trn(
            days.unsigned_abs(),
            "{count} day ago",
            "{count} days ago",
            &[],
        )
    }
}

/// One line of the activity log: the time of day and what happened, "14:32  `get_resume` Senior".
pub fn activity_line(entry: &ActivityEntry) -> String {
    let time = entry
        .time
        .to_zoned_datetime(jiff::tz::TimeZone::system())
        .strftime("%H:%M");
    format!("{time}  {}", entry.summary)
}

/// What the toast after a review says: "Accepted 5, rejected 1", "Accepted 6", "Rejected 6".
pub fn review_outcome_text(accepted: usize, rejected: usize) -> String {
    match (accepted, rejected) {
        (0, 0) => String::new(),
        (accepted, 0) => trf("Accepted {count}", &[("count", &accepted)]),
        (0, rejected) => trf("Rejected {count}", &[("count", &rejected)]),
        (accepted, rejected) => trf(
            "Accepted {accepted}, rejected {rejected}",
            &[("accepted", &accepted), ("rejected", &rejected)],
        ),
    }
}

/// The name of a client on its tab.
fn client_name(client: AgentClient) -> String {
    match client {
        AgentClient::ClaudeCode => "Claude Code".to_owned(),
        AgentClient::ClaudeDesktop => "Claude Desktop".to_owned(),
        AgentClient::Codex => "Codex".to_owned(),
        AgentClient::Cursor => "Cursor".to_owned(),
        AgentClient::OpenCode => "OpenCode".to_owned(),
        AgentClient::Other => tr("Other (JSON)").into_owned(),
    }
}

/// A sentence about where a client's setup goes.
fn client_hint(client: AgentClient) -> String {
    match client {
        AgentClient::ClaudeCode => tr(
            "The command starts a small bridge that talks to this app. The app must be open for agents to edit.",
        ),
        AgentClient::Codex => tr(
            "The command adds the bridge to ~/.codex/config.toml, which the Codex CLI, IDE extension and app share. The app must be open for agents to edit.",
        ),
        AgentClient::Cursor => tr(
            "Add it to ~/.cursor/mcp.json, or to .cursor/mcp.json in a project. The app must be open for agents to edit.",
        ),
        AgentClient::ClaudeDesktop => tr(
            "Add it to claude_desktop_config.json (Settings → Developer → Edit Config) and restart Claude Desktop. The app must be open for agents to edit.",
        ),
        AgentClient::OpenCode => tr(
            "Add it to ~/.config/opencode/opencode.json, or to opencode.json in a project, and start OpenCode again: it reads its servers at startup. The app must be open for agents to edit.",
        ),
        AgentClient::Other => tr(
            "Any client that starts an MCP server over stdio can use this entry. The app must be open for agents to edit.",
        ),
    }
    .into_owned()
}

/// The tabs of the agents an agent can be connected from, with the setup of the chosen one in a
/// code block and where it goes. `chosen` keeps the tab between frames.
pub fn connect_instructions(chosen: &Rc<Cell<usize>>, cx: &App) -> AnyElement {
    let command = match BridgeCommand::of_this_process() {
        Ok(command) => command,
        Err(error) => return rg_ui::problem(error.to_string(), cx).into_any_element(),
    };
    let index = chosen.get().min(AgentClient::ALL.len() - 1);
    let client = AgentClient::ALL[index];
    let language = if client.is_command() { "sh" } else { "json" };
    let tabs = TabBar::new("agent-clients")
        .underline()
        .small()
        .selected_index(index)
        .on_click({
            let chosen = Rc::clone(chosen);
            move |index: &usize, window, _| {
                chosen.set(*index);
                window.refresh();
            }
        })
        .children(
            AgentClient::ALL
                .iter()
                .map(|client| Tab::new().label(client_name(*client))),
        );
    v_flex()
        .w_full()
        .gap_3()
        .child(tabs)
        .child(rg_ui::code(
            ("agent-setup", index),
            language,
            &client.setup(&command),
        ))
        .child(rg_ui::caption(client_hint(client), cx))
        .into_any_element()
}

/// Opens the dialog that turns the agent server on and shows how to connect an agent.
pub fn open_dialog(window: &mut Window, cx: &mut App) {
    let chosen = Rc::new(Cell::new(0));
    window.open_dialog(cx, move |dialog, _, cx| {
        dialog
            .title(tr("Connect an agent"))
            .w(px(560.))
            .child(rg_ui::dialog_body(None, cx).child(agent_setup(&chosen, cx)))
            .footer(
                DialogFooter::new().child(
                    Button::new("agents-done")
                        .primary()
                        .label(tr("Done"))
                        .on_click(|_, window, cx| window.close_dialog(cx)),
                ),
            )
    });
}

/// The agent server's switch, how to connect each agent, and what went wrong with the server
/// if something did: everything a place that sets agents up shows. `chosen` keeps the agent tab
/// between frames.
pub fn agent_setup(chosen: &Rc<Cell<usize>>, cx: &App) -> AnyElement {
    let agents = Agents::of(cx);
    let (on, problem) = {
        let agents = agents.read(cx);
        (agents.is_on(), agents.problem().map(str::to_owned))
    };
    let switch = Switch::new("agent-server")
        .checked(on)
        .accessibility_label(tr("Run the local agent server"))
        .on_click(move |on, _, cx| agents.update(cx, |agents, cx| agents.set_on(*on, cx)));
    v_form()
        .child(
            field()
                .label(tr("Run the local agent server").into_owned())
                .description(
                    tr("Listens on 127.0.0.1 only. Off by default. Nothing is sent to the internet.")
                        .into_owned(),
                )
                .child(switch),
        )
        .child(field().child(connect_instructions(chosen, cx)))
        .children(problem.map(|problem| field().child(rg_ui::problem(problem, cx))))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_agent_seen_long_ago_reads_in_days() {
        let now: Timestamp = "2026-12-09T12:00:00Z".parse().unwrap();
        let ago = |seconds: i64| now - SignedDuration::from_secs(seconds);
        assert_eq!(last_seen_text(now, ago(20)), "just now");
        assert_eq!(last_seen_text(now, ago(5 * 60)), "5 min ago");
        assert_eq!(last_seen_text(now, ago(3 * 3600)), "3 h ago");
        assert_eq!(last_seen_text(now, ago(2 * 86_400)), "2 days ago");
    }

    #[test]
    fn the_outcome_of_a_review_names_what_was_decided() {
        assert_eq!(review_outcome_text(5, 1), "Accepted 5, rejected 1");
        assert_eq!(review_outcome_text(6, 0), "Accepted 6");
        assert_eq!(review_outcome_text(0, 2), "Rejected 2");
    }
}
