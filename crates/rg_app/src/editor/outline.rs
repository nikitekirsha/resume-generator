//! The outline: the header, the contacts and the sections of the resume, then its versions.
//! Rows jump to their place on the page; sections and versions are reordered by dragging.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::component::sidebar::{
    Sidebar, SidebarCollapsible, SidebarGroup, SidebarItem, SidebarMenuItem,
};
use gpui_kit::component::{ActiveTheme as _, Collapsible, Icon, Sizable as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, ElementId, Entity, InteractiveElement as _,
    IntoElement, MouseButton, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled as _, Window, div,
};
use rg_i18n::{tr, trf};
use rg_model::{NodeId, SectionKind};
use rg_session::{ContactRow, EntryRow, Intent, SectionRow, VersionRow, drop_before};

use super::{Editor, flows, versions};
use crate::commands::{OUTLINE_CONTEXT, OpenSelected, SelectNext, SelectPrevious};

/// How strongly the label of a hidden or untitled entry shows.
const DIMMED: f32 = 0.5;

/// What is being dragged in the outline.
#[derive(Clone)]
enum Dragged {
    Section(NodeId),
    Version(NodeId),
}

/// The row that follows the pointer while dragging.
struct DragPreview {
    label: SharedString,
    icon: IconName,
}

impl Render for DragPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .gap_2()
            .px_2()
            .h_7()
            .rounded(cx.theme().radius)
            .bg(cx.theme().popover)
            .border_1()
            .border_color(cx.theme().border)
            .shadow_md()
            .text_sm()
            .child(Icon::new(self.icon).small())
            .child(self.label.clone())
    }
}

type Drop = Rc<dyn Fn(&Dragged, &mut Window, &mut App)>;

/// A row of the outline: a sidebar item that may be dragged and dropped on.
#[derive(Clone)]
struct Row {
    id: SharedString,
    item: Box<SidebarMenuItem>,
    drag: Option<(Dragged, SharedString, IconName)>,
    drop: Option<Drop>,
    collapsed: bool,
    /// The row's place among the rows the keyboard moves between, and whether it is there.
    stop: Option<(Entity<Editor>, OutlineStop, bool)>,
}

/// A row the keyboard moves between in the outline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutlineStop {
    /// The header.
    Header,
    /// The contacts.
    Contacts,
    /// A section.
    Section(NodeId),
    /// A version.
    Version(NodeId),
}

impl Row {
    fn item(id: impl Into<SharedString>, item: SidebarMenuItem) -> Self {
        Self {
            id: id.into(),
            item: Box::new(item),
            drag: None,
            drop: None,
            collapsed: false,
            stop: None,
        }
    }

    /// Makes the row one the keyboard moves to; `on` when the keyboard is on it.
    fn stop(mut self, editor: &Entity<Editor>, stop: OutlineStop, on: bool) -> Self {
        self.stop = Some((editor.clone(), stop, on));
        self
    }

    fn draggable(mut self, dragged: Dragged, label: &str, icon: IconName, drop: Drop) -> Self {
        self.drag = Some((dragged, label.to_owned().into(), icon));
        self.drop = Some(drop);
        self
    }
}

impl Collapsible for Row {
    fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self
    }

    fn is_collapsed(&self) -> bool {
        self.collapsed
    }
}

impl SidebarItem for Row {
    fn render(
        self,
        _: impl Into<ElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let content = (*self.item)
            .collapsed(self.collapsed)
            .render(self.id.clone(), window, cx)
            .into_any_element();
        let accent = cx.theme().drag_border;
        let (ring, radius) = (cx.theme().ring, cx.theme().radius);
        let on = self.stop.as_ref().is_some_and(|(_, _, on)| *on);
        div()
            .id(SharedString::from(format!("{}-drop", self.id)))
            .relative()
            .w_full()
            .rounded(radius)
            .when_some(self.stop, |row, (editor, stop, _)| {
                row.on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    let stop = stop.clone();
                    editor.update(cx, |editor, cx| {
                        editor.outline_cursor = Some(stop);
                        cx.notify();
                    });
                })
            })
            .when_some(self.drag, |row, (dragged, label, icon)| {
                row.on_drag(dragged, move |_, _, _, cx| {
                    let (label, icon) = (label.clone(), icon);
                    cx.new(|_| DragPreview { label, icon })
                })
            })
            .when_some(self.drop, |row, drop| {
                row.drag_over::<Dragged>(move |style, _, _, _| {
                    style.border_t_2().border_color(accent)
                })
                .on_drop(move |dragged: &Dragged, window, cx| drop(dragged, window, cx))
            })
            .child(content)
            .when(on, |row| {
                row.child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .rounded(radius)
                        .border_2()
                        .border_color(ring),
                )
            })
    }
}

