//! Settings → Keyboard: every command with its keys, found by name. Change records the next
//! keys pressed; keys another command answers to are refused and that command is named.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::setting::{SettingGroup, SettingItem, SettingPage};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, label::Label};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    Keystroke, ParentElement as _, SharedString, Styled as _, Subscription, Window, div,
};
use rg_i18n::{tr, trf};

use crate::commands::{self, Command};
use crate::data::AppData;
use crate::keymap::{self, Overrides};

/// What the Keyboard pane is doing.
pub struct Keyboard {
    search: Entity<InputState>,
    /// The command whose new keys are awaited.
    recording: Option<String>,
    /// The command that already answers to the keys last pressed while recording.
    taken_by: Option<String>,
    /// Takes the keys pressed in the Settings window while recording.
    listening: Option<Subscription>,
    _search: Subscription,
}

impl Keyboard {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(tr("Search commands")));
        let subscription = cx.subscribe(&search, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        Self {
            search,
            recording: None,
            taken_by: None,
            listening: None,
            _search: subscription,
        }
    }

    /// The command whose new keys are awaited.
    pub fn recording(&self) -> Option<&str> {
        self.recording.as_deref()
    }

    /// The name of the command that already answers to the keys last pressed.
    pub fn taken_by(&self) -> Option<&str> {
        self.taken_by.as_deref()
    }

    /// Waits for the next keys pressed in `window` and gives them to the command `id`.
    pub fn record(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.recording = Some(id.to_owned());
        self.taken_by = None;
        let target: AnyWindowHandle = window.window_handle();
        let keyboard = cx.entity().downgrade();
        self.listening = Some(cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle() != target || event.keystroke.is_modifier_key() {
                return;
            }
            cx.stop_propagation();
            let _ = keyboard.update(cx, |keyboard, cx| keyboard.pressed(&event.keystroke, cx));
        }));
        cx.notify();
    }

    /// Stops waiting for keys.
    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        self.recording = None;
        self.taken_by = None;
        self.listening = None;
        cx.notify();
    }

    fn pressed(&mut self, keystroke: &Keystroke, cx: &mut Context<Self>) {
        let Some(id) = self.recording.clone() else {
            return;
        };
        if keystroke.key == "escape" && !keystroke.modifiers.modified() {
            self.cancel(cx);
            return;
        }
        let Some(stored) = keymap::setting_from_keystroke(keystroke, cfg!(target_os = "macos"))
        else {
            return;
        };
        let Some(keys) = keymap::keys_from_setting(&stored) else {
            return;
        };
        let all = commands::commands();
        let overrides = overrides_now(cx);
        if let Some(other) = keymap::taken_by(&id, &keys, &all, &overrides) {
            self.taken_by = Some(other.label.clone());
            cx.notify();
            return;
        }
        let default = all
            .iter()
            .find(|command| command.id == id)
            .and_then(|command| command.keys.first())
            .is_some_and(|default| keymap::keystroke(default) == keymap::keystroke(&keys));
        let set = keymap::set_keys(&id, (!default).then_some(stored), cx);
        super::report(set, cx);
        self.cancel(cx);
    }
}

fn overrides_now(cx: &App) -> Overrides {
    cx.global::<AppData>().settings().keyboard.overrides
}

/// The commands the pane lists: those with keys or whose keys can be chosen.
fn listed(all: &[Command], overrides: &Overrides) -> Vec<usize> {
    all.iter()
        .enumerate()
        .filter(|(_, command)| {
            command.rebindable || !keymap::keys_in_force(command, overrides).is_empty()
        })
        .map(|(index, _)| index)
        .collect()
}

