//! The window's content: the onboarding on the first start, then the library and the editor.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::notification::Notification;
use gpui_kit::{
    AppContext as _, Context, Entity, ExternalPaths, Focusable as _, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, Styled as _, Subscription, Window, div,
};
use rg_i18n::{tr, trf, trn};
use rg_model::NodeId;
use rg_session::{SaveStatus, StorageHold, agent_name, untitled_import};

use crate::agents::{AgentNews, Agents};
use crate::app_actions::MainWindow;
use crate::backups;
use crate::data::AppData;
use crate::editor::{AfterChoice, Editor, EditorEvent, ask_which_copy};
use crate::library::{self, Library, LibraryEvent};
use crate::notices::{self, ToastAction, Topic, show_failure, toast};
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
    /// The library's, the agents' and the updates' events.
    _subscriptions: Vec<Subscription>,
    /// The events of the editor or the onboarding that shows.
    screen_events: Option<Subscription>,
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
        // Closing the main window quits, after the same questions as Quit.
        window.on_window_should_close(cx, |_, cx| {
            crate::app_actions::quit(cx);
            false
        });
        let mut shell = Self {
            library,
            screen: Screen::Library,
            _subscriptions: vec![subscription, news, updates],
            screen_events: None,
        };
        if cx.global::<AppData>().settings().onboarding_completed {
            shell.show_library(window, cx);
        } else {
            shell.show_onboarding(window, cx);
        }
        if let Some(copy) = cx.global::<AppData>().damaged_settings() {
            let copy = copy.to_path_buf();
            let owner = shell.library.focus_handle(cx);
            window.defer(cx, move |window, cx| {
                crate::dialogs::tell_settings_reset(&owner, copy, window, cx);
            });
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
        self.leave_screen(window, cx);
        self.screen = Screen::Library;
        self.library.update(cx, |library, cx| {
            library.reload(cx);
            library.focus_handle(cx).focus(window, cx);
        });
        cx.notify();
    }

    /// Opens the resume `id` in the editor, once the open one may close; when it cannot be
    /// read, the library stays and says why.
    pub fn open(&mut self, id: &NodeId, window: &mut Window, cx: &mut Context<Self>) {
        let id = id.clone();
        self.once_settled(
            move |shell, window, cx| shell.open_now(&id, window, cx),
            window,
            cx,
        );
    }

    /// Runs `then` once the open resume may close: it is saved first, and `then` runs at once
    /// when that worked, after the person chose which copy stays when its file changed
    /// elsewhere, or after they chose to close it unsaved when the save failed. Returns whether
    /// `then` ran at once rather than after a question.
    pub fn once_settled(
        &mut self,
        then: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Screen::Editor(editor) = &self.screen else {
            then(self, window, cx);
            return true;
        };
        let editor = editor.clone();
        let status = editor.update(cx, |editor, cx| {
            editor.save_before_closing();
            cx.notify();
            editor.save_status().clone()
        });
        match status {
            SaveStatus::Saved => {
                then(self, window, cx);
                true
            }
            SaveStatus::ChangedElsewhere { .. } => {
                let shell = cx.entity();
                let then: AfterChoice = Box::new(move |window, cx| {
                    shell.update(cx, |shell, cx| then(shell, window, cx));
                });
                ask_which_copy(&editor, Some(then), window, cx);
                false
            }
            SaveStatus::CouldNotSave { reason } => {
                let then = std::cell::RefCell::new(Some(then));
                crate::dialogs::confirm(
                    &editor.focus_handle(cx),
                    tr("The resume could not be saved").into_owned(),
                    trf(
                        "The latest changes are only in this window and are lost when it closes. {reason}",
                        &[("reason", &reason)],
                    ),
                    tr("Close anyway").into_owned(),
                    move |shell: &mut Self, window, cx| {
                        if let Some(then) = then.borrow_mut().take() {
                            then(shell, window, cx);
                        }
                    },
                    window,
                    cx,
                );
                false
            }
        }
    }

    /// Quits once nothing open asks to wait. While the library is restored or moved it quits
    /// when that is done, if the person wants it to.
    pub fn quit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.activate_window();
        if let Some(hold) = backups::holding_library(cx) {
            let title = match hold {
                StorageHold::Restoring => tr("The library is being restored"),
                StorageHold::Moving => tr("The library is being moved"),
            };
            crate::dialogs::ask_first(
                &self.library.focus_handle(cx),
                title.into_owned(),
                tr("Quitting now could leave it half done. Resume Generator can quit as soon as it is done.").into_owned(),
                tr("Quit when done").into_owned(),
                |_: &mut Self, _, cx| backups::quit_when_done(cx),
                window,
                cx,
            );
            return;
        }
        self.once_settled(Self::quit_unless_proposals_wait, window, cx);
    }

    /// Quits, after asking when agents' proposals wait for review: they are not kept.
    fn quit_unless_proposals_wait(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let waiting = cx.global::<AppData>().workspace().pending_proposals().len();
        if waiting == 0 {
            cx.quit();
            return;
        }
        let owner = self.library.focus_handle(cx);
        crate::dialogs::confirm(
            &owner,
            trn(
                waiting as u64,
                "{count} proposal from an agent is waiting",
                "{count} proposals from agents are waiting",
                &[],
            ),
            tr("Proposals are not kept when Resume Generator quits. Review them first, or quit and lose them.").into_owned(),
            tr("Quit anyway").into_owned(),
            |_, _, cx| cx.quit(),
            window,
            cx,
        );
    }

    fn open_now(&mut self, id: &NodeId, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(message) = backups::library_held_message(cx) {
            show_failure(&message, window, cx);
            return;
        }
        if let Screen::Editor(editor) = &self.screen {
            editor.update(cx, |editor, _| editor.save_before_closing());
        }
        let session = match cx.global::<AppData>().workspace().open_shared_session(id) {
            Ok(session) => session,
            Err(error) => {
                show_failure(&error.message(), window, cx);
                return;
            }
        };
        let editor = cx.new(|cx| Editor::new(id.clone(), &session, window, cx));
        let subscription =
            cx.subscribe_in(&editor, window, |shell, _, event, window, cx| match event {
                EditorEvent::Back => {
                    shell.once_settled(Shell::show_library, window, cx);
                }
                EditorEvent::Open(id) => shell.open(id, window, cx),
            });
        self.leave_screen(window, cx);
        self.screen_events = Some(subscription);
        self.screen = Screen::Editor(editor);
        cx.notify();
    }

    /// Reads the library again, after it changed outside the window or moved to another
    /// folder.
    pub fn reload(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.library.update(cx, Library::reload);
        cx.notify();
    }

    /// Closes the open resume once it may close, shows the library, and runs `then` with the
    /// id of the resume that was open: work on the files of the library that no editor may
    /// have open. When the resume asks something first, the window comes to the front with
    /// the question, and `false` comes back: `then` waits for the answer, and Cancel drops it.
    pub fn with_resume_closed(
        &mut self,
        then: impl FnOnce(Option<NodeId>, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let at_once = self.once_settled(
            move |shell, window, cx| {
                let open = match &shell.screen {
                    Screen::Editor(editor) => {
                        let id = editor.read(cx).id().clone();
                        editor.update(cx, |editor, _| editor.save_before_closing());
                        shell.show_library(window, cx);
                        Some(id)
                    }
                    _ => None,
                };
                then(open, window, cx);
            },
            window,
            cx,
        );
        if !at_once {
            window.activate_window();
        }
        at_once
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

    /// Lets go of the screen that showed: its events, and the toasts of an editor, whose Undo
    /// has nothing to undo once it closed.
    fn leave_screen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.screen, Screen::Editor(_)) {
            notices::dismiss(&[Topic::History, Topic::Job], window, cx);
        }
        self.screen_events = None;
    }

    fn show_onboarding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let onboarding = cx.new(|cx| Onboarding::new(window, cx));
        let subscription = cx.subscribe_in(&onboarding, window, |shell, _, event, window, cx| {
            let OnboardingEvent::Done(start) = event;
            shell.begin(*start, window, cx);
        });
        self.screen_events = Some(subscription);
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
                    &[("agent", &agent_name(agent)), ("name", &name)],
                );
                let topic = Topic::Resume(resume.clone());
                let resume = resume.clone();
                let open = ToastAction::new(tr("Open"), move |window, cx| {
                    this.update(cx, |shell, cx| shell.open(&resume, window, cx));
                });
                toast(&topic, Notification::info(text), Some(open), window, cx);
            }
            AgentNews::ResumeCreated { resume, agent } => {
                let text = trf("{agent} created a resume", &[("agent", &agent_name(agent))]);
                let topic = Topic::Resume(resume.clone());
                let resume = resume.clone();
                let open = ToastAction::new(tr("Open"), move |window, cx| {
                    this.update(cx, |shell, cx| shell.open(&resume, window, cx));
                });
                toast(&topic, Notification::info(text), Some(open), window, cx);
            }
            AgentNews::ImportCreated { id, agent } => {
                let name = workspace
                    .pending_import(id)
                    .ok()
                    .and_then(|pending| pending.file_name)
                    .unwrap_or_else(untitled_import);
                let text = trf(
                    "{agent} added \"{name}\" to the library for review",
                    &[("agent", &agent_name(agent)), ("name", &name)],
                );
                let topic = Topic::Import(id.to_string());
                let (id, library) = (id.clone(), self.library.clone());
                let review = ToastAction::new(tr("Review"), move |window, cx| {
                    crate::import::open_review(&id, false, library.clone(), window, cx);
                });
                toast(&topic, Notification::info(text), Some(review), window, cx);
            }
            _ => {}
        }
    }

    /// A picture dropped on the page of the open resume becomes its photo; other files dropped
    /// anywhere on the window are imported.
    fn dropped(&mut self, paths: &ExternalPaths, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.screen, Screen::Onboarding(_)) {
            return;
        }
        if let Screen::Editor(editor) = &self.screen {
            let at = window.mouse_position();
            let photo = editor.update(cx, |editor, cx| {
                editor.drop_photo(paths.paths(), at, window, cx)
            });
            if photo {
                return;
            }
        }
        crate::import::read_dropped(self.library.clone(), paths.paths(), window, cx);
    }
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
