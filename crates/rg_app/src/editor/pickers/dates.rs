//! The dates of an entry: a month and a year picked from lists for the start and for the end,
//! or the present for the end. Every pick is stored at once, so nothing that is not a date can
//! be entered; an end picked before the start takes the start along, and the other way round.

use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable, IntoElement, ParentElement as _,
    Render, SharedString, Styled as _, Subscription, WeakEntity, Window, div, px,
};
use rg_i18n::tr;
use rg_model::{DateEnd, DateInput, DateRange, NodeId, PartialDate};
use rg_session::{DateField, Intent, Session, short_month_name, year_choices};

use super::super::Editor;
use crate::editor::inspector::Choice;

/// The width of the year list.
const YEAR_WIDTH: f32 = 96.;

/// The months a date can have, and none.
type Months = Vec<Choice<Option<u8>>>;
/// The years a date can have, and none, which leaves that end without a date.
type Years = Vec<Choice<Option<u16>>>;

/// The month and the year of the start or the end.
struct DateFields {
    field: DateField,
    month: Entity<SelectState<Months>>,
    year: Entity<SelectState<Years>>,
}

impl DateFields {
    /// The date the lists show: none without a year.
    fn picked(&self, cx: &App) -> Option<DateInput> {
        let year = self.year.read(cx).selected_value().copied().flatten()?;
        let month = self.month.read(cx).selected_value().copied().flatten();
        Some(DateInput::Date(PartialDate { year, month }))
    }

    /// Whether a year is picked, which the month needs.
    fn has_year(&self, cx: &App) -> bool {
        self.year
            .read(cx)
            .selected_value()
            .copied()
            .flatten()
            .is_some()
    }

    /// Shows `date` with `years` to pick from.
    fn show(&self, date: Option<PartialDate>, years: Years, window: &mut Window, cx: &mut App) {
        self.year.update(cx, |select, cx| {
            select.set_items(years, window, cx);
            select.set_selected_value(&date.map(|date| date.year), window, cx);
        });
        self.month.update(cx, |select, cx| {
            select.set_selected_value(&date.and_then(|date| date.month), window, cx);
        });
    }
}

/// The dates popover of one entry.
pub struct DatesPicker {
    editor: WeakEntity<Editor>,
    entry: NodeId,
    /// The year it is now, which the lists of years are counted from.
    this_year: u16,
    start: DateFields,
    end: DateFields,
    _subscriptions: Vec<Subscription>,
}

impl DatesPicker {
    /// The popover for the dates of `entry` as `session` holds them.
    pub fn new(
        editor: WeakEntity<Editor>,
        entry: NodeId,
        session: &Session,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let start = date_fields(DateField::Start, window, cx);
        let end = date_fields(DateField::End, window, cx);
        let mut subscriptions = Vec::new();
        for fields in [&start, &end] {
            let field = fields.field;
            subscriptions.push(cx.subscribe_in(
                &fields.month,
                window,
                move |picker, _, _: &SelectEvent<Months>, window, cx| {
                    picker.picked(field, window, cx);
                },
            ));
            subscriptions.push(cx.subscribe_in(
                &fields.year,
                window,
                move |picker, _, _: &SelectEvent<Years>, window, cx| {
                    picker.picked(field, window, cx);
                },
            ));
        }
        let picker = Self {
            editor,
            entry,
            this_year: session.today().year,
            start,
            end,
            _subscriptions: subscriptions,
        };
        if let Ok(dates) = session.entry_dates(&picker.entry) {
            picker.show_dates(dates, window, cx);
        }
        picker
    }

    fn fields(&self, field: DateField) -> &DateFields {
        match field {
            DateField::Start => &self.start,
            DateField::End => &self.end,
        }
    }

    /// The dates as the editor's session holds them now.
    fn stored(&self, cx: &App) -> Option<DateRange> {
        let editor = self.editor.upgrade()?;
        editor.read(cx).session().entry_dates(&self.entry).ok()
    }

