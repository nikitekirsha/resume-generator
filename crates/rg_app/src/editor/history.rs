//! The version history: keeping the current state with ⌘S, and the dialog that lists the
//! saved states by day, previews one and goes back to it.

use std::sync::Arc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::DialogFooter;
use gpui_kit::component::list::ListItem;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::{
    AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, StatefulInteractiveElement as _, Styled as _, Window, canvas, div, px,
};
use jiff::tz::TimeZone;
use rg_i18n::{tr, trf};
use rg_scene::Page;
use rg_session::{HistoryDay, HistoryState, Session};
use rg_store::SnapshotId;

use super::Editor;
use super::flows::with_undo;
use crate::commands;
use crate::dialogs;
use crate::notices::show_failure;

/// The width of the dialog: a list and a preview.
const DIALOG_WIDTH: f32 = 760.;
/// The height of the list and the preview.
const PANE_HEIGHT: f32 = 340.;
/// The width of the preview of a state's first page.
const PREVIEW_WIDTH: f32 = 240.;

/// The saved states of the open resume, the one selected and its first page.
pub struct HistoryBrowser {
    editor: Entity<Editor>,
    days: Vec<HistoryDay>,
    selected: Option<HistoryState>,
    /// The first page of the selected state and what it differs in from now.
    preview: Option<(Arc<Page>, String)>,
}

impl HistoryBrowser {
    /// The states of `session`'s resume, kept for `editor`, with the newest selected.
    fn new(editor: Entity<Editor>, session: &Session) -> Self {
        let days = session
            .history_days(&TimeZone::system())
            .unwrap_or_default();
        let selected = days.first().and_then(|day| day.states.first()).cloned();
        let preview = selected
            .as_ref()
            .and_then(|state| preview_of(session, &state.id));
        Self {
            editor,
            days,
            selected,
            preview,
        }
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
        if self.days.is_empty() {
            return div()
                .h(px(PANE_HEIGHT))
                .child(tr(
                    "Nothing has been kept yet. Press ⌘S to keep the current state.",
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
                        rg_page::paint_page(&page, bounds.origin, zoom, window, cx);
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
        let browser = cx.new(|_| HistoryBrowser::new(editor.clone(), &self.session()));
        let name = self.outline.resume_name.clone();
        window.open_dialog(cx, move |dialog, _, cx| {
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
                                    editor.update(cx, |_, cx| ask_to_restore(state, window, cx));
                                }),
                        ),
                )
        });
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
        let found = self.session().mark_state();
        match found {
            Ok(_) => window.push_notification(
                Notification::success(tr("Saved to the version history")),
                cx,
            ),
            Err(error) => show_failure(&error.to_string(), window, cx),
        }
    }
}

/// Asks before going back to `state`, then goes back as one undo step.
fn ask_to_restore(state: HistoryState, window: &mut Window, cx: &mut Context<Editor>) {
    dialogs::ask_first(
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
                    window.push_notification(
                        with_undo(Notification::success(message), cx.entity()),
                        cx,
                    );
                }
                Err(error) => show_failure(&error.to_string(), window, cx),
            }
        },
        window,
        cx,
    );
}
