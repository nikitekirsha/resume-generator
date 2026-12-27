//! How the library looks: the title bar with the search, the sidebar and the cards.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::sidebar::{
    Sidebar, SidebarGroup, SidebarItem as _, SidebarMenu, SidebarMenuItem,
};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window, div, px,
};
use rg_i18n::{tr, trf};
use rg_session::{LibraryFilter, TrashListing};

use super::card::{start_card, tile};
use super::{CONTEXT, Library, SIDEBAR_WIDTH, flows};
use crate::agents::AgentsHandle;
use crate::commands::OpenSettings;

/// The width of the search field in the title bar.
const SEARCH_WIDTH: f32 = 320.;

impl Render for Library {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title_bar = crate::app_actions::main_title_bar().child(
            h_flex().w_full().pr_3().justify_center().child(
                div().w(px(SEARCH_WIDTH)).child(
                    Input::new(&self.search)
                        .id("search")
                        .small()
                        .cleanable(true)
                        .prefix(Icon::new(IconName::Search).small()),
                ),
            ),
        );
        v_flex()
            .id("library")
            .size_full()
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_up))
            .on_action(cx.listener(Self::select_down))
            .on_action(cx.listener(Self::open_selected))
            .on_action(cx.listener(Self::trash_selected))
            .on_action(cx.listener(Self::stop_ticking_now))
            .on_action(cx.listener(Self::duplicate_selected))
            .on_action(cx.listener(Self::export_selected))
            .on_action(cx.listener(Self::focus_search))
            .on_action(cx.listener(Self::open_palette))
            .child(title_bar)
            .children(crate::updates::notice(cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .items_start()
                    .child(self.sidebar(window, cx))
                    .child(div().flex_1().h_full().min_w_0().child(self.body(cx))),
            )
    }
}

