//! The version history: keeping the current state with ⌘S, also while the dialog is open, and
//! the dialog that lists the saved states by day, previews one and goes back to it.

use std::sync::Arc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::DialogFooter;
use gpui_kit::component::list::ListItem;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::{
    AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Window, canvas, div,
    px,
};
use jiff::tz::TimeZone;
use rg_i18n::{tr, trf};
use rg_scene::Page;
use rg_session::{HistoryDay, HistoryState, Session};
use rg_store::SnapshotId;

use super::Editor;
use super::flows::undo_action;
use crate::commands::{self, HISTORY_CONTEXT};
use crate::dialogs;
use crate::notices::{Topic, show_failure, toast};

/// The width of the dialog: a list and a preview.
const DIALOG_WIDTH: f32 = 760.;
/// The height of the list and the preview.
const PANE_HEIGHT: f32 = 340.;
/// The width of the preview of a state's first page.
const PREVIEW_WIDTH: f32 = 240.;

/// The saved states of the open resume, the one selected and its first page.
pub struct HistoryBrowser {
    editor: Entity<Editor>,
    /// Holds the keyboard while the dialog is open, so ⌘S keeps a state from it.
    focus: FocusHandle,
    days: Vec<HistoryDay>,
    selected: Option<HistoryState>,
    /// The first page of the selected state and what it differs in from now.
    preview: Option<(Arc<Page>, String)>,
}

impl HistoryBrowser {
    /// The states of `session`'s resume, kept for `editor`, with the newest selected.
    fn new(editor: Entity<Editor>, session: &Session, cx: &mut Context<Self>) -> Self {
        let mut browser = Self {
            editor,
            focus: cx.focus_handle(),
            days: Vec::new(),
            selected: None,
            preview: None,
        };
        browser.read(session, cx);
        browser
    }

    /// Reads the states of `session`'s resume again and selects the newest.
    fn read(&mut self, session: &Session, cx: &gpui_kit::App) {
        let marked_with = crate::keymap::keys_text("mark-state", cx);
        self.days = session
            .history_days(&TimeZone::system(), &marked_with)
            .unwrap_or_default();
        self.selected = self
            .days
            .first()
            .and_then(|day| day.states.first())
            .cloned();
        self.preview = self
            .selected
            .as_ref()
            .and_then(|state| preview_of(session, &state.id));
    }

    /// ⌘S in the dialog: the current state is kept and shows at the top of the list.
    fn mark_state(&mut self, _: &commands::MarkState, window: &mut Window, cx: &mut Context<Self>) {
        let editor = self.editor.clone();
        editor.update(cx, |editor, cx| editor.keep_state_now(window, cx));
        self.read(&editor.read(cx).session(), cx);
        cx.notify();
    }

    /// Selects `state` and lays out its first page.
    fn select(&mut self, state: HistoryState, cx: &mut Context<Self>) {
        self.preview = preview_of(&self.editor.read(cx).session(), &state.id);
        self.selected = Some(state);
        cx.notify();
    }

    /// The selected state.
    pub fn selected(&self) -> Option<&SnapshotId> {
        self.selected.as_ref().map(|state| &state.id)
    }
}

/// The first page of the state `id` of `session`'s resume and what it differs in from now.
fn preview_of(session: &Session, id: &SnapshotId) -> Option<(Arc<Page>, String)> {
    let preview = session.preview_state(id).ok()?;
    let page = preview.layout.document.pages.first()?.clone();
    Some((Arc::new(page), preview.differs.describe()))
}

impl Render for HistoryBrowser {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .track_focus(&self.focus)
            .key_context(HISTORY_CONTEXT)
            .on_action(cx.listener(Self::mark_state))
            .child(self.states(cx))
    }
}

