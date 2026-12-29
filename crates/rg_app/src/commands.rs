//! The application's commands: one list that gives every command its label, icon, keys and
//! where its keys work, and from which the key bindings, the command palette, the menu bar, the
//! tooltips and Settings → Keyboard are made.

use gpui_kit::Action;
use gpui_kit::actions;
use gpui_kit::assets::IconName;
use rg_i18n::{tr, trf};

/// The key context of the editor's shortcuts.
pub const CONTEXT: &str = "Editor";
/// The key context of a field being edited on the page, inside the editor's.
pub const PAGE_CONTEXT: &str = "PageEditor";
/// The key context the editor adds while the interface tour shows.
pub const TOUR_CONTEXT: &str = "Tour";
/// The key context of the outline while it has the keyboard.
pub const OUTLINE_CONTEXT: &str = "Outline";
/// The key context of the version history dialog.
pub const HISTORY_CONTEXT: &str = "History";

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
        /// Writes a ZIP with a PDF of every version in every exported language into the PDF
        /// folder.
        ExportAllVersions,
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
        /// Asks for a picture and makes it the resume's photo.
        ChoosePhoto,
        /// Takes the photo off the resume.
        RemovePhoto,
        /// Shows the parts of the editor one after another, with what each does.
        TakeTour,
    ]
);

actions!(
    app,
    [
        /// Opens the Settings window.
        OpenSettings,
        /// Opens Settings → Keyboard.
        OpenKeyboardSettings,
        /// Asks for a name and language, then creates a blank resume and opens it.
        NewResume,
        /// Adds the resume of a JSON copy, chosen in the system's file dialog, to the library.
        OpenJsonCopy,
        /// Shows the application's name, version and where its data stays.
        About,
        /// Opens the page where a problem with the application is reported.
        ReportProblem,
        /// Opens the application's documentation.
        OpenDocumentation,
        /// Ends the application.
        Quit,
        /// Hides the application's windows.
        Hide,
        /// Hides the windows of the other applications.
        HideOthers,
        /// Shows the windows of every application again.
        ShowAll,
        /// Minimizes the window in front.
        Minimize,
        /// Makes the window in front fill the screen's free space, or gives it its size back.
        Zoom,
        /// Closes the window in front.
        CloseWindow,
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
        /// Makes the selected text bold, or no longer bold.
        ToggleBold,
        /// Makes the text the open version's own, or gives it back to the shared text.
        ToggleOwnText,
    ]
);

actions!(
    tour,
    [
        /// Shows the tour's next step; after the last one the tour ends.
        NextStep,
        /// Shows the tour's step before.
        PreviousStep,
        /// Ends the tour.
        EndTour,
    ]
);

actions!(
    outline,
    [
        /// Moves the keyboard to the row above.
        SelectPrevious,
        /// Moves the keyboard to the row below.
        SelectNext,
        /// Opens the row the keyboard is on: its place on the page, or the version.
        OpenSelected,
    ]
);

/// Jumps to the section at this place in the outline, counted from 1.
#[derive(Debug, Clone, PartialEq, Action)]
#[action(namespace = editor, no_json)]
pub struct GoToSection(pub usize);

/// Where a command's keys work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// In every window and screen.
    App,
    /// In the editor.
    Editor,
    /// While a field of the page is edited.
    Page,
}

impl Scope {
    /// The key context the keys are bound in; `None` for everywhere.
    pub fn context(self) -> Option<&'static str> {
        match self {
            Self::App => None,
            Self::Editor => Some(CONTEXT),
            Self::Page => Some(PAGE_CONTEXT),
        }
    }
}