/// The icon of a section of `kind`.
pub fn section_icon(kind: SectionKind) -> IconName {
    match kind {
        SectionKind::Summary => IconName::TextQuote,
        SectionKind::Experience => IconName::Briefcase,
        SectionKind::Education => IconName::GraduationCap,
        SectionKind::Skills => IconName::Wrench,
        SectionKind::Languages => IconName::Languages,
        SectionKind::Projects => IconName::FolderKanban,
        SectionKind::Certifications => IconName::BadgeCheck,
        SectionKind::Publications => IconName::BookOpen,
        SectionKind::Volunteering => IconName::HandHeart,
        SectionKind::Awards => IconName::Award,
        SectionKind::TextBlock => IconName::FileText,
        SectionKind::ItemList => IconName::List,
    }
}

/// The name "Add section" gives a section of `kind`.
pub fn section_kind_name(kind: SectionKind) -> String {
    match kind {
        SectionKind::Summary => tr("Summary"),
        SectionKind::Experience => tr("Experience"),
        SectionKind::Education => tr("Education"),
        SectionKind::Skills => tr("Skills"),
        SectionKind::Languages => tr("Languages"),
        SectionKind::Projects => tr("Projects"),
        SectionKind::Certifications => tr("Certifications"),
        SectionKind::Publications => tr("Publications and talks"),
        SectionKind::Volunteering => tr("Volunteering"),
        SectionKind::Awards => tr("Awards"),
        SectionKind::TextBlock => tr("Text block"),
        SectionKind::ItemList => tr("Bulleted list"),
    }
    .into_owned()
}

/// The outline of `editor`, with icons only when `compact`; `keys` while it has the keyboard,
/// which then shows the row it is on.
pub(super) fn render(
    editor: &Editor,
    compact: bool,
    keys: bool,
    cx: &mut Context<Editor>,
) -> impl IntoElement {
    let this = cx.entity();
    let outline = &editor.outline;
    let on = |stop: &OutlineStop| keys && editor.outline_cursor.as_ref() == Some(stop);
    let mut rows = vec![
        Row::item(
            "outline-header",
            SidebarMenuItem::new(tr("Header"))
                .icon(IconName::User)
                .on_click(go_to(&this, None)),
        )
        .stop(&this, OutlineStop::Header, on(&OutlineStop::Header)),
        Row::item(
            "outline-contacts",
            SidebarMenuItem::new(tr("Contacts"))
                .icon(IconName::Contact)
                .suffix(eye_suffix(
                    &this,
                    "contacts-eye",
                    NodeId::contacts(),
                    count_caption(
                        Some(outline.contacts.count),
                        outline.contacts.hidden_items(),
                    ),
                    Hidden {
                        version: outline.contacts.hidden,
                        language: outline.contacts.language_hidden,
                    },
                    outline.contacts.items.is_empty(),
                ))
                .on_click({
                    let this = this.clone();
                    move |_, window, cx| {
                        this.update(cx, |editor, cx| editor.go_to_contacts(window, cx));
                    }
                })
                .children(
                    outline
                        .contacts
                        .items
                        .iter()
                        .enumerate()
                        .map(|(at, contact)| contact_item(&this, contact, at)),
                ),
        )
        .stop(&this, OutlineStop::Contacts, on(&OutlineStop::Contacts)),
    ];
    let order: Rc<Vec<NodeId>> = Rc::new(outline.sections.iter().map(|s| s.id.clone()).collect());
    let last = outline.sections.len().saturating_sub(1);
    rows.extend(outline.sections.iter().enumerate().map(|(index, section)| {
        let stop = OutlineStop::Section(section.id.clone());
        let on = on(&stop);
        section_row(&this, section, index, last, &order).stop(&this, stop, on)
    }));
    // The kinds of a new section open under the row, which a compact outline has no room for.
    if !compact {
        rows.push(add_section_row(&this, editor));
    }
    let versions: Rc<Vec<NodeId>> =
        Rc::new(outline.versions.iter().map(|v| v.id.clone()).collect());
    let mut version_rows: Vec<Row> = outline
        .versions
        .iter()
        .enumerate()
        .map(|(index, version)| {
            let stop = OutlineStop::Version(version.id.clone());
            let on = on(&stop);
            version_row(&this, version, index, &versions).stop(&this, stop, on)
        })
        .collect();
    version_rows.push(new_version_row(&this));
    let focus = editor.outline_focus.clone();
    div()
        .id("outline-keys")
        .key_context(OUTLINE_CONTEXT)
        .track_focus(&editor.outline_focus)
        .size_full()
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            focus.focus(window, cx);
        })
        .on_action(cx.listener(Editor::select_previous_row))
        .on_action(cx.listener(Editor::select_next_row))
        .on_action(cx.listener(Editor::open_selected_row))
        .child(
            Sidebar::<SidebarGroup<Row>>::new("outline")
                .collapsible(SidebarCollapsible::Icon)
                .collapsed(compact)
                .w_full()
                .child(SidebarGroup::new(tr("Outline")).children(rows))
                .child(SidebarGroup::new(tr("Versions")).children(version_rows)),
        )
}

