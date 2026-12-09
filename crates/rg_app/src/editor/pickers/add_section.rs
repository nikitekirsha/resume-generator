//! The sections that can be added, as a menu under the block or the button that asked: a field
//! that finds a section by its name, and the kinds that match. Return adds the first one.

use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::list::ListItem;
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable, IntoElement, ParentElement as _,
    Render, Styled as _, Subscription, WeakEntity, Window,
};
use rg_i18n::tr;
use rg_model::{NodeId, SectionKind};

use super::super::Editor;
use super::super::outline::{section_icon, section_kind_name};

/// The menu of sections to add.
pub struct AddSectionMenu {
    editor: WeakEntity<Editor>,
    after: Option<NodeId>,
    kinds: Vec<SectionKind>,
    query: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

impl AddSectionMenu {
    /// The menu of `kinds`, adding below the section `after` (at the end without one).
    pub fn new(
        editor: WeakEntity<Editor>,
        after: Option<NodeId>,
        kinds: Vec<SectionKind>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let query = cx.new(|cx| InputState::new(window, cx).placeholder(tr("Find a section")));
        let subscriptions = vec![cx.subscribe_in(&query, window, Self::query_event)];
        Self {
            editor,
            after,
            kinds,
            query,
            _subscriptions: subscriptions,
        }
    }

    /// The query changed, or Return adds the first section that matches.
    fn query_event(
        &mut self,
        _: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Change => cx.notify(),
            InputEvent::PressEnter { .. } => {
                if let Some(kind) = self.shown(cx).first().copied() {
                    self.add(kind, window, cx);
                }
            }
            _ => {}
        }
    }

    /// The kinds whose name matches what is typed, the best match first.
    fn shown(&self, cx: &App) -> Vec<SectionKind> {
        let query = self.query.read(cx).value();
        let mut ranked: Vec<(u8, usize, SectionKind)> = self
            .kinds
            .iter()
            .enumerate()
            .filter_map(|(index, kind)| {
                Some((
                    rg_ui::rank(&query, &section_kind_name(*kind))?,
                    index,
                    *kind,
                ))
            })
            .collect();
        ranked.sort_unstable_by_key(|(rank, index, _)| (*rank, *index));
        ranked.into_iter().map(|(_, _, kind)| kind).collect()
    }

    /// Adds a section of `kind` and closes the menu; a text section is edited at once.
    fn add(&mut self, kind: SectionKind, window: &mut Window, cx: &mut Context<Self>) {
        let after = self.after.clone();
        self.editor
            .update(cx, |editor, cx| {
                editor.drop_picker(window, cx);
                let added = editor.session().insert_section(kind, after.as_ref());
                editor.edit_created(added, window, cx);
            })
            .ok();
    }
}

impl Focusable for AddSectionMenu {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.query.focus_handle(cx)
    }
}

impl Render for AddSectionMenu {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap_1()
            .child(
                Input::new(&self.query)
                    .small()
                    .prefix(Icon::new(IconName::Search).small()),
            )
            .children(self.shown(cx).into_iter().enumerate().map(|(index, kind)| {
                ListItem::new(("add-section", index))
                    .child(
                        h_flex()
                            .text_sm()
                            .gap_2()
                            .child(Icon::new(section_icon(kind)).small())
                            .child(section_kind_name(kind)),
                    )
                    .on_click(cx.listener(move |menu, _, window, cx| menu.add(kind, window, cx)))
            }))
    }
}
