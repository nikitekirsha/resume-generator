//! Proposals of agents and their review.
//!
//! Agents never write to a document. A proposal is a list of planned changes for one version of
//! one resume. In "ask first" mode it waits in memory for the person, who accepts or rejects each
//! change or all of them; the accepted changes are then applied together as one undo step
//! ([`Intent::ApplyProposal`]). In "apply automatically" mode a proposal is accepted at once.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use jiff::Timestamp;
use rg_model::{FieldRef, LangTag, NodeId, Op, Resume, apply_all, resolve};
use rg_scene::{Document, Rect};

use rg_i18n::{tr, trf};

use crate::agent_names::agent_name;
use crate::blocks::BlockMap;
use crate::change_words;
use crate::design::{DesignRow, design_rows};
use crate::error::{Result, SessionError};
use crate::intent::Intent;
use crate::pipeline::{EditorAids, layout_version, load_images};
use crate::proposal::{ChangeKind, PlannedChange, ProposedChange, plan};
use crate::settings::AgentMode;
use crate::time::today;
use crate::workspace::Workspace;

/// An agent's request to change a resume.
#[derive(Debug, Clone, PartialEq)]
pub struct ProposalRequest {
    /// The agent's name, as it introduced itself.
    pub agent: String,
    /// The resume.
    pub resume: NodeId,
    /// The version the changes are for; the first version when absent.
    pub version: Option<NodeId>,
    /// The language texts are written in; the main language when absent.
    pub language: Option<LangTag>,
    /// The changes, in order.
    pub changes: Vec<ProposedChange>,
    /// A note for the person: what the proposal is about.
    pub note: Option<String>,
    /// Only checks the changes: they are planned and validated, and nothing is kept or applied.
    pub dry_run: bool,
    /// Adds the changes to the agent's waiting proposal for the resume, after its changes,
    /// instead of replacing it. Without a waiting proposal the changes make a new one.
    pub append: bool,
}

/// What the person decided about a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// Not decided yet.
    Pending,
    /// To be applied.
    Accepted,
    /// To be left out.
    Rejected,
}

#[derive(Debug, Clone)]
struct Stored {
    id: u64,
    agent: String,
    resume: NodeId,
    version: NodeId,
    lang: LangTag,
    note: Option<String>,
    created: Timestamp,
    changes: Vec<(PlannedChange, Decision)>,
    /// The nodes its changes create, by the `ref` names they were given.
    refs: HashMap<String, NodeId>,
    /// The changes rejected because a change they build on was rejected, not by the person,
    /// with the decision each had before: it comes back once that change is accepted again.
    cascaded: HashMap<usize, Decision>,
}

/// One change as the review shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeReview {
    /// Position in the proposal, from 0.
    pub index: usize,
    /// What it does.
    pub kind: ChangeKind,
    /// The agent's title.
    pub title: String,
    /// The agent's reason.
    pub reason: String,
    /// The version the review shows the change in: the one it is for, or the proposal's while
    /// that version is still to be created by the proposal.
    pub version: NodeId,
    /// That version's name.
    pub version_name: String,
    /// What kind of change it is, in words: "Design", "New version".
    pub label: String,
    /// What it changes, a line each: "Theme: Standard → Compact".
    pub details: Vec<String>,
    /// For a design change, whether the page can be drawn with the proposed design: its version
    /// exists already.
    pub shows_design: bool,
    /// What was decided.
    pub decision: Decision,
    /// Why the change cannot be accepted any more: the document changed under it.
    pub stale: Option<String>,
}

/// A pending proposal for review.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProposalReview {
    /// Identifies the proposal.
    pub id: u64,
    /// The agent's name.
    pub agent: String,
    /// The resume.
    pub resume: NodeId,
    /// The resume's title in the library.
    pub resume_name: String,
    /// The version the changes are for.
    pub version: NodeId,
    /// That version's name.
    pub version_name: String,
    /// The language of the texts.
    pub language: LangTag,
    /// The agent's note.
    pub note: Option<String>,
    /// When it arrived.
    pub created: Timestamp,
    /// The changes.
    pub changes: Vec<ChangeReview>,
}

/// A pending proposal in a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProposalSummary {
    /// Identifies the proposal.
    pub id: u64,
    /// The agent's name.
    pub agent: String,
    /// The resume.
    pub resume: NodeId,
    /// The version.
    pub version: NodeId,
    /// How many changes it has.
    pub changes: usize,
    /// When it arrived.
    pub created: Timestamp,
}

/// Changes that were applied to a resume.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Applied {
    /// How many changes were accepted.
    pub accepted: usize,
    /// How many the agent proposed.
    pub proposed: usize,
}

/// A node a change of a proposal creates. It exists once the change is applied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreatedNode {
    /// The change's index in the proposal, from 0.
    pub change: usize,
    /// What the change does.
    pub kind: ChangeKind,
    /// The new node's id.
    pub id: NodeId,
    /// The name the change gave it with `ref`.
    pub reference: Option<String>,
}

/// What an agent's proposal came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Submission {
    /// It waits for the person in the app.
    Pending {
        /// Identifies the proposal.
        id: u64,
        /// How many changes it has.
        changes: usize,
        /// The proposal of the same agent for the resume it replaced, which no longer waits.
        replaced: Option<u64>,
        /// Whether the changes were added to the agent's waiting proposal, which kept its id.
        appended: bool,
        /// The nodes its changes create.
        created: Vec<CreatedNode>,
    },
    /// It was applied at once ("apply automatically").
    Applied {
        /// What was applied.
        applied: Applied,
        /// The nodes its changes created.
        created: Vec<CreatedNode>,
    },
    /// It was only checked: every change applies, and nothing was kept.
    Checked {
        /// How many changes it has.
        changes: usize,
        /// The nodes its changes would create; the ids are not kept.
        created: Vec<CreatedNode>,
    },
}