impl Editor {
    /// The rows the keyboard moves between, in order.
    fn outline_stops(&self) -> Vec<OutlineStop> {
        [OutlineStop::Header, OutlineStop::Contacts]
            .into_iter()
            .chain(
                self.outline
                    .sections
                    .iter()
                    .map(|section| OutlineStop::Section(section.id.clone())),
            )
            .chain(
                self.outline
                    .versions
                    .iter()
                    .map(|version| OutlineStop::Version(version.id.clone())),
            )
            .collect()
    }

    /// The outline row the keyboard is on.
    pub fn outline_cursor(&self) -> Option<&OutlineStop> {
        self.outline_cursor.as_ref()
    }

    /// Moves the keyboard one row up or down the outline, staying within its rows.
    fn move_outline_cursor(&mut self, up: bool, cx: &mut Context<Self>) {
        let stops = self.outline_stops();
        let at = self
            .outline_cursor
            .as_ref()
            .and_then(|cursor| stops.iter().position(|stop| stop == cursor));
        let next = match (at, up) {
            (None, _) => 0,
            (Some(at), true) => at.saturating_sub(1),
            (Some(at), false) => (at + 1).min(stops.len().saturating_sub(1)),
        };
        self.outline_cursor = stops.get(next).cloned();
        cx.notify();
    }

    fn select_previous_row(&mut self, _: &SelectPrevious, _: &mut Window, cx: &mut Context<Self>) {
        self.move_outline_cursor(true, cx);
    }

    fn select_next_row(&mut self, _: &SelectNext, _: &mut Window, cx: &mut Context<Self>) {
        self.move_outline_cursor(false, cx);
    }

    fn open_selected_row(&mut self, _: &OpenSelected, window: &mut Window, cx: &mut Context<Self>) {
        match self.outline_cursor.clone() {
            Some(OutlineStop::Header) => self.go_to(None, cx),
            Some(OutlineStop::Contacts) => self.go_to_contacts(window, cx),
            Some(OutlineStop::Section(id)) => self.go_to(Some(&id), cx),
            Some(OutlineStop::Version(id)) => self.open_version(&id, window, cx),
            None => {}
        }
    }
}

fn go_to(
    this: &Entity<Editor>,
    node: Option<NodeId>,
) -> impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut App) + 'static {
    let this = this.clone();
    move |_, _, cx| {
        this.update(cx, |editor, cx| editor.go_to(node.as_ref(), cx));
    }
}

/// What the count beside a row says: how many things it holds, and how many entries of them
/// the open version hides. Nothing when it holds nothing.
fn count_caption(count: Option<usize>, hidden: usize) -> Option<String> {
    let count = count.filter(|count| *count > 0)?;
    Some(if hidden > 0 {
        trf(
            "{count} · {hidden} hidden",
            &[
                ("count", &count.to_string()),
                ("hidden", &hidden.to_string()),
            ],
        )
    } else {
        count.to_string()
    })
}

