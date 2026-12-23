//! The Design tab: the open version's theme, page, font and accent, and the theme's
//! customization in place of them while customizing; the photo under them.

use std::borrow::Cow;
use std::ops::RangeInclusive;
use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::base::ElementExt as _;
use gpui_kit::component::alert::Alert;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::color_picker::{ColorPicker, ColorPickerEvent, ColorPickerState};
use gpui_kit::component::form::{Field, field, v_form};
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{
    ActiveTheme as _, Colorize as _, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AppContext as _, Context, Entity, Hsla, Image, ImageFormat, InteractiveElement as _,
    IntoElement, ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, TestSupportExt as _, Window, div, img, point, px, rgb,
};
use rg_i18n::{tr, trf};
use rg_model::{Accent, AccentName, Density, FontChoice, PageSize, ThemeRef, VersionDesign};
use rg_scene::Images;
use rg_session::{
    AccentSwatch, BulletGlyph, ContactSeparator, ContactsLayout, DesignPatch, DesignRow,
    ENTRY_GAP_RANGE, EntryPart, EntryParts, EntryStyle, HEADING_SIZE_RANGE, HeaderAlign,
    HeadingChoice, Intent, LINE_HEIGHT_RANGE, LinkDisplay, NAME_SIZE_RANGE, PART_GAP_RANGE,
    PartColor, PartStyle, PhotoView, SECTION_GAP_RANGE, SIDE_MARGIN_RANGE, Session,
    TEXT_SIZE_RANGE, TOP_MARGIN_RANGE, ThemeCustomization, built_in_themes, contacts_name,
    entries_name, font_families, header_name, heading_name, links_name, part_color_name, part_name,
};
use rg_ui::Choice;

use crate::editor::{Editor, flows};

/// The width of the number beside a slider.
const SLIDER_VALUE_WIDTH: f32 = 48.;
/// The size of an accent swatch.
const SWATCH_SIZE: f32 = 24.;
/// The ring between a selected swatch and its border.
const SWATCH_RING: f32 = 3.;
/// One step of a slider of points between blocks or at the page's edge.
const GAP_STEP: f32 = 1.;
/// One step of a slider of a font size or a small gap, in points.
const FINE_STEP: f32 = 0.5;
/// One step of the line height slider.
const LINE_HEIGHT_STEP: f32 = 0.05;

/// A number of the Customize panel, set with a slider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Number {
    NameSize,
    HeadingSize,
    EntryGap,
    TextSize,
    LineHeight,
    SectionGap,
    SideMargin,
    TopMargin,
}

impl Number {
    const ALL: [Self; 8] = [
        Self::NameSize,
        Self::HeadingSize,
        Self::EntryGap,
        Self::TextSize,
        Self::LineHeight,
        Self::SectionGap,
        Self::SideMargin,
        Self::TopMargin,
    ];

    fn range(self) -> &'static RangeInclusive<f32> {
        match self {
            Self::NameSize => &NAME_SIZE_RANGE,
            Self::HeadingSize => &HEADING_SIZE_RANGE,
            Self::EntryGap => &ENTRY_GAP_RANGE,
            Self::TextSize => &TEXT_SIZE_RANGE,
            Self::LineHeight => &LINE_HEIGHT_RANGE,
            Self::SectionGap => &SECTION_GAP_RANGE,
            Self::SideMargin => &SIDE_MARGIN_RANGE,
            Self::TopMargin => &TOP_MARGIN_RANGE,
        }
    }

    fn step(self) -> f32 {
        match self {
            Self::LineHeight => LINE_HEIGHT_STEP,
            Self::NameSize | Self::HeadingSize | Self::TextSize => FINE_STEP,
            Self::EntryGap | Self::SectionGap | Self::SideMargin | Self::TopMargin => GAP_STEP,
        }
    }

    fn label(self) -> String {
        match self {
            Self::NameSize => tr("Name size"),
            Self::HeadingSize => tr("Heading size"),
            Self::EntryGap => tr("Entry gap"),
            Self::TextSize => tr("Text size"),
            Self::LineHeight => tr("Line height"),
            Self::SectionGap => tr("Section gap"),
            Self::SideMargin => tr("Side margins"),
            Self::TopMargin => tr("Top margin"),
        }
        .into_owned()
    }

    /// The number as the theme has it.
    fn of(self, choices: &ThemeCustomization) -> Option<f32> {
        match self {
            Self::NameSize => choices.name_size,
            Self::HeadingSize => choices.heading_size,
            Self::EntryGap => choices.entry_gap,
            Self::TextSize => choices.text_size,
            Self::LineHeight => choices.line_height,
            Self::SectionGap => choices.section_gap,
            Self::SideMargin => choices.side_margin,
            Self::TopMargin => choices.top_margin,
        }
    }

    /// The customization that sets the number to `value`.
    fn set(self, value: f32) -> ThemeCustomization {
        let mut choices = ThemeCustomization::default();
        let value = Some(value);
        match self {
            Self::NameSize => choices.name_size = value,
            Self::HeadingSize => choices.heading_size = value,
            Self::EntryGap => choices.entry_gap = value,
            Self::TextSize => choices.text_size = value,
            Self::LineHeight => choices.line_height = value,
            Self::SectionGap => choices.section_gap = value,
            Self::SideMargin => choices.side_margin = value,
            Self::TopMargin => choices.top_margin = value,
        }
        choices
    }

    /// The number beside its slider.
    fn shown(self, value: f32) -> String {
        if self == Self::LineHeight {
            format!("{value:.2}")
        } else {
            let value = (value * 10.).round() / 10.;
            trf("{value} pt", &[("value", &value)])
        }
    }
}
/// The side of the photo's picture in the Photo group.
const PHOTO_PREVIEW_SIZE: f32 = 64.;
/// The room kept under the Photo group when it is brought into view.
const PHOTO_REVEAL_MARGIN: f32 = 16.;

