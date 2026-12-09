//! "Changed in another window": the question which copy of the resume stays, asked from the
//! status bar and before the resume closes or the application quits.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::DialogFooter;
use gpui_kit::{App, Context, Entity, ParentElement as _, Window, px};
use jiff::tz::TimeZone;
use rg_i18n::tr;
use rg_session::SaveStatus;

use super::Editor;
use crate::dialogs;
use crate::notices::show_failure;

const DIALOG_WIDTH: f32 = 480.;

/// What runs once the person chose the copy that stays.
pub type AfterChoice = Box<dyn FnOnce(&mut Window, &mut App)>;

impl Editor {
    /// Whether the file holds another copy and the person has not chosen which one stays.
    pub fn in_conflict(&self) -> bool {
        matches!(self.save_status, SaveStatus::ChangedElsewhere { .. })
    }

    /// Keeps this window's copy (`keep_mine`) or takes the file's, then saving goes on.
    /// Returns whether the choice took.
    fn settle_conflict(
        &mut self,
        keep_mine: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let settled = if keep_mine {
            self.session().resolve_keep_mine()
        } else {
            self.session().resolve_take_disk()
        };
        match settled {
            Ok(_) => {
                self.refresh(window, cx);
                true
            }
            Err(error) => {
                let status = self.session().save_status();
                self.save_status = status;
                cx.notify();
                show_failure(&error.message(), window, cx);
                false
            }
        }
    }
}

/// Asks which copy of the resume open in `editor` stays; `then` runs after a choice that took,
/// not after Cancel.
pub fn ask_which_copy(
    editor: &Entity<Editor>,
    then: Option<AfterChoice>,
    window: &mut Window,
    cx: &mut App,
) {
    let shown = editor.read(cx);
    let SaveStatus::ChangedElsewhere { disk } = &shown.save_status else {
        if let Some(then) = then {
            then(window, cx);
        }
        return;
    };
    let now = shown.session().now();
    let message = format!(
        "{} {}",
        disk.explain(now, &TimeZone::system()),
        tr("The copy you don't keep stays in the version history.")
    );
    let title = tr("Changed in another window");
    let owner = shown.focus.clone();
    let (editor, then) = (editor.clone(), Rc::new(RefCell::new(then)));
    dialogs::open(&owner, window, cx, move |dialog, _, cx| {
        let choose = |keep_mine: bool| {
            let (editor, then) = (editor.clone(), then.clone());
            move |_: &gpui_kit::ClickEvent, window: &mut Window, cx: &mut App| {
                window.close_dialog(cx);
                let settled = editor.update(cx, |editor, cx| {
                    editor.settle_conflict(keep_mine, window, cx)
                });
                if let Some(then) = then.borrow_mut().take().filter(|_| settled) {
                    then(window, cx);
                }
            }
        };
        dialog
            .title(title.clone())
            .w(px(DIALOG_WIDTH))
            .child(rg_ui::dialog_body(Some(message.clone().into()), cx))
            .footer(
                DialogFooter::new()
                    .child(
                        Button::new("conflict-cancel")
                            .outline()
                            .label(tr("Cancel"))
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("take-other-copy")
                            .outline()
                            .label(tr("Take the other copy"))
                            .on_click(choose(false)),
                    )
                    .child(
                        Button::new("keep-this-copy")
                            .primary()
                            .label(tr("Keep this one"))
                            .on_click(choose(true)),
                    ),
            )
    });
}
