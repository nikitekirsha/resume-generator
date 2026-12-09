//! An agent's proposal under review: while it waits, the desk shows the open version's page with
//! the proposal's changes marked and editing on the page is off. Each change is looked at where
//! it shows: a change of a block in a card beside the block, a design, a new version or another
//! change without a block in a card at the top of the page, a change for another version in
//! that version, which the review opens. Every decision goes to the workspace; once the last
//! change is decided the accepted ones are applied as one undo step and a toast says what came
//! of the review.

use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Context, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window, div,
    px,
};
use rg_i18n::{tr, trf, trn};
use rg_model::NodeId;
use rg_scene::Page;
use rg_session::{
    ChangeKind, ChangeMark, ChangeReview, Decision, DesignRow, Mark, Placement, ProposalPage,
    ReviewOutcome,
};

use super::Editor;
use crate::agents::review_outcome_text;
use crate::data::AppData;
use crate::notices::{Topic, show_failure, toast};

/// The width of the bar along the left of a marked block.
const MARK_BAR: f32 = 3.;
/// How strongly a marked block is tinted.
const MARK_TINT: f32 = 0.12;
/// The room between a change and its card.
const CARD_GAP: f32 = 8.;
/// The width of the card beside a marked block.
const CARD_WIDTH: f32 = 300.;
/// The most lines a detail of a change takes in the card beside its block.
const DETAIL_LINES: usize = 3;
/// Stands for the version's name while the strip's sentence is split around it.
const NAME_SLOT: &str = "\u{1}";

/// The proposal under review, laid out with its changes in place.
pub struct ProposalView {
    page: ProposalPage,
    pages: Vec<Arc<Page>>,
    /// The index of the change the card is about.
    current: usize,
    /// Whether the card of the current change shows; Esc closes it and "Next change" opens it
    /// again.
    card_open: bool,
    /// Whether the page shows the current look instead of the proposed design being looked at.
    comparing: bool,
}

impl ProposalView {
    /// The changes with their decisions so far.
    pub fn changes(&self) -> &[ChangeReview] {
        &self.page.review.changes
    }

    /// The agent that proposed the changes.
    pub fn agent(&self) -> &str {
        &self.page.review.agent
    }

    /// The change the card is about.
    pub fn current(&self) -> usize {
        self.current
    }

    /// Whether the card of the current change shows.
    pub fn card_open(&self) -> bool {
        self.card_open
    }

    /// Whether the page shows the current look while a design change is looked at.
    pub fn comparing(&self) -> bool {
        self.comparing
    }

    /// How each change shows on the page.
    pub fn marks(&self) -> &[ChangeMark] {
        &self.page.marks
    }

    /// Every setting of the proposed design the page is drawn with, while it is.
    pub fn proposed_design(&self) -> Option<&[DesignRow]> {
        self.page.proposed_design.as_deref()
    }

    /// The changes nobody has decided yet.
    pub fn pending(&self) -> usize {
        self.changes()
            .iter()
            .filter(|change| change.decision == Decision::Pending)
            .count()
    }

    /// Whether every undecided change is in another version than the one open.
    pub fn elsewhere(&self) -> bool {
        self.changes()
            .iter()
            .filter(|change| change.decision == Decision::Pending)
            .all(|change| self.place_of(change.index) == Placement::OtherVersion)
    }

    /// The version the strip names, with its name: the proposal's, or while every undecided
    /// change is in other versions, the version of the one looked at (or of the first).
    pub fn named_version(&self) -> (&NodeId, &str) {
        let review = &self.page.review;
        let elsewhere = self
            .change(self.current)
            .filter(|change| change.decision == Decision::Pending)
            .or_else(|| {
                self.changes()
                    .iter()
                    .find(|change| change.decision == Decision::Pending)
            })
            .filter(|_| self.pending() > 0 && self.elsewhere());
        match elsewhere {
            Some(change) => (&change.version, &change.version_name),
            None => (&review.version, &review.version_name),
        }
    }

