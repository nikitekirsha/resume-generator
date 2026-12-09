//! Importing a resume: a file chosen or dropped, or pasted text, read into a draft that the
//! review turns into a resume.

mod review;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::component::alert::Alert;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::DialogFooter;
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, WindowExt as _, v_flex,
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, ExternalPaths, InteractiveElement as _,
    IntoElement, ParentElement as _, PathPromptOptions, Render, Styled as _, Subscription, Task,
    Window, div, px,
};
use rg_i18n::tr;
use rg_session::{
    IMPORT_EXTENSIONS, ImportError, ImportProgress, PendingImport, SessionError,
    recognition_summary,
};

use crate::data::AppData;
use crate::library::Library;

pub use review::{ImportReview, open_review};

/// The width of the import dialog.
const DIALOG_WIDTH: f32 = 560.;
/// The height of the drop zone.
const ZONE_HEIGHT: f32 = 160.;
/// The rows of the paste box.
const PASTE_ROWS: usize = 10;
/// How often the dialog shows how far reading got.
const READING_TICK: Duration = Duration::from_millis(50);
/// The steps of reading, for the progress bar.
const READING_STEPS: usize = 6;

/// Where the import dialog is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stage {
    /// Waiting for a file or a text.
    Choose,
    /// Reading the file `name`.
    Reading {
        /// The file's name.
        name: String,
    },
    /// The file `name` could not be read.
    Failed {
        /// The file's name.
        name: String,
        /// What went wrong, in short.
        title: String,
        /// What went wrong and what to do.
        detail: String,
    },
}

/// The tab of the import dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportTab {
    /// A file chosen or dropped.
    File,
    /// Text pasted into a box.
    Paste,
}

/// The import dialog: a file to choose or drop, or text to paste, and how reading goes.
pub struct ImportDialog {
    library: Entity<Library>,
    stage: Stage,
    tab: ImportTab,
    paste: Entity<TextareaState>,
    /// Steps of reading done so far, counted by the reader on another thread.
    steps: Arc<AtomicUsize>,
    reading: Task<()>,
    _subscriptions: Vec<Subscription>,
}

