//! The library: every resume as a card, with the sidebar's lists, search and the ways to start a
//! new one.

mod card;
mod flows;
mod restore;
mod thumbnails;
mod view;

use gpui_kit::assets::IconName;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{
    App, AppContext as _, Context, EventEmitter, FocusHandle, Focusable, KeyBinding, Window,
    actions,
};
use rg_i18n::{tr, trf};
use rg_model::NodeId;
use rg_session::{CardAction, LibraryCounts, LibraryFilter, LibraryItem, TrashListing};

use crate::agents::{AgentNews, Agents};
use crate::commands::{OpenPalette, Scope};
use crate::data::AppData;
use crate::palette::Entry;
use thumbnails::Thumbnails;

pub use flows::{import, new_resume, tell_trashed};

/// The key context of the library's keyboard shortcuts.
const CONTEXT: &str = "Library";
/// The width of a card.
const CARD_WIDTH: f32 = 200.;
/// The gap between cards.
const CARD_GAP: f32 = 24.;
/// The width of the sidebar.
const SIDEBAR_WIDTH: f32 = 220.;
/// The padding of the card area.
const PADDING: f32 = 24.;

actions!(
    library,
    [
        /// Selects the card to the left.
        SelectLeft,
        /// Selects the card to the right.
        SelectRight,
        /// Selects the card above.
        SelectUp,
        /// Selects the card below.
        SelectDown,
        /// Opens the selected card.
        OpenSelected,
        /// Moves the selected resume to the trash, or discards the selected import, after asking.
        TrashSelected,
        /// Copies the selected resume.
        DuplicateSelected,
        /// Exports the selected resume as a PDF.
        ExportSelected,
        /// Puts the caret into the search field.
        FocusSearch,
    ]
);

/// Trash, duplicate, export and search: with Command on a Mac, with Control elsewhere.
const COMMAND_KEYS: [&str; 4] = if cfg!(target_os = "macos") {
    ["cmd-backspace", "cmd-d", "cmd-e", "cmd-f"]
} else {
    ["ctrl-backspace", "ctrl-d", "ctrl-e", "ctrl-f"]
};

/// Registers the library's keyboard shortcuts.
pub fn bind_keys(cx: &mut App) {
    let context = Some(CONTEXT);
    let [trash, duplicate, export, search] = COMMAND_KEYS;
    cx.bind_keys([
        KeyBinding::new("left", SelectLeft, context),
        KeyBinding::new("right", SelectRight, context),
        KeyBinding::new("up", SelectUp, context),
        KeyBinding::new("down", SelectDown, context),
        KeyBinding::new("enter", OpenSelected, context),
        KeyBinding::new(trash, TrashSelected, context),
        KeyBinding::new("delete", TrashSelected, context),
        KeyBinding::new(duplicate, DuplicateSelected, context),
        KeyBinding::new(export, ExportSelected, context),
        KeyBinding::new(search, FocusSearch, context),
    ]);
}

/// Something the library asks the window to do.
pub enum LibraryEvent {
    /// Open this resume in the editor.
    Open(NodeId),
    /// Open this new, blank resume in the editor with the caret in its name.
    OpenBlank(NodeId),
}

/// The library screen's state.
pub struct Library {
    filter: LibraryFilter,
    search: gpui_kit::Entity<InputState>,
    items: Vec<LibraryItem>,
    /// The deleted resumes, while the Trash shows.
    trash: Vec<TrashListing>,
    counts: LibraryCounts,
    selected: Option<String>,
    thumbnails: Thumbnails,
    problem: Option<String>,
    focus: FocusHandle,
    _subscriptions: Vec<gpui_kit::Subscription>,
}

impl EventEmitter<LibraryEvent> for Library {}

