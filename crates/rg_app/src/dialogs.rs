//! Dialogs every screen asks with: confirming a step and asking for a name. Every dialog a
//! screen opens gives the keyboard back to that screen when it closes.

use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::dialog::{AlertDialog, Dialog};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::form::{field, v_form};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::{
    App, AppContext as _, Context, Entity, FocusHandle, ParentElement as _, Styled as _, Window, px,
};
use rg_i18n::{tr, trf, trn};

use crate::notices::show_file_label;

/// The width of a dialog that asks for a value.
const FORM_DIALOG_WIDTH: f32 = 440.;

/// Opens a dialog that gives the keyboard back to `owner` when it closes, whatever had the
/// keyboard as it opened: a menu that closes behind it, or a field it takes the place of. A
/// dialog opened over another gives it back to that one.
pub fn open(
    owner: &FocusHandle,
    window: &mut Window,
    cx: &mut App,
    build: impl Fn(Dialog, &mut Window, &mut App) -> Dialog + 'static,
) {
    return_keyboard_to(owner, window, cx);
    window.open_dialog(cx, build);
}

/// Opens an alert that gives the keyboard back to `owner` when it closes, as [`open`] does.
pub fn open_alert(
    owner: &FocusHandle,
    window: &mut Window,
    cx: &mut App,
    build: impl Fn(AlertDialog, &mut Window, &mut App) -> AlertDialog + 'static,
) {
    return_keyboard_to(owner, window, cx);
    window.open_alert_dialog(cx, build);
}

/// Over the screen, the keyboard moves to `owner` before a dialog opens, since a dialog gives
/// it back to what had it as it opened; over another dialog it stays in that dialog.
fn return_keyboard_to(owner: &FocusHandle, window: &mut Window, cx: &mut App) {
    if !window.has_active_dialog(cx) {
        owner.focus(window, cx);
    }
}

/// Tells that the settings file could not be read, so the settings started over, and where the
/// damaged file was put aside.
pub fn tell_settings_reset(owner: &FocusHandle, copy: PathBuf, window: &mut Window, cx: &mut App) {
    let message = trf(
        "The settings file could not be read, so Resume Generator started with the default settings. The damaged file was kept as {path}. If your resumes were in another folder, choose it again in Settings → Storage.",
        &[("path", &copy.display())],
    );
    open(owner, window, cx, move |dialog, _, cx| {
        let copy = copy.clone();
        dialog
            .title(tr("Your settings were reset"))
            .w(px(FORM_DIALOG_WIDTH))
            .child(rg_ui::dialog_body(Some(message.clone().into()), cx))
            .footer(
                DialogFooter::new()
                    .child(
                        Button::new("show-damaged-settings")
                            .outline()
                            .label(show_file_label())
                            .on_click(move |_, _, cx| cx.reveal_path(&copy)),
                    )
                    .child(crate::dialogs::compact(
                        DialogClose::new().trigger(|button| button.primary().label(tr("OK"))),
                    )),
            )
    });
}

/// Asks before a destructive step; `then` runs on the entity that asked when the person
/// confirms. The keyboard goes back to `owner` after.
pub fn confirm<T: 'static>(
    owner: &FocusHandle,
    title: String,
    message: String,
    confirm_label: String,
    then: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
    window: &mut Window,
    cx: &mut Context<T>,
) {
    let question = Question {
        title,
        message,
        confirm_label,
        variant: ButtonVariant::Danger,
    };
    ask(owner, question, then, window, cx);
}

/// Asks before a step that changes much but can be taken back, such as going back to an
/// earlier state; `then` runs on the entity that asked when the person confirms. The keyboard
/// goes back to `owner` after.
pub fn ask_first<T: 'static>(
    owner: &FocusHandle,
    title: String,
    message: String,
    confirm_label: String,
    then: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
    window: &mut Window,
    cx: &mut Context<T>,
) {
    let question = Question {
        title,
        message,
        confirm_label,
        variant: ButtonVariant::Primary,
    };
    ask(owner, question, then, window, cx);
}

