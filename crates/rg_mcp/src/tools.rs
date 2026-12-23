//! The tools, as plain functions of the workspace. The MCP layer ([`crate::handler`]) only
//! decodes arguments, runs these off the async threads and encodes what they return.

use std::path::PathBuf;
use std::sync::Arc;

use jiff::Timestamp;
use rg_i18n::{tr, trf, trn};
use rg_model::{LangTag, NodeId};
use rg_session::{
    AgentMode, ChangeStatus, CreatedNode, Decision, ImportSource, LibraryItem, ProposalRequest,
    ProposalStatus, ProposedChange, SessionError, Submission, Workspace, design_options,
    design_state, review_summary,
};
use serde_json::{Value, json};

use crate::activity::Activity;
use crate::args::{
    CheckScreeningArgs, CreateResumeArgs, ExportPdfArgs, GetResumeArgs, ImportTextArgs,
    ProposalArgs, ProposeChangesArgs, RenderPageArgs, SearchVocabularyArgs,
};
use crate::describe::{describe, describe_section, field_name};
use crate::events::{ActivityEntry, AgentEvent, EventSink};

/// What a tool returns: the JSON the agent reads and the line the activity log keeps.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolOutput {
    /// The result.
    pub value: Value,
    /// The line of the activity log, for the person: "`get_resume` Senior", "Proposed 6
    /// changes".
    pub summary: String,
    /// A PNG the agent looks at, sent beside the result.
    pub image: Option<Vec<u8>>,
}

/// Why a tool call failed: in English words the agent can act on, and, for the activity log,
/// why in the person's words when the failure has them.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{text}")]
pub struct ToolError {
    text: String,
    reason: Option<String>,
}

impl ToolError {
    /// A failure of the agent's request, worded for the agent.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            reason: None,
        }
    }

    /// What the agent reads.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Why the call failed, as the activity log tells the person in the interface language.
    pub fn reason(&self) -> String {
        self.reason
            .clone()
            .unwrap_or_else(|| tr("the request did not fit the resume").into_owned())
    }
}

impl From<SessionError> for ToolError {
    fn from(error: SessionError) -> Self {
        Self {
            text: error.to_string(),
            reason: person_reason(&error),
        }
    }
}

/// Why a call failed in the person's words; `None` for an agent's request that does not fit
/// the resume, which the agent reads about and fixes.
fn person_reason(error: &SessionError) -> Option<String> {
    match error {
        SessionError::AgentsReadOnly => Some(tr("agents can only read").into_owned()),
        SessionError::ProposalWaiting(agent) => Some(trf(
            "a proposal from {agent} waits for review",
            &[("agent", agent)],
        )),
        SessionError::Op(_)
        | SessionError::Tag(_)
        | SessionError::UnknownVersion(_)
        | SessionError::UnknownNode(_)
        | SessionError::UnknownLanguage(_)
        | SessionError::NotApplicable(_)
        | SessionError::SectionExists(_)
        | SessionError::InvalidResume(_)
        | SessionError::InvalidChange { .. }
        | SessionError::StaleChange(_)
        | SessionError::UnknownImport(_)
        | SessionError::Resolve(_)
        | SessionError::Dates(_)
        | SessionError::NoProposal => None,
        other => Some(other.message()),
    }
}

/// The result of a tool.
pub type ToolResult = Result<ToolOutput, ToolError>;

/// The nodes a proposal creates, as the agent reads them.
fn created_json(created: &[CreatedNode]) -> Value {
    created
        .iter()
        .map(|node| {
            json!({
                "change": node.change,
                "kind": node.kind.name(),
                "id": node.id,
                "ref": node.reference,
            })
        })
        .collect()
}

/// Where each change of a proposal stands, as the agent reads it.
fn change_statuses_json(changes: &[ChangeStatus]) -> Value {
    changes
        .iter()
        .enumerate()
        .map(|(index, change)| {
            let status = match (change.decision, &change.stale) {
                (Decision::Accepted, _) => "accepted",
                (Decision::Rejected, _) => "rejected",
                (Decision::Pending, Some(_)) => "stale",
                (Decision::Pending, None) => "pending",
            };
            let mut value = json!({
                "change": index,
                "kind": change.kind.name(),
                "title": change.title,
                "status": status,
            });
            if let Some(reason) = &change.stale {
                value["reason"] = json!(reason);
            }
            value
        })
        .collect()
}