/// A theme of the select: a built-in theme's id, or `None` for the version's customized or
/// imported theme.
type ThemeChoices = Vec<Choice<Option<String>>>;
/// A font of the select: a family's name, or `None` for the theme's font.
type FontChoices = Vec<Choice<Option<String>>>;

/// The inspector's controls that keep a state of their own.
pub struct DesignControls {
    theme: Entity<SelectState<ThemeChoices>>,
    font: Entity<SelectState<FontChoices>>,
    bullet: Entity<SelectState<Vec<Choice<BulletGlyph>>>>,
    heading: Entity<SelectState<Vec<Choice<HeadingChoice>>>>,
    /// The sliders of the Customize panel, one for each number.
    numbers: Vec<(Number, Entity<SliderState>)>,
    /// The part of an entry whose color and gap the panel shows.
    part: Entity<SelectState<Vec<Choice<EntryPart>>>>,
    part_chosen: EntryPart,
    /// The space above the chosen part.
    part_gap: Entity<SliderState>,
    accent: Entity<ColorPickerState>,
    /// Whether the tab shows the theme's customization in place of the design.
    customizing: bool,
    /// The photo as the Photo group shows it.
    photo: PhotoView,
    /// The photo's picture for the group, made again only when the photo's file changes.
    photo_picture: Option<(String, Arc<Image>)>,
    /// The Photo group is brought into view the next time it shows.
    reveal_photo: bool,
}

impl DesignControls {
    /// The controls with the open version's design, and what makes their changes intents.
    pub fn new(
        session: &Session,
        window: &mut Window,
        cx: &mut Context<Editor>,
    ) -> (Self, Vec<Subscription>) {
        let theme = cx.new(|cx| SelectState::new(theme_choices(session), None, window, cx));
        let font = cx.new(|cx| SelectState::new(font_choices(), None, window, cx));
        let bullets = vec![
            Choice::new(BulletGlyph::Dot, tr("• Dot")),
            Choice::new(BulletGlyph::Dash, tr("– Dash")),
        ];
        let bullet = cx.new(|cx| SelectState::new(bullets, None, window, cx));
        let headings = HEADINGS
            .into_iter()
            .map(|heading| Choice::new(heading, heading_name(heading)))
            .collect();
        let heading = cx.new(|cx| SelectState::new(headings, None, window, cx));
        let numbers = Number::ALL
            .into_iter()
            .map(|number| {
                let range = number.range();
                let slider = cx.new(|_| {
                    SliderState::new()
                        .min(*range.start())
                        .max(*range.end())
                        .step(number.step())
                });
                (number, slider)
            })
            .collect();
        let parts = EntryPart::ALL
            .into_iter()
            .map(|part| Choice::new(part, part_name(part)))
            .collect();
        let part = cx.new(|cx| SelectState::new(parts, None, window, cx));
        let part_gap = cx.new(|_| {
            SliderState::new()
                .min(*PART_GAP_RANGE.start())
                .max(*PART_GAP_RANGE.end())
                .step(FINE_STEP)
        });
        let accent = cx.new(|cx| ColorPickerState::new(window, cx));
        let controls = Self {
            theme,
            font,
            bullet,
            heading,
            numbers,
            part,
            part_chosen: EntryPart::Title,
            part_gap,
            accent,
            customizing: false,
            photo: PhotoView {
                has_photo: false,
                shown: false,
                unreadable: false,
                images: Images::new(),
            },
            photo_picture: None,
            reveal_photo: false,
        };
        let mut subscriptions = controls.design_subscriptions(window, cx);
        subscriptions.extend(controls.customize_subscriptions(window, cx));
        (controls, subscriptions)
    }