/// What a confirmation asks: its title, its message, and the label and look of its button.
struct Question {
    title: String,
    message: String,
    confirm_label: String,
    variant: ButtonVariant,
}

/// Asks `question`; `then` runs on the entity that asked when the person confirms.
fn ask<T: 'static>(
    owner: &FocusHandle,
    question: Question,
    then: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
    window: &mut Window,
    cx: &mut Context<T>,
) {
    let Question {
        title,
        message,
        confirm_label,
        variant,
    } = question;
    let entity: Entity<T> = cx.entity();
    let then = Rc::new(then);
    open_alert(owner, window, cx, move |alert, _, _| {
        let (entity, then) = (entity.clone(), then.clone());
        alert
            .confirm()
            .title(title.clone())
            .description(message.clone())
            .ok_text(confirm_label.clone())
            .ok_variant(variant)
            .cancel_text(tr("Cancel"))
            .on_ok(move |_, window, cx| {
                entity.update(cx, |entity, cx| then(entity, window, cx));
                true
            })
    });
}

/// Asks for a new name in a dialog titled `title`, with `current` filled in; `save` runs on the
/// entity that asked with the trimmed name when it is not empty. The keyboard goes back to
/// `owner` after.
pub fn ask_name<T: 'static>(
    owner: &FocusHandle,
    title: String,
    label: String,
    current: &str,
    save: impl Fn(&mut T, &str, &mut Window, &mut Context<T>) + 'static,
    window: &mut Window,
    cx: &mut Context<T>,
) {
    let input = cx.new(|cx| InputState::new(window, cx).default_value(current.to_owned()));
    let new_name = |input: &Entity<InputState>, cx: &App| {
        let name = input.read(cx).value().trim().to_owned();
        (!name.is_empty()).then_some(name)
    };
    let save = Rc::new(save);
    let on_ok = {
        let (input, entity, save) = (input.clone(), cx.entity(), save.clone());
        move |window: &mut Window, cx: &mut App| {
            let Some(name) = new_name(&input, cx) else {
                return false;
            };
            entity.update(cx, |entity, cx| save(entity, &name, window, cx));
            true
        }
    };
    let name_input = input.clone();
    open(owner, window, cx, move |dialog, _, cx| {
        let on_ok = on_ok.clone();
        dialog
            .title(title.clone())
            .w(px(FORM_DIALOG_WIDTH))
            .child(
                rg_ui::dialog_body(None, cx)
                    .child(v_form().child(field().label(label.clone()).child(Input::new(&input)))),
            )
            .on_ok(move |_, window, cx| on_ok(window, cx))
            .footer(
                DialogFooter::new()
                    .child(crate::dialogs::compact(
                        DialogClose::new().trigger(|button| button.outline().label(tr("Cancel"))),
                    ))
                    .child(crate::dialogs::compact(
                        DialogAction::new()
                            .child(Button::new("rename-save").primary().label(tr("Save"))),
                    )),
            )
    });
    // Focused once the dialog is open, so that closing it gives the keyboard back to what had
    // it before.
    name_input.update(cx, |input, cx| input.focus(window, cx));
}

/// What moving a resume with `versions` versions to the trash does, for its confirmation.
pub fn trash_message(versions: usize) -> String {
    if versions == 0 {
        return tr(
            "The resume is moved to the Trash and can be put back from the Trash for 30 days.",
        )
        .into_owned();
    }
    trn(
        versions as u64,
        "The resume and its {count} version is moved to the Trash and can be put back from the Trash for 30 days.",
        "The resume and its {count} versions are moved to the Trash and can be put back from the Trash for 30 days.",
        &[],
    )
}

/// A footer button of a dialog at its own width: the kit's close and action buttons fill the
/// footer otherwise.
pub fn compact(button: impl gpui_kit::IntoElement) -> gpui_kit::Div {
    gpui_kit::div().flex_none().child(button)
}
