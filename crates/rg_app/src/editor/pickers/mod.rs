//! The pickers of the page: a popover hanging under the text or the block it edits, for the
//! dates and the link of an entry, a line of tags, a contact, a link in a text, the settings of a section, the sections to add
//! and the photo. One is open at a time; opening one ends editing text.

mod add_section;
mod contact;
mod contacts_look;
mod dates;
mod entry_link;
mod language;
mod photo;
mod section_settings;
mod tags;
mod text_link;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::popover::Popover;
use gpui_kit::component::{ActiveTheme as _, Sizable as _};
use gpui_kit::{
    Anchor, AnyElement, AppContext as _, Context, Entity, FocusHandle, Focusable, IntoElement,
    ParentElement as _, Styled as _, Window, div, px,
};
use rg_model::{FieldKind, FieldRef, NodeId};
use rg_scene::hit::lines;
use rg_scene::{Rect, SourceTarget, ValueKind};
use rg_session::{ContactInput, FieldPicker, language_name};

use super::Editor;
pub use add_section::AddSectionMenu;
pub use contact::ContactPicker;
pub use contacts_look::ContactsLook;
pub use dates::DatesPicker;
pub use entry_link::EntryLinkPicker;
pub use language::LanguagePicker;
pub use photo::PhotoMenu;
pub use section_settings::SectionSettings;
pub use tags::TagsPicker;
pub use text_link::{LinkedText, TextLinkPicker};

/// The width of the dates picker.
const DATES_WIDTH: f32 = 260.;
/// The width of the tags picker.
const TAGS_WIDTH: f32 = 300.;
/// The width of the language picker.
const LANGUAGE_WIDTH: f32 = 260.;
/// The width of the contact picker, of the link of an entry and of a link in a text.
const CONTACT_WIDTH: f32 = 280.;
/// The width of the contacts' look.
const CONTACTS_LOOK_WIDTH: f32 = 300.;
/// The width of the section settings.
const SETTINGS_WIDTH: f32 = 300.;
/// The width of the menu of sections to add.
const ADD_SECTION_WIDTH: f32 = 220.;
/// The width of the photo's popover.
const PHOTO_WIDTH: f32 = 240.;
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
    /// The link of an entry.
    EntryLink {
        /// The entry.
        entry: NodeId,
    },
    /// A line of tags: the skills of a group, the keywords of an entry, the items of a list.
    Tags {
        /// The group, the entry or the section.
        owner: NodeId,
        /// Whether the keyboard starts in the group's name rather than in a new tag.
        naming: bool,
    },
    /// A language and its level.
    Language {
        /// The language item.
        item: NodeId,
        /// Whether the keyboard starts in the level rather than in the language.
        at_level: bool,
    },
    /// A contact, or a new one.
    Contact {
        /// The contact; `None` adds one.
        contact: Option<NodeId>,
        /// What a new contact starts as; an empty email address without it.
        draft: Option<ContactInput>,
    },
    /// The address text in a field links to.
    TextLink {
        /// The text.
        text: LinkedText,
        /// The address it links to so far.
        address: Option<String>,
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
    /// The photo: showing it in the open version, replacing and removing it.
    Photo,
    /// How the contacts show: their arrangement, their separator and their links.
    ContactsLook,
}

impl PickerKind {
    /// The node the picker edits; `None` for a new contact and the sections to add at the end.
    fn node(&self) -> Option<&NodeId> {
        match self {
            Self::Dates { entry } | Self::EntryLink { entry } => Some(entry),
            Self::Tags { owner, .. } => Some(owner),
            Self::Language { item, .. } => Some(item),
            Self::Contact { contact, .. } => contact.as_ref(),
            Self::TextLink { text, .. } => Some(&text.field.node),
            Self::SectionSettings { section } => Some(section),
            Self::AddSection { after } => after.as_ref(),
            Self::Photo | Self::ContactsLook => None,
        }
    }
}