/// The activity line of a proposal for the person: what came of it, with how many changes.
fn proposal_line(submission: &Submission) -> String {
    let (count, line): (usize, fn(u64) -> String) = match submission {
        Submission::Pending { changes, .. } => (*changes, |count| {
            trn(
                count,
                "Proposed {count} change",
                "Proposed {count} changes",
                &[],
            )
        }),
        Submission::Applied { applied, .. } => (applied.accepted, |count| {
            trn(
                count,
                "Applied {count} change",
                "Applied {count} changes",
                &[],
            )
        }),
        Submission::Checked { changes, .. } => (*changes, |count| {
            trn(
                count,
                "Checked {count} change",
                "Checked {count} changes",
                &[],
            )
        }),
    };
    line(count as u64)
}

/// Reads the changes an agent sent. A change that cannot be read refuses them all, with its
/// index, its kind and, where it can be told, the field at fault.
fn read_changes(changes: Vec<Value>) -> Result<Vec<ProposedChange>, ToolError> {
    changes
        .into_iter()
        .enumerate()
        .map(|(index, value)| {
            serde_json::from_value::<ProposedChange>(value.clone()).map_err(|error| {
                let kind = value
                    .get("kind")
                    .and_then(Value::as_str)
                    .map_or_default(|kind| format!(" ({kind})"));
                let field =
                    field_at_fault(&value).map_or_default(|field| format!(" in field `{field}`"));
                ToolError::new(format!(
                    "change {index}{kind} cannot be read{field}: {error}. Nothing was proposed."
                ))
            })
        })
        .collect()
}

/// The field of a change that keeps it from being read. The title and the reason are at fault
/// when they are not texts; another field when the change reads without it, or when leaving it
/// out makes it the field that is missing. `None` when no single field is at fault, as when
/// one is missing or the kind is unknown.
fn field_at_fault(value: &Value) -> Option<String> {
    const OWN_TEXTS: [&str; 2] = ["title", "reason"];
    let object = value.as_object()?;
    if let Some(key) = OWN_TEXTS
        .iter()
        .find(|key| object.get(**key).is_some_and(|v| !v.is_string()))
    {
        return Some((*key).to_owned());
    }
    object
        .keys()
        .filter(|key| *key != "kind" && !OWN_TEXTS.contains(&key.as_str()))
        .find(|key| {
            let mut without = object.clone();
            without.remove(*key);
            match serde_json::from_value::<ProposedChange>(Value::Object(without)) {
                Ok(_) => true,
                Err(error) => error
                    .to_string()
                    .contains(&format!("missing field `{key}`")),
            }
        })
        .cloned()
}

/// The places a finding of the screening check points at: a text's node and field, a node, or
/// a contact the resume lacks.
fn finding_json(finding: &rg_check::Finding) -> Value {
    let targets: Vec<Value> = finding
        .targets
        .iter()
        .map(|target| match target {
            rg_check::Target::Field(field) => {
                json!({ "node": field.node, "field": field_name(field.field) })
            }
            rg_check::Target::Node(node) => json!({ "node": node }),
            rg_check::Target::NewContact(kind) => json!({ "missing_contact": kind }),
        })
        .collect();
    let mut value = json!({ "title": finding.title, "detail": finding.detail });
    if !targets.is_empty() {
        value["nodes"] = json!(targets);
    }
    value
}

