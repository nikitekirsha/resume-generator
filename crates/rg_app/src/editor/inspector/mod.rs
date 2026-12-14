//! The inspector: tabs for the open version's design, its content and its screening check.

mod agent;
mod check;
mod content;
mod design;

use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, Size, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
    StatefulInteractiveElement as _, Styled, Window, div, px,
};
use rg_i18n::tr;

use super::{Editor, INSPECTOR_WIDTH};
use crate::commands;

pub use content::ContentControls;
pub use design::DesignControls;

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

/// How the tab bar fits the four labels of the interface language into the panel at its
/// narrowest: small tabs sharing the bar when they fit, else extra small ones, else extra small
/// ones at their own width with the longest labels cut.
struct TabsFit {
    size: Size,
    max_width: Option<Pixels>,
}

impl TabsFit {
    /// The bar's width at the panel's narrowest, without the bar's padding and the gaps
    /// between tabs.
    const ROOM: f32 = INSPECTOR_WIDTH - 32. - 12.;
    /// How far labels may run into their tab's padding before a smaller size is used.
    const SLACK: f32 = 8.;

    fn of(window: &mut Window) -> Self {
        let rem = window.rem_size();
        let mut widths = |font: Pixels, padding: f32| -> Vec<f32> {
            InspectorTab::ALL
                .iter()
                .map(|tab| f32::from(text_width(&tab.label(), font, window)) + 2. * padding)
                .collect()
        };
        // The kit's text size and padding of a segmented tab of each size.
        let small = widths(rem * 0.875, 10.);
        if small.iter().sum::<f32>() <= Self::ROOM + Self::SLACK {
            return Self {
                size: Size::Small,
                max_width: None,
            };
        }
        let extra_small = widths(rem * 0.75, 8.);
        Self {
            size: Size::XSmall,
            max_width: widest_allowed(&extra_small, Self::ROOM + Self::SLACK).map(px),
        }
    }

    /// Whether the tabs share the bar evenly; tabs with a cap keep their own width.
    fn share(&self) -> bool {
        self.max_width.is_none()
    }
}

/// The largest width that tabs of `widths` may take so that together they fit in `room`;
/// `None` when they fit as they are.
fn widest_allowed(widths: &[f32], room: f32) -> Option<f32> {
    if widths.iter().sum::<f32>() <= room {
        return None;
    }
    let mut sorted = widths.to_vec();
    sorted.sort_by(f32::total_cmp);
    let mut left = room;
    let mut tabs_left = sorted.iter().map(|_| 1.).sum::<f32>();
    for width in &sorted {
        let even = left / tabs_left;
        if *width > even {
            return Some(even);
        }
        left -= width;
        tabs_left -= 1.;
    }
    None
}

/// The width of `text` in the window's font at `size`.
fn text_width(text: &str, size: Pixels, window: &mut Window) -> Pixels {
    let run = window.text_style().to_run(text.len());
    window
        .text_system()
        .shape_line(text.to_owned().into(), size, &[run], None)
        .width
}

/// The inspector of `editor`: the tab bar and the open tab under it.
pub(super) fn render(
    editor: &mut Editor,
    window: &mut Window,
    cx: &mut Context<Editor>,
) -> impl IntoElement {
    let tabs = TabsFit::of(window);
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
                    .with_size(tabs.size)
                    .when_some(tabs.max_width, TabBar::max_width)
                    .selected_index(selected)
                    .on_click(cx.listener(|editor, index: &usize, _, cx| {
                        if let Some(tab) = InspectorTab::ALL.get(*index) {
                            editor.show_tab(*tab, cx);
                        }
                    }))
                    .children(InspectorTab::ALL.iter().map(|tab| {
                        Tab::new()
                            .label(tab.label())
                            .when(tabs.share(), Styled::flex_1)
                    })),
            ),
        )
        .child(
            div()
                .id("inspector")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&editor.inspector_scroll)
                .child(body),
        )
}

#[cfg(test)]
mod tests {
    use super::widest_allowed;

    #[test]
    fn tabs_that_fit_keep_their_widths() {
        assert_eq!(widest_allowed(&[60., 50., 40.], 150.), None);
    }

    #[test]
    fn only_the_widest_tabs_are_cut_to_fit() {
        assert_eq!(widest_allowed(&[64., 40., 64., 88.], 240.), Some(72.));
        assert_eq!(widest_allowed(&[80., 80.], 120.), Some(60.));
    }
}
