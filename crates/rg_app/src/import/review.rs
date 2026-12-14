//! "Review what we found": the rows of a draft with what the importer was unsure about and a
//! way to settle each doubt, beside the page the resume would get.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::component::alert::Alert;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::DialogFooter;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt, WindowExt as _, h_flex,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, TestSupportExt as _, Window, canvas, div, px,
};
use rg_i18n::{tr, trn};
use rg_model::NodeId;
use rg_scene::{Images, Page};
use rg_session::{
    Doubt, DoubtId, DoubtKind, PendingImport, Resolution, Result, ReviewItem, ReviewSection,
    ReviewStatus, dates_text, review_summary,
};

use crate::data::AppData;
use crate::editor::{section_icon, section_kind_name};
use crate::library::{Library, LibraryEvent};
use crate::notices::show_failure;

/// The width of the review dialog.
const DIALOG_WIDTH: f32 = 760.;
/// The height of both panes.
const PANE_HEIGHT: f32 = 396.;
/// The width of the page preview.
const PREVIEW_WIDTH: f32 = 280.;
/// The width of a row's label.
const LABEL_WIDTH: f32 = 96.;
/// The width of a date field of a fix.
const DATE_WIDTH: f32 = 120.;
/// How many skills a proposed group's tag names before "...".
const SKILLS_SHOWN: usize = 4;

/// The two groups of rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Group {
    /// The name, the headline and the contacts.
    Header,
    /// The sections and the notes.
    Sections,
}

/// The fields a doubt is settled with.
enum Fix {
    /// A start and an end typed as on the page.
    Dates {
        start: Entity<InputState>,
        end: Entity<InputState>,
    },
    /// A text: the name.
    Text(Entity<InputState>),
}

/// The review of a pending import.
pub struct ImportReview {
    id: NodeId,
    /// Read just now: Cancel discards the draft. From the library it stays.
    fresh: bool,
    library: Entity<Library>,
    pending: PendingImport,
    page: Option<Arc<Page>>,
    /// The pictures the page shows: the photo the draft brought.
    images: Images,
    closed: BTreeSet<Group>,
    fixes: HashMap<DoubtId, Fix>,
    /// Why the dates typed for a doubt cannot be read.
    problems: HashMap<DoubtId, String>,
    subscriptions: Vec<Subscription>,
}

/// Opens the review of the pending import `id`; `fresh` when it was read just now.
pub fn open_review(
    id: &NodeId,
    fresh: bool,
    library: Entity<Library>,
    window: &mut Window,
    cx: &mut App,
) {
    let pending = match cx.global::<AppData>().workspace().pending_import(id) {
        Ok(pending) => pending,
        Err(error) => {
            show_failure(&error.message(), window, cx);
            return;
        }
    };
    let review = cx.new(|cx| ImportReview::new(pending, fresh, library, window, cx));
    window.open_dialog(cx, move |dialog, _, cx| {
        let shown = review.read(cx);
        let description = shown.description();
        let notes = shown.pending.draft.notes.len();
        let can_create = shown.problems.is_empty();
        let (cancel, cancel_key, create) = (review.clone(), review.clone(), review.clone());
        dialog
            .title(tr("Review what we found"))
            .w(px(DIALOG_WIDTH))
            .on_cancel(move |_, window, cx| {
                cancel_key.update(cx, |review, cx| review.discard_if_fresh(window, cx));
                true
            })
            .child(rg_ui::dialog_body(Some(description.into()), cx).child(review.clone()))
            .footer(
                DialogFooter::new()
                    .child(div().flex_1().min_w_0().children((notes > 0).then(|| {
                        rg_ui::caption(
                            trn(
                                notes as u64,
                                "{count} unmatched line will be kept as a note.",
                                "{count} unmatched lines will be kept as notes.",
                                &[],
                            ),
                            cx,
                        )
                    })))
                    .child(
                        Button::new("review-cancel")
                            .outline()
                            .label(tr("Cancel"))
                            .on_click(move |_, window, cx| {
                                cancel.update(cx, |review, cx| review.discard_if_fresh(window, cx));
                                window.close_dialog(cx);
                            }),
                    )
                    .child(
                        Button::new("review-create")
                            .primary()
                            .label(tr("Create resume"))
                            .disabled(!can_create)
                            .on_click(move |_, window, cx| {
                                create.update(cx, |review, cx| review.create(window, cx));
                            }),
                    ),
            )
    });
}