    /// Where change `index` shows on the page.
    fn place_of(&self, index: usize) -> Placement {
        self.marks()
            .iter()
            .find(|mark| mark.index == index)
            .map_or(Placement::OtherVersion, |mark| mark.place)
    }

    fn change(&self, index: usize) -> Option<&ChangeReview> {
        self.changes().iter().find(|change| change.index == index)
    }

    /// Whether the card of the current change shows on this page.
    fn card_shown(&self) -> bool {
        self.card_open && self.place_of(self.current) != Placement::OtherVersion
    }
}

/// The first undecided change of `changes` after `after`, going round to the first.
fn next_pending(changes: &[ChangeReview], after: usize) -> Option<usize> {
    let pending: Vec<usize> = changes
        .iter()
        .filter(|change| change.decision == Decision::Pending)
        .map(|change| change.index)
        .collect();
    pending
        .iter()
        .copied()
        .find(|index| *index > after)
        .or_else(|| pending.first().copied())
}

/// The change a review starts with: the first undecided one in version `open`, else the first
/// undecided one.
fn first_to_look_at(changes: &[ChangeReview], open: &NodeId) -> Option<usize> {
    changes
        .iter()
        .find(|change| change.decision == Decision::Pending && change.version == *open)
        .map(|change| change.index)
        .or_else(|| next_pending(changes, usize::MAX))
}

/// Which change the review looks at after the proposal is read again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Focus {
    /// The one it looked at, with its card as it was; the first undecided change at first.
    Keep,
    /// The undecided change after the one just decided, with its card.
    After(usize),
}

/// What the person decided about the proposal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Accept one change.
    Accept(usize),
    /// Reject one change.
    Reject(usize),
    /// Accept every change that still applies.
    AcceptAll,
    /// Reject every change not decided yet.
    RejectAll,
}

impl Editor {
    /// The proposal under review, if an agent's proposal for this resume waits.
    pub fn proposal(&self) -> Option<&ProposalView> {
        self.proposal.as_ref()
    }

    /// The pages the desk shows: the proposal's while one is under review, else the resume's.
    pub(super) fn shown_pages(&self) -> &[Arc<Page>] {
        self.proposal
            .as_ref()
            .map_or(&self.pages, |proposal| &proposal.pages)
    }

    /// Reads the pending proposal again for the open version, looking at the change `focus`
    /// says. A design change being looked at draws the page with its design.
    pub(super) fn read_proposal(
        &mut self,
        focus: Focus,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let workspace = cx.global::<AppData>().workspace().clone();
        let review = match workspace.proposal_review(&self.id) {
            Ok(review) => review,
            Err(error) => {
                show_failure(&error.to_string(), window, cx);
                None
            }
        };
        let Some(review) = review else {
            self.proposal = None;
            cx.notify();
            return;
        };
        if self.proposal.is_none() {
            // The proposal takes the page: what was typed is kept first.
            self.close_picker(window, cx);
            self.stop_editing(window, cx);
        }
        let previous = self.proposal.take();
        let open = self.session().version().clone();
        let (current, card_open, comparing) = match (focus, &previous) {
            (Focus::After(after), _) => (next_pending(&review.changes, after), true, false),
            (Focus::Keep, Some(kept)) if kept.current < review.changes.len() => {
                (Some(kept.current), kept.card_open, kept.comparing)
            }
            (Focus::Keep, _) => (first_to_look_at(&review.changes, &open), true, false),
        };
        let current = current.unwrap_or_default();
        let looked_at = review.changes.get(current);
        let design = looked_at
            .filter(|change| {
                change.kind == ChangeKind::SetDesign
                    && change.decision == Decision::Pending
                    && card_open
                    && !comparing
            })
            .map(|change| change.index);
        let page = match workspace.proposal_page(&self.id, &open, design) {
            Ok(page) => page,
            Err(error) => {
                show_failure(&error.to_string(), window, cx);
                None
            }
        };
        let Some(page) = page else {
            self.proposal = None;
            cx.notify();
            return;
        };
        let pages = page.document.pages.iter().cloned().map(Arc::new).collect();
        self.proposal = Some(ProposalView {
            page,
            pages,
            current,
            card_open,
            comparing,
        });
        cx.notify();
    }