impl HistoryBrowser {
    /// The list of states beside the preview of the selected one, or why there is none yet.
    fn states(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        if self.days.is_empty() {
            return div()
                .h(px(PANE_HEIGHT))
                .child(trf(
                    "Nothing has been kept yet. A state is kept on its own after every 10 minutes of editing and when the resume closes. Press {keys} to keep the current state now.",
                    &[("keys", &crate::keymap::keys_text("mark-state", cx))],
                ))
                .into_any_element();
        }
        let selected = self.selected().cloned();
        let mut list = v_flex()
            .id("history-states")
            .flex_1()
            .min_w_0()
            .h(px(PANE_HEIGHT))
            .overflow_y_scroll()
            .gap_1();
        let mut index: usize = 0;
        for day in &self.days {
            list = list.child(rg_ui::heading(day.label.clone(), cx).px_2().pt_2());
            for state in &day.states {
                let chosen = state.clone();
                list = list.child(
                    ListItem::new(("history-state", index))
                        .rounded(cx.theme().radius)
                        .selected(selected.as_ref() == Some(&state.id))
                        .on_click(cx.listener(move |browser, _, _, cx| {
                            browser.select(chosen.clone(), cx);
                        }))
                        .child(
                            v_flex()
                                .gap_1()
                                .child(div().child(state.title.clone()))
                                .child(rg_ui::caption(state.meta.clone(), cx).truncate()),
                        ),
                );
                index += 1;
            }
        }
        let page = self.preview.as_ref().map(|(page, _)| page.clone());
        let preview = div()
            .flex_none()
            .w(px(PREVIEW_WIDTH))
            .h(px(PANE_HEIGHT))
            .overflow_hidden()
            .rounded(cx.theme().radius_lg)
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().muted)
            .children(page.map(|page| {
                let zoom = PREVIEW_WIDTH / page.size.width;
                canvas(
                    |_, _, _| {},
                    move |bounds, (), window, cx| {
                        rg_page::paint_page(
                            &page,
                            &rg_scene::Images::new(),
                            bounds.origin,
                            zoom,
                            window,
                            cx,
                        );
                    },
                )
                .size_full()
            }));
        h_flex()
            .w_full()
            .gap_4()
            .items_start()
            .child(list)
            .child(preview)
            .into_any_element()
    }
}

impl Editor {
    /// Opens "Version history" with the saved states of the resume.
    pub(super) fn version_history_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let editor = cx.entity();
        let browser = cx.new(|cx| HistoryBrowser::new(editor.clone(), &self.session(), cx));
        let focus = browser.read(cx).focus.clone();
        let name = self.outline.resume_name.clone();
        dialogs::open(&self.focus, window, cx, move |dialog, _, cx| {
            let (shown, editor) = (browser.read(cx), editor.clone());
            let difference = shown
                .preview
                .as_ref()
                .map_or_else(String::new, |(_, difference)| difference.clone());
            let selected = shown.selected.clone();
            dialog
                .title(tr("Version history"))
                .w(px(DIALOG_WIDTH))
                .child(
                    rg_ui::dialog_body(
                        Some(
                            trf(
                                "Earlier states of \"{name}\". Kept for 90 days.",
                                &[("name", &name)],
                            )
                            .into(),
                        ),
                        cx,
                    )
                    .child(browser.clone()),
                )
                .footer(
                    DialogFooter::new()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(rg_ui::caption(difference, cx)),
                        )
                        .child(
                            Button::new("restore-state")
                                .primary()
                                .label(tr("Restore this state"))
                                .disabled(selected.is_none())
                                .on_click(move |_, window, cx| {
                                    let Some(state) = selected.clone() else {
                                        return;
                                    };
                                    editor.update(cx, |editor, cx| {
                                        let owner = editor.focus.clone();
                                        ask_to_restore(&owner, state, window, cx);
                                    });
                                }),
                        ),
                )
        });
        focus.focus(window, cx);
    }

    pub(super) fn version_history(
        &mut self,
        _: &commands::VersionHistory,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.version_history_now(window, cx);
    }

    pub(super) fn mark_state(
        &mut self,
        _: &commands::MarkState,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.keep_state_now(window, cx);
    }

    /// ⌘S: keeps the current state in the version history and says so.
    fn keep_state_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let found = self.session().mark_state();
        match found {
            Ok(_) => toast(
                &Topic::History,
                Notification::success(tr("Saved to the version history")),
                None,
                window,
                cx,
            ),
            Err(error) => show_failure(&error.message(), window, cx),
        }
    }
}

/// Asks before going back to `state`, then goes back as one undo step.
fn ask_to_restore(
    owner: &FocusHandle,
    state: HistoryState,
    window: &mut Window,
    cx: &mut Context<Editor>,
) {
    dialogs::ask_first(
        owner,
        tr("Go back to this state?").into_owned(),
        trf(
            "{state}. The current state is kept in the history, so you can come back to it.",
            &[("state", &state.quoted)],
        ),
        tr("Restore").into_owned(),
        move |editor: &mut Editor, window, cx| {
            window.close_all_dialogs(cx);
            let restored = editor.session().restore(&state.id);
            match restored {
                Ok(_) => {
                    editor.refresh(window, cx);
                    let message = trf("Restored {state}", &[("state", &state.quoted)]);
                    toast(
                        &Topic::History,
                        Notification::success(message),
                        Some(undo_action(cx.weak_entity())),
                        window,
                        cx,
                    );
                }
                Err(error) => show_failure(&error.message(), window, cx),
            }
        },
        window,
        cx,
    );
}