/// What keeps a row's node off the open page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Hidden {
    /// The open version hides it.
    version: bool,
    /// The open language leaves it out, in every version.
    language: bool,
}

impl Hidden {
    fn any(self) -> bool {
        self.version || self.language
    }
}

/// The count and the eye that hides `node` in the open version, or brings a node the version
/// or the language hides back onto the page. A row without a disclosure chevron keeps the
/// chevron's room empty (`caret_room`), so every eye lines up.
fn eye_suffix(
    this: &Entity<Editor>,
    id: impl Into<SharedString>,
    node: NodeId,
    count: Option<String>,
    hidden: Hidden,
    caret_room: bool,
) -> impl Fn(&mut Window, &mut App) -> AnyElement + 'static {
    let (this, id) = (this.clone(), id.into());
    let by_language = hidden.language;
    let hidden = hidden.any();
    move |_, cx| {
        let (this, node) = (this.clone(), node.clone());
        let room = SharedString::from(format!("{id}-caret-room"));
        rg_ui::buttons()
            .gap_1()
            .when_some(count.clone(), |row, count| {
                row.child(rg_ui::caption(count, cx))
            })
            .child(
                Button::new(id.clone())
                    .ghost()
                    .xsmall()
                    .icon(if hidden {
                        IconName::EyeOff
                    } else {
                        IconName::Eye
                    })
                    .tooltip(if by_language {
                        tr("Hidden in this language. Show it")
                    } else if hidden {
                        tr("Show in this version")
                    } else {
                        tr("Hide in this version")
                    })
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        let node = node.clone();
                        let intent = if hidden {
                            Intent::Reveal { node }
                        } else {
                            Intent::SetIncluded {
                                node,
                                included: false,
                            }
                        };
                        this.update(cx, |editor, cx| editor.apply(intent, window, cx));
                    }),
            )
            .when(caret_room, |row| {
                // The suffix spaces its parts closer than the row spaces the chevron.
                row.child(
                    div().ml_1().invisible().child(
                        Button::new(room)
                            .xsmall()
                            .ghost()
                            .icon(IconName::ChevronRight),
                    ),
                )
            })
            .into_any_element()
    }
}

/// The context menu of the section `id` at `index` of the sections up to `last`.
fn section_menu(
    this: &Entity<Editor>,
    id: &NodeId,
    label: &str,
    index: usize,
    last: usize,
    hidden: Hidden,
) -> impl Fn(PopupMenu, &mut Window, &mut App) -> PopupMenu + 'static {
    let hidden = hidden.any();
    let (this, id, label) = (this.clone(), id.clone(), label.to_owned());
    move |menu: PopupMenu, _: &mut Window, _: &mut App| {
        let intent = |intent: fn(NodeId) -> Intent| {
            let (this, id) = (this.clone(), id.clone());
            move |_: &gpui_kit::ClickEvent, window: &mut Window, cx: &mut App| {
                let intent = intent(id.clone());
                this.update(cx, |editor, cx| editor.apply(intent, window, cx));
            }
        };
        let delete = {
            let (this, id, label) = (this.clone(), id.clone(), label.clone());
            move |_: &gpui_kit::ClickEvent, window: &mut Window, cx: &mut App| {
                this.update(cx, |editor, cx| {
                    flows::delete_section(editor, &id, &label, window, cx);
                });
            }
        };
        let toggle = {
            let (this, id) = (this.clone(), id.clone());
            move |_: &gpui_kit::ClickEvent, window: &mut Window, cx: &mut App| {
                let node = id.clone();
                let intent = if hidden {
                    Intent::Reveal { node }
                } else {
                    Intent::SetIncluded {
                        node,
                        included: false,
                    }
                };
                this.update(cx, |editor, cx| editor.apply(intent, window, cx));
            }
        };
        menu.item(
            PopupMenuItem::new(tr("Move up"))
                .icon(IconName::ArrowUp)
                .disabled(index == 0)
                .on_click(intent(|node| Intent::MoveUp { node })),
        )
        .item(
            PopupMenuItem::new(tr("Move down"))
                .icon(IconName::ArrowDown)
                .disabled(index == last)
                .on_click(intent(|node| Intent::MoveDown { node })),
        )
        .item(
            PopupMenuItem::new(if hidden {
                tr("Show in this version")
            } else {
                tr("Hide in this version")
            })
            .icon(if hidden {
                IconName::Eye
            } else {
                IconName::EyeOff
            })
            .on_click(toggle),
        )
        .separator()
        .item(
            PopupMenuItem::new(tr("Delete this section"))
                .icon(IconName::Trash)
                .danger()
                .on_click(delete),
        )
    }
}