/// Where one change of a proposal stands, as its agent can ask.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeStatus {
    /// What the change does.
    pub kind: ChangeKind,
    /// The agent's title.
    pub title: String,
    /// What the person decided so far.
    pub decision: Decision,
    /// Why the change can no longer be accepted: the resume changed under it while it waited,
    /// or the resume left the library and the proposal ended with it.
    pub stale: Option<String>,
}

/// Where a proposal stands, as its agent can ask.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProposalStatus {
    /// It waits for the person; some changes may be decided already.
    Waiting {
        /// Each change, in order.
        changes: Vec<ChangeStatus>,
    },
    /// The person decided every change; the accepted ones were applied, if any.
    Decided {
        /// Each change, in order.
        changes: Vec<ChangeStatus>,
    },
    /// A newer proposal of the same agent for the resume took its place.
    Replaced {
        /// The newer proposal.
        by: u64,
    },
    /// Its agent withdrew it.
    Withdrawn,
}

/// What a decision of the review did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewOutcome {
    /// Set when the last change was decided and some were accepted: they are applied.
    pub applied: Option<Applied>,
    /// The proposal as it stands; `None` once every change is decided.
    pub review: Option<ProposalReview>,
}

/// Something that happened to proposals, for the interface and the agent activity log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProposalEvent {
    /// A proposal is waiting for review.
    Arrived {
        /// The resume.
        resume: NodeId,
        /// The agent.
        agent: String,
        /// The version.
        version: NodeId,
        /// How many changes.
        changes: usize,
    },
    /// A pending proposal was replaced by a newer one, or some of its changes were decided.
    Updated {
        /// The resume.
        resume: NodeId,
        /// The agent.
        agent: String,
        /// The version.
        version: NodeId,
        /// How many changes it has now.
        changes: usize,
    },
    /// Every change of a proposal was decided (or the proposal was applied at once).
    Resolved {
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
    /// An agent withdrew its pending proposal.
    Withdrawn {
        /// The resume.
        resume: NodeId,
        /// The agent.
        agent: String,
        /// The version.
        version: NodeId,
    },
    /// An agent's accepted changes changed a resume; an open editor reloads its views.
    ResumeChanged {
        /// The resume.
        resume: NodeId,
        /// Its document revision in the open session.
        revision: u64,
    },
}

/// Receives [`ProposalEvent`]s; called on the thread that caused them.
pub type ProposalListener = Arc<dyn Fn(&ProposalEvent) + Send + Sync>;

/// Identifies a listener for [`Workspace::unsubscribe_proposals`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Subscription(u64);

#[derive(Default)]
struct State {
    next_id: u64,
    by_resume: HashMap<NodeId, Stored>,
    /// How the proposals that no longer wait ended, by id, with their agents.
    ended: HashMap<u64, (String, ProposalStatus)>,
}

/// Changes planned to be added to a waiting proposal.
struct Appended {
    planned: Vec<PlannedChange>,
    /// Every ref of the proposal with the added changes': the waiting ones' and the new ones.
    refs: HashMap<String, NodeId>,
    note: Option<String>,
    created: Vec<CreatedNode>,
}

/// The pending proposals of a workspace and who listens to them.
#[derive(Default)]
pub(crate) struct Proposals {
    state: Mutex<State>,
    listeners: Mutex<Vec<(u64, ProposalListener)>>,
    next_listener: Mutex<u64>,
}

impl Proposals {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes over the proposals of `other`, whose library moved to this workspace's folder.
    pub(crate) fn take_from(&self, other: &Self) {
        let taken = std::mem::take(&mut *other.state());
        *self.state() = taken;
    }

    fn emit(&self, events: &[ProposalEvent]) {
        let listeners: Vec<ProposalListener> = self
            .listeners
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .map(|(_, listener)| Arc::clone(listener))
            .collect();
        for event in events {
            for listener in &listeners {
                listener(event);
            }
        }
    }
}

/// How the page marks a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// A new block: green.
    Added,
    /// A block with a changed text: green.
    Changed,
    /// A block that goes: red.
    Removed,
    /// A block that moves.
    Moved,
    /// A change with no block on the page: a theme, a new version, a node hidden in another
    /// version.
    Other,
}

/// Where the review shows a change on the page of a version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    /// Marked on its blocks.
    Blocks,
    /// In a card at the top of the page: the change has no block on it, like a design or a new
    /// version.
    Card,
    /// In another version, which the review opens to show it.
    OtherVersion,
}

/// A block of a change on a page, in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarkRect {
    /// Zero-based page index.
    pub page: usize,
    /// The block across the text column.
    pub rect: Rect,
}

/// How one change shows on the page.
#[derive(Debug, Clone, PartialEq)]
pub struct ChangeMark {
    /// The change's index in the proposal.
    pub index: usize,
    /// How to mark it.
    pub mark: Mark,
    /// Its blocks; empty for a change without one.
    pub rects: Vec<MarkRect>,
    /// Where the review shows it on this page.
    pub place: Placement,
}

/// The page of a proposal under review.
#[derive(Debug, Clone, PartialEq)]
pub struct ProposalPage {
    /// The proposal.
    pub review: ProposalReview,
    /// The version the page is laid out for.
    pub version: NodeId,
    /// Every setting of the design the page is drawn with, when that is the proposed design of
    /// a change waiting for a decision.
    pub proposed_design: Option<Vec<DesignRow>>,
    /// The page laid out with the proposal's additions and edits applied and its removals
    /// still present.
    pub document: Document,
    /// Pages, words and whether fit to one page succeeded for that layout.
    pub pages: usize,
    /// How each change shows on it.
    pub marks: Vec<ChangeMark>,
}