impl Focusable for Library {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Library {
    /// The library with every resume listed.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(search_hint()));
        let agents = Agents::of(cx);
        let subscriptions = vec![
            cx.subscribe_in(&search, window, |this, _, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.reload(cx);
                }
            }),
            cx.subscribe(&agents, |this, _, news: &AgentNews, cx| {
                if matches!(
                    news,
                    AgentNews::LibraryChanged | AgentNews::ProposalChanged { .. }
                ) {
                    this.reload(cx);
                }
            }),
            cx.observe(&agents, |_, _, cx| cx.notify()),
        ];
        let mut library = Self {
            filter: LibraryFilter::All,
            search,
            items: Vec::new(),
            trash: Vec::new(),
            counts: LibraryCounts::default(),
            selected: None,
            thumbnails: Thumbnails::default(),
            problem: None,
            focus: cx.focus_handle(),
            _subscriptions: subscriptions,
        };
        library.reload(cx);
        library
    }

    /// Writes the search field's hint again in the interface language.
    pub fn relabel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |search, cx| {
            search.set_placeholder(search_hint(), window, cx);
        });
    }

    /// Reads the list again, keeping the selected card when it is still there. Nothing is selected
    /// until the person selects a card.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let was_at = self
            .selected
            .as_ref()
            .and_then(|key| self.items.iter().position(|item| &item.key() == key));
        let query = self.search.read(cx).value();
        match cx
            .global::<AppData>()
            .workspace()
            .library_view(self.filter, &query)
        {
            Ok(view) => {
                self.items = view.items;
                self.trash = view.trash;
                self.counts = view.counts;
                self.problem = None;
            }
            Err(error) => {
                self.items.clear();
                self.trash.clear();
                self.problem = Some(error.message());
            }
        }
        let keys: Vec<String> = self.items.iter().map(LibraryItem::key).collect();
        if !self
            .selected
            .as_ref()
            .is_some_and(|selected| keys.contains(selected))
        {
            // A card that left the list hands the selection to the one now in its place.
            self.selected =
                was_at.and_then(|at| keys.get(at.min(keys.len().saturating_sub(1))).cloned());
        }
        self.thumbnails.request(&self.items, cx);
        cx.notify();
    }

    /// Shows another list of the sidebar.
    pub fn show(&mut self, filter: LibraryFilter, cx: &mut Context<Self>) {
        self.filter = filter;
        self.selected = None;
        self.reload(cx);
    }

    /// The list on screen.
    pub fn filter(&self) -> LibraryFilter {
        self.filter
    }

    /// The cards on screen, in order.
    pub fn items(&self) -> &[LibraryItem] {
        &self.items
    }

    /// The numbers beside the sidebar's lists and the Agents row.
    pub fn counts(&self) -> LibraryCounts {
        self.counts
    }

    /// The deleted resumes, while the Trash shows.
    pub fn trash(&self) -> &[TrashListing] {
        &self.trash
    }

    /// The key of the selected card.
    pub fn selected(&self) -> Option<&str> {
        self.selected.as_deref()
    }

    /// Selects the card with `key`.
    pub fn select(&mut self, key: &str, cx: &mut Context<Self>) {
        self.selected = Some(key.to_owned());
        cx.notify();
    }

    /// Empties the search field.
    pub fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search
            .update(cx, |search, cx| search.set_value("", window, cx));
        self.reload(cx);
    }

    fn selected_item(&self) -> Option<&LibraryItem> {
        let key = self.selected.as_deref()?;
        self.items.iter().find(|item| item.key() == key)
    }

    fn move_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        if self.items.is_empty() {
            return;
        }
        let at = self
            .selected
            .as_ref()
            .and_then(|key| self.items.iter().position(|item| &item.key() == key));
        let next = match at {
            None => Some(0),
            // Moving past the first card stays put; past the last goes to the last.
            Some(at) => at
                .checked_add_signed(delta)
                .map(|next| next.min(self.items.len() - 1)),
        };
        let Some(next) = next else {
            return;
        };
        self.selected = Some(self.items[next].key());
        cx.notify();
    }

    fn columns(window: &Window) -> usize {
        let width = f32::from(window.viewport_size().width) - SIDEBAR_WIDTH - 2. * PADDING;
        let columns = ((width + CARD_GAP) / (CARD_WIDTH + CARD_GAP)).floor();
        // A window is at most a few thousand pixels wide.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let columns = columns.max(1.) as usize;
        columns
    }

    /// Runs `action` on the selected card, when the card offers it.
    pub fn act_on_selected(
        &mut self,
        action: CardAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(item) = self.selected_item().cloned()
            && item.actions().contains(&action)
        {
            flows::run(action, &item, self, window, cx);
        }
    }

    fn select_left(&mut self, _: &SelectLeft, _: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(-1, cx);
    }

    fn select_right(&mut self, _: &SelectRight, _: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(1, cx);
    }

    fn select_up(&mut self, _: &SelectUp, window: &mut Window, cx: &mut Context<Self>) {
        let columns = Self::columns(window);
        self.move_selection(-isize::try_from(columns).unwrap_or(1), cx);
    }

    fn select_down(&mut self, _: &SelectDown, window: &mut Window, cx: &mut Context<Self>) {
        let columns = Self::columns(window);
        self.move_selection(isize::try_from(columns).unwrap_or(1), cx);
    }

    fn open_selected(&mut self, _: &OpenSelected, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.selected_item().cloned() else {
            return;
        };
        match item.primary_action() {
            Some(action) => flows::run(action, &item, self, window, cx),
            None => flows::explain_unopenable(&item, window, cx),
        }
    }

    fn trash_selected(&mut self, _: &TrashSelected, window: &mut Window, cx: &mut Context<Self>) {
        let action = match self.selected_item() {
            Some(LibraryItem::Pending(_)) => CardAction::DiscardImport,
            _ => CardAction::MoveToTrash,
        };
        self.act_on_selected(action, window, cx);
    }

    fn duplicate_selected(
        &mut self,
        _: &DuplicateSelected,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.act_on_selected(CardAction::Duplicate, window, cx);
    }

    fn export_selected(&mut self, _: &ExportSelected, window: &mut Window, cx: &mut Context<Self>) {
        self.act_on_selected(CardAction::ExportPdf, window, cx);
    }

    /// Opens the palette over the library: the application's commands and the resumes to open.
    fn open_palette(&mut self, _: &OpenPalette, window: &mut Window, cx: &mut Context<Self>) {
        let this = cx.entity();
        let commands = crate::palette::commands_of(&[Scope::App])
            .iter()
            .map(|command| {
                let focus = self.focus.clone();
                Entry::command(command, move |window, cx| focus.focus(window, cx))
            })
            .collect();
        let resumes = self
            .items
            .iter()
            .filter_map(|item| match item {
                LibraryItem::Resume(resume) if !resume.archived => {
                    let (this, id) = (this.clone(), resume.id.clone());
                    Some(Entry::new(
                        trf("Open {name}", &[("name", &resume.name)]),
                        IconName::FileText,
                        move |_, cx| {
                            this.update(cx, |_, cx| cx.emit(LibraryEvent::Open(id.clone())));
                        },
                    ))
                }
                _ => None,
            })
            .collect();
        let groups = vec![
            (tr("Commands").into_owned(), commands),
            (tr("Resumes").into_owned(), resumes),
        ];
        crate::palette::open(groups, Some(CONTEXT), window, cx);
    }

    fn focus_search(&mut self, _: &FocusSearch, window: &mut Window, cx: &mut Context<Self>) {
        self.search
            .update(cx, |search, cx| search.focus(window, cx));
    }
}

/// The width of a card's thumbnail inside its border.
pub(crate) const THUMBNAIL_WIDTH: f32 = CARD_WIDTH - 2.;
/// The height of a card's thumbnail: an A4 page's proportions.
pub(crate) const THUMBNAIL_HEIGHT: f32 = 280.;

/// The hint of the empty search field.
fn search_hint() -> std::borrow::Cow<'static, str> {
    tr("Search resumes")
}
