//! The keys in force: each command's default keys or the ones chosen in Settings → Keyboard, the
//! fixed keys of editing text, of the tour and of the outline, and changing them while the
//! application runs. A changed command first loses the keys it had, so they do nothing
//! afterwards, then gets its new ones.

use std::collections::BTreeMap;
use std::rc::Rc;

use gpui_kit::component::kbd::Kbd;
use gpui_kit::{
    Action, App, KeyBinding, KeyBindingContextPredicate, Keystroke, OperatingSystem, Unbind,
};
use rg_session::SessionError;

use crate::commands::{
    self, ClosePreview, CloseWindow, Command, EndTour, LineBreak, NextField, NextStep,
    OUTLINE_CONTEXT, OpenSelected, PAGE_CONTEXT, PreviousField, PreviousStep, Return, SelectNext,
    SelectPrevious, StopEditing, TOUR_CONTEXT, ToggleOwnText,
};
use crate::data::AppData;
use crate::settings::SETTINGS_CONTEXT;

/// Commands' keys as the settings store them, by command id.
pub type Overrides = BTreeMap<String, String>;

/// The keys of a field being edited that are not commands: moving the caret, selecting,
/// deleting, the clipboard, Return, Tab and Esc. They are fixed.
fn page_keys() -> Vec<(&'static str, Box<dyn Action>)> {
    let mut keys = rg_page::keys::text_keys();
    keys.extend([
        ("enter", Box::new(Return) as Box<dyn Action>),
        ("shift-enter", Box::new(LineBreak)),
        ("tab", Box::new(NextField)),
        ("shift-tab", Box::new(PreviousField)),
        ("escape", Box::new(StopEditing)),
        ("secondary-shift-o", Box::new(ToggleOwnText)),
    ]);
    keys
}

/// The tour's keys: → and Return go on, ← goes back, Esc ends it.
fn tour_keys() -> Vec<(&'static str, Box<dyn Action>)> {
    vec![
        ("right", Box::new(NextStep)),
        ("enter", Box::new(NextStep)),
        ("left", Box::new(PreviousStep)),
        ("escape", Box::new(EndTour)),
    ]
}

/// The outline's keys: ↑ and ↓ move between rows, Return opens one.
fn outline_keys() -> Vec<(&'static str, Box<dyn Action>)> {
    vec![
        ("up", Box::new(SelectPrevious)),
        ("down", Box::new(SelectNext)),
        ("enter", Box::new(OpenSelected)),
    ]
}

fn context_of(name: Option<&str>) -> Option<Rc<KeyBindingContextPredicate>> {
    name.and_then(|name| KeyBindingContextPredicate::parse(name).ok())
        .map(Rc::new)
}

fn binding(
    keys: &str,
    action: Box<dyn Action>,
    context: Option<&str>,
    cx: &App,
) -> Option<KeyBinding> {
    KeyBinding::load(keys, action, context_of(context), false, None, cx).ok()
}

/// Binds every command's keys in force and the fixed keys of the page, the tour and the outline.
pub fn bind_keys(cx: &mut App) {
    let overrides = cx.global::<AppData>().settings().keyboard.overrides;
    let mut bindings = Vec::new();
    for command in commands::commands() {
        for keys in keys_in_force(&command, &overrides) {
            for context in command.contexts() {
                bindings.extend(binding(&keys, command.action.boxed_clone(), context, cx));
            }
        }
    }
    let fixed = [
        (
            Some(commands::CONTEXT),
            vec![("escape", Box::new(ClosePreview) as Box<dyn Action>)],
        ),
        (Some(PAGE_CONTEXT), page_keys()),
        (Some(OUTLINE_CONTEXT), outline_keys()),
        (Some(TOUR_CONTEXT), tour_keys()),
        (
            Some(SETTINGS_CONTEXT),
            vec![("escape", Box::new(CloseWindow) as Box<dyn Action>)],
        ),
    ];
    for (context, keys) in fixed {
        for (keys, action) in keys {
            bindings.extend(binding(keys, action, context, cx));
        }
    }
    cx.bind_keys(bindings);
}

/// Gives the command `id` the keys `stored` (as the settings write them), or its default keys
/// back with `None`, keeps the choice in the settings and binds it at once.
pub fn set_keys(id: &str, stored: Option<String>, cx: &mut App) -> Result<(), SessionError> {
    change_overrides(cx, |overrides| match stored {
        Some(stored) => {
            overrides.insert(id.to_owned(), stored);
        }
        None => {
            overrides.remove(id);
        }
    })
}

