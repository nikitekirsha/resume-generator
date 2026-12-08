//! What the library does with a card, and the ways to start a resume: open, rename, copy,
//! export, archive, discard, trash; import a file and a new blank resume.

use std::path::PathBuf;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::form::{field, v_form};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::{
    AppContext as _, Context, Entity, ParentElement as _, PathPromptOptions, Window, px,
};
use rg_i18n::{tr, trf, trn};
use rg_model::NodeId;
use rg_session::{CardAction, LibraryItem, PendingItem, SessionError, review_summary};

use super::{Library, LibraryEvent};
use crate::data::AppData;
use crate::notices::{show_downloaded, show_failure};

/// The width of a dialog that asks for a value.
const FORM_DIALOG_WIDTH: f32 = 440.;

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
            rename(&id, &item.name(), window, cx);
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
            discard(&id, &item.name(), window, cx);
            Ok(())
        }
        CardAction::MoveToTrash => {
            trash(&id, item, window, cx);
            Ok(())
        }
        CardAction::ShowFile => Ok(()),
    };
    if let Err(error) = done {
        show_failure(&error.to_string(), window, cx);
    }
}

/// Says why a card cannot be opened: its file is damaged.
pub fn explain_unopenable(item: &LibraryItem, window: &mut Window, cx: &mut Context<Library>) {
    let message = match item {
        LibraryItem::Pending(PendingItem::Damaged { reason, .. }) => trf(
            "This import can't be reviewed: {problem}. Discard it from its menu.",
            &[("problem", reason)],
        ),
        _ => tr("This resume can't be opened. Its file is damaged, so the editor can't show it.")
            .into_owned(),
    };
    show_failure(&message, window, cx);
}

/// A new blank resume in the system's language, opened in the editor.
pub fn new_resume(library: &mut Library, window: &mut Window, cx: &mut Context<Library>) {
    let data = cx.global::<AppData>();
    let created = data
        .resume_language()
        .and_then(|language| data.workspace().create_blank("", &language));
    match created {
        Ok(id) => {
            library.reload(cx);
            library.select(id.as_str(), cx);
            cx.emit(LibraryEvent::Open(id));
        }
        Err(error) => show_failure(&error.to_string(), window, cx),
    }
}

/// Asks for a file and reads it into an import waiting for review, which gets its own card.
pub fn import(_: &mut Library, window: &mut Window, cx: &mut Context<Library>) {
    let chosen = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: None,
    });
    let workspace = cx.global::<AppData>().workspace().clone();
    cx.spawn_in(window, async move |library, cx| {
        let Ok(Ok(Some(paths))) = chosen.await else {
            return;
        };
        let Some(path) = paths.into_iter().next() else {
            return;
        };
        let read = cx
            .background_spawn(async move { workspace.read_import_file(&path, &mut |_| {}) })
            .await;
        library
            .update_in(cx, |library, window, cx| match read {
                Ok(pending) => {
                    library.show(rg_session::LibraryFilter::All, cx);
                    library.select(pending.id.as_str(), cx);
                }
                Err(error) => show_failure(&error.to_string(), window, cx),
            })
            .ok();
    })
    .detach();
}

/// The review of an import: what was found, then the resume made from it with the importer's
/// suggestions for what it was unsure about.
fn review(item: &LibraryItem, window: &mut Window, cx: &mut Context<Library>) {
    let LibraryItem::Pending(PendingItem::Ready(listing)) = item else {
        explain_unopenable(item, window, cx);
        return;
    };
    let (id, name) = (listing.id.clone(), listing.name.clone());
    let summary = review_summary(listing.sections, listing.to_check);
    let library = cx.entity();
    window.open_alert_dialog(cx, move |alert, _, _| {
        let (id, library) = (id.clone(), library.clone());
        alert
            .confirm()
            .title(name.clone())
            .description(summary.clone())
            .ok_text(tr("Create resume"))
            .cancel_text(tr("Cancel"))
            .on_ok(move |_, window, cx| {
                library.update(cx, |library, cx| {
                    match cx.global::<AppData>().workspace().create_from_import(&id) {
                        Ok(resume) => {
                            cx.emit(LibraryEvent::Open(resume));
                            library.reload(cx);
                        }
                        Err(error) => show_failure(&error.to_string(), window, cx),
                    }
                });
                true
            })
    });
}