    /// Takes `verdict` on the proposal; the last decision applies what was accepted.
    pub fn decide(&mut self, verdict: Verdict, window: &mut Window, cx: &mut Context<Self>) {
        let Some(total) = self
            .proposal
            .as_ref()
            .map(|proposal| proposal.changes().len())
        else {
            return;
        };
        let workspace = cx.global::<AppData>().workspace().clone();
        let outcome = match verdict {
            Verdict::Accept(index) => workspace.decide_change(&self.id, index, Decision::Accepted),
            Verdict::Reject(index) => workspace.decide_change(&self.id, index, Decision::Rejected),
            Verdict::AcceptAll => workspace.accept_all(&self.id),
            Verdict::RejectAll => workspace.reject_all(&self.id),
        };
        let focus = match verdict {
            Verdict::Accept(index) | Verdict::Reject(index) => Focus::After(index),
            Verdict::AcceptAll | Verdict::RejectAll => Focus::Keep,
        };
        match outcome {
            Ok(ReviewOutcome {
                review: None,
                applied,
            }) => {
                let accepted = applied.as_ref().map_or(0, |applied| applied.accepted);
                self.proposal = None;
                // The page and the views come back from the session, with what was applied.
                self.refresh(window, cx);
                let text = review_outcome_text(accepted, total.saturating_sub(accepted));
                if !text.is_empty() {
                    toast(
                        &Topic::Resume(self.id().clone()),
                        Notification::success(text),
                        None,
                        window,
                        cx,
                    );
                }
                cx.notify();
            }
            Ok(ReviewOutcome {
                review: Some(_), ..
            }) => {
                self.read_proposal(focus, window, cx);
                self.follow_review(focus, window, cx);
            }
            Err(error) => {
                show_failure(&error.to_string(), window, cx);
                self.read_proposal(focus, window, cx);
            }
        }
    }

    /// After a change was decided, goes on to the next one where it shows, also when that is
    /// in another version.
    fn follow_review(&mut self, focus: Focus, window: &mut Window, cx: &mut Context<Self>) {
        let Some(proposal) = &self.proposal else {
            return;
        };
        let next = proposal.current;
        let waits = proposal
            .change(next)
            .is_some_and(|change| change.decision == Decision::Pending);
        if !matches!(focus, Focus::After(_)) || !waits {
            return;
        }
        if proposal.place_of(next) == Placement::OtherVersion {
            self.review_change(next, window, cx);
        } else {
            self.reveal_change(cx);
        }
    }

    /// Looks at the next undecided change: the one looked at first when its card does not show
    /// here, else the one after it.
    pub fn next_change(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(proposal) = &self.proposal else {
            return;
        };
        let current_waits = proposal
            .change(proposal.current)
            .is_some_and(|change| change.decision == Decision::Pending);
        let next = if current_waits && !proposal.card_shown() {
            Some(proposal.current)
        } else {
            next_pending(proposal.changes(), proposal.current)
        };
        if let Some(next) = next {
            self.review_change(next, window, cx);
        }
    }

    /// Looks at change `index` where it shows: opens its version when it is in another one,
    /// shows its card and scrolls to it.
    pub fn review_change(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(proposal) = &mut self.proposal else {
            return;
        };
        let Some(change) = proposal.change(index) else {
            return;
        };
        let version = change.version.clone();
        let elsewhere = proposal.place_of(index) == Placement::OtherVersion;
        proposal.current = index;
        proposal.card_open = true;
        proposal.comparing = false;
        if elsewhere && version != *self.session().version() {
            // Opening the version reads the proposal again for it.
            self.open_version(&version, window, cx);
        } else {
            self.read_proposal(Focus::Keep, window, cx);
        }
        self.reveal_change(cx);
    }