fn mark_of(kind: ChangeKind, in_open_version: bool) -> Mark {
    match kind {
        ChangeKind::SetField
        | ChangeKind::SetDates
        | ChangeKind::SetContact
        | ChangeKind::SetSectionDisplay => Mark::Changed,
        ChangeKind::UseSharedText if in_open_version => Mark::Changed,
        ChangeKind::AddEntry
        | ChangeKind::AddBullet
        | ChangeKind::AddContact
        | ChangeKind::AddSection
        | ChangeKind::AddItem => Mark::Added,
        ChangeKind::Remove => Mark::Removed,
        ChangeKind::Move => Mark::Moved,
        ChangeKind::HideInVersion if in_open_version => Mark::Removed,
        ChangeKind::ShowInVersion if in_open_version => Mark::Added,
        ChangeKind::HideInVersion
        | ChangeKind::ShowInVersion
        | ChangeKind::CreateVersion
        | ChangeKind::SetDesign
        | ChangeKind::AddLanguage
        | ChangeKind::SetPrimaryLanguage
        | ChangeKind::RenameResume
        | ChangeKind::UseSharedText
        | ChangeKind::RenameVersion
        | ChangeKind::RemoveVersion
        | ChangeKind::MoveVersion
        | ChangeKind::SetJobPost
        | ChangeKind::RemoveLanguage
        | ChangeKind::HideInLanguage
        | ChangeKind::ShowInLanguage => Mark::Other,
    }
}

/// The field a change sets the text of, when it sets exactly one.
fn edited_field(ops: &[Op]) -> Option<&FieldRef> {
    let mut fields = ops.iter().filter_map(|op| match op {
        Op::SetText { field, .. } => Some(field),
        _ => None,
    });
    let field = fields.next()?;
    fields.all(|other| other == field).then_some(field)
}

/// Whether the preview applies the change: removals stay on the page, and a new version would
/// not show on it. A design shows while its change is looked at or once it is accepted.
fn previewed(kind: ChangeKind, in_open_version: bool) -> bool {
    match kind {
        ChangeKind::SetField
        | ChangeKind::AddEntry
        | ChangeKind::AddBullet
        | ChangeKind::Move
        | ChangeKind::SetDates
        | ChangeKind::AddContact
        | ChangeKind::AddSection
        | ChangeKind::AddItem
        | ChangeKind::SetContact
        | ChangeKind::SetSectionDisplay => true,
        ChangeKind::ShowInVersion | ChangeKind::UseSharedText => in_open_version,
        ChangeKind::Remove
        | ChangeKind::HideInVersion
        | ChangeKind::CreateVersion
        | ChangeKind::SetDesign
        | ChangeKind::AddLanguage
        | ChangeKind::SetPrimaryLanguage
        | ChangeKind::RenameResume
        | ChangeKind::RenameVersion
        | ChangeKind::RemoveVersion
        | ChangeKind::MoveVersion
        | ChangeKind::SetJobPost
        | ChangeKind::RemoveLanguage
        | ChangeKind::HideInLanguage
        | ChangeKind::ShowInLanguage => false,
    }
}

/// The nodes `planned` changes create, with the refs the agent gave them.
fn created_nodes(planned: &[PlannedChange], references: Vec<Option<String>>) -> Vec<CreatedNode> {
    planned
        .iter()
        .zip(references)
        .enumerate()
        .filter_map(|(change, (planned, reference))| {
            planned.created.clone().map(|id| CreatedNode {
                change,
                kind: planned.kind,
                id,
                reference: reference.map(|r| r.trim().to_owned()),
            })
        })
        .collect()
}

impl ProposalStatus {
    /// How many changes the person accepted and rejected so far, in that order.
    pub fn decided(&self) -> (usize, usize) {
        let changes = match self {
            Self::Waiting { changes } | Self::Decided { changes } => changes.as_slice(),
            Self::Replaced { .. } | Self::Withdrawn => &[],
        };
        let count = |wanted| changes.iter().filter(|c| c.decision == wanted).count();
        (count(Decision::Accepted), count(Decision::Rejected))
    }
}

/// The status of each change of `stored`, with why it no longer applies when that is known.
fn change_statuses(stored: &Stored, stale: Option<Vec<Option<Stale>>>) -> Vec<ChangeStatus> {
    let mut stale = stale.map(Vec::into_iter);
    stored
        .changes
        .iter()
        .map(|(change, decision)| ChangeStatus {
            kind: change.kind,
            title: change.title.clone(),
            decision: *decision,
            stale: stale
                .as_mut()
                .and_then(Iterator::next)
                .flatten()
                .map(|stale| stale.for_agent(&stored.changes)),
        })
        .collect()
}

/// `current` with the changes of `changes` that are not rejected and still apply, in order.
fn with_changes(current: &Resume, changes: &[(PlannedChange, Decision)]) -> Resume {
    let mut document = current.clone();
    for (change, decision) in changes {
        if *decision == Decision::Rejected {
            continue;
        }
        let mut trial = document.clone();
        if apply_all(&mut trial, change.ops.clone()).is_ok() {
            document = trial;
        }
    }
    document
}