    /// Turns the theme, font and accent choices into design changes.
    fn design_subscriptions(
        &self,
        window: &mut Window,
        cx: &mut Context<Editor>,
    ) -> Vec<Subscription> {
        vec![
            cx.subscribe_in(&self.theme, window, |editor, _, event, window, cx| {
                let SelectEvent::Confirm(Some(Some(id))) = event else {
                    return;
                };
                let theme = Some(ThemeRef::Builtin(id.clone()));
                editor.set_design(
                    DesignPatch {
                        theme,
                        ..DesignPatch::default()
                    },
                    window,
                    cx,
                );
            }),
            cx.subscribe_in(&self.font, window, |editor, _, event, window, cx| {
                let SelectEvent::Confirm(Some(family)) = event else {
                    return;
                };
                let font = Some(
                    family
                        .clone()
                        .map_or(FontChoice::ThemeDefault, FontChoice::Family),
                );
                editor.set_design(
                    DesignPatch {
                        font,
                        ..DesignPatch::default()
                    },
                    window,
                    cx,
                );
            }),
            cx.subscribe_in(&self.accent, window, |editor, _, event, window, cx| {
                let ColorPickerEvent::Change(Some(color)) = event else {
                    return;
                };
                let hex = Hsla { a: 1., ..*color }.to_hex();
                let accent = Some(Accent::Custom(hex));
                editor.set_design(
                    DesignPatch {
                        accent,
                        ..DesignPatch::default()
                    },
                    window,
                    cx,
                );
            }),
        ]
    }

    /// Turns the bullet, the heading style and the numbers into customizations of the theme.
    fn customize_subscriptions(
        &self,
        window: &mut Window,
        cx: &mut Context<Editor>,
    ) -> Vec<Subscription> {
        [
            cx.subscribe_in(&self.bullet, window, |editor, _, event, window, cx| {
                let SelectEvent::Confirm(Some(glyph)) = event else {
                    return;
                };
                editor.customize(
                    ThemeCustomization {
                        bullet: Some(*glyph),
                        ..ThemeCustomization::default()
                    },
                    window,
                    cx,
                );
            }),
            cx.subscribe_in(&self.heading, window, |editor, _, event, window, cx| {
                let SelectEvent::Confirm(Some(heading)) = event else {
                    return;
                };
                editor.customize(
                    ThemeCustomization {
                        heading: Some(*heading),
                        ..ThemeCustomization::default()
                    },
                    window,
                    cx,
                );
            }),
            cx.subscribe_in(&self.part, window, |editor, _, event, window, cx| {
                let SelectEvent::Confirm(Some(part)) = event else {
                    return;
                };
                editor.controls.part_chosen = *part;
                let session = editor.session.clone();
                editor
                    .controls
                    .sync_part(&crate::editor::lock(&session), window, cx);
                cx.notify();
            }),
            cx.subscribe_in(
                &self.part_gap,
                window,
                |editor, _, event, window, cx| match event {
                    SliderEvent::Change(_) => cx.notify(),
                    SliderEvent::Release(value) => {
                        let style = PartStyle {
                            gap_above: Some(value.start()),
                            ..PartStyle::default()
                        };
                        let parts = EntryParts::only(editor.controls.part_chosen, style);
                        editor.customize(
                            ThemeCustomization {
                                parts,
                                ..ThemeCustomization::default()
                            },
                            window,
                            cx,
                        );
                    }
                },
            ),
        ]
        .into_iter()
        .chain(self.numbers.iter().map(|(number, slider)| {
            let number = *number;
            cx.subscribe_in(
                slider,
                window,
                move |editor, _, event, window, cx| match event {
                    SliderEvent::Change(_) => cx.notify(),
                    SliderEvent::Release(value) => {
                        editor.customize(number.set(value.start()), window, cx);
                    }
                },
            )
        }))
        .collect()
    }

    /// Shows the open version's design in the controls.
    pub fn sync(&self, session: &Session, window: &mut Window, cx: &mut gpui_kit::App) {
        let design = session.design();
        let theme = match &design.theme {
            ThemeRef::Builtin(id) => Some(id.clone()),
            ThemeRef::Custom(_) => None,
        };
        let choices = theme_choices(session);
        self.theme.update(cx, |select, cx| {
            select.set_items(choices, window, cx);
            select.set_selected_value(&theme, window, cx);
        });
        let font = match design.font {
            FontChoice::ThemeDefault => None,
            FontChoice::Family(family) => Some(family),
        };
        self.font.update(cx, |select, cx| {
            select.set_selected_value(&font, window, cx);
        });
        let choices = session.customization().choices;
        if let Some(glyph) = choices.bullet {
            self.bullet.update(cx, |select, cx| {
                select.set_selected_value(&glyph, window, cx);
            });
        }
        if let Some(heading) = choices.heading {
            self.heading.update(cx, |select, cx| {
                select.set_selected_value(&heading, window, cx);
            });
        }
        for (number, slider) in &self.numbers {
            if let Some(value) = number.of(&choices) {
                slider.update(cx, |slider, cx| slider.set_value(value, window, cx));
            }
        }
        self.sync_part(session, window, cx);
        self.accent.update(cx, |picker, cx| match &design.accent {
            Accent::Custom(hex) => match Hsla::parse_hex(hex) {
                Ok(color) => picker.set_value(color, window, cx),
                Err(_) => picker.clear_value(window, cx),
            },
            _ => picker.clear_value(window, cx),
        });
    }
}