/// The view of an open picker.
#[derive(Clone)]
enum PickerView {
    Dates(Entity<DatesPicker>),
    EntryLink(Entity<EntryLinkPicker>),
    Tags(Entity<TagsPicker>),
    Language(Entity<LanguagePicker>),
    Contact(Entity<ContactPicker>),
    TextLink(Entity<TextLinkPicker>),
    SectionSettings(Entity<SectionSettings>),
    AddSection(Entity<AddSectionMenu>),
    Photo(Entity<PhotoMenu>),
    ContactsLook(Entity<ContactsLook>),
}

impl PickerView {
    fn element(&self) -> AnyElement {
        match self {
            Self::Dates(view) => view.clone().into_any_element(),
            Self::EntryLink(view) => view.clone().into_any_element(),
            Self::Tags(view) => view.clone().into_any_element(),
            Self::Language(view) => view.clone().into_any_element(),
            Self::Contact(view) => view.clone().into_any_element(),
            Self::TextLink(view) => view.clone().into_any_element(),
            Self::SectionSettings(view) => view.clone().into_any_element(),
            Self::AddSection(view) => view.clone().into_any_element(),
            Self::Photo(view) => view.clone().into_any_element(),
            Self::ContactsLook(view) => view.clone().into_any_element(),
        }
    }

    fn focus(&self, cx: &gpui_kit::App) -> FocusHandle {
        match self {
            Self::Dates(view) => view.focus_handle(cx),
            Self::EntryLink(view) => view.focus_handle(cx),
            Self::Tags(view) => view.focus_handle(cx),
            Self::Language(view) => view.focus_handle(cx),
            Self::Contact(view) => view.focus_handle(cx),
            Self::TextLink(view) => view.focus_handle(cx),
            Self::SectionSettings(view) => view.focus_handle(cx),
            Self::AddSection(view) => view.focus_handle(cx),
            Self::Photo(view) => view.focus_handle(cx),
            Self::ContactsLook(view) => view.focus_handle(cx),
        }
    }

    fn width(&self) -> f32 {
        match self {
            Self::Dates(_) => DATES_WIDTH,
            Self::Tags(_) => TAGS_WIDTH,
            Self::Language(_) => LANGUAGE_WIDTH,
            Self::Contact(_) | Self::EntryLink(_) | Self::TextLink(_) => CONTACT_WIDTH,
            Self::SectionSettings(_) => SETTINGS_WIDTH,
            Self::AddSection(_) => ADD_SECTION_WIDTH,
            Self::Photo(_) => PHOTO_WIDTH,
            Self::ContactsLook(_) => CONTACTS_LOOK_WIDTH,
        }
    }

    /// Whether the picker hangs from the right edge of what it edits, as the dates and the
    /// photo at the end of the header do.
    fn hangs_from_right(&self) -> bool {
        matches!(
            self,
            Self::Dates(_) | Self::SectionSettings(_) | Self::Photo(_)
        )
    }