/// A command of the application.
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
    /// Where its keys work.
    pub scope: Scope,
    /// A key context outside its scope where its keys work too.
    pub also_in: Option<&'static str>,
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
            scope: Scope::Editor,
            also_in: None,
            action: Box::new(action),
        }
    }

    /// The key contexts its keys work in: its scope's, and the one it also works in.
    pub fn contexts(&self) -> Vec<Option<&'static str>> {
        std::iter::once(self.scope.context())
            .chain(self.also_in.map(Some))
            .collect()
    }

    /// A command whose keys work in the key context `context` too.
    fn also_in(mut self, context: &'static str) -> Self {
        self.also_in = Some(context);
        self
    }

    /// A command of the field being edited on the page, which the palette does not list.
    fn on_page(mut self) -> Self {
        self.scope = Scope::Page;
        self.unlisted()
    }

    /// A command whose keys work in every window and screen.
    fn everywhere(mut self) -> Self {
        self.scope = Scope::App;
        self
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

/// Every command, in the order the palette and the settings list them.
pub fn commands() -> Vec<Command> {
    let mut commands = app_commands();
    commands.extend(mac_commands());
    commands.extend(document_commands());
    commands.extend(view_commands());
    commands.extend(navigation_commands());
    commands.extend(inspector_commands());
    commands.extend(section_commands());
    commands.extend(block_commands());
    commands.extend(page_commands());
    commands
}

/// Quit with Command-Q on a Mac; elsewhere the window's close button and the system's keys.
const QUIT_KEYS: &[&str] = if cfg!(target_os = "macos") {
    &["cmd-q"]
} else {
    &[]
};

/// The commands of every screen: the settings, a new resume, opening a JSON copy, help and quitting.
fn app_commands() -> Vec<Command> {
    vec![
        Command::new(
            "settings",
            tr("Settings"),
            IconName::Settings,
            &["secondary-,"],
            OpenSettings,
        )
        .everywhere(),
        Command::new(
            "new-resume",
            tr("New resume"),
            IconName::Plus,
            &[],
            NewResume,
        )
        .everywhere(),
        Command::new(
            "open-json-copy",
            tr("Open a JSON copy"),
            IconName::Braces,
            &[],
            OpenJsonCopy,
        )
        .everywhere(),
        Command::new(
            "interface-tour",
            tr("Take the interface tour"),
            IconName::Route,
            &[],
            TakeTour,
        ),
        Command::new(
            "keyboard-shortcuts",
            tr("Keyboard shortcuts"),
            IconName::Keyboard,
            &[],
            OpenKeyboardSettings,
        )
        .everywhere(),
        Command::new(
            "documentation",
            tr("Documentation"),
            IconName::BookOpen,
            &[],
            OpenDocumentation,
        )
        .everywhere(),
        Command::new(
            "report-problem",
            tr("Report a problem"),
            IconName::MessageSquareWarning,
            &[],
            ReportProblem,
        )
        .everywhere(),
        Command::new(
            "about",
            tr("About Resume Generator"),
            IconName::Info,
            &[],
            About,
        )
        .everywhere(),
        Command::new(
            "quit",
            tr("Quit Resume Generator"),
            IconName::Power,
            QUIT_KEYS,
            Quit,
        )
        .everywhere()
        .fixed()
        .unlisted(),
    ]
}

/// The commands of the application and its windows that a Mac gives every application.
fn mac_commands() -> Vec<Command> {
    if !cfg!(target_os = "macos") {
        return Vec::new();
    }
    let icon = IconName::AppWindow;
    [
        Command::new("hide", tr("Hide Resume Generator"), icon, &["cmd-h"], Hide),
        Command::new(
            "hide-others",
            tr("Hide others"),
            icon,
            &["alt-cmd-h"],
            HideOthers,
        ),
        Command::new("show-all", tr("Show all"), icon, &[], ShowAll),
        Command::new("minimize", tr("Minimize"), icon, &["cmd-m"], Minimize),
        Command::new("zoom-window", tr("Zoom"), icon, &[], Zoom),
        Command::new(
            "close-window",
            tr("Close window"),
            icon,
            &["cmd-w"],
            CloseWindow,
        ),
    ]
    .into_iter()
    .map(|command| command.everywhere().fixed().unlisted())
    .collect()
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
        .everywhere()
        .unlisted(),
        Command::new(
            "export-pdf",
            tr("Export PDF"),
            IconName::FileDown,
            &["secondary-e"],
            ExportPdf,
        ),
        Command::new(
            "export-all-versions",
            tr("Export all versions as ZIP"),
            IconName::FileArchive,
            &[],
            ExportAllVersions,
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
        )
        .also_in(HISTORY_CONTEXT),
        Command::new(
            "version-history",
            tr("Version history"),
            IconName::RotateCcwClock,
            &[],
            VersionHistory,
        ),
        Command::new(
            "new-version",
            tr("New version"),
            IconName::CirclePlus,
            &["secondary-shift-n"],
            NewVersion,
        ),
        Command::new(
            "edit-languages",
            tr("Edit languages"),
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
            tr("Fill a form"),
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
        Command::new(
            "choose-photo",
            tr("Choose a photo"),
            IconName::CircleUser,
            &[],
            ChoosePhoto,
        ),
        Command::new(
            "remove-photo",
            tr("Remove photo"),
            IconName::Trash,
            &[],
            RemovePhoto,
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

/// Moving the bullet or the entry being edited and making its text bold, which the toolbars
/// over the page offer too.
fn page_commands() -> Vec<Command> {
    vec![
        Command::new(
            "bold",
            tr("Bold"),
            IconName::Bold,
            &["secondary-b"],
            ToggleBold,
        )
        .on_page(),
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
