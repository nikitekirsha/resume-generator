//! A card of the library and a "Start from" card.

use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Div, ElementId, Entity, Image, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, Stateful, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, div, img, px,
};
use rg_i18n::{tr, trf};
use rg_session::{CardAction, LibraryItem};

use super::{CARD_WIDTH, Library, THUMBNAIL_HEIGHT, THUMBNAIL_WIDTH, can_tick, flows};
use crate::notices::show_file_label;

/// The element id of the card with `key`.
pub fn card_id(key: &str) -> ElementId {
    ElementId::Name(SharedString::from(format!("card-{key}")))
}

/// The checkbox in the corner of the card with `key`. It only shows the tick: the card takes
/// the click. It is drawn for the white page under it, which the kit's checkbox is not.
fn tick_box(key: &str, ticked: bool, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let (fill, edge) = if ticked {
        (theme.primary, theme.primary)
    } else {
        (gpui_kit::white(), theme.muted_foreground)
    };
    div()
        .id(ElementId::Name(SharedString::from(format!("tick-{key}"))))
        .absolute()
        .top_2()
        .left_2()
        .size_5()
        .flex()
        .items_center()
        .justify_center()
        .rounded(theme.radius)
        .border_1()
        .border_color(edge)
        .bg(fill)
        .text_color(theme.primary_foreground)
        .when(ticked, |tick| {
            tick.child(Icon::new(IconName::Check).small())
        })
        .test_support()
}

/// A card: the first page, the title, the meta line. A click opens it, and its context menu
/// lists what can be done with it. While several cards are chosen, `ticked` says whether this
/// one is among them: the card shows a checkbox, a click ticks it and it has no menu.
pub fn tile(
    item: &LibraryItem,
    selected: bool,
    ticked: Option<bool>,
    thumbnail: Option<Arc<Image>>,
    meta: String,
    library: Entity<Library>,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let key = item.key();
    let border = if selected || ticked == Some(true) {
        theme.primary
    } else {
        theme.border
    };
    let hover_border = rg_ui::hover_border(cx);
    let sheet = sheet(item, thumbnail, cx);
    let opens = ticked.is_none() && item.primary_action().is_some();
    let tooltip = opens.then(|| {
        let open = trf("Open {name}", &[("name", &item.name())]);
        match item.version_names() {
            Some(versions) => format!("{open}\n{versions}"),
            None => open,
        }
    });
    let menu_item = item.clone();
    let click_item = item.clone();
    let menu_library = library.clone();
    let card = v_flex()
        .id(card_id(&key))
        .group("card")
        .w(px(CARD_WIDTH))
        .gap_2()
        .cursor_pointer()
        .child(
            rg_ui::card(cx)
                .relative()
                .overflow_hidden()
                .border_color(border)
                .when(!selected && ticked != Some(true), |card| {
                    card.group_hover("card", move |style| style.border_color(hover_border))
                })
                .child(sheet)
                .when_some(ticked.filter(|_| can_tick(item)), |card, ticked| {
                    card.child(tick_box(&key, ticked, cx))
                }),
        )
        .child(
            v_flex()
                .gap_1()
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .justify_between()
                        .child(div().min_w_0().flex_1().truncate().child(item.name()))
                        .when(item.proposal_waiting(), |row| {
                            row.child(Tag::info().small().child(tr("Proposal")))
                        }),
                )
                .child(rg_ui::caption(meta, cx).truncate()),
        )
        .when_some(tooltip, |card, tooltip| {
            card.tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
        })
        .on_click(move |_, window, cx| {
            library.update(cx, |library, cx| {
                library.select(&click_item.key(), cx);
                library.focus.focus(window, cx);
                library.activate(&click_item, window, cx);
            });
        })
        .test_support();
    if ticked.is_some() {
        return card.into_any_element();
    }
    card.context_menu(move |menu, _, cx| card_menu(menu, &menu_item, &menu_library, cx))
        .into_any_element()
}

