//! The MCP layer: the tools as rmcp declares them, one handler per connection.

use std::sync::{Arc, Mutex, PoisonError};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;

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
    ProposalArgs, ProposeChangesArgs, RenderPageArgs, SearchVocabularyArgs,
};
use crate::events::{AgentEvent, EventSink};
use crate::tools::{ToolResult, Tools};

const INSTRUCTIONS: &str = "Resume Generator keeps resumes on the person's computer. Call \
list_resumes, then get_resume to read one: it lists every node with its id and the field names \
to address, compactly (each text is its field and text; its node is the object holding it), and \
each version's design and how many pages it prints on. Pass section_id to read one section, and \
plain_text: true only when you need the text as a reader sees it. A version's look is changed \
with a set_design change: list_designs describes every theme and every value of the other \
settings (accent, paper, density, font, fit to one page, and the theme adjustments of \
Customize theme: the header's place, contacts in a row, one per line or in two columns, links \
with or without https://, heading and entry styles, the color and gap of a part of an \
entry such as its keywords line, sizes, gaps and margins), and render_page shows a page as a picture, also as a waiting proposal would leave \
it. set_design with a section changes what only sections of that kind do. A node can be left \
out of one language of the resume with hide_in_language, in every version. To make a resume shorter, try density compact, the compact theme, a smaller \
section_gap or fit_to_one_page, and compare the pages. You never write directly: propose_changes sends typed changes (each with a title and a \
reason the person reads) which wait for the person's review in the app, unless they chose to \
apply changes automatically or to allow reading only. One proposal waits per resume: a new \
call replaces your own waiting proposal, unless it passes append: true to add to it, and while \
another agent's proposal waits yours is refused, so ask the person to review that one. \
get_proposal tells how the \
review of each change went and withdraw_proposal takes a proposal back. A version's own text \
(own_text: true in get_resume) keeps it from following the shared text; use_shared_text gives \
own texts back to the shared one, a field, a node or a whole version at a time, and with \
only_identical: true just the ones that repeat the shared text. Ids a waiting proposal \
creates exist once the person accepts; until then check_screening with proposal_id scores the \
resume as the proposal would leave it. To write a new resume, create_resume makes a blank one \
with the person's name, which propose_changes then fills. Use check_screening to see what an \
applicant tracking system would flag (each finding names the nodes it is about) and export_pdf \
to write a PDF.";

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
            agent: Arc::new(Mutex::new(String::new())),
            tool_router: Self::tool_router(),
        }
    }

    /// The client name the agent gave in `initialize`; empty when it gave none. The app words
    /// it for the person.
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
                let mut content = vec![ContentBlock::text(text)];
                if let Some(png) = output.image {
                    content.push(ContentBlock::image(BASE64.encode(png), "image/png"));
                }
                CallToolResult::success(content)
            }
            Err(error) => CallToolResult::error(vec![ContentBlock::text(error.text())]),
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
        description = "Reads a resume as it can be addressed: header, contacts, sections, entries, bullets and skills with their node ids and field names, and the versions with what each includes, its design (theme, accent, paper, density, font, fit to one page, the photo, and the theme's adjustments: header, contacts, links, headings, entries, the parts of an entry, sizes, gaps and margins, and what kinds of sections do differently) and how many pages it prints on, in the chosen version and language. Each text is {field, text}; its node is the id of the object that holds it, `own_text: true` marks a version's own text (with `same_as_shared: true` when it reads as the shared text does, so the version would lose nothing by following it), and each version lists how many own texts it has; `translated: false` marks a text shown in the main language because it has no translation. `job_post` is the read version's job post. `included` says whether the version shows a node; `hidden_in_languages` lists the languages that leave it out whatever the version. `section_id` reads one section alone; `plain_text: true` adds the version's plain text, which repeats every text."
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
        description = "Proposes changes to a resume. Nothing is written directly: the changes wait for the person's review in the app (or are applied at once when they chose automatic mode; refused in read-only mode). Each change has a short title and a reason. Kinds: set_field, set_dates, add_entry, add_bullet, add_item (skills, skill groups, spoken languages, list items, keywords), add_section, set_section_display (a section's items in a row or as bullets; a text block or a list also as a text), add_contact, set_contact (an email, phone, link or text contact's value, or its type), remove (also a contact), move, hide_in_version, show_in_version, hide_in_language, show_in_language (a section, entry, bullet, skill group or contact left out of one language of the resume in every version: a phone number or profile for one country only), create_version, set_design (theme, accent, paper, density, font, fit to one page, whether the photo shows, and the theme's adjustments, for the page or with `section` for one kind of section; list_designs has the values), add_language, set_primary_language, remove_language, rename_resume, use_shared_text (a version's own texts go back to the text every version shares: one field, a node with what is inside it, or the whole version; `only_identical` drops just the ones that repeat the shared text), rename_version, remove_version, move_version, set_job_post (the job post a version is matched against). A change that creates a node can give it a `ref` name, and later changes of the same proposal address it as `ref:<name>`; the answer lists the ids of created nodes. New content shows in the proposal's version only: use show_in_version for the others. A change may name its own `language`, so one proposal can write several translations; add a language with add_language (its `tag`) before writing in it. set_field writes the text every version shares; `own_to_version: true` writes the proposal's version's own text instead, and `version` (an id or `ref:`) writes the own text of another version, so one proposal can tailor several versions. One proposal waits per resume: a new call replaces your own waiting proposal, with all its changes, and the answer says so; `append: true` adds the changes to your waiting proposal instead (they may address its refs). While another agent's proposal for the resume waits, yours is refused: ask the person to accept or reject that one in the app. If one change cannot be read or is invalid the whole proposal is refused and the error names the change's index and field; `dry_run` checks the changes without keeping them. The ids in `created` exist once the person accepts; check_screening with the `proposal_id` scores the resume as the proposal would leave it."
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
        description = "Tells where one of your proposals stands: waiting for review, decided, replaced by a newer proposal of yours, or withdrawn. While it waits and once decided, `changes` gives each change's status: pending, accepted, rejected, or stale (the resume changed so it no longer applies, with the reason)."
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
        description = "Runs the screening check on a version: the number of pages, the score 0-100, the errors that block export, hints, and what passes. Each error and hint lists the `nodes` it is about (node and field, or a missing contact). For a version with a job post, `job_post` tells which of the post's keywords the version shows, which only hidden content has (with the nodes to show), which the resume lacks, and the words of the job's title the headline lacks. With `proposal_id`, one of your proposals waiting for review, it checks the resume as that proposal would leave it, so the score before and after can be told before the person decides; a version the proposal creates can be checked that way."
    )]
    async fn check_screening(
        &self,
        Parameters(args): Parameters<CheckScreeningArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run("check_screening", move |tools, agent| {
            tools.check_screening(agent, &args)
        })
        .await
    }

    #[tool(
        description = "Lists what a version's design can be, for set_design: every built-in theme with its id, name, a description of how it looks and what it suits, its fonts and whether they are serif, its header, heading and entry style and its own accent color; the accents, fonts, paper sizes and densities; what fit to one page does; and the adjustments of Customize theme (the header's place, the contacts' arrangement, separator and links, heading style and size, entry style and gap, bullet, the color and gap of a part of an entry (title, place, description, bullets, keywords line), text and name sizes, line height, section gap, margins) with their values and ranges, and how one kind of section is set apart."
    )]
    async fn list_designs(&self) -> Result<CallToolResult, ErrorData> {
        self.run("list_designs", |tools, _| tools.list_designs())
            .await
    }

    #[tool(
        description = "Draws one page of a version as the PDF prints it and returns it as a PNG image, with the number of pages and the version's design. With `proposal_id`, one of your proposals waiting for review, the page is drawn as the proposal would leave it, so a theme or density can be looked at before the person decides."
    )]
    async fn render_page(
        &self,
        Parameters(args): Parameters<RenderPageArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run("render_page", move |tools, agent| {
            tools.render_page(agent, &args)
        })
        .await
    }

    #[tool(
        description = "Writes the PDF of a version to the person's PDF folder (or the exports folder of the app's data) and returns its path. A file of the same name is never replaced: the PDF then gets a name with a number. Refused while the screening check has errors. Allowed when agents may only read: it does not change the resume."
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
