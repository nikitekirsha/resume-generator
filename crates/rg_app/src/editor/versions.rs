//! Versions of the resume beyond one intent: the New version dialog, the settings of a version
//! and fitting a version to its job.

use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::form::{field, v_form};
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::select::{Select, SelectState};
use gpui_kit::component::{Disableable as _, IndexPath, WindowExt as _, h_flex};
use gpui_kit::{
    App, AppContext as _, Context, Entity, ParentElement as _, Styled as _, Window, px,
};
use rg_i18n::{tr, trf};
use rg_model::NodeId;
use rg_session::{Intent, VersionStart};

use super::inspector::{Choice, InspectorTab};
use super::{Editor, flows};
use crate::commands;

/// The width of the version dialogs.
const DIALOG_WIDTH: f32 = 440.;
/// The rows of the job post in the New version dialog.
const JOB_POST_ROWS: usize = 4;

/// What a new version starts from, as the select offers it.
type Starts = Vec<Choice<VersionStart>>;

/// The fields of the New version dialog.
struct NewVersionForm {
    name: Entity<InputState>,
    start: Entity<SelectState<Starts>>,
    job_post: Entity<TextareaState>,
}

impl NewVersionForm {
    /// The version the form asks for, or `None` while it has no name.
    fn request(&self, cx: &App) -> Option<Intent> {
        let name = self.name.read(cx).value().trim().to_owned();
        if name.is_empty() {
            return None;
        }
        let start = self
            .start
            .read(cx)
            .selected_value()
            .cloned()
            .unwrap_or(VersionStart::Everything);
        let job = self.job_post.read(cx).value().trim().to_owned();
        Some(Intent::CreateVersion {
            name,
            start,
            job_text: (!job.is_empty()).then_some(job),
        })
    }
}

impl Editor {
    /// What a new version can start from: like the open version, like each other one,
    /// everything, nothing.
    fn version_starts(&self) -> Starts {
        let mut versions: Vec<_> = self.outline.versions.iter().collect();
        versions.sort_by_key(|version| !version.open);
        let mut starts: Starts = versions
            .into_iter()
            .map(|version| {
                Choice::new(
                    VersionStart::Like(version.id.clone()),
                    trf("Like \"{name}\"", &[("name", &version.name)]),
                )
            })
            .collect();
        starts.push(Choice::new(VersionStart::Everything, tr("Everything")));
        starts.push(Choice::new(VersionStart::Blank, tr("A blank page")));
        starts
    }

    /// Asks for the new version's name, what it starts from and its job post, then creates
    /// and opens it and shows what it includes.
    pub(super) fn new_version_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let starts = self.version_starts();
        let form = Rc::new(NewVersionForm {
            name: cx.new(|cx| {
                InputState::new(window, cx).placeholder(tr("For example, Platform · Stripe"))
            }),
            start: cx.new(|cx| SelectState::new(starts, Some(IndexPath::new(0)), window, cx)),
            job_post: cx.new(|cx| {
                TextareaState::new(window, cx)
                    .rows(JOB_POST_ROWS)
                    .placeholder(tr(
                        "Paste the job post to see which keywords your resume lacks. It stays on this Mac.",
                    ))
            }),
        });
        let create = {
            let (form, editor) = (form.clone(), cx.entity());
            Rc::new(move |window: &mut Window, cx: &mut App| {
                let Some(intent) = form.request(cx) else {
                    return false;
                };
                editor.update(cx, |editor, cx| {
                    editor.apply(intent, window, cx);
                    editor.show_tab(InspectorTab::Content, cx);
                });
                true
            })
        };
        cx.subscribe_in(&form.name, window, {
            let create = create.clone();
            move |_, _, event, window, cx| {
                if !matches!(event, InputEvent::PressEnter { .. }) {
                    return;
                }
                // The step updates the editor, which is busy delivering this event.
                let create = create.clone();
                window.defer(cx, move |window, cx| {
                    if create(window, cx) {
                        window.close_dialog(cx);
                    }
                });
            }
        })
        .detach();
        form.name.update(cx, |name, cx| name.focus(window, cx));
        window.open_dialog(cx, move |dialog, _, cx| {
            let create = create.clone();
            let can_create = !form.name.read(cx).value().trim().is_empty();
            let start = match form.start.read(cx).selected_value() {
                Some(VersionStart::Everything) => tr("All entries ticked, untick what you don't need"),
                Some(VersionStart::Blank) => tr("Nothing ticked, you pick"),
                _ => tr("The same entries and look"),
            };
            dialog
                .title(tr("New version"))
                .w(px(DIALOG_WIDTH))
                .child(
                    rg_ui::dialog_body(
                        Some(tr("The same texts with a different set of entries and look. Nothing to retype.").into()),
                        cx,
                    )
                    .child(
                        v_form()
                            .child(
                                field()
                                    .label(tr("Version name").into_owned())
                                    .child(Input::new(&form.name)),
                            )
                            .child(
                                field()
                                    .label(tr("Start from").into_owned())
                                    .description(start.into_owned())
                                    .child(Select::new(&form.start)),
                            )
                            .child(
                                field()
                                    .label(tr("Job description (optional)").into_owned())
                                    .child(Textarea::new(&form.job_post)),
                            ),
                    ),
                )
                .on_ok(move |_, window, cx| create(window, cx))
                .footer(
                    DialogFooter::new()
                        .child(
                            DialogClose::new()
                                .trigger(|button| button.outline().label(tr("Cancel"))),
                        )
                        .child(
                            DialogAction::new().child(
                                Button::new("create-version")
                                    .primary()
                                    .label(tr("Create and choose content"))
                                    .disabled(!can_create),
                            ),
                        ),
                )
        });
    }

    /// Opens the version `id` with the keyword match of its job post, where "Fit to the job"
    /// shows what it unticks.
    pub(super) fn fit_version_to_job(
        &mut self,
        id: &NodeId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.session().version() != id {
            self.open_version(id, window, cx);
        }
        self.match_keywords_now(window, cx);
    }

    pub(super) fn new_version(
        &mut self,
        _: &commands::NewVersion,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.new_version_now(window, cx);
    }
}

