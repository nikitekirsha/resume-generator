//! Settings → Storage: where the resumes are, backups, and the version history.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::setting::{SettingField, SettingItem, SettingPage};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    App, Context, Entity, FocusHandle, Focusable as _, IntoElement as _, ParentElement as _,
    PathPromptOptions, SharedString, Styled as _, Window, div,
};
use rg_i18n::{tr, trf, trn};
use rg_model::NodeId;
use rg_session::{
    BackupFrequency, BackupRestore, KEEP_BACKUP_CHOICES, MoveOutcome, SessionError,
    last_backup_when, restore_summary, storage_summary,
};

use rg_store::StoreStats;

use super::{Section, SettingsWindow, change, current, options, pane, report, toggle_row};
use crate::app_actions::MainWindow;
use crate::backups::{self, StorageWork};
use crate::data::AppData;
use crate::dialogs;
use crate::notices::{Topic, show_failure, toast};
use crate::shell::Shell;

/// The Storage pane; `stats` is what the data folder holds, when it could be counted.
pub(super) fn page(
    this: &Entity<SettingsWindow>,
    stats: Option<&StoreStats>,
    cx: &App,
) -> SettingPage {
    let data = cx.global::<AppData>();
    let root = data.workspace().root().to_path_buf();
    let backups = data.backup_folder();
    let settings = data.settings();
    let automatic = settings.storage.back_up_automatically;
    let last_backup = settings.storage.last_backup.map(|taken| {
        let when = last_backup_when(taken, data.workspace().now(), &jiff::tz::TimeZone::system());
        trf("Last backup {when}", &[("when", &when)])
    });
    let summary = stats.map_or_else(
        || tr("Plain JSON files, readable without this app.").into_owned(),
        storage_summary,
    );
    let switch = toggle_row(
        "back-up-automatically",
        tr("Back up automatically"),
        Some(tr("A copy of everything, as a ZIP, in the folder below.").into()),
        |cx| current(cx).storage.back_up_automatically,
        |on, cx| {
            change(cx, |settings| settings.storage.back_up_automatically = on);
            backups::back_up_if_due(cx);
        },
    );
    // How often and how many matter to automatic backups only; backing up by hand and the
    // folder both kinds go to stay.
    let schedule = automatic.then(|| {
        [
            SettingItem::new(tr("How often"), frequency_field()).id("backup-frequency"),
            SettingItem::new(tr("Keep"), keep_field()).id("backups-kept"),
        ]
    });
    let page = SettingPage::new(tr("Storage")).icon(IconName::HardDrive);
    pane(
        page,
        [
            Section::new(tr("Where your resumes are saved")).item(SettingItem::render({
                let this = this.clone();
                move |_, _, cx| data_folder(&this, &root, &summary, cx)
            })),
            Section::new(tr("Backups"))
                .item(switch)
                .items(schedule.into_iter().flatten())
                .item(SettingItem::render({
                    let this = this.clone();
                    move |_, _, cx| backup_buttons(&this, &backups, last_backup.as_deref(), cx)
                })),
            Section::untitled().item(
                SettingItem::new(
                    tr("Version history"),
                    SettingField::render({
                        let this = this.clone();
                        move |_, _, _| {
                            let this = this.clone();
                            Button::new("clear-history")
                                .danger()
                                .small()
                                .label(tr("Clear history..."))
                                .on_click(move |_, window, cx| {
                                    this.update(cx, |settings, cx| {
                                        let owner = settings.focus.clone();
                                        ask_to_clear_history(&owner, window, cx);
                                    });
                                })
                        }
                    }),
                )
                .description(
                    tr("Saved states of each resume: every 10 minutes while you edit, on closing, the ones you mark, and before exports, agent changes and restores. Kept for 90 days.")
                        .into_owned(),
                ),
            ),
        ],
    )
}

/// The data folder's path with Reveal and Change..., and what it holds.
fn data_folder(
    this: &Entity<SettingsWindow>,
    root: &Path,
    summary: &str,
    cx: &App,
) -> gpui_kit::AnyElement {
    let reveal = root.to_path_buf();
    let this = this.clone();
    let busy = backups::busy(cx);
    let moving = busy == Some(StorageWork::Moving);
    v_flex()
        .w_full()
        .gap_2()
        .child(
            h_flex()
                .w_full()
                .gap_2()
                .items_center()
                .child(
                    Icon::new(IconName::Folder)
                        .small()
                        .text_color(cx.theme().muted_foreground),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(root.display().to_string()),
                )
                .child(
                    Button::new("reveal-data-folder")
                        .outline()
                        .small()
                        .label(tr("Reveal"))
                        .on_click(move |_, _, cx| cx.reveal_path(&reveal)),
                )
                .child(
                    Button::new("move-data-folder")
                        .outline()
                        .small()
                        .loading(moving)
                        .disabled(busy.is_some())
                        .label(if moving {
                            tr("Moving...")
                        } else {
                            tr("Change...")
                        })
                        .on_click(move |_, window, cx| {
                            this.update(cx, |_, cx| choose_data_folder(window, cx));
                        }),
                ),
        )
        .child(rg_ui::caption(SharedString::from(summary.to_owned()), cx))
        .into_any_element()
}