/// The first page of a card, or an icon in its place while there is no picture of it.
fn sheet(item: &LibraryItem, thumbnail: Option<Arc<Image>>, cx: &App) -> AnyElement {
    let theme = cx.theme();
    // The page sits inside the card's border, so its corners follow the border's inner edge.
    // Clipping does not round corners: the image is rounded itself.
    let inner_radius = theme.radius_lg - px(1.);
    match thumbnail {
        // A sheet of the card's height, so pages of every paper size line up at the top.
        Some(image) => div()
            .w(px(THUMBNAIL_WIDTH))
            .h(px(THUMBNAIL_HEIGHT))
            .overflow_hidden()
            .rounded(inner_radius)
            .bg(gpui_kit::white())
            .flex()
            .flex_col()
            .child(
                img(image)
                    .w(px(THUMBNAIL_WIDTH))
                    .flex_none()
                    .rounded(inner_radius),
            )
            .into_any_element(),
        None => div()
            .w(px(THUMBNAIL_WIDTH))
            .h(px(THUMBNAIL_HEIGHT))
            .flex()
            .items_center()
            .justify_center()
            .text_color(theme.muted_foreground)
            .child(Icon::new(placeholder_icon(item)).large())
            .into_any_element(),
    }
}

/// The menu of a card: its actions in order, housekeeping after a separator. While the library
/// is restored or moved, only Show file works.
fn card_menu(
    mut menu: PopupMenu,
    item: &LibraryItem,
    library: &Entity<Library>,
    cx: &App,
) -> PopupMenu {
    let held = crate::backups::holding_library(cx).is_some();
    let mut separated = false;
    for action in item.actions() {
        if action.is_housekeeping() && !separated {
            menu = menu.separator();
            separated = true;
            if can_tick(item) {
                menu = menu.item(tick_entry(item, library, held));
            }
        }
        let (label, icon) = describe(action);
        let (item, library) = (item.clone(), library.clone());
        let entry = PopupMenuItem::new(label)
            .icon(icon)
            .when(action == CardAction::MoveToTrash, PopupMenuItem::danger)
            .disabled(held && action != CardAction::ShowFile)
            .on_click(move |_, window, cx| {
                library.update(cx, |library, cx| {
                    library.select(&item.key(), cx);
                    flows::run(action, &item, library, window, cx);
                });
            });
        menu = menu.item(entry);
    }
    menu
}

/// "Select": starts choosing several cards with this one, to move them to the Trash together.
fn tick_entry(item: &LibraryItem, library: &Entity<Library>, held: bool) -> PopupMenuItem {
    let (key, library) = (item.key(), library.clone());
    PopupMenuItem::new(tr("Select").into_owned())
        .icon(IconName::CircleCheck)
        .disabled(held)
        .on_click(move |_, _, cx| {
            library.update(cx, |library, cx| library.tick(&key, cx));
        })
}

/// The menu label and icon of an action.
fn describe(action: CardAction) -> (String, IconName) {
    let (label, icon) = match action {
        CardAction::Open => (tr("Open"), IconName::FolderOpen),
        CardAction::Rename => (tr("Rename"), IconName::Pencil),
        CardAction::Duplicate => (tr("Duplicate"), IconName::Copy),
        CardAction::ExportPdf => (tr("Export PDF"), IconName::FileDown),
        CardAction::DownloadJson => (tr("Download JSON copy"), IconName::Braces),
        CardAction::ShowFile => (show_file_label(), IconName::Folder),
        CardAction::RestoreSavedState => (tr("Restore a saved state"), IconName::RotateCcw),
        CardAction::Archive => (tr("Archive"), IconName::Archive),
        CardAction::Unarchive => (tr("Unarchive"), IconName::ArchiveRestore),
        CardAction::MoveToTrash => (tr("Move to Trash"), IconName::Trash),
    };
    (label.into_owned(), icon)
}

fn placeholder_icon(item: &LibraryItem) -> IconName {
    match item {
        LibraryItem::Resume(_) => IconName::FileText,
        LibraryItem::Damaged { .. } => IconName::FileX,
    }
}

/// A "Start from" card: icon, title and one line; the caller says what a click does.
pub fn start_card(
    id: &'static str,
    icon: IconName,
    title: impl Into<SharedString>,
    text: impl Into<SharedString>,
    cx: &App,
) -> Stateful<Div> {
    let hover_border = rg_ui::hover_border(cx);
    rg_ui::card(cx)
        .id(id)
        .flex_1()
        .p_4()
        .cursor_pointer()
        .hover(move |style| style.border_color(hover_border))
        .child(
            v_flex()
                .gap_1()
                .child(
                    Icon::new(icon)
                        .small()
                        .mb_2()
                        .text_color(cx.theme().muted_foreground),
                )
                .child(div().font_semibold().child(title.into()))
                .child(rg_ui::caption(text, cx)),
        )
}
