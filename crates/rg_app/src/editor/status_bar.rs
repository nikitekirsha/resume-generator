//! The status bar: whether the resume is saved, its pages and words, the zoom, the preview and
//! the screening score, which opens the check.

use gpui_kit::assets::IconName;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::status_bar::StatusBar;
use gpui_kit::{Context, IntoElement, ParentElement as _, Styled as _};
use rg_i18n::{tr, trf, trn};
use rg_session::{SaveStatus, ScoreBand};

use super::Editor;
use super::zoom::percent;
use crate::commands::{CONTEXT, FitWidth, OpenCheckTab, Preview, ZoomIn, ZoomOut};

/// What the status bar says about saving.
pub fn save_text(status: &SaveStatus) -> String {
    match status {
        SaveStatus::Saved if cfg!(target_os = "macos") => tr("Saved on this Mac"),
        SaveStatus::Saved => tr("Saved"),
        SaveStatus::CouldNotSave { .. } => tr("Could not save"),
        SaveStatus::ChangedElsewhere { .. } => tr("Changed in another window"),
    }
    .into_owned()
}

/// The status bar of `editor`.
pub(super) fn render(editor: &Editor, cx: &mut Context<Editor>) -> impl IntoElement {
    let counts = &editor.status;
    let pages = trn(counts.pages as u64, "{count} page", "{count} pages", &[]);
    let words = trn(counts.words as u64, "{count} word", "{count} words", &[]);
    let score = counts.screening_score;
    let chip = Button::new("screening");
    let chip = match ScoreBand::of(score) {
        ScoreBand::Good => chip.success(),
        ScoreBand::Fair => chip.warning(),
        ScoreBand::Poor => chip.danger(),
    };
    let save = match &editor.save_status {
        // The reason can be a long path, so it waits in the tooltip.
        status @ SaveStatus::CouldNotSave { reason } => Button::new("could-not-save")
            .danger()
            .xsmall()
            .icon(IconName::TriangleAlert)
            .label(save_text(status))
            .tooltip(reason.clone())
            .into_any_element(),
        status @ SaveStatus::ChangedElsewhere { .. } => Button::new("changed-elsewhere")
            .warning()
            .xsmall()
            .icon(IconName::TriangleAlert)
            .label(save_text(status))
            .tooltip(tr("Choose which copy stays"))
            .on_click(cx.listener(|_, _, window, cx| {
                let editor = cx.entity();
                window.defer(cx, move |window, cx| {
                    super::ask_which_copy(&editor, None, window, cx);
                });
            }))
            .into_any_element(),
        status => rg_ui::caption(save_text(status), cx).into_any_element(),
    };
    StatusBar::new()
        .px_3()
        .left(
            rg_ui::buttons()
                .gap_3()
                .child(save)
                .child(rg_ui::caption(format!("{pages} · {words}"), cx)),
        )
        .right(
            rg_ui::buttons()
                .child(
                    Button::new("zoom-out")
                        .ghost()
                        .xsmall()
                        .icon(IconName::Minus)
                        .tooltip_with_action(tr("Zoom out"), &ZoomOut, Some(CONTEXT))
                        .on_click(cx.listener(|editor, _, window, cx| {
                            editor.zoom_out(&ZoomOut, window, cx);
                        })),
                )
                .child(rg_ui::caption(percent(editor.scale()), cx))
                .child(
                    Button::new("zoom-in")
                        .ghost()
                        .xsmall()
                        .icon(IconName::Plus)
                        .tooltip_with_action(tr("Zoom in"), &ZoomIn, Some(CONTEXT))
                        .on_click(cx.listener(|editor, _, window, cx| {
                            editor.zoom_in(&ZoomIn, window, cx);
                        })),
                )
                .child(
                    Button::new("zoom-fit")
                        .outline()
                        .xsmall()
                        .label(tr("Fit"))
                        .tooltip_with_action(tr("Fit the page width"), &FitWidth, Some(CONTEXT))
                        .on_click(cx.listener(|editor, _, window, cx| {
                            editor.fit_width(&FitWidth, window, cx);
                        })),
                )
                .child(
                    Button::new("preview")
                        .ghost()
                        .xsmall()
                        .icon(IconName::Eye)
                        .tooltip_with_action(tr("Preview the page"), &Preview, Some(CONTEXT))
                        .on_click(cx.listener(|editor, _, window, cx| {
                            editor.preview(&Preview, window, cx);
                        })),
                )
                .child(
                    chip.xsmall()
                        .label(trf("Screening {score}", &[("score", &score)]))
                        .tooltip_with_action(tr("Open the check"), &OpenCheckTab, Some(CONTEXT))
                        .on_click(cx.listener(|editor, _, window, cx| {
                            editor.open_check_tab(&OpenCheckTab, window, cx);
                        })),
                ),
        )
}
