//! The interface tour: the first time a resume opens after the onboarding, the parts of the
//! editor one after another, each outlined, with what it does. It can be skipped, does not come
//! back on its own, and starts again from Help.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Anchor, AnyElement, App, Bounds, Context, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, Styled, Window, anchored, canvas, deferred, div, point, px,
};
use rg_i18n::{tr, trf};

use super::Editor;
use crate::commands::{EndTour, NextStep, PreviousStep, TakeTour};
use crate::data::AppData;
use crate::keymap;

/// The width of the tour's card.
const CARD_WIDTH: f32 = 300.;
/// The distance between the card and the part it tells about.
const CARD_GAP: f32 = 8.;
/// How far a control's ring stands off its edge.
const RING_GAP: f32 = 3.;

/// A part of the editor the tour shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TourTarget {
    /// The outline.
    Outline,
    /// The page on the desk.
    Page,
    /// The language chip.
    Language,
    /// The inspector.
    Inspector,
    /// The search in the title bar.
    Search,
    /// The export button.
    Export,
}

/// The steps in order.
const STEPS: [TourTarget; 6] = [
    TourTarget::Outline,
    TourTarget::Page,
    TourTarget::Language,
    TourTarget::Inspector,
    TourTarget::Search,
    TourTarget::Export,
];

/// Where the tour is.
#[derive(Default)]
pub struct Tour {
    step: Option<usize>,
    /// Where each part was drawn last.
    placed: Rc<RefCell<HashMap<TourTarget, Bounds<Pixels>>>>,
}

impl Tour {
    /// The step that shows, from 0, while the tour runs.
    pub fn step(&self) -> Option<usize> {
        self.step
    }

    fn target(&self) -> Option<TourTarget> {
        self.step.and_then(|step| STEPS.get(step).copied())
    }
}

impl Editor {
    /// Whether the tour starts by itself: the onboarding is done and the tour never showed.
    pub(super) fn tour_due(cx: &App) -> bool {
        let settings = cx.global::<AppData>().settings();
        settings.onboarding_completed && !settings.interface_tour_shown
    }