/// Gives every command its default keys back.
pub fn reset_all(cx: &mut App) -> Result<(), SessionError> {
    change_overrides(cx, BTreeMap::clear)
}

fn change_overrides(cx: &mut App, change: impl FnOnce(&mut Overrides)) -> Result<(), SessionError> {
    let data = cx.global::<AppData>();
    let before = data.settings().keyboard.overrides;
    data.change_settings(|settings| change(&mut settings.keyboard.overrides))?;
    let after = cx.global::<AppData>().settings().keyboard.overrides;
    rebind(&before, &after, cx);
    crate::menus::set_menus(cx);
    cx.refresh_windows();
    Ok(())
}

/// Moves every command whose keys differ between `before` and `after` to its new keys: its old
/// keys are unbound first, so that they no longer run it.
fn rebind(before: &Overrides, after: &Overrides, cx: &mut App) {
    let mut bindings = Vec::new();
    for command in commands::commands() {
        let (old, new) = (
            keys_in_force(&command, before),
            keys_in_force(&command, after),
        );
        if old == new {
            continue;
        }
        for context in command.contexts() {
            for keys in &old {
                let unbind = Unbind(command.action.name().into());
                bindings.extend(binding(keys, Box::new(unbind), context, cx));
            }
            for keys in &new {
                bindings.extend(binding(keys, command.action.boxed_clone(), context, cx));
            }
        }
    }
    cx.bind_keys(bindings);
}

/// The keys `command` answers to: the ones stored for it when it may be rebound and they can
/// be read, else its defaults.
pub fn keys_in_force(command: &Command, overrides: &Overrides) -> Vec<String> {
    let chosen = overrides
        .get(&command.id)
        .filter(|_| command.rebindable)
        .and_then(|stored| keys_from_setting(stored));
    match chosen {
        Some(keys) => vec![keys],
        None => command.keys.iter().map(|keys| (*keys).to_owned()).collect(),
    }
}

/// The command other than `id` that already answers to `keys` (in the keymap's notation),
/// when one does.
pub fn taken_by<'a>(
    id: &str,
    keys: &str,
    all: &'a [Command],
    overrides: &Overrides,
) -> Option<&'a Command> {
    let wanted = keystroke(keys)?;
    all.iter()
        .filter(|command| command.id != id)
        .find(|command| {
            keys_in_force(command, overrides)
                .iter()
                .filter_map(|keys| keystroke(keys))
                .any(|other| other == wanted)
        })
}

/// The keys in force of the command `id` as this platform writes them ("⌘Z" on a Mac, "Ctrl+Z"
/// elsewhere); empty when the command has none. The commands sentences name this way (undo,
/// marking a state, search) have default keys, and a chosen shortcut only replaces them.
pub fn keys_text(id: &str, cx: &App) -> String {
    let overrides = cx.global::<AppData>().settings().keyboard.overrides;
    commands::commands()
        .iter()
        .find(|command| command.id == id)
        .and_then(|command| keys_in_force(command, &overrides).into_iter().next())
        .and_then(|keys| keystroke(&keys))
        .map_or_else(String::new, |keystroke| Kbd::format(&keystroke))
}

/// `keys` in the keymap's notation as a keystroke of this platform, `secondary` resolved.
pub fn keystroke(keys: &str) -> Option<Keystroke> {
    let os = if cfg!(target_os = "macos") {
        OperatingSystem::Mac
    } else if cfg!(target_os = "windows") {
        OperatingSystem::Windows
    } else {
        OperatingSystem::Linux
    };
    Keystroke::parse_with_os(keys, os).ok()
}

/// Reads keys as the settings store them (`cmd+shift+n`: modifiers and a key joined by `+`,
/// `cmd` for Command on a Mac and Control elsewhere, `ctrl` for the Control key everywhere)
/// into the keymap's notation. `None` when they cannot be bound: an unknown key or modifier, a
/// modifier twice, both `cmd` and `ctrl`, or neither of them, since a bare key would take
/// typing away.
pub fn keys_from_setting(stored: &str) -> Option<String> {
    let lower = stored.to_lowercase();
    let mut parts: Vec<&str> = lower.split('+').collect();
    let key = key_name(parts.pop()?)?;
    let mut modifiers = Vec::new();
    for part in parts {
        let modifier = match part {
            "cmd" => "secondary",
            "ctrl" | "alt" | "shift" => part,
            _ => return None,
        };
        if modifiers.contains(&modifier) {
            return None;
        }
        modifiers.push(modifier);
    }
    let command = modifiers.contains(&"secondary");
    let control = modifiers.contains(&"ctrl");
    if command == control {
        return None;
    }
    modifiers.push(key);
    Some(modifiers.join("-"))
}

