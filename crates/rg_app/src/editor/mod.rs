//! The editor: one open resume with its outline, the page on the desk, the inspector and the
//! status bar. Every change goes to the session as an intent and the views are read back from
//! it.

mod block_toolbar;
mod bullet_hints;
mod conflict;
mod desk;
mod empty_version;
mod flows;
mod highlight;
mod history;
mod inspector;
mod job_post;
mod languages;
mod outline;
mod own_text;
mod page_controls;
mod page_editing;
mod palette;
mod parser_view;
mod photo;
mod pickers;
mod proposal;
mod status_bar;
mod text_toolbar;
mod title_bar;
mod tour;
mod untranslated_banner;
mod value_hints;
mod versions;
mod zoom;

use std::sync::{Arc, MutexGuard, PoisonError};
use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::component::alert::Alert;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{
    ActiveTheme as _, ResizablePanelEvent, ResizableState, Sizable as _, h_flex, h_resizable,
    resizable_panel, v_flex,
};
use gpui_kit::{
    AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, MouseDownEvent, ParentElement as _, Render, ScrollHandle,
    Styled as _, Subscription, Task, Window, div, px,
};
use rg_i18n::{tr, trf};
use rg_model::{FieldRef, LangTag, NodeId};
use rg_scene::{Page, Rect};
use rg_session::{Flush, Intent, Outline, SaveStatus, Session, SharedSession, StatusBar};

use crate::agents::{AgentNews, Agents};
use crate::commands::{self, CONTEXT};
pub use outline::OutlineStop;
pub use tour::{Tour, TourTarget};

/// The key context of the editor while the tour shows: the editor's, and the tour's keys.
const TOUR_KEY_CONTEXT: &str = "Editor Tour";
use crate::notices::show_failure;
use desk::Desk;
use inspector::{ContentControls, DesignControls};
use page_controls::PageControls;
use pickers::OpenPicker;

use page_editing::CaretState;

pub use conflict::{AfterChoice, ask_which_copy};
pub use history::HistoryBrowser;
pub use inspector::InspectorTab;
pub use outline::{section_icon, section_kind_name};
pub use page_editing::Editing;
pub use pickers::PickerKind;
use proposal::Focus;
pub use proposal::{ProposalView, Verdict};
pub use zoom::Zoom;

/// How often the autosave looks whether a save is due.
const AUTOSAVE_TICK: Duration = Duration::from_millis(100);
/// The outline's width when the editor opens.
const OUTLINE_WIDTH: f32 = 240.;
/// The outline's widest.
const OUTLINE_MAX_WIDTH: f32 = 320.;
/// The outline's width with icons only.
const OUTLINE_COMPACT_WIDTH: f32 = 48.;
/// Narrower than this the outline shows icons only, and when let go it snaps to that width.
const OUTLINE_COMPACT_BELOW: f32 = 160.;
/// The inspector's width when the editor opens, and its narrowest.
pub(crate) const INSPECTOR_WIDTH: f32 = 280.;
/// The inspector's widest.
const INSPECTOR_MAX_WIDTH: f32 = 480.;

/// Something the editor asks the window to do.
pub enum EditorEvent {
    /// Go back to the library.
    Back,
    /// Open another resume in the editor.
    Open(NodeId),
}

