//! The MCP layer: the tools as rmcp declares them, one handler per connection.

use std::sync::{Arc, Mutex, PoisonError};

use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{
    CallToolResult, ContentBlock, InitializeRequestParams, InitializeResult, ServerCapabilities,
    ServerConfig,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler, tool, tool_handler, tool_router};

use crate::activity::Activity;
use crate::args::{
    CheckScreeningArgs, CreateResumeArgs, ExportPdfArgs, GetResumeArgs, ImportTextArgs,
    ProposalArgs, ProposeChangesArgs, SearchVocabularyArgs,
};
use crate::events::{AgentEvent, EventSink};
use crate::tools::{ToolResult, Tools};

/// The name an agent gets until its `initialize` names it.
const UNKNOWN_AGENT: &str = "An agent";

const INSTRUCTIONS: &str = "Resume Generator keeps resumes on the person's computer. Call \
list_resumes, then get_resume to read one: it lists every node with its id and the field names \
to address. You never write directly: propose_changes sends typed changes (each with a title and \
a reason the person reads) which wait for the person's review in the app, unless they chose to \
apply changes automatically or to allow reading only. get_proposal tells how the review went and \
withdraw_proposal takes a proposal back. To write a new resume, create_resume makes a blank one \
with the person's name, which propose_changes then fills. Use check_screening to see what an \
applicant tracking system would flag and export_pdf to write a PDF.";

/// One connection's tools. Cheap to clone; the state is shared.
#[derive(Clone)]
pub(crate) struct AgentHandler {
    tools: Arc<Tools>,
    activity: Arc<Activity>,
    events: EventSink,
    agent: Arc<Mutex<String>>,
    tool_router: ToolRouter<Self>,
}

impl AgentHandler {
    pub(crate) fn new(tools: Arc<Tools>, activity: Arc<Activity>, events: EventSink) -> Self {
        Self {
            tools,
            activity,
            events,
            agent: Arc::new(Mutex::new(UNKNOWN_AGENT.to_owned())),
            tool_router: Self::tool_router(),
        }
    }

    /// The name the agent gave in `initialize`.
    pub(crate) fn agent(&self) -> String {
        self.agent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Runs a tool off the async threads and records the call.
    async fn run<F>(&self, tool: &'static str, call: F) -> Result<CallToolResult, ErrorData>
    where
        F: FnOnce(&Tools, &str) -> ToolResult + Send + 'static,
    {
        let tools = Arc::clone(&self.tools);
        let agent = self.agent();
        let result = tokio::task::spawn_blocking(move || {
            let result = call(&tools, &agent);
            tools.finish(&agent, tool, result)
        })
        .await
        .map_err(|error| ErrorData::internal_error(error.to_string(), None))?;
        Ok(match result {
            Ok(output) => {
                let text = serde_json::to_string_pretty(&output.value)
                    .unwrap_or_else(|error| format!("cannot write the result: {error}"));
                CallToolResult::success(vec![ContentBlock::text(text)])
            }
            Err(error) => CallToolResult::error(vec![ContentBlock::text(error.0)]),
        })
    }
}

#[tool_router]
impl AgentHandler {
    #[tool(
        description = "Lists the resumes in the library: id, name, versions (id, name, screening score 0-100), languages and when it was last modified."
    )]
    async fn list_resumes(&self) -> Result<CallToolResult, ErrorData> {
        self.run("list_resumes", |tools, _| tools.list_resumes())
            .await
    }

