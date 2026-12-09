//! The window's content: the onboarding on the first start, then the library and the editor.

use gpui_kit::component::button::Button;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, WindowExt as _};
use gpui_kit::{
    AppContext as _, Context, Entity, ExternalPaths, Focusable as _, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, Styled as _, Subscription, Window, div,
};
use rg_i18n::{tr, trf};
use rg_model::NodeId;
use rg_session::untitled_import;

use crate::agents::{AgentNews, Agents};
use crate::app_actions::MainWindow;
use crate::data::AppData;
use crate::editor::{Editor, EditorEvent};
use crate::library::{self, Library, LibraryEvent};
use crate::notices::show_failure;
use crate::onboarding::{Onboarding, OnboardingEvent, Start};
use crate::updates::Updates;

/// What the window shows.
pub enum Screen {
    /// The first start.
    Onboarding(Entity<Onboarding>),
    /// Every resume.
    Library,
    /// One resume.
    Editor(Entity<Editor>),
}

/// The root of the main window.
pub struct Shell {
    library: Entity<Library>,
    screen: Screen,
    subscriptions: Vec<Subscription>,
}

impl Shell {
    /// The onboarding until it was done once, else the library.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let library = cx.new(|cx| Library::new(window, cx));
        let subscription =
            cx.subscribe_in(
                &library,
                window,
                |shell, _, event, window, cx| match event {
                    LibraryEvent::Open(id) => shell.open(id, window, cx),
                    LibraryEvent::OpenBlank(id) => {
                        shell.open(id, window, cx);
                        if let Screen::Editor(editor) = &shell.screen {
                            editor.update(cx, |editor, cx| editor.edit_name(window, cx));
                        }
                    }
                },
            );
        let news = cx.subscribe_in(&Agents::of(cx), window, |shell, _, news, window, cx| {
            shell.tell(news, window, cx);
        });
        let updates = cx.observe(&Updates::of(cx), |_, _, cx| cx.notify());
        MainWindow::set(window.window_handle(), &cx.entity(), cx);
        let mut shell = Self {
            library,
            screen: Screen::Library,
            subscriptions: vec![subscription, news, updates],
        };
        if cx.global::<AppData>().settings().onboarding_completed {
            shell.show_library(window, cx);
        } else {
            shell.show_onboarding(window, cx);
        }
        shell
    }

    /// What the window shows.
    pub fn screen(&self) -> &Screen {
        &self.screen
    }

    /// The library, also while another screen shows.
    pub fn library(&self) -> &Entity<Library> {
        &self.library
    }

    /// Shows every resume.
    pub fn show_library(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.screen = Screen::Library;
        self.library.update(cx, |library, cx| {
            library.reload(cx);
            library.focus_handle(cx).focus(window, cx);
        });
        cx.notify();
    }

    /// Opens the resume `id` in the editor; when it cannot be read, the library stays and says
    /// why.
    pub fn open(&mut self, id: &NodeId, window: &mut Window, cx: &mut Context<Self>) {
        let session = match cx.global::<AppData>().workspace().open_shared_session(id) {
            Ok(session) => session,
            Err(error) => {
                show_failure(&error.to_string(), window, cx);
                return;
            }
        };
        let editor = cx.new(|cx| Editor::new(id.clone(), &session, window, cx));
        let subscription =
            cx.subscribe_in(&editor, window, |shell, _, event, window, cx| match event {
                EditorEvent::Back => shell.show_library(window, cx),
                EditorEvent::Open(id) => shell.open(id, window, cx),
            });
        self.subscriptions.push(subscription);
        self.screen = Screen::Editor(editor);
        cx.notify();
    }

    /// Reads the library again, after it changed outside the window or moved to another
    /// folder.
    pub fn reload(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.library.update(cx, Library::reload);
        cx.notify();
    }

    /// Saves and closes the open resume, and shows the library.
    pub fn close_resume(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Screen::Editor(editor) = &self.screen {
            editor.update(cx, |editor, _| editor.save_now());
            self.show_library(window, cx);
        }
    }

    /// Writes again the texts the window keeps, after the interface language changed.
    pub fn relabel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.library.update(cx, |library, cx| {
            library.relabel(window, cx);
            library.reload(cx);
        });
        if let Screen::Editor(editor) = &self.screen {
            editor.update(cx, |editor, cx| editor.relabel(window, cx));
        }
        cx.notify();
    }

    fn show_onboarding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let onboarding = cx.new(|cx| Onboarding::new(window, cx));
        let subscription = cx.subscribe_in(&onboarding, window, |shell, _, event, window, cx| {
            let OnboardingEvent::Done(start) = event;
            shell.begin(*start, window, cx);
        });
        self.subscriptions.push(subscription);
        self.screen = Screen::Onboarding(onboarding);
    }

    /// After the onboarding: the agent server follows the new settings, then the library shows
    /// and the chosen start begins.
    fn begin(&mut self, start: Option<Start>, window: &mut Window, cx: &mut Context<Self>) {
        let agents = Agents::of(cx);
        agents.update(cx, Agents::follow_settings);
        self.show_library(window, cx);
        match start {
            Some(Start::Import) => self
                .library
                .update(cx, |library, cx| library::import(library, window, cx)),
            Some(Start::Agent) => crate::settings::open(crate::settings::Pane::Agents, cx),
            Some(Start::Blank) => self
                .library
                .update(cx, |library, cx| library::new_resume(library, window, cx)),
            None => {}
        }
    }
}