/// How a version's job post matches it, as the Content tab shows: the keywords of the post the
/// version shows, the ones only content it hides has (with the nodes to show), the ones the
/// resume lacks and the ones the person set aside, and the words of the job's title the
/// headline lacks.
fn job_match_json(matched: &rg_check::KeywordMatch) -> Value {
    let keywords = |hits: &[rg_check::KeywordHit]| -> Vec<String> {
        hits.iter().map(|hit| hit.keyword.clone()).collect()
    };
    json!({
        "keywords_matched": matched.matched(),
        "keywords_total": matched.total(),
        "in_version": keywords(&matched.in_version),
        "hidden_in_version": matched.elsewhere.iter().map(|hit| json!({
            "keyword": hit.keyword,
            "nodes": hit.hidden_nodes,
        })).collect::<Vec<_>>(),
        "missing": keywords(&matched.missing),
        "ignored": keywords(&matched.ignored),
        "job_title": matched.title.job_title,
        "title_words_missing_in_headline": matched.title.missing,
    })
}

const DEFAULT_VOCABULARY_LIMIT: usize = 20;
/// The width of a page picture when the agent names none, in pixels: legible, and small
/// enough to send.
const DEFAULT_PAGE_WIDTH: u32 = 800;
const MAX_VOCABULARY_LIMIT: usize = 100;

/// The tools of the agent server, and the activity they leave.
pub struct Tools {
    workspace: Arc<Workspace>,
    activity: Arc<Activity>,
    events: EventSink,
}

impl Tools {
    /// Tools working on `workspace`. PDFs go to the settings' PDF folder, or to the exports
    /// folder of the data folder when the settings name none.
    pub fn new(workspace: Arc<Workspace>, activity: Arc<Activity>, events: EventSink) -> Self {
        Self {
            workspace,
            activity,
            events,
        }
    }

    /// Records a call in the activity log, tells the app, and hands the result back.
    pub fn finish(&self, agent: &str, tool: &str, result: ToolResult) -> ToolResult {
        let summary = match &result {
            Ok(output) => output.summary.clone(),
            Err(error) => trf(
                "{tool} failed: {error}",
                &[("tool", &tool), ("error", &error.reason())],
            ),
        };
        let entry = ActivityEntry {
            time: Timestamp::now(),
            agent: agent.to_owned(),
            tool: tool.to_owned(),
            summary,
        };
        self.activity.record(entry.clone());
        (self.events)(AgentEvent::Activity(entry));
        result
    }

    fn id(text: &str, what: &str) -> Result<NodeId, ToolError> {
        NodeId::parse(text.trim()).map_err(|_| {
            ToolError::new(format!(
                "{what} {text:?} is not an id; use the ids that list_resumes and get_resume return"
            ))
        })
    }

    fn language(text: Option<&str>) -> Result<Option<LangTag>, ToolError> {
        text.map(|tag| {
            tag.trim().parse().map_err(|_| {
                ToolError::new(format!("{tag:?} is not a language tag such as en or pt-BR"))
            })
        })
        .transpose()
    }

    /// The version `version` names in `resume`, else its first. A version a waiting proposal
    /// creates is named as such.
    fn version_of(
        &self,
        resume: &rg_model::Resume,
        version: Option<&str>,
    ) -> Result<rg_model::Version, ToolError> {
        match version {
            Some(text) => {
                let id = Self::id(text, "version_id")?;
                resume.version(&id).cloned().ok_or_else(|| {
                    match self.workspace.proposal_creating(&resume.id, &id) {
                        Some(proposal) => ToolError::new(format!(
                            "version {id} is in proposal {proposal}, waiting for review: it \
                             exists once the person accepts it. check_screening reads it with \
                             proposal_id {proposal}."
                        )),
                        None => ToolError::new(format!("the resume has no version {id}")),
                    }
                })
            }
            None => resume
                .versions
                .first()
                .cloned()
                .ok_or_else(|| ToolError::new("the resume has no version".to_owned())),
        }
    }

    fn language_of(
        resume: &rg_model::Resume,
        language: Option<&str>,
    ) -> Result<LangTag, ToolError> {
        let lang = Self::language(language)?.unwrap_or_else(|| resume.languages.primary.clone());
        if resume.languages.contains(&lang) {
            Ok(lang)
        } else {
            Err(ToolError::new(format!(
                "the resume has no language {lang}; it has {}",
                resume
                    .languages
                    .all()
                    .map(LangTag::as_str)
                    .collect::<Vec<_>>()
                    .join(", ")
            )))
        }
    }