fn frequency_field() -> SettingField<SharedString> {
    let value = |frequency: BackupFrequency| match frequency {
        BackupFrequency::Daily => "daily",
        BackupFrequency::Weekly => "weekly",
    };
    SettingField::dropdown(
        options([
            (value(BackupFrequency::Daily), tr("Every day")),
            (value(BackupFrequency::Weekly), tr("Every week")),
        ]),
        move |cx| value(current(cx).storage.frequency).into(),
        |chosen, cx| {
            let frequency = if chosen == "weekly" {
                BackupFrequency::Weekly
            } else {
                BackupFrequency::Daily
            };
            change(cx, |settings| settings.storage.frequency = frequency);
        },
    )
}

fn keep_field() -> SettingField<SharedString> {
    let choices = KEEP_BACKUP_CHOICES.iter().map(|count| {
        (
            count.to_string(),
            trf("Last {count} backups", &[("count", count)]),
        )
    });
    SettingField::dropdown(
        options(choices),
        |cx| current(cx).storage.keep_last.to_string().into(),
        |chosen, cx| {
            if let Ok(keep) = chosen.parse() {
                change(cx, |settings| settings.storage.keep_last = keep);
            }
        },
    )
}

/// Back up now and Restore from backup..., over the folder backups go to and when the last one
/// was made.
fn backup_buttons(
    this: &Entity<SettingsWindow>,
    folder: &Path,
    last_backup: Option<&str>,
    cx: &App,
) -> gpui_kit::AnyElement {
    let restore = this.clone();
    let backed_up = this.clone();
    let busy = backups::busy(cx);
    let backing_up = busy == Some(StorageWork::BackingUp);
    let restoring = busy == Some(StorageWork::Restoring);
    v_flex()
        .w_full()
        .gap_2()
        .child(
            rg_ui::buttons()
                .child(
                    Button::new("back-up-now")
                        .outline()
                        .small()
                        .loading(backing_up)
                        .disabled(busy.is_some())
                        .label(if backing_up {
                            tr("Backing up...")
                        } else {
                            tr("Back up now")
                        })
                        .on_click(move |_, _, cx| {
                            backed_up.update(cx, |_, cx| back_up(cx));
                        }),
                )
                .child(
                    Button::new("restore-backup")
                        .outline()
                        .small()
                        .loading(restoring)
                        .disabled(busy.is_some())
                        .label(if restoring {
                            tr("Restoring...")
                        } else {
                            tr("Restore from backup...")
                        })
                        .on_click(move |_, window, cx| {
                            restore.update(cx, |_, cx| choose_backup(window, cx));
                        }),
                ),
        )
        .child(rg_ui::caption(folder.display().to_string(), cx))
        .children(last_backup.map(|text| rg_ui::caption(text.to_owned(), cx)))
        .into_any_element()
}

fn back_up(cx: &mut App) {
    backups::back_up_now(
        |backed_up, cx| match backed_up {
            Ok(_) => report_done(Notification::success(tr("Backup saved")), cx),
            Err(error) => report_done(Notification::error(error.message()), cx),
        },
        cx,
    );
}

fn choose_backup(window: &mut Window, cx: &mut Context<SettingsWindow>) {
    let chosen = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: None,
    });
    cx.spawn_in(window, async move |settings, cx| {
        let Ok(Ok(Some(paths))) = chosen.await else {
            return;
        };
        let Some(zip) = paths.into_iter().next() else {
            return;
        };
        let _ = settings.update(cx, |_, cx| restore_backup(zip, cx));
    })
    .detach();
}