/// An open resume.
pub struct Editor {
    id: NodeId,
    /// The open resume, which the agent server reaches too.
    session: SharedSession,
    focus: FocusHandle,
    /// The focus while a field of the page is edited; text input goes there.
    text_focus: FocusHandle,
    outline: Outline,
    pages: Vec<Arc<Page>>,
    editing: Option<Editing>,
    caret: CaretState,
    status: StatusBar,
    save_status: SaveStatus,
    export_blocked: Option<Vec<String>>,
    zoom: Zoom,
    desk: Desk,
    panels: Entity<ResizableState>,
    outline_shown: bool,
    inspector_shown: bool,
    previewing: bool,
    inspector_tab: InspectorTab,
    /// Where the inspector's tab is scrolled.
    inspector_scroll: ScrollHandle,
    controls: DesignControls,
    content: ContentControls,
    /// The place a finding of the check points at, outlined for a moment.
    highlight: Option<(usize, Rect)>,
    highlight_timer: Task<()>,
    /// The untranslated text the review went to last.
    reviewed: Option<FieldRef>,
    page_controls: PageControls,
    picker: Option<OpenPicker>,
    /// Counts the pickers opened, to tell one from the next.
    picker_serial: usize,
    /// An agent's proposal for the resume, while it waits for review.
    proposal: Option<ProposalView>,
    /// What the banner says about the texts the open language lacks.
    untranslated: Option<String>,
    /// The language whose banner of untranslated texts was closed.
    untranslated_closed: Option<LangTag>,
    tour: tour::Tour,
    /// The keyboard's focus while it moves between the outline's rows.
    outline_focus: FocusHandle,
    /// The outline row the keyboard is on.
    outline_cursor: Option<outline::OutlineStop>,
    _autosave: Task<()>,
    /// Reads the views again once typing pauses.
    views_later: Task<()>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<EditorEvent> for Editor {}

impl Focusable for Editor {
    fn focus_handle(&self, _: &gpui_kit::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Editor {
    /// The editor of the resume `id` open in `shared`, saving on its own while it is open and
    /// when the application quits.
    pub fn new(
        id: NodeId,
        shared: &SharedSession,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let panels = cx.new(|_| ResizableState::default());
        let mut session = shared.lock().unwrap_or_else(PoisonError::into_inner);
        let (controls, mut subscriptions) = DesignControls::new(&session, window, cx);
        let (content, job_post) = ContentControls::new(&session, window, cx);
        subscriptions.push(job_post);
        subscriptions.push(
            cx.subscribe_in(&panels, window, |editor, _, event, window, cx| {
                let ResizablePanelEvent::Resized = event;
                editor.snap_outline(window, cx);
            }),
        );
        subscriptions.push(cx.subscribe_in(
            &Agents::of(cx),
            window,
            |editor, _, news, window, cx| editor.hear(news, window, cx),
        ));
        cx.defer_in(window, |editor, window, cx| {
            editor.read_proposal(Focus::Keep, window, cx);
            if editor.proposal.is_none() && Self::tour_due(cx) {
                editor.start_tour(window, cx);
            }
        });
        // Keys hide the pointer as usual again once the editor, which turns that off over its
        // desk, is gone.
        subscriptions.push(cx.on_release(|_, cx| {
            cx.set_cursor_hide_mode(gpui_kit::CursorHideMode::default());
        }));
        subscriptions.push(cx.on_app_quit(|editor, _| {
            editor.save_before_closing();
            async {}
        }));
        let autosave = cx.spawn(async move |editor, cx| {
            loop {
                cx.background_executor().timer(AUTOSAVE_TICK).await;
                if editor.update(cx, Self::autosave).is_err() {
                    break;
                }
            }
        });
        let text_focus = cx.focus_handle();
        subscriptions.push(cx.on_blur(&text_focus, window, Self::stop_editing));
        session.set_placeholders(true);
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let page_controls = PageControls::new(session.page_blocks(), session.own_text_marks());
        let mut editor = Self {
            id,
            outline: session.outline(),
            pages: pages_of(&mut session),
            page_controls,
            picker: None,
            picker_serial: 0,
            untranslated: session.untranslated_message(),
            untranslated_closed: None,
            proposal: None,
            editing: None,
            caret: CaretState::default(),
            text_focus,
            status: session.status_bar(),
            save_status: session.save_status(),
            export_blocked: None,
            session: Arc::clone(shared),
            focus,
            zoom: Zoom::FitWidth,
            desk: Desk::default(),
            panels,
            outline_shown: true,
            inspector_shown: true,
            previewing: false,
            inspector_tab: InspectorTab::Design,
            inspector_scroll: ScrollHandle::new(),
            controls,
            content,
            highlight: None,
            highlight_timer: Task::ready(()),
            reviewed: None,
            tour: tour::Tour::default(),
            outline_focus: cx.focus_handle(),
            outline_cursor: None,
            _autosave: autosave,
            views_later: Task::ready(()),
            _subscriptions: subscriptions,
        };
        editor.controls.sync(&session, window, cx);
        editor.controls.read_photo(&mut session);
        drop(session);
        editor
    }

    /// Writes again the texts the editor keeps, after the interface language changed.
    pub fn relabel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.content.relabel(window, cx);
        self.refresh(window, cx);
    }

    /// The resume open in the editor.
    pub fn id(&self) -> &NodeId {
        &self.id
    }

    /// The resume's name and the open version's, as the breadcrumb shows them.
    pub fn location(&self) -> (&str, &str) {
        let version = self
            .outline
            .versions
            .iter()
            .find(|version| version.open)
            .map_or("", |version| version.name.as_str());
        (&self.outline.resume_name, version)
    }

    /// The open resume, locked until the guard goes: the agent server may change it between
    /// two calls.
    pub fn session(&self) -> MutexGuard<'_, Session> {
        lock(&self.session)
    }

