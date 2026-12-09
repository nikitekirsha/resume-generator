//! Toasts. Each says what it is about, and a new toast takes the place of the one shown about
//! the same thing. Every toast hides on its own: a plain one after a few seconds, one with a
//! button after longer. While the pointer is on a toast its time stands still.

use std::cell::Cell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::component::Sizable as _;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::notification::Notification;
use gpui_kit::{
    App, Global, InteractiveElement as _, IntoElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div,
};
use rg_i18n::tr;
use rg_model::NodeId;

/// How long a toast without a button shows while the pointer is not on it.
pub const PLAIN_TOAST_TIME: Duration = Duration::from_secs(5);
/// How long a toast with a button shows while the pointer is not on it.
pub const ACTION_TOAST_TIME: Duration = Duration::from_secs(10);
/// How often a toast's time is counted.
const TICK: Duration = Duration::from_millis(250);

/// What a toast is about. A toast about the same thing as the one shown replaces it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Topic {
    /// Something failed.
    Failure,
    /// A file was written.
    File,
    /// Text went to the clipboard.
    Copied,
    /// A backup was written or read back, or the library moved.
    Storage,
    /// The version history kept or restored a state.
    History,
    /// The bullets were fitted to the job post.
    Job,
    /// A theme was saved.
    Theme,
    /// What an agent did to one resume, or the review of its proposal.
    Resume(NodeId),
    /// An agent left an import for review.
    Import(String),
}

impl Topic {
    fn key(&self) -> SharedString {
        match self {
            Self::Failure => "failure".into(),
            Self::File => "file".into(),
            Self::Copied => "copied".into(),
            Self::Storage => "storage".into(),
            Self::History => "history".into(),
            Self::Job => "job".into(),
            Self::Theme => "theme".into(),
            Self::Resume(id) => format!("resume:{id}").into(),
            Self::Import(id) => format!("import:{id}").into(),
        }
    }
}

/// What a toast's button does.
type Act = Rc<dyn Fn(&mut Window, &mut App)>;

/// The button of a toast: its label and what it does.
pub struct ToastAction {
    label: SharedString,
    act: Act,
}

impl ToastAction {
    /// A button `label` that does `act` and closes the toast.
    pub fn new(
        label: impl Into<SharedString>,
        act: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            act: Rc::new(act),
        }
    }
}

/// Marks the ids of the toasts this module shows.
struct Toast;

/// The toast shown about each topic, by the number it was given.
#[derive(Default)]
struct ShownToasts {
    latest: HashMap<SharedString, u64>,
    next: u64,
}

impl Global for ShownToasts {}

/// Whether the pointer is on a toast's text or on its button, and whether the toast closed.
#[derive(Default)]
struct Pointer {
    on_text: Cell<bool>,
    on_button: Cell<bool>,
    closed: Cell<bool>,
}

impl Pointer {
    fn on_toast(&self) -> bool {
        self.on_text.get() || self.on_button.get()
    }
}

/// Shows `notification` about `topic`, with `action` as its button, in place of the toast shown
/// about the same topic. It hides on its own once its time ran out with the pointer off it.
pub fn toast(
    topic: &Topic,
    notification: Notification,
    action: Option<ToastAction>,
    window: &mut Window,
    cx: &mut App,
) {
    let key = topic.key();
    let shown = cx.default_global::<ShownToasts>();
    shown.next += 1;
    let number = shown.next;
    shown.latest.insert(key.clone(), number);

    let pointer = Rc::new(Pointer::default());
    let time = if action.is_some() {
        ACTION_TOAST_TIME
    } else {
        PLAIN_TOAST_TIME
    };
    let (on_text, closed) = (pointer.clone(), pointer.clone());
    let mut notification = notification
        .id1::<Toast>(key.clone())
        .on_close(move |_, _| closed.closed.set(true))
        // A layer over the toast's text tracks the pointer; it takes no clicks.
        .content(move |_, _, _| {
            let on_text = on_text.clone();
            div()
                .id("toast-pointer")
                .absolute()
                .inset_0()
                .on_hover(move |hovered, _, _| on_text.on_text.set(*hovered))
                .into_any_element()
        });
    if let Some(action) = action {
        let on_button = pointer.clone();
        let shown_key = key.clone();
        notification = notification.action(move |_, _, _| {
            let act = action.act.clone();
            let on_button = on_button.clone();
            let shown_key = shown_key.clone();
            Button::new("toast-action")
                .outline()
                .small()
                .label(action.label.clone())
                .on_hover(move |hovered, _, _| on_button.on_button.set(*hovered))
                .on_click(move |_, window, cx| {
                    window.remove_notification1::<Toast>(shown_key.clone(), cx);
                    act(window, cx);
                })
        });
    }
    window.push_notification(notification.autohide(false), cx);
    window
        .spawn(cx, async move |cx| {
            let mut left = time;
            while !left.is_zero() {
                cx.background_executor().timer(TICK).await;
                if pointer.closed.get() {
                    return;
                }
                if !pointer.on_toast() {
                    left = left.saturating_sub(TICK);
                }
            }
            cx.update(|window, cx| {
                let current = cx.default_global::<ShownToasts>().latest.get(&key) == Some(&number);
                if current {
                    cx.default_global::<ShownToasts>().latest.remove(&key);
                    window.remove_notification1::<Toast>(key, cx);
                }
            })
            .ok();
        })
        .detach();
}

/// Takes away the toasts about `topics`, such as those of an editor that closed.
pub fn dismiss(topics: &[Topic], window: &mut Window, cx: &mut App) {
    for topic in topics {
        let key = topic.key();
        cx.default_global::<ShownToasts>().latest.remove(&key);
        window.remove_notification1::<Toast>(key, cx);
    }
}

/// "Show in Finder", in the file manager's name on each platform.
pub fn show_file_label() -> std::borrow::Cow<'static, str> {
    if cfg!(target_os = "macos") {
        tr("Show in Finder")
    } else if cfg!(target_os = "windows") {
        tr("Show in Explorer")
    } else {
        tr("Show in folder")
    }
}

/// Shows a failure as an error toast, its first letter capitalized.
pub fn show_failure(message: &str, window: &mut Window, cx: &mut App) {
    let mut chars = message.chars();
    let text = chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    });
    toast(&Topic::Failure, Notification::error(text), None, window, cx);
}

/// Says that `file` was written, with a button that shows it in the file manager.
pub fn show_downloaded(file: PathBuf, window: &mut Window, cx: &mut App) {
    let name = file
        .file_name()
        .map_or_default(|name| name.to_string_lossy().into_owned());
    toast(
        &Topic::File,
        Notification::success(name).title(tr("Downloaded")),
        Some(ToastAction::new(show_file_label(), move |_, cx| {
            cx.reveal_path(&file);
        })),
        window,
        cx,
    );
}