impl DesignControls {
    /// Shows the chosen part of an entry in its select and its gap in the slider.
    fn sync_part(&self, session: &Session, window: &mut Window, cx: &mut gpui_kit::App) {
        let part = self.part_chosen;
        self.part.update(cx, |select, cx| {
            select.set_selected_value(&part, window, cx);
        });
        if let Some(gap) = session.customization().choices.parts.get(part).gap_above {
            self.part_gap
                .update(cx, |slider, cx| slider.set_value(gap, window, cx));
        }
    }

    /// Reads the photo of `session` for the Photo group.
    pub fn read_photo(&mut self, session: &mut Session) {
        let photo = session.photo();
        let file = photo.images.keys().next().map(str::to_owned);
        let kept = self
            .photo_picture
            .as_ref()
            .is_some_and(|(kept, _)| Some(kept) == file.as_ref());
        if !kept {
            self.photo_picture = file.and_then(|file| {
                let bytes = photo.images.jpeg(&file)?.to_vec();
                Some((file, Arc::new(Image::from_bytes(ImageFormat::Jpeg, bytes))))
            });
        }
        self.photo = photo;
    }

    /// Whether the open version shows the photo.
    pub fn photo_shown(&self) -> bool {
        self.photo.shown
    }

    /// The design shows, with the Photo group brought into view once it is drawn.
    pub fn reveal_photo(&mut self) {
        self.customizing = false;
        self.reveal_photo = true;
    }
}

/// The built-in themes, after the version's own theme when it has one.
fn theme_choices(session: &Session) -> ThemeChoices {
    let custom = matches!(session.design().theme, ThemeRef::Custom(_)).then(|| {
        Choice::new(
            None,
            trf("{name} (custom)", &[("name", &session.theme_name())]),
        )
    });
    custom
        .into_iter()
        .chain(
            built_in_themes()
                .into_iter()
                .map(|theme| Choice::new(Some(theme.id), theme.name)),
        )
        .collect()
}

/// The theme's font, then every family.
fn font_choices() -> FontChoices {
    std::iter::once(Choice::new(None, tr("Theme default")))
        .chain(
            font_families()
                .into_iter()
                .map(|family| Choice::new(Some(family.to_owned()), family)),
        )
        .collect()
}

impl Editor {
    fn set_design(&mut self, patch: DesignPatch, window: &mut Window, cx: &mut Context<Self>) {
        self.apply(Intent::SetDesign(patch), window, cx);
    }

    fn customize(
        &mut self,
        choices: ThemeCustomization,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.apply(Intent::CustomizeTheme(choices), window, cx);
    }

    /// Shows the theme's customization in the Design tab, or the design again.
    fn customizing(&mut self, customizing: bool, cx: &mut Context<Self>) {
        self.controls.customizing = customizing;
        cx.notify();
    }
}

/// The Design tab of `editor`: the design a proposal under review would give the version while
/// the page shows it, else the controls.
pub(super) fn render(editor: &Editor, cx: &mut Context<Editor>) -> impl IntoElement {
    if let Some(proposal) = editor.proposal()
        && let Some(rows) = proposal.proposed_design()
    {
        return proposed(proposal.agent(), rows, cx).into_any_element();
    }
    if editor.controls.customizing {
        customize(editor, cx).into_any_element()
    } else {
        design(editor, cx).into_any_element()
    }
}

/// Every setting of the design `agent` proposes, the ones it changes marked as proposed with
/// the value they have now.
fn proposed(agent: &str, rows: &[DesignRow], cx: &mut Context<Editor>) -> impl IntoElement {
    let note = trf(
        "{agent} proposes this design, and the page shows it. Accept or reject it in the card at the top of the page.",
        &[("agent", &rg_session::agent_name(agent))],
    );
    rg_ui::panel()
        .id("design-proposed")
        .child(Alert::info("design-proposed-note", note).small())
        .child(
            rg_ui::section(tr("Proposed design"), cx).children(rows.iter().map(|row| {
                h_flex()
                    .w_full()
                    .gap_2()
                    .items_start()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_color(cx.theme().muted_foreground)
                            .child(row.label.clone()),
                    )
                    .child(
                        v_flex()
                            .items_end()
                            .child(
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .children(
                                        row.current
                                            .is_some()
                                            .then(|| Tag::info().small().child(tr("Proposed"))),
                                    )
                                    .child(div().font_medium().child(row.value.clone())),
                            )
                            .children(row.current.clone().map(|current| {
                                rg_ui::caption(trf("Now: {value}", &[("value", &current)]), cx)
                            })),
                    )
            })),
        )
        .test_support()
}

