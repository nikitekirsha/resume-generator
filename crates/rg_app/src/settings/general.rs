//! Settings → General: the interface language, defaults for new resumes, editing aids and
//! updates.

use gpui_kit::assets::IconName;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::component::setting::{SettingField, SettingItem, SettingPage};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::{
    App, AppContext as _, Axis, Entity, IntoElement as _, SharedString, Styled as _, Subscription,
    Window,
};
use rg_i18n::{tr, trf};
use rg_model::{DateStyle, PageSize};
use rg_session::built_in_themes;
use rg_ui::Choices;

use super::{Section, change, current, options, pane, switch_row};
use crate::app_actions::MainWindow;
use crate::data::AppData;
use crate::onboarding::region_choices;
use crate::shell::Shell;
use crate::updates::{self, Updates, VERSION};

/// The date styles in the order the select lists them.
const DATE_STYLES: [DateStyle; 4] = [
    DateStyle::ShortMonth,
    DateStyle::LongMonth,
    DateStyle::SlashNumeric,
    DateStyle::IsoNumeric,
];

/// The General pane.
pub(super) fn page(region: &Entity<RegionSelect>, cx: &App) -> SettingPage {
    let page = SettingPage::new(tr("General")).icon(IconName::Settings);
    pane(
        page,
        [
            Section::new(tr("Language")).item(
                SettingItem::new(tr("Interface language"), language_field(cx)).description(
                    tr("Menus, messages and the screening check. Resumes keep their own languages.")
                        .into_owned(),
                ),
            ),
            Section::new(tr("Defaults for new resumes")).items([
                SettingItem::new(tr("Paper size"), paper_field()),
                SettingItem::new(tr("Theme"), theme_field()),
                SettingItem::new(tr("Date format"), date_field()),
                // The regions' names are long; the choice sits under the description.
                SettingItem::new(tr("Phone region"), region_field(region))
                    .layout(Axis::Vertical)
                    .description(
                        tr("Used to read numbers typed without a country code.").into_owned(),
                    ),
            ]),
            Section::new(tr("Editing")).items([
                switch_row(
                    "suggest-values",
                    tr("Suggest values while typing"),
                    Some(
                        tr("Skills, places and tools from a built-in list and your other resumes.")
                            .into(),
                    ),
                    |settings| settings.editing.suggest_values,
                    |settings, on| settings.editing.suggest_values = on,
                ),
                switch_row(
                    "format-phone-numbers",
                    tr("Format phone numbers as I type"),
                    Some(tr("International style, for example +49 1512 3456789.").into()),
                    |settings| settings.editing.format_phone_numbers,
                    |settings, on| settings.editing.format_phone_numbers = on,
                ),
                switch_row(
                    "show-bullet-hints",
                    tr("Show keyboard hints while editing a bullet"),
                    None,
                    |settings| settings.editing.show_bullet_hints,
                    |settings, on| settings.editing.show_bullet_hints = on,
                ),
            ]),
            Section::new(tr("Updates")).item(update_item(cx)),
        ],
    )
}

fn language_field(cx: &App) -> SettingField<SharedString> {
    let system = cx.global::<AppData>().system_locale().to_owned();
    let from_system = trf(
        "{name}, from your system",
        &[("name", &rg_i18n::native_name(&system))],
    );
    let choices = std::iter::once((String::new(), from_system)).chain(
        rg_i18n::LANGUAGES
            .iter()
            .map(|tag| ((*tag).to_owned(), rg_i18n::native_name(tag).to_owned())),
    );
    SettingField::scrollable_dropdown(
        options(choices),
        |cx| current(cx).interface_language.unwrap_or_default().into(),
        |chosen, cx| {
            let chosen = (!chosen.is_empty()).then(|| chosen.to_string());
            change(cx, |settings| settings.interface_language = chosen);
            apply_interface_language(cx);
        },
    )
}

/// Shows the interface in the language the settings choose: the texts, the kit's own words,
/// the menu bar and the text fields that keep a hint.
pub fn apply_interface_language(cx: &mut App) {
    let language = cx.global::<AppData>().interface_language();
    rg_i18n::set_language(language);
    gpui_kit::component::set_locale(kit_locale(language));
    crate::menus::set_menus(cx);
    MainWindow::with_shell(cx, Shell::relabel);
    cx.refresh_windows();
}

/// The kit's name of an interface language.
pub fn kit_locale(language: &str) -> &str {
    match language {
        "zh-Hans" => "zh-CN",
        other => other,
    }
}