    /// The outline as it shows.
    pub fn outline(&self) -> &Outline {
        &self.outline
    }

    /// The widths of the outline, the desk and the inspector.
    pub fn panels(&self) -> &Entity<ResizableState> {
        &self.panels
    }

    /// The page's zoom.
    pub fn zoom(&self) -> Zoom {
        self.zoom
    }

    /// The scale the page shows at now; 1 is its printed size.
    pub fn scale(&self) -> f32 {
        let page_width = self.pages.first().map_or(0., |page| page.size.width);
        self.zoom.scale(self.desk.width(), page_width)
    }

    /// Whether the page shows alone, without the panels.
    pub fn previewing(&self) -> bool {
        self.previewing
    }

    /// Whether the outline shows icons only.
    pub fn outline_compact(&self, cx: &gpui_kit::App) -> bool {
        self.panels
            .read(cx)
            .sizes()
            .first()
            .is_some_and(|width| *width < px(OUTLINE_COMPACT_BELOW))
    }

    /// The save status the status bar shows.
    pub fn save_status(&self) -> &SaveStatus {
        &self.save_status
    }

    /// After an overlay of the editor closed: when what had the keyboard went with it, the
    /// editor takes the keyboard back once the next frame shows, so its keys keep working.
    fn reclaim_keyboard(&self, window: &mut Window) {
        let focus = self.focus.clone();
        window.on_next_frame(move |window, cx| {
            let lost = window
                .focused(cx)
                .is_none_or(|focused| !focused.is_rendered(window));
            if lost && !gpui_kit::component::WindowExt::has_active_dialog(window, cx) {
                focus.focus(window, cx);
            }
        });
    }

    /// Saves now whatever the timing says and keeps the state in the version history when it
    /// changed since the state kept last, as the editor closes the resume.
    pub fn save_before_closing(&mut self) {
        let now = self.session().now();
        self.session().save_now(now);
        // A state that could not be kept is not worth stopping the close for: the resume
        // itself is saved, and the save status says when it is not.
        let _ = self.session().keep_state_on_close();
        let read = self.session().save_status();
        self.save_status = read;
    }

    /// Sends `intent` to the session and shows what it changed, or why it could not.
    fn apply(&mut self, intent: Intent, window: &mut Window, cx: &mut Context<Self>) {
        let found = self.session().apply(intent);
        match found {
            Ok(_) => self.refresh(window, cx),
            Err(error) => show_failure(&error.message(), window, cx),
        }
    }

    /// Reads the page and the views back from the session after a change, shows them, and
    /// takes the session's text for the field being edited. A proposal under review is read
    /// again for the version and the document as they are now.
    fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.follow_session(window, cx);
        self.pages = pages_of(&mut lock(&self.session));
        self.read_blocks();
        self.desk.pages_stale = false;
        self.drop_stale_picker(window, cx);
        self.refresh_views(window, cx);
        if self.proposal.is_some() {
            self.read_proposal(Focus::Keep, window, cx);
        }
    }

    /// Reads the outline, the status bar and the inspector back from the session.
    fn refresh_views(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut session = lock(&self.session);
        self.outline = session.outline();
        self.untranslated = session.untranslated_message();
        self.status = session.status_bar();
        self.save_status = session.save_status();
        self.controls.sync(&session, window, cx);
        self.controls.read_photo(&mut session);
        self.content.sync(&session, window, cx);
        drop(session);
        cx.notify();
    }

