//! The pickers of the page: a popover hanging under the text or the block it edits, for the
//! dates of an entry, a line of tags, a contact, the settings of a section and the sections to
//! add. One is open at a time; opening one ends editing text.

mod add_section;
mod contact;
mod dates;
mod section_settings;
mod tags;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::popover::Popover;
use gpui_kit::component::{ActiveTheme as _, Sizable as _};
use gpui_kit::{
    Anchor, AnyElement, AppContext as _, Context, Entity, FocusHandle, Focusable, IntoElement,
    ParentElement as _, Styled as _, Window, div, px,
};
use rg_model::{FieldKind, FieldRef, ItemsDisplay, NodeId};
use rg_scene::hit::lines;
use rg_scene::{Rect, SourceTarget, ValueKind};
use rg_session::{ContactInput, TagKind};

use super::Editor;
pub use add_section::AddSectionMenu;
pub use contact::ContactPicker;
pub use dates::DatesPicker;
pub use section_settings::SectionSettings;
pub use tags::TagsPicker;

/// The width of the dates picker.
const DATES_WIDTH: f32 = 260.;
/// The width of the tags picker.
const TAGS_WIDTH: f32 = 300.;
/// The width of the contact picker.
const CONTACT_WIDTH: f32 = 280.;
/// The width of the section settings.
const SETTINGS_WIDTH: f32 = 300.;
/// The width of the menu of sections to add.
const ADD_SECTION_WIDTH: f32 = 220.;
/// How far the tint over the text a picker edits reaches past the text.
const TINT_INSET: f32 = 2.;
/// How strong the tint over the text a picker edits is.
const TINT_OPACITY: f32 = 0.14;

/// What a picker edits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PickerKind {
    /// The dates of an entry.
    Dates {
        /// The entry.
        entry: NodeId,
    },
    /// A line of tags: the skills of a group, the keywords of an entry, the items of a list.
    Tags {
        /// The group, the entry or the section.
        owner: NodeId,
    },
    /// A contact, or a new one.
    Contact {
        /// The contact; `None` adds one.
        contact: Option<NodeId>,
        /// What a new contact starts as; an empty email address without it.
        draft: Option<ContactInput>,
    },
    /// The settings of a section.
    SectionSettings {
        /// The section.
        section: NodeId,
    },
    /// The sections that can be added.
    AddSection {
        /// The section they go below; `None` puts them at the end.
        after: Option<NodeId>,
    },
}

/// The view of an open picker.
#[derive(Clone)]
enum PickerView {
    Dates(Entity<DatesPicker>),
    Tags(Entity<TagsPicker>),
    Contact(Entity<ContactPicker>),
    SectionSettings(Entity<SectionSettings>),
    AddSection(Entity<AddSectionMenu>),
}

impl PickerView {
    fn element(&self) -> AnyElement {
        match self {
            Self::Dates(view) => view.clone().into_any_element(),
            Self::Tags(view) => view.clone().into_any_element(),
            Self::Contact(view) => view.clone().into_any_element(),
            Self::SectionSettings(view) => view.clone().into_any_element(),
            Self::AddSection(view) => view.clone().into_any_element(),
        }
    }

    fn focus(&self, cx: &gpui_kit::App) -> FocusHandle {
        match self {
            Self::Dates(view) => view.focus_handle(cx),
            Self::Tags(view) => view.focus_handle(cx),
            Self::Contact(view) => view.focus_handle(cx),
            Self::SectionSettings(view) => view.focus_handle(cx),
            Self::AddSection(view) => view.focus_handle(cx),
        }
    }

    fn width(&self) -> f32 {
        match self {
            Self::Dates(_) => DATES_WIDTH,
            Self::Tags(_) => TAGS_WIDTH,
            Self::Contact(_) => CONTACT_WIDTH,
            Self::SectionSettings(_) => SETTINGS_WIDTH,
            Self::AddSection(_) => ADD_SECTION_WIDTH,
        }
    }

    /// Whether the picker hangs from the right edge of what it edits, as the dates do.
    fn hangs_from_right(&self) -> bool {
        matches!(self, Self::Dates(_) | Self::SectionSettings(_))
    }

    /// Whether the text it edits is tinted while it is open.
    fn tints(&self) -> bool {
        matches!(self, Self::Dates(_) | Self::Tags(_) | Self::Contact(_))
    }
}

/// The open picker: what it edits and where it hangs.
pub struct OpenPicker {
    /// Tells this picker from the next one, so a late close does not close that one.
    serial: usize,
    kind: PickerKind,
    page: usize,
    /// What it hangs under, in points on its page.
    anchor: Rect,
    view: PickerView,
}

