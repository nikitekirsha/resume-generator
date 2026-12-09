//! The Fill a form window: the values of one version of a resume, each copied with a click, to
//! paste into an application form in a browser. It reads the resume again when it is saved and
//! stays open when the editor closes it; there is one window per resume.

use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, IndexPath, Sizable as _, StyledExt as _, TitleBar, h_flex,
    v_flex,
};
use gpui_kit::{
    AnyElement, AnyWindowHandle, App, AppContext as _, Bounds, ClipboardItem, Context, Entity,
    Global, InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Task, TestSupportExt as _, Window,
    WindowBounds, WindowKind, WindowOptions, div, px, size,
};
use rg_i18n::{tr, trf};
use rg_model::{LangTag, NodeId};
use rg_session::{FillForm, FormField, FormFields};
use rg_ui::Choice;

use crate::data::AppData;
use crate::platform::keep_on_top;

/// The window's size when it opens.
const WINDOW_SIZE: (f32, f32) = (400., 760.);
/// How often the window looks whether the resume was saved since it read it.
const POLL: Duration = Duration::from_secs(1);
/// How long "Copied" shows after a click.
const COPIED_TIME: Duration = Duration::from_millis(1500);

/// The versions of the select.
type Versions = Vec<Choice<NodeId>>;

/// The open Fill a form windows, one per resume.
#[derive(Default)]
struct FillForms(Vec<(NodeId, AnyWindowHandle, Entity<FillFormWindow>)>);

impl Global for FillForms {}

/// What the window shows of the resume it was opened for.
struct Shown {
    form: FillForm,
    fields: FormFields,
}

/// The content of a Fill a form window.
pub struct FillFormWindow {
    resume: NodeId,
    /// The resume as read, or why it cannot be read.
    shown: Result<Shown, String>,
    version: Option<NodeId>,
    language: Option<LangTag>,
    versions: Entity<SelectState<Versions>>,
    /// The job and the school shown, counted from 0.
    job: usize,
    school: usize,
    /// The row whose value was copied last, while "Copied" shows.
    copied: Option<SharedString>,
    copied_timer: Task<()>,
    on_top: bool,
    _poll: Task<()>,
    _subscriptions: Vec<Subscription>,
}

/// Opens the Fill a form window of `resume` on `version` in `language`, or brings the open one
/// to the front with that version.
pub fn open(resume: &NodeId, version: Option<NodeId>, language: Option<LangTag>, cx: &mut App) {
    let open = cx.default_global::<FillForms>().0.clone();
    for (id, handle, form) in open {
        if id != *resume {
            continue;
        }
        let shown = handle.update(cx, |_, window, cx| {
            window.activate_window();
            form.update(cx, |form, cx| {
                form.show_version(version.clone(), window, cx);
            });
        });
        if shown.is_ok() {
            return;
        }
    }
    open_window(resume.clone(), version, language, cx);
}

/// Opens a centered window for `resume`, kept above the windows of other apps.
fn open_window(resume: NodeId, version: Option<NodeId>, language: Option<LangTag>, cx: &mut App) {
    let bounds = Bounds::centered(None, size(px(WINDOW_SIZE.0), px(WINDOW_SIZE.1)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(320.), px(480.))),
        // A normal window: a panel would hide while the person is in the browser.
        kind: WindowKind::Normal,
        ..TitleBar::window_options()
    };
    let id = resume.clone();
    let opened = gpui_kit::open_window(options, cx, move |window, cx| {
        cx.new(|cx| FillFormWindow::new(id, version, language, window, cx))
    });
    cx.spawn(async move |cx| {
        if let Ok((handle, form)) = opened.await {
            cx.update(|cx| {
                let forms = &mut cx.default_global::<FillForms>().0;
                forms.retain(|(id, _, _)| *id != resume);
                forms.push((resume, handle, form));
            });
        }
    })
    .detach();
}

/// The Fill a form windows opened so far that are still open, with their content.
pub fn open_windows(cx: &mut App) -> Vec<(AnyWindowHandle, Entity<FillFormWindow>)> {
    let open: Vec<_> = cx.default_global::<FillForms>().0.clone();
    open.into_iter()
        .filter(|(_, handle, _)| handle.update(cx, |_, _, _| ()).is_ok())
        .map(|(_, handle, form)| (handle, form))
        .collect()
}