fn paper_field() -> SettingField<SharedString> {
    let value = |paper: PageSize| match paper {
        PageSize::A4 => "a4",
        PageSize::UsLetter => "us-letter",
    };
    SettingField::dropdown(
        options([
            (value(PageSize::A4), "A4".to_owned()),
            (value(PageSize::UsLetter), tr("US Letter").into_owned()),
        ]),
        move |cx| value(current(cx).general.paper_size).into(),
        |chosen, cx| {
            let paper = if chosen == "us-letter" {
                PageSize::UsLetter
            } else {
                PageSize::A4
            };
            change(cx, |settings| settings.general.paper_size = paper);
        },
    )
}

fn theme_field() -> SettingField<SharedString> {
    let themes = built_in_themes()
        .into_iter()
        .map(|theme| (theme.id, theme.name));
    SettingField::dropdown(
        options(themes),
        |cx| current(cx).general.theme_id.into(),
        |chosen, cx| {
            change(cx, |settings| {
                settings.general.theme_id = chosen.to_string();
            });
        },
    )
}

fn date_field() -> SettingField<SharedString> {
    let label = |style: DateStyle| match style {
        DateStyle::ShortMonth => tr("Mar 2021").into_owned(),
        DateStyle::LongMonth => tr("March 2021").into_owned(),
        DateStyle::SlashNumeric => "03/2021".to_owned(),
        DateStyle::IsoNumeric => "2021-03".to_owned(),
    };
    let index = |style: DateStyle| {
        DATE_STYLES
            .iter()
            .position(|known| *known == style)
            .unwrap_or_default()
            .to_string()
    };
    SettingField::dropdown(
        options(DATE_STYLES.map(|style| (index(style), label(style)))),
        move |cx| index(current(cx).general.date_style).into(),
        |chosen, cx| {
            let style = chosen
                .parse::<usize>()
                .ok()
                .and_then(|index| DATE_STYLES.get(index).copied())
                .unwrap_or_default();
            change(cx, |settings| settings.general.date_style = style);
        },
    )
}

/// The phone regions, searchable; the value is a region's code, empty for the system's.
pub(super) type RegionSelect = SelectState<Choices<SharedString>>;

/// The select of the phone region, holding the region the settings name.
pub(super) fn region_select(window: &mut Window, cx: &mut App) -> Entity<RegionSelect> {
    let choices = regions(cx);
    let chosen = SharedString::from(current(cx).general.phone_region.unwrap_or_default());
    cx.new(|cx| {
        let mut select = SelectState::new(choices, None, window, cx).searchable(true);
        select.set_selected_value(&chosen, window, cx);
        select
    })
}

/// Names the regions of `select` in the interface language again.
pub(super) fn relabel_regions(select: &Entity<RegionSelect>, window: &mut Window, cx: &mut App) {
    let choices = regions(cx);
    select.update(cx, |select, cx| select.set_items(choices, window, cx));
}

/// The phone regions in the interface language, the system's first.
fn regions(cx: &App) -> Choices<SharedString> {
    Choices::new(region_choices(
        cx.global::<AppData>().system_region().as_deref(),
    ))
}

/// Keeps the region chosen in `select` as the phone region.
pub(super) fn keep_region(select: &Entity<RegionSelect>, cx: &mut App) -> Subscription {
    cx.subscribe(
        select,
        |_, event: &SelectEvent<Choices<SharedString>>, cx| {
            let SelectEvent::Confirm(Some(chosen)) = event else {
                return;
            };
            let region = (!chosen.is_empty()).then(|| chosen.to_string());
            change(cx, |settings| settings.general.phone_region = region);
        },
    )
}

fn region_field(select: &Entity<RegionSelect>) -> SettingField<SharedString> {
    let select = select.clone();
    SettingField::render(move |_, _, _| {
        Select::new(&select)
            .id("phone-region")
            .search_placeholder(tr("Search countries"))
            .w_full()
    })
}

/// The running version, where its update stands and the step that comes next.
fn update_item(cx: &App) -> SettingItem {
    let title = format!("Resume Generator {VERSION}");
    let updates = Updates::of(cx);
    if !updates.read(cx).checks() {
        return SettingItem::new(title, SettingField::render(|_, _, _| gpui_kit::div()));
    }
    let description = updates::state_text(updates.read(cx).state(), cx);
    let field = SettingField::render(move |_, _, cx| {
        let Some((label, primary)) = updates::action_label(updates.read(cx).state()) else {
            return Spinner::new().small().into_any_element();
        };
        let button = Button::new("update-action").small().label(label);
        let button = if primary {
            button.primary()
        } else {
            button.outline()
        };
        let updates = updates.clone();
        button
            .on_click(move |_, _, cx| updates.update(cx, Updates::act))
            .into_any_element()
    });
    SettingItem::new(title, field).description(description)
}