/// The Keyboard pane.
pub(super) fn page(keyboard: &Entity<Keyboard>, cx: &App) -> SettingPage {
    let all = commands::commands();
    let overrides = overrides_now(cx);
    let query = keyboard.read(cx).search.read(cx).value().to_lowercase();
    let shown: Vec<usize> = listed(&all, &overrides)
        .into_iter()
        .filter(|index| all[*index].label.to_lowercase().contains(query.trim()))
        .collect();
    let search = SettingItem::render({
        let keyboard = keyboard.clone();
        move |_, _, cx| {
            let search = keyboard.read(cx).search.clone();
            h_flex()
                .w_full()
                .gap_2()
                .child(
                    div()
                        .id("search-commands")
                        .flex_1()
                        .child(Input::new(&search).small()),
                )
                .child(
                    Button::new("reset-all-keys")
                        .outline()
                        .small()
                        .label(tr("Reset all"))
                        .disabled(overrides_now(cx).is_empty())
                        .on_click(|_, _, cx| {
                            let reset = keymap::reset_all(cx);
                            super::report(reset, cx);
                        }),
                )
        }
    });
    let rows: Vec<SettingItem> = if shown.is_empty() {
        let query = query.trim().to_owned();
        vec![SettingItem::render(move |_, _, cx| {
            rg_ui::caption(
                trf("No command matches \"{query}\".", &[("query", &query)]),
                cx,
            )
        })]
    } else {
        shown
            .into_iter()
            .map(|index| row(keyboard, &all[index]))
            .collect()
    };
    SettingPage::new(tr("Keyboard"))
        .icon(IconName::Keyboard)
        .description(tr(
            "Every command can be run from the palette; these are the shortcuts. Click Change, then press the new keys.",
        ).into_owned())
        .group(SettingGroup::new().item(search))
        .group(SettingGroup::new().items(rows))
}

/// One command: its name, its keys and Change, or while recording what to do.
fn row(keyboard: &Entity<Keyboard>, command: &Command) -> SettingItem {
    let id = command.id.clone();
    let label = command.label.clone();
    let rebindable = command.rebindable;
    let defaults: Vec<String> = command.keys.iter().map(|keys| (*keys).to_owned()).collect();
    let keyboard = keyboard.clone();
    SettingItem::render(move |_, _, cx| {
        let overrides = overrides_now(cx);
        let all = commands::commands();
        let keys = all.iter().find(|command| command.id == id).map_or_else(
            || defaults.clone(),
            |command| keymap::keys_in_force(command, &overrides),
        );
        let changed = overrides.contains_key(&id) && rebindable;
        let state = keyboard.read(cx);
        let recording = state.recording() == Some(id.as_str());
        let taken_by = state.taken_by().map(str::to_owned);
        h_flex()
            .w_full()
            .gap_3()
            .items_center()
            .child(div().flex_1().min_w_0().child(Label::new(label.clone())))
            .when(recording, |row| {
                row.child(rg_ui::caption(tr("Press the new shortcut..."), cx))
                    .children(taken_by.map(|name| {
                        Tag::warning()
                            .small()
                            .child(trf("Also used by {name}", &[("name", &name)]))
                    }))
                    .child(
                        Button::new(SharedString::from(format!("cancel-{id}")))
                            .ghost()
                            .small()
                            .label(tr("Cancel"))
                            .on_click({
                                let keyboard = keyboard.clone();
                                move |_, _, cx| keyboard.update(cx, Keyboard::cancel)
                            }),
                    )
            })
            .when(!recording, |row| {
                row.children(
                    keys.iter()
                        .filter_map(|keys| keymap::keystroke(keys))
                        .map(Kbd::new),
                )
                .when(changed, |row| {
                    let id = id.clone();
                    row.child(
                        Button::new(SharedString::from(format!("reset-{id}")))
                            .ghost()
                            .small()
                            .icon(IconName::RotateCcw)
                            .tooltip(tr("Reset to the default"))
                            .on_click(move |_, _, cx| {
                                let reset = keymap::set_keys(&id, None, cx);
                                super::report(reset, cx);
                            }),
                    )
                })
                // The keys the system gives a command (Quit, Hide…) are shown, not changed.
                .when(rebindable, |row| {
                    row.child(
                        Button::new(SharedString::from(format!("change-{id}")))
                            .outline()
                            .small()
                            .label(tr("Change"))
                            .on_click({
                                let (keyboard, id) = (keyboard.clone(), id.clone());
                                move |_, window, cx| {
                                    keyboard.update(cx, |keyboard, cx| {
                                        keyboard.record(&id, window, cx);
                                    });
                                }
                            }),
                    )
                })
            })
            .into_any_element()
    })
    .keywords([command.label.clone()])
}