impl ImportDialog {
    fn new(
        library: Entity<Library>,
        tab: ImportTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let paste = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(PASTE_ROWS)
                .placeholder(tr("Alex Morgan\nSenior Data Engineer\n..."))
        });
        let typed = cx.subscribe(&paste, |_, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        Self {
            library,
            stage: Stage::Choose,
            tab,
            paste,
            steps: Arc::new(AtomicUsize::new(0)),
            reading: Task::ready(()),
            _subscriptions: vec![typed],
        }
    }

    /// Where the dialog is.
    pub fn stage(&self) -> &Stage {
        &self.stage
    }

    /// The tab shown.
    pub fn tab(&self) -> ImportTab {
        self.tab
    }

    fn show_tab(&mut self, tab: ImportTab, window: &mut Window, cx: &mut Context<Self>) {
        self.tab = tab;
        self.stage = Stage::Choose;
        if tab == ImportTab::Paste {
            self.paste.update(cx, |paste, cx| paste.focus(window, cx));
        }
        cx.notify();
    }

    /// Asks for a file and reads it.
    fn choose_file(window: &mut Window, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = chosen.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            this.update_in(cx, |this, window, cx| this.read_file(path, window, cx))
                .ok();
        })
        .detach();
    }

    /// Reads the file at `path`, then opens its review.
    pub fn read_file(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let name = file_name(&path);
        let workspace = cx.global::<AppData>().workspace().clone();
        self.read(name, window, cx, move |progress| {
            workspace.read_import_file(&path, progress)
        });
    }

    /// Reads the pasted text, then opens its review.
    fn read_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.paste.read(cx).value().to_string();
        if text.trim().is_empty() {
            return;
        }
        let workspace = cx.global::<AppData>().workspace().clone();
        self.read(
            tr("Pasted text").into_owned(),
            window,
            cx,
            move |progress| workspace.read_pasted_import(&text, progress),
        );
    }

    /// Reads with `read` on another thread, showing the steps, then opens the review or says
    /// why it failed.
    fn read(
        &mut self,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
        read: impl FnOnce(&mut dyn FnMut(ImportProgress)) -> rg_session::Result<PendingImport>
        + Send
        + 'static,
    ) {
        self.stage = Stage::Reading { name: name.clone() };
        self.steps.store(0, Ordering::Relaxed);
        let steps = Arc::clone(&self.steps);
        let reader = cx.background_spawn(async move {
            read(&mut |_| {
                steps.fetch_add(1, Ordering::Relaxed);
            })
        });
        let library = self.library.clone();
        self.reading = cx.spawn_in(window, async move |this, cx| {
            let ticks = async {
                loop {
                    cx.background_executor().timer(READING_TICK).await;
                    if this.update(cx, |_, cx| cx.notify()).is_err() {
                        break;
                    }
                }
            };
            let read = with_ticks(reader, ticks).await;
            this.update_in(cx, |this, window, cx| match read {
                Ok(pending) => {
                    library.update(cx, Library::reload);
                    window.close_dialog(cx);
                    open_review(&pending.id, true, library.clone(), window, cx);
                }
                Err(error) => {
                    let (title, detail) = failure_words(&error);
                    this.stage = Stage::Failed {
                        name,
                        title,
                        detail,
                    };
                    cx.notify();
                }
            })
            .ok();
        });
        cx.notify();
    }

    /// The dialog's body for the stage it is in.
    fn body(&self, cx: &mut Context<Self>) -> AnyElement {
        match (&self.stage, self.tab) {
            (Stage::Reading { name }, _) => {
                let done = self.steps.load(Ordering::Relaxed).min(READING_STEPS);
                drop_zone(cx)
                    .child(div().child(name.clone()))
                    .child(
                        rg_ui::buttons()
                            .child(Spinner::new().small())
                            .child(rg_ui::caption(tr("Reading the text"), cx)),
                    )
                    .child(
                        div()
                            .w(px(240.))
                            .child(Progress::new("import-progress").value(f32::from(
                                u8::try_from(done * 100 / READING_STEPS).unwrap_or(100),
                            ))),
                    )
                    .into_any_element()
            }
            (Stage::Failed { title, detail, .. }, _) => {
                Alert::error("import-failed", detail.clone())
                    .title(title.clone())
                    .into_any_element()
            }
            (Stage::Choose, ImportTab::Paste) => {
                let text = self.paste.read(cx).value();
                rg_ui::stack()
                    .child(
                        Textarea::new(&self.paste).aria_label(tr("Paste the text of your resume")),
                    )
                    .child(rg_ui::caption(recognition_summary(&text), cx))
                    .into_any_element()
            }
            (Stage::Choose, ImportTab::File) => drop_zone(cx)
                .id("import-drop-zone")
                .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                    if let Some(path) = paths.paths().first() {
                        this.read_file(path.clone(), window, cx);
                    }
                }))
                .child(
                    Icon::new(IconName::FileUp)
                        .size_4()
                        .text_color(cx.theme().muted_foreground),
                )
                .child(div().child(tr("Drop a PDF, DOCX or JSON file")))
                .child(rg_ui::caption(tr("or"), cx))
                .child(
                    Button::new("import-choose-file")
                        .outline()
                        .label(tr("Choose file..."))
                        .on_click(cx.listener(|_, _, window, cx| Self::choose_file(window, cx))),
                )
                .into_any_element(),
        }
    }
}

impl Render for ImportDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = match self.tab {
            ImportTab::File => 0,
            ImportTab::Paste => 1,
        };
        let tabs = TabBar::new("import-tabs")
            .underline()
            .selected_index(selected)
            .on_click(cx.listener(|this, index: &usize, window, cx| {
                let tab = if *index == 0 {
                    ImportTab::File
                } else {
                    ImportTab::Paste
                };
                this.show_tab(tab, window, cx);
            }))
            .child(Tab::new().label(tr("File")))
            .child(Tab::new().label(tr("Paste text")));
        v_flex().w_full().gap_4().child(tabs).child(self.body(cx))
    }
}

/// The dashed area a file is dropped on.
fn drop_zone(cx: &App) -> gpui_kit::Div {
    v_flex()
        .w_full()
        .h(px(ZONE_HEIGHT))
        .items_center()
        .justify_center()
        .gap_2()
        .rounded(cx.theme().radius_lg)
        .border_1()
        .border_dashed()
        .border_color(cx.theme().border)
}

/// What the dialog says when reading failed: a title and what to do.
fn failure_words(error: &SessionError) -> (String, String) {
    match error {
        SessionError::Import(ImportError::NoTextLayer) => (
            tr("This PDF has no text to read").into_owned(),
            tr("This PDF has no text to read: every page is a picture. Export the original as a PDF with selectable text, or paste the text.").into_owned(),
        ),
        SessionError::Import(ImportError::EmptyText) => (
            tr("There is no text to read").into_owned(),
            tr("Nothing in it looks like a resume. Choose another file, or paste the text.")
                .into_owned(),
        ),
        other => (tr("This file can't be read").into_owned(), sentence(&other.to_string())),
    }
}

