//! Settings → Storage: where the resumes are, backups, and the version history.

use std::path::{Path, PathBuf};

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::setting::{SettingField, SettingItem, SettingPage};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    App, Context, Entity, FocusHandle, IntoElement as _, ParentElement as _, PathPromptOptions,
    SharedString, Styled as _, Window, div,
};
use rg_i18n::{tr, trf, trn};
use rg_session::{
    BackupFrequency, KEEP_BACKUP_CHOICES, MoveOutcome, last_backup_when, restore_summary,
    storage_summary,
};

use rg_store::StoreStats;

use super::{Section, SettingsWindow, change, current, options, pane, report, toggle_row};
use crate::app_actions::MainWindow;
use crate::backups;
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
        || tr("Plain JSON files plus photos, readable without this app.").into_owned(),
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
                    tr("Snapshots before exports, agent edits and restores. Kept for 90 days.")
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
                        .label(tr("Change..."))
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
    v_flex()
        .w_full()
        .gap_2()
        .child(
            rg_ui::buttons()
                .child(
                    Button::new("back-up-now")
                        .outline()
                        .small()
                        .label(tr("Back up now"))
                        .on_click(move |_, window, cx| {
                            backed_up.update(cx, |settings, cx| back_up(settings, window, cx));
                        }),
                )
                .child(
                    Button::new("restore-backup")
                        .outline()
                        .small()
                        .label(tr("Restore from backup..."))
                        .on_click(move |_, window, cx| {
                            restore.update(cx, |_, cx| choose_backup(window, cx));
                        }),
                ),
        )
        .child(rg_ui::caption(folder.display().to_string(), cx))
        .children(last_backup.map(|text| rg_ui::caption(text.to_owned(), cx)))
        .into_any_element()
}

fn back_up(settings: &mut SettingsWindow, window: &mut Window, cx: &mut Context<SettingsWindow>) {
    match backups::back_up_now(cx) {
        Ok(_) => {
            toast(
                &Topic::Storage,
                Notification::success(tr("Backup saved")),
                None,
                window,
                cx,
            );
            settings.count(cx);
        }
        Err(error) => show_failure(&error.to_string(), window, cx),
    }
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
        let _ = settings.update_in(cx, |settings, window, cx| {
            let restored = cx.global::<AppData>().workspace().restore_from_backup(&zip);
            match restored {
                Ok(restore) => {
                    toast(
                        &Topic::Storage,
                        Notification::success(restore_summary(&restore)),
                        None,
                        window,
                        cx,
                    );
                    settings.count(cx);
                    MainWindow::with_shell(cx, Shell::reload);
                }
                Err(error) => show_failure(&error.to_string(), window, cx),
            }
        });
    })
    .detach();
}

fn ask_to_clear_history(
    owner: &FocusHandle,
    window: &mut Window,
    cx: &mut Context<SettingsWindow>,
) {
    dialogs::confirm(
        owner,
        tr("Clear the version history?").into_owned(),
        tr("Every saved state of every resume is deleted: the snapshots made before exports, agent edits and restores. Your resumes are not changed. This cannot be undone.").into_owned(),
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
                Err(error) => show_failure(&error.to_string(), window, cx),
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
        tr("Your resumes, photos and version history are copied to the new folder and checked. Then the old copies are removed and Resume Generator opens from the new folder. Settings and backups stay where they are. If that folder already holds a library, nothing is copied and you can open it instead.").into_owned(),
        tr("Move").into_owned(),
        move |settings, window, cx| move_to(settings, &target, window, cx),
        window,
        cx,
    );
}

fn move_to(
    settings: &mut SettingsWindow,
    target: &Path,
    window: &mut Window,
    cx: &mut Context<SettingsWindow>,
) {
    MainWindow::with_shell(cx, Shell::close_resume);
    let moved = cx.global::<AppData>().workspace().move_data_folder(target);
    let path = target.display().to_string();
    match moved {
        Ok(MoveOutcome::Moved { files }) => {
            use_data_folder(target, cx);
            let text = trn(
                files as u64,
                "Moved {count} file to {path}",
                "Moved {count} files to {path}",
                &[("path", &path)],
            );
            toast(
                &Topic::Storage,
                Notification::success(text),
                None,
                window,
                cx,
            );
            settings.count(cx);
        }
        Ok(MoveOutcome::TargetHoldsLibrary { resumes }) => {
            let target = target.to_path_buf();
            dialogs::ask_first(
                &settings.focus.clone(),
                tr("Open the library in that folder?").into_owned(),
                trn(
                    resumes as u64,
                    "\"{path}\" already holds a library with {count} resume. Nothing was copied. Open that library instead? Your current resumes stay where they are.",
                    "\"{path}\" already holds a library with {count} resumes. Nothing was copied. Open that library instead? Your current resumes stay where they are.",
                    &[("path", &path)],
                ),
                tr("Open it").into_owned(),
                move |settings, _, cx| {
                    use_data_folder(&target, cx);
                    settings.count(cx);
                },
                window,
                cx,
            );
        }
        Err(error) => show_failure(&error.to_string(), window, cx),
    }
}

/// Works from the library in `folder` from now on: the window, the agent server and the
/// settings follow it.
fn use_data_folder(folder: &Path, cx: &mut App) {
    let used = cx.global_mut::<AppData>().use_data_folder(folder);
    report(used, cx);
    crate::agents::Agents::of(cx).update(cx, crate::agents::Agents::reopen);
    MainWindow::with_shell(cx, Shell::reload);
}
