//! The agent server: it runs while the settings say so, and its dialog shows how to connect an
//! agent.

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::DialogFooter;
use gpui_kit::component::form::{field, v_form};
use gpui_kit::component::switch::Switch;
use gpui_kit::{
    App, AppContext as _, Context, Entity, EventEmitter, Global, ParentElement as _, Window, px,
};
use rg_i18n::tr;
use rg_mcp::command::BridgeCommand;
use rg_mcp::{AgentEvent, AgentServer};
use tokio::sync::mpsc;

use crate::data::AppData;

/// The library changed through an agent: a resume or an import was created or edited.
pub struct LibraryChanged;

/// The running agent server, started and stopped with the "agents" setting.
pub struct Agents {
    server: Option<AgentServer>,
    events: mpsc::UnboundedSender<AgentEvent>,
    problem: Option<String>,
}

impl EventEmitter<LibraryChanged> for Agents {}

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
                        .update(cx, |_: &mut Agents, cx| Agents::hear(&event, cx))
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .detach();
            let mut agents = Self {
                server: None,
                events,
                problem: None,
            };
            agents.follow_settings(cx);
            agents
        });
        cx.set_global(AgentsHandle(agents));
    }

    /// Whether the server runs.
    pub fn is_on(&self) -> bool {
        self.server.is_some()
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
                    Ok(server) => self.server = Some(server),
                    Err(error) => self.problem = Some(error.to_string()),
                }
            }
            (true, Some(server)) => self.server = Some(server),
            (false, Some(server)) => server.stop(),
            (false, None) => {}
        }
    }

    fn hear(event: &AgentEvent, cx: &mut Context<Self>) {
        match event {
            AgentEvent::ResumeCreated { .. }
            | AgentEvent::ImportCreated { .. }
            | AgentEvent::ResumeChanged { .. }
            | AgentEvent::ProposalResolved { .. } => cx.emit(LibraryChanged),
            _ => {}
        }
    }
}

/// Opens the dialog that turns the agent server on and shows the command that connects an agent.
pub fn open_dialog(window: &mut Window, cx: &mut App) {
    let setup = BridgeCommand::of_this_process()
        .map(|command| command.claude_code_setup())
        .map_err(|error| error.to_string());
    window.open_dialog(cx, move |dialog, _, cx| {
        let agents = cx.global::<AgentsHandle>().0.clone();
        let (on, problem) = {
            let agents = agents.read(cx);
            (agents.is_on(), agents.problem().map(str::to_owned))
        };
        let switch = Switch::new("agent-server")
            .checked(on)
            .accessibility_label(tr("Run the local agent server"))
            .on_click(move |on, _, cx| agents.update(cx, |agents, cx| agents.set_on(*on, cx)));
        let mut form = v_form().child(
            field()
                .label(tr("Run the local agent server").into_owned())
                .description(
                    tr("Listens on 127.0.0.1 only. Off by default. Nothing is sent to the internet.")
                        .into_owned(),
                )
                .child(switch),
        );
        form = match &setup {
            Ok(line) => form.child(
                field()
                    .label(tr("Setup for Claude Code").into_owned())
                    .description(
                        tr("The command starts a small bridge that talks to this app. The app must be open for agents to edit.")
                            .into_owned(),
                    )
                    .child(rg_ui::code("agent-setup", "sh", line)),
            ),
            Err(problem) => form.child(field().child(rg_ui::problem(problem.clone(), cx))),
        };
        dialog
            .title(tr("Connect an agent"))
            .w(px(560.))
            .child(
                rg_ui::dialog_body(None, cx)
                    .child(form)
                    .children(problem.map(|problem| rg_ui::problem(problem, cx))),
            )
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
