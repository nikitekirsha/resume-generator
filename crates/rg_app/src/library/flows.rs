//! What the library does with a card, and the ways to start a resume: open, rename, copy,
//! export, archive, discard, trash; import and a new blank resume.

use std::path::PathBuf;

use gpui_kit::component::notification::Notification;
use gpui_kit::{App, AppContext as _, Context, FocusHandle, Window};
use rg_i18n::{tr, trf};
use rg_model::NodeId;
use rg_session::{CardAction, LibraryItem, PendingItem, SessionError, TrashListing};

use super::{Library, LibraryEvent};
use crate::app_actions::MainWindow;
use crate::data::AppData;
use crate::dialogs;
use crate::import::ImportTab;
use crate::notices::{ToastAction, Topic, show_downloaded, show_failure, toast};

/// Does `action` with the card of `item`.
pub fn run(
    action: CardAction,
    item: &LibraryItem,
    library: &mut Library,
    window: &mut Window,
    cx: &mut Context<Library>,
) {
    let workspace = cx.global::<AppData>().workspace().clone();
    if action == CardAction::ShowFile {
        show_file(item, cx);
        return;
    }
    if refused_while_held(window, cx) {
        return;
    }
    let Some(id) = item.id().cloned() else {
        return;
    };
    let done = match action {
        CardAction::Open => workspace.mark_opened(&id).map(|()| {
            cx.emit(LibraryEvent::Open(id));
            library.reload(cx);
        }),
        CardAction::Review => {
            review(item, window, cx);
            Ok(())
        }
        CardAction::Rename => {
            rename(&library.focus.clone(), &id, &item.name(), window, cx);
            Ok(())
        }
        CardAction::Duplicate => workspace.duplicate(&id).map(|copy| {
            library.reload(cx);
            library.select(copy.as_str(), cx);
        }),
        CardAction::ExportPdf => {
            write_file(window, cx, move || workspace.export_pdf(&id));
            Ok(())
        }
        CardAction::DownloadJson => {
            write_file(window, cx, move || workspace.export_json(&id));
            Ok(())
        }
        CardAction::Archive | CardAction::Unarchive => workspace
            .set_archived(&id, action == CardAction::Archive)
            .map(|()| library.reload(cx)),
        CardAction::DiscardImport => {
            discard(&library.focus.clone(), &id, &item.name(), window, cx);
            Ok(())
        }
        CardAction::MoveToTrash => {
            trash(&library.focus.clone(), &id, item, window, cx);
            Ok(())
        }
        CardAction::RestoreSavedState => {
            super::restore::open(&library.focus.clone(), &id, &item.name(), window, cx);
            Ok(())
        }
        CardAction::ShowFile => Ok(()),
    };
    if let Err(error) = done {
        show_failure(&error.message(), window, cx);
    }
}

/// Says why the library takes no change now, and returns `true`, while it is restored or moved.
pub fn refused_while_held(window: &mut Window, cx: &mut App) -> bool {
    let Some(message) = crate::backups::library_held_message(cx) else {
        return false;
    };
    show_failure(&message, window, cx);
    true
}

/// Says why a card cannot be opened: its file is damaged.
pub fn explain_unopenable(item: &LibraryItem, window: &mut Window, cx: &mut Context<Library>) {
    let message = match item {
        LibraryItem::Pending(PendingItem::Damaged { reason, .. }) => trf(
            "This import can't be reviewed: {problem}. Discard it from its menu.",
            &[("problem", reason)],
        ),
        LibraryItem::Damaged { id: Some(id), file } => {
            let message = tr(
                "This resume can't be opened. Its file is damaged, so the editor can't show it. A saved state can take its place.",
            );
            let (library, id, file) = (cx.entity(), id.clone(), file.clone());
            let restore = ToastAction::new(tr("Restore a saved state..."), move |window, cx| {
                library.update(cx, |library, cx| {
                    super::restore::open(&library.focus.clone(), &id, &file, window, cx);
                });
            });
            toast(
                &Topic::Failure,
                Notification::error(message),
                Some(restore),
                window,
                cx,
            );
            return;
        }
        _ => tr("This resume can't be opened. Its file is damaged, so the editor can't show it.")
            .into_owned(),
    };
    show_failure(&message, window, cx);
}

/// A new blank resume in the system's language, opened in the editor.
pub fn new_resume(library: &mut Library, window: &mut Window, cx: &mut Context<Library>) {
    if refused_while_held(window, cx) {
        return;
    }
    let data = cx.global::<AppData>();
    let created = data
        .resume_language()
        .and_then(|language| data.workspace().create_blank("", &language));
    match created {
        Ok(id) => {
            library.reload(cx);
            library.select(id.as_str(), cx);
            cx.emit(LibraryEvent::OpenBlank(id));
        }
        Err(error) => show_failure(&error.message(), window, cx),
    }
}

/// Opens the import dialog: a file to choose or drop, or text to paste.
pub fn import(_: &mut Library, window: &mut Window, cx: &mut Context<Library>) {
    if refused_while_held(window, cx) {
        return;
    }
    crate::import::open(cx.entity(), ImportTab::File, window, cx);
}

/// The review of an import waiting in the library.
fn review(item: &LibraryItem, window: &mut Window, cx: &mut Context<Library>) {
    let LibraryItem::Pending(PendingItem::Ready(listing)) = item else {
        explain_unopenable(item, window, cx);
        return;
    };
    crate::import::open_review(&listing.id, false, cx.entity(), window, cx);
}