/// The theme, the page, the font and the accent.
fn design(editor: &Editor, cx: &mut Context<Editor>) -> impl IntoElement {
    let design = editor.session().design();
    let controls = &editor.controls;
    rg_ui::panel()
        .child(
            rg_ui::section(tr("Theme"), cx)
                .child(Select::new(&controls.theme).small())
                .child(
                    h_flex().child(
                        Button::new("customize")
                            .outline()
                            .small()
                            .label(tr("Customize theme"))
                            .on_click(cx.listener(|editor, _, _, cx| {
                                editor.customizing(true, cx);
                            })),
                    ),
                ),
        )
        .child(rg_ui::section(tr("Page"), cx).child(page_fields(&design, cx)))
        .child(
            rg_ui::section(tr("Type"), cx).child(
                v_form().child(
                    field()
                        .label(tr("Font").into_owned())
                        .child(Select::new(&controls.font).small()),
                ),
            ),
        )
        .child(rg_ui::section(tr("Accent"), cx).child(swatches(&design.accent, controls, cx)))
        .child(photo_group(editor, cx))
}

/// The photo: a button to choose one, or the photo with Replace, Remove and whether the open
/// version shows it. A photo whose file cannot be read says so.
fn photo_group(editor: &Editor, cx: &mut Context<Editor>) -> impl IntoElement {
    let controls = &editor.controls;
    let photo = &controls.photo;
    let button =
        |id: &'static str, label: Cow<'static, str>| Button::new(id).outline().small().label(label);
    let choose = |label| {
        button("photo-choose", label).on_click(cx.listener(|_, _, window, cx| {
            Editor::choose_photo_file(window, cx);
        }))
    };
    let group = rg_ui::section(tr("Photo"), cx).id("design-photo");
    let group = if photo.has_photo {
        let remove = button("photo-remove", tr("Remove photo")).on_click(cx.listener(
            |editor, _, window, cx| {
                editor.remove_photo_now(window, cx);
            },
        ));
        let actions = v_flex()
            .gap_2()
            .items_start()
            .child(choose(tr("Replace photo")))
            .child(remove);
        let picture = controls
            .photo_picture
            .as_ref()
            .filter(|_| !photo.unreadable)
            .map(|(_, picture)| {
                img(picture.clone())
                    .id("photo-preview")
                    .size(px(PHOTO_PREVIEW_SIZE))
                    .flex_none()
                    .rounded(cx.theme().radius)
                    .test_support()
            });
        let editor_handle = cx.entity().downgrade();
        group
            .children(photo.unreadable.then(|| {
                div().id("photo-unreadable").test_support().child(
                    Alert::warning(
                        "photo-unreadable-note",
                        tr("The photo's file is missing or damaged. Choose the picture again.")
                            .into_owned(),
                    )
                    .small(),
                )
            }))
            .child(
                h_flex()
                    .gap_3()
                    .items_center()
                    .children(picture)
                    .child(actions),
            )
            .child(rg_ui::switch_row(
                "photo-shown",
                tr("Show in this version").into(),
                None,
                photo.shown,
                move |on, window, cx| {
                    editor_handle
                        .update(cx, |editor, cx| editor.show_photo(on, window, cx))
                        .ok();
                },
                cx,
            ))
    } else {
        group
            .child(h_flex().child(choose(tr("Add photo"))))
            .child(rg_ui::caption(
                tr("JPEG, PNG or WebP. The page shows its center as a square."),
                cx,
            ))
    };
    let group = group.test_support();
    if !controls.reveal_photo {
        return group.into_any_element();
    }
    let scroll = editor.inspector_scroll.clone();
    let revealed = cx.entity().downgrade();
    group
        .on_prepaint(move |bounds, window, cx| {
            let shown = scroll.bounds();
            let below = bounds.bottom() - shown.bottom() + px(PHOTO_REVEAL_MARGIN);
            if below > px(0.) {
                let offset = scroll.offset();
                scroll.set_offset(point(offset.x, offset.y - below));
                window.refresh();
            }
            revealed
                .update(cx, |editor, _| editor.controls.reveal_photo = false)
                .ok();
        })
        .into_any_element()
}