impl ImportReview {
    fn new(
        pending: PendingImport,
        fresh: bool,
        library: Entity<Library>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut review = Self {
            id: pending.id.clone(),
            fresh,
            library,
            pending,
            page: None,
            images: Images::new(),
            closed: BTreeSet::new(),
            fixes: HashMap::new(),
            problems: HashMap::new(),
            subscriptions: Vec::new(),
        };
        review.show(review.pending.clone(), window, cx);
        review
    }

    /// The draft as it is now.
    pub fn pending(&self) -> &PendingImport {
        &self.pending
    }

    /// Whether the resume can be created now: no dates typed for a doubt are unreadable.
    pub fn can_create(&self) -> bool {
        self.problems.is_empty()
    }

    /// "6 sections, 2 need a look".
    fn description(&self) -> String {
        let review = &self.pending.draft.review;
        let sections = review
            .iter()
            .filter(|item| matches!(item.section, ReviewSection::Section { .. }))
            .count();
        let to_check = review
            .iter()
            .filter(|item| item.status == ReviewStatus::Check)
            .count();
        review_summary(sections, to_check)
    }

    /// Shows `pending`: its page, and fields for the doubts that are new.
    fn show(&mut self, pending: PendingImport, window: &mut Window, cx: &mut Context<Self>) {
        let workspace = cx.global::<AppData>().workspace().clone();
        self.page = workspace
            .pending_import_pages(&pending)
            .into_iter()
            .next()
            .map(Arc::new);
        self.images = pending.images();
        let open: Vec<Doubt> = pending.draft.doubts().cloned().collect();
        self.fixes
            .retain(|id, _| open.iter().any(|doubt| doubt.id == *id));
        self.problems
            .retain(|id, _| open.iter().any(|doubt| doubt.id == *id));
        for doubt in &open {
            if self.fixes.contains_key(&doubt.id) {
                continue;
            }
            if let Some(fix) = self.fix_for(doubt, window, cx) {
                self.fixes.insert(doubt.id, fix);
            }
        }
        self.pending = pending;
        cx.notify();
    }