fn rename(
    owner: &FocusHandle,
    id: &NodeId,
    name: &str,
    window: &mut Window,
    cx: &mut Context<Library>,
) {
    let id = id.clone();
    dialogs::ask_name(
        owner,
        tr("Rename resume").into_owned(),
        tr("Resume name").into_owned(),
        name,
        move |library, name, window, cx| save_name(library, &id, name, window, cx),
        window,
        cx,
    );
}

fn save_name(
    library: &mut Library,
    id: &NodeId,
    name: &str,
    window: &mut Window,
    cx: &mut Context<Library>,
) {
    match cx.global::<AppData>().workspace().rename(id, name) {
        Ok(()) => library.reload(cx),
        Err(error) => show_failure(&error.message(), window, cx),
    }
}

fn discard(
    owner: &FocusHandle,
    id: &NodeId,
    name: &str,
    window: &mut Window,
    cx: &mut Context<Library>,
) {
    let title = trf("Discard \"{name}\"?", &[("name", &name)]);
    dialogs::confirm(
        owner,
        title,
        tr("The import is thrown away. The original file is not touched.").into_owned(),
        tr("Discard").into_owned(),
        {
            let id = id.clone();
            move |library: &mut Library, window, cx| match cx
                .global::<AppData>()
                .workspace()
                .discard_import(&id)
            {
                Ok(()) => library.reload(cx),
                Err(error) => show_failure(&error.message(), window, cx),
            }
        },
        window,
        cx,
    );
}

fn trash(
    owner: &FocusHandle,
    id: &NodeId,
    item: &LibraryItem,
    window: &mut Window,
    cx: &mut Context<Library>,
) {
    let versions = match item {
        LibraryItem::Resume(resume) => resume.versions.len(),
        _ => 0,
    };
    let message = dialogs::trash_message(versions);
    dialogs::confirm(
        owner,
        trf("Delete \"{name}\"?", &[("name", &item.name())]),
        message,
        tr("Move to Trash").into_owned(),
        {
            let (id, name) = (id.clone(), item.name());
            move |library: &mut Library, window, cx| match cx
                .global::<AppData>()
                .workspace()
                .move_to_trash(&id)
            {
                Ok(()) => {
                    library.reload(cx);
                    tell_trashed(id.clone(), &name, window, cx);
                }
                Err(error) => show_failure(&error.message(), window, cx),
            }
        },
        window,
        cx,
    );
}

/// Says that the resume `id` called `name` went to the Trash, with an Undo that puts it back.
pub fn tell_trashed(id: NodeId, name: &str, window: &mut Window, cx: &mut App) {
    let text = trf("\"{name}\" moved to the Trash", &[("name", &name)]);
    let topic = Topic::Resume(id.clone());
    let undo = ToastAction::new(tr("Undo"), move |window, cx| put_back_now(&id, window, cx));
    toast(&topic, Notification::success(text), Some(undo), window, cx);
}

/// Puts the resume `id` back from the Trash into the library.
fn put_back_now(id: &NodeId, window: &mut Window, cx: &mut App) {
    match cx.global::<AppData>().workspace().restore_from_trash(id) {
        Ok(_) => MainWindow::reload_library(cx),
        Err(error) => show_failure(&error.message(), window, cx),
    }
}

/// Puts the deleted resume of `listing` back into the library.
pub fn put_back(
    library: &mut Library,
    listing: &TrashListing,
    window: &mut Window,
    cx: &mut Context<Library>,
) {
    match cx
        .global::<AppData>()
        .workspace()
        .restore_from_trash(&listing.id)
    {
        Ok(_) => {
            library.reload(cx);
            let text = trf(
                "\"{name}\" is back in the library",
                &[("name", &listing.name)],
            );
            toast(
                &Topic::Resume(listing.id.clone()),
                Notification::success(text),
                None,
                window,
                cx,
            );
        }
        Err(error) => show_failure(&error.message(), window, cx),
    }
}

/// Asks before deleting the resume of `listing` for good.
pub fn delete_now(
    library: &mut Library,
    listing: &TrashListing,
    window: &mut Window,
    cx: &mut Context<Library>,
) {
    if refused_while_held(window, cx) {
        return;
    }
    let id = listing.id.clone();
    dialogs::confirm(
        &library.focus.clone(),
        trf("Delete \"{name}\" for good?", &[("name", &listing.name)]),
        tr("The resume and its version history are deleted. This cannot be undone.").into_owned(),
        tr("Delete").into_owned(),
        move |library: &mut Library, window, cx| match cx
            .global::<AppData>()
            .workspace()
            .delete_from_trash(&id)
        {
            Ok(()) => library.reload(cx),
            Err(error) => show_failure(&error.message(), window, cx),
        },
        window,
        cx,
    );
}

/// Writes a file away from the window's thread, then says where it went.
fn write_file(
    window: &mut Window,
    cx: &mut Context<Library>,
    write: impl FnOnce() -> Result<PathBuf, SessionError> + Send + 'static,
) {
    let writing = cx.background_spawn(async move { write() });
    cx.spawn_in(window, async move |library, cx| {
        let written = writing.await;
        library
            .update_in(cx, |_, window, cx| match written {
                Ok(file) => show_downloaded(file, window, cx),
                Err(error) => show_failure(&error.message(), window, cx),
            })
            .ok();
    })
    .detach();
}

fn show_file(item: &LibraryItem, cx: &mut Context<Library>) {
    if let Some(file) = item.file() {
        let path = cx.global::<AppData>().workspace().root().join(file);
        cx.reveal_path(&path);
    }
}
