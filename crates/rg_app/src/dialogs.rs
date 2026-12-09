//! Dialogs every screen asks with: confirming a step and asking for a name.

use std::rc::Rc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::form::{field, v_form};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::{App, AppContext as _, Context, Entity, ParentElement as _, Window, px};
use rg_i18n::{tr, trn};

/// The width of a dialog that asks for a value.
const FORM_DIALOG_WIDTH: f32 = 440.;

/// Asks before a destructive step; `then` runs on the entity that asked when the person
/// confirms.
pub fn confirm<T: 'static>(
    title: String,
    message: String,
    confirm_label: String,
    then: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
    window: &mut Window,
    cx: &mut Context<T>,
) {
    ask(
        title,
        message,
        confirm_label,
        ButtonVariant::Danger,
        then,
        window,
        cx,
    );
}

/// Asks before a step that changes much but can be taken back, such as going back to an
/// earlier state; `then` runs on the entity that asked when the person confirms.
pub fn ask_first<T: 'static>(
    title: String,
    message: String,
    confirm_label: String,
    then: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
    window: &mut Window,
    cx: &mut Context<T>,
) {
    ask(
        title,
        message,
        confirm_label,
        ButtonVariant::Primary,
        then,
        window,
        cx,
    );
}

/// Asks with a confirm button of `variant`.
fn ask<T: 'static>(
    title: String,
    message: String,
    confirm_label: String,
    variant: ButtonVariant,
    then: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
    window: &mut Window,
    cx: &mut Context<T>,
) {
    let entity: Entity<T> = cx.entity();
    let then = Rc::new(then);
    window.open_alert_dialog(cx, move |alert, _, _| {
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
/// entity that asked with the trimmed name when it is not empty.
pub fn ask_name<T: 'static>(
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
    cx.subscribe_in(&input, window, move |entity, input, event, window, cx| {
        if matches!(event, InputEvent::PressEnter { .. })
            && let Some(name) = new_name(input, cx)
        {
            save(entity, &name, window, cx);
            window.close_dialog(cx);
        }
    })
    .detach();
    input.update(cx, |input, cx| input.focus(window, cx));
    window.open_dialog(cx, move |dialog, _, cx| {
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