    /// Opens the version the strip names and looks at its first undecided change there.
    fn review_version(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(proposal) = &self.proposal else {
            return;
        };
        let version = proposal.named_version().0.clone();
        let first = proposal
            .changes()
            .iter()
            .find(|change| change.decision == Decision::Pending && change.version == version)
            .map(|change| change.index);
        match first {
            Some(index) => self.review_change(index, window, cx),
            None => self.open_version(&version, window, cx),
        }
    }

    /// Draws the page with the current look (`current`) or with the proposed design while a
    /// design change is looked at.
    pub fn compare_design(&mut self, current: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(proposal) = &mut self.proposal else {
            return;
        };
        if proposal.comparing != current {
            proposal.comparing = current;
            self.read_proposal(Focus::Keep, window, cx);
        }
    }

    /// Closes the card of the current change, and the page shows the current look again;
    /// `false` when no card was open.
    pub(super) fn close_change_card(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(proposal) = &mut self.proposal else {
            return false;
        };
        if !proposal.card_shown() {
            return false;
        }
        proposal.card_open = false;
        self.read_proposal(Focus::Keep, window, cx);
        true
    }

    /// Scrolls the desk to the current change: its block, or the top of the page for its card.
    fn reveal_change(&mut self, cx: &mut Context<Self>) {
        let Some(proposal) = &self.proposal else {
            return;
        };
        let place = proposal
            .marks()
            .iter()
            .find(|mark| mark.index == proposal.current)
            .map(|mark| (mark.place, mark.rects.first().map(|r| (r.page, r.rect.y))));
        match place {
            Some((Placement::Blocks, Some((page, y)))) => self.go_to_place(page, y, cx),
            Some((Placement::Card, _)) => self.go_to_place(0, 0., cx),
            _ => {}
        }
    }