/// The version a proposal is for: the one it names, else the waiting proposal's it is appended
/// to, else the resume's first. An appended proposal cannot name another version.
fn proposal_version(
    named: Option<NodeId>,
    appending: Option<&Stored>,
    resume: &Resume,
) -> Result<NodeId> {
    match (named, appending) {
        (Some(version), Some(waiting)) if version != waiting.version => {
            Err(SessionError::NotApplicable(format!(
                "your waiting proposal {} is for version {}; append changes for that version, \
                 or name another version on each change",
                waiting.id, waiting.version
            )))
        }
        (Some(version), _) => Ok(version),
        (None, Some(waiting)) => Ok(waiting.version.clone()),
        (None, None) => resume
            .versions
            .first()
            .map(|v| v.id.clone())
            .ok_or_else(|| SessionError::NotApplicable("the resume has no version".into())),
    }
}

/// Why a change that is not rejected no longer applies.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Stale {
    /// It builds on the change at this index, which the person rejected: it adds to what that
    /// change creates.
    NeedsRejected(usize),
    /// The resume changed since the change was proposed; the error says what is missing.
    ResumeChanged(String),
}

impl Stale {
    /// The reason in words for the agent, which names changes by their index.
    fn for_agent(&self, changes: &[(PlannedChange, Decision)]) -> String {
        match self {
            Self::NeedsRejected(index) => format!(
                "it depends on change {index} ({:?}), which the person rejected",
                title_of(changes, *index)
            ),
            Self::ResumeChanged(error) => format!("the resume changed since: {error}"),
        }
    }

    /// The reason in words for the person, who knows changes by their titles.
    fn for_person(&self, changes: &[(PlannedChange, Decision)]) -> String {
        match self {
            Self::NeedsRejected(index) => trf(
                "Depends on \"{title}\", which you rejected",
                &[("title", &title_of(changes, *index))],
            ),
            Self::ResumeChanged(_) => {
                tr("The resume changed since this was proposed, so it no longer applies")
                    .into_owned()
            }
        }
    }
}

fn title_of(changes: &[(PlannedChange, Decision)], index: usize) -> &str {
    changes
        .get(index)
        .map_or_default(|(change, _)| change.title.as_str())
}

/// Which changes of a proposal no longer apply to `current`, and why: each undecided or
/// accepted change is tried in order on a copy, after the ones before it; a rejected change is
/// not tried.
fn staleness(current: &Resume, changes: &[(PlannedChange, Decision)]) -> Vec<Option<Stale>> {
    let mut document = current.clone();
    let mut found: Vec<Option<Stale>> = Vec::with_capacity(changes.len());
    for (index, (change, decision)) in changes.iter().enumerate() {
        if *decision == Decision::Rejected {
            found.push(None);
            continue;
        }
        let mut trial = document.clone();
        match apply_all(&mut trial, change.ops.clone()) {
            Ok(_) => {
                document = trial;
                found.push(None);
            }
            Err(error) => found.push(Some(
                rejected_root(&document, changes, &found, index).map_or_else(
                    || Stale::ResumeChanged(error.to_string()),
                    Stale::NeedsRejected,
                ),
            )),
        }
    }
    found
}

/// The rejected change that change `index` builds on: the changes before it that are left out
/// (rejected, or stale as `found` says) are brought back one by one onto `document`, and the
/// one after which change `index` applies is it, or the rejected change that one builds on.
/// `None` when the change does not apply even so: the resume changed under it.
fn rejected_root(
    document: &Resume,
    changes: &[(PlannedChange, Decision)],
    found: &[Option<Stale>],
    index: usize,
) -> Option<usize> {
    let ops = &changes.get(index)?.0.ops;
    let mut restored = document.clone();
    for (earlier, ((change, decision), stale)) in changes.iter().zip(found).enumerate() {
        let left_out = *decision == Decision::Rejected || stale.is_some();
        if !left_out || apply_all(&mut restored, change.ops.clone()).is_err() {
            continue;
        }
        if apply_all(&mut restored.clone(), ops.clone()).is_ok() {
            return match stale {
                None => Some(earlier),
                Some(Stale::NeedsRejected(root)) => Some(*root),
                Some(Stale::ResumeChanged(_)) => None,
            };
        }
    }
    None
}

/// Rejects the undecided and accepted changes that build on a rejected one: without it they
/// cannot apply, so they go with it. A change rejected this way earlier gets its decision back
/// first, so it stays rejected only while what it builds on is.
fn reject_dependents(current: &Resume, stored: &mut Stored) {
    for (index, before) in stored.cascaded.drain() {
        if let Some((_, decision)) = stored.changes.get_mut(index) {
            *decision = before;
        }
    }
    let stale = staleness(current, &stored.changes);
    for (index, ((_, decision), stale)) in stored.changes.iter_mut().zip(stale).enumerate() {
        if matches!(stale, Some(Stale::NeedsRejected(_))) {
            stored.cascaded.insert(index, *decision);
            *decision = Decision::Rejected;
        }
    }
}

/// Settles the decisions of `stored` after one was made: the cascade of rejections follows,
/// and once nothing waits for a decision the accepted changes are checked against `current`.
/// `Ok(true)` when the proposal is decided and can be applied; a stale accepted change is
/// refused as [`refuse_stale_accepted`] says.
fn settle(current: &Resume, stored: &mut Stored) -> Result<bool> {
    reject_dependents(current, stored);
    if stored
        .changes
        .iter()
        .any(|(_, decision)| *decision == Decision::Pending)
    {
        return Ok(false);
    }
    refuse_stale_accepted(current, stored)?;
    Ok(true)
}

