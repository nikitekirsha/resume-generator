//! Settings → Agents: the local agent server, how an agent connects and what agents may do.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::radio::Radio;
use gpui_kit::component::setting::{SettingItem, SettingPage};
use gpui_kit::component::v_flex;
use gpui_kit::{
    App, IntoElement as _, ParentElement as _, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, div,
};
use rg_i18n::{tr, trf};
use rg_session::AgentMode;

use super::{Section, pane, toggle_row};
use crate::agents::{Agents, connect_instructions, mode_explanation, mode_title};
use crate::onboarding::computer;

/// What agents may do, in the order the choices are listed.
const MODES: [AgentMode; 3] = [
    AgentMode::AskFirst,
    AgentMode::ApplyAutomatically,
    AgentMode::ReadOnly,
];

/// The Agents pane; `client` is the agent whose setup shows.
pub(super) fn page(client: &Rc<Cell<usize>>, cx: &App) -> SettingPage {
    let server = toggle_row(
        "agent-server",
        tr("Run the local agent server"),
        Some(
            tr("Listens on 127.0.0.1 only. Off by default. Nothing is sent to the internet.")
                .into(),
        ),
        |cx| Agents::of(cx).read(cx).is_on(),
        |on, cx| Agents::of(cx).update(cx, |agents, cx| agents.set_on(on, cx)),
    );
    let problem = Agents::of(cx).read(cx).problem().map(str::to_owned);
    let client = Rc::clone(client);
    let page = SettingPage::new(tr("Agents"))
        .icon(IconName::Bot)
        .description(trf(
            "Let tools on {computer}, like Claude Code or Cursor, read and edit your resumes through MCP.",
            &[("computer", &computer())],
        ));
    pane(
        page,
        [
            Section::untitled()
                .item(server)
                .items(problem.map(|problem| {
                    SettingItem::render(move |_, _, cx| rg_ui::problem(problem.clone(), cx))
                })),
            Section::new(tr("Connect an agent")).item(SettingItem::render(move |_, _, cx| {
                connect_instructions(&client, cx)
            })),
            Section::new(tr("When an agent wants to edit"))
                .item(SettingItem::render(|_, _, cx| modes(cx))),
        ],
    )
}

/// One choice per mode, each with what it means; the whole row chooses it.
fn modes(cx: &App) -> gpui_kit::AnyElement {
    let chosen = Agents::mode(cx);
    v_flex()
        .w_full()
        .gap_1()
        .children(MODES.iter().enumerate().map(|(index, mode)| {
            let mode = *mode;
            let choose = move |cx: &mut App| {
                Agents::of(cx).update(cx, |agents, cx| agents.set_mode(mode, cx));
                cx.refresh_windows();
            };
            rg_ui::choice_row(("agent-mode-row", index), cx)
                .items_start()
                .on_click(move |_, _, cx| choose(cx))
                .child(
                    Radio::new(("agent-mode", index))
                        .checked(mode == chosen)
                        .accessibility_label(mode_title(mode))
                        .on_click(move |_, _, cx| choose(cx)),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_1()
                        .child(div().child(mode_title(mode)))
                        .child(rg_ui::caption(mode_explanation(mode), cx)),
                )
                .test_support()
        }))
        .into_any_element()
}