impl Editor {
    /// Opens the picker of `kind` under `anchor` (points on page `page`), in place of the one
    /// open; editing text ends.
    pub(super) fn open_picker(
        &mut self,
        kind: PickerKind,
        page: usize,
        anchor: Rect,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_picker(window, cx);
        self.stop_editing(window, cx);
        self.forget_hover();
        let editor = cx.entity().downgrade();
        let view = match &kind {
            PickerKind::Dates { entry } => PickerView::Dates(
                cx.new(|cx| DatesPicker::new(editor, entry.clone(), &self.session(), window, cx)),
            ),
            PickerKind::Tags { owner } => {
                let Some(line) = self.session().tag_line(owner) else {
                    return;
                };
                PickerView::Tags(cx.new(|cx| TagsPicker::new(editor, &line, window, cx)))
            }
            PickerKind::Contact { contact, draft } => {
                let region = Self::phone_region(cx);
                let opened = contact
                    .as_ref()
                    .and_then(|id| self.session().contact(id))
                    .and_then(|stored| ContactInput::of(&stored))
                    .or_else(|| draft.clone());
                PickerView::Contact(cx.new(|cx| {
                    ContactPicker::new(editor, contact.clone(), opened, region, window, cx)
                }))
            }
            PickerKind::SectionSettings { section } => {
                let Some(info) = self.session().section_info(section) else {
                    return;
                };
                let name = self.session().block_name(section);
                PickerView::SectionSettings(cx.new(|cx| {
                    SectionSettings::new(editor, section.clone(), name, info, window, cx)
                }))
            }
            PickerKind::AddSection { after } => {
                let kinds = self.session().addable_sections();
                PickerView::AddSection(
                    cx.new(|cx| AddSectionMenu::new(editor, after.clone(), kinds, window, cx)),
                )
            }
        };
        self.picker_serial += 1;
        self.picker = Some(OpenPicker {
            serial: self.picker_serial,
            kind,
            page,
            anchor,
            view,
        });
        cx.notify();
    }