fn section_row(
    this: &Entity<Editor>,
    section: &SectionRow,
    index: usize,
    last: usize,
    order: &Rc<Vec<NodeId>>,
) -> Row {
    let id = section.id.clone();
    let icon = section_icon(section.kind);
    let hidden = Hidden {
        version: section.hidden,
        language: section.language_hidden,
    };
    let menu = section_menu(this, &id, &section.label, index, last, hidden);
    let entries = section
        .entries
        .iter()
        .enumerate()
        .map(|(at, entry)| entry_item(this, entry, index, at));
    let item = SidebarMenuItem::new(section.label.clone())
        .icon(icon)
        .suffix(eye_suffix(
            this,
            format!("section-eye-{index}"),
            id.clone(),
            count_caption(section.count, section.hidden_entries()),
            hidden,
            section.entries.is_empty(),
        ))
        .context_menu(menu)
        .on_click(go_to(this, Some(id.clone())))
        .children(entries);
    let drop: Drop = {
        let (this, order, target) = (this.clone(), order.clone(), id.clone());
        Rc::new(move |dragged, window, cx| {
            let Dragged::Section(node) = dragged else {
                return;
            };
            if let Some(before) = drop_before(&order, node, &target) {
                let node = node.clone();
                this.update(cx, |editor, cx| {
                    editor.apply(Intent::MoveBefore { node, before }, window, cx);
                });
            }
        })
    };
    Row::item(format!("section-{index}"), item).draggable(
        Dragged::Section(id),
        &section.label,
        icon,
        drop,
    )
}

/// The entry `entry`, number `at` of the section at `index`: a click shows it on the page; hidden
/// and untitled entries are dimmed.
fn entry_item(this: &Entity<Editor>, entry: &EntryRow, index: usize, at: usize) -> SidebarMenuItem {
    let node = entry.id.clone();
    let hidden = Hidden {
        version: entry.hidden,
        language: entry.language_hidden,
    };
    let dimmed = hidden.any() || entry.untitled;
    let mut label = StyleRefinement::default();
    if dimmed {
        label = label.opacity(DIMMED);
    }
    let this_click = this.clone();
    SidebarMenuItem::new(entry.label.clone())
        .label_style(label)
        .suffix(eye_suffix(
            this,
            format!("entry-eye-{index}-{at}"),
            node.clone(),
            None,
            hidden,
            true,
        ))
        .on_click(move |_, window, cx| {
            this_click.update(cx, |editor, cx| editor.show_node(&node, window, cx));
        })
}

/// The contact `contact`, number `at` of the contacts: a click opens its popover on the page;
/// one the page does not show is dimmed, and its eye brings it back.
fn contact_item(this: &Entity<Editor>, contact: &ContactRow, at: usize) -> SidebarMenuItem {
    let node = contact.id.clone();
    let hidden = Hidden {
        version: contact.hidden,
        language: contact.language_hidden,
    };
    let mut label = StyleRefinement::default();
    if hidden.any() {
        label = label.opacity(DIMMED);
    }
    let this_click = this.clone();
    SidebarMenuItem::new(contact.label.clone())
        .label_style(label)
        .suffix(eye_suffix(
            this,
            format!("contact-eye-{at}"),
            node.clone(),
            None,
            hidden,
            true,
        ))
        .on_click(move |_, window, cx| {
            this_click.update(cx, |editor, cx| editor.edit_contact(&node, window, cx));
        })
}