    /// The strip over the desk: who proposed how many changes to which version (a link that
    /// opens it), where the person is when that is another version, and the ways to go through
    /// the changes.
    pub(super) fn proposal_strip(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let proposal = self.proposal.as_ref()?;
        let review = &proposal.page.review;
        let count = review.changes.len();
        let sentence = trn(
            count as u64,
            "{agent} proposed {count} change to \"{name}\"",
            "{agent} proposed {count} changes to \"{name}\"",
            &[
                ("agent", &rg_session::agent_name(&review.agent)),
                ("name", &NAME_SLOT),
            ],
        );
        let (before, after) = sentence
            .split_once(NAME_SLOT)
            .map_or((sentence.as_str(), ""), |(before, after)| (before, after));
        let open = self.location().1.to_owned();
        let elsewhere = proposal.pending() > 0 && proposal.elsewhere();
        let name = proposal.named_version().1.to_owned();
        Some(
            h_flex()
                .id("proposal-strip")
                .w_full()
                .flex_none()
                .gap_3()
                .px_3()
                .py_1p5()
                .items_center()
                .bg(cx.theme().primary.opacity(0.08))
                .border_b_1()
                .border_color(cx.theme().border)
                .child(
                    Icon::new(IconName::SquareTerminal)
                        .small()
                        .text_color(cx.theme().primary),
                )
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .items_center()
                        .font_medium()
                        .child(div().flex_none().child(before.to_owned()))
                        .child(
                            Button::new("proposal-version")
                                .link()
                                .label(name.clone())
                                .tooltip(trf("Open \"{name}\"", &[("name", &name)]))
                                .on_click(cx.listener(|editor, _, window, cx| {
                                    editor.review_version(window, cx);
                                })),
                        )
                        .child(div().flex_none().child(after.to_owned()))
                        .when(elsewhere, |text| {
                            text.child(
                                div()
                                    .ml_2()
                                    .min_w_0()
                                    .truncate()
                                    .font_normal()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(trf("You are in \"{name}\"", &[("name", &open)])),
                            )
                        }),
                )
                .child(
                    Button::new("proposal-reject-all")
                        .ghost()
                        .small()
                        .label(tr("Reject all"))
                        .on_click(cx.listener(|editor, _, window, cx| {
                            editor.decide(Verdict::RejectAll, window, cx);
                        })),
                )
                .child(
                    Button::new("proposal-next")
                        .outline()
                        .small()
                        .label(tr("Next change"))
                        .disabled(proposal.pending() == 0)
                        .on_click(cx.listener(|editor, _, window, cx| {
                            editor.next_change(window, cx);
                        })),
                )
                .child(
                    Button::new("proposal-accept-all")
                        .primary()
                        .small()
                        .icon(IconName::Check)
                        .label(tr("Accept all"))
                        .on_click(cx.listener(|editor, _, window, cx| {
                            editor.decide(Verdict::AcceptAll, window, cx);
                        })),
                )
                .test_support()
                .into_any_element(),
        )
    }

    /// The card at the top of the page for the current change when it has no block there: a
    /// design, a new version, a new language, a new name. `width` is the page's.
    pub(super) fn change_card_on_top(&self, width: f32, cx: &Context<Self>) -> Option<AnyElement> {
        let proposal = self.proposal.as_ref()?;
        if !proposal.card_open || proposal.place_of(proposal.current) != Placement::Card {
            return None;
        }
        let change = proposal.change(proposal.current)?;
        Some(
            change_card(proposal, change, false, cx)
                .id("change-card")
                .w(px(width))
                .flex_none()
                .test_support()
                .into_any_element(),
        )
    }

    /// The marks of the changes on page `page` and the card of the current change when it is
    /// there, drawn at `pixels` per point on a page `width` pixels wide.
    pub(super) fn proposal_marks_on(
        &self,
        page: usize,
        pixels: f32,
        width: f32,
        cx: &Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(proposal) = &self.proposal else {
            return Vec::new();
        };
        let mut shown = Vec::new();
        for mark in proposal.marks() {
            let color = mark_color(mark.mark, cx);
            for (index, rect) in mark.rects.iter().enumerate() {
                if rect.page != page {
                    continue;
                }
                let change = mark.index;
                shown.push(
                    div()
                        .id(("change-mark", change * 100 + index))
                        .absolute()
                        .left(px(rect.rect.x * pixels - MARK_BAR - 2.))
                        .top(px(rect.rect.y * pixels))
                        .w(px(rect.rect.width * pixels + MARK_BAR + 4.))
                        .h(px(rect.rect.height * pixels))
                        .bg(color.opacity(MARK_TINT))
                        .border_l(px(MARK_BAR))
                        .border_color(color)
                        .cursor_pointer()
                        .on_click(cx.listener(move |editor, _, window, cx| {
                            editor.review_change(change, window, cx);
                        }))
                        .test_support()
                        .into_any_element(),
                );
            }
        }
        if !proposal.card_open {
            return shown;
        }
        let block = proposal
            .marks()
            .iter()
            .find(|mark| mark.index == proposal.current && mark.place == Placement::Blocks)
            .and_then(|mark| mark.rects.first().copied())
            .filter(|rect| rect.page == page);
        if let (Some(rect), Some(change)) = (block, proposal.change(proposal.current)) {
            // Under the block, its right edge on the block's where the page has room.
            let right = (rect.rect.x + rect.rect.width) * pixels;
            let left =
                (right - CARD_WIDTH).clamp(CARD_GAP, (width - CARD_WIDTH - CARD_GAP).max(0.));
            let top = (rect.rect.y + rect.rect.height) * pixels + CARD_GAP;
            shown.push(
                change_card(proposal, change, true, cx)
                    .id("change-popover")
                    .absolute()
                    .left(px(left))
                    .top(px(top))
                    .w(px(CARD_WIDTH))
                    .shadow_md()
                    .test_support()
                    .into_any_element(),
            );
        }
        shown
    }
}