impl FillFormWindow {
    fn new(
        resume: NodeId,
        version: Option<NodeId>,
        language: Option<LangTag>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        keep_on_top(window, true);
        // The level is set again whenever the window gains or loses the keyboard, so nothing
        // the system does on switching apps or desktops leaves it behind.
        let kept = cx.observe_window_activation(window, |this, window, _| {
            if this.on_top {
                keep_on_top(window, true);
            }
        });
        let versions = cx.new(|cx| SelectState::new(Vec::new(), None, window, cx));
        let chosen = cx.subscribe_in(&versions, window, |this, _, event, window, cx| {
            if let SelectEvent::Confirm(Some(id)) = event {
                let id: &NodeId = id;
                this.show_version(Some(id.clone()), window, cx);
            }
        });
        let poll = cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(POLL).await;
                if this.update_in(cx, Self::read_if_saved).is_err() {
                    break;
                }
            }
        });
        let mut this = Self {
            resume,
            shown: Err(String::new()),
            version,
            language,
            versions,
            job: 0,
            school: 0,
            copied: None,
            copied_timer: Task::ready(()),
            on_top: true,
            _poll: poll,
            _subscriptions: vec![chosen, kept],
        };
        this.read(window, cx);
        this
    }

    /// The fields shown now, when the resume could be read.
    pub fn fields(&self) -> Option<&FormFields> {
        self.shown.as_ref().ok().map(|shown| &shown.fields)
    }

    /// Why the resume cannot be read, when it cannot.
    pub fn problem(&self) -> Option<&str> {
        self.shown.as_ref().err().map(String::as_str)
    }

    /// Whether the window is kept above the windows of other apps.
    pub fn on_top(&self) -> bool {
        self.on_top
    }

    /// Reads the resume and shows its fields.
    fn read(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let workspace = cx.global::<AppData>().workspace().clone();
        self.shown = workspace
            .fill_form(&self.resume)
            .map_err(|error| error.to_string())
            .and_then(|form| {
                let fields = self.fields_of(&form)?;
                Ok(Shown { form, fields })
            });
        self.sync_versions(window, cx);
        cx.notify();
    }

    /// Reads the resume again when it was saved since.
    fn read_if_saved(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let workspace = cx.global::<AppData>().workspace().clone();
        let current = match &self.shown {
            Ok(shown) => workspace.fill_form_is_current(&shown.form).unwrap_or(false),
            Err(_) => false,
        };
        if !current {
            self.read(window, cx);
        }
    }

    /// The fields of the chosen version, or of the first one when it is gone; the language
    /// falls back to the primary one the same way.
    fn fields_of(&mut self, form: &FillForm) -> Result<FormFields, String> {
        if self
            .version
            .as_ref()
            .is_some_and(|id| !form.versions().iter().any(|version| version.id == *id))
        {
            self.version = None;
        }
        form.fields(self.version.as_ref(), self.language.as_ref())
            .or_else(|_| form.fields(self.version.as_ref(), None))
            .map_err(|error| error.to_string())
    }

    /// Puts the resume's versions in the select, the shown one selected.
    fn sync_versions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Ok(shown) = &self.shown else {
            return;
        };
        let choices: Versions = shown
            .form
            .versions()
            .iter()
            .map(|version| Choice::new(version.id.clone(), version.name.clone()))
            .collect();
        let selected = self
            .version
            .as_ref()
            .and_then(|id| shown.form.versions().iter().position(|v| v.id == *id))
            .unwrap_or_default();
        self.versions.update(cx, |select, cx| {
            select.set_items(choices, window, cx);
            select.set_selected_index(Some(IndexPath::new(selected)), window, cx);
        });
    }

    /// Shows the fields of `version`.
    fn show_version(
        &mut self,
        version: Option<NodeId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if version.is_some() {
            self.version = version;
        }
        self.job = 0;
        self.school = 0;
        self.read(window, cx);
    }

    /// Puts `value` on the clipboard and says so on the row `key` for a moment.
    pub fn copy(&mut self, key: SharedString, value: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(value));
        self.copied = Some(key);
        self.copied_timer = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(COPIED_TIME).await;
            this.update(cx, |this, cx| {
                this.copied = None;
                cx.notify();
            })
            .ok();
        });
        cx.notify();
    }

    /// Keeps the window above other apps' windows, or stops keeping it there.
    fn toggle_on_top(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.on_top = !self.on_top;
        keep_on_top(window, self.on_top);
        cx.notify();
    }

    /// A group of rows under `title`; `position` is the shown item of several and how many
    /// there are, with arrows to go through them.
    fn group(
        &self,
        id: &'static str,
        title: &str,
        rows: &[FormField],
        position: Option<(usize, usize)>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let heading = match position {
            Some((index, total)) if total > 1 => trf(
                "{title}  ·  {index} of {total}",
                &[
                    ("title", &title),
                    ("index", &(index + 1)),
                    ("total", &total),
                ],
            ),
            _ => title.to_owned(),
        };
        let arrows = position
            .filter(|(_, total)| *total > 1)
            .map(|(index, total)| {
                let step = move |this: &mut Self, by: isize| {
                    let at = if id == "job" {
                        &mut this.job
                    } else {
                        &mut this.school
                    };
                    *at = at.saturating_add_signed(by).min(total - 1);
                };
                h_flex()
                    .gap_1()
                    .child(
                        Button::new(SharedString::from(format!("{id}-previous")))
                            .ghost()
                            .small()
                            .icon(IconName::ChevronLeft)
                            .tooltip(trf("Previous {title}", &[("title", &title.to_lowercase())]))
                            .disabled(index == 0)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                step(this, -1);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new(SharedString::from(format!("{id}-next")))
                            .ghost()
                            .small()
                            .icon(IconName::ChevronRight)
                            .tooltip(trf("Next {title}", &[("title", &title.to_lowercase())]))
                            .disabled(index + 1 >= total)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                step(this, 1);
                                cx.notify();
                            })),
                    )
            });
        v_flex()
            .w_full()
            .gap_3()
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .child(rg_ui::heading(heading, cx).flex_1())
                    .children(arrows),
            )
            .children(rows.iter().enumerate().map(|(index, field)| {
                self.row(&SharedString::from(format!("{id}-{index}")), field, cx)
            }))
            .into_any_element()
    }

    /// A value with its label; a click on it or its button copies it.
    fn row(&self, key: &SharedString, field: &FormField, cx: &mut Context<Self>) -> AnyElement {
        let copied = self.copied.as_ref() == Some(key);
        let value = field.value.clone();
        let copy = {
            let (key, value) = (key.clone(), value.clone());
            cx.listener(move |this, _, _, cx| this.copy(key.clone(), value.clone(), cx))
        };
        let state: AnyElement = if copied {
            Tag::success()
                .small()
                .child(tr("Copied"))
                .into_any_element()
        } else {
            Button::new(SharedString::from(format!("copy-{key}")))
                .ghost()
                .small()
                .icon(IconName::Copy)
                .tooltip(tr("Copy"))
                .on_click({
                    let (key, value) = (key.clone(), value.clone());
                    cx.listener(move |this, _, _, cx| this.copy(key.clone(), value.clone(), cx))
                })
                .into_any_element()
        };
        h_flex()
            .id(SharedString::from(format!("row-{key}")))
            .w_full()
            .gap_2()
            .items_center()
            .rounded(cx.theme().radius)
            .cursor_pointer()
            .hover(|row| row.bg(cx.theme().muted))
            .on_click(copy)
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_0p5()
                    .child(rg_ui::caption(field.label.clone(), cx))
                    .child(
                        div()
                            .line_clamp(2)
                            .text_ellipsis()
                            .child(field.display.clone()),
                    ),
            )
            .child(state)
            .test_support()
            .into_any_element()
    }

    /// The fields of the shown version, or why the resume cannot be read.
    fn body(&self, cx: &mut Context<Self>) -> AnyElement {
        match &self.shown {
            Err(problem) => rg_ui::panel()
                .child(rg_ui::problem(
                    trf(
                        "This resume can't be read: {reason}",
                        &[("reason", problem)],
                    ),
                    cx,
                ))
                .into_any_element(),
            Ok(shown) => {
                let fields = shown.fields.clone();
                let job = self.job.min(fields.jobs.len().saturating_sub(1));
                let school = self.school.min(fields.schools.len().saturating_sub(1));
                let mut panel = rg_ui::panel()
                    .child(rg_ui::caption(
                        tr("Click a value to copy it, then paste into the application form. Nothing leaves this Mac."),
                        cx,
                    ))
                    .child(
                        v_flex()
                            .gap_1()
                            .child(rg_ui::caption(tr("Version"), cx))
                            .child(Select::new(&self.versions).small()),
                    );
                if !fields.contact.is_empty() {
                    panel = panel.child(self.group(
                        "contact",
                        &tr("Contact"),
                        &fields.contact,
                        None,
                        cx,
                    ));
                }
                if let Some(rows) = fields.jobs.get(job) {
                    panel = panel.child(self.group(
                        "job",
                        &tr("Experience"),
                        rows,
                        Some((job, fields.jobs.len())),
                        cx,
                    ));
                }
                if let Some(rows) = fields.schools.get(school) {
                    panel = panel.child(self.group(
                        "school",
                        &tr("Education"),
                        rows,
                        Some((school, fields.schools.len())),
                        cx,
                    ));
                }
                panel.into_any_element()
            }
        }
    }

    /// "Copy all as text", which copies every field at once.
    fn footer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let all = self.fields().map(FormFields::text);
        let copied_all = self.copied.as_ref().is_some_and(|key| key == "all");
        div()
            .p_4()
            .border_t_1()
            .border_color(cx.theme().border)
            .child(
                Button::new("copy-all")
                    .primary()
                    .w_full()
                    .icon(if copied_all {
                        IconName::Check
                    } else {
                        IconName::Copy
                    })
                    .label(if copied_all {
                        tr("Copied")
                    } else {
                        tr("Copy all as text")
                    })
                    .disabled(all.is_none())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(text) = all.clone() {
                            this.copy("all".into(), text, cx);
                        }
                    })),
            )
    }
}

impl Render for FillFormWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pin = Button::new("keep-on-top")
            .ghost()
            .small()
            .icon(if self.on_top {
                IconName::PinOff
            } else {
                IconName::Pin
            })
            .tooltip(if self.on_top {
                tr("Stop keeping above other windows")
            } else {
                tr("Keep above other windows")
            })
            .on_click(cx.listener(|this, _, window, cx| this.toggle_on_top(window, cx)));
        let title_bar = TitleBar::new().child(
            h_flex()
                .w_full()
                .pr_3()
                .items_center()
                .child(div().flex_1().font_medium().child(tr("Fill a form")))
                .child(pin),
        );
        let body = self.body(cx);
        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .text_sm()
            .child(title_bar)
            .child(
                div()
                    .id("fill-form-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(body),
            )
            .child(self.footer(cx))
    }
}