impl Library {
    fn sidebar(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let list = |id: &'static str, label, icon, filter, count: Option<usize>| {
            let entity = entity.clone();
            SidebarMenuItem::new(label)
                .id(id)
                .icon(icon)
                .active(self.filter == filter)
                .when_some(count, |item, count| {
                    item.suffix(move |_, cx| rg_ui::caption(count.to_string(), cx))
                })
                .on_click(move |_, _, cx| entity.update(cx, |library, cx| library.show(filter, cx)))
        };
        let lists = SidebarMenu::new()
            .child(list(
                "list-all",
                tr("All resumes"),
                IconName::LibraryBig,
                LibraryFilter::All,
                Some(self.counts.all),
            ))
            .child(list(
                "list-recent",
                tr("Recent"),
                IconName::Clock,
                LibraryFilter::Recent,
                None,
            ))
            .child(list(
                "list-archived",
                tr("Archived"),
                IconName::Archive,
                LibraryFilter::Archived,
                Some(self.counts.archived),
            ))
            .child(list(
                "list-trash",
                tr("Trash"),
                IconName::Trash,
                LibraryFilter::Trash,
                Some(self.counts.trashed),
            ));
        let server_on = cx.global::<AgentsHandle>().0.read(cx).is_on();
        let proposals = self.counts.proposals;
        let footer = SidebarMenu::new()
            .child(
                SidebarMenuItem::new(tr("Agents"))
                    .id("agents")
                    .icon(IconName::Bot)
                    .when(proposals > 0, |item| {
                        item.suffix(move |_, _| Tag::info().small().child(proposals.to_string()))
                    })
                    .when(server_on && proposals == 0, |item| {
                        item.suffix(|_, _| Tag::success().small().child(tr("On")))
                    })
                    .on_click(|_, _, cx| crate::settings::open(crate::settings::Pane::Agents, cx)),
            )
            .child(
                SidebarMenuItem::new(tr("Settings"))
                    .id("settings")
                    .icon(IconName::Settings)
                    .suffix(|window, _| {
                        div().children(Kbd::binding_for_action(&OpenSettings, None, window))
                    })
                    .on_click(|_, _, cx| crate::settings::open(crate::settings::Pane::General, cx)),
            );
        Sidebar::<SidebarGroup<SidebarMenu>>::new("library-lists")
            .w(px(SIDEBAR_WIDTH))
            .child(SidebarGroup::new(tr("Resumes")).child(lists))
            .footer(
                div()
                    .w_full()
                    .child(footer.render("library-footer", window, cx)),
            )
    }

    fn body(&self, cx: &mut Context<Self>) -> AnyElement {
        let query = self.search.read(cx).value();
        if let Some(problem) = &self.problem {
            return v_flex()
                .p_6()
                .child(rg_ui::problem(problem.clone(), cx))
                .into_any_element();
        }
        if self.items.is_empty() && query.is_empty() && self.filter == LibraryFilter::All {
            return rg_ui::empty_state(
                IconName::FilePlus,
                tr("No resumes yet"),
                tr("Start with a blank resume, open a JSON copy, or ask an agent to write one."),
                vec![
                    Self::new_resume_button("empty-new-resume", cx).into_any_element(),
                    Self::json_copy_button(cx).into_any_element(),
                    Button::new("empty-ask-agent")
                        .outline()
                        .icon(IconName::Bot)
                        .label(tr("Ask an agent"))
                        .on_click(|_, _, cx| {
                            crate::settings::open(crate::settings::Pane::Agents, cx);
                        })
                        .into_any_element(),
                ],
            )
            .into_any_element();
        }
        let ticked = Some(self.ticked.len()).filter(|count| *count > 0);
        let title = match ticked {
            Some(count) => trf("Selected: {count}", &[("count", &count)]),
            None => filter_title(self.filter),
        };
        let header = h_flex()
            .justify_between()
            .items_center()
            .child(div().text_lg().font_semibold().child(title))
            .map(|header| match ticked {
                Some(_) => header.child(self.ticking_buttons(cx)),
                None if self.filter == LibraryFilter::Trash => header,
                None => header.child(Self::new_resume_button("new-resume", cx)),
            });
        let content = if self.filter == LibraryFilter::Trash {
            self.trash_list(&query, cx)
        } else if self.items.is_empty() {
            self.empty_list(&query, cx)
        } else {
            let now = jiff::Timestamp::now();
            let zone = jiff::tz::TimeZone::system();
            let entity = cx.entity();
            let tiles = self.items.iter().map(|item| {
                let selected = self.selected.as_deref() == Some(item.key().as_str());
                let ticked = ticked.map(|_| self.ticked.contains(&item.key()));
                tile(
                    item,
                    selected,
                    ticked,
                    self.thumbnails.get(item),
                    item.meta(now, &zone),
                    entity.clone(),
                    cx,
                )
            });
            let cards = h_flex().flex_wrap().gap_6().items_start().children(tiles);
            if self.filter == LibraryFilter::All {
                rg_ui::section(tr("Your resumes"), cx)
                    .child(cards)
                    .into_any_element()
            } else {
                cards.into_any_element()
            }
        };
        let starts = self.filter == LibraryFilter::All && query.is_empty();
        v_flex()
            .id("library-scroll")
            .size_full()
            .overflow_y_scroll()
            .p_6()
            .gap_6()
            .child(header)
            .when(starts, |body| body.child(Self::start_cards(cx)))
            .child(content)
            .into_any_element()
    }

    fn start_cards(cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let json_copy = entity.clone();
        let blank = entity;
        rg_ui::section(tr("Start from"), cx).child(
            h_flex()
                .w_full()
                .gap_4()
                .child(
                    start_card(
                        "start-agent",
                        IconName::Bot,
                        tr("Ask an agent"),
                        tr("Claude Code, Cursor and others"),
                        cx,
                    )
                    .on_click(|_, _, cx| crate::settings::open(crate::settings::Pane::Agents, cx)),
                )
                .child(
                    start_card(
                        "start-blank",
                        IconName::Plus,
                        tr("Blank resume"),
                        tr("Start from an empty page"),
                        cx,
                    )
                    .on_click(move |_, window, cx| {
                        blank.update(cx, |library, cx| flows::new_resume(library, window, cx));
                    }),
                )
                .child(
                    start_card(
                        "start-json-copy",
                        IconName::Braces,
                        tr("Open a JSON copy"),
                        tr("A resume saved from this app"),
                        cx,
                    )
                    .on_click(move |_, window, cx| {
                        json_copy.update(cx, |library, cx| {
                            flows::open_json_copy(library, window, cx);
                        });
                    })
                    .test_support(),
                ),
        )
    }

    /// The deleted resumes, each with Put back and Delete now, under what the Trash is.
    fn trash_list(&self, query: &str, cx: &mut Context<Self>) -> AnyElement {
        if self.trash.is_empty() && query.is_empty() {
            return rg_ui::empty_state(
                IconName::Trash,
                tr("The Trash is empty"),
                tr("Deleted resumes stay here for 30 days. Then they are removed with their version history."),
                Vec::new(),
            )
            .into_any_element();
        }
        if self.trash.is_empty() {
            return self.empty_list(query, cx);
        }
        let now = jiff::Timestamp::now();
        let zone = jiff::tz::TimeZone::system();
        let about = rg_ui::caption(
            tr(
                "Deleted resumes stay here for 30 days. Then they are removed with their version history.",
            ),
            cx,
        );
        let rows: Vec<_> = self
            .trash
            .iter()
            .enumerate()
            .map(|(row, listing)| trash_row(row, listing, listing.meta(now, &zone), cx))
            .collect();
        v_flex()
            .gap_4()
            .child(about)
            .child(v_flex().gap_2().children(rows))
            .into_any_element()
    }

    fn empty_list(&self, query: &str, cx: &mut Context<Self>) -> AnyElement {
        if !query.is_empty() {
            let entity = cx.entity();
            return rg_ui::empty_state(
                IconName::SearchX,
                trf("Nothing matches \"{query}\"", &[("query", &query)]),
                tr("Search looks at resume names, version names, job titles and employers."),
                vec![
                    Button::new("clear-search")
                        .outline()
                        .label(tr("Clear search"))
                        .on_click(move |_, window, cx| {
                            entity.update(cx, |library, cx| library.clear_search(window, cx));
                        })
                        .into_any_element(),
                ],
            )
            .into_any_element();
        }
        let (icon, title, text) = match self.filter {
            LibraryFilter::Recent => (
                IconName::Clock,
                tr("Nothing opened lately"),
                tr("Resumes you opened in the last 14 days are listed here."),
            ),
            _ => (
                IconName::Archive,
                tr("Nothing archived"),
                tr(
                    "Archive a resume from its menu to keep it out of the way. It stays here until you bring it back.",
                ),
            ),
        };
        rg_ui::empty_state(icon, title, text, Vec::new()).into_any_element()
    }

    fn new_resume_button(id: &'static str, cx: &mut Context<Self>) -> Button {
        let entity = cx.entity();
        Button::new(id)
            .primary()
            .icon(IconName::Plus)
            .label(tr("New resume"))
            .disabled(crate::backups::holding_library(cx).is_some())
            .on_click(move |_, window, cx| {
                entity.update(cx, |library, cx| flows::new_resume(library, window, cx));
            })
    }

    /// What is done with the ticked cards, in place of "New resume" while several are chosen.
    /// The first button ticks every card, and unticks them once all are ticked, which ends the
    /// choosing.
    fn ticking_buttons(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (all, trash) = (cx.entity(), cx.entity());
        let all_ticked = self.all_ticked();
        let label = if all_ticked {
            tr("Deselect all")
        } else {
            tr("Select all")
        };
        rg_ui::buttons()
            .child(
                Button::new("tick-all")
                    .outline()
                    .label(label)
                    .on_click(move |_, _, cx| {
                        all.update(cx, |library, cx| {
                            if all_ticked {
                                library.untick_all(cx);
                            } else {
                                library.tick_all(cx);
                            }
                        });
                    }),
            )
            .child(
                Button::new("trash-ticked")
                    .danger()
                    .icon(IconName::Trash)
                    .label(tr("Move to Trash"))
                    .disabled(crate::backups::holding_library(cx).is_some())
                    .on_click(move |_, window, cx| {
                        trash.update(cx, |library, cx| flows::trash_ticked(library, window, cx));
                    }),
            )
    }

    fn json_copy_button(cx: &mut Context<Self>) -> Button {
        let entity = cx.entity();
        Button::new("empty-json-copy")
            .outline()
            .icon(IconName::Braces)
            .label(tr("Open a JSON copy"))
            .disabled(crate::backups::holding_library(cx).is_some())
            .on_click(move |_, window, cx| {
                entity.update(cx, |library, cx| flows::open_json_copy(library, window, cx));
            })
    }
}

