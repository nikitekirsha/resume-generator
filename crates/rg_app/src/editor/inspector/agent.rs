//! The Agent tab: whether the agent server runs, the agents seen, what they may do, the
//! proposal waiting for review and what agents did lately.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, div,
};
use rg_i18n::{tr, trf, trn};
use rg_mcp::ServerStatus;
use rg_session::{AgentMode, ChangeReview, Decision};

use crate::agents::{Agents, activity_line, last_seen_text, mode_explanation, mode_title};
use crate::data::AppData;
use crate::editor::proposal::verdict_tip;
use crate::editor::{Editor, ProposalView, Verdict};

/// The modes in the order the segmented control shows them.
const MODES: [AgentMode; 3] = [
    AgentMode::AskFirst,
    AgentMode::ApplyAutomatically,
    AgentMode::ReadOnly,
];
/// The most activity lines the tab shows, newest first.
const ACTIVITY_SHOWN: usize = 12;

/// The Agent tab of `editor`.
pub(super) fn render(editor: &Editor, cx: &mut Context<Editor>) -> impl IntoElement {
    let agents = Agents::of(cx);
    let (on, status) = {
        let agents = agents.read(cx);
        (agents.is_on(), agents.status().cloned())
    };
    let mut panel = rg_ui::panel().child(server_card(on, cx));
    if !on {
        panel = panel.child(rg_ui::caption(
            tr("Tools like Claude Code or Cursor can read your resumes and propose edits while the server is on. It listens on this Mac only, and every proposed change waits for your approval."),
            cx,
        ));
    }
    panel = panel.child(connected(status.as_ref(), cx)).child(modes(cx));
    if let Some(proposal) = editor.proposal() {
        panel = panel.child(waiting(proposal, editor.location().1, cx));
    }
    panel.child(activity(status.as_ref(), cx))
}

/// The server's state and its switch.
fn server_card(on: bool, cx: &mut Context<Editor>) -> impl IntoElement {
    let agents = Agents::of(cx);
    let (title, detail, dot) = if on {
        (
            tr("Agent server is on"),
            tr("Local only · 127.0.0.1"),
            cx.theme().success,
        )
    } else {
        (
            tr("Agent server is off"),
            tr("Nothing is listening"),
            cx.theme().muted_foreground,
        )
    };
    rg_ui::card(cx).p_3().child(
        h_flex()
            .gap_3()
            .items_center()
            .child(div().flex_none().size_2().rounded_full().bg(dot))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().font_semibold().child(title))
                    .child(rg_ui::caption(detail, cx)),
            )
            .child(
                Switch::new("agent-server-switch")
                    .checked(on)
                    .accessibility_label(tr("Run the local agent server"))
                    .on_click(move |on, _, cx| {
                        agents.update(cx, |agents, cx| agents.set_on(*on, cx));
                    }),
            ),
    )
}

/// The agents seen since the server started.
fn connected(status: Option<&ServerStatus>, cx: &App) -> impl IntoElement {
    let section = rg_ui::section(tr("Connected"), cx);
    let seen = status.map_or_default(|status| status.agents.as_slice());
    if seen.is_empty() {
        return section.child(rg_ui::caption(tr("No agent has connected yet."), cx));
    }
    let now = cx.global::<AppData>().workspace().now();
    section.children(seen.iter().map(|agent| {
        let connected = agent.connections > 0;
        let state: AnyElement = if connected {
            Tag::success()
                .small()
                .child(last_seen_text(now, agent.last_seen))
                .into_any_element()
        } else {
            rg_ui::caption(tr("not connected"), cx).into_any_element()
        };
        h_flex()
            .w_full()
            .gap_2()
            .items_center()
            .child(
                Icon::new(IconName::SquareTerminal)
                    .small()
                    .text_color(cx.theme().muted_foreground),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .when(!connected, |name| {
                        name.text_color(cx.theme().muted_foreground)
                    })
                    .child(rg_session::agent_name(&agent.name)),
            )
            .child(state)
    }))
}

/// What agents may do, what that means, and the way to connect one.
fn modes(cx: &mut Context<Editor>) -> impl IntoElement {
    let mode = Agents::mode(cx);
    let selected = MODES.iter().position(|m| *m == mode).unwrap_or_default();
    let agents = Agents::of(cx);
    rg_ui::section(tr("When an agent edits"), cx)
        .child(
            TabBar::new("agent-mode")
                .segmented()
                .small()
                .selected_index(selected)
                .on_click(move |index: &usize, _, cx| {
                    if let Some(mode) = MODES.get(*index) {
                        agents.update(cx, |agents, cx| agents.set_mode(*mode, cx));
                    }
                })
                .children(
                    MODES
                        .iter()
                        .map(|mode| Tab::new().label(mode_title(*mode)).flex_1()),
                ),
        )
        .child(rg_ui::caption(mode_explanation(mode), cx))
        .child(
            Button::new("connect-agent")
                .outline()
                .w_full()
                .icon(IconName::Plug)
                .label(tr("Connect an agent..."))
                .on_click(|_, _, cx| crate::settings::open(crate::settings::Pane::Agents, cx)),
        )
}