    /// Whether the text it edits is tinted while it is open.
    fn tints(&self) -> bool {
        matches!(
            self,
            Self::Dates(_)
                | Self::Tags(_)
                | Self::Language(_)
                | Self::Contact(_)
                | Self::TextLink(_)
        )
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
    /// What has the keyboard inside it; read once, as the picker may be busy when it closes.
    focus: FocusHandle,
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
            PickerKind::EntryLink { entry } => {
                let Ok(opened) = self.session().entry_link(entry) else {
                    return;
                };
                let language = self.session().language_to_hide_in().map(language_name);
                PickerView::EntryLink(cx.new(|cx| {
                    EntryLinkPicker::new(editor, entry.clone(), opened, language, window, cx)
                }))
            }
            PickerKind::Tags { owner, naming } => {
                let Some(line) = self.session().tag_line(owner) else {
                    return;
                };
                PickerView::Tags(cx.new(|cx| TagsPicker::new(editor, &line, *naming, window, cx)))
            }
            PickerKind::Language { item, at_level } => {
                let shown = |kind| {
                    self.session()
                        .editable_field(&FieldRef::new(item.clone(), kind))
                        .map_or_else(String::new, |field| field.text.to_string())
                };
                let texts = (shown(FieldKind::Language), shown(FieldKind::Level));
                PickerView::Language(cx.new(|cx| {
                    LanguagePicker::new(editor, item.clone(), texts, *at_level, window, cx)
                }))
            }
            PickerKind::Contact { contact, draft } => {
                let region = self
                    .session()
                    .phone_region(contact.as_ref(), &Self::settings_phone_region(cx));
                let opened = contact
                    .as_ref()
                    .and_then(|id| self.session().contact(id))
                    .and_then(|stored| ContactInput::of(&stored))
                    .or_else(|| draft.clone());
                PickerView::Contact(cx.new(|cx| {
                    ContactPicker::new(editor, contact.clone(), opened, region, window, cx)
                }))
            }
            PickerKind::TextLink { text, address } => {
                PickerView::TextLink(cx.new(|cx| {
                    TextLinkPicker::new(editor, text.clone(), address.clone(), window, cx)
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
            PickerKind::Photo => PickerView::Photo(cx.new(|cx| PhotoMenu::new(editor, cx))),
            PickerKind::ContactsLook => {
                PickerView::ContactsLook(cx.new(|cx| ContactsLook::new(editor, cx)))
            }
        };
        self.picker_serial += 1;
        let focus = view.focus(cx);
        self.picker = Some(OpenPicker {
            serial: self.picker_serial,
            kind,
            page,
            anchor,
            view,
            focus,
        });
        cx.notify();
    }

    /// Closes the open picker; a contact or an address typed in it is kept when it is one.
    pub(super) fn close_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.take_picker(window, cx) else {
            return;
        };
        match &open.view {
            PickerView::Contact(view) => {
                if let Some((contact, input)) = view.read(cx).kept(cx) {
                    self.save_contact(contact.as_ref(), &input, window, cx);
                }
            }
            PickerView::EntryLink(view) => {
                if let Some(change) = view.read(cx).kept(cx) {
                    self.apply(change, window, cx);
                }
            }
            PickerView::TextLink(view) => {
                if let Some((text, address)) = view.read(cx).kept(cx) {
                    self.link_text(&text, Some(&address), window, cx);
                }
            }
            _ => {}
        }
    }

    /// Closes the open picker when the node it edits is gone, as after an undo; the photo's
    /// closes when the resume has no photo any more.
    pub(super) fn drop_stale_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let photo_open = matches!(self.picker(), Some(PickerKind::Photo));
        if photo_open && self.session().resume().header.photo.is_none() {
            self.take_picker(window, cx);
            return;
        }
        let Some(node) = self
            .picker
            .as_ref()
            .and_then(|open| open.kind.node().cloned())
        else {
            return;
        };
        if !self.session().has_node(&node) {
            self.take_picker(window, cx);
        }
    }

    /// The section `old` was replaced by `new` (a text turned into a list or back): the
    /// settings of `old` follow it, hanging from the top of `new`, or close when the page does
    /// not show it; the pointer's block and the outline's row follow too.
    pub(super) fn section_replaced(
        &mut self,
        old: &NodeId,
        new: &NodeId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.forget_hover();
        if self.outline_cursor.as_ref() == Some(&super::outline::OutlineStop::Section(old.clone()))
        {
            self.outline_cursor = Some(super::outline::OutlineStop::Section(new.clone()));
        }
        let follows = matches!(
            self.picker.as_ref().map(|open| &open.kind),
            Some(PickerKind::SectionSettings { section }) if section == old
        );
        if !follows {
            return;
        }
        let blocks = self.session().page_blocks();
        let top = blocks
            .blocks
            .iter()
            .find(|block| &block.node == new)
            .map(|block| {
                (
                    block.page,
                    Rect::new(block.rect.x, block.rect.y, block.rect.width, 0.),
                )
            });
        match (top, self.picker.as_mut()) {
            (Some((page, anchor)), Some(open)) => {
                open.kind = PickerKind::SectionSettings {
                    section: new.clone(),
                };
                open.page = page;
                open.anchor = anchor;
                cx.notify();
            }
            _ => {
                self.take_picker(window, cx);
            }
        }
    }

    /// Hangs the open picker under the block of `node` again, after a change moved or resized
    /// the block; it stays where it is when the page no longer shows the block.
    pub(super) fn picker_follows(&mut self, node: &NodeId, cx: &mut Context<Self>) {
        let blocks = self.session().page_blocks();
        let Some(block) = blocks.blocks.iter().find(|block| &block.node == node) else {
            return;
        };
        if let Some(open) = self.picker.as_mut() {
            open.page = block.page;
            open.anchor = block.rect;
            cx.notify();
        }
    }

    /// Hangs the open picker from the top of the block of `node` again, as the settings of a
    /// section hang, after a change moved the block.
    pub(super) fn picker_follows_top(&mut self, node: &NodeId, cx: &mut Context<Self>) {
        let blocks = self.session().page_blocks();
        let Some(block) = blocks.blocks.iter().find(|block| &block.node == node) else {
            return;
        };
        if let Some(open) = self.picker.as_mut() {
            open.page = block.page;
            open.anchor = Rect::new(block.rect.x, block.rect.y, block.rect.width, 0.);
            cx.notify();
        }
    }

    /// Closes the open picker as it is, from the picker itself once it kept what it holds.
    pub(super) fn drop_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.take_picker(window, cx);
    }

