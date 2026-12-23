//! The settings of a section: how its items show, a free section as a text or a list, the
//! label before the keywords of its entries, how sections of its kind look in the open
//! version (their own entry style, keywords color and space above, over the version's theme),
//! hiding it in the open version or language and deleting it.

use gpui_kit::assets::IconName;
use gpui_kit::component::form::{Field, field, v_form};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::list::ListItem;
use gpui_kit::component::separator::Separator;
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, Styled as _, Subscription, WeakEntity, Window, div,
    px,
};
use rg_i18n::{tr, trf};
use rg_model::{BodyKind, FieldKind, FieldRef, ItemsDisplay, NodeId};
use rg_session::{
    EntryStyle, Intent, KeywordsColor, SECTION_GAP_RANGE, SectionForm, SectionInfo,
    SectionOverrides, TextTarget, entries_name, keywords_name, language_name,
};

use super::super::{Editor, flows};

/// The width of the number beside the slider of the space above.
const GAP_VALUE_WIDTH: f32 = 44.;
const ENTRIES: [EntryStyle; 3] = [EntryStyle::Plain, EntryStyle::Timeline, EntryStyle::Card];
const KEYWORDS: [KeywordsColor; 2] = [KeywordsColor::Muted, KeywordsColor::Ink];

/// The settings popover of one section.
pub struct SectionSettings {
    editor: WeakEntity<Editor>,
    section: NodeId,
    name: String,
    info: SectionInfo,
    /// The label before keywords, for sections whose entries have keywords.
    keywords_label: Option<Entity<InputState>>,
    /// The space above sections of this kind.
    gap_above: Entity<SliderState>,
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl SectionSettings {
    /// The popover for the section `section` named `name`, whose settings are `info`.
    pub fn new(
        editor: WeakEntity<Editor>,
        section: NodeId,
        name: String,
        info: SectionInfo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let keywords_label =
            matches!(info.body, BodyKind::Entries | BodyKind::SkillGroups).then(|| {
                cx.new(|cx| {
                    InputState::new(window, cx)
                        .placeholder(tr("Tools"))
                        .default_value(info.keywords_label.clone())
                })
            });
        let gap_above = cx.new(|_| {
            SliderState::new()
                .min(*SECTION_GAP_RANGE.start())
                .max(*SECTION_GAP_RANGE.end())
                .step(1.)
                .default_value(info.look.gap_above)
        });
        let gap_subscription = cx.subscribe_in(
            &gap_above,
            window,
            |settings, _, event: &SliderEvent, window, cx| match event {
                SliderEvent::Change(_) => cx.notify(),
                SliderEvent::Release(value) => settings.set_look(
                    SectionOverrides {
                        gap_above: Some(value.start()),
                        ..SectionOverrides::default()
                    },
                    window,
                    cx,
                ),
            },
        );
        let subscriptions = keywords_label
            .iter()
            .map(|input| {
                cx.subscribe_in(
                    input,
                    window,
                    |settings, input, event: &InputEvent, window, cx| {
                        if matches!(event, InputEvent::Change) {
                            let value = input.read(cx).value().to_string();
                            settings.set_keywords_label(value, window, cx);
                        }
                    },
                )
            })
            .chain(std::iter::once(gap_subscription))
            .collect();
        Self {
            editor,
            section,
            name,
            info,
            keywords_label,
            gap_above,
            focus: cx.focus_handle(),
            _subscriptions: subscriptions,
        }
    }

    fn set_keywords_label(&mut self, value: String, window: &mut Window, cx: &mut Context<Self>) {
        let field = FieldRef::new(self.section.clone(), FieldKind::KeywordsLabel);
        self.editor
            .update(cx, |editor, cx| {
                let target = editor
                    .session()
                    .editable_field(&field)
                    .map_or(TextTarget::Shared, |shown| shown.target());
                editor.apply(
                    Intent::SetText {
                        field,
                        value,
                        target,
                    },
                    window,
                    cx,
                );
            })
            .ok();
    }

    /// Reads the section's settings again after a change made elsewhere changed them.
    fn read_info(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let info = self
            .editor
            .upgrade()
            .and_then(|editor| editor.read(cx).session().section_info(&self.section));
        if let Some(info) = info {
            let gap = info.look.gap_above;
            self.gap_above
                .update(cx, |slider, cx| slider.set_value(gap, window, cx));
            self.info = info;
        }
        cx.notify();
    }

    /// Lays `look` over what sections of this kind do differently in the open version.
    fn set_look(&mut self, look: SectionOverrides, window: &mut Window, cx: &mut Context<Self>) {
        let (kind, section) = (self.info.kind, self.section.clone());
        self.editor
            .update(cx, |editor, cx| {
                editor.apply(Intent::CustomizeSection { kind, look }, window, cx);
                editor.picker_follows_top(&section, cx);
            })
            .ok();
        self.read_info(window, cx);
    }

    /// Sections of this kind follow the version's theme in everything again.
    fn reset_look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (kind, section) = (self.info.kind, self.section.clone());
        self.editor
            .update(cx, |editor, cx| {
                editor.apply(Intent::ResetSectionLook { kind }, window, cx);
                editor.picker_follows_top(&section, cx);
            })
            .ok();
        self.read_info(window, cx);
    }

