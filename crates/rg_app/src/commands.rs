//! The editor's commands: one list that gives every command its label, icon and keys, and from
//! which the key bindings, the command palette and the tooltips are made. The keys a person
//! chose in the settings replace the defaults. The keys of editing text on the page, which are
//! not commands, are bound from the same place.

use std::collections::BTreeMap;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::{Action, App, KeyBinding, KeyBindingContextPredicate, actions};
use rg_i18n::{tr, trf};

use crate::data::AppData;

/// The key context of the editor's shortcuts.
pub const CONTEXT: &str = "Editor";
/// The key context of a field being edited on the page, inside the editor's.
pub const PAGE_CONTEXT: &str = "PageEditor";

/// The keys of "Go to section" 1 to 9.
const SECTION_KEYS: [&str; 9] = [
    "secondary-shift-1",
    "secondary-shift-2",
    "secondary-shift-3",
    "secondary-shift-4",
    "secondary-shift-5",
    "secondary-shift-6",
    "secondary-shift-7",
    "secondary-shift-8",
    "secondary-shift-9",
];

actions!(
    editor,
    [
        /// Opens the command palette.
        OpenPalette,
        /// Writes the PDF of the open version into the PDF folder.
        ExportPdf,
        /// Takes back the last change.
        Undo,
        /// Makes the change taken back again.
        Redo,
        /// Shows or hides the outline.
        ToggleOutline,
        /// Shows or hides the inspector.
        ToggleInspector,
        /// Makes the page larger.
        ZoomIn,
        /// Makes the page smaller.
        ZoomOut,
        /// Shows the page at its printed size.
        ActualSize,
        /// Fits the page's width to the desk and keeps it fitted.
        FitWidth,
        /// Keeps the current state in the version history.
        MarkState,
        /// Opens the version above the open one.
        PreviousVersion,
        /// Opens the version below the open one.
        NextVersion,
        /// Switches to the resume's next language.
        NextLanguage,
        /// Leaves the editor for the library.
        GoToLibrary,
        /// Shows the page alone, without the panels.
        Preview,
        /// Brings the panels back after the preview.
        ClosePreview,
        /// Copies the entry being edited, or the one under the pointer, below it.
        DuplicateEntry,
        /// Asks, then deletes the entry or the section being edited or under the pointer.
        DeleteBlock,
        /// Asks how a new version starts, then creates and opens it.
        NewVersion,
        /// Shows the design of the open version in the inspector.
        OpenDesignTab,
        /// Shows the job post and what the open version includes in the inspector.
        OpenContentTab,
        /// Shows the screening check of the open version in the inspector.
        OpenCheckTab,
        /// Shows the agent server and the proposal waiting for review in the inspector.
        OpenAgentTab,
        /// Opens the Fill a form window for the open resume.
        FillForm,
        /// Shows how the job post's keywords match the open version.
        MatchKeywords,
        /// Unticks the bullets without a keyword of the job post, as one undo step.
        FitToJob,
        /// Shows the open version as the plain text a parser receives.
        ViewAsParser,
        /// Copies the open version as plain text.
        CopyPlainText,
        /// Opens the saved states of the resume.
        VersionHistory,
        /// Opens the languages of the resume.
        EditLanguages,
    ]
);

actions!(
    page_editor,
    [
        /// Return in a field: the next bullet, or the end of editing.
        Return,
        /// Shift+Return: a line break where the field allows one, else as Return.
        LineBreak,
        /// Goes to the next field in reading order.
        NextField,
        /// Goes to the previous field in reading order.
        PreviousField,
        /// Ends editing the field.
        StopEditing,
        /// Moves the bullet or the entry being edited one place up.
        MoveBlockUp,
        /// Moves the bullet or the entry being edited one place down.
        MoveBlockDown,
        /// Makes the text the open version's own, or gives it back to the shared text.
        ToggleOwnText,
    ]
);

/// Jumps to the section at this place in the outline, counted from 1.
#[derive(Debug, Clone, PartialEq, Action)]
#[action(namespace = editor, no_json)]
pub struct GoToSection(pub usize);

/// A command of the editor.
pub struct Command {
    /// The id the settings store its keys under, such as `zoom-in`.
    pub id: String,
    /// What it does, in the interface language.
    pub label: String,
    /// Its icon in the palette.
    pub icon: IconName,
    /// Its default keys: `secondary` is Command on a Mac and Control elsewhere.
    pub keys: &'static [&'static str],
    /// Whether the person may give it other keys.
    pub rebindable: bool,
    /// Whether the palette lists it among the commands.
    pub in_palette: bool,
    /// The key context its keys work in.
    pub context: &'static str,
    /// The action it dispatches.
    pub action: Box<dyn Action>,
}