    /// Takes the open picker away; the keyboard it had goes back to the editor, so the
    /// editor's keys (undo, the palette) work at once. A list inside the picker (a country, a
    /// year) may hold the keyboard too: it comes back once the picker is gone from the screen.
    fn take_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<OpenPicker> {
        let open = self.picker.take()?;
        let had_keys = open.focus.contains_focused(window, cx) || window.focused(cx).is_none();
        if had_keys {
            self.focus.focus(window, cx);
        }
        self.reclaim_keyboard(window);
        cx.notify();
        Some(open)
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
            Err(error) => crate::notices::show_failure(&error.message(), window, cx),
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

    /// The region phone numbers are read in when nothing else names one: the settings', or
    /// the system's.
    fn settings_phone_region(cx: &gpui_kit::App) -> String {
        let data = cx.global::<crate::data::AppData>();
        let system = data.system_region().unwrap_or_default();
        data.settings().phone_region(&system)
    }

    /// A press on the value `value` of `node` (points on page `page`): its picker opens.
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
            ValueKind::Link => PickerKind::EntryLink { entry: node },
            ValueKind::Email | ValueKind::Phone => return,
        };
        if let Some(anchor) = self.anchor_of(&target, page) {
            self.open_picker(kind, page, anchor, window, cx);
        }
    }

    /// Opens the picker `picker` that edits `field`, hanging under the field on page `page`;
    /// without a page, on the first page that shows the field, scrolled to it.
    pub(super) fn open_field_picker(
        &mut self,
        picker: FieldPicker,
        field: &FieldRef,
        page: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = SourceTarget::Field {
            field: field.clone(),
        };
        let first = || {
            lines(&self.session().page().document, &target)
                .first()
                .map(|(page, _)| *page)
        };
        let Some(on) = page.or_else(first) else {
            return;
        };
        let Some(anchor) = self.anchor_of(&target, on) else {
            return;
        };
        if page.is_none() {
            self.go_to_place(on, anchor.y, cx);
        }
        let kind = match picker {
            FieldPicker::Tags { owner } => PickerKind::Tags {
                owner,
                naming: field.field == FieldKind::GroupLabel,
            },
            FieldPicker::Language { item } => PickerKind::Language {
                item,
                at_level: field.field == FieldKind::Level,
            },
        };
        self.open_picker(kind, on, anchor, window, cx);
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
    pub(super) fn anchor_of(&mut self, target: &SourceTarget, page: usize) -> Option<Rect> {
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
            .track_focus(&open.focus)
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
