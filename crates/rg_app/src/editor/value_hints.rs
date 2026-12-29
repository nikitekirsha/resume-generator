//! The values of the page that open a picker (the dates and the link of an entry, a contact), and the photo,
//! show a hand and say, when the pointer rests on them, what a click does.

use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::{
    AnyElement, InteractiveElement as _, IntoElement, SharedString,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, div, px,
};
use rg_i18n::tr;
use rg_scene::{Item, SourceTarget, ValueKind};

use super::Editor;

impl Editor {
    /// The hints over the values on page `page` drawn at `pixels` per point; nothing while a
    /// picker is open.
    pub(super) fn value_hints_on(&self, page: usize, pixels: f32) -> Vec<AnyElement> {
        let Some(shown) = self.pages.get(page).filter(|_| self.picker.is_none()) else {
            return Vec::new();
        };
        shown
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Text(run) => Some(run),
                _ => None,
            })
            .filter_map(|run| {
                let SourceTarget::Value { node, value } = &run.source.as_ref()?.target else {
                    return None;
                };
                let hint = match value {
                    ValueKind::Dates => {
                        tr("Click to choose dates. Typing \"3/21\" or \"Mar 2021\" works too")
                    }
                    _ if self.session().contact(node).is_some() => {
                        tr("Click to edit. Phone numbers are formatted as you type")
                    }
                    ValueKind::Link => tr("Click to change the link"),
                    ValueKind::Email | ValueKind::Phone => return None,
                };
                Some((run.bounds(), SharedString::from(hint.into_owned())))
            })
            .enumerate()
            .map(|(index, (bounds, hint))| {
                div()
                    .id(("value-hint", index))
                    .absolute()
                    .left(px(bounds.x * pixels))
                    .top(px(bounds.y * pixels))
                    .w(px(bounds.width * pixels))
                    .h(px(bounds.height * pixels))
                    .cursor_pointer()
                    .tooltip(move |window, cx| Tooltip::new(hint.clone()).build(window, cx))
                    .into_any_element()
            })
            .collect()
    }

    /// The hint over the photo on page `page` drawn at `pixels` per point: a click opens its
    /// popover. Nothing while a picker is open.
    pub(super) fn photo_hint_on(&self, page: usize, pixels: f32) -> Option<AnyElement> {
        let shown = self.pages.get(page).filter(|_| self.picker.is_none())?;
        let photo = shown.items.iter().find_map(|item| match item {
            Item::Image(image) => Some(image.rect),
            _ => None,
        })?;
        let hint = SharedString::from(tr("Click to change or hide the photo").into_owned());
        Some(
            div()
                .id("photo-hint")
                .absolute()
                .left(px(photo.x * pixels))
                .top(px(photo.y * pixels))
                .w(px(photo.width * pixels))
                .h(px(photo.height * pixels))
                .cursor_pointer()
                .tooltip(move |window, cx| Tooltip::new(hint.clone()).build(window, cx))
                .test_support()
                .into_any_element(),
        )
    }
}
