//! The tools, as plain functions of the workspace. The MCP layer ([`crate::handler`]) only
//! decodes arguments, runs these off the async threads and encodes what they return.

use std::path::PathBuf;
use std::sync::Arc;

use jiff::Timestamp;
use rg_model::{LangTag, NodeId};
use rg_session::{
    AgentMode, CreatedNode, ImportSource, LibraryItem, ProposalRequest, ProposalStatus,
    SessionError, Submission, Workspace, review_summary,
};
use serde_json::{Value, json};

use crate::activity::Activity;
use crate::args::{
    CheckScreeningArgs, CreateResumeArgs, ExportPdfArgs, GetResumeArgs, ImportTextArgs,
    ProposalArgs, ProposeChangesArgs, SearchVocabularyArgs,
};
use crate::describe::describe;
use crate::events::{ActivityEntry, AgentEvent, EventSink};

/// What a tool returns: the JSON the agent reads and the line the activity log keeps.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolOutput {
    /// The result.
    pub value: Value,
    /// "`get_resume` Senior", "propose 6 changes".
    pub summary: String,
}

/// Why a tool call failed, in words the agent can act on.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct ToolError(pub String);

impl From<SessionError> for ToolError {
    fn from(error: SessionError) -> Self {
        Self(error.to_string())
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

const DEFAULT_VOCABULARY_LIMIT: usize = 20;
const MAX_VOCABULARY_LIMIT: usize = 100;

/// The tools of the agent server, and the activity they leave.
pub struct Tools {
    workspace: Arc<Workspace>,
    activity: Arc<Activity>,
    events: EventSink,
    export_fallback: PathBuf,
}

impl Tools {
    /// Tools working on `workspace`. PDFs go to the settings' PDF folder, or to
    /// `export_fallback` when the settings name none.
    pub fn new(
        workspace: Arc<Workspace>,
        activity: Arc<Activity>,
        events: EventSink,
        export_fallback: PathBuf,
    ) -> Self {
        Self {
            workspace,
            activity,
            events,
            export_fallback,
        }
    }

    /// Records a call in the activity log, tells the app, and hands the result back.
    pub fn finish(&self, agent: &str, tool: &str, result: ToolResult) -> ToolResult {
        let summary = match &result {
            Ok(output) => output.summary.clone(),
            Err(error) => format!("{tool} failed: {error}"),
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
            ToolError(format!(
                "{what} {text:?} is not an id; use the ids that list_resumes and get_resume return"
            ))
        })
    }

    fn language(text: Option<&str>) -> Result<Option<LangTag>, ToolError> {
        text.map(|tag| {
            tag.trim().parse().map_err(|_| {
                ToolError(format!("{tag:?} is not a language tag such as en or pt-BR"))
            })
        })
        .transpose()
    }

    fn version_of(
        resume: &rg_model::Resume,
        version: Option<&str>,
    ) -> Result<rg_model::Version, ToolError> {
        match version {
            Some(text) => {
                let id = Self::id(text, "version_id")?;
                resume
                    .version(&id)
                    .cloned()
                    .ok_or_else(|| ToolError(format!("the resume has no version {id}")))
            }
            None => resume
                .versions
                .first()
                .cloned()
                .ok_or_else(|| ToolError("the resume has no version".to_owned())),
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
            Err(ToolError(format!(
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
                .map(|r| r.languages.all().map(|l| l.as_str().to_owned()).collect())
                .unwrap_or_default();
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
            value: json!({ "resumes": resumes }),
            summary,
        })
    }

    /// `get_resume`.
    pub fn get_resume(&self, args: &GetResumeArgs) -> ToolResult {
        let id = Self::id(&args.resume_id, "resume_id")?;
        let resume = self.workspace.resume_copy(&id)?;
        let version = Self::version_of(&resume, args.version_id.as_deref())?;
        let lang = Self::language_of(&resume, args.language.as_deref())?;
        let plain = self
            .workspace
            .plain_text_copy(&resume, &version.id, &lang)?;
        Ok(ToolOutput {
            value: describe(&resume, &version, &lang, &plain),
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
        let count = args.changes.len();
        let submission = self.workspace.submit_proposal(ProposalRequest {
            agent: agent.to_owned(),
            resume,
            version,
            language,
            changes: args.changes,
            note: args.note,
            dry_run: args.dry_run,
        })?;
        let plural = |n: usize| if n == 1 { "change" } else { "changes" };
        let (value, summary) = match submission {
            Submission::Pending {
                id,
                changes,
                replaced,
                created,
            } => {
                let replaced_note = replaced
                    .map(|old| {
                        format!(
                            " This proposal replaced your proposal {old}, which no longer waits."
                        )
                    })
                    .unwrap_or_default();
                let message = format!(
                    "{changes} {} waiting for review in the app. Nothing has changed in the \
                     resume yet; the ids in `created` exist once the person accepts. \
                     get_proposal tells how the review went.{replaced_note}",
                    plural(changes)
                );
                (
                    json!({
                        "status": "waiting_for_review",
                        "proposal_id": id,
                        "changes": changes,
                        "replaced_proposal": replaced,
                        "created": created_json(&created),
                        "message": message,
                    }),
                    format!("propose {changes} {}", plural(changes)),
                )
            }
            Submission::Applied { applied, created } => (
                json!({
                    "status": "applied",
                    "changes": applied.accepted,
                    "created": created_json(&created),
                    "message": format!(
                        "Applied {} {} as one undo step.",
                        applied.accepted,
                        plural(applied.accepted)
                    ),
                }),
                format!("propose {count} {}", plural(count)),
            ),
            Submission::Checked { changes, created } => (
                json!({
                    "status": "checked",
                    "changes": changes,
                    "created": created_json(&created),
                    "message": format!(
                        "All {changes} {} apply. Nothing was kept: send them again without \
                         dry_run to propose them. The ids in `created` will differ then.",
                        plural(changes)
                    ),
                }),
                format!("check {changes} {}", plural(changes)),
            ),
        };
        Ok(ToolOutput { value, summary })
    }

    /// `get_proposal`: where a proposal of this agent stands.
    pub fn get_proposal(&self, agent: &str, args: &ProposalArgs) -> ToolResult {
        let id = args.proposal_id;
        let status = self.workspace.proposal_status(agent, id).ok_or_else(|| {
            ToolError(format!(
                "there is no proposal {id} of yours; proposals are kept only while the app runs"
            ))
        })?;
        let value = match status {
            ProposalStatus::Waiting {
                changes,
                accepted,
                rejected,
            } => json!({
                "status": "waiting_for_review",
                "changes": changes,
                "accepted_so_far": accepted,
                "rejected_so_far": rejected,
            }),
            ProposalStatus::Decided { accepted, rejected } => json!({
                "status": "decided",
                "accepted": accepted,
                "rejected": rejected,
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
            value,
            summary: format!("get_proposal {id}"),
        })
    }

    /// `withdraw_proposal`: takes a waiting proposal of this agent out of the review.
    pub fn withdraw_proposal(&self, agent: &str, args: &ProposalArgs) -> ToolResult {
        let id = args.proposal_id;
        self.workspace.withdraw_proposal(agent, id).map_err(|_| {
            ToolError(format!(
                "proposal {id} is not one of yours waiting for review; get_proposal tells \
                     where it stands"
            ))
        })?;
        Ok(ToolOutput {
            value: json!({
                "status": "withdrawn",
                "message": "The proposal left the review. Nothing of it was applied.",
            }),
            summary: format!("withdraw proposal {id}"),
        })
    }

    /// `check_screening`.
    pub fn check_screening(&self, args: &CheckScreeningArgs) -> ToolResult {
        let id = Self::id(&args.resume_id, "resume_id")?;
        let resume = self.workspace.resume_copy(&id)?;
        let version = Self::version_of(&resume, args.version_id.as_deref())?;
        let lang = Self::language_of(&resume, args.language.as_deref())?;
        let report = self.workspace.check_copy(&resume, &version.id, &lang)?;
        let findings = |list: &[rg_check::Finding]| {
            list.iter()
                .map(|f| json!({ "title": f.title, "detail": f.detail }))
                .collect::<Vec<_>>()
        };
        Ok(ToolOutput {
            value: json!({
                "version": { "id": version.id, "name": version.name },
                "language": lang,
                "score": report.score,
                "ready_to_export": report.ready,
                "errors": findings(&report.errors),
                "hints": findings(&report.hints),
                "passed": report.passes.iter().map(|f| f.title.clone()).collect::<Vec<_>>(),
            }),
            summary: format!("check_screening {}", version.name),
        })
    }

    /// `export_pdf`: the PDF goes to the settings' PDF folder or a temporary export folder.
    pub fn export_pdf(&self, args: &ExportPdfArgs) -> ToolResult {
        let id = Self::id(&args.resume_id, "resume_id")?;
        let resume = self.workspace.resume_copy(&id)?;
        let version = Self::version_of(&resume, args.version_id.as_deref())?;
        let lang = Self::language_of(&resume, args.language.as_deref())?;
        let folder = self
            .workspace
            .settings()
            .export
            .pdf_folder
            .filter(|folder| !folder.trim().is_empty())
            .map_or_else(|| self.export_fallback.clone(), PathBuf::from);
        let path = self
            .workspace
            .export_pdf_copy(&resume, &version.id, &lang, &folder)?;
        Ok(ToolOutput {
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
            return Err(ToolError("the name is empty".to_owned()));
        }
        let Some(language) = Self::language(Some(&args.language))? else {
            return Err(ToolError("the language is missing".to_owned()));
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
            Some(&format!("Text from {agent}")),
            &mut |_| {},
        )?;
        let summary = review_summary(pending.draft.stats.sections, pending.draft.rows_to_check());
        (self.events)(AgentEvent::ImportCreated {
            id: pending.id.clone(),
            agent: agent.to_owned(),
        });
        let draft = &pending.draft.resume;
        let parsed = draft.versions.first().map(|version| {
            let lang = &draft.languages.primary;
            let plain = self
                .workspace
                .plain_text_copy(draft, &version.id, lang)
                .unwrap_or_default();
            describe(draft, version, lang, &plain)
        });
        let doubts: Vec<Value> = pending
            .draft
            .review
            .iter()
            .flat_map(|item| &item.doubts)
            .map(|doubt| json!({ "message": doubt.message, "detail": doubt.detail }))
            .collect();
        Ok(ToolOutput {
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
