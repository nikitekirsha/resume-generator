//! The dates of an entry: for the start and the end a month and a year, or a whole date typed
//! into the year ("mar 21", "3/2021", "now"); the end can be the present. What cannot be
//! stored stays typed, with the reason under it.

use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable, IntoElement, ParentElement as _,
    Render, SharedString, Styled as _, Subscription, WeakEntity, Window, div, px,
};
use rg_i18n::tr;
use rg_model::{DateEnd, NodeId, PartialDate};
use rg_session::{DateField, EntryDates, Intent, Session, date_text, short_month_name};

use super::super::Editor;
use crate::editor::inspector::Choice;

/// The width of the year field.
const YEAR_WIDTH: f32 = 80.;

/// The months a date can have, and none.
type Months = Vec<Choice<Option<u8>>>;

/// The month and the year of the start or the end.
struct DateFields {
    field: DateField,
    month: Entity<SelectState<Months>>,
    year: Entity<InputState>,
    /// The text last sent for this end, so the same text is not sent twice.
    sent: String,
}

impl DateFields {
    /// The text the month and the year make together.
    fn text(&self, cx: &App) -> String {
        let month = self.month.read(cx).selected_value().copied().flatten();
        date_text(month, &self.year.read(cx).value())
    }

    /// Shows `date`, or `typed` when what was typed could not be stored; what they show
    /// counts as sent.
    fn show(
        &mut self,
        date: Option<PartialDate>,
        typed: Option<&str>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let (month, year) = match (typed, date) {
            (Some(typed), _) => (None, typed.to_owned()),
            (None, Some(date)) => (date.month, date.year.to_string()),
            (None, None) => (None, String::new()),
        };
        self.sent = date_text(month, &year);
        self.month.update(cx, |select, cx| {
            select.set_selected_value(&month, window, cx);
        });
        self.year
            .update(cx, |input, cx| input.set_value(year, window, cx));
    }
}