    /// `list_resumes`: the library.
    pub fn list_resumes(&self) -> ToolResult {
        let mut resumes = Vec::new();
        for item in self.workspace.library()? {
            let LibraryItem::Resume(listing) = item else {
                continue;
            };
            let languages: Vec<String> = self
                .workspace
                .resume_copy(&listing.id)
                .map_or_default(|r| r.languages.all().map(|l| l.as_str().to_owned()).collect());
            resumes.push(json!({
                "id": listing.id,
                "name": listing.name,
                "archived": listing.archived,
                "versions": listing.versions.iter().map(|v| json!({
                    "id": v.id, "name": v.name, "score": v.score,
                })).collect::<Vec<_>>(),
                "languages": languages,
                "modified": listing.modified.to_string(),
            }));
        }
        let summary = format!("list_resumes ({})", resumes.len());
        Ok(ToolOutput {
            image: None,
            value: json!({ "resumes": resumes }),
            summary,
        })
    }

    /// `get_resume`: the whole resume, or one section; the plain text only when asked for.
    pub fn get_resume(&self, args: &GetResumeArgs) -> ToolResult {
        let id = Self::id(&args.resume_id, "resume_id")?;
        let resume = self.workspace.resume_copy(&id)?;
        let version = self.version_of(&resume, args.version_id.as_deref())?;
        let lang = Self::language_of(&resume, args.language.as_deref())?;
        let mut value = match args.section_id.as_deref() {
            Some(text) => {
                let section = Self::id(text, "section_id")?;
                describe_section(&resume, &version, &lang, &section)
                    .ok_or_else(|| ToolError::new(format!("the resume has no section {section}")))?
            }
            None => describe(&resume, &version, &lang),
        };
        if let Some(versions) = value.get_mut("versions").and_then(Value::as_array_mut) {
            for (summary, listed) in versions.iter_mut().zip(&resume.versions) {
                summary["pages"] = json!(self.workspace.pages_copy(&resume, &listed.id, &lang)?);
            }
        }
        if args.plain_text {
            let plain = self
                .workspace
                .plain_text_copy(&resume, &version.id, &lang)?;
            value["plain_text"] = json!(plain);
        }
        Ok(ToolOutput {
            image: None,
            value,
            summary: format!("get_resume {}", version.name),
        })
    }

    /// `search_vocabulary`.
    pub fn search_vocabulary(&self, args: &SearchVocabularyArgs) -> ToolResult {
        let limit = args
            .limit
            .unwrap_or(DEFAULT_VOCABULARY_LIMIT)
            .clamp(1, MAX_VOCABULARY_LIMIT);
        let terms = rg_check::search_vocabulary(&args.query, limit);
        Ok(ToolOutput {
            image: None,
            summary: format!("search_vocabulary {}", args.query.trim()),
            value: json!({ "terms": terms }),
        })
    }