    /// Lays the pages out again when something asked for it since the last frame.
    fn lay_out(&mut self) {
        if self.desk.pages_stale {
            self.pages = pages_of(&mut lock(&self.session));
            self.read_blocks();
            self.desk.pages_stale = false;
        }
    }

    /// Saves when a save is due and shows the new status; keeps the state in the version
    /// history after ten minutes of editing.
    fn autosave(&mut self, cx: &mut Context<Self>) {
        let now = self.session().now();
        let flushed = self.session().flush_if_due(now);
        // The history is tried again after the next ten minutes of editing when this fails.
        let _ = self.session().keep_state_if_due(now);
        let status = self.session().save_status();
        if flushed != Flush::NotDue || status != self.save_status {
            self.save_status = status;
            cx.notify();
        }
    }

    fn undo(&mut self, _: &commands::Undo, window: &mut Window, cx: &mut Context<Self>) {
        if self.session().can_undo() {
            let undone = self.session().undo();
            self.after(undone, window, cx);
        }
    }

    fn redo(&mut self, _: &commands::Redo, window: &mut Window, cx: &mut Context<Self>) {
        if self.session().can_redo() {
            let redone = self.session().redo();
            self.after(redone, window, cx);
        }
    }

    /// Shows the outcome of a step the session took.
    fn after<T>(
        &mut self,
        done: rg_session::Result<T>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match done {
            Ok(_) => self.refresh(window, cx),
            Err(error) => show_failure(&error.message(), window, cx),
        }
    }

    /// Opens the version `id`.
    fn open_version(&mut self, id: &NodeId, window: &mut Window, cx: &mut Context<Self>) {
        let opened = self.session().select_version(id);
        self.after(opened, window, cx);
    }

    /// Switches to the language `lang`.
    fn open_language(&mut self, lang: &LangTag, window: &mut Window, cx: &mut Context<Self>) {
        self.reviewed = None;
        let opened = self.session().select_language(lang);
        self.after(opened, window, cx);
    }

    fn previous_version(
        &mut self,
        _: &commands::PreviousVersion,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let found = self.session().neighbour_version(-1);
        if let Some(id) = found {
            self.open_version(&id, window, cx);
        }
    }

    fn next_version(
        &mut self,
        _: &commands::NextVersion,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let found = self.session().neighbour_version(1);
        if let Some(id) = found {
            self.open_version(&id, window, cx);
        }
    }

    fn next_language(
        &mut self,
        _: &commands::NextLanguage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let found = self.session().neighbour_language(1);
        if let Some(lang) = found {
            self.open_language(&lang, window, cx);
        }
    }

    fn fill_form(&mut self, _: &commands::FillForm, window: &mut Window, cx: &mut Context<Self>) {
        self.fill_form_now(window, cx);
    }

    /// Opens the Fill a form window on the open version and language.
    pub(super) fn fill_form_now(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let (version, language) = {
            let session = self.session();
            (session.version().clone(), session.language().clone())
        };
        crate::fill_form::open(&self.id, Some(version), Some(language), cx);
    }

    /// Follows what agents did: their changes to this resume and its proposal.
    fn hear(&mut self, news: &AgentNews, window: &mut Window, cx: &mut Context<Self>) {
        match news {
            AgentNews::ResumeChanged { resume } if *resume == self.id => {
                self.refresh(window, cx);
            }
            AgentNews::ProposalChanged { resume } if *resume == self.id => {
                self.read_proposal(Focus::Keep, window, cx);
            }
            _ => {}
        }
    }

    /// Saves and leaves for the library.
    fn leave(&mut self, cx: &mut Context<Self>) {
        self.save_before_closing();
        cx.emit(EditorEvent::Back);
    }

    fn go_to_library(&mut self, _: &commands::GoToLibrary, _: &mut Window, cx: &mut Context<Self>) {
        self.leave(cx);
    }

    fn toggle_outline(
        &mut self,
        _: &commands::ToggleOutline,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.outline_shown = !self.outline_shown;
        cx.notify();
    }

    fn toggle_inspector(
        &mut self,
        _: &commands::ToggleInspector,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.inspector_shown = !self.inspector_shown;
        cx.notify();
    }

