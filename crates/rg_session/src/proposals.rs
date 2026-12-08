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

use crate::blocks::BlockMap;
use crate::error::{Result, SessionError};
use crate::intent::Intent;
use crate::pipeline::{EditorAids, layout_version};
use crate::proposal::{ChangeKind, PlannedChange, ProposedChange, plan};
use crate::settings::AgentMode;
use crate::time::today;
use crate::workspace::Workspace;

/// An agent's request to change a resume.
#[derive(Debug, Clone, PartialEq, Eq)]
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
    /// The node the page shows it at.
    pub target: Option<NodeId>,
    /// The text before, where there is one.
    pub before: Option<String>,
    /// The text after, where there is one.
    pub after: Option<String>,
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
    /// The document revision of the open session after the change.
    pub revision: u64,
    /// The label of the undo step, as the snapshot names it: "6 changes from Claude Code".
    pub undo_label: Option<String>,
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

/// Where a proposal stands, as its agent can ask.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProposalStatus {
    /// It waits for the person; some changes may be decided already.
    Waiting {
        /// How many changes it has.
        changes: usize,
        /// How many the person accepted so far.
        accepted: usize,
        /// How many the person rejected so far.
        rejected: usize,
    },
    /// The person decided every change; the accepted ones were applied, if any.
    Decided {
        /// How many changes were applied.
        accepted: usize,
        /// How many were left out.
        rejected: usize,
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
}

