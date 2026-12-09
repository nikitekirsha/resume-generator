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
    IntoElement, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div,
};
use rg_i18n::tr;
use rg_model::{NodeId, SectionKind};
use rg_session::{Intent, NewContent, SectionRow, VersionRow, drop_before};

use super::{Editor, flows, versions};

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
}

impl Row {
    fn item(id: impl Into<SharedString>, item: SidebarMenuItem) -> Self {
        Self {
            id: id.into(),
            item: Box::new(item),
            drag: None,
            drop: None,
            collapsed: false,
        }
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
        div()
            .id(SharedString::from(format!("{}-drop", self.id)))
            .w_full()
            .rounded(cx.theme().radius)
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
        SectionKind::ItemList => tr("List of items"),
    }
    .into_owned()
}

/// The outline of `editor`, with icons only when `compact`.
pub(super) fn render(editor: &Editor, compact: bool, cx: &mut Context<Editor>) -> impl IntoElement {
    let this = cx.entity();
    let outline = &editor.outline;
    let mut rows = vec![
        Row::item(
            "outline-header",
            SidebarMenuItem::new(tr("Header"))
                .icon(IconName::User)
                .on_click(go_to(&this, None)),
        ),
        Row::item(
            "outline-contacts",
            SidebarMenuItem::new(tr("Contacts"))
                .icon(IconName::Contact)
                .suffix(eye_suffix(
                    &this,
                    "contacts-eye",
                    NodeId::contacts(),
                    Some(outline.contacts.count),
                    outline.contacts.hidden,
                ))
                .on_click({
                    let this = this.clone();
                    move |_, window, cx| {
                        this.update(cx, |editor, cx| editor.go_to_contacts(window, cx));
                    }
                }),
        ),
    ];
    let order: Rc<Vec<NodeId>> = Rc::new(outline.sections.iter().map(|s| s.id.clone()).collect());
    let last = outline.sections.len().saturating_sub(1);
    rows.extend(
        outline
            .sections
            .iter()
            .enumerate()
            .map(|(index, section)| section_row(&this, section, index, last, &order)),
    );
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
        .map(|(index, version)| version_row(&this, version, index, &versions))
        .collect();
    version_rows.push(new_version_row(&this));
    Sidebar::<SidebarGroup<Row>>::new("outline")
        .collapsible(SidebarCollapsible::Icon)
        .collapsed(compact)
        .w_full()
        .child(SidebarGroup::new(tr("Outline")).children(rows))
        .child(SidebarGroup::new(tr("Versions")).children(version_rows))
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

/// The count and the eye that hides `node` in the open version or shows it again.
fn eye_suffix(
    this: &Entity<Editor>,
    id: impl Into<SharedString>,
    node: NodeId,
    count: Option<usize>,
    hidden: bool,
) -> impl Fn(&mut Window, &mut App) -> AnyElement + 'static {
    let (this, id) = (this.clone(), id.into());
    move |_, cx| {
        let (this, node) = (this.clone(), node.clone());
        rg_ui::buttons()
            .gap_1()
            .when_some(count.filter(|count| *count > 0), |row, count| {
                row.child(rg_ui::caption(count.to_string(), cx))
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
                    .tooltip(if hidden {
                        tr("Show in this version")
                    } else {
                        tr("Hide in this version")
                    })
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        let node = node.clone();
                        this.update(cx, |editor, cx| {
                            editor.apply(
                                Intent::SetIncluded {
                                    node,
                                    included: hidden,
                                },
                                window,
                                cx,
                            );
                        });
                    }),
            )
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
    hidden: bool,
) -> impl Fn(PopupMenu, &mut Window, &mut App) -> PopupMenu + 'static {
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
                this.update(cx, |editor, cx| {
                    editor.apply(
                        Intent::SetIncluded {
                            node,
                            included: hidden,
                        },
                        window,
                        cx,
                    );
                });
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
            PopupMenuItem::new(tr("Delete this section..."))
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
    let hidden = section.hidden;
    let menu = section_menu(this, &id, &section.label, index, last, hidden);
    let item = SidebarMenuItem::new(section.label.clone())
        .icon(icon)
        .suffix(eye_suffix(
            this,
            format!("section-eye-{index}"),
            id.clone(),
            section.count,
            hidden,
        ))
        .context_menu(menu)
        .on_click(go_to(this, Some(id.clone())));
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

fn add_section_row(this: &Entity<Editor>, editor: &Editor) -> Row {
    // The kinds open inline under the row, like any other group of the outline.
    let kinds = editor.session().addable_sections().into_iter().map(|kind| {
        let this = this.clone();
        SidebarMenuItem::new(section_kind_name(kind))
            .icon(section_icon(kind))
            .on_click(move |_, window, cx| {
                this.update(cx, |editor, cx| {
                    editor.apply(
                        Intent::Insert {
                            content: NewContent::Section { kind },
                            index: None,
                        },
                        window,
                        cx,
                    );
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
                    this.update(cx, |_, cx| {
                        versions::version_settings(&version, &name, window, cx);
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
                PopupMenuItem::new(tr("Version settings..."))
                    .icon(IconName::SlidersHorizontal)
                    .on_click(settings),
            )
            .item(
                PopupMenuItem::new(tr("Fit to the job..."))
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
                PopupMenuItem::new(tr("Delete version..."))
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