/// The card of `change`: what kind of change it is and its title, what it changes in words,
/// the agent's reason, for a design the current look against the proposed one, and Accept and
/// Reject saying what they decide. `beside` is the narrower card beside a block, whose details
/// are cut to a few lines.
fn change_card(
    proposal: &ProposalView,
    change: &ChangeReview,
    beside: bool,
    cx: &Context<Editor>,
) -> gpui_kit::Div {
    let index = change.index;
    let stale = change.stale.clone();
    let card = v_flex()
        .gap_2()
        .p_3()
        .rounded(cx.theme().radius_lg)
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().popover)
        .text_sm()
        // The marks under the card do not take its clicks.
        .occlude()
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .child(
                    Tag::secondary()
                        .small()
                        .flex_none()
                        .child(change.label.clone()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_semibold()
                        .child(change.title.clone()),
                ),
        )
        .children(change.details.iter().map(|line| {
            div()
                .when(beside, |detail| {
                    detail.line_clamp(DETAIL_LINES).text_ellipsis()
                })
                .child(SharedString::from(line.clone()))
        }))
        .children(
            (!change.reason.is_empty())
                .then(|| rg_ui::caption(change.reason.clone(), cx).text_sm()),
        )
        .children(stale.clone().map(|stale| {
            div()
                .text_color(cx.theme().warning)
                .child(SharedString::from(stale))
        }));
    let waits = change.decision == Decision::Pending;
    let comparing =
        (waits && change.kind == ChangeKind::SetDesign && change.shows_design).then(|| {
            TabBar::new("design-compare")
                .segmented()
                .small()
                .selected_index(usize::from(!proposal.comparing))
                .on_click(cx.listener(|editor, index: &usize, window, cx| {
                    editor.compare_design(*index == 0, window, cx);
                }))
                .child(Tab::new().label(tr("Current")))
                .child(Tab::new().label(tr("Proposed")))
        });
    let decided = match change.decision {
        Decision::Pending => None,
        Decision::Accepted => Some(tr("Accepted")),
        Decision::Rejected => Some(tr("Rejected")),
    };
    let actions = h_flex()
        .gap_2()
        .items_center()
        .children(comparing)
        .child(div().flex_1())
        .children(decided.map(|decided| rg_ui::caption(decided, cx).text_sm()))
        .when(waits, |actions| {
            actions
                .child(
                    Button::new("change-reject")
                        .outline()
                        .small()
                        .label(tr("Reject"))
                        .tooltip(verdict_tip(false, change))
                        .on_click(cx.listener(move |editor, _, window, cx| {
                            editor.decide(Verdict::Reject(index), window, cx);
                        })),
                )
                .child(
                    Button::new("change-accept")
                        .primary()
                        .small()
                        .icon(IconName::Check)
                        .label(tr("Accept"))
                        .tooltip(stale.unwrap_or_else(|| verdict_tip(true, change)))
                        .disabled(change.stale.is_some())
                        .on_click(cx.listener(move |editor, _, window, cx| {
                            editor.decide(Verdict::Accept(index), window, cx);
                        })),
                )
        });
    card.child(actions)
}

/// What accepting (`accept`) or rejecting `change` decides: its title and the agent's reason.
pub(super) fn verdict_tip(accept: bool, change: &ChangeReview) -> String {
    let title = &change.title;
    let what = if accept {
        trf("Accept: {title}", &[("title", title)])
    } else {
        trf("Reject: {title}", &[("title", title)])
    };
    if change.reason.is_empty() {
        what
    } else {
        format!("{what}\n{}", change.reason)
    }
}

/// The color a change is marked in: green for what comes or changes, red for what goes.
fn mark_color(mark: Mark, cx: &Context<Editor>) -> Hsla {
    match mark {
        Mark::Added | Mark::Changed => cx.theme().success,
        Mark::Removed => cx.theme().danger,
        Mark::Moved | Mark::Other => cx.theme().primary,
    }
}