    /// `propose_changes`: refused in read-only mode; waits for the person in "ask first" mode.
    pub fn propose_changes(&self, agent: &str, args: ProposeChangesArgs) -> ToolResult {
        let resume = Self::id(&args.resume_id, "resume_id")?;
        let version = args
            .version_id
            .as_deref()
            .map(|text| Self::id(text, "version_id"))
            .transpose()?;
        let language = Self::language(args.language.as_deref())?;
        let changes = read_changes(args.changes)?;
        let count = changes.len();
        let submission = self.workspace.submit_proposal(ProposalRequest {
            agent: agent.to_owned(),
            resume,
            version,
            language,
            changes,
            note: args.note,
            dry_run: args.dry_run,
            append: args.append,
        })?;
        let summary = proposal_line(&submission);
        let plural = |n: usize| if n == 1 { "change" } else { "changes" };
        let value = match submission {
            Submission::Pending {
                id,
                changes,
                replaced,
                appended,
                created,
            } => {
                let replaced_note = match (replaced, appended) {
                    (Some(old), _) => format!(
                        " This proposal replaced your proposal {old}, which no longer waits; \
                         send `append: true` to add to a waiting proposal instead."
                    ),
                    (None, true) => format!(
                        " The {count} new {} joined your waiting proposal {id}; `change` in \
                         `created` counts from the first change of this call.",
                        plural(count)
                    ),
                    (None, false) => String::new(),
                };
                let message = format!(
                    "{changes} {} waiting for review in the app. Nothing has changed in the \
                     resume yet; the ids in `created` exist once the person accepts, and \
                     check_screening with proposal_id {id} reads the resume as the proposal \
                     would leave it. get_proposal tells how the review went.{replaced_note}",
                    plural(changes)
                );
                json!({
                    "status": "waiting_for_review",
                    "proposal_id": id,
                    "changes": changes,
                    "replaced_proposal": replaced,
                    "created": created_json(&created),
                    "message": message,
                })
            }
            Submission::Applied { applied, created } => json!({
                "status": "applied",
                "changes": applied.accepted,
                "created": created_json(&created),
                "message": format!(
                    "Applied {} {} as one undo step.",
                    applied.accepted,
                    plural(applied.accepted)
                ),
            }),
            Submission::Checked { changes, created } => json!({
                "status": "checked",
                "changes": changes,
                "created": created_json(&created),
                "message": format!(
                    "All {changes} {} apply. Nothing was kept: send them again without \
                     dry_run to propose them. The ids in `created` will differ then.",
                    plural(changes)
                ),
            }),
        };
        Ok(ToolOutput {
            value,
            summary,
            image: None,
        })
    }

    /// `get_proposal`: where a proposal of this agent stands.
    pub fn get_proposal(&self, agent: &str, args: &ProposalArgs) -> ToolResult {
        let id = args.proposal_id;
        let status = self.workspace.proposal_status(agent, id).ok_or_else(|| {
            ToolError::new(format!(
                "there is no proposal {id} of yours; proposals are kept only while the app runs"
            ))
        })?;
        let (accepted, rejected) = status.decided();
        let value = match &status {
            ProposalStatus::Waiting { changes } => json!({
                "status": "waiting_for_review",
                "accepted_so_far": accepted,
                "rejected_so_far": rejected,
                "changes": change_statuses_json(changes),
            }),
            ProposalStatus::Decided { changes } => json!({
                "status": "decided",
                "accepted": accepted,
                "rejected": rejected,
                "changes": change_statuses_json(changes),
                "message": format!(
                    "The person applied {accepted} and left out {rejected}. Read the resume \
                     again with get_resume before proposing more."
                ),
            }),
            ProposalStatus::Replaced { by } => json!({
                "status": "replaced",
                "by": by,
                "message": format!("Your proposal {by} took its place."),
            }),
            ProposalStatus::Withdrawn => json!({ "status": "withdrawn" }),
        };
        Ok(ToolOutput {
            image: None,
            value,
            summary: format!("get_proposal {id}"),
        })
    }

    /// `withdraw_proposal`: takes a waiting proposal of this agent out of the review.
    pub fn withdraw_proposal(&self, agent: &str, args: &ProposalArgs) -> ToolResult {
        let id = args.proposal_id;
        self.workspace.withdraw_proposal(agent, id).map_err(|_| {
            ToolError::new(format!(
                "proposal {id} is not one of yours waiting for review; get_proposal tells \
                     where it stands"
            ))
        })?;
        Ok(ToolOutput {
            image: None,
            value: json!({
                "status": "withdrawn",
                "message": "The proposal left the review. Nothing of it was applied.",
            }),
            summary: trf("Withdrew proposal {id}", &[("id", &id)]),
        })
    }

