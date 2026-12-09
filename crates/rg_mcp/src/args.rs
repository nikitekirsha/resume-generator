//! The inputs of the tools. Their schemas are generated from these types, and the changes of
//! `propose_changes` are the types `rg_session` plans, so agents see the schema the core
//! validates.

use rg_session::ProposedChange;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

/// Input of `get_resume`.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct GetResumeArgs {
    /// The resume's id from `list_resumes`.
    pub resume_id: String,
    /// The version to read; the first version when absent.
    #[serde(default)]
    pub version_id: Option<String>,
    /// The language to read, such as `en`; the main language when absent.
    #[serde(default)]
    pub language: Option<String>,
    /// The id of one section to read alone, with its entries, bullets and skills; the whole
    /// resume when absent.
    #[serde(default)]
    pub section_id: Option<String>,
    /// True to add the plain text the version reads as, which repeats every text of the node
    /// tree; left out when absent.
    #[serde(default)]
    pub plain_text: bool,
}

/// Input of `search_vocabulary`.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct SearchVocabularyArgs {
    /// What to look for: the start of a term or of one of its words, such as `post`.
    pub query: String,
    /// How many terms to return at most; 20 when absent, never more than 100.
    #[serde(default)]
    pub limit: Option<usize>,
}

/// Input of `propose_changes`.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct ProposeChangesArgs {
    /// The resume's id from `list_resumes`.
    pub resume_id: String,
    /// The version the changes are for; the first version when absent. Text changes are shared
    /// by all versions unless a change asks for the version's own text; new content shows in
    /// this version only.
    #[serde(default)]
    pub version_id: Option<String>,
    /// The language the texts are written in; the main language when absent.
    #[serde(default)]
    pub language: Option<String>,
    /// The changes, in order. Each has a short `title` and a `reason`, which the person reads
    /// in the review. If one change cannot be read or does not apply, none is kept and the
    /// error names its index and, where it can, its field.
    #[schemars(with = "Vec<ProposedChange>")]
    pub changes: Vec<Value>,
    /// A note for the person about the whole proposal.
    #[serde(default)]
    pub note: Option<String>,
    /// True to only check the changes: each is validated against the resume as if applied, and
    /// nothing is kept or shown to the person. Allowed in read-only mode too.
    #[serde(default)]
    pub dry_run: bool,
    /// True to add the changes to your proposal for the resume that waits for review, after
    /// its changes (they may address its `ref:` names), instead of replacing it. Without a
    /// waiting proposal the changes make a new one.
    #[serde(default)]
    pub append: bool,
}

/// Input of `get_proposal` and `withdraw_proposal`.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct ProposalArgs {
    /// The `proposal_id` that `propose_changes` returned.
    pub proposal_id: u64,
}

/// Input of `check_screening`.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct CheckScreeningArgs {
    /// The resume's id from `list_resumes`.
    pub resume_id: String,
    /// The version to check; the first version when absent (the proposal's version with
    /// `proposal_id`).
    #[serde(default)]
    pub version_id: Option<String>,
    /// The language to check, such as `en`; the main language when absent.
    #[serde(default)]
    pub language: Option<String>,
    /// One of your proposals for the resume that waits for review: the check reads the resume
    /// as the proposal would leave it, so the score after it can be told before the person
    /// decides. A version the proposal creates can be checked this way.
    #[serde(default)]
    pub proposal_id: Option<u64>,
}

/// Input of `render_page`.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct RenderPageArgs {
    /// The resume's id from `list_resumes`.
    pub resume_id: String,
    /// The version to draw; the first version when absent (the proposal's version with
    /// `proposal_id`).
    #[serde(default)]
    pub version_id: Option<String>,
    /// The language to draw, such as `en`; the main language when absent.
    #[serde(default)]
    pub language: Option<String>,
    /// The page, counted from 1; the first when absent.
    #[serde(default)]
    pub page: Option<usize>,
    /// The picture's width in pixels, 200 to 1600; 800 when absent.
    #[serde(default)]
    pub width: Option<u32>,
    /// One of your proposals for the resume that waits for review: the page is drawn as the
    /// proposal would leave it, so a design can be seen before the person decides.
    #[serde(default)]
    pub proposal_id: Option<u64>,
}

/// Input of `export_pdf`.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct ExportPdfArgs {
    /// The resume's id from `list_resumes`.
    pub resume_id: String,
    /// The version to export; the first version when absent.
    #[serde(default)]
    pub version_id: Option<String>,
    /// The language to export, such as `en`; the main language when absent.
    #[serde(default)]
    pub language: Option<String>,
}

/// Input of `import_text`.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct ImportTextArgs {
    /// The text of a resume (a pasted CV, notes): headings, entries and bullets as plain text.
    pub text: String,
}

/// Input of `create_resume`.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct CreateResumeArgs {
    /// The person's name; it is the resume's name in the library too.
    pub name: String,
    /// The language the resume is written in, such as `en` or `pt-BR`.
    pub language: String,
}