impl Command {
    fn new(
        id: &str,
        label: impl Into<String>,
        icon: IconName,
        keys: &'static [&'static str],
        action: impl Action,
    ) -> Self {
        Self {
            id: id.to_owned(),
            label: label.into(),
            icon,
            keys,
            rebindable: true,
            in_palette: true,
            context: CONTEXT,
            action: Box::new(action),
        }
    }

    /// A command of the field being edited on the page, which the palette does not list.
    fn on_page(mut self) -> Self {
        self.context = PAGE_CONTEXT;
        self.unlisted()
    }

    fn fixed(mut self) -> Self {
        self.rebindable = false;
        self
    }

    fn unlisted(mut self) -> Self {
        self.in_palette = false;
        self
    }
}

/// Every command of the editor, in the order the palette and the settings list them.
pub fn commands() -> Vec<Command> {
    let mut commands = document_commands();
    commands.extend(view_commands());
    commands.extend(navigation_commands());
    commands.extend(inspector_commands());
    commands.extend(section_commands());
    commands.extend(block_commands());
    commands.extend(page_commands());
    commands
}

/// The palette, the export, undo and redo, and the history.
fn document_commands() -> Vec<Command> {
    vec![
        Command::new(
            "search",
            tr("Command palette"),
            IconName::Search,
            &["secondary-k"],
            OpenPalette,
        )
        .unlisted(),
        Command::new(
            "export-pdf",
            tr("Export PDF"),
            IconName::FileDown,
            &["secondary-e"],
            ExportPdf,
        ),
        Command::new("undo", tr("Undo"), IconName::Undo2, &["secondary-z"], Undo).fixed(),
        Command::new(
            "redo",
            tr("Redo"),
            IconName::Redo2,
            &["secondary-shift-z"],
            Redo,
        )
        .fixed(),
        Command::new(
            "mark-state",
            tr("Keep this state in the history"),
            IconName::RotateCcwClock,
            &["secondary-s"],
            MarkState,
        ),
        Command::new(
            "version-history",
            tr("Version history..."),
            IconName::RotateCcwClock,
            &[],
            VersionHistory,
        ),
        Command::new(
            "new-version",
            tr("New version..."),
            IconName::CirclePlus,
            &["secondary-shift-n"],
            NewVersion,
        ),
        Command::new(
            "edit-languages",
            tr("Edit languages..."),
            IconName::Globe,
            &[],
            EditLanguages,
        ),
    ]
}

/// The panels, the zoom and the preview.
fn view_commands() -> Vec<Command> {
    vec![
        Command::new(
            "toggle-outline",
            tr("Show or hide the outline"),
            IconName::PanelLeft,
            &["secondary-\\"],
            ToggleOutline,
        ),
        Command::new(
            "toggle-inspector",
            tr("Show or hide the inspector"),
            IconName::PanelRight,
            &["alt-secondary-\\"],
            ToggleInspector,
        ),
        Command::new(
            "zoom-in",
            tr("Zoom in"),
            IconName::ZoomIn,
            &["secondary-=", "secondary-+"],
            ZoomIn,
        ),
        Command::new(
            "zoom-out",
            tr("Zoom out"),
            IconName::ZoomOut,
            &["secondary--"],
            ZoomOut,
        ),
        Command::new(
            "zoom-actual",
            tr("Actual size"),
            IconName::Scan,
            &["secondary-0"],
            ActualSize,
        ),
        Command::new(
            "zoom-fit",
            tr("Fit the page to the window"),
            IconName::Maximize,
            &["secondary-9"],
            FitWidth,
        ),
        Command::new(
            "preview",
            tr("Preview the page"),
            IconName::Eye,
            &["secondary-shift-\\"],
            Preview,
        ),
    ]
}

/// Other versions and languages, and the library.
fn navigation_commands() -> Vec<Command> {
    vec![
        Command::new(
            "previous-version",
            tr("Open the previous version"),
            IconName::ArrowUp,
            &["secondary-["],
            PreviousVersion,
        ),
        Command::new(
            "next-version",
            tr("Open the next version"),
            IconName::ArrowDown,
            &["secondary-]"],
            NextVersion,
        ),
        Command::new(
            "next-language",
            tr("Switch to the next language"),
            IconName::Languages,
            &["ctrl-l"],
            NextLanguage,
        ),
        Command::new(
            "go-to-library",
            tr("Go to library"),
            IconName::LibraryBig,
            &["secondary-shift-l"],
            GoToLibrary,
        ),
    ]
}

