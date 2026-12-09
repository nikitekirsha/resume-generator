//! The inspector: tabs for the open version's design, its content and its screening check.

mod agent;
mod check;
mod content;
mod design;

use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, v_flex};
use gpui_kit::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, div,
};
use rg_i18n::tr;

use super::Editor;
use crate::commands;

pub use content::ContentControls;
pub use design::{Choice, DesignControls};

/// A tab of the inspector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InspectorTab {
    /// The theme, page, font and accent of the open version.
    Design,
    /// The job post and what the open version includes.
    Content,
    /// The screening check of the open version.
    Check,
    /// The agent server, the agents and the proposal waiting for review.
    Agent,
}

impl InspectorTab {
    /// The tabs in the order the bar shows them.
    const ALL: [Self; 4] = [Self::Design, Self::Content, Self::Check, Self::Agent];

    /// The tab's name on the bar.
    fn label(self) -> String {
        match self {
            Self::Design => tr("Design"),
            Self::Content => tr("Content"),
            Self::Check => tr("Check"),
            Self::Agent => tr("Agent"),
        }
        .into_owned()
    }
}

impl Editor {
    /// The tab the inspector shows.
    pub fn inspector_tab(&self) -> InspectorTab {
        self.inspector_tab
    }

    /// Shows `tab` in the inspector, and the inspector when it is hidden.
    pub(super) fn show_tab(&mut self, tab: InspectorTab, cx: &mut Context<Self>) {
        self.inspector_tab = tab;
        self.inspector_shown = true;
        cx.notify();
    }

    pub(super) fn open_design_tab(
        &mut self,
        _: &commands::OpenDesignTab,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_tab(InspectorTab::Design, cx);
    }

    pub(super) fn open_content_tab(
        &mut self,
        _: &commands::OpenContentTab,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_tab(InspectorTab::Content, cx);
    }

    pub(super) fn open_agent_tab(
        &mut self,
        _: &commands::OpenAgentTab,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_tab(InspectorTab::Agent, cx);
    }

    pub(super) fn open_check_tab(
        &mut self,
        _: &commands::OpenCheckTab,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_tab(InspectorTab::Check, cx);
    }
}

/// The inspector of `editor`: the tab bar and the open tab under it.
pub(super) fn render(
    editor: &mut Editor,
    window: &mut Window,
    cx: &mut Context<Editor>,
) -> impl IntoElement {
    let selected = InspectorTab::ALL
        .iter()
        .position(|tab| *tab == editor.inspector_tab)
        .unwrap_or_default();
    let body = match editor.inspector_tab {
        InspectorTab::Design => design::render(editor, cx).into_any_element(),
        InspectorTab::Content => content::render(editor, window, cx).into_any_element(),
        InspectorTab::Check => check::render(editor, cx).into_any_element(),
        InspectorTab::Agent => agent::render(editor, cx).into_any_element(),
    };
    v_flex()
        .size_full()
        .border_l_1()
        .border_color(cx.theme().border)
        .child(
            div().p_4().pb_0().child(
                TabBar::new("inspector-tabs")
                    .segmented()
                    .small()
                    .selected_index(selected)
                    .on_click(cx.listener(|editor, index: &usize, _, cx| {
                        if let Some(tab) = InspectorTab::ALL.get(*index) {
                            editor.show_tab(*tab, cx);
                        }
                    }))
                    .children(
                        InspectorTab::ALL
                            .iter()
                            .map(|tab| Tab::new().label(tab.label()).flex_1()),
                    ),
            ),
        )
        .child(
            div()
                .id("inspector")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(body),
        )
}