/// The proposal waiting for review: every change with its own accept and reject.
fn waiting(proposal: &ProposalView, open: &str, cx: &mut Context<Editor>) -> impl IntoElement {
    let pending = proposal.pending();
    rg_ui::section(
        trn(
            pending as u64,
            "Waiting for review: {count} change",
            "Waiting for review: {count} changes",
            &[],
        ),
        cx,
    )
    .child(
        h_flex()
            .w_full()
            .gap_2()
            .child(
                Button::new("tab-accept-all")
                    .primary()
                    .flex_1()
                    .label(tr("Accept all"))
                    .on_click(cx.listener(|editor, _, window, cx| {
                        editor.decide(Verdict::AcceptAll, window, cx);
                    })),
            )
            .child(
                Button::new("tab-reject-all")
                    .outline()
                    .flex_1()
                    .label(tr("Reject all"))
                    .on_click(cx.listener(|editor, _, window, cx| {
                        editor.decide(Verdict::RejectAll, window, cx);
                    })),
            ),
    )
    .children(
        proposal
            .changes()
            .iter()
            .map(|change| change_row(change, proposal, open, cx).into_any_element()),
    )
}

/// One proposed change: its kind and title, what it changes in words, the agent's reason, the
/// version it is in when that is not the open one, and accept and reject while it is
/// undecided. Clicking it looks at the change where it shows.
fn change_row(
    change: &ChangeReview,
    proposal: &ProposalView,
    open: &str,
    cx: &mut Context<Editor>,
) -> impl IntoElement {
    let index = change.index;
    let looked_at = proposal.card_open() && proposal.current() == index;
    let decided = match change.decision {
        Decision::Pending => None,
        Decision::Accepted => Some(tr("Accepted")),
        Decision::Rejected => Some(tr("Rejected")),
    };
    let hover = cx.theme().accent;
    let text = v_flex()
        .id(("agent-change", index))
        .flex_1()
        .min_w_0()
        .gap_1()
        .mx_neg_2()
        .px_2()
        .py_1()
        .rounded(cx.theme().radius)
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .when(looked_at, |row| row.bg(hover))
        .on_click(cx.listener(move |editor, _, window, cx| {
            editor.review_change(index, window, cx);
        }))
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
                        .child(change.title.clone()),
                ),
        )
        .children(change.details.iter().map(|line| {
            rg_ui::caption(line.clone(), cx)
                .line_clamp(2)
                .text_ellipsis()
        }))
        .children((!change.reason.is_empty()).then(|| rg_ui::caption(change.reason.clone(), cx)))
        .children(
            (change.version_name != open).then(|| {
                rg_ui::caption(trf("In \"{name}\"", &[("name", &change.version_name)]), cx)
            }),
        )
        .children(change.stale.clone().map(|stale| {
            div()
                .text_xs()
                .text_color(cx.theme().warning)
                .child(SharedString::from(stale))
        }))
        .test_support();
    let row = h_flex().w_full().gap_2().items_start().child(text);
    if let Some(decided) = decided {
        return row.child(rg_ui::caption(decided, cx));
    }
    row.child(
        Button::new(("tab-accept", index))
            .ghost()
            .small()
            .icon(IconName::Check)
            .tooltip(
                change
                    .stale
                    .clone()
                    .unwrap_or_else(|| verdict_tip(true, change)),
            )
            .disabled(change.stale.is_some())
            .on_click(cx.listener(move |editor, _, window, cx| {
                editor.decide(Verdict::Accept(index), window, cx);
            })),
    )
    .child(
        Button::new(("tab-reject", index))
            .ghost()
            .small()
            .icon(IconName::X)
            .tooltip(verdict_tip(false, change))
            .on_click(cx.listener(move |editor, _, window, cx| {
                editor.decide(Verdict::Reject(index), window, cx);
            })),
    )
}

/// What agents did lately, newest first.
fn activity(status: Option<&ServerStatus>, cx: &App) -> impl IntoElement {
    let section = rg_ui::section(tr("Activity"), cx);
    let entries = status.map_or_default(|status| status.activity.as_slice());
    if entries.is_empty() {
        return section.child(rg_ui::caption(tr("Nothing yet."), cx));
    }
    section.children(
        entries
            .iter()
            .take(ACTIVITY_SHOWN)
            .map(|entry| rg_ui::caption(activity_line(entry), cx).truncate()),
    )
}