/// The paper size, the density and fitting to one page.
fn page_fields(design: &VersionDesign, cx: &mut Context<Editor>) -> impl IntoElement {
    let page = usize::from(design.page == PageSize::UsLetter);
    let density = usize::from(design.density == Density::Compact);
    v_form()
        .child(
            field().label(tr("Paper size").into_owned()).child(
                TabBar::new("paper-size")
                    .segmented()
                    .small()
                    .selected_index(page)
                    .on_click(cx.listener(|editor, index: &usize, window, cx| {
                        let page = Some(if *index == 1 {
                            PageSize::UsLetter
                        } else {
                            PageSize::A4
                        });
                        editor.set_design(
                            DesignPatch {
                                page,
                                ..DesignPatch::default()
                            },
                            window,
                            cx,
                        );
                    }))
                    .child(Tab::new().label("A4").flex_1())
                    .child(Tab::new().label(tr("US Letter")).flex_1()),
            ),
        )
        .child(
            field().label(tr("Density").into_owned()).child(
                TabBar::new("density")
                    .segmented()
                    .small()
                    .selected_index(density)
                    .on_click(cx.listener(|editor, index: &usize, window, cx| {
                        let density = Some(if *index == 1 {
                            Density::Compact
                        } else {
                            Density::Regular
                        });
                        editor.set_design(
                            DesignPatch {
                                density,
                                ..DesignPatch::default()
                            },
                            window,
                            cx,
                        );
                    }))
                    .child(Tab::new().label(tr("Regular")).flex_1())
                    .child(Tab::new().label(tr("Compact")).flex_1()),
            ),
        )
        .child(field().child({
            let editor = cx.entity().downgrade();
            rg_ui::switch_row(
                "fit-one-page",
                tr("Fit to one page").into(),
                Some(tr("Tightens spacing").into()),
                design.fit_to_one_page,
                move |on, window, cx| {
                    editor
                        .update(cx, |editor, cx| {
                            let fit_to_one_page = Some(on);
                            editor.set_design(
                                DesignPatch {
                                    fit_to_one_page,
                                    ..DesignPatch::default()
                                },
                                window,
                                cx,
                            );
                        })
                        .ok();
                },
                cx,
            )
        }))
}

/// The accent swatches: the theme's own color, the named colors and a color of one's own.
fn swatches(
    chosen: &Accent,
    controls: &DesignControls,
    cx: &mut Context<Editor>,
) -> impl IntoElement {
    let named = [
        (AccentName::Violet, AccentSwatch::Violet, tr("Violet")),
        (AccentName::Blue, AccentSwatch::Blue, tr("Blue")),
        (AccentName::Teal, AccentSwatch::Teal, tr("Teal")),
        (AccentName::Orange, AccentSwatch::Orange, tr("Orange")),
    ];
    let ring = cx.theme().foreground;
    let border = cx.theme().border;
    let swatch = |index: usize,
                  accent: Accent,
                  color: Option<Hsla>,
                  label: SharedString,
                  cx: &mut Context<Editor>| {
        let selected = &accent == chosen;
        div()
            .id(("accent", index))
            .size(px(SWATCH_SIZE))
            .rounded_full()
            .p(px(SWATCH_RING))
            .cursor_pointer()
            .when(selected, |swatch| swatch.border_2().border_color(ring))
            .tooltip(move |window, cx| Tooltip::new(label.clone()).build(window, cx))
            .on_click(cx.listener(move |editor, _, window, cx| {
                let accent = Some(accent.clone());
                editor.set_design(
                    DesignPatch {
                        accent,
                        ..DesignPatch::default()
                    },
                    window,
                    cx,
                );
            }))
            .child(div().size_full().rounded_full().map(|dot| match color {
                Some(color) => dot.bg(color),
                None => dot.border_1().border_color(border),
            }))
    };
    let mut row = h_flex().gap_2().items_center().child(swatch(
        0,
        Accent::ThemeDefault,
        None,
        tr("Theme default").into(),
        cx,
    ));
    for (index, (name, swatch_color, label)) in named.into_iter().enumerate() {
        let color = swatch_color.color();
        let hex = (u32::from(color.r) << 16) | (u32::from(color.g) << 8) | u32::from(color.b);
        row = row.child(swatch(
            index + 1,
            Accent::Named(name),
            Some(rgb(hex).into()),
            label.into(),
            cx,
        ));
    }
    row.child(
        ColorPicker::new(&controls.accent)
            .small()
            .icon(IconName::Palette)
            .accessibility_label(tr("Custom")),
    )
}