    /// Shows the page alone, as it prints: no hints in empty fields, nothing being edited; the
    /// page stays in the middle of the desk, which takes the whole window. Run again, it ends
    /// the preview.
    fn preview(&mut self, _: &commands::Preview, window: &mut Window, cx: &mut Context<Self>) {
        if self.previewing {
            self.end_preview(cx);
            return;
        }
        self.stop_editing(window, cx);
        // The panels holding the keyboard are hidden: the editor takes it, so Esc ends the
        // preview.
        self.focus.focus(window, cx);
        self.previewing = true;
        self.desk
            .enter_preview(window.viewport_size().width.as_f32());
        self.session().set_placeholders(false);
        self.desk.pages_stale = true;
        cx.notify();
    }

    /// Esc in the editor: closes the card of a proposed change, else ends the preview.
    fn close_preview(
        &mut self,
        _: &commands::ClosePreview,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.close_change_card(window, cx) || !self.previewing {
            return;
        }
        self.end_preview(cx);
    }

    /// Brings the panels back, with the page in the middle of the desk between them.
    fn end_preview(&mut self, cx: &mut Context<Self>) {
        self.previewing = false;
        self.desk.leave_preview();
        self.session().set_placeholders(true);
        self.desk.pages_stale = true;
        cx.notify();
    }

    /// An outline let go between the icon width and the label width snaps to the icon width.
    fn snap_outline(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let panels = self.panels.clone();
        let Some(width) = panels.read(cx).sizes().first().copied() else {
            return;
        };
        if width > px(OUTLINE_COMPACT_WIDTH) && width < px(OUTLINE_COMPACT_BELOW) {
            panels.update(cx, |panels, cx| {
                panels.resize_panel(0, px(OUTLINE_COMPACT_WIDTH), window, cx);
            });
        }
        cx.notify();
    }

    fn open_palette(
        &mut self,
        _: &commands::OpenPalette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        palette::open(self, window, cx);
    }

    fn export_pdf(&mut self, _: &commands::ExportPdf, window: &mut Window, cx: &mut Context<Self>) {
        flows::export_pdf(self, window, cx);
    }

    fn export_all_versions(
        &mut self,
        _: &commands::ExportAllVersions,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        flows::export_all_versions(self, window, cx);
    }
}

/// Why the PDF cannot be exported yet, until the next export or until it is closed.
fn export_banner(problems: &[String], cx: &mut Context<Editor>) -> impl IntoElement {
    let text = trf(
        "Fix these before exporting: {problems}",
        &[("problems", &problems.join("; "))],
    );
    h_flex()
        .w_full()
        .relative()
        .child(Alert::warning("export-blocked", text).small().banner())
        .child(
            h_flex()
                .absolute()
                .top_0()
                .bottom_0()
                .right_3()
                .items_center()
                .child(
                    Button::new("export-blocked-close")
                        .ghost()
                        .small()
                        .icon(IconName::X)
                        .tooltip(tr("Close"))
                        .on_click(cx.listener(|editor, _, _, cx| {
                            editor.export_blocked = None;
                            cx.notify();
                        })),
                ),
        )
}

/// Locks the open resume. Only one guard at a time: the lock does not nest.
pub(super) fn lock(session: &SharedSession) -> MutexGuard<'_, Session> {
    session.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Every page of the open version.
fn pages_of(session: &mut Session) -> Vec<Arc<Page>> {
    session
        .page()
        .document
        .pages
        .iter()
        .cloned()
        .map(Arc::new)
        .collect()
}

