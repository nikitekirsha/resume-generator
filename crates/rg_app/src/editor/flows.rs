//! What the editor's menus do beyond one intent: exporting, asking before deleting, the
//! resume's own menu and the theme files.

use std::path::Path;

use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::dialog::{DialogClose, DialogFooter};
use gpui_kit::component::notification::Notification;
use gpui_kit::{
    Context, FocusHandle, ParentElement as _, PathPromptOptions, WeakEntity, Window, px,
};
use rg_i18n::{tr, trf};
use rg_model::NodeId;
use rg_session::{Intent, SessionError};

use super::{Editor, EditorEvent};
use crate::commands::Undo;
use crate::data::AppData;
use crate::dialogs;
use crate::notices::{ToastAction, Topic, show_downloaded, show_failure, toast};

/// The width of the dialog that explains why the only version stays.
const ONLY_VERSION_WIDTH: f32 = 440.;

/// Writes the PDF of the open version into the PDF folder and says where it went. Errors that
/// block the PDF stay on screen until the next export.
pub fn export_pdf(editor: &mut Editor, window: &mut Window, cx: &mut Context<Editor>) {
    let workspace = cx.global::<AppData>().workspace().clone();
    let exported = workspace.export_open_pdf(&mut editor.session());
    match exported {
        Ok(path) => {
            editor.export_blocked = None;
            show_downloaded(path, window, cx);
        }
        Err(SessionError::NotReady(problems)) => editor.export_blocked = Some(problems),
        Err(error) => show_failure(&error.message(), window, cx),
    }
    cx.notify();
}

/// Writes the ZIP of every version into the PDF folder and says where it went. Errors that
/// block a PDF stay on screen until the next export.
pub fn export_all_versions(editor: &mut Editor, window: &mut Window, cx: &mut Context<Editor>) {
    let workspace = cx.global::<AppData>().workspace().clone();
    let exported = workspace.export_open_zip(&mut editor.session());
    match exported {
        Ok(path) => {
            editor.export_blocked = None;
            show_downloaded(path, window, cx);
        }
        Err(SessionError::NotReady(problems)) => editor.export_blocked = Some(problems),
        Err(error) => show_failure(&error.message(), window, cx),
    }
    cx.notify();
}

/// Asks before deleting the section `id` from every version.
pub fn delete_section(
    editor: &mut Editor,
    id: &NodeId,
    name: &str,
    window: &mut Window,
    cx: &mut Context<Editor>,
) {
    let id = id.clone();
    dialogs::confirm(
        &editor.focus,
        tr("Delete this section?").into_owned(),
        trf(
            "\"{name}\" disappears from every version. You can undo this with {keys}.",
            &[
                ("name", &name),
                ("keys", &crate::keymap::keys_text("undo", cx)),
            ],
        ),
        tr("Delete").into_owned(),
        move |editor: &mut Editor, window, cx| {
            editor.apply(Intent::Remove { node: id.clone() }, window, cx);
        },
        window,
        cx,
    );
}

/// Asks before deleting the version `id`; the only version stays, and the dialog says why.
pub fn delete_version(
    editor: &mut Editor,
    id: &NodeId,
    name: &str,
    window: &mut Window,
    cx: &mut Context<Editor>,
) {
    if editor.outline.versions.len() < 2 {
        the_only_version(&editor.focus, window, cx);
        return;
    }
    let version = id.clone();
    dialogs::confirm(
        &editor.focus,
        trf("Delete \"{name}\"?", &[("name", &name)]),
        trf(
            "The version goes away; the texts and the other versions stay. You can undo this with {keys}.",
            &[("keys", &crate::keymap::keys_text("undo", cx))],
        ),
        tr("Delete").into_owned(),
        move |editor: &mut Editor, window, cx| {
            let version = version.clone();
            editor.apply(Intent::RemoveVersion { version }, window, cx);
        },
        window,
        cx,
    );
}

/// "This is the only version": a resume keeps at least one.
fn the_only_version(owner: &FocusHandle, window: &mut Window, cx: &mut Context<Editor>) {
    dialogs::open(owner, window, cx, |dialog, _, cx| {
        dialog
            .title(tr("This is the only version"))
            .w(px(ONLY_VERSION_WIDTH))
            .child(rg_ui::dialog_body(
                Some(
                    tr("A resume keeps at least one version. Create another one first, then delete this one.")
                        .into(),
                ),
                cx,
            ))
            .footer(
                DialogFooter::new().child(
                    crate::dialogs::compact(DialogClose::new().trigger(|button| button.primary().label(tr("OK")))),
                ),
            )
    });
}