    /// The fields that settle `doubt`, filled with the importer's suggestion.
    fn fix_for(
        &mut self,
        doubt: &Doubt,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Fix> {
        let id = doubt.id;
        match doubt.kind {
            DoubtKind::AmbiguousDate | DoubtKind::DatesOutOfOrder | DoubtKind::MissingDates => {
                let (start, end) = match &doubt.suggestion {
                    Some(Resolution::SetDates { dates, .. }) => dates_text(dates),
                    _ => (String::new(), String::new()),
                };
                let mut field =
                    |text: String, placeholder: SharedString, cx: &mut Context<Self>| {
                        cx.new(|cx| {
                            InputState::new(window, cx)
                                .default_value(text)
                                .placeholder(placeholder)
                        })
                    };
                // Dates are typed in English whatever the interface language.
                let start = field(start, "Mar 2021".into(), cx);
                let end = field(end, "now".into(), cx);
                for input in [&start, &end] {
                    self.subscriptions
                        .push(cx.subscribe(input, move |review, _, event, cx| {
                            if matches!(event, InputEvent::Change) {
                                review.check_dates(id, cx);
                            }
                        }));
                }
                Some(Fix::Dates { start, end })
            }
            DoubtKind::MissingName => {
                Some(Fix::Text(cx.new(|cx| {
                    InputState::new(window, cx).placeholder("Jane Doe")
                })))
            }
            DoubtKind::GroupedSkills | DoubtKind::UnmatchedLine => None,
        }
    }

    /// Reads the dates typed for the doubt `id` and keeps why they cannot be read.
    fn check_dates(&mut self, id: DoubtId, cx: &mut Context<Self>) {
        let Some(Fix::Dates { start, end }) = self.fixes.get(&id) else {
            return;
        };
        let (start, end) = (start.read(cx).value(), end.read(cx).value());
        let checked = cx
            .global::<AppData>()
            .workspace()
            .check_typed_dates(&start, &end);
        match checked {
            Ok(()) => self.problems.remove(&id),
            Err(problem) => self.problems.insert(id, problem.message()),
        };
        cx.notify();
    }

    /// Settles the doubt `id` with what its fields hold, or with the importer's suggestion.
    fn confirm(&mut self, id: DoubtId, window: &mut Window, cx: &mut Context<Self>) {
        let workspace = cx.global::<AppData>().workspace().clone();
        let settled: Result<PendingImport> = match self.fixes.get(&id) {
            Some(Fix::Dates { start, end }) => {
                let (start, end) = (start.read(cx).value(), end.read(cx).value());
                workspace.resolve_doubt_dates(&self.id, id, &start, &end)
            }
            Some(Fix::Text(input)) => {
                let value = input.read(cx).value();
                workspace.resolve_doubt_text(&self.id, id, &value)
            }
            None => workspace.confirm_doubt(&self.id, id),
        };
        match settled {
            Ok(pending) => self.show(pending, window, cx),
            Err(rg_session::SessionError::Dates(problem)) => {
                self.problems.insert(id, problem.message());
                cx.notify();
            }
            Err(error) => show_failure(&error.message(), window, cx),
        }
    }

    /// Drops the `index`-th group proposed for the doubt `id`.
    fn remove_group(
        &mut self,
        id: DoubtId,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let workspace = cx.global::<AppData>().workspace().clone();
        match workspace.remove_proposed_group(&self.id, id, index) {
            Ok(pending) => self.show(pending, window, cx),
            Err(error) => show_failure(&error.message(), window, cx),
        }
    }

    /// Makes the resume and opens it in the editor.
    fn create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_create() {
            return;
        }
        let workspace = cx.global::<AppData>().workspace().clone();
        match workspace.create_from_import(&self.id) {
            Ok(resume) => {
                self.fresh = false;
                window.close_dialog(cx);
                self.library.update(cx, |library, cx| {
                    library.reload(cx);
                    cx.emit(LibraryEvent::Open(resume));
                });
            }
            Err(error) => show_failure(&error.message(), window, cx),
        }
    }

