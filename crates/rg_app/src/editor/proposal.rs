//! An agent's proposal under review: while it waits, the desk shows the page with its changes
//! marked and editing on the page is off. Every decision goes to the workspace; once the last
//! change is decided the accepted ones are applied as one undo step and a toast says what came
//! of the review.

use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt as _, h_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Context, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window, div, px,
};
use rg_i18n::trn;
use rg_scene::Page;
use rg_session::{ChangeMark, ChangeReview, Decision, Mark, ProposalPage, ReviewOutcome};

use super::Editor;
use crate::agents::review_outcome_text;
use crate::data::AppData;
use crate::notices::{Topic, show_failure, toast};

/// The width of the bar along the left of a marked block.
const MARK_BAR: f32 = 3.;
/// How strongly a marked block is tinted.
const MARK_TINT: f32 = 0.12;
/// The room between a change and its popover.
const POPOVER_GAP: f32 = 8.;
/// The width of the popover: two small icon buttons and its padding.
const POPOVER_WIDTH: f32 = 64.;

/// The proposal under review, laid out with its changes in place.
pub struct ProposalView {
    page: ProposalPage,
    pages: Vec<Arc<Page>>,
    /// The index of the change the popover is about.
    current: usize,
    /// Whether the popover shows; Esc closes it and "Next change" opens it again.
    popover_open: bool,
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

    /// The change the popover is about.
    pub fn current(&self) -> usize {
        self.current
    }

    /// Whether the popover of the current change shows.
    pub fn popover_open(&self) -> bool {
        self.popover_open
    }

    /// How each change shows on the page.
    pub fn marks(&self) -> &[ChangeMark] {
        &self.page.marks
    }

    /// The changes nobody has decided yet.
    pub fn pending(&self) -> usize {
        self.changes()
            .iter()
            .filter(|change| change.decision == Decision::Pending)
            .count()
    }