    /// Shows `dates`; the end offers no year before the start's.
    fn show_dates(&self, dates: DateRange, window: &mut Window, cx: &mut App) {
        let end = match dates.end {
            DateEnd::Date(date) => Some(date),
            DateEnd::None | DateEnd::Present => None,
        };
        let start_year = dates.start.map(|date| date.year);
        let start_years = years(year_choices(self.this_year, start_year, None));
        let end_years = years(year_choices(
            self.this_year,
            end.map(|date| date.year),
            start_year,
        ));
        self.start.show(dates.start, start_years, window, cx);
        self.end.show(end, end_years, window, cx);
    }

    /// A month or a year was picked for `field`: the date is stored, and both ends show what
    /// was stored, as the other end may have followed.
    fn picked(&mut self, field: DateField, window: &mut Window, cx: &mut Context<Self>) {
        let date = self.fields(field).picked(cx);
        self.store(field, date, window, cx);
    }

    /// Stores `date` for `field` and shows the dates as stored.
    fn store(
        &mut self,
        field: DateField,
        date: Option<DateInput>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let intent = Intent::SetDate {
            entry: self.entry.clone(),
            field,
            date,
        };
        self.editor
            .update(cx, |editor, cx| editor.apply(intent, window, cx))
            .ok();
        if let Some(dates) = self.stored(cx) {
            self.show_dates(dates, window, cx);
        }
        cx.notify();
    }

    /// Whether the end is the present.
    fn is_present(&self, cx: &App) -> bool {
        self.stored(cx)
            .is_some_and(|dates| dates.end == DateEnd::Present)
    }

    /// Makes the end the present, or no end.
    fn set_present(&mut self, present: bool, window: &mut Window, cx: &mut Context<Self>) {
        let date = present.then_some(DateInput::Present);
        self.store(DateField::End, date, window, cx);
    }

    /// The heading, the month and the year of `field`.
    fn render_end(&self, field: DateField, disabled: bool, cx: &Context<Self>) -> impl IntoElement {
        let fields = self.fields(field);
        let no_year = !fields.has_year(cx);
        v_flex()
            .gap_2()
            .child(rg_ui::heading(
                match field {
                    DateField::Start => tr("Start"),
                    DateField::End => tr("End"),
                },
                cx,
            ))
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        div().flex_1().child(
                            Select::new(&fields.month)
                                .small()
                                .disabled(disabled || no_year),
                        ),
                    )
                    .child(
                        div()
                            .w(px(YEAR_WIDTH))
                            .child(Select::new(&fields.year).small().disabled(disabled)),
                    ),
            )
    }
}

/// The list of `years`, after the choice of no date.
fn years(years: Vec<u16>) -> Years {
    std::iter::once(Choice::new(None, tr("No date")))
        .chain(
            years
                .into_iter()
                .map(|year| Choice::new(Some(year), year.to_string())),
        )
        .collect()
}

/// The month list and the year list of `field`.
fn date_fields(field: DateField, window: &mut Window, cx: &mut Context<DatesPicker>) -> DateFields {
    let months: Months = std::iter::once(Choice::new(None, tr("No month")))
        .chain((1..=12).map(|month| Choice::new(Some(month), short_month_name(month))))
        .collect();
    DateFields {
        field,
        month: cx.new(|cx| SelectState::new(months, None, window, cx)),
        year: cx.new(|cx| SelectState::new(years(Vec::new()), None, window, cx)),
    }
}

impl Focusable for DatesPicker {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.start.year.focus_handle(cx)
    }
}

impl Render for DatesPicker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let present = self.is_present(cx);
        v_flex()
            .gap_3()
            .child(self.render_end(DateField::Start, false, cx))
            .child(self.render_end(DateField::End, present, cx))
            .child(
                Checkbox::new("dates-present")
                    .small()
                    .checked(present)
                    .label(SharedString::from(tr("Present").into_owned()))
                    .on_click(cx.listener(|picker, checked: &bool, window, cx| {
                        picker.set_present(*checked, window, cx);
                    })),
            )
    }
}