/// The theme's customization, grouped by what it changes on the page: the header, section
/// headings, entries, the text and the page; and the theme as a file.
fn customize(editor: &Editor, cx: &mut Context<Editor>) -> impl IntoElement {
    let customization = editor.session().customization();
    let choices = customization.choices;
    let controls = &editor.controls;
    rg_ui::panel()
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .child(
                    Button::new("customize-back")
                        .ghost()
                        .small()
                        .icon(IconName::ChevronLeft)
                        .tooltip(tr("Back to the design"))
                        .on_click(cx.listener(|editor, _, _, cx| editor.customizing(false, cx))),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_semibold()
                        .child(trf(
                            "{name} · customizing",
                            &[("name", &customization.theme_name)],
                        )),
                )
                .child(
                    Button::new("save-theme")
                        .outline()
                        .small()
                        .label(tr("Save as"))
                        .on_click(cx.listener(|editor, _, window, cx| {
                            flows::save_theme(editor, window, cx);
                        })),
                ),
        )
        .child(header_group(controls, &choices, cx))
        .child(headings_group(controls, cx))
        .child(entries_group(controls, &choices, cx))
        .child(text_group(controls, cx))
        .child(page_group(controls, cx))
        .child(
            h_flex().child(
                Button::new("import-theme")
                    .outline()
                    .small()
                    .label(tr("Import theme"))
                    .on_click(cx.listener(|editor, _, window, cx| {
                        flows::import_theme(editor, window, cx);
                    })),
            ),
        )
}

/// The header: where its text stands, how the contacts are arranged and separated, how
/// links print and the name's size.
fn header_group(
    controls: &DesignControls,
    choices: &ThemeCustomization,
    cx: &mut Context<Editor>,
) -> impl IntoElement {
    rg_ui::section(tr("Header"), cx).child(
        v_form()
            .child(match choices.header {
                Some(header) => field().label(tr("Text").into_owned()).child(choice_tabs(
                    "header-align",
                    &HEADERS.map(|header| (header, header_name(header))),
                    Some(header),
                    |header| ThemeCustomization {
                        header: Some(header),
                        ..ThemeCustomization::default()
                    },
                    cx,
                )),
                // A header on a tinted block keeps its place.
                None => field().child(rg_ui::caption(
                    tr("This theme keeps its header on a block."),
                    cx,
                )),
            })
            .child(
                field()
                    .label(tr("Contacts").into_owned())
                    .child(choice_tabs(
                        "contacts-layout",
                        &CONTACTS.map(|contacts| (contacts, contacts_name(contacts))),
                        choices.contacts,
                        |contacts| ThemeCustomization {
                            contacts: Some(contacts),
                            ..ThemeCustomization::default()
                        },
                        cx,
                    )),
            )
            .when(choices.contacts == Some(ContactsLayout::Row), |form| {
                form.child(
                    field()
                        .label(tr("Between contacts").into_owned())
                        .child(choice_tabs(
                            "contact-separator",
                            &SEPARATORS
                                .map(|separator| (separator, separator.text().trim().to_owned())),
                            choices.separator,
                            |separator| ThemeCustomization {
                                separator: Some(separator),
                                ..ThemeCustomization::default()
                            },
                            cx,
                        )),
                )
            })
            .child(field().label(tr("Links").into_owned()).child(choice_tabs(
                "contact-links",
                &LINKS.map(|links| (links, links_name(links))),
                choices.links,
                |links| ThemeCustomization {
                    links: Some(links),
                    ..ThemeCustomization::default()
                },
                cx,
            )))
            .child(number_field(controls, Number::NameSize, cx)),
    )
}

/// Section headings: their style and size.
fn headings_group(controls: &DesignControls, cx: &mut Context<Editor>) -> impl IntoElement {
    rg_ui::section(tr("Section headings"), cx).child(
        v_form()
            .child(
                field()
                    .label(tr("Style").into_owned())
                    .child(Select::new(&controls.heading).small()),
            )
            .child(number_field(controls, Number::HeadingSize, cx)),
    )
}

/// Entries: their style and gap, the bullet, and the color and the space above of a part of
/// an entry (its title, place, description, bullets or keywords line).
fn entries_group(
    controls: &DesignControls,
    choices: &ThemeCustomization,
    cx: &mut Context<Editor>,
) -> impl IntoElement {
    let part = controls.part_chosen;
    rg_ui::section(tr("Entries"), cx).child(
        v_form()
            .child(field().label(tr("Style").into_owned()).child(choice_tabs(
                "entry-style",
                &ENTRIES.map(|entries| (entries, entries_name(entries))),
                choices.entries,
                |entries| ThemeCustomization {
                    entries: Some(entries),
                    ..ThemeCustomization::default()
                },
                cx,
            )))
            .child(number_field(controls, Number::EntryGap, cx))
            .child(
                field()
                    .label(tr("Bullet").into_owned())
                    .child(Select::new(&controls.bullet).small()),
            )
            .child(
                field()
                    .label(tr("Part of an entry").into_owned())
                    .child(Select::new(&controls.part).small()),
            )
            .child(field().label(tr("Color").into_owned()).child(choice_tabs(
                "part-color",
                &PART_COLORS.map(|color| (color, part_color_name(color))),
                choices.parts.get(part).color,
                move |color| ThemeCustomization {
                    parts: EntryParts::only(
                        part,
                        PartStyle {
                            color: Some(color),
                            ..PartStyle::default()
                        },
                    ),
                    ..ThemeCustomization::default()
                },
                cx,
            )))
            // The title has the gap between entries above it.
            .when(choices.parts.get(part).gap_above.is_some(), |form| {
                form.child(part_gap_field(controls, cx))
            }),
    )
}