/// Asks for the resume's new name.
pub fn rename_resume(editor: &mut Editor, window: &mut Window, cx: &mut Context<Editor>) {
    let current = editor.outline.resume_name.clone();
    dialogs::ask_name(
        &editor.focus,
        tr("Rename resume").into_owned(),
        tr("Resume name").into_owned(),
        &current,
        |editor: &mut Editor, name, window, cx| {
            let name = name.to_owned();
            editor.apply(Intent::RenameResume { name }, window, cx);
        },
        window,
        cx,
    );
}

/// Saves, copies the resume and opens the copy.
pub fn duplicate_resume(editor: &mut Editor, window: &mut Window, cx: &mut Context<Editor>) {
    editor.save_before_closing();
    match cx.global::<AppData>().workspace().duplicate(&editor.id) {
        Ok(copy) => cx.emit(EditorEvent::Open(copy)),
        Err(error) => show_failure(&error.message(), window, cx),
    }
}

/// Saves and opens a new blank resume in the system's language.
pub fn new_resume(editor: &mut Editor, window: &mut Window, cx: &mut Context<Editor>) {
    editor.save_before_closing();
    let data = cx.global::<AppData>();
    let created = data
        .resume_language()
        .and_then(|language| data.workspace().create_blank("", &language));
    match created {
        Ok(id) => cx.emit(EditorEvent::Open(id)),
        Err(error) => show_failure(&error.message(), window, cx),
    }
}

/// Asks before moving the resume to the trash, then goes back to the library.
pub fn trash_resume(editor: &mut Editor, window: &mut Window, cx: &mut Context<Editor>) {
    let versions = editor.outline.versions.len();
    dialogs::confirm(
        &editor.focus,
        trf(
            "Delete \"{name}\"?",
            &[("name", &editor.outline.resume_name)],
        ),
        dialogs::trash_message(versions),
        tr("Move to Trash").into_owned(),
        |editor: &mut Editor, window, cx| {
            editor.save_before_closing();
            match cx.global::<AppData>().workspace().move_to_trash(&editor.id) {
                Ok(()) => {
                    cx.emit(EditorEvent::Back);
                    let name = editor.outline.resume_name.clone();
                    crate::library::tell_trashed(editor.id.clone(), &name, window, cx);
                }
                Err(error) => show_failure(&error.message(), window, cx),
            }
        },
        window,
        cx,
    );
}

/// Asks where to save the open version's theme and writes it there, named after the file.
pub fn save_theme(editor: &mut Editor, window: &mut Window, cx: &mut Context<Editor>) {
    let folder = cx.global::<AppData>().workspace().exports_folder();
    let suggested = format!("{}.json", editor.session().theme_name());
    let chosen = cx.prompt_for_new_path(&folder, Some(&suggested));
    cx.spawn_in(window, async move |editor, cx| {
        let Ok(Ok(Some(path))) = chosen.await else {
            return;
        };
        editor
            .update_in(cx, |editor, window, cx| {
                let name = theme_name_of(&path);
                match editor.session().save_theme_file(&path, &name) {
                    Ok(()) => {
                        toast(
                            &Topic::Theme,
                            Notification::success(tr("Theme saved")),
                            None,
                            window,
                            cx,
                        );
                    }
                    Err(error) => show_failure(&error.message(), window, cx),
                }
            })
            .ok();
    })
    .detach();
}

/// Asks for a theme file and makes it the open version's theme.
pub fn import_theme(_: &mut Editor, window: &mut Window, cx: &mut Context<Editor>) {
    let chosen = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: None,
    });
    cx.spawn_in(window, async move |editor, cx| {
        let Ok(Ok(Some(paths))) = chosen.await else {
            return;
        };
        let Some(path) = paths.into_iter().next() else {
            return;
        };
        editor
            .update_in(cx, |editor, window, cx| {
                let imported = editor.session().import_theme_file(&path);
                editor.after(imported, window, cx);
            })
            .ok();
    })
    .detach();
}

/// The theme's name a file gives it: its name without the extension.
fn theme_name_of(path: &Path) -> String {
    path.file_stem()
        .map_or_default(|stem| stem.to_string_lossy().into_owned())
}

/// The Undo of a toast, which takes back the step the toast tells about while the editor is
/// still open.
pub fn undo_action(editor: WeakEntity<Editor>) -> ToastAction {
    ToastAction::new(tr("Undo"), move |window, cx| {
        let _ = editor.update(cx, |editor, cx| editor.undo(&Undo, window, cx));
    })
}
