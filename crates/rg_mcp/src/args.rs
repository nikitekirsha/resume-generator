//! The inputs of the tools. Their schemas are generated from these types, and the changes of
//! `propose_changes` are the types `rg_session` plans, so agents see the schema the core
//! validates.

use rg_session::ProposedChange;
use schemars::JsonSchema;
use serde::Deserialize;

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
    /// in the review. If one change does not apply, none is kept and the error names its index.
    pub changes: Vec<ProposedChange>,
    /// A note for the person about the whole proposal.
    #[serde(default)]
    pub note: Option<String>,
    /// True to only check the changes: each is validated against the resume as if applied, and
    /// nothing is kept or shown to the person. Allowed in read-only mode too.
    #[serde(default)]
    pub dry_run: bool,
}

/// Input of `get_proposal` and `withdraw_proposal`.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct ProposalArgs {
    /// The `proposal_id` that `propose_changes` returned.
    pub proposal_id: u64,
}

/// Input of `check_screening` and `export_pdf` (with a language).
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct CheckScreeningArgs {
    /// The resume's id from `list_resumes`.
    pub resume_id: String,
    /// The version to check; the first version when absent.
    #[serde(default)]
    pub version_id: Option<String>,
    /// The language to check, such as `en`; the main language when absent.
    #[serde(default)]
    pub language: Option<String>,
}

/// Input of `export_pdf`.
pub type ExportPdfArgs = CheckScreeningArgs;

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