    /// Closes the open picker; a contact typed in it is kept when it is one.
    pub(super) fn close_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.picker.take() else {
            return;
        };
        match &open.view {
            PickerView::Contact(view) => {
                if let Some((contact, input)) = view.read(cx).kept(cx) {
                    self.save_contact(contact.as_ref(), &input, window, cx);
                }
            }
            PickerView::Dates(view) => {
                for intent in view.read(cx).unsent_dates(cx) {
                    self.apply(intent, window, cx);
                }
            }
            _ => {}
        }
        cx.notify();
    }

    /// Closes the open picker as it is, from the picker itself once it kept what it holds.
    pub(super) fn drop_picker(&mut self, cx: &mut Context<Self>) {
        self.picker = None;
        cx.notify();
    }

    /// Stores what the contact popover holds for `contact` (a new contact for `None`); a value
    /// that is not one of its kind is not stored.
    fn save_contact(
        &mut self,
        contact: Option<&NodeId>,
        input: &ContactInput,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let found = self.session().save_contact(contact, input);
        match found {
            Ok(Some(_)) => self.refresh(window, cx),
            Ok(None) => {}
            Err(error) => crate::notices::show_failure(&error.to_string(), window, cx),
        }
    }

    /// Closes the picker `serial` when it is still the open one.
    fn picker_closed(&mut self, serial: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self
            .picker
            .as_ref()
            .is_some_and(|open| open.serial == serial)
        {
            self.close_picker(window, cx);
        }
    }

    /// What the open picker edits.
    pub fn picker(&self) -> Option<&PickerKind> {
        self.picker.as_ref().map(|open| &open.kind)
    }

    /// The region phone numbers are read in: the settings', or the system's.
    fn phone_region(cx: &gpui_kit::App) -> String {
        let data = cx.global::<crate::data::AppData>();
        let system = data.system_region().unwrap_or_default();
        data.settings().phone_region(&system)
    }

    /// A press on the value `value` of `node` (points on page `page`): its picker opens.
    /// Entry links are edited elsewhere.
    pub(super) fn open_value_picker(
        &mut self,
        page: usize,
        node: NodeId,
        value: ValueKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = SourceTarget::Value {
            node: node.clone(),
            value,
        };
        let kind = match value {
            ValueKind::Dates => PickerKind::Dates { entry: node },
            ValueKind::Email | ValueKind::Phone | ValueKind::Link
                if self.session().contact(&node).is_some() =>
            {
                PickerKind::Contact {
                    contact: Some(node),
                    draft: None,
                }
            }
            _ => return,
        };
        if let Some(anchor) = self.anchor_of(&target, page) {
            self.open_picker(kind, page, anchor, window, cx);
        }
    }

    /// Whether a press on `field` opens the picker of its line of tags rather than editing it:
    /// skills, keywords, and items shown in a row.
    pub(super) fn opens_tags(&self, field: &FieldRef) -> Option<NodeId> {
        let line = match field.field {
            FieldKind::Skill | FieldKind::Keyword | FieldKind::Item => {
                self.session().tag_line(&field.node)?
            }
            _ => return None,
        };
        let in_row = line.kind != TagKind::Items
            || self
                .session()
                .section_info(&line.owner)
                .is_some_and(|info| info.items == ItemsDisplay::InRow);
        in_row.then_some(line.owner)
    }

    /// Opens the picker of the tags of `owner`, hanging under `field` on page `page`.
    pub(super) fn open_tags(
        &mut self,
        owner: NodeId,
        field: &FieldRef,
        page: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = SourceTarget::Field {
            field: field.clone(),
        };
        if let Some(anchor) = self.anchor_of(&target, page) {
            self.open_picker(PickerKind::Tags { owner }, page, anchor, window, cx);
        }
    }

    /// Return in a skill group's label: the popover of its skills opens under the label.
    pub(super) fn open_group_tags(
        &mut self,
        label: &FieldRef,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = SourceTarget::Field {
            field: label.clone(),
        };
        let shown = lines(&self.session().page().document, &target);
        if let Some((page, _)) = shown.first() {
            let page = *page;
            self.open_tags(label.node.clone(), label, page, window, cx);
        }
    }

    /// Opens the picker of `kind` under the value `value` of `node`, or under `node` itself
    /// where the page shows no such value, with the page scrolled to it.
    pub(super) fn open_picker_on(
        &mut self,
        kind: PickerKind,
        node: &NodeId,
        value: Option<ValueKind>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let on_value = value.and_then(|value| {
            let target = SourceTarget::Value {
                node: node.clone(),
                value,
            };
            let page = lines(&self.session().page().document, &target)
                .first()
                .map(|(page, _)| *page)?;
            Some((page, self.anchor_of(&target, page)?))
        });
        let shown = on_value
            .or_else(|| self.session().place_on_page(node))
            .or_else(|| {
                let blocks = self.session().page_blocks().blocks;
                blocks
                    .into_iter()
                    .find(|block| &block.node == node)
                    .map(|block| (block.page, block.rect))
            });
        let Some((page, anchor)) = shown else {
            return;
        };
        self.go_to_place(page, anchor.y, cx);
        self.open_picker(kind, page, anchor, window, cx);
    }

    /// Where `target` shows on page `page`: the bounds of its lines there.
    fn anchor_of(&mut self, target: &SourceTarget, page: usize) -> Option<Rect> {
        lines(&self.session().page().document, target)
            .into_iter()
            .filter(|(on, _)| *on == page)
            .map(|(_, rect)| rect)
            .reduce(|all, rect| {
                let x = all.x.min(rect.x);
                let y = all.y.min(rect.y);
                Rect::new(
                    x,
                    y,
                    all.right().max(rect.right()) - x,
                    all.bottom().max(rect.bottom()) - y,
                )
            })
    }

    /// The open picker when it hangs on page `page`, drawn at `pixels` per point: the tint over
    /// what it edits and the popover under it.
    pub(super) fn picker_on(
        &self,
        page: usize,
        pixels: f32,
        cx: &Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(open) = self.picker.as_ref().filter(|open| open.page == page) else {
            return Vec::new();
        };
        let anchor = open.anchor;
        let mut elements = Vec::new();
        if open.view.tints() {
            elements.push(
                div()
                    .absolute()
                    .left(px(anchor.x * pixels - TINT_INSET))
                    .top(px(anchor.y * pixels - TINT_INSET))
                    .w(px(anchor.width * pixels + 2. * TINT_INSET))
                    .h(px(anchor.height * pixels + 2. * TINT_INSET))
                    .rounded(cx.theme().radius)
                    .bg(cx.theme().primary.opacity(TINT_OPACITY))
                    .into_any_element(),
            );
        }
        let from_right = open.view.hangs_from_right();
        let marker_x = if from_right { anchor.right() } else { anchor.x };
        let serial = open.serial;
        let editor = cx.entity().downgrade();
        let view = open.view.clone();
        let width = view.width();
        let popover = Popover::new(("page-picker", serial))
            .open(true)
            .anchor(if from_right {
                Anchor::TopRight
            } else {
                Anchor::TopLeft
            })
            .track_focus(&open.view.focus(cx))
            .on_open_change(move |open, window, cx| {
                if !*open {
                    editor
                        .update(cx, |editor, cx| editor.picker_closed(serial, window, cx))
                        .ok();
                }
            })
            .trigger(
                Button::new(("page-picker-anchor", serial))
                    .ghost()
                    .xsmall()
                    .w(px(1.))
                    .h(px(1.))
                    .p_0()
                    .opacity(0.),
            )
            .content(move |_, _, _| div().w(px(width)).child(view.element()).into_any_element());
        elements.push(
            div()
                .absolute()
                .left(px(marker_x * pixels - if from_right { 1. } else { 0. }))
                .top(px(anchor.bottom() * pixels + TINT_INSET))
                .child(popover)
                .into_any_element(),
        );
        elements
    }
}
