//! The saved states of a resume whose file cannot be opened, to put one in place of the file.

use gpui_kit::component::button::Button;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::{
    App, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use jiff::tz::TimeZone;
use rg_i18n::{tr, trf};
use rg_model::NodeId;
use rg_session::{HistoryDay, HistoryState};

use super::Library;
use crate::data::AppData;
use crate::dialogs;
use crate::notices::{Topic, show_failure, toast};

const DIALOG_WIDTH: f32 = 520.;
const LIST_HEIGHT: f32 = 360.;

/// Opens the list of saved states of the resume `id`, whose file `file` cannot be opened.
/// The keyboard goes back to `owner` after.
pub fn open(
    owner: &FocusHandle,
    id: &NodeId,
    file: &str,
    window: &mut Window,
    cx: &mut Context<Library>,
) {
    let marked_with = crate::keymap::keys_text("mark-state", cx);
    let days =
        cx.global::<AppData>()
            .workspace()
            .saved_state_days(id, &TimeZone::system(), &marked_with);
    let days = match days {
        Ok(days) => days,
        Err(error) => {
            show_failure(&error.message(), window, cx);
            return;
        }
    };
    let (library, id, file) = (cx.entity(), id.clone(), file.to_owned());
    dialogs::open(owner, window, cx, move |dialog, _, cx| {
        let about = if days.is_empty() {
            tr("This resume has no saved states, so there is nothing to put in place of its file.")
        } else {
            tr(
                "Its file can't be opened. Choose a saved state to put in its place; the damaged file is kept beside the version history.",
            )
        };
        dialog
            .title(trf("Restore \"{name}\"", &[("name", &file)]))
            .w(px(DIALOG_WIDTH))
            .child(
                rg_ui::dialog_body(Some(about.into_owned().into()), cx)
                    .child(state_list(&days, &library, &id, &file, cx)),
            )
    });
}

/// The saved states by day, each with Restore.
fn state_list(
    days: &[HistoryDay],
    library: &Entity<Library>,
    id: &NodeId,
    file: &str,
    cx: &App,
) -> impl IntoElement + use<> {
    let mut list = v_flex()
        .id("saved-states")
        .max_h(px(LIST_HEIGHT))
        .overflow_y_scroll()
        .gap_1();
    let mut row = 0usize;
    for day in days {
        list = list.child(div().pt_2().child(rg_ui::caption(day.label.clone(), cx)));
        for state in &day.states {
            list = list.child(state_row(row, state, library, id, file, cx));
            row += 1;
        }
    }
    list
}

/// A saved state: what it is, when, and Restore.
fn state_row(
    row: usize,
    state: &HistoryState,
    library: &Entity<Library>,
    id: &NodeId,
    file: &str,
    cx: &App,
) -> impl IntoElement + use<> {
    let (library, id, snapshot, file) = (
        library.clone(),
        id.clone(),
        state.id.clone(),
        file.to_owned(),
    );
    h_flex()
        .w_full()
        .gap_3()
        .py_1()
        .items_center()
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(div().truncate().child(state.title.clone()))
                .child(rg_ui::caption(state.meta.clone(), cx).truncate()),
        )
        .child(
            Button::new(("restore-saved-state", row))
                .outline()
                .small()
                .label(tr("Restore"))
                .on_click(move |_, window, cx| {
                    window.close_dialog(cx);
                    restore(&library, &id, &snapshot, &file, window, cx);
                }),
        )
}

/// Puts the saved state `snapshot` in place of the damaged file of `id`.
fn restore(
    library: &Entity<Library>,
    id: &NodeId,
    snapshot: &rg_store::SnapshotId,
    file: &str,
    window: &mut Window,
    cx: &mut App,
) {
    match cx
        .global::<AppData>()
        .workspace()
        .restore_saved_state(id, snapshot)
    {
        Ok(()) => {
            library.update(cx, Library::reload);
            let text = trf("\"{name}\" can be opened again", &[("name", &file)]);
            toast(
                &Topic::Resume(id.clone()),
                Notification::success(text),
                None,
                window,
                cx,
            );
        }
        Err(error) => show_failure(&error.message(), window, cx),
    }
}
