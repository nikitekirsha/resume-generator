//! Settings: a window of its own with the panes General, Agents, Import & export, Storage and
//! Keyboard. Every choice is kept as it is made.

mod agents_page;
mod files;
mod general;
mod keyboard;
mod storage;

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::setting::{
    SelectIndex, SettingGroup, SettingItem, SettingPage, Settings, SettingsState,
};
use gpui_kit::component::{ActiveTheme as _, TitleBar, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, Context, Entity, FocusHandle, Focusable, Global,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString, Styled as _,
    Subscription, TestSupportExt as _, Window, WindowBounds, WindowOptions, div, px, relative,
    size,
};
use rg_i18n::tr;
use rg_session::SessionError;
use rg_store::StoreStats;

use crate::commands::CloseWindow;
use crate::data::AppData;
use crate::notices::show_failure;
pub use general::{apply_interface_language, kit_locale};
pub use keyboard::Keyboard;

/// The key context of the Settings window.
pub const SETTINGS_CONTEXT: &str = "SettingsWindow";
/// The window's size when it opens.
const WINDOW_SIZE: (f32, f32) = (860., 600.);
/// The smallest the window gets.
const MIN_WINDOW_SIZE: (f32, f32) = (640., 420.);

/// A pane of the Settings window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    /// The interface language, defaults for new resumes, editing aids and updates.
    General,
    /// The agent server and what agents may do.
    Agents,
    /// The export defaults and the import.
    ImportExport,
    /// The data folder, backups and the version history.
    Storage,
    /// The shortcuts.
    Keyboard,
}

impl Pane {
    const ALL: [Self; 5] = [
        Self::General,
        Self::Agents,
        Self::ImportExport,
        Self::Storage,
        Self::Keyboard,
    ];

    fn index(self) -> usize {
        Self::ALL.iter().position(|pane| *pane == self).unwrap_or(0)
    }
}

/// The Settings window while it is open.
#[derive(Default)]
struct OpenSettings(Option<(AnyWindowHandle, Entity<SettingsWindow>)>);

impl Global for OpenSettings {}

/// Brings the Settings window to the front at `pane`, opening it when it is closed.
pub fn open(pane: Pane, cx: &mut App) {
    if let Some((handle, settings)) = window(cx) {
        let _ = handle.update(cx, |_, window, cx| {
            window.activate_window();
            settings.update(cx, |settings, cx| settings.show(pane, window, cx));
        });
        return;
    }
    let bounds = Bounds::centered(None, size(px(WINDOW_SIZE.0), px(WINDOW_SIZE.1)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(MIN_WINDOW_SIZE.0), px(MIN_WINDOW_SIZE.1))),
        ..TitleBar::window_options()
    };
    let opened = gpui_kit::open_window(options, cx, move |window, cx| {
        cx.new(|cx| SettingsWindow::new(pane, window, cx))
    });
    cx.spawn(async move |cx| {
        if let Ok(opened) = opened.await {
            cx.update(|cx| cx.default_global::<OpenSettings>().0 = Some(opened));
        }
    })
    .detach();
}

/// The Settings window and its content, while it is open.
pub fn window(cx: &mut App) -> Option<(AnyWindowHandle, Entity<SettingsWindow>)> {
    let (handle, settings) = cx.default_global::<OpenSettings>().0.clone()?;
    handle
        .update(cx, |_, _, _| ())
        .is_ok()
        .then_some((handle, settings))
}

/// The Settings window's content.
pub struct SettingsWindow {
    state: Entity<SettingsState>,
    focus: FocusHandle,
    keyboard: Entity<Keyboard>,
    /// The agent whose setup shows.
    client: Rc<Cell<usize>>,
    /// What the data folder holds, counted when the window opened and after each change.
    stats: Option<StoreStats>,
    /// The phone region, searchable.
    region: Entity<general::RegionSelect>,
    /// The interface language the regions are named in.
    regions_language: &'static str,
    _region_kept: Subscription,
}

impl SettingsWindow {
    fn new(pane: Pane, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let state = cx.new(|cx| SettingsState::new(window, cx));
        let keyboard = cx.new(|cx| Keyboard::new(window, cx));
        let region = general::region_select(window, cx);
        let region_kept = general::keep_region(&region, cx);
        let language = cx.global::<AppData>().interface_language();
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let mut settings = Self {
            state,
            focus,
            keyboard,
            client: Rc::new(Cell::new(0)),
            stats: None,
            region,
            regions_language: language,
            _region_kept: region_kept,
        };
        settings.count(cx);
        settings.show(pane, window, cx);
        settings
    }

    /// The pane on display.
    pub fn pane(&self, cx: &App) -> Pane {
        let index = self.state.read(cx).selected_index().page_ix;
        Pane::ALL.get(index).copied().unwrap_or(Pane::General)
    }

    /// Shows `pane`.
    pub fn show(&mut self, pane: Pane, window: &mut Window, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| {
            state.set_selected_index(
                SelectIndex {
                    page_ix: pane.index(),
                    group_ix: None,
                },
                cx,
            );
        });
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// The shortcuts pane's state.
    pub fn keyboard(&self) -> &Entity<Keyboard> {
        &self.keyboard
    }

