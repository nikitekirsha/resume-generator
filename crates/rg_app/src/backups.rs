//! Backups and the other storage work that runs off the interface thread: one backup on
//! request, automatic ones while the settings ask for them (checked at the start, when they are
//! turned on and every hour after), restoring a backup and moving the data folder.

use std::time::Duration;

use gpui_kit::{App, AppContext as _, Global};
use rg_i18n::trf;
use rg_session::{BackupReport, SessionError, StorageHold, Workspace, backup_due};

use crate::app_actions::MainWindow;
use crate::data::AppData;
use crate::notices::show_failure;

/// How often the automatic backup looks whether one is due.
const AUTOMATIC_TICK: Duration = Duration::from_hours(1);

/// Storage work that runs in the background; one at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageWork {
    /// A backup is being written.
    BackingUp,
    /// A backup is being restored.
    Restoring,
    /// The data folder is moving.
    Moving,
}

/// The storage work running now, and whether the application quits once it is done.
#[derive(Default)]
struct Busy {
    work: Option<StorageWork>,
    quit_after: bool,
}

impl Global for Busy {}

/// The storage work running now, if any; the Storage settings show it and wait.
pub fn busy(cx: &App) -> Option<StorageWork> {
    cx.try_global::<Busy>().and_then(|busy| busy.work)
}

/// The storage work during which the library takes no change, if it runs: a restore or a move.
/// The library's actions wait for it.
pub fn holding_library(cx: &App) -> Option<StorageHold> {
    match busy(cx)? {
        StorageWork::Restoring => Some(StorageHold::Restoring),
        StorageWork::Moving => Some(StorageHold::Moving),
        StorageWork::BackingUp => None,
    }
}

/// Why a change of the library waits, in words, while a restore or a move runs.
pub fn library_held_message(cx: &App) -> Option<String> {
    holding_library(cx).map(|hold| SessionError::LibraryBusy(hold).message())
}

/// Counts `kind` as running until [`release`]: storage work that ends with a question, whose
/// answer the library waits for.
pub fn hold_on(kind: StorageWork, cx: &mut App) {
    cx.default_global::<Busy>().work = Some(kind);
    cx.refresh_windows();
}

/// Ends the storage work counted as running, and quits when the person asked to quit once it
/// was done.
pub fn release(cx: &mut App) {
    let busy = cx.default_global::<Busy>();
    busy.work = None;
    let quit = std::mem::take(&mut busy.quit_after);
    cx.refresh_windows();
    if quit {
        crate::app_actions::quit(cx);
    }
}

/// Quits once the storage work running now is done.
pub fn quit_when_done(cx: &mut App) {
    cx.default_global::<Busy>().quit_after = true;
}

/// Runs `work` on the library in the background as `kind`, then `done` with what it returned.
/// Nothing runs, and `false` comes back, while other storage work runs.
pub fn run<T: Send + 'static>(
    kind: StorageWork,
    work: impl FnOnce(&Workspace) -> T + Send + 'static,
    done: impl FnOnce(T, &mut App) + 'static,
    cx: &mut App,
) -> bool {
    if busy(cx).is_some() {
        return false;
    }
    hold_on(kind, cx);
    let workspace = cx.global::<AppData>().workspace().clone();
    let task = cx.background_spawn(async move { work(&workspace) });
    cx.spawn(async move |cx| {
        let outcome = task.await;
        cx.update(|cx| {
            cx.default_global::<Busy>().work = None;
            done(outcome, cx);
            // `done` may count the work as running on until a question is answered.
            if busy(cx).is_none() {
                release(cx);
            }
        });
    })
    .detach();
    true
}

/// Backs everything up into the backup folder in the background and records when; `done`
/// hears how it went. Returns `false` while other storage work runs.
pub fn back_up_now(
    done: impl FnOnce(Result<BackupReport, SessionError>, &mut App) + 'static,
    cx: &mut App,
) -> bool {
    let folder = cx.global::<AppData>().backup_folder();
    run(
        StorageWork::BackingUp,
        move |workspace| workspace.back_up_now(&folder, &jiff::tz::TimeZone::system()),
        move |backed_up, cx| {
            let recorded = backed_up.and_then(|report| {
                cx.global::<AppData>().change_settings(|settings| {
                    settings.storage.last_backup = Some(report.taken);
                })?;
                Ok(report)
            });
            done(recorded, cx);
        },
        cx,
    )
}

/// Backs up when an automatic backup is due; a failure shows in the main window.
pub fn back_up_if_due(cx: &mut App) {
    let data = cx.global::<AppData>();
    if !backup_due(&data.settings(), data.workspace().now()) {
        return;
    }
    back_up_now(
        |backed_up, cx| {
            if let Err(error) = backed_up {
                let message = trf(
                    "The automatic backup failed. {message}",
                    &[("message", &error.message())],
                );
                MainWindow::with_shell(cx, move |_, window, cx| show_failure(&message, window, cx));
            }
        },
        cx,
    );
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