    /// A row of choices of the look, `selected` marked.
    fn look_tabs<T: Copy + PartialEq + 'static>(
        id: &'static str,
        choices: &[(T, String)],
        selected: T,
        set: fn(T) -> SectionOverrides,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<T> {
        let index = choices
            .iter()
            .position(|(choice, _)| *choice == selected)
            .unwrap_or(usize::MAX);
        let values: Vec<T> = choices.iter().map(|(choice, _)| *choice).collect();
        TabBar::new(id)
            .segmented()
            .small()
            .selected_index(index)
            .on_click(cx.listener(move |settings, index: &usize, window, cx| {
                if let Some(choice) = values.get(*index) {
                    settings.set_look(set(*choice), window, cx);
                }
            }))
            .children(
                choices
                    .iter()
                    .map(|(_, label)| Tab::new().label(label.clone()).flex_1()),
            )
    }

    /// How sections of this kind look in the open version: what they do differently from its
    /// theme, and the way back to the theme.
    fn render_look(&self, cx: &Context<Self>) -> impl IntoElement {
        let look = self.info.look;
        let entries = self.info.body == BodyKind::Entries;
        let gap = self.gap_above.read(cx).value().start().round();
        v_flex()
            .gap_3()
            .child(rg_ui::heading(tr("Look in this version"), cx))
            .child(
                v_form()
                    .when(entries, |form| {
                        form.child(field().label(tr("Entries").into_owned()).child(
                            Self::look_tabs(
                                "section-look-entries",
                                &ENTRIES.map(|style| (style, entries_name(style))),
                                look.entries,
                                |entries| SectionOverrides {
                                    entries: Some(entries),
                                    ..SectionOverrides::default()
                                },
                                cx,
                            ),
                        ))
                        .child(
                            field()
                                .label(tr("Keywords line").into_owned())
                                .child(Self::look_tabs(
                                    "section-look-keywords",
                                    &KEYWORDS.map(|color| (color, keywords_name(color))),
                                    look.keywords,
                                    |keywords| SectionOverrides {
                                        keywords: Some(keywords),
                                        ..SectionOverrides::default()
                                    },
                                    cx,
                                )),
                        )
                    })
                    .child(
                        field().label(tr("Space above").into_owned()).child(
                            h_flex()
                                .gap_3()
                                .items_center()
                                .child(div().flex_1().child(Slider::new(&self.gap_above)))
                                .child(div().w(px(GAP_VALUE_WIDTH)).text_right().child(
                                    rg_ui::caption(trf("{value} pt", &[("value", &gap)]), cx),
                                )),
                        ),
                    ),
            )
            .child(if look.own {
                ListItem::new("section-look-reset")
                    .child(
                        h_flex()
                            .gap_2()
                            .text_sm()
                            .child(Icon::new(IconName::Undo2).small())
                            .child(tr("Follow the theme again")),
                    )
                    .on_click(cx.listener(|settings, _, window, cx| {
                        settings.reset_look(window, cx);
                    }))
                    .into_any_element()
            } else {
                rg_ui::caption(
                    tr("Follows the theme. A change here is for sections of this kind only."),
                    cx,
                )
                .into_any_element()
            })
    }

    fn show_items(&mut self, display: ItemsDisplay, window: &mut Window, cx: &mut Context<Self>) {
        self.info.items = display;
        let section = self.section.clone();
        self.editor
            .update(cx, |editor, cx| {
                editor.apply(Intent::SetItemsDisplay { section, display }, window, cx);
            })
            .ok();
        cx.notify();
    }

    /// Shows the free section as a text, a bulleted list or a list in a row. A text and a list
    /// are sections of different kinds, so the section that takes its place gets the settings.
    fn set_form(&mut self, form: SectionForm, window: &mut Window, cx: &mut Context<Self>) {
        let section = self.section.clone();
        let replaced = self
            .editor
            .update(cx, |editor, cx| {
                let done = editor.session().apply(Intent::SetSectionForm {
                    section: section.clone(),
                    form,
                });
                let created = done
                    .as_ref()
                    .ok()
                    .and_then(|change| change.created.first().cloned());
                // The settings move to the new section before the page is read back, which
                // closes a picker whose section is gone.
                if let Some(created) = &created {
                    editor.section_replaced(&section, created, window, cx);
                }
                editor.after(done, window, cx);
                created
            })
            .ok()
            .flatten();
        if let Some(created) = replaced {
            self.section = created;
        }
        let info = self
            .editor
            .upgrade()
            .and_then(|editor| editor.read(cx).session().section_info(&self.section));
        if let Some(info) = info {
            self.info = info;
        }
        cx.notify();
    }