    /// Counts what the data folder holds again.
    fn count(&mut self, cx: &mut Context<Self>) {
        self.stats = cx.global::<AppData>().workspace().stats().ok();
        cx.notify();
    }
}

impl Focusable for SettingsWindow {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for SettingsWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let language = cx.global::<AppData>().interface_language();
        if self.regions_language != language {
            general::relabel_regions(&self.region, window, cx);
            self.regions_language = language;
        }
        let this = cx.entity();
        let pages = [
            general::page(&self.region, cx),
            agents_page::page(&self.client, cx),
            files::page(cx),
            storage::page(&this, self.stats.as_ref(), cx),
            keyboard::page(&self.keyboard, cx),
        ];
        v_flex()
            .id("settings-window")
            .key_context(SETTINGS_CONTEXT)
            .track_focus(&self.focus)
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .text_sm()
            .on_action(|_: &CloseWindow, window, _| window.remove_window())
            .child(TitleBar::new().child(h_flex().w_full().justify_center().child(tr("Settings"))))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(Settings::new("settings").state(&self.state).pages(pages)),
            )
    }
}

/// The settings now.
fn current(cx: &App) -> rg_session::Settings {
    cx.global::<AppData>().settings()
}

/// Changes the settings and keeps them; a change that cannot be kept shows in the Settings
/// window.
fn change(cx: &mut App, edit: impl FnOnce(&mut rg_session::Settings)) {
    let changed = cx.global::<AppData>().change_settings(edit);
    report(changed, cx);
    cx.refresh_windows();
}

/// Shows a failure in the Settings window.
fn report(result: Result<(), SessionError>, cx: &mut App) {
    let Err(error) = result else {
        return;
    };
    if let Some((handle, _)) = window(cx) {
        let _ = handle.update(cx, |_, window, cx| {
            show_failure(&error.to_string(), window, cx);
        });
    }
}

/// A part of a pane: its heading, if it has one, and its rows.
struct Section {
    heading: Option<SharedString>,
    items: Vec<SettingItem>,
}

impl Section {
    /// A part under `heading`.
    fn new(heading: impl Into<SharedString>) -> Self {
        Self {
            heading: Some(heading.into()),
            items: Vec::new(),
        }
    }

    /// A part without a heading.
    fn untitled() -> Self {
        Self {
            heading: None,
            items: Vec::new(),
        }
    }

    fn item(mut self, item: SettingItem) -> Self {
        self.items.push(item);
        self
    }

    fn items(mut self, items: impl IntoIterator<Item = SettingItem>) -> Self {
        self.items.extend(items);
        self
    }
}

/// `page` holding `sections` as one group whose headings are rows of their own, so that the
/// sidebar lists the panes alone and not their sections under them.
fn pane(page: SettingPage, sections: impl IntoIterator<Item = Section>) -> SettingPage {
    let mut group = SettingGroup::new();
    for (index, section) in sections.into_iter().enumerate() {
        let after_another = index > 0;
        group = match section.heading {
            Some(heading) => group.item(heading_row(heading, after_another)),
            // Rows are 16 apart; an empty row doubles that between two sections.
            None if after_another => group.item(SettingItem::render(|_, _, _| div())),
            None => group,
        };
        group = group.items(section.items);
    }
    page.group(group)
}

/// The heading of a section, 32 under the section before it.
fn heading_row(heading: SharedString, after_another: bool) -> SettingItem {
    SettingItem::render(move |_, _, cx| {
        div()
            .when(after_another, gpui_kit::Styled::pt_4)
            .line_height(relative(1.25))
            .text_color(cx.theme().muted_foreground)
            .child(heading.clone())
    })
}

/// A row with `title`, `description` and a switch that shows and changes one setting; the whole
/// row flips it.
fn switch_row(
    id: &'static str,
    title: impl Into<SharedString>,
    description: Option<SharedString>,
    get: fn(&rg_session::Settings) -> bool,
    set: fn(&mut rg_session::Settings, bool),
) -> SettingItem {
    toggle_row(
        id,
        title,
        description,
        move |cx| get(&current(cx)),
        move |on, cx| change(cx, |settings| set(settings, on)),
    )
}

/// A row with `title`, `description` and a switch showing `get`; flipping it, by the switch or
/// anywhere on the row, calls `set` with the new state.
fn toggle_row(
    id: &'static str,
    title: impl Into<SharedString>,
    description: Option<SharedString>,
    get: impl Fn(&App) -> bool + 'static,
    set: impl Fn(bool, &mut App) + 'static,
) -> SettingItem {
    let title = title.into();
    let keywords: Vec<SharedString> = std::iter::once(title.clone())
        .chain(description.clone())
        .collect();
    let set = Rc::new(set);
    SettingItem::render(move |_, _, cx| {
        let set = Rc::clone(&set);
        rg_ui::switch_row(
            id,
            title.clone(),
            description.clone(),
            get(cx),
            move |on, _, cx| set(on, cx),
            cx,
        )
        .test_support()
    })
    .keywords(keywords)
}

/// The options of a dropdown: each value with its label.
fn options<V: Into<SharedString>, L: Into<SharedString>>(
    choices: impl IntoIterator<Item = (V, L)>,
) -> Vec<(SharedString, SharedString)> {
    choices
        .into_iter()
        .map(|(value, label)| (value.into(), label.into()))
        .collect()
}