/// Refuses to apply `stored` when an accepted change of it no longer applies to `current`
/// (the resume changed after it was accepted): the error names the first one, and those
/// changes wait for a decision again, so the person can reject them and apply the rest.
/// Every other decision stays.
fn refuse_stale_accepted(current: &Resume, stored: &mut Stored) -> Result<()> {
    let stale: Vec<usize> = staleness(current, &stored.changes)
        .into_iter()
        .enumerate()
        .filter(|(index, stale)| stale.is_some() && stored.changes[*index].1 == Decision::Accepted)
        .map(|(index, _)| index)
        .collect();
    let Some(first) = stale.first() else {
        return Ok(());
    };
    let error = SessionError::StaleChange(trf(
        "\"{title}\" no longer applies: the resume changed after you accepted it. Nothing was applied; reject it to apply the other changes.",
        &[("title", &title_of(&stored.changes, *first))],
    ));
    for index in stale {
        stored.changes[index].1 = Decision::Pending;
    }
    Err(error)
}

impl Workspace {
    /// Calls `listener` for every proposal event until [`Workspace::unsubscribe_proposals`].
    pub fn subscribe_proposals(&self, listener: ProposalListener) -> Subscription {
        let proposals = &self.agents.proposals;
        let mut next = proposals
            .next_listener
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *next += 1;
        proposals
            .listeners
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((*next, listener));
        Subscription(*next)
    }