/// The dates popover of one entry.
pub struct DatesPicker {
    editor: WeakEntity<Editor>,
    entry: NodeId,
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
                    picker.month_picked(field, window, cx);
                },
            ));
            subscriptions.push(cx.subscribe_in(
                &fields.year,
                window,
                move |picker, _, event: &InputEvent, window, cx| match event {
                    InputEvent::Change => picker.year_typed(field, window, cx),
                    InputEvent::PressEnter { .. } => picker.send(field, true, window, cx),
                    _ => {}
                },
            ));
        }
        let mut picker = Self {
            editor,
            entry,
            start,
            end,
            _subscriptions: subscriptions,
        };
        if let Ok(dates) = session.entry_dates(&picker.entry) {
            picker.show_dates(&dates, None, window, cx);
        }
        picker
    }

    fn fields(&self, field: DateField) -> &DateFields {
        match field {
            DateField::Start => &self.start,
            DateField::End => &self.end,
        }
    }

    fn fields_mut(&mut self, field: DateField) -> &mut DateFields {
        match field {
            DateField::Start => &mut self.start,
            DateField::End => &mut self.end,
        }
    }

    /// The dates as the editor's session holds them now.
    fn stored(&self, cx: &App) -> Option<EntryDates> {
        let editor = self.editor.upgrade()?;
        editor.read(cx).session().entry_dates(&self.entry).ok()
    }

    /// Shows `dates`, for both ends or only for `only`.
    fn show_dates(
        &mut self,
        dates: &EntryDates,
        only: Option<DateField>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let typed = |field: DateField| {
            dates
                .drafts
                .iter()
                .find(|draft| draft.field == field)
                .map(|draft| draft.text.clone())
        };
        let end = match dates.dates.end {
            DateEnd::Date(date) => Some(date),
            DateEnd::None | DateEnd::Present => None,
        };
        for (field, date) in [(DateField::Start, dates.dates.start), (DateField::End, end)] {
            if only.is_none_or(|only| only == field) {
                self.fields_mut(field)
                    .show(date, typed(field).as_deref(), window, cx);
            }
        }
    }

    /// A month was picked: the date is stored when a year is there.
    fn month_picked(&mut self, field: DateField, window: &mut Window, cx: &mut Context<Self>) {
        if !self.fields(field).year.read(cx).value().trim().is_empty() {
            self.send(field, false, window, cx);
        }
    }

    /// The year field changed: four digits are a year and are stored at once; anything else
    /// waits for Return.
    fn year_typed(&mut self, field: DateField, window: &mut Window, cx: &mut Context<Self>) {
        let year = self.fields(field).year.read(cx).value();
        let year = year.trim();
        if year.len() == 4 && year.bytes().all(|b| b.is_ascii_digit()) {
            self.send(field, false, window, cx);
        }
    }

    /// What is typed for `field` when it changed since it was last sent.
    fn unsent(&self, field: DateField, cx: &App) -> Option<Intent> {
        let text = self.fields(field).text(cx);
        (text != self.fields(field).sent).then(|| Intent::SetDate {
            entry: self.entry.clone(),
            field,
            text,
        })
    }

    /// Sends what is typed for `field` when it changed since it was last sent; with `reread`
    /// the fields then show what was stored, as a whole date typed becomes a month and a year.
    fn send(
        &mut self,
        field: DateField,
        reread: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(intent) = self.unsent(field, cx) {
            self.fields_mut(field).sent = self.fields(field).text(cx);
            self.editor
                .update(cx, |editor, cx| editor.apply(intent, window, cx))
                .ok();
        }
        if reread && let Some(dates) = self.stored(cx) {
            self.show_dates(&dates, Some(field), window, cx);
        }
        cx.notify();
    }

    /// What is typed and not sent yet in either end, to store as the popover closes.
    pub fn unsent_dates(&self, cx: &App) -> Vec<Intent> {
        [DateField::Start, DateField::End]
            .into_iter()
            .filter_map(|field| self.unsent(field, cx))
            .collect()
    }

    /// Whether the end is the present.
    fn is_present(&self, cx: &App) -> bool {
        self.stored(cx)
            .is_some_and(|dates| dates.dates.end == DateEnd::Present)
    }

    /// Makes the end the present, or no end.
    fn set_present(&mut self, present: bool, window: &mut Window, cx: &mut Context<Self>) {
        let text = if present { "now" } else { "" };
        text.clone_into(&mut self.end.sent);
        let intent = Intent::SetDate {
            entry: self.entry.clone(),
            field: DateField::End,
            text: text.to_owned(),
        };
        self.editor
            .update(cx, |editor, cx| editor.apply(intent, window, cx))
            .ok();
        if let Some(dates) = self.stored(cx) {
            self.show_dates(&dates, Some(DateField::End), window, cx);
        }
        cx.notify();
    }

    /// Why what is typed for `field` was not stored.
    fn problem(&self, field: DateField, cx: &App) -> Option<String> {
        self.stored(cx)?
            .drafts
            .into_iter()
            .find(|draft| draft.field == field)
            .map(|draft| draft.reason)
    }

    /// The month, the year and the reason under them of `field`.
    fn render_end(&self, field: DateField, disabled: bool, cx: &Context<Self>) -> impl IntoElement {
        let fields = self.fields(field);
        let problem = self.problem(field, cx);
        let danger = cx.theme().danger;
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
                        div()
                            .flex_1()
                            .child(Select::new(&fields.month).small().disabled(disabled)),
                    )
                    .child(
                        div().w(px(YEAR_WIDTH)).child(
                            Input::new(&fields.year)
                                .small()
                                .disabled(disabled)
                                .when(problem.is_some(), |input| input.border_color(danger)),
                        ),
                    ),
            )
            .children(problem.map(|problem| div().text_xs().text_color(danger).child(problem)))
    }
}

/// The month list and the year field of `field`.
fn date_fields(field: DateField, window: &mut Window, cx: &mut Context<DatesPicker>) -> DateFields {
    let months: Months = std::iter::once(Choice::new(None, tr("No month")))
        .chain((1..=12).map(|month| Choice::new(Some(month), short_month_name(month))))
        .collect();
    DateFields {
        field,
        month: cx.new(|cx| SelectState::new(months, None, window, cx)),
        year: cx.new(|cx| InputState::new(window, cx).placeholder(tr("Year"))),
        sent: String::new(),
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
            .child(rg_ui::caption(
                tr("Type \"mar 21\", \"3/2021\" or \"now\"."),
                cx,
            ))
    }
}