/// `text` with a capital first letter and a full stop.
fn sentence(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        format!("{}{}.", first.to_uppercase(), chars.as_str())
    })
}

/// The name of the file at `path`.
fn file_name(path: &Path) -> String {
    path.file_name()
        .map_or_default(|name| name.to_string_lossy().into_owned())
}

/// Waits for `work` while `ticks` runs beside it, and gives what `work` gave.
async fn with_ticks<T>(
    work: impl std::future::Future<Output = T>,
    ticks: impl std::future::Future<Output = ()>,
) -> T {
    let work = std::pin::pin!(work);
    let ticks = std::pin::pin!(ticks);
    let mut work = work;
    let mut ticks = ticks;
    std::future::poll_fn(move |cx| {
        if let std::task::Poll::Ready(done) = work.as_mut().poll(cx) {
            return std::task::Poll::Ready(done);
        }
        let _ = ticks.as_mut().poll(cx);
        std::task::Poll::Pending
    })
    .await
}

/// Opens the import dialog on `tab` for the library `library`.
pub fn open(library: Entity<Library>, tab: ImportTab, window: &mut Window, cx: &mut App) {
    let dialog = cx.new(|cx| ImportDialog::new(library, tab, window, cx));
    show(dialog, window, cx);
}

/// Opens the import dialog and reads the files in `paths`: the first one it can import.
pub fn read_dropped(
    library: Entity<Library>,
    paths: &[PathBuf],
    window: &mut Window,
    cx: &mut App,
) {
    let path = paths
        .iter()
        .find(|path| {
            path.extension().is_some_and(|extension| {
                IMPORT_EXTENSIONS.contains(&extension.to_string_lossy().to_lowercase().as_str())
            })
        })
        .or_else(|| paths.first())
        .cloned();
    let Some(path) = path else {
        return;
    };
    window.close_all_dialogs(cx);
    let dialog = cx.new(|cx| ImportDialog::new(library, ImportTab::File, window, cx));
    dialog.update(cx, |dialog, cx| dialog.read_file(path, window, cx));
    show(dialog, window, cx);
}

/// Shows `dialog` with the footer of its stage.
fn show(dialog: Entity<ImportDialog>, window: &mut Window, cx: &mut App) {
    window.open_dialog(cx, move |modal, _, cx| {
        let shown = dialog.read(cx);
        let footer = footer(&dialog, shown, cx);
        modal
            .title(tr("Import a resume"))
            .w(px(DIALOG_WIDTH))
            .child(rg_ui::dialog_body(None, cx).child(dialog.clone()))
            .footer(footer)
    });
}

/// The buttons of the dialog's stage.
fn footer(dialog: &Entity<ImportDialog>, shown: &ImportDialog, cx: &App) -> DialogFooter {
    let cancel = Button::new("import-cancel")
        .outline()
        .label(tr("Cancel"))
        .on_click(|_, window, cx| window.close_dialog(cx));
    match (&shown.stage, shown.tab) {
        (Stage::Failed { .. }, _) => DialogFooter::new()
            .child(
                Button::new("import-another")
                    .outline()
                    .label(tr("Choose another file..."))
                    .on_click({
                        let dialog = dialog.clone();
                        move |_, window, cx| {
                            dialog.update(cx, |dialog, cx| {
                                dialog.show_tab(ImportTab::File, window, cx);
                                ImportDialog::choose_file(window, cx);
                            });
                        }
                    }),
            )
            .child(
                Button::new("import-paste-instead")
                    .primary()
                    .label(tr("Paste the text instead"))
                    .on_click({
                        let dialog = dialog.clone();
                        move |_, window, cx| {
                            dialog.update(cx, |dialog, cx| {
                                dialog.show_tab(ImportTab::Paste, window, cx);
                            });
                        }
                    }),
            ),
        (Stage::Choose, ImportTab::Paste) => {
            let empty = shown.paste.read(cx).value().trim().is_empty();
            DialogFooter::new().child(cancel).child(
                Button::new("import-read-text")
                    .primary()
                    .label(tr("Read text"))
                    .disabled(empty)
                    .on_click({
                        let dialog = dialog.clone();
                        move |_, window, cx| {
                            dialog.update(cx, |dialog, cx| dialog.read_text(window, cx));
                        }
                    }),
            )
        }
        _ => DialogFooter::new().child(cancel),
    }
}
