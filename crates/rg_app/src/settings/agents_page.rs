//! Settings → Agents: the local agent server, how an agent connects and what agents may do.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::radio::Radio;
use gpui_kit::component::setting::{SettingField, SettingGroup, SettingItem, SettingPage};
use gpui_kit::component::v_flex;
use gpui_kit::{App, IntoElement as _, ParentElement as _, Styled as _, div};
use rg_i18n::{tr, trf};
use rg_session::AgentMode;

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
    let server = SettingItem::new(
        tr("Run the local agent server"),
        SettingField::switch(
            |cx| Agents::of(cx).read(cx).is_on(),
            |on, cx| Agents::of(cx).update(cx, |agents, cx| agents.set_on(on, cx)),
        ),
    )
    .description(
        tr("Listens on 127.0.0.1 only. Off by default. Nothing is sent to the internet.")
            .into_owned(),
    );
    let problem = Agents::of(cx).read(cx).problem().map(str::to_owned);
    let client = Rc::clone(client);
    SettingPage::new(tr("Agents"))
        .icon(IconName::Bot)
        .description(trf(
            "Let tools on {computer}, like Claude Code or Cursor, read and edit your resumes through MCP.",
            &[("computer", &computer())],
        ))
        .group(
            SettingGroup::new()
                .item(server)
                .items(problem.map(|problem| {
                    SettingItem::render(move |_, _, cx| rg_ui::problem(problem.clone(), cx))
                })),
        )
        .group(
            SettingGroup::new()
                .title(tr("Connect an agent"))
                .item(SettingItem::render(move |_, _, cx| {
                    connect_instructions(&client, cx)
                })),
        )
        .group(
            SettingGroup::new()
                .title(tr("When an agent wants to edit"))
                .item(SettingItem::render(|_, _, cx| modes(cx))),
        )
}

/// One choice per mode, each with what it means.
fn modes(cx: &App) -> gpui_kit::AnyElement {
    let chosen = Agents::mode(cx);
    v_flex()
        .w_full()
        .gap_3()
        .children(MODES.iter().enumerate().map(|(index, mode)| {
            let mode = *mode;
            v_flex()
                .gap_1()
                .child(
                    Radio::new(("agent-mode", index))
                        .label(mode_title(mode))
                        .checked(mode == chosen)
                        .on_click(move |_, _, cx| {
                            Agents::of(cx).update(cx, |agents, cx| agents.set_mode(mode, cx));
                            cx.refresh_windows();
                        }),
                )
                .child(
                    div()
                        .pl_6()
                        .child(rg_ui::caption(mode_explanation(mode), cx)),
                )
        }))
        .into_any_element()
}