fn rename(id: &NodeId, name: &str, window: &mut Window, cx: &mut Context<Library>) {
    let input = cx.new(|cx| InputState::new(window, cx).default_value(name.to_owned()));
    let new_name = |input: &Entity<InputState>, cx: &gpui_kit::App| {
        let name = input.read(cx).value().trim().to_owned();
        (!name.is_empty()).then_some(name)
    };
    let save = {
        let (id, input, library) = (id.clone(), input.clone(), cx.entity());
        move |window: &mut Window, cx: &mut gpui_kit::App| {
            let Some(name) = new_name(&input, cx) else {
                return false;
            };
            library.update(cx, |library, cx| save_name(library, &id, &name, window, cx));
            true
        }
    };
    let id = id.clone();
    cx.subscribe_in(&input, window, move |library, input, event, window, cx| {
        if matches!(event, InputEvent::PressEnter { .. })
            && let Some(name) = new_name(input, cx)
        {
            save_name(library, &id, &name, window, cx);
            window.close_dialog(cx);
        }
    })
    .detach();
    input.update(cx, |input, cx| input.focus(window, cx));
    window.open_dialog(cx, move |dialog, _, cx| {
        let save = save.clone();
        dialog
            .title(tr("Rename resume"))
            .w(px(FORM_DIALOG_WIDTH))
            .child(
                rg_ui::dialog_body(None, cx).child(
                    v_form().child(
                        field()
                            .label(tr("Resume name").into_owned())
                            .child(Input::new(&input)),
                    ),
                ),
            )
            .on_ok(move |_, window, cx| save(window, cx))
            .footer(
                DialogFooter::new()
                    .child(
                        DialogClose::new().trigger(|button| button.outline().label(tr("Cancel"))),
                    )
                    .child(
                        DialogAction::new()
                            .child(Button::new("rename-save").primary().label(tr("Save"))),
                    ),
            )
    });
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
        Err(error) => show_failure(&error.to_string(), window, cx),
    }
}

fn discard(id: &NodeId, name: &str, window: &mut Window, cx: &mut Context<Library>) {
    let title = trf("Discard \"{name}\"?", &[("name", &name)]);
    confirm(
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
                Err(error) => show_failure(&error.to_string(), window, cx),
            }
        },
        window,
        cx,
    );
}

fn trash(id: &NodeId, item: &LibraryItem, window: &mut Window, cx: &mut Context<Library>) {
    let versions = match item {
        LibraryItem::Resume(resume) => resume.versions.len(),
        _ => 0,
    };
    let message = if versions == 0 {
        tr("The resume is moved to the Trash and can be put back from the Trash for 30 days.")
            .into_owned()
    } else {
        trn(
            versions as u64,
            "The resume and its {count} version is moved to the Trash and can be put back from the Trash for 30 days.",
            "The resume and its {count} versions are moved to the Trash and can be put back from the Trash for 30 days.",
            &[],
        )
    };
    confirm(
        trf("Delete \"{name}\"?", &[("name", &item.name())]),
        message,
        tr("Move to Trash").into_owned(),
        {
            let id = id.clone();
            move |library: &mut Library, window, cx| match cx
                .global::<AppData>()
                .workspace()
                .move_to_trash(&id)
            {
                Ok(()) => library.reload(cx),
                Err(error) => show_failure(&error.to_string(), window, cx),
            }
        },
        window,
        cx,
    );
}

/// Asks before a destructive step; `then` runs when the person confirms.
fn confirm(
    title: String,
    message: String,
    confirm_label: String,
    then: impl Fn(&mut Library, &mut Window, &mut Context<Library>) + 'static,
    window: &mut Window,
    cx: &mut Context<Library>,
) {
    let library: Entity<Library> = cx.entity();
    let then = std::rc::Rc::new(then);
    window.open_alert_dialog(cx, move |alert, _, _| {
        let (library, then) = (library.clone(), then.clone());
        alert
            .confirm()
            .title(title.clone())
            .description(message.clone())
            .ok_text(confirm_label.clone())
            .ok_variant(ButtonVariant::Danger)
            .cancel_text(tr("Cancel"))
            .on_ok(move |_, window, cx| {
                library.update(cx, |library, cx| then(library, window, cx));
                true
            })
    });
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
                Err(error) => show_failure(&error.to_string(), window, cx),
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