    /// "Text", "Bulleted list" or "List in a row", for the free sections.
    fn render_form(&self, cx: &Context<Self>) -> Field {
        let selected = match self.info.form {
            Some(SectionForm::Text) | None => 0,
            Some(SectionForm::BulletedList) => 1,
            Some(SectionForm::ListInRow) => 2,
        };
        field().label(tr("Show as").into_owned()).child(
            TabBar::new("section-form")
                .segmented()
                .small()
                .selected_index(selected)
                .on_click(cx.listener(|settings, index: &usize, window, cx| {
                    let form = match index {
                        0 => SectionForm::Text,
                        1 => SectionForm::BulletedList,
                        _ => SectionForm::ListInRow,
                    };
                    settings.set_form(form, window, cx);
                }))
                .child(Tab::new().label(tr("Text")).flex_1())
                .child(Tab::new().label(tr("Bulleted list")).flex_1())
                .child(Tab::new().label(tr("List in a row")).flex_1()),
        )
    }

    /// Hides the section in the open version, or leaves it out of the open language in every
    /// version; the outline's eye brings it back.
    fn hide(&mut self, in_language: bool, window: &mut Window, cx: &mut Context<Self>) {
        let node = self.section.clone();
        self.editor
            .update(cx, |editor, cx| {
                editor.drop_picker(window, cx);
                editor.forget_hover();
                let intent = if in_language {
                    let lang = editor.session().language().clone();
                    Intent::SetShownInLanguage {
                        node,
                        lang,
                        shown: false,
                    }
                } else {
                    Intent::SetIncluded {
                        node,
                        included: false,
                    }
                };
                editor.apply(intent, window, cx);
            })
            .ok();
    }

    fn delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (section, name) = (self.section.clone(), self.name.clone());
        self.editor
            .update(cx, |editor, cx| {
                editor.drop_picker(window, cx);
                flows::delete_section(editor, &section, &name, window, cx);
            })
            .ok();
    }

    /// "In a row" or "As bullets", for the sections that hold items.
    fn render_items(&self, cx: &Context<Self>) -> Field {
        let selected = usize::from(self.info.items == ItemsDisplay::AsBullets);
        field().label(tr("Show the items").into_owned()).child(
            TabBar::new("section-items")
                .segmented()
                .small()
                .selected_index(selected)
                .on_click(cx.listener(|settings, index: &usize, window, cx| {
                    let display = if *index == 1 {
                        ItemsDisplay::AsBullets
                    } else {
                        ItemsDisplay::InRow
                    };
                    settings.show_items(display, window, cx);
                }))
                .child(Tab::new().label(tr("In a row")).flex_1())
                .child(Tab::new().label(tr("As bullets")).flex_1()),
        )
    }
}

impl Focusable for SectionSettings {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.keywords_label
            .as_ref()
            .map_or_else(|| self.focus.clone(), |input| input.focus_handle(cx))
    }
}

impl Render for SectionSettings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (version, language) = self.editor.upgrade().map_or_default(|editor| {
            let editor = editor.read(cx);
            let language = editor.session().language_to_hide_in().map(language_name);
            (editor.location().1.to_owned(), language)
        });
        let form = self.info.form.is_some();
        let items = !form && matches!(self.info.body, BodyKind::SkillGroups | BodyKind::Items);
        let has_settings = form || items || self.keywords_label.is_some();
        let danger = cx.theme().danger;
        v_flex()
            .track_focus(&self.focus)
            .gap_3()
            .child(rg_ui::heading(
                trf("{name} settings", &[("name", &self.name)]),
                cx,
            ))
            .when(has_settings, |body| {
                body.child(
                    v_form()
                        .when(form, |body| body.child(self.render_form(cx)))
                        .when(items, |form| form.child(self.render_items(cx)))
                        .when_some(self.keywords_label.as_ref(), |form, input| {
                            form.child(
                                field()
                                    .label(tr("Label before keywords").into_owned())
                                    .description(
                                        tr("Printed before the keywords of each entry")
                                            .into_owned(),
                                    )
                                    .child(Input::new(input).small()),
                            )
                        }),
                )
                .child(Separator::horizontal())
            })
            .child(self.render_look(cx))
            .child(Separator::horizontal())
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        ListItem::new("section-hide")
                            .child(
                                h_flex()
                                    .gap_2()
                                    .text_sm()
                                    .child(Icon::new(IconName::EyeOff).small())
                                    .child(trf("Hide in \"{version}\"", &[("version", &version)])),
                            )
                            .on_click(cx.listener(|settings, _, window, cx| {
                                settings.hide(false, window, cx);
                            })),
                    )
                    .when_some(language, |list, language| {
                        list.child(
                            ListItem::new("section-hide-language")
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .text_sm()
                                        .child(Icon::new(IconName::Languages).small())
                                        .child(trf(
                                            "Hide in {language}, in every version",
                                            &[("language", &language)],
                                        )),
                                )
                                .on_click(cx.listener(|settings, _, window, cx| {
                                    settings.hide(true, window, cx);
                                })),
                        )
                    })
                    .child(
                        ListItem::new("section-delete")
                            .child(
                                h_flex()
                                    .gap_2()
                                    .text_sm()
                                    .text_color(danger)
                                    .child(Icon::new(IconName::Trash).small())
                                    .child(tr("Delete this section")),
                            )
                            .on_click(cx.listener(|settings, _, window, cx| {
                                settings.delete(window, cx);
                            })),
                    ),
            )
    }
}