fn add_section_row(this: &Entity<Editor>, editor: &Editor) -> Row {
    // The kinds open inline under the row, like any other group of the outline.
    let kinds = editor.session().addable_sections().into_iter().map(|kind| {
        let this = this.clone();
        SidebarMenuItem::new(section_kind_name(kind))
            .icon(section_icon(kind))
            .on_click(move |_, window, cx| {
                this.update(cx, |editor, cx| {
                    let added = editor.session().insert_section(kind, None);
                    editor.edit_created(added, window, cx);
                });
            })
    });
    let item = SidebarMenuItem::new(tr("Add a section"))
        .icon(IconName::Plus)
        .click_to_toggle(true)
        .children(kinds);
    Row::item("outline-add-section", item)
}

fn new_version_row(this: &Entity<Editor>) -> Row {
    let this = this.clone();
    let item = SidebarMenuItem::new(tr("New version"))
        .icon(IconName::Plus)
        .on_click(move |_, window, cx| {
            this.update(cx, |editor, cx| editor.new_version_now(window, cx));
        });
    Row::item("outline-new-version", item)
}

fn version_row(
    this: &Entity<Editor>,
    version: &VersionRow,
    index: usize,
    order: &Rc<Vec<NodeId>>,
) -> Row {
    let id = version.id.clone();
    let score = version.score;
    let menu = {
        let (this, id, name) = (this.clone(), id.clone(), version.name.clone());
        move |menu: PopupMenu, _: &mut Window, _: &mut App| {
            let duplicate = {
                let (this, version) = (this.clone(), id.clone());
                move |_: &gpui_kit::ClickEvent, window: &mut Window, cx: &mut App| {
                    let version = version.clone();
                    this.update(cx, |editor, cx| {
                        editor.apply(Intent::DuplicateVersion { version }, window, cx);
                    });
                }
            };
            let delete = {
                let (this, version, name) = (this.clone(), id.clone(), name.clone());
                move |_: &gpui_kit::ClickEvent, window: &mut Window, cx: &mut App| {
                    this.update(cx, |editor, cx| {
                        flows::delete_version(editor, &version, &name, window, cx);
                    });
                }
            };
            let settings = {
                let (this, version, name) = (this.clone(), id.clone(), name.clone());
                move |_: &gpui_kit::ClickEvent, window: &mut Window, cx: &mut App| {
                    this.update(cx, |editor, cx| {
                        let owner = editor.focus.clone();
                        versions::version_settings(&owner, &version, &name, window, cx);
                    });
                }
            };
            let fit = {
                let (this, version) = (this.clone(), id.clone());
                move |_: &gpui_kit::ClickEvent, window: &mut Window, cx: &mut App| {
                    this.update(cx, |editor, cx| {
                        editor.fit_version_to_job(&version, window, cx);
                    });
                }
            };
            menu.item(
                PopupMenuItem::new(tr("Version settings"))
                    .icon(IconName::SlidersHorizontal)
                    .on_click(settings),
            )
            .item(
                PopupMenuItem::new(tr("Fit to the job"))
                    .icon(IconName::Target)
                    .on_click(fit),
            )
            .item(
                PopupMenuItem::new(tr("Duplicate version"))
                    .icon(IconName::Copy)
                    .on_click(duplicate),
            )
            .separator()
            .item(
                PopupMenuItem::new(tr("Delete version"))
                    .icon(IconName::Trash)
                    .danger()
                    .on_click(delete),
            )
        }
    };
    let open = {
        let (this, id) = (this.clone(), id.clone());
        move |_: &gpui_kit::ClickEvent, window: &mut Window, cx: &mut App| {
            this.update(cx, |editor, cx| editor.open_version(&id, window, cx));
        }
    };
    let item = SidebarMenuItem::new(version.name.clone())
        .icon(IconName::FileText)
        .active(version.open)
        .suffix(move |_, cx| rg_ui::caption(score.to_string(), cx))
        .context_menu(menu)
        .on_click(open);
    let drop: Drop = {
        let (this, order, target) = (this.clone(), order.clone(), id.clone());
        Rc::new(move |dragged, window, cx| {
            let Dragged::Version(version) = dragged else {
                return;
            };
            if let Some(before) = drop_before(&order, version, &target) {
                let version = version.clone();
                this.update(cx, |editor, cx| {
                    editor.apply(Intent::MoveVersion { version, before }, window, cx);
                });
            }
        })
    };
    Row::item(format!("version-{index}"), item).draggable(
        Dragged::Version(id),
        &version.name,
        IconName::FileText,
        drop,
    )
}