/// The page of a proposal under review.
#[derive(Debug, Clone, PartialEq)]
pub struct ProposalPage {
    /// The proposal.
    pub review: ProposalReview,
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
        ChangeKind::SetField | ChangeKind::SetDates => Mark::Changed,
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
        | ChangeKind::SetTheme
        | ChangeKind::AddLanguage
        | ChangeKind::SetPrimaryLanguage
        | ChangeKind::RenameResume => Mark::Other,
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

/// Whether the preview applies the change: removals stay on the page, and a theme or a new
/// version would not show on it.
fn previewed(kind: ChangeKind, in_open_version: bool) -> bool {
    match kind {
        ChangeKind::SetField
        | ChangeKind::AddEntry
        | ChangeKind::AddBullet
        | ChangeKind::Move
        | ChangeKind::SetDates
        | ChangeKind::AddContact
        | ChangeKind::AddSection
        | ChangeKind::AddItem => true,
        ChangeKind::ShowInVersion => in_open_version,
        ChangeKind::Remove
        | ChangeKind::HideInVersion
        | ChangeKind::CreateVersion
        | ChangeKind::SetTheme
        | ChangeKind::AddLanguage
        | ChangeKind::SetPrimaryLanguage
        | ChangeKind::RenameResume => false,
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

/// Which changes of a proposal no longer apply to `current`: each undecided or accepted change
/// is tried in order on a copy, after the ones before it; a rejected change is not tried.
fn staleness(current: &Resume, changes: &[(PlannedChange, Decision)]) -> Vec<Option<String>> {
    let mut document = current.clone();
    changes
        .iter()
        .map(|(change, decision)| {
            if *decision == Decision::Rejected {
                return None;
            }
            let mut trial = document.clone();
            match apply_all(&mut trial, change.ops.clone()) {
                Ok(_) => {
                    document = trial;
                    None
                }
                Err(error) => Some(format!("the resume changed since: {error}")),
            }
        })
        .collect()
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
        let version = match request.version {
            Some(version) => version,
            None => resume
                .versions
                .first()
                .map(|v| v.id.clone())
                .ok_or_else(|| SessionError::NotApplicable("the resume has no version".into()))?,
        };
        let lang = request
            .language
            .unwrap_or_else(|| resume.languages.primary.clone());
        let now = self.clock.now();
        let references: Vec<Option<String>> = request
            .changes
            .iter()
            .map(|change| change.reference.clone())
            .collect();
        let planned = plan(
            &resume,
            &version,
            &lang,
            today(now),
            self.ids.clone(),
            request.changes,
        )?;
        let created = created_nodes(&planned, references);
        if request.dry_run {
            return Ok(Submission::Checked {
                changes: planned.len(),
                created,
            });
        }
        let mut stored = Stored {
            id: 0,
            agent: request.agent,
            resume: request.resume,
            version,
            lang,
            note: request.note.filter(|n| !n.trim().is_empty()),
            created: now,
            changes: planned
                .into_iter()
                .map(|c| (c, Decision::Pending))
                .collect(),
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
                    revision: 0,
                    undo_label: None,
                }),
                created,
            });
        }
        self.keep_for_review(stored, created)
    }

    /// Keeps `stored` for the person's review in place of its agent's pending proposal for the
    /// resume, if there is one.
    fn keep_for_review(&self, mut stored: Stored, created: Vec<CreatedNode>) -> Result<Submission> {
        let proposals = &self.agents.proposals;
        let (event, submission) = {
            let mut state = proposals.state();
            let replaced = match state.by_resume.get(&stored.resume) {
                Some(old) if old.agent != stored.agent => {
                    return Err(SessionError::ProposalWaiting(old.agent.clone()));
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
        let state = self.agents.proposals.state();
        if let Some(stored) = state
            .by_resume
            .values()
            .find(|stored| stored.id == id && stored.agent == agent)
        {
            let count = |wanted| {
                stored
                    .changes
                    .iter()
                    .filter(|(_, decision)| *decision == wanted)
                    .count()
            };
            return Some(ProposalStatus::Waiting {
                changes: stored.changes.len(),
                accepted: count(Decision::Accepted),
                rejected: count(Decision::Rejected),
            });
        }
        state
            .ended
            .get(&id)
            .filter(|(owner, _)| owner == agent)
            .map(|(_, status)| status.clone())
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

    fn stored_for(&self, resume: &NodeId) -> Option<Stored> {
        self.agents.proposals.state().by_resume.get(resume).cloned()
    }

    fn review_of(stored: &Stored, current: &Resume) -> ProposalReview {
        let stale = staleness(current, &stored.changes);
        ProposalReview {
            id: stored.id,
            agent: stored.agent.clone(),
            resume: stored.resume.clone(),
            resume_name: current.name.clone(),
            version: stored.version.clone(),
            version_name: current
                .version(&stored.version)
                .map(|v| v.name.clone())
                .unwrap_or_default(),
            language: stored.lang.clone(),
            note: stored.note.clone(),
            created: stored.created,
            changes: stored
                .changes
                .iter()
                .zip(stale)
                .enumerate()
                .map(|(index, ((change, decision), stale))| ChangeReview {
                    index,
                    kind: change.kind,
                    title: change.title.clone(),
                    reason: change.reason.clone(),
                    target: change.target.clone(),
                    before: change.before.clone(),
                    after: change.after.clone(),
                    decision: *decision,
                    stale,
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

    /// Accepts or rejects one change. Once every change is decided the accepted ones are
    /// applied together as one undo step. A change the document no longer allows cannot be
    /// accepted.
    pub fn decide_change(
        &self,
        resume: &NodeId,
        index: usize,
        decision: Decision,
    ) -> Result<ReviewOutcome> {
        let current = self.resume_copy(resume)?;
        let proposals = &self.agents.proposals;
        let stored = {
            let mut state = proposals.state();
            let stored = state
                .by_resume
                .get_mut(resume)
                .ok_or(SessionError::NoProposal)?;
            if index >= stored.changes.len() {
                return Err(SessionError::NotApplicable(format!(
                    "the proposal has no change {index}"
                )));
            }
            if decision == Decision::Accepted
                && let Some(reason) = staleness(&current, &stored.changes)[index].clone()
            {
                return Err(SessionError::StaleChange(reason));
            }
            stored.changes[index].1 = decision;
            stored.clone()
        };
        self.after_decision(&stored, &current)
    }

    /// Accepts every change that still applies (changes the document no longer allows are
    /// left out) and applies them together as one undo step.
    pub fn accept_all(&self, resume: &NodeId) -> Result<ReviewOutcome> {
        let current = self.resume_copy(resume)?;
        let stored = {
            let mut pending = self.agents.proposals.state();
            let stored = pending
                .by_resume
                .get_mut(resume)
                .ok_or(SessionError::NoProposal)?;
            let outdated = staleness(&current, &stored.changes);
            for ((_, decision), outdated) in stored.changes.iter_mut().zip(outdated) {
                if *decision == Decision::Pending {
                    *decision = if outdated.is_some() {
                        Decision::Rejected
                    } else {
                        Decision::Accepted
                    };
                }
            }
            stored.clone()
        };
        self.after_decision(&stored, &current)
    }

    /// Rejects every change that is not decided yet; accepted ones are still applied.
    pub fn reject_all(&self, resume: &NodeId) -> Result<ReviewOutcome> {
        let current = self.resume_copy(resume)?;
        let stored = {
            let mut state = self.agents.proposals.state();
            let stored = state
                .by_resume
                .get_mut(resume)
                .ok_or(SessionError::NoProposal)?;
            for (_, decision) in &mut stored.changes {
                if *decision == Decision::Pending {
                    *decision = Decision::Rejected;
                }
            }
            stored.clone()
        };
        self.after_decision(&stored, &current)
    }

    fn after_decision(&self, stored: &Stored, current: &Resume) -> Result<ReviewOutcome> {
        let proposals = &self.agents.proposals;
        if stored
            .changes
            .iter()
            .any(|(_, decision)| *decision == Decision::Pending)
        {
            proposals.emit(&[ProposalEvent::Updated {
                resume: stored.resume.clone(),
                agent: stored.agent.clone(),
                version: stored.version.clone(),
                changes: stored.changes.len(),
            }]);
            return Ok(ReviewOutcome {
                applied: None,
                review: Some(Self::review_of(stored, current)),
            });
        }
        let applied = self.apply_stored(stored);
        match &applied {
            Ok(_) => {
                let accepted = stored
                    .changes
                    .iter()
                    .filter(|(_, decision)| *decision == Decision::Accepted)
                    .count();
                let decided = ProposalStatus::Decided {
                    accepted,
                    rejected: stored.changes.len() - accepted,
                };
                let mut state = proposals.state();
                state.by_resume.remove(&stored.resume);
                state
                    .ended
                    .insert(stored.id, (stored.agent.clone(), decided));
            }
            Err(_) => {
                // Keep it for review: the person can decide again.
                if let Some(kept) = proposals.state().by_resume.get_mut(&stored.resume) {
                    for (_, decision) in &mut kept.changes {
                        *decision = Decision::Pending;
                    }
                }
            }
        }
        Ok(ReviewOutcome {
            applied: applied?,
            review: None,
        })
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
                revision: change.document_revision,
                undo_label: change.undo_label,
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

    /// The page of the pending proposal of a resume: laid out with the additions and edits of
    /// the changes that were not rejected (and still apply) in place and the removals still
    /// present, with how each change is marked and the blocks it covers. `None` when the resume
    /// has no pending proposal.
    pub fn proposal_page(&self, resume: &NodeId) -> Result<Option<ProposalPage>> {
        let Some(stored) = self.stored_for(resume) else {
            return Ok(None);
        };
        let current = self.resume_copy(resume)?;
        let review = Self::review_of(&stored, &current);
        let mut preview = current;
        for ((change, _), shown) in stored.changes.iter().zip(&review.changes) {
            if shown.decision != Decision::Rejected
                && shown.stale.is_none()
                && previewed(change.kind, change.version == stored.version)
            {
                // The change was proven to apply in order by the staleness check.
                let _ = apply_all(&mut preview, change.ops.clone());
            }
        }
        let layout = layout_version(
            &self.layouter,
            &preview,
            &stored.version,
            &stored.lang,
            &EditorAids::default(),
        );
        let resolved = resolve(&preview, &stored.version, &stored.lang);
        let map = BlockMap::of(&layout, &resolved);
        let marks = review
            .changes
            .iter()
            .zip(&stored.changes)
            .map(|(shown, (change, _))| {
                let mark = mark_of(shown.kind, change.version == stored.version);
                let shows = mark != Mark::Other
                    && shown.decision != Decision::Rejected
                    && shown.stale.is_none();
                let rects = shown
                    .target
                    .as_ref()
                    .filter(|_| shows)
                    .map(|node| {
                        map.rects_of(node, edited_field(&change.ops))
                            .into_iter()
                            .map(|(page, rect)| MarkRect { page, rect })
                            .collect()
                    })
                    .unwrap_or_default();
                ChangeMark {
                    index: shown.index,
                    mark,
                    rects,
                }
            })
            .collect();
        Ok(Some(ProposalPage {
            review,
            pages: layout.report.pages,
            document: layout.document,
            marks,
        }))
    }
}