    #[tool(
        description = "Reads a resume as it can be addressed: header, contacts, sections, entries, bullets and skills with their node ids and field names, the versions with what each includes, and the plain text of the chosen version in the chosen language."
    )]
    async fn get_resume(
        &self,
        Parameters(args): Parameters<GetResumeArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run("get_resume", move |tools, _| tools.get_resume(&args))
            .await
    }

    #[tool(
        description = "Searches the vocabulary of skills and tools the screening check knows, by the start of a term or of one of its words. Use it to spell a skill the way job posts do."
    )]
    async fn search_vocabulary(
        &self,
        Parameters(args): Parameters<SearchVocabularyArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run("search_vocabulary", move |tools, _| {
            tools.search_vocabulary(&args)
        })
        .await
    }

    #[tool(
        description = "Proposes changes to a resume. Nothing is written directly: the changes wait for the person's review in the app (or are applied at once when they chose automatic mode; refused in read-only mode). Each change has a short title and a reason. Kinds: set_field, set_dates, add_entry, add_bullet, add_item (skills, skill groups, spoken languages, list items, keywords), add_section, add_contact, remove, move, hide_in_version, show_in_version, create_version, set_theme, add_language, set_primary_language, rename_resume. A change that creates a node can give it a `ref` name, and later changes of the same proposal address it as `ref:<name>`; the answer lists the ids of created nodes. New content shows in the proposal's version only: use show_in_version for the others. A change may name its own `language`, so one proposal can write several translations; add a language with add_language (its `tag`) before writing in it. One agent has one proposal waiting per resume: a new one replaces it, and the answer says so. If one change is invalid the whole proposal is refused and the error names the change's index; `dry_run` checks the changes without keeping them."
    )]
    async fn propose_changes(
        &self,
        Parameters(args): Parameters<ProposeChangesArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run("propose_changes", move |tools, agent| {
            tools.propose_changes(agent, args)
        })
        .await
    }

    #[tool(
        description = "Tells where one of your proposals stands: waiting for review (with how many changes the person accepted or rejected so far), decided (how many were applied and left out), replaced by a newer proposal of yours, or withdrawn."
    )]
    async fn get_proposal(
        &self,
        Parameters(args): Parameters<ProposalArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run("get_proposal", move |tools, agent| {
            tools.get_proposal(agent, &args)
        })
        .await
    }

    #[tool(
        description = "Withdraws one of your proposals that waits for review: it leaves the app's review and nothing of it is applied."
    )]
    async fn withdraw_proposal(
        &self,
        Parameters(args): Parameters<ProposalArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run("withdraw_proposal", move |tools, agent| {
            tools.withdraw_proposal(agent, &args)
        })
        .await
    }

    #[tool(
        description = "Runs the screening check on a version: the score 0-100, the errors that block export, hints, and what passes."
    )]
    async fn check_screening(
        &self,
        Parameters(args): Parameters<CheckScreeningArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run("check_screening", move |tools, _| {
            tools.check_screening(&args)
        })
        .await
    }

    #[tool(
        description = "Writes the PDF of a version to the person's PDF folder (or a temporary export folder) and returns its path. Refused while the screening check has errors."
    )]
    async fn export_pdf(
        &self,
        Parameters(args): Parameters<ExportPdfArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run("export_pdf", move |tools, _| tools.export_pdf(&args))
            .await
    }

    #[tool(
        description = "Creates a blank resume in the library: the person's name, one language and one version. Refused when agents may only read. Fill it with propose_changes, using the ids get_resume returns."
    )]
    async fn create_resume(
        &self,
        Parameters(args): Parameters<CreateResumeArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run("create_resume", move |tools, agent| {
            tools.create_resume(agent, &args)
        })
        .await
    }

    #[tool(
        description = "Reads a text (a pasted CV or notes) as an import and leaves it as a pending import in the app's library, which the person reviews. It never creates a resume directly. Returns what was read (sections, entries, dates) and the doubts the person will be asked about, so a bad read can be fixed in the text and sent again."
    )]
    async fn import_text(
        &self,
        Parameters(args): Parameters<ImportTextArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run("import_text", move |tools, agent| {
            tools.import_text(agent, args)
        })
        .await
    }
}

#[tool_handler(router = self.tool_router)]
#[allow(clippy::unused_async_trait_impl)] // `initialize` is async by the trait
impl ServerHandler for AgentHandler {
    fn get_info(&self) -> ServerConfig {
        let mut config = ServerConfig::default();
        config.capabilities = ServerCapabilities::builder().enable_tools().build();
        config.instructions = Some(INSTRUCTIONS.to_owned());
        config
    }

    async fn initialize(
        &self,
        request: InitializeRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<InitializeResult, ErrorData> {
        let name = request.client_info.name.trim().to_owned();
        if context.peer.peer_info().is_none() {
            context.peer.set_peer_info(request);
        }
        let name = if name.is_empty() {
            UNKNOWN_AGENT.to_owned()
        } else {
            name
        };
        self.agent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone_from(&name);
        if self.activity.connected(&name, jiff::Timestamp::now()) {
            (self.events)(AgentEvent::AgentConnected { agent: name });
        }
        Ok(self.get_info())
    }
}