/// The title of a list of the sidebar.
fn filter_title(filter: LibraryFilter) -> String {
    match filter {
        LibraryFilter::All => tr("All resumes"),
        LibraryFilter::Recent => tr("Recent"),
        LibraryFilter::Archived => tr("Archived"),
        LibraryFilter::Trash => tr("Trash"),
    }
    .into_owned()
}

/// A deleted resume in the Trash: its name, when it was deleted and when it goes, Put back and
/// Delete now.
fn trash_row(
    row: usize,
    listing: &TrashListing,
    meta: String,
    cx: &mut Context<Library>,
) -> impl IntoElement + use<> {
    let (back, delete) = (listing.clone(), listing.clone());
    let held = crate::backups::holding_library(cx).is_some();
    rg_ui::card(cx)
        .id(("trash-row", row))
        .w_full()
        .px_4()
        .py_3()
        .child(
            h_flex()
                .w_full()
                .gap_3()
                .items_center()
                .child(Icon::new(IconName::FileText).text_color(cx.theme().muted_foreground))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(div().truncate().child(listing.name.clone()))
                        .child(rg_ui::caption(meta, cx).truncate()),
                )
                .child(
                    rg_ui::buttons()
                        .child(
                            Button::new(("put-back", row))
                                .outline()
                                .small()
                                .icon(IconName::ArchiveRestore)
                                .label(tr("Put back"))
                                .disabled(held)
                                .on_click(cx.listener(move |library, _, window, cx| {
                                    flows::put_back(library, &back, window, cx);
                                })),
                        )
                        .child(
                            Button::new(("delete-now", row))
                                .ghost()
                                .danger()
                                .small()
                                .label(tr("Delete now"))
                                .disabled(held)
                                .on_click(cx.listener(move |library, _, window, cx| {
                                    flows::delete_now(library, &delete, window, cx);
                                })),
                        ),
                ),
        )
}
