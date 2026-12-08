//! The editor: the title bar with the way back and where the resume is, and its page on the
//! desk.

use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::component::breadcrumb::{Breadcrumb, BreadcrumbItem};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, TitleBar, h_flex, v_flex};
use gpui_kit::{
    App, Context, EventEmitter, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, Window, div,
};
use rg_i18n::tr;
use rg_model::NodeId;
use rg_scene::Page;

use crate::data::AppData;

/// The page's zoom: its size on a screen of 96 pixels per inch.
const ZOOM: f32 = 96. / 72.;

/// Something the editor asks the window to do.
pub enum EditorEvent {
    /// Go back to the library.
    Back,
}

/// An open resume.
pub struct Editor {
    resume: String,
    version: String,
    page: Option<Arc<Page>>,
    problem: Option<String>,
}

impl EventEmitter<EditorEvent> for Editor {}

impl Editor {
    /// Opens the resume `id` at its first version.
    pub fn open(id: &NodeId, cx: &App) -> Self {
        match cx.global::<AppData>().workspace().open_session(id) {
            Ok(mut session) => {
                let resume = session.resume().name.clone();
                let version = session
                    .resume()
                    .versions
                    .iter()
                    .find(|version| &version.id == session.version())
                    .map_or_default(|version| version.name.clone());
                let page = session.page().document.pages.first().cloned().map(Arc::new);
                Self {
                    resume,
                    version,
                    page,
                    problem: None,
                }
            }
            Err(error) => Self {
                resume: String::new(),
                version: String::new(),
                page: None,
                problem: Some(error.to_string()),
            },
        }
    }

    /// The resume's name and the version's, as the breadcrumb shows them.
    pub fn location(&self) -> (&str, &str) {
        (&self.resume, &self.version)
    }
}

impl Render for Editor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let back = Button::new("back")
            .ghost()
            .small()
            .icon(IconName::ChevronLeft)
            .tooltip(tr("Library"))
            .on_click(cx.listener(|_, _, _, cx| cx.emit(EditorEvent::Back)));
        let title_bar = TitleBar::new().child(
            h_flex()
                .w_full()
                .pr_3()
                .gap_2()
                .items_center()
                .child(back)
                .child(
                    Breadcrumb::new()
                        .child(BreadcrumbItem::new(self.resume.clone()))
                        .child(BreadcrumbItem::new(self.version.clone())),
                ),
        );
        let desk = v_flex()
            .id("desk")
            .flex_1()
            .min_h_0()
            .w_full()
            .items_center()
            .py_6()
            .bg(cx.theme().background)
            .overflow_y_scroll();
        let desk = match (&self.page, &self.problem) {
            (Some(page), _) => desk.child(rg_page::page_view(page.clone(), ZOOM)),
            (None, Some(problem)) => {
                desk.child(div().px_6().child(rg_ui::problem(problem.clone(), cx)))
            }
            (None, None) => desk,
        };
        v_flex().size_full().child(title_bar).child(desk)
    }
}