    /// Stops calling a listener.
    pub fn unsubscribe_proposals(&self, subscription: Subscription) {
        self.agents
            .proposals
            .listeners
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|(id, _)| *id != subscription.0);
    }

    /// Takes an agent's proposal. Every change is planned and validated first; if one does not
    /// apply the whole proposal is refused and nothing is kept. Then, by the agent mode of the
    /// settings: "ask first" keeps it for review (a pending proposal of the same agent for the
    /// resume is replaced; one of another agent refuses this one), "apply automatically"
    /// applies it as one undo step, "read-only" refuses it.
    pub fn submit_proposal(&self, request: ProposalRequest) -> Result<Submission> {
        let mode = self.settings().agents.mode;
        if mode == AgentMode::ReadOnly && !request.dry_run {
            return Err(SessionError::AgentsReadOnly);
        }
        if request.changes.is_empty() {
            return Err(SessionError::NotApplicable(
                "the proposal has no changes".to_owned(),
            ));
        }
        let resume = self.resume_copy(&request.resume)?;
        let appending = if request.append && mode == AgentMode::AskFirst {
            self.stored_for(&request.resume)
                .filter(|stored| stored.agent == request.agent)
        } else {
            None
        };
        let version = proposal_version(request.version, appending.as_ref(), &resume)?;
        let lang = request
            .language
            .unwrap_or_else(|| resume.languages.primary.clone());
        let now = self.clock.now();
        let references: Vec<Option<String>> = request
            .changes
            .iter()
            .map(|change| change.reference.clone())
            .collect();
        // Appended changes are planned after the waiting ones and may address what they create.
        let (base, refs) = match &appending {
            Some(waiting) => (
                with_changes(&resume, &waiting.changes),
                waiting.refs.clone(),
            ),
            None => (resume, HashMap::new()),
        };
        let (planned, refs) = plan(
            &base,
            &version,
            &lang,
            today(now),
            self.ids.clone(),
            refs,
            request.changes,
        )?;
        let created = created_nodes(&planned, references);
        if request.dry_run {
            return Ok(Submission::Checked {
                changes: planned.len(),
                created,
            });
        }
        let note = request.note.filter(|n| !n.trim().is_empty());
        if let Some(waiting) = appending {
            let added = Appended {
                planned,
                refs,
                note,
                created,
            };
            return self.append_for_review(&waiting, added);
        }
        let mut stored = Stored {
            id: 0,
            agent: request.agent,
            resume: request.resume,
            version,
            lang,
            note,
            created: now,
            changes: planned
                .into_iter()
                .map(|c| (c, Decision::Pending))
                .collect(),
            refs,
            cascaded: HashMap::new(),
        };
        if mode == AgentMode::ApplyAutomatically {
            for (_, decision) in &mut stored.changes {
                *decision = Decision::Accepted;
            }
            let applied = self.apply_stored(&stored)?;
            return Ok(Submission::Applied {
                applied: applied.unwrap_or(Applied {
                    accepted: 0,
                    proposed: stored.changes.len(),
                }),
                created,
            });
        }
        self.keep_for_review(stored, created)
    }

    /// Adds changes planned after `planned_on`, the agent's waiting proposal as it was read, to
    /// that proposal as it is stored now, keeping the decisions the person made meanwhile.
    /// Refused when the proposal stopped waiting or got other changes since it was read.
    fn append_for_review(&self, planned_on: &Stored, added: Appended) -> Result<Submission> {
        let proposals = &self.agents.proposals;
        let (event, submission) = {
            let mut state = proposals.state();
            let stored = state
                .by_resume
                .get_mut(&planned_on.resume)
                .filter(|stored| stored.id == planned_on.id && stored.agent == planned_on.agent)
                .ok_or_else(|| {
                    SessionError::NotApplicable(format!(
                        "your proposal {} stopped waiting while these changes were planned; \
                         get_proposal tells how it ended, then propose them again",
                        planned_on.id
                    ))
                })?;
            if stored.changes.len() != planned_on.changes.len() {
                return Err(SessionError::NotApplicable(format!(
                    "your proposal {} got other changes while these were planned; propose \
                     them again",
                    planned_on.id
                )));
            }
            stored.changes.extend(
                added
                    .planned
                    .into_iter()
                    .map(|change| (change, Decision::Pending)),
            );
            stored.refs = added.refs;
            if added.note.is_some() {
                stored.note = added.note;
            }
            let changes = stored.changes.len();
            (
                ProposalEvent::Updated {
                    resume: stored.resume.clone(),
                    agent: stored.agent.clone(),
                    version: stored.version.clone(),
                    changes,
                },
                Submission::Pending {
                    id: stored.id,
                    changes,
                    replaced: None,
                    appended: true,
                    created: added.created,
                },
            )
        };
        proposals.emit(&[event]);
        Ok(submission)
    }

    /// Keeps `stored` for the person's review in place of its agent's pending proposal for the
    /// resume, if there is one.
    fn keep_for_review(&self, mut stored: Stored, created: Vec<CreatedNode>) -> Result<Submission> {
        let proposals = &self.agents.proposals;
        let (event, submission) = {
            let mut state = proposals.state();
            let replaced = match state.by_resume.get(&stored.resume) {
                Some(old) if old.agent != stored.agent => {
                    return Err(SessionError::ProposalWaiting(agent_name(&old.agent)));
                }
                Some(old) => Some(old.id),
                None => None,
            };
            state.next_id += 1;
            stored.id = state.next_id;
            if let Some(old) = replaced {
                let ended = (
                    stored.agent.clone(),
                    ProposalStatus::Replaced { by: stored.id },
                );
                state.ended.insert(old, ended);
            }
            let (id, changes) = (stored.id, stored.changes.len());
            let (resume, agent, version) = (
                stored.resume.clone(),
                stored.agent.clone(),
                stored.version.clone(),
            );
            state.by_resume.insert(stored.resume.clone(), stored);
            let event = if replaced.is_some() {
                ProposalEvent::Updated {
                    resume,
                    agent,
                    version,
                    changes,
                }
            } else {
                ProposalEvent::Arrived {
                    resume,
                    agent,
                    version,
                    changes,
                }
            };
            (
                event,
                Submission::Pending {
                    id,
                    changes,
                    replaced,
                    appended: false,
                    created,
                },
            )
        };
        proposals.emit(&[event]);
        Ok(submission)
    }

    /// The pending proposals of all resumes, oldest first.
    pub fn pending_proposals(&self) -> Vec<ProposalSummary> {
        let mut list: Vec<ProposalSummary> = self
            .agents
            .proposals
            .state()
            .by_resume
            .values()
            .map(|stored| ProposalSummary {
                id: stored.id,
                agent: stored.agent.clone(),
                resume: stored.resume.clone(),
                version: stored.version.clone(),
                changes: stored.changes.len(),
                created: stored.created,
            })
            .collect();
        list.sort_by_key(|summary| summary.id);
        list
    }

    /// Where proposal `id` of `agent` stands; `None` for a proposal this agent did not make
    /// while the app ran.
    pub fn proposal_status(&self, agent: &str, id: u64) -> Option<ProposalStatus> {
        if let Some(stored) = self.waiting_of(agent, id) {
            let stale = self
                .resume_copy(&stored.resume)
                .ok()
                .map(|current| staleness(&current, &stored.changes));
            return Some(ProposalStatus::Waiting {
                changes: change_statuses(&stored, stale),
            });
        }
        self.agents
            .proposals
            .state()
            .ended
            .get(&id)
            .filter(|(owner, _)| owner == agent)
            .map(|(_, status)| status.clone())
    }

    /// The waiting proposal `id` of `agent`.
    fn waiting_of(&self, agent: &str, id: u64) -> Option<Stored> {
        self.agents
            .proposals
            .state()
            .by_resume
            .values()
            .find(|stored| stored.id == id && stored.agent == agent)
            .cloned()
    }

    /// The waiting proposal for `resume` whose changes create `node`, by its id.
    pub fn proposal_creating(&self, resume: &NodeId, node: &NodeId) -> Option<u64> {
        let stored = self.stored_for(resume)?;
        stored
            .changes
            .iter()
            .any(|(change, _)| change.created.as_ref() == Some(node))
            .then_some(stored.id)
    }

    /// The resume as waiting proposal `id` of `agent` would leave it, with its version and the
    /// language of its texts: the current resume with every change that is not rejected and
    /// still applies. Lets the agent check the result before the person reviews it.
    pub fn proposal_result(&self, agent: &str, id: u64) -> Result<(Resume, NodeId, LangTag)> {
        let stored = self.waiting_of(agent, id).ok_or(SessionError::NoProposal)?;
        let current = self.resume_copy(&stored.resume)?;
        Ok((
            with_changes(&current, &stored.changes),
            stored.version,
            stored.lang,
        ))
    }

    /// Withdraws a waiting proposal of `agent`: it leaves the review and nothing of it is
    /// applied. Changes the person accepted so far are dropped with it.
    pub fn withdraw_proposal(&self, agent: &str, id: u64) -> Result<()> {
        let proposals = &self.agents.proposals;
        let stored = {
            let mut state = proposals.state();
            let resume = state
                .by_resume
                .values()
                .find(|stored| stored.id == id && stored.agent == agent)
                .map(|stored| stored.resume.clone())
                .ok_or(SessionError::NoProposal)?;
            let stored = state
                .by_resume
                .remove(&resume)
                .ok_or(SessionError::NoProposal)?;
            state
                .ended
                .insert(id, (agent.to_owned(), ProposalStatus::Withdrawn));
            stored
        };
        proposals.emit(&[ProposalEvent::Withdrawn {
            resume: stored.resume,
            agent: stored.agent,
            version: stored.version,
        }]);
        Ok(())
    }

    /// Ends the waiting proposal for `resume` without applying it, every change rejected with
    /// `reason` for its agent to read: the resume left the library.
    pub(crate) fn end_proposal_for(&self, resume: &NodeId, reason: &str) {
        let proposals = &self.agents.proposals;
        let stored = {
            let mut state = proposals.state();
            let Some(mut stored) = state.by_resume.remove(resume) else {
                return;
            };
            for (_, decision) in &mut stored.changes {
                *decision = Decision::Rejected;
            }
            let changes = change_statuses(&stored, None)
                .into_iter()
                .map(|status| ChangeStatus {
                    stale: Some(reason.to_owned()),
                    ..status
                })
                .collect();
            let ended = ProposalStatus::Decided { changes };
            state.ended.insert(stored.id, (stored.agent.clone(), ended));
            stored
        };
        proposals.emit(&[ProposalEvent::Resolved {
            resume: stored.resume,
            agent: stored.agent,
            version: stored.version,
            accepted: 0,
            rejected: stored.changes.len(),
        }]);
    }

    fn stored_for(&self, resume: &NodeId) -> Option<Stored> {
        self.agents.proposals.state().by_resume.get(resume).cloned()
    }

    fn review_of(stored: &Stored, current: &Resume) -> ProposalReview {
        let stale = staleness(current, &stored.changes);
        let proposed = with_changes(current, &stored.changes);
        let version_name = |id: &NodeId| current.version(id).map_or_default(|v| v.name.clone());
        ProposalReview {
            id: stored.id,
            agent: stored.agent.clone(),
            resume: stored.resume.clone(),
            resume_name: current.name.clone(),
            version: stored.version.clone(),
            version_name: current
                .version(&stored.version)
                .map_or_default(|v| v.name.clone()),
            language: stored.lang.clone(),
            note: stored.note.clone(),
            created: stored.created,
            changes: stored
                .changes
                .iter()
                .zip(stale)
                .enumerate()
                .map(|(index, ((change, decision), stale))| {
                    let exists = current.version(&change.version).is_some();
                    let version = if exists {
                        change.version.clone()
                    } else {
                        stored.version.clone()
                    };
                    ChangeReview {
                        index,
                        kind: change.kind,
                        title: change.title.clone(),
                        reason: change.reason.clone(),
                        version_name: version_name(&version),
                        version,
                        label: change_words::label(change.kind),
                        details: change_words::details(change, &proposed),
                        shows_design: change.kind == ChangeKind::SetDesign && exists,
                        decision: *decision,
                        stale: stale.map(|stale| stale.for_person(&stored.changes)),
                    }
                })
                .collect(),
        }
    }

    /// The pending proposal of a resume with the decisions so far; `None` when there is none.
    pub fn proposal_review(&self, resume: &NodeId) -> Result<Option<ProposalReview>> {
        let Some(stored) = self.stored_for(resume) else {
            return Ok(None);
        };
        let current = self.resume_copy(resume)?;
        Ok(Some(Self::review_of(&stored, &current)))
    }

    /// Accepts or rejects one change. Rejecting a change rejects the changes that build on it
    /// (a bullet for the entry it adds) with it, and accepting it again brings their decisions
    /// back. Once every change is decided the accepted ones are applied together as one undo
    /// step. A change the document no longer allows cannot be accepted.
    pub fn decide_change(
        &self,
        resume: &NodeId,
        index: usize,
        decision: Decision,
    ) -> Result<ReviewOutcome> {
        self.decide(resume, |stored, current| {
            if index >= stored.changes.len() {
                return Err(SessionError::NotApplicable(format!(
                    "the proposal has no change {index}"
                )));
            }
            if decision == Decision::Accepted {
                // Tried as undecided, so a change rejected before is checked too.
                let mut tried = stored.changes.clone();
                tried[index].1 = Decision::Pending;
                if let Some(stale) = staleness(current, &tried)[index].clone() {
                    return Err(SessionError::StaleChange(stale.for_person(&stored.changes)));
                }
            }
            stored.cascaded.remove(&index);
            stored.changes[index].1 = decision;
            Ok(())
        })
    }

    /// Accepts every change that still applies (changes the document no longer allows are
    /// left out) and applies them together as one undo step.
    pub fn accept_all(&self, resume: &NodeId) -> Result<ReviewOutcome> {
        self.decide(resume, |stored, current| {
            let outdated = staleness(current, &stored.changes);
            for ((_, decision), outdated) in stored.changes.iter_mut().zip(outdated) {
                if *decision == Decision::Pending {
                    *decision = if outdated.is_some() {
                        Decision::Rejected
                    } else {
                        Decision::Accepted
                    };
                }
            }
            Ok(())
        })
    }

    /// Rejects every change that is not decided yet; accepted ones are still applied, unless
    /// they build on a change rejected now.
    pub fn reject_all(&self, resume: &NodeId) -> Result<ReviewOutcome> {
        self.decide(resume, |stored, _| {
            for (_, decision) in &mut stored.changes {
                if *decision == Decision::Pending {
                    *decision = Decision::Rejected;
                }
            }
            Ok(())
        })
    }

    /// Makes a decision on the stored proposal of `resume` under the lock, so that changes an
    /// agent appends meanwhile are never lost: `decide` changes the decisions, the cascade
    /// follows, and a proposal that is then decided leaves the waiting ones before its accepted
    /// changes are applied. Applying that fails puts it back as decided, so deciding again
    /// (Accept all, Reject all) tries again.
    fn decide(
        &self,
        resume: &NodeId,
        decide: impl FnOnce(&mut Stored, &Resume) -> Result<()>,
    ) -> Result<ReviewOutcome> {
        let current = self.resume_copy(resume)?;
        let proposals = &self.agents.proposals;
        let decided = {
            let mut state = proposals.state();
            let stored = state
                .by_resume
                .get_mut(resume)
                .ok_or(SessionError::NoProposal)?;
            decide(stored, &current)?;
            if !settle(&current, stored)? {
                let stored = stored.clone();
                drop(state);
                proposals.emit(&[ProposalEvent::Updated {
                    resume: stored.resume.clone(),
                    agent: stored.agent.clone(),
                    version: stored.version.clone(),
                    changes: stored.changes.len(),
                }]);
                return Ok(ReviewOutcome {
                    applied: None,
                    review: Some(Self::review_of(&stored, &current)),
                });
            }
            let decided = state
                .by_resume
                .remove(resume)
                .ok_or(SessionError::NoProposal)?;
            let status = ProposalStatus::Decided {
                changes: change_statuses(&decided, None),
            };
            state
                .ended
                .insert(decided.id, (decided.agent.clone(), status));
            decided
        };
        match self.apply_stored(&decided) {
            Ok(applied) => Ok(ReviewOutcome {
                applied,
                review: None,
            }),
            Err(error) => {
                let mut state = proposals.state();
                // A proposal that arrived meanwhile waits in its place.
                if let Some(by) = state.by_resume.get(resume).map(|waiting| waiting.id) {
                    let replaced = (decided.agent.clone(), ProposalStatus::Replaced { by });
                    state.ended.insert(decided.id, replaced);
                } else {
                    state.ended.remove(&decided.id);
                    state.by_resume.insert(resume.clone(), decided);
                }
                Err(error)
            }
        }
    }

    /// Applies the accepted changes of a proposal to its resume as one undo step and reports
    /// the proposal as resolved.
    fn apply_stored(&self, stored: &Stored) -> Result<Option<Applied>> {
        let accepted: Vec<&PlannedChange> = stored
            .changes
            .iter()
            .filter(|(_, decision)| *decision == Decision::Accepted)
            .map(|(change, _)| change)
            .collect();
        let proposed = stored.changes.len();
        let rejected = proposed - accepted.len();
        let mut events = Vec::new();
        let applied = if accepted.is_empty() {
            None
        } else {
            let ops: Vec<Op> = accepted.iter().flat_map(|c| c.ops.clone()).collect();
            let count = accepted.len();
            let change = self.with_session(&stored.resume, |session| {
                session.apply(Intent::ApplyProposal {
                    ops,
                    accepted: count,
                    proposed,
                    source: stored.agent.clone(),
                })
            })?;
            events.push(ProposalEvent::ResumeChanged {
                resume: stored.resume.clone(),
                revision: change.document_revision,
            });
            Some(Applied {
                accepted: count,
                proposed,
            })
        };
        events.push(ProposalEvent::Resolved {
            resume: stored.resume.clone(),
            agent: stored.agent.clone(),
            version: stored.version.clone(),
            accepted: accepted.len(),
            rejected,
        });
        self.agents.proposals.emit(&events);
        Ok(applied)
    }

    /// The page of the pending proposal of a resume as version `version` shows it (the
    /// proposal's version when `version` does not exist): laid out with the additions and edits
    /// of the changes that were not rejected (and still apply) in place and the removals still
    /// present, with how each change is marked and where the review shows it. Accepted design
    /// changes of the version are drawn, and so is change `design` while it waits, so the person
    /// sees what it does. `None` when the resume has no pending proposal.
    pub fn proposal_page(
        &self,
        resume: &NodeId,
        version: &NodeId,
        design: Option<usize>,
    ) -> Result<Option<ProposalPage>> {
        let Some(stored) = self.stored_for(resume) else {
            return Ok(None);
        };
        let current = self.resume_copy(resume)?;
        let review = Self::review_of(&stored, &current);
        let page_version = if current.version(version).is_some() {
            version.clone()
        } else {
            stored.version.clone()
        };
        let mut preview = current.clone();
        let mut drawn_design = false;
        for ((change, _), reviewed) in stored.changes.iter().zip(&review.changes) {
            if reviewed.decision == Decision::Rejected || reviewed.stale.is_some() {
                continue;
            }
            let here = change.version == page_version;
            let draws = if change.kind == ChangeKind::SetDesign {
                here && (reviewed.decision == Decision::Accepted || design == Some(reviewed.index))
            } else {
                previewed(change.kind, here)
            };
            // The change was proven to apply in order by the staleness check.
            if draws && apply_all(&mut preview, change.ops.clone()).is_ok() {
                drawn_design |=
                    design == Some(reviewed.index) && reviewed.decision == Decision::Pending;
            }
        }
        let proposed_design = drawn_design.then(|| {
            let design_of = |resume: &Resume| {
                resume
                    .version(&page_version)
                    .map_or_default(|v| v.design.clone())
            };
            design_rows(&design_of(&current), &design_of(&preview))
        });
        let layout = layout_version(
            &self.layouter,
            &preview,
            &page_version,
            &stored.lang,
            &EditorAids::default(),
            &load_images(&self.store, &preview),
        );
        let resolved = resolve(&preview, &page_version, &stored.lang);
        let map = BlockMap::of(&layout, &resolved);
        let marks = review
            .changes
            .iter()
            .zip(&stored.changes)
            .map(|(reviewed, (change, _))| {
                let mark = mark_of(reviewed.kind, change.version == page_version);
                let shows = mark != Mark::Other
                    && reviewed.decision != Decision::Rejected
                    && reviewed.stale.is_none();
                let rects: Vec<MarkRect> =
                    change
                        .target
                        .as_ref()
                        .filter(|_| shows)
                        .map_or_default(|node| {
                            map.rects_of(node, edited_field(&change.ops))
                                .into_iter()
                                .map(|(page, rect)| MarkRect { page, rect })
                                .collect()
                        });
                let place = if !rects.is_empty() {
                    Placement::Blocks
                } else if reviewed.version == page_version {
                    Placement::Card
                } else {
                    Placement::OtherVersion
                };
                ChangeMark {
                    index: reviewed.index,
                    mark,
                    rects,
                    place,
                }
            })
            .collect();
        Ok(Some(ProposalPage {
            review,
            version: page_version,
            proposed_design,
            pages: layout.report.pages,
            document: layout.document,
            marks,
        }))
    }
}