/// Restores the backup `zip` in the background. The open resume closes first, so that the
/// restore never replaces a file under it, and opens again after.
fn restore_backup(zip: PathBuf, cx: &mut App) {
    if backups::busy(cx).is_some() {
        return;
    }
    MainWindow::with_shell(cx, move |shell, window, cx| {
        let at_once = shell.with_resume_closed(
            move |reopen, _, cx| {
                backups::run(
                    StorageWork::Restoring,
                    move |workspace| workspace.restore_from_backup(&zip),
                    move |restored, cx| restored_backup(restored, reopen, cx),
                    cx,
                );
            },
            window,
            cx,
        );
        if !at_once {
            report_done(
                Notification::info(tr(
                    "The restore waits for your answer about the open resume in the main window. Cancel there drops it.",
                )),
                cx,
            );
        }
    });
}

/// Tells what the restore did and shows the library as it is now, with the resume that was
/// open opened again; also after a restore that failed half way.
fn restored_backup(
    restored: Result<BackupRestore, SessionError>,
    reopen: Option<NodeId>,
    cx: &mut App,
) {
    let notification = match restored {
        Ok(restore) => Notification::success(restore_summary(&restore)),
        Err(error) => Notification::error(error.message()),
    };
    report_done(notification, cx);
    reload_and_reopen(reopen, cx);
}

/// Reads the library again and opens the resume that was open before the storage work.
fn reload_and_reopen(reopen: Option<NodeId>, cx: &mut App) {
    MainWindow::with_shell(cx, move |shell, window, cx| {
        shell.reload(window, cx);
        if let Some(id) = reopen {
            shell.open(&id, window, cx);
        }
    });
}

/// Shows `notification` in the Settings window, or in the main window once Settings closed,
/// and counts the data folder again.
fn report_done(notification: Notification, cx: &mut App) {
    if let Some((handle, settings)) = super::window(cx) {
        let _ = handle.update(cx, |_, window, cx| {
            toast(&Topic::Storage, notification, None, window, cx);
            settings.update(cx, SettingsWindow::count);
        });
    } else {
        MainWindow::with_shell(cx, move |_, window, cx| {
            toast(&Topic::Storage, notification, None, window, cx);
        });
    }
}

fn ask_to_clear_history(
    owner: &FocusHandle,
    window: &mut Window,
    cx: &mut Context<SettingsWindow>,
) {
    dialogs::confirm(
        owner,
        tr("Clear the version history?").into_owned(),
        tr("Every saved state of every resume is deleted. Your resumes are not changed. This cannot be undone.").into_owned(),
        tr("Clear history").into_owned(),
        |settings, window, cx| {
            match cx.global::<AppData>().workspace().clear_history() {
                Ok(cleared) => {
                    let text = trn(
                        cleared as u64,
                        "Cleared {count} history snapshot",
                        "Cleared {count} history snapshots",
                        &[],
                    );
                    toast(&Topic::Storage, Notification::success(text), None, window, cx);
                    settings.count(cx);
                }
                Err(error) => show_failure(&error.message(), window, cx),
            }
        },
        window,
        cx,
    );
}

fn choose_data_folder(window: &mut Window, cx: &mut Context<SettingsWindow>) {
    let chosen = cx.prompt_for_paths(PathPromptOptions {
        files: false,
        directories: true,
        multiple: false,
        prompt: None,
    });
    cx.spawn_in(window, async move |settings, cx| {
        let Ok(Ok(Some(paths))) = chosen.await else {
            return;
        };
        let Some(target) = paths.into_iter().next() else {
            return;
        };
        let _ = settings.update_in(cx, |settings, window, cx| {
            let owner = settings.focus.clone();
            ask_to_move(&owner, target, window, cx);
        });
    })
    .detach();
}

fn ask_to_move(
    owner: &FocusHandle,
    target: PathBuf,
    window: &mut Window,
    cx: &mut Context<SettingsWindow>,
) {
    if target == cx.global::<AppData>().workspace().root() {
        return;
    }
    let path = target.display().to_string();
    dialogs::ask_first(
        owner,
        trf("Move your resumes to \"{path}\"?", &[("path", &path)]),
        tr("Your resumes and their version history are copied to the new folder and checked. Then the old copies are removed and Resume Generator opens from the new folder. Settings and backups stay where they are. If that folder already holds a library, nothing is copied and you can open it instead.").into_owned(),
        tr("Move").into_owned(),
        move |_, _, cx| move_to(target.clone(), cx),
        window,
        cx,
    );
}