/// Asks for the version `id`'s new name; it can be deleted from there too.
pub(super) fn version_settings(
    id: &NodeId,
    name: &str,
    window: &mut Window,
    cx: &mut Context<Editor>,
) {
    let input = cx.new(|cx| InputState::new(window, cx).default_value(name.to_owned()));
    let save = {
        let (input, editor, version) = (input.clone(), cx.entity(), id.clone());
        Rc::new(move |window: &mut Window, cx: &mut App| {
            let name = input.read(cx).value().trim().to_owned();
            if name.is_empty() {
                return false;
            }
            let version = version.clone();
            editor.update(cx, |editor, cx| {
                let unchanged = editor
                    .outline
                    .versions
                    .iter()
                    .any(|row| row.id == version && row.name == name);
                if !unchanged {
                    editor.apply(Intent::RenameVersion { version, name }, window, cx);
                }
            });
            true
        })
    };
    cx.subscribe_in(&input, window, {
        let save = save.clone();
        move |_, _, event, window, cx| {
            if !matches!(event, InputEvent::PressEnter { .. }) {
                return;
            }
            // The step updates the editor, which is busy delivering this event.
            let save = save.clone();
            window.defer(cx, move |window, cx| {
                if save(window, cx) {
                    window.close_dialog(cx);
                }
            });
        }
    })
    .detach();
    input.update(cx, |input, cx| input.focus(window, cx));
    let (editor, version, current) = (cx.entity(), id.clone(), name.to_owned());
    window.open_dialog(cx, move |dialog, _, cx| {
        let save = save.clone();
        let (editor, version, current) = (editor.clone(), version.clone(), current.clone());
        dialog
            .title(tr("Version settings"))
            .w(px(DIALOG_WIDTH))
            .child(
                rg_ui::dialog_body(None, cx).child(
                    v_form().child(
                        field()
                            .label(tr("Version name").into_owned())
                            .child(Input::new(&input)),
                    ),
                ),
            )
            .on_ok(move |_, window, cx| save(window, cx))
            .footer(
                DialogFooter::new()
                    .child(
                        h_flex().flex_1().child(
                            Button::new("delete-version")
                                .outline()
                                .label(tr("Delete version"))
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    editor.update(cx, |editor, cx| {
                                        flows::delete_version(
                                            editor, &version, &current, window, cx,
                                        );
                                    });
                                }),
                        ),
                    )
                    .child(
                        DialogClose::new().trigger(|button| button.outline().label(tr("Cancel"))),
                    )
                    .child(
                        DialogAction::new()
                            .child(Button::new("save-version").primary().label(tr("Save"))),
                    ),
            )
    });
}
