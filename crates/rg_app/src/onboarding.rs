//! The first start: how to begin, then two defaults.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::form::{field, v_form};
use gpui_kit::component::searchable_list::SearchableListItem;
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::component::stepper::{Stepper, StepperItem};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{IndexPath, Sizable as _, TitleBar, h_flex, v_flex};
use gpui_kit::{
    AppContext as _, Context, Entity, EventEmitter, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Subscription, Window, div, px,
};
use rg_i18n::{tr, trf};
use rg_model::PageSize;
use rg_session::{paper_size_for_region, phone_region_choices};

use crate::data::AppData;
use crate::notices::show_failure;

/// The width of the onboarding's column.
const COLUMN_WIDTH: f32 = 440.;

/// How the person wants to begin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start {
    /// Read a resume that exists.
    Import,
    /// Let an agent write it.
    Agent,
    /// A blank resume in the editor.
    Blank,
}

/// The onboarding is over.
pub enum OnboardingEvent {
    /// The defaults are saved; begin as chosen, or show the library when it was skipped.
    Done(Option<Start>),
}

/// A phone region of the select: empty code for "from your system".
#[derive(Debug, Clone, PartialEq)]
pub struct RegionChoice {
    /// The region's code, empty for the system's.
    pub code: SharedString,
    /// What the select shows.
    pub label: SharedString,
}

impl SearchableListItem for RegionChoice {
    type Value = SharedString;

    fn title(&self) -> SharedString {
        self.label.clone()
    }

    fn value(&self) -> &SharedString {
        &self.code
    }
}

/// The onboarding's state.
pub struct Onboarding {
    start: Option<Start>,
    paper: PageSize,
    region: Entity<SelectState<Vec<RegionChoice>>>,
    phone_region: Option<String>,
    allow_agents: bool,
    _subscription: Subscription,
}

impl EventEmitter<OnboardingEvent> for Onboarding {}