/// The keys of a key press as the settings store them, or `None` when they cannot be a
/// shortcut: a key that cannot be stored, or neither Command (Control off a Mac) nor the
/// Control key on a Mac held. `mac` says whether Command is the main modifier.
pub fn setting_from_keystroke(keystroke: &Keystroke, mac: bool) -> Option<String> {
    let modifiers = &keystroke.modifiers;
    let (command, control) = if mac {
        (modifiers.platform, modifiers.control)
    } else {
        (modifiers.control, false)
    };
    if command == control || (!mac && modifiers.platform) || modifiers.function {
        return None;
    }
    let key = stored_key_name(&keystroke.key.to_lowercase())?;
    let mut parts = vec![if command { "cmd" } else { "ctrl" }];
    if modifiers.alt {
        parts.push("alt");
    }
    if modifiers.shift {
        parts.push("shift");
    }
    parts.push(&key);
    Some(parts.join("+"))
}

/// The name the settings store a key of the keymap under.
fn stored_key_name(key: &str) -> Option<String> {
    let named = match key {
        "\\" => "backslash",
        "=" | "+" => "equal",
        "-" => "minus",
        "[" => "bracketleft",
        "]" => "bracketright",
        "," => "comma",
        "." => "period",
        "/" => "slash",
        ";" => "semicolon",
        "'" => "quote",
        "`" => "backquote",
        "space" => "space",
        _ => "",
    };
    if !named.is_empty() {
        return Some(named.to_owned());
    }
    if key.len() == 1 && key.chars().all(|c| c.is_ascii_digit()) {
        return Some(format!("digit{key}"));
    }
    key_name(key).map(str::to_owned)
}

/// The keymap's name of a key as the settings store it.
fn key_name(stored: &str) -> Option<&str> {
    let named = match stored {
        "backslash" => "\\",
        "equal" => "=",
        "minus" => "-",
        "bracketleft" => "[",
        "bracketright" => "]",
        "comma" => ",",
        "period" => ".",
        "slash" => "/",
        "semicolon" => ";",
        "quote" => "'",
        "backquote" => "`",
        "space" => "space",
        _ => "",
    };
    if !named.is_empty() {
        return Some(named);
    }
    if let Some(digit) = stored.strip_prefix("digit") {
        return (digit.len() == 1 && digit.chars().all(|c| c.is_ascii_digit())).then_some(digit);
    }
    let letter = stored.len() == 1 && stored.chars().all(|c| c.is_ascii_lowercase());
    let function = stored
        .strip_prefix('f')
        .and_then(|number| number.parse::<u8>().ok())
        .is_some_and(|number| (1..=12).contains(&number));
    (letter || function).then_some(stored)
}

#[cfg(test)]
mod tests {
    use gpui_kit::Modifiers;

    use super::*;

    #[test]
    fn stored_keys_read_into_the_keymaps_notation() {
        assert_eq!(
            keys_from_setting("cmd+shift+n").as_deref(),
            Some("secondary-shift-n")
        );
        assert_eq!(
            keys_from_setting("ctrl+alt+f1").as_deref(),
            Some("ctrl-alt-f1")
        );
        assert_eq!(
            keys_from_setting("cmd+backslash").as_deref(),
            Some("secondary-\\")
        );
        assert_eq!(
            keys_from_setting("CMD+Digit3").as_deref(),
            Some("secondary-3")
        );
    }

    #[test]
    fn keys_without_command_or_control_are_not_bound() {
        assert_eq!(keys_from_setting("shift+n"), None);
        assert_eq!(keys_from_setting("n"), None);
        assert_eq!(keys_from_setting("cmd+ctrl+n"), None);
        assert_eq!(keys_from_setting("cmd+cmd+n"), None);
        assert_eq!(keys_from_setting("cmd+hyper+n"), None);
        assert_eq!(keys_from_setting("cmd+f13"), None);
        assert_eq!(keys_from_setting("cmd+enter"), None);
    }