    /// Discards the draft when it was read just now; one waiting in the library stays.
    fn discard_if_fresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.fresh {
            return;
        }
        self.fresh = false;
        let workspace = cx.global::<AppData>().workspace().clone();
        if let Err(error) = workspace.discard_import(&self.id) {
            show_failure(&error.message(), window, cx);
        }
        self.library.update(cx, Library::reload);
    }

    /// The rows of `group`, under a heading that folds them.
    fn group(&self, group: Group, items: &[&ReviewItem], cx: &mut Context<Self>) -> AnyElement {
        let closed = self.closed.contains(&group);
        let (id, title) = match group {
            Group::Header => ("review-group-header", tr("Header")),
            Group::Sections => ("review-group-sections", tr("Sections")),
        };
        let heading = h_flex()
            .id(id)
            .w_full()
            .gap_2()
            .px_3()
            .py_2()
            .items_center()
            .cursor_pointer()
            .on_click(cx.listener(move |review, _, _, cx| {
                if !review.closed.remove(&group) {
                    review.closed.insert(group);
                }
                cx.notify();
            }))
            .child(
                Icon::new(if closed {
                    IconName::ChevronRight
                } else {
                    IconName::ChevronDown
                })
                .small()
                .text_color(cx.theme().muted_foreground),
            )
            .child(div().font_medium().child(title));
        let mut shown = v_flex().w_full().child(heading);
        if !closed {
            shown = shown.child(
                v_flex().w_full().gap_3().px_3().pb_3().children(
                    items
                        .iter()
                        .enumerate()
                        .map(|(index, item)| self.row(group, index, item, cx)),
                ),
            );
        }
        shown.into_any_element()
    }

    /// One row: what it is, what was read, and the doubts with their fixes.
    fn row(
        &self,
        group: Group,
        index: usize,
        item: &ReviewItem,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (icon, label) = match &item.section {
            ReviewSection::Name => (IconName::User, tr("Name").into_owned()),
            ReviewSection::Headline => (IconName::Type, tr("Headline").into_owned()),
            ReviewSection::Contacts => (IconName::AtSign, tr("Contacts").into_owned()),
            ReviewSection::Section { kind, .. } => (section_icon(*kind), section_kind_name(*kind)),
            ReviewSection::Notes => (IconName::StickyNote, tr("Notes").into_owned()),
        };
        let check = item.status == ReviewStatus::Check;
        let line = h_flex()
            .id(SharedString::from(format!(
                "review-row-{}-{index}",
                group as u8
            )))
            .w_full()
            .gap_2()
            .items_center()
            .child(
                Icon::new(icon)
                    .small()
                    .flex_none()
                    .text_color(cx.theme().muted_foreground),
            )
            .child(
                div()
                    .w(px(LABEL_WIDTH))
                    .flex_none()
                    .text_color(cx.theme().muted_foreground)
                    .child(label),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .when(check, StyledExt::font_medium)
                    .child(item.summary.clone()),
            )
            .children(check.then(|| {
                Icon::new(IconName::TriangleAlert)
                    .small()
                    .flex_none()
                    .text_color(cx.theme().warning)
            }));
        v_flex()
            .w_full()
            .gap_2()
            .child(line)
            .children(
                item.doubts
                    .iter()
                    .filter(|doubt| doubt.needs_check())
                    .map(|doubt| self.doubt(doubt, cx)),
            )
            .into_any_element()
    }

    /// A doubt: the question, what the importer did, and the fields that settle it.
    fn doubt(&self, doubt: &Doubt, cx: &mut Context<Self>) -> AnyElement {
        let id = doubt.id;
        let problem = self.problems.get(&id).cloned();
        let confirm = Button::new(SharedString::from(format!("doubt-confirm-{}", id.0)))
            .outline()
            .small()
            .label(tr("Confirm"))
            .disabled(problem.is_some())
            .on_click(cx.listener(move |review, _, window, cx| review.confirm(id, window, cx)));
        let fields: AnyElement = match (self.fixes.get(&id), &doubt.suggestion) {
            (Some(Fix::Dates { start, end }), _) => h_flex()
                .gap_2()
                .items_end()
                .child(labelled(
                    tr("Start date"),
                    div()
                        .id(SharedString::from(format!("doubt-start-{}", id.0)))
                        .child(Input::new(start).small())
                        .test_support(),
                    cx,
                ))
                .child(labelled(
                    tr("End date"),
                    div()
                        .id(SharedString::from(format!("doubt-end-{}", id.0)))
                        .child(Input::new(end).small())
                        .test_support(),
                    cx,
                ))
                .child(confirm)
                .into_any_element(),
            (Some(Fix::Text(input)), _) => h_flex()
                .gap_2()
                .items_end()
                .child(
                    labelled(
                        tr("Name"),
                        div()
                            .id(SharedString::from(format!("doubt-text-{}", id.0)))
                            .child(Input::new(input).small())
                            .test_support(),
                        cx,
                    )
                    .w(px(2. * DATE_WIDTH)),
                )
                .child(confirm)
                .into_any_element(),
            (None, Some(Resolution::GroupSkills { groups, .. })) => h_flex()
                .flex_wrap()
                .gap_2()
                .items_center()
                .children(groups.iter().enumerate().map(|(index, group)| {
                    let skills = group
                        .skills
                        .iter()
                        .take(SKILLS_SHOWN)
                        .cloned()
                        .collect::<Vec<_>>();
                    let more = if group.skills.len() > SKILLS_SHOWN {
                        ", ..."
                    } else {
                        ""
                    };
                    let text = if group.label.is_empty() {
                        format!("{}{more}", skills.join(", "))
                    } else {
                        format!("{}: {}{more}", group.label, skills.join(", "))
                    };
                    Tag::secondary().small().child(
                        h_flex().gap_1().items_center().child(text).child(
                            Button::new(SharedString::from(format!(
                                "doubt-group-remove-{}-{index}",
                                id.0
                            )))
                            .ghost()
                            .xsmall()
                            .icon(IconName::X)
                            .tooltip(tr("Remove"))
                            .on_click(cx.listener(
                                move |review, _, window, cx| {
                                    review.remove_group(id, index, window, cx);
                                },
                            )),
                        ),
                    )
                }))
                .child(confirm)
                .into_any_element(),
            _ => confirm.into_any_element(),
        };
        v_flex()
            .w_full()
            .gap_2()
            .pl(px(LABEL_WIDTH + 24.))
            .child(rg_ui::caption(doubt.message.clone(), cx))
            .children((!doubt.detail.is_empty()).then(|| rg_ui::caption(doubt.detail.clone(), cx)))
            .child(fields)
            .children(
                problem.map(|problem| div().text_xs().text_color(cx.theme().danger).child(problem)),
            )
            .into_any_element()
    }
}