impl Onboarding {
    /// The first step, with the paper of the system's region.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let system = cx.global::<AppData>().system_region();
        let regions = region_choices(system.as_deref());
        let region = cx.new(|cx| {
            SelectState::new(regions, Some(IndexPath::new(0)), window, cx).searchable(true)
        });
        let subscription = cx.subscribe(&region, |this, _, event, cx| {
            let SelectEvent::Confirm(code) = event;
            this.phone_region = code
                .as_ref()
                .filter(|code| !code.is_empty())
                .map(ToString::to_string);
            cx.notify();
        });
        Self {
            start: None,
            paper: paper_size_for_region(system.as_deref()),
            region,
            phone_region: None,
            allow_agents: false,
            _subscription: subscription,
        }
    }

    /// The step on screen: 0 for how to begin, 1 for the defaults.
    pub fn step(&self) -> usize {
        usize::from(self.start.is_some())
    }

    /// Chooses how to begin and shows the defaults; choosing an agent turns agents on.
    pub fn choose(&mut self, start: Start, cx: &mut Context<Self>) {
        self.start = Some(start);
        self.allow_agents |= start == Start::Agent;
        cx.notify();
    }

    /// Back to how to begin.
    pub fn back(&mut self, cx: &mut Context<Self>) {
        self.start = None;
        cx.notify();
    }

    /// Saves the defaults, marks the onboarding done and adds the examples to an empty library.
    pub fn finish(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (paper, region, agents) = (self.paper, self.phone_region.clone(), self.allow_agents);
        let saved = cx.global::<AppData>().change_settings(|settings| {
            settings.general.paper_size = paper;
            settings.general.phone_region = region;
            settings.agents.server_on |= agents;
            settings.onboarding_completed = true;
        });
        Self::end(saved, self.start, window, cx);
    }

    /// Marks the onboarding done without changing the defaults and adds the examples to an
    /// empty library.
    pub fn skip(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let saved = cx
            .global::<AppData>()
            .change_settings(|settings| settings.onboarding_completed = true);
        Self::end(saved, None, window, cx);
    }

    fn end(
        saved: Result<(), rg_session::SessionError>,
        start: Option<Start>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Without the examples or the saved choice the application still works: say so and go on.
        let added = cx.global::<AppData>().workspace().add_examples_if_empty();
        for problem in [saved.err(), added.err()].into_iter().flatten() {
            show_failure(&problem.to_string(), window, cx);
        }
        cx.emit(OnboardingEvent::Done(start));
    }

    fn start_step(cx: &mut Context<Self>) -> impl IntoElement {
        let choice = |id: &'static str, label, icon, start, primary: bool| {
            let button = Button::new(id).w_full().icon(icon).label(label);
            let button = if primary {
                button.primary()
            } else {
                button.outline()
            };
            button.on_click(cx.listener(move |this, _, _, cx| this.choose(start, cx)))
        };
        v_flex()
            .gap_4()
            .child(rg_ui::title(tr("Bring the resume you already have, or start from scratch")))
            .child(div().child(tr(
                "Write it once, keep a version for every job, and export a PDF that people and screening software both read correctly.",
            )))
            .child(rg_ui::caption(
                trf("Everything stays on {computer}. No account.", &[("computer", &computer())]),
                cx,
            ))
            .child(
                v_flex()
                    .gap_2()
                    .child(choice("start-import", tr("Import a resume"), IconName::FileDown, Start::Import, true))
                    .child(choice("start-agent", tr("Have an agent draft it"), IconName::Bot, Start::Agent, false))
                    .child(choice("start-blank", tr("Start with a blank page"), IconName::FilePlus, Start::Blank, false)),
            )
            .child(
                h_flex().justify_center().child(
                    Button::new("skip")
                        .outline()
                        .label(tr("Skip, open the library"))
                        .on_click(cx.listener(|this, _, window, cx| this.skip(window, cx))),
                ),
            )
    }

    fn defaults_step(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let paper = TabBar::new("paper")
            .segmented()
            .small()
            .selected_index(usize::from(self.paper == PageSize::UsLetter))
            .on_click(cx.listener(|this, index: &usize, _, cx| {
                this.paper = if *index == 1 {
                    PageSize::UsLetter
                } else {
                    PageSize::A4
                };
                cx.notify();
            }))
            .children([
                Tab::new().label("A4").flex_1(),
                Tab::new().label(tr("US Letter")).flex_1(),
            ]);
        let agents = Switch::new("allow-agents")
            .checked(self.allow_agents)
            .accessibility_label(trf(
                "Allow agents on {computer}",
                &[("computer", &computer())],
            ))
            .on_click(cx.listener(|this, on: &bool, _, cx| {
                this.allow_agents = *on;
                cx.notify();
            }));
        v_flex()
            .gap_4()
            .child(
                v_flex()
                    .gap_1()
                    .child(rg_ui::title(tr("Two quick defaults")))
                    .child(rg_ui::caption(tr("Change any of this later in Settings."), cx)),
            )
            .child(
                v_form()
                    .child(field().label(tr("Paper size").into_owned()).child(paper))
                    .child(
                        field()
                            .label(tr("Phone region").into_owned())
                            .child(Select::new(&self.region)),
                    )
                    .child(
                        field()
                            .label(trf("Allow agents on {computer}", &[("computer", &computer())]))
                            .description(
                                tr("Lets tools like Claude Code propose edits. Each one is reviewed by you. Off is fine.")
                                    .into_owned(),
                            )
                            .child(agents),
                    ),
            )
            .child(
                h_flex()
                    .justify_between()
                    .child(
                        Button::new("back")
                            .outline()
                            .label(tr("Back"))
                            .on_click(cx.listener(|this, _, _, cx| this.back(cx))),
                    )
                    .child(
                        Button::new("finish")
                            .primary()
                            .label(tr("Open Resume Generator"))
                            .on_click(cx.listener(|this, _, window, cx| this.finish(window, cx))),
                    ),
            )
    }
}

impl Render for Onboarding {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let step = self.step();
        let content = if step == 0 {
            Self::start_step(cx).into_any_element()
        } else {
            self.defaults_step(cx).into_any_element()
        };
        v_flex().size_full().child(TitleBar::new()).child(
            v_flex()
                .flex_1()
                .items_center()
                .justify_center()
                .gap_6()
                .child(
                    div().w(px(COLUMN_WIDTH)).child(
                        Stepper::new("onboarding-steps")
                            .text_center(true)
                            .selected_index(step)
                            .items([
                                StepperItem::new().child(tr("Start")),
                                StepperItem::new().child(tr("Defaults")),
                            ]),
                    ),
                )
                .child(rg_ui::card(cx).w(px(COLUMN_WIDTH)).p_4().child(content)),
        )
    }
}

/// "this Mac" on a Mac, else "this computer".
pub fn computer() -> String {
    if cfg!(target_os = "macos") {
        tr("this Mac")
    } else {
        tr("this computer")
    }
    .into_owned()
}

/// "From your system" first, naming the system's region when it is known, then every region.
pub fn region_choices(system: Option<&str>) -> Vec<RegionChoice> {
    let regions = phone_region_choices();
    let named = system.and_then(|code| {
        regions
            .iter()
            .find(|region| region.code.eq_ignore_ascii_case(code))
    });
    let first = RegionChoice {
        code: SharedString::default(),
        label: match named {
            Some(region) => trf("{name}, from your system", &[("name", &region.label)]),
            None => tr("From your system").into_owned(),
        }
        .into(),
    };
    std::iter::once(first)
        .chain(regions.iter().map(|region| RegionChoice {
            code: region.code.into(),
            label: region.label.clone().into(),
        }))
        .collect()
}