impl Editor {
    /// The editor's root, which hears its commands, its keys and every press.
    fn with_actions(&self, cx: &mut Context<Self>) -> gpui_kit::Stateful<gpui_kit::Div> {
        div()
            .id("editor")
            .key_context(if self.tour.step().is_some() {
                TOUR_KEY_CONTEXT
            } else {
                CONTEXT
            })
            .track_focus(&self.focus)
            .size_full()
            .on_action(cx.listener(Self::take_tour))
            .on_action(cx.listener(Self::next_step))
            .on_action(cx.listener(Self::previous_step))
            .on_action(cx.listener(Self::end_tour))
            .on_action(cx.listener(Self::undo))
            .on_action(cx.listener(Self::redo))
            .on_action(cx.listener(Self::previous_version))
            .on_action(cx.listener(Self::next_version))
            .on_action(cx.listener(Self::next_language))
            .on_action(cx.listener(Self::mark_state))
            .on_action(cx.listener(Self::go_to_library))
            .on_action(cx.listener(Self::toggle_outline))
            .on_action(cx.listener(Self::toggle_inspector))
            .on_action(cx.listener(Self::preview))
            .on_action(cx.listener(Self::close_preview))
            .on_action(cx.listener(Self::open_palette))
            .on_action(cx.listener(Self::export_pdf))
            .on_action(cx.listener(Self::export_all_versions))
            .on_action(cx.listener(Self::zoom_in))
            .on_action(cx.listener(Self::zoom_out))
            .on_action(cx.listener(Self::actual_size))
            .on_action(cx.listener(Self::fit_width))
            .on_action(cx.listener(Self::go_to_numbered_section))
            .on_action(cx.listener(Self::duplicate_entry))
            .on_action(cx.listener(Self::delete_block))
            .on_action(cx.listener(Self::new_version))
            .on_action(cx.listener(Self::version_history))
            .on_action(cx.listener(Self::edit_languages))
            .on_action(cx.listener(Self::open_design_tab))
            .on_action(cx.listener(Self::open_content_tab))
            .on_action(cx.listener(Self::open_check_tab))
            .on_action(cx.listener(Self::open_agent_tab))
            .on_action(cx.listener(Self::fill_form))
            .on_action(cx.listener(Self::match_keywords))
            .on_action(cx.listener(Self::fit_to_job))
            .on_action(cx.listener(Self::view_as_parser))
            .on_action(cx.listener(Self::copy_plain_text))
            .on_action(cx.listener(|_, _: &commands::ChoosePhoto, window, cx| {
                Self::choose_photo_file(window, cx);
            }))
            .on_action(cx.listener(Self::remove_photo))
            .on_key_down(cx.listener(Self::key_down))
            .on_key_up(cx.listener(Self::key_up))
            .capture_any_mouse_down(cx.listener(|editor, event: &MouseDownEvent, window, cx| {
                editor.pressed_anywhere(event.position, window, cx);
            }))
    }
}

impl Render for Editor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.lay_out();
        let actions = self.with_actions(cx);
        if self.previewing {
            return actions.child(self.render_desk(true, cx));
        }
        let compact = self.outline_compact(cx);
        let inspector = inspector::render(self, window, cx).into_any_element();
        let panels = h_resizable("editor-panels")
            .with_state(&self.panels)
            .child(
                resizable_panel()
                    .size(px(OUTLINE_WIDTH))
                    .size_range(px(OUTLINE_COMPACT_WIDTH)..px(OUTLINE_MAX_WIDTH))
                    .fixed()
                    .visible(self.outline_shown)
                    .child({
                        let keys = self.outline_focus.is_focused(window);
                        let outline = outline::render(self, compact, keys, cx).into_any_element();
                        tour::mark(self, TourTarget::Outline, outline, cx)
                    }),
            )
            .child(resizable_panel().child({
                let desk = self.render_desk(false, cx);
                tour::mark(self, TourTarget::Page, desk, cx)
            }))
            .child(
                resizable_panel()
                    .size(px(INSPECTOR_WIDTH))
                    .size_range(px(INSPECTOR_WIDTH)..px(INSPECTOR_MAX_WIDTH))
                    .fixed()
                    .visible(self.inspector_shown)
                    .child(tour::mark(self, TourTarget::Inspector, inspector, cx)),
            );
        actions.child(
            v_flex()
                .size_full()
                .bg(cx.theme().background)
                .child(title_bar::render(self, window, cx))
                .children(crate::updates::notice(cx))
                .children(
                    self.export_blocked
                        .as_ref()
                        .map(|problems| export_banner(problems, cx)),
                )
                .children(self.proposal_strip(cx))
                .children(self.untranslated_banner(cx))
                .child(div().flex_1().min_h_0().child(panels))
                .child(status_bar::render(self, cx))
                .children(tour::card(self, cx)),
        )
    }
}