    #[test]
    fn a_stored_shortcut_replaces_the_default_unless_the_command_is_fixed() {
        let overrides = BTreeMap::from([
            ("zoom-in".to_owned(), "cmd+shift+i".to_owned()),
            ("undo".to_owned(), "cmd+u".to_owned()),
            ("zoom-out".to_owned(), "nonsense".to_owned()),
        ]);
        let all = commands::commands();
        let find = |id: &str| all.iter().find(|c| c.id == id).unwrap();
        assert_eq!(
            keys_in_force(find("zoom-in"), &overrides),
            ["secondary-shift-i"]
        );
        assert_eq!(keys_in_force(find("undo"), &overrides), ["secondary-z"]);
        assert_eq!(keys_in_force(find("zoom-out"), &overrides), ["secondary--"]);
    }

    #[test]
    fn the_commands_sentences_name_by_their_keys_always_have_keys() {
        // "You can undo this with {keys}.", "Marked with {shortcut}" and the tour's steps.
        let all = commands::commands();
        for id in ["undo", "mark-state", "search"] {
            let command = all.iter().find(|c| c.id == id).unwrap();
            assert!(
                command.keys.iter().any(|keys| keystroke(keys).is_some()),
                "{id} has no default keys"
            );
        }
    }

    #[test]
    fn every_command_has_its_own_id() {
        let all = commands::commands();
        let mut ids: Vec<&str> = all.iter().map(|c| c.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), all.len());
    }

    fn press(key: &str, modifiers: Modifiers) -> Keystroke {
        Keystroke {
            modifiers,
            key: key.to_owned(),
            key_char: None,
        }
    }

    #[test]
    fn a_key_press_is_stored_with_command_on_a_mac_and_control_elsewhere() {
        let command_shift = Modifiers {
            platform: true,
            shift: true,
            ..Modifiers::default()
        };
        assert_eq!(
            setting_from_keystroke(&press("n", command_shift), true).as_deref(),
            Some("cmd+shift+n")
        );
        let control_alt = Modifiers {
            control: true,
            alt: true,
            ..Modifiers::default()
        };
        assert_eq!(
            setting_from_keystroke(&press("\\", control_alt), true).as_deref(),
            Some("ctrl+alt+backslash")
        );
        assert_eq!(
            setting_from_keystroke(&press("\\", control_alt), false).as_deref(),
            Some("cmd+alt+backslash")
        );
        assert_eq!(
            setting_from_keystroke(&press("3", Modifiers::command()), true).as_deref(),
            Some("cmd+digit3")
        );
    }

    #[test]
    fn a_key_press_without_command_or_with_an_unstorable_key_is_no_shortcut() {
        assert_eq!(
            setting_from_keystroke(&press("n", Modifiers::none()), true),
            None
        );
        assert_eq!(
            setting_from_keystroke(&press("n", Modifiers::shift()), true),
            None
        );
        assert_eq!(
            setting_from_keystroke(&press("enter", Modifiers::command()), true),
            None
        );
        let both = Modifiers {
            platform: true,
            control: true,
            ..Modifiers::default()
        };
        assert_eq!(setting_from_keystroke(&press("n", both), true), None);
    }

    #[test]
    fn a_recorded_press_reads_back_as_the_same_keys() {
        let press = press("l", Modifiers::command_shift());
        let stored = setting_from_keystroke(&press, true).unwrap();
        let keys = keys_from_setting(&stored).unwrap();
        assert_eq!(keys, "secondary-shift-l");
    }

    #[test]
    fn keys_another_command_answers_to_name_that_command() {
        let all = commands::commands();
        let overrides = Overrides::new();
        let taken = taken_by("zoom-in", "secondary-e", &all, &overrides).map(|c| c.id.as_str());
        assert_eq!(taken, Some("export-pdf"));
        assert!(taken_by("export-pdf", "secondary-e", &all, &overrides).is_none());
        assert!(taken_by("zoom-in", "secondary-shift-y", &all, &overrides).is_none());
        let moved = Overrides::from([("export-pdf".to_owned(), "cmd+shift+y".to_owned())]);
        assert!(taken_by("zoom-in", "secondary-e", &all, &moved).is_none());
        let taken = taken_by("zoom-in", "secondary-shift-y", &all, &moved).map(|c| c.id.as_str());
        assert_eq!(taken, Some("export-pdf"));
    }
}
