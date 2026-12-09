//! The window's content: the onboarding on the first start, then the library and the editor.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{
    AppContext as _, Context, Entity, Focusable as _, IntoElement, ParentElement as _, Render,
    Styled as _, Subscription, Window, div,
};
use rg_model::NodeId;

use crate::agents::{self, Agents, AgentsHandle};
use crate::data::AppData;
use crate::editor::{Editor, EditorEvent};
use crate::library::{self, Library, LibraryEvent};
use crate::notices::show_failure;
use crate::onboarding::{Onboarding, OnboardingEvent, Start};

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
        let mut shell = Self {
            library,
            screen: Screen::Library,
            subscriptions: vec![subscription],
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
        let session = match cx.global::<AppData>().workspace().open_session(id) {
            Ok(session) => session,
            Err(error) => {
                show_failure(&error.to_string(), window, cx);
                return;
            }
        };
        let editor = cx.new(|cx| Editor::new(id.clone(), session, window, cx));
        let subscription =
            cx.subscribe_in(&editor, window, |shell, _, event, window, cx| match event {
                EditorEvent::Back => shell.show_library(window, cx),
                EditorEvent::Open(id) => shell.open(id, window, cx),
            });
        self.subscriptions.push(subscription);
        self.screen = Screen::Editor(editor);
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
        let agents = cx.global::<AgentsHandle>().0.clone();
        agents.update(cx, Agents::follow_settings);
        self.show_library(window, cx);
        match start {
            Some(Start::Import) => self
                .library
                .update(cx, |library, cx| library::import(library, window, cx)),
            Some(Start::Agent) => agents::open_dialog(window, cx),
            Some(Start::Blank) => self
                .library
                .update(cx, |library, cx| library::new_resume(library, window, cx)),
            None => {}
        }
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
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .text_sm()
            .child(screen)
    }
}