    /// The first undecided change after `after`, going round to the first.
    fn next_pending(&self, after: usize) -> Option<usize> {
        let pending: Vec<usize> = self
            .changes()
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

    /// Reads the pending proposal again; `after` is the change just decided, whose popover
    /// gives way to the next undecided one.
    pub(super) fn read_proposal(
        &mut self,
        after: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let workspace = cx.global::<AppData>().workspace().clone();
        let page = match workspace.proposal_page(&self.id) {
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
        if self.proposal.is_none() {
            // The proposal takes the page: what was typed is kept first.
            self.close_picker(window, cx);
            self.stop_editing(window, cx);
        }
        let previous = self.proposal.take();
        let pages = page.document.pages.iter().cloned().map(Arc::new).collect();
        let mut view = ProposalView {
            page,
            pages,
            current: 0,
            popover_open: after.is_some() || previous.as_ref().is_none_or(|kept| kept.popover_open),
        };
        let kept = previous.map(|kept| kept.current);
        view.current = match after {
            Some(after) => view.next_pending(after),
            None => kept
                .filter(|kept| {
                    view.changes()
                        .iter()
                        .any(|change| change.index == *kept && change.decision == Decision::Pending)
                })
                .or_else(|| view.next_pending(usize::MAX)),
        }
        .unwrap_or_default();
        self.proposal = Some(view);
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
        let after = match verdict {
            Verdict::Accept(index) | Verdict::Reject(index) => Some(index),
            Verdict::AcceptAll | Verdict::RejectAll => None,
        };
        match outcome {
            Ok(ReviewOutcome {
                review: None,
                applied,
            }) => {
                let accepted = applied.as_ref().map_or(0, |applied| applied.accepted);
                self.proposal = None;
                if applied.is_some() {
                    self.refresh(window, cx);
                }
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
            }) => self.read_proposal(after, window, cx),
            Err(error) => {
                show_failure(&error.to_string(), window, cx);
                self.read_proposal(after, window, cx);
            }
        }
    }

    /// Moves the popover to the next undecided change.
    pub fn next_change(&mut self, cx: &mut Context<Self>) {
        let Some(proposal) = &mut self.proposal else {
            return;
        };
        if let Some(next) = proposal.next_pending(proposal.current) {
            proposal.current = next;
            proposal.popover_open = true;
            self.reveal_change(cx);
        }
        cx.notify();
    }

    /// Shows the popover of change `index`.
    fn show_change(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(proposal) = &mut self.proposal {
            proposal.current = index;
            proposal.popover_open = true;
            cx.notify();
        }
    }

    /// Closes the popover of the current change; `false` when none was open.
    pub(super) fn close_change_popover(&mut self, cx: &mut Context<Self>) -> bool {
        match &mut self.proposal {
            Some(proposal) if proposal.popover_open => {
                proposal.popover_open = false;
                cx.notify();
                true
            }
            _ => false,
        }
    }

    /// Scrolls the desk to the current change.
    fn reveal_change(&mut self, cx: &mut Context<Self>) {
        let place = self.proposal.as_ref().and_then(|proposal| {
            proposal
                .marks()
                .iter()
                .find(|mark| mark.index == proposal.current)
                .and_then(|mark| mark.rects.first())
                .map(|rect| (rect.page, rect.rect.y))
        });
        if let Some((page, y)) = place {
            self.go_to_place(page, y, cx);
        }
    }

    /// The strip over the desk: who proposed how many changes to which version, and the ways
    /// to go through them.
    pub(super) fn proposal_strip(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let proposal = self.proposal.as_ref()?;
        let review = &proposal.page.review;
        let count = review.changes.len();
        let text = trn(
            count as u64,
            "{agent} proposed {count} change to \"{name}\"",
            "{agent} proposed {count} changes to \"{name}\"",
            &[
                ("agent", &rg_session::agent_name(&review.agent)),
                ("name", &review.version_name),
            ],
        );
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
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_medium()
                        .child(text),
                )
                .child(
                    Button::new("proposal-reject-all")
                        .ghost()
                        .small()
                        .label(rg_i18n::tr("Reject all"))
                        .on_click(cx.listener(|editor, _, window, cx| {
                            editor.decide(Verdict::RejectAll, window, cx);
                        })),
                )
                .child(
                    Button::new("proposal-next")
                        .outline()
                        .small()
                        .label(rg_i18n::tr("Next change"))
                        .disabled(proposal.pending() == 0)
                        .on_click(cx.listener(|editor, _, _, cx| editor.next_change(cx))),
                )
                .child(
                    Button::new("proposal-accept-all")
                        .primary()
                        .small()
                        .icon(IconName::Check)
                        .label(rg_i18n::tr("Accept all"))
                        .on_click(cx.listener(|editor, _, window, cx| {
                            editor.decide(Verdict::AcceptAll, window, cx);
                        })),
                )
                .test_support()
                .into_any_element(),
        )
    }

    /// The marks of the changes on page `page` and the popover of the current change when it
    /// is there, drawn at `pixels` per point on a page `width` pixels wide.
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
                        .on_click(cx.listener(move |editor, _, _, cx| {
                            editor.show_change(change, cx);
                        }))
                        .test_support()
                        .into_any_element(),
                );
            }
        }
        if proposal.popover_open {
            let place = proposal
                .marks()
                .iter()
                .find(|mark| mark.index == proposal.current)
                .and_then(|mark| mark.rects.first().copied());
            let at = match place {
                Some(rect) if rect.page == page => Some((
                    (rect.rect.x + rect.rect.width) * pixels + POPOVER_GAP,
                    rect.rect.y * pixels,
                )),
                None if page == 0 => Some((width, 0.)),
                _ => None,
            };
            if let Some((left, top)) = at {
                // In the page's right margin, beside the change.
                let left = left.min(width - POPOVER_WIDTH - POPOVER_GAP / 2.);
                shown.push(Self::change_popover(proposal, left, top, cx));
            }
        }
        shown
    }

    /// Accept and reject of the current change, in the margin beside it.
    fn change_popover(
        proposal: &ProposalView,
        left: f32,
        top: f32,
        cx: &Context<Self>,
    ) -> AnyElement {
        let index = proposal.current;
        let change = proposal
            .changes()
            .iter()
            .find(|change| change.index == index);
        let stale = change.and_then(|change| change.stale.clone());
        let title = change.map_or_default(|change| change.title.clone());
        let accept_tip = stale
            .clone()
            .unwrap_or_else(|| rg_i18n::trf("Accept: {title}", &[("title", &title)]));
        h_flex()
            .id("change-popover")
            .absolute()
            .left(px(left))
            .top(px(top))
            .p_1()
            .gap_1()
            .rounded(cx.theme().radius_lg)
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().popover)
            .shadow_md()
            .child(
                rg_ui::floating_button(
                    Button::new("change-accept").small().icon(IconName::Check),
                    cx,
                )
                .tooltip(accept_tip)
                .disabled(stale.is_some())
                .when(stale.is_some(), gpui_kit::Styled::cursor_default)
                .on_click(cx.listener(move |editor, _, window, cx| {
                    editor.decide(Verdict::Accept(index), window, cx);
                })),
            )
            .child(
                rg_ui::floating_button(Button::new("change-reject").small().icon(IconName::X), cx)
                    .tooltip(rg_i18n::trf("Reject: {title}", &[("title", &title)]))
                    .on_click(cx.listener(move |editor, _, window, cx| {
                        editor.decide(Verdict::Reject(index), window, cx);
                    })),
            )
            .test_support()
            .into_any_element()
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