/// A field with its label above it, as wide as a date.
fn labelled(label: impl Into<SharedString>, field: impl IntoElement, cx: &App) -> gpui_kit::Div {
    v_flex()
        .w(px(DATE_WIDTH))
        .gap_1()
        .child(rg_ui::caption(label, cx))
        .child(field)
}

impl Render for ImportReview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let review = self.pending.draft.review.clone();
        let header: Vec<&ReviewItem> = review
            .iter()
            .filter(|item| {
                matches!(
                    item.section,
                    ReviewSection::Name | ReviewSection::Headline | ReviewSection::Contacts
                )
            })
            .collect();
        let sections: Vec<&ReviewItem> = review
            .iter()
            .filter(|item| {
                matches!(
                    item.section,
                    ReviewSection::Section { .. } | ReviewSection::Notes
                )
            })
            .collect();
        let list = rg_ui::card(cx)
            .id("review-list")
            .flex_1()
            .min_w_0()
            .h(px(PANE_HEIGHT))
            .overflow_y_scroll()
            .child(
                v_flex()
                    .w_full()
                    .py_1()
                    .child(self.group(Group::Header, &header, cx))
                    .child(div().h_px().w_full().bg(cx.theme().border))
                    .child(self.group(Group::Sections, &sections, cx)),
            );
        let page = self.page.clone();
        let images = self.images.clone();
        let preview = div()
            .flex_none()
            .w(px(PREVIEW_WIDTH))
            .h(px(PANE_HEIGHT))
            .overflow_hidden()
            .rounded(cx.theme().radius_lg)
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().muted)
            .children(page.map(|page| {
                let zoom = PREVIEW_WIDTH / page.size.width;
                canvas(
                    |_, _, _| {},
                    move |bounds, (), window, cx| {
                        rg_page::paint_page(&page, &images, bounds.origin, zoom, window, cx);
                    },
                )
                .size_full()
            }));
        // A PDF larger than reading allows was read only so far: what is missing is not a doubt
        // of any row, so the review says it above them.
        let cut_short = self.pending.draft.stats.cut_short.then(|| {
            Alert::warning(
                "import-cut-short",
                tr("This PDF is too large to read whole, so the text stops early. Check what is missing before you create the resume.")
                    .into_owned(),
            )
            .small()
        });
        v_flex().w_full().gap_3().children(cut_short).child(
            h_flex()
                .w_full()
                .gap_4()
                .items_start()
                .child(list)
                .child(preview),
        )
    }
}