    /// The resume and version `check_screening` and `render_page` read: as they are, or as
    /// waiting proposal `proposal` of `agent` would leave them.
    fn resume_to_read(
        &self,
        agent: &str,
        id: &NodeId,
        version: Option<&str>,
        proposal: Option<u64>,
    ) -> Result<(rg_model::Resume, rg_model::Version), ToolError> {
        let Some(proposal) = proposal else {
            let resume = self.workspace.resume_copy(id)?;
            let version = self.version_of(&resume, version)?;
            return Ok((resume, version));
        };
        let named = version;
        let (resume, version, _) = self
            .workspace
            .proposal_result(agent, proposal)
            .ok()
            .filter(|(resume, _, _)| &resume.id == id)
            .ok_or_else(|| {
                ToolError::new(format!(
                    "proposal {proposal} is not one of yours waiting for review for this \
                     resume; get_proposal tells where it stands"
                ))
            })?;
        let version = match named {
            Some(text) => self.version_of(&resume, Some(text))?,
            None => resume.version(&version).cloned().ok_or_else(|| {
                ToolError::new(format!("the proposal's version {version} is gone"))
            })?,
        };
        Ok((resume, version))
    }

    /// `check_screening`: on the resume as it is, or as a waiting proposal of this agent
    /// would leave it.
    pub fn check_screening(&self, agent: &str, args: &CheckScreeningArgs) -> ToolResult {
        let id = Self::id(&args.resume_id, "resume_id")?;
        let (resume, version) =
            self.resume_to_read(agent, &id, args.version_id.as_deref(), args.proposal_id)?;
        let lang = Self::language_of(&resume, args.language.as_deref())?;
        let report = self.workspace.check_copy(&resume, &version.id, &lang)?;
        let pages = self.workspace.pages_copy(&resume, &version.id, &lang)?;
        let findings =
            |list: &[rg_check::Finding]| list.iter().map(finding_json).collect::<Vec<_>>();
        let mut value = json!({
            "version": { "id": version.id, "name": version.name },
            "language": lang,
            "pages": pages,
            "score": report.score,
            "ready_to_export": report.ready,
            "errors": findings(&report.errors),
            "hints": findings(&report.hints),
            "passed": report.passes.iter().map(|f| f.title.clone()).collect::<Vec<_>>(),
        });
        if let Some(job) = &version.job {
            value["job_post"] =
                job_match_json(&rg_check::match_job(&job.text, &resume, &version.id, &lang));
        }
        if let Some(proposal) = args.proposal_id {
            value["proposal_id"] = json!(proposal);
            value["message"] = json!(format!(
                "The resume as proposal {proposal} would leave it, with every change that is not \
                 rejected. Nothing was applied."
            ));
        }
        Ok(ToolOutput {
            image: None,
            value,
            summary: format!("check_screening {}", version.name),
        })
    }

    /// `list_designs`: every theme with how it looks, and every other design setting's values.
    pub fn list_designs(&self) -> ToolResult {
        let options = design_options();
        Ok(ToolOutput {
            image: None,
            summary: format!("list_designs ({})", options.themes.len()),
            value: json!(options),
        })
    }

    /// `render_page`: a page of a version as the PDF prints it, as it is or as a waiting
    /// proposal of this agent would leave it.
    pub fn render_page(&self, agent: &str, args: &RenderPageArgs) -> ToolResult {
        let id = Self::id(&args.resume_id, "resume_id")?;
        let (resume, version) =
            self.resume_to_read(agent, &id, args.version_id.as_deref(), args.proposal_id)?;
        let lang = Self::language_of(&resume, args.language.as_deref())?;
        let page = args.page.unwrap_or(1);
        if page == 0 {
            return Err(ToolError::new("pages are counted from 1".to_owned()));
        }
        let width = args.width.unwrap_or(DEFAULT_PAGE_WIDTH);
        let picture =
            self.workspace
                .page_picture_copy(&resume, &version.id, &lang, page - 1, width)?;
        let mut value = json!({
            "version": { "id": version.id, "name": version.name },
            "language": lang,
            "page": page,
            "pages": picture.pages,
            "design": design_state(&version.design),
        });
        if let Some(proposal) = args.proposal_id {
            value["proposal_id"] = json!(proposal);
            value["message"] = json!(format!(
                "The page as proposal {proposal} would leave it. Nothing was applied."
            ));
        }
        Ok(ToolOutput {
            value,
            summary: format!(
                "render_page {}",
                trf(
                    "{version}, page {page}",
                    &[("version", &version.name), ("page", &page)]
                )
            ),
            image: Some(picture.png),
        })
    }