/// The inspector's tabs and what its Content and Check tabs do.
fn inspector_commands() -> Vec<Command> {
    let tab = |name: std::borrow::Cow<'static, str>| trf("Open the {tab} tab", &[("tab", &name)]);
    vec![
        Command::new(
            "open-design-tab",
            tab(tr("Design")),
            IconName::SlidersHorizontal,
            &[],
            OpenDesignTab,
        ),
        Command::new(
            "open-content-tab",
            tab(tr("Content")),
            IconName::Target,
            &[],
            OpenContentTab,
        ),
        Command::new(
            "open-check-tab",
            tab(tr("Check")),
            IconName::CircleCheck,
            &[],
            OpenCheckTab,
        ),
        Command::new(
            "open-agent-tab",
            tab(tr("Agent")),
            IconName::SquareTerminal,
            &[],
            OpenAgentTab,
        ),
        Command::new(
            "fill-form",
            tr("Fill a form..."),
            IconName::ClipboardList,
            &["alt-secondary-f"],
            FillForm,
        ),
        Command::new(
            "match-keywords",
            tr("Match keywords of the job post"),
            IconName::Target,
            &[],
            MatchKeywords,
        ),
        Command::new(
            "fit-to-job",
            tr("Fit to the job"),
            IconName::Zap,
            &[],
            FitToJob,
        ),
        Command::new(
            "parser-view",
            tr("View as a parser sees it"),
            IconName::ScanText,
            &[],
            ViewAsParser,
        ),
        Command::new(
            "copy-plain-text",
            tr("Copy the resume as plain text"),
            IconName::ClipboardCopy,
            &[],
            CopyPlainText,
        ),
    ]
}

/// "Go to section" 1 to 9, which the palette lists by the sections' names instead.
fn section_commands() -> Vec<Command> {
    SECTION_KEYS
        .iter()
        .enumerate()
        .map(|(index, keys)| {
            let number = index + 1;
            Command::new(
                &format!("go-to-section-{number}"),
                trf("Go to section {number}", &[("number", &number)]),
                IconName::Hash,
                std::slice::from_ref(keys),
                GoToSection(number),
            )
            .unlisted()
        })
        .collect()
}

/// Moving the bullet or the entry being edited, which the block's toolbar offers too.
fn page_commands() -> Vec<Command> {
    vec![
        Command::new(
            "move-up",
            tr("Move up"),
            IconName::ArrowUp,
            &["alt-up"],
            MoveBlockUp,
        )
        .on_page(),
        Command::new(
            "move-down",
            tr("Move down"),
            IconName::ArrowDown,
            &["alt-down"],
            MoveBlockDown,
        )
        .on_page(),
    ]
}

/// What the toolbar over a block does with a key: duplicating and deleting the block being
/// edited or under the pointer. While a field is edited, ⌘⌫ deletes text instead.
fn block_commands() -> Vec<Command> {
    vec![
        Command::new(
            "duplicate-entry",
            tr("Duplicate this entry"),
            IconName::Copy,
            &["secondary-d"],
            DuplicateEntry,
        )
        .unlisted(),
        Command::new(
            "delete-block",
            tr("Delete this entry"),
            IconName::Trash,
            &["secondary-backspace"],
            DeleteBlock,
        )
        .fixed()
        .unlisted(),
    ]
}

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

/// The context a key binding works in.
type Context = Option<Rc<KeyBindingContextPredicate>>;

/// Binds the editor's keys: each command's default keys, or the keys the settings give it, and
/// the keys of editing text on the page.
pub fn bind_keys(cx: &mut App) {
    let overrides = cx.global::<AppData>().settings().keyboard.overrides;
    let context_of = |name: &str| KeyBindingContextPredicate::parse(name).ok().map(Rc::new);
    let (editor, page) = (context_of(CONTEXT), context_of(PAGE_CONTEXT));
    let mut keys: Vec<(String, Box<dyn Action>, &Context)> = Vec::new();
    for command in commands() {
        let context = if command.context == PAGE_CONTEXT {
            &page
        } else {
            &editor
        };
        for chosen in keys_in_force(&command, &overrides) {
            keys.push((chosen, command.action.boxed_clone(), context));
        }
    }
    keys.push(("escape".to_owned(), Box::new(ClosePreview), &editor));
    for (chosen, action) in page_keys() {
        keys.push((chosen.to_owned(), action, &page));
    }
    let bindings: Vec<KeyBinding> = keys
        .into_iter()
        .filter_map(|(chosen, action, context)| {
            KeyBinding::load(&chosen, action, context.clone(), false, None, cx).ok()
        })
        .collect();
    cx.bind_keys(bindings);
}

/// The keys `command` answers to: the ones stored for it when it may be rebound and they can
/// be read, else its defaults.
fn keys_in_force(command: &Command, overrides: &BTreeMap<String, String>) -> Vec<String> {
    let chosen = overrides
        .get(&command.id)
        .filter(|_| command.rebindable)
        .and_then(|stored| keys_from_setting(stored));
    match chosen {
        Some(keys) => vec![keys],
        None => command.keys.iter().map(|keys| (*keys).to_owned()).collect(),
    }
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
        let all = commands();
        let find = |id: &str| all.iter().find(|c| c.id == id).unwrap();
        assert_eq!(
            keys_in_force(find("zoom-in"), &overrides),
            ["secondary-shift-i"]
        );
        assert_eq!(keys_in_force(find("undo"), &overrides), ["secondary-z"]);
        assert_eq!(keys_in_force(find("zoom-out"), &overrides), ["secondary--"]);
    }

    #[test]
    fn every_command_has_its_own_id() {
        let all = commands();
        let mut ids: Vec<&str> = all.iter().map(|c| c.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), all.len());
    }
}
