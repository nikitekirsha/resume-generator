//! Backups: one on request, and automatic ones while the settings ask for them, checked at the
//! start, when they are turned on and every hour after.

use std::time::Duration;

use gpui_kit::App;
use rg_i18n::trf;
use rg_session::{BackupReport, SessionError, backup_due};

use crate::app_actions::MainWindow;
use crate::data::AppData;
use crate::notices::show_failure;

/// How often the automatic backup looks whether one is due.
const AUTOMATIC_TICK: Duration = Duration::from_hours(1);

/// Backs everything up into the backup folder now and records when.
pub fn back_up_now(cx: &mut App) -> Result<BackupReport, SessionError> {
    let data = cx.global::<AppData>();
    let report = data
        .workspace()
        .back_up_now(&data.backup_folder(), &jiff::tz::TimeZone::system())?;
    data.change_settings(|settings| settings.storage.last_backup = Some(report.taken))?;
    Ok(report)
}

/// Backs up when an automatic backup is due; a failure shows in the main window.
pub fn back_up_if_due(cx: &mut App) {
    let data = cx.global::<AppData>();
    if !backup_due(&data.settings(), data.workspace().now()) {
        return;
    }
    if let Err(error) = back_up_now(cx) {
        let message = trf(
            "The automatic backup failed. {message}",
            &[("message", &error.message())],
        );
        MainWindow::with_shell(cx, move |_, window, cx| show_failure(&message, window, cx));
    }
}

/// Backs up now if due, then looks again every hour while the application runs.
pub fn keep_backing_up(cx: &mut App) {
    back_up_if_due(cx);
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(AUTOMATIC_TICK).await;
            cx.update(back_up_if_due);
        }
    })
    .detach();
}