    /// Starts the tour at its first step, with both panels shown. It will not start by itself
    /// again.
    pub fn start_tour(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.outline_shown = true;
        self.inspector_shown = true;
        self.previewing = false;
        self.tour.step = Some(0);
        let kept = cx
            .global::<AppData>()
            .change_settings(|settings| settings.interface_tour_shown = true);
        if let Err(error) = kept {
            crate::notices::show_failure(&error.to_string(), window, cx);
        }
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// The tour's state.
    pub fn tour(&self) -> &Tour {
        &self.tour
    }

    pub(super) fn take_tour(&mut self, _: &TakeTour, window: &mut Window, cx: &mut Context<Self>) {
        self.start_tour(window, cx);
    }

    pub(super) fn next_step(&mut self, _: &NextStep, _: &mut Window, cx: &mut Context<Self>) {
        self.tour.step = self
            .tour
            .step
            .map(|step| step + 1)
            .filter(|step| *step < STEPS.len());
        cx.notify();
    }

    pub(super) fn previous_step(
        &mut self,
        _: &PreviousStep,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(step) = &mut self.tour.step {
            *step = step.saturating_sub(1);
        }
        cx.notify();
    }

    pub(super) fn end_tour(&mut self, _: &EndTour, _: &mut Window, cx: &mut Context<Self>) {
        self.tour.step = None;
        cx.notify();
    }
}

/// `element`, outlined while the tour tells about `target`; its place is noted for the card
/// while the tour runs.
pub(super) fn mark(
    editor: &Editor,
    target: TourTarget,
    element: impl IntoElement,
    cx: &App,
) -> AnyElement {
    if editor.tour.step.is_none() {
        return element.into_any_element();
    }
    let placed = Rc::clone(&editor.tour.placed);
    let shown = editor.tour.target() == Some(target);
    // A panel fills its place; a button keeps its own size.
    let inset = matches!(
        target,
        TourTarget::Outline | TourTarget::Page | TourTarget::Inspector
    );
    div()
        .relative()
        .when(inset, Styled::size_full)
        .child(element)
        .child(
            canvas(
                move |bounds, _, _| {
                    placed.borrow_mut().insert(target, bounds);
                },
                |_, (), _, _| {},
            )
            .absolute()
            .size_full(),
        )
        .children(shown.then(|| {
            // A panel's ring sits inside its edge; a control's stands off it, so it shows
            // around a button of the ring's own color too.
            let gap = if inset { px(0.) } else { px(-RING_GAP) };
            div()
                .absolute()
                .top(gap)
                .left(gap)
                .right(gap)
                .bottom(gap)
                .rounded(cx.theme().radius - gap)
                .border_2()
                .border_color(cx.theme().ring)
        }))
        .into_any_element()
}

/// The card of the step that shows, next to its part of the editor.
pub(super) fn card(editor: &Editor, cx: &mut Context<Editor>) -> Option<AnyElement> {
    let step = editor.tour.step?;
    let target = editor.tour.target()?;
    let bounds = *editor.tour.placed.borrow().get(&target)?;
    let (title, body) = texts(target, cx);
    let last = step + 1 == STEPS.len();
    let gap = px(CARD_GAP);
    let (anchor, corner, offset) = match target {
        TourTarget::Outline => (Anchor::TopLeft, Anchor::TopRight, point(gap, px(0.))),
        TourTarget::Page => (
            Anchor::TopCenter,
            Anchor::TopCenter,
            point(px(0.), gap * 3.),
        ),
        TourTarget::Language => (Anchor::TopLeft, Anchor::BottomLeft, point(px(0.), gap)),
        TourTarget::Inspector => (Anchor::TopRight, Anchor::TopLeft, point(-gap, px(0.))),
        TourTarget::Search => (Anchor::TopCenter, Anchor::BottomCenter, point(px(0.), gap)),
        TourTarget::Export => (Anchor::TopRight, Anchor::BottomRight, point(px(0.), gap)),
    };
    let card = v_flex()
        .id("tour")
        .w(px(CARD_WIDTH))
        .p_3()
        .gap_2()
        .bg(cx.theme().popover)
        .text_color(cx.theme().popover_foreground)
        .border_1()
        .border_color(cx.theme().border)
        .rounded(cx.theme().radius_lg)
        .shadow_lg()
        .occlude()
        .child(
            h_flex()
                .justify_between()
                .items_start()
                .gap_2()
                .child(rg_ui::title(title))
                .child(
                    Button::new("tour-skip")
                        .ghost()
                        .xsmall()
                        .icon(IconName::X)
                        .tooltip(tr("Skip the tour"))
                        .on_click(cx.listener(|editor, _, window, cx| {
                            editor.end_tour(&EndTour, window, cx);
                        })),
                ),
        )
        .child(div().text_sm().child(body))
        .child(
            h_flex()
                .pt_1()
                .justify_between()
                .items_center()
                .child(
                    Button::new("tour-back")
                        .outline()
                        .small()
                        .label(tr("Back"))
                        .disabled(step == 0)
                        .on_click(cx.listener(|editor, _, window, cx| {
                            editor.previous_step(&PreviousStep, window, cx);
                        })),
                )
                .child(
                    h_flex()
                        .gap_3()
                        .items_center()
                        .child(rg_ui::caption(
                            trf(
                                "{step} of {count}",
                                &[("step", &(step + 1)), ("count", &STEPS.len())],
                            ),
                            cx,
                        ))
                        .child(
                            Button::new("tour-next")
                                .primary()
                                .small()
                                .label(if last { tr("Done") } else { tr("Next") })
                                .on_click(cx.listener(|editor, _, window, cx| {
                                    editor.next_step(&NextStep, window, cx);
                                })),
                        ),
                ),
        );
    Some(
        deferred(
            anchored()
                .anchor(anchor)
                .attach(bounds, corner)
                .offset(offset)
                .snap_to_window_with_margin(gap)
                .child(card),
        )
        .with_priority(1)
        .into_any_element(),
    )
}

/// The title and the text of a step.
fn texts(target: TourTarget, cx: &App) -> (String, String) {
    match target {
        TourTarget::Outline => (
            tr("Your resume, part by part").into_owned(),
            tr("Every section is listed here. Click one to jump to it on the page. Drag the grip to reorder. Versions are at the bottom: one resume, one version per job.").into_owned(),
        ),
        TourTarget::Page => (
            tr("Edit right on the page").into_owned(),
            trf(
                "Click any text to change it. Hover a block for its controls: add, move or hide it. {undo} undoes anything.",
                &[("undo", &keys_of("undo", cx))],
            ),
        ),
        TourTarget::Language => (
            tr("One resume, several languages").into_owned(),
            tr("Switch the language you edit here. Every language shares the same versions and layout.").into_owned(),
        ),
        TourTarget::Inspector => (
            tr("Design, content, check").into_owned(),
            tr("Design sets the theme, page size and accent of this version. Content edits what you selected. Check scores the version the way screening tools read it.").into_owned(),
        ),
        TourTarget::Search => (
            tr("Everything from the keyboard").into_owned(),
            trf(
                "Press {search} to jump to a section, run a command or open a setting.",
                &[("search", &keys_of("search", cx))],
            ),
        ),
        TourTarget::Export => (
            tr("Export when you're ready").into_owned(),
            tr("The PDF matches the page exactly. Only real errors, like a missing name, stop the export.").into_owned(),
        ),
    }
}

/// The keys of the command `id` as the platform writes them.
fn keys_of(id: &str, cx: &App) -> String {
    let overrides = cx.global::<AppData>().settings().keyboard.overrides;
    crate::commands::commands()
        .iter()
        .find(|command| command.id == id)
        .and_then(|command| {
            keymap::keys_in_force(command, &overrides)
                .into_iter()
                .next()
        })
        .and_then(|keys| keymap::keystroke(&keys))
        .map_or_else(String::new, |keystroke| Kbd::format(&keystroke))
}