/// The text: its size and line height.
fn text_group(controls: &DesignControls, cx: &mut Context<Editor>) -> impl IntoElement {
    rg_ui::section(tr("Text"), cx).child(
        v_form()
            .child(number_field(controls, Number::TextSize, cx))
            .child(number_field(controls, Number::LineHeight, cx)),
    )
}

/// The page: the gap between sections and the margins.
fn page_group(controls: &DesignControls, cx: &mut Context<Editor>) -> impl IntoElement {
    rg_ui::section(tr("Page"), cx).child(
        v_form()
            .child(number_field(controls, Number::SectionGap, cx))
            .child(number_field(controls, Number::SideMargin, cx))
            .child(number_field(controls, Number::TopMargin, cx)),
    )
}

/// The heading styles of the Customize panel, in its order.
const HEADINGS: [HeadingChoice; 6] = [
    HeadingChoice::Rule,
    HeadingChoice::Caps,
    HeadingChoice::Standard,
    HeadingChoice::Chip,
    HeadingChoice::Bar,
    HeadingChoice::Centered,
];
const HEADERS: [HeaderAlign; 2] = [HeaderAlign::Left, HeaderAlign::Centered];
const CONTACTS: [ContactsLayout; 3] = [
    ContactsLayout::Row,
    ContactsLayout::Lines,
    ContactsLayout::Columns,
];
const SEPARATORS: [ContactSeparator; 3] = [
    ContactSeparator::Dot,
    ContactSeparator::Bar,
    ContactSeparator::Bullet,
];
const LINKS: [LinkDisplay; 2] = [LinkDisplay::Full, LinkDisplay::Short];
const ENTRIES: [EntryStyle; 3] = [EntryStyle::Plain, EntryStyle::Timeline, EntryStyle::Card];
const PART_COLORS: [PartColor; 3] = [PartColor::Ink, PartColor::Muted, PartColor::Accent];

/// A row of choices of the Customize panel, `selected` marked; picking one applies the
/// customization `set` makes of it.
fn choice_tabs<T: Copy + PartialEq + 'static>(
    id: &'static str,
    choices: &[(T, String)],
    selected: Option<T>,
    set: impl Fn(T) -> ThemeCustomization + 'static,
    cx: &mut Context<Editor>,
) -> impl IntoElement {
    let index = choices
        .iter()
        .position(|(choice, _)| Some(*choice) == selected)
        .unwrap_or(usize::MAX);
    let values: Vec<T> = choices.iter().map(|(choice, _)| *choice).collect();
    TabBar::new(id)
        .segmented()
        .small()
        .selected_index(index)
        .on_click(cx.listener(move |editor, index: &usize, window, cx| {
            if let Some(choice) = values.get(*index) {
                editor.customize(set(*choice), window, cx);
            }
        }))
        .children(
            choices
                .iter()
                .map(|(_, label)| Tab::new().label(label.clone()).flex_1()),
        )
}

/// The slider of the space above the chosen part of an entry, with its value beside it.
fn part_gap_field(controls: &DesignControls, cx: &mut Context<Editor>) -> Field {
    let value = controls.part_gap.read(cx).value().start();
    let value = (value * 10.).round() / 10.;
    field()
        .label(tr("Space above the part").into_owned())
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(div().flex_1().child(Slider::new(&controls.part_gap)))
                .child(
                    div()
                        .w(px(SLIDER_VALUE_WIDTH))
                        .text_right()
                        .child(rg_ui::caption(trf("{value} pt", &[("value", &value)]), cx)),
                ),
        )
}

/// The slider of `number` with its value beside it.
fn number_field(controls: &DesignControls, number: Number, cx: &mut Context<Editor>) -> Field {
    let Some((_, slider)) = controls.numbers.iter().find(|(known, _)| *known == number) else {
        return field();
    };
    let value = slider.read(cx).value().start();
    field().label(number.label()).child(
        h_flex()
            .gap_3()
            .items_center()
            .child(div().flex_1().child(Slider::new(slider)))
            .child(
                div()
                    .w(px(SLIDER_VALUE_WIDTH))
                    .text_right()
                    .child(rg_ui::caption(number.shown(value), cx)),
            ),
    )
}