impl Shell {
    /// Tells about what an agent did elsewhere than in the open resume: a proposal for another
    /// resume, a resume it created, a text it left for review.
    fn tell(&mut self, news: &AgentNews, window: &mut Window, cx: &mut Context<Self>) {
        let workspace = cx.global::<AppData>().workspace().clone();
        let this = cx.entity();
        match news {
            AgentNews::ProposalArrived { resume, agent } => {
                if matches!(&self.screen, Screen::Editor(editor) if editor.read(cx).id() == resume)
                {
                    return;
                }
                let name = workspace
                    .proposal_review(resume)
                    .ok()
                    .flatten()
                    .map_or_default(|review| review.resume_name);
                let text = trf(
                    "{agent} proposed changes to \"{name}\"",
                    &[("agent", agent), ("name", &name)],
                );
                let resume = resume.clone();
                notify(
                    text,
                    tr("Open").into_owned(),
                    window,
                    cx,
                    move |window, cx| {
                        this.update(cx, |shell, cx| shell.open(&resume, window, cx));
                    },
                );
            }
            AgentNews::ResumeCreated { resume, agent } => {
                let text = if agent.is_empty() {
                    tr("An agent created a resume").into_owned()
                } else {
                    trf("{agent} created a resume", &[("agent", agent)])
                };
                let resume = resume.clone();
                notify(
                    text,
                    tr("Open").into_owned(),
                    window,
                    cx,
                    move |window, cx| {
                        this.update(cx, |shell, cx| shell.open(&resume, window, cx));
                    },
                );
            }
            AgentNews::ImportCreated { id, agent } => {
                let name = workspace
                    .pending_import(id)
                    .ok()
                    .and_then(|pending| pending.file_name)
                    .unwrap_or_else(untitled_import);
                let text = if agent.is_empty() {
                    trf(
                        "An agent added \"{name}\" to the library for review",
                        &[("name", &name)],
                    )
                } else {
                    trf(
                        "{agent} added \"{name}\" to the library for review",
                        &[("agent", agent), ("name", &name)],
                    )
                };
                let (id, library) = (id.clone(), self.library.clone());
                notify(
                    text,
                    tr("Review").into_owned(),
                    window,
                    cx,
                    move |window, cx| {
                        crate::import::open_review(&id, false, library.clone(), window, cx);
                    },
                );
            }
            _ => {}
        }
    }

    /// Files dropped anywhere on the window are imported.
    fn dropped(&mut self, paths: &ExternalPaths, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.screen, Screen::Onboarding(_)) {
            return;
        }
        crate::import::read_dropped(self.library.clone(), paths.paths(), window, cx);
    }
}

/// Shows `text` in a toast with a button `label` that does `act`.
fn notify(
    text: String,
    label: String,
    window: &mut Window,
    cx: &mut Context<Shell>,
    act: impl Fn(&mut Window, &mut gpui_kit::App) + 'static,
) {
    let act = std::rc::Rc::new(act);
    window.push_notification(
        Notification::info(text).action(move |_, _, _| {
            let act = act.clone();
            Button::new("notice-action")
                .outline()
                .small()
                .label(label.clone())
                .on_click(move |_, window, cx| act(window, cx))
        }),
        cx,
    );
}

impl Render for Shell {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let screen = match &self.screen {
            Screen::Onboarding(onboarding) => onboarding.clone().into_any_element(),
            Screen::Library => self.library.clone().into_any_element(),
            Screen::Editor(editor) => editor.clone().into_any_element(),
        };
        div()
            .id("shell")
            .size_full()
            .on_drop(cx.listener(Self::dropped))
            .drag_over::<ExternalPaths>(|style, _, _, cx| {
                style.border_2().border_color(cx.theme().drag_border)
            })
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .text_sm()
            .child(screen)
    }
}