/// Moves the library to `target` in the background, with the open resume closed first and
/// opened again after.
fn move_to(target: PathBuf, cx: &mut App) {
    if backups::busy(cx).is_some() {
        return;
    }
    MainWindow::with_shell(cx, move |shell, window, cx| {
        let at_once = shell.with_resume_closed(
            move |reopen, _, cx| {
                let to = target.clone();
                backups::run(
                    StorageWork::Moving,
                    move |workspace| workspace.move_data_folder(&to),
                    move |moved, cx| moved_to(moved, target, reopen, cx),
                    cx,
                );
            },
            window,
            cx,
        );
        if !at_once {
            report_done(
                Notification::info(tr(
                    "The move waits for your answer about the open resume in the main window. Cancel there drops it.",
                )),
                cx,
            );
        }
    });
}

/// Tells how the move went and opens the resume that was open again; a folder that holds a
/// library already is offered instead.
fn moved_to(
    moved: Result<MoveOutcome, SessionError>,
    target: PathBuf,
    reopen: Option<NodeId>,
    cx: &mut App,
) {
    let path = target.display().to_string();
    match moved {
        Ok(MoveOutcome::Moved { files }) => {
            use_data_folder(&target, true, cx);
            let text = trn(
                files as u64,
                "Moved {count} file to {path}",
                "Moved {count} files to {path}",
                &[("path", &path)],
            );
            report_done(Notification::success(text), cx);
            reload_and_reopen(reopen, cx);
        }
        Ok(MoveOutcome::TargetHoldsLibrary { resumes }) => {
            // Nothing may open a resume of this library until the person chose which one to use.
            backups::hold_on(StorageWork::Moving, cx);
            let asked = Rc::new(Cell::new(false));
            let asking = asked.clone();
            MainWindow::with_shell(cx, move |shell, window, cx| {
                window.activate_window();
                ask_to_open_library(shell, target, resumes, reopen, window, cx);
                asking.set(true);
            });
            if !asked.get() {
                backups::release(cx);
            }
        }
        Err(error) => {
            report_done(Notification::error(error.message()), cx);
            reload_and_reopen(reopen, cx);
        }
    }
}

/// Asks in the main window whether to open the library found in `target`; the storage work
/// counts as running until the answer. Cancel opens the resume that was open again.
fn ask_to_open_library(
    shell: &Shell,
    target: PathBuf,
    resumes: usize,
    reopen: Option<NodeId>,
    window: &mut Window,
    cx: &mut App,
) {
    let path = target.display().to_string();
    let message = trn(
        resumes as u64,
        "\"{path}\" already holds a library with {count} resume. Nothing was copied. Open that library instead? Your current resumes stay where they are.",
        "\"{path}\" already holds a library with {count} resumes. Nothing was copied. Open that library instead? Your current resumes stay where they are.",
        &[("path", &path)],
    );
    let opened = Rc::new(Cell::new(false));
    let reopen = Rc::new(Cell::new(reopen));
    dialogs::open_alert(
        &shell.library().focus_handle(cx),
        window,
        cx,
        move |alert, _, _| {
            let (target, opened, reopen) = (target.clone(), opened.clone(), reopen.clone());
            let chosen = opened.clone();
            alert
                .confirm()
                .title(tr("Open the library in that folder?"))
                .description(message.clone())
                .ok_text(tr("Open it"))
                .cancel_text(tr("Cancel"))
                .on_ok(move |_, _, cx| {
                    chosen.set(true);
                    use_data_folder(&target, false, cx);
                    true
                })
                .on_close(move |_, _, cx| {
                    backups::release(cx);
                    if !opened.get() {
                        reload_and_reopen(reopen.take(), cx);
                    }
                })
        },
    );
}

/// Works from the library in `folder` from now on: the window, the agent server and the
/// settings follow it. `moved` says the library itself moved there, with the proposals waiting
/// for review; when another library opens they are dropped, and the person is told.
fn use_data_folder(folder: &Path, moved: bool, cx: &mut App) {
    let left_behind = if moved {
        0
    } else {
        cx.global::<AppData>().workspace().pending_proposals().len()
    };
    let used = cx.global_mut::<AppData>().use_data_folder(folder, moved);
    let switched = used.is_ok();
    report(used, cx);
    crate::agents::Agents::of(cx).update(cx, crate::agents::Agents::reopen);
    MainWindow::with_shell(cx, Shell::reload);
    if switched && left_behind > 0 {
        let text = trn(
            left_behind as u64,
            "{count} proposal from an agent was dropped: it was for the library you left",
            "{count} proposals from agents were dropped: they were for the library you left",
            &[],
        );
        report_done(Notification::warning(text), cx);
    }
    if let Some((handle, settings)) = super::window(cx) {
        let _ = handle.update(cx, |_, _, cx| settings.update(cx, SettingsWindow::count));
    }
}