    /// `export_pdf`: the PDF goes to the settings' PDF folder or the data folder's exports, in
    /// every mode, under a free name.
    pub fn export_pdf(&self, args: &ExportPdfArgs) -> ToolResult {
        let id = Self::id(&args.resume_id, "resume_id")?;
        let resume = self.workspace.resume_copy(&id)?;
        let version = self.version_of(&resume, args.version_id.as_deref())?;
        let lang = Self::language_of(&resume, args.language.as_deref())?;
        let folder = self
            .workspace
            .settings()
            .export
            .pdf_folder
            .filter(|folder| !folder.trim().is_empty())
            .map_or_else(|| self.workspace.exports_folder(), PathBuf::from);
        let path = self
            .workspace
            .export_pdf_copy(&resume, &version.id, &lang, &folder)?;
        Ok(ToolOutput {
            image: None,
            value: json!({
                "path": path.display().to_string(),
                "version": { "id": version.id, "name": version.name },
                "language": lang,
            }),
            summary: format!("export_pdf {}", version.name),
        })
    }

    /// `create_resume`: a blank resume with the person's name, one language and one version;
    /// refused in read-only mode. Its content comes with `propose_changes`, so the person's
    /// mode decides whether it waits for review.
    pub fn create_resume(&self, agent: &str, args: &CreateResumeArgs) -> ToolResult {
        if self.workspace.settings().agents.mode == AgentMode::ReadOnly {
            return Err(SessionError::AgentsReadOnly.into());
        }
        let name = args.name.trim();
        if name.is_empty() {
            return Err(ToolError::new("the name is empty".to_owned()));
        }
        let Some(language) = Self::language(Some(&args.language))? else {
            return Err(ToolError::new("the language is missing".to_owned()));
        };
        let id = self.workspace.create_blank(name, &language)?;
        let resume = self.workspace.resume_copy(&id)?;
        (self.events)(AgentEvent::ResumeCreated {
            resume: id.clone(),
            agent: agent.to_owned(),
        });
        let version = resume
            .versions
            .first()
            .map(|v| json!({ "id": v.id, "name": v.name }));
        Ok(ToolOutput {
            image: None,
            value: json!({
                "resume_id": id,
                "version": version,
                "language": language,
                "message": "The resume is in the library with the name and nothing else. Fill it with propose_changes (add_section, add_entry, add_bullet, set_field); call get_resume for the ids of its parts.",
            }),
            summary: format!("create_resume {name}"),
        })
    }

    /// `import_text`: leaves a pending import for the person to review.
    pub fn import_text(&self, agent: &str, args: ImportTextArgs) -> ToolResult {
        if self.workspace.settings().agents.mode == AgentMode::ReadOnly {
            return Err(SessionError::AgentsReadOnly.into());
        }
        let pending = self.workspace.read_import(
            ImportSource::Text(args.text),
            Some(&trf(
                "Text from {agent}",
                &[("agent", &rg_session::agent_name(agent))],
            )),
            &mut |_| {},
        )?;
        let summary = review_summary(pending.draft.stats.sections, pending.draft.rows_to_check());
        (self.events)(AgentEvent::ImportCreated {
            id: pending.id.clone(),
            agent: agent.to_owned(),
        });
        let draft = &pending.draft.resume;
        let parsed = draft
            .versions
            .first()
            .map(|version| describe(draft, version, &draft.languages.primary));
        let doubts: Vec<Value> = pending
            .draft
            .review
            .iter()
            .flat_map(|item| &item.doubts)
            .map(|doubt| json!({ "message": doubt.message, "detail": doubt.detail }))
            .collect();
        Ok(ToolOutput {
            image: None,
            value: json!({
                "import_id": pending.id,
                "review": summary,
                "parsed": parsed,
                "doubts": doubts,
                "message": "The text waits as a pending import in the app's library for the person to review. No resume was created. `parsed` is what the import read, `doubts` what the person is asked to check.",
            }),
            summary: format!("import_text ({summary})"),
        })
    }
}
