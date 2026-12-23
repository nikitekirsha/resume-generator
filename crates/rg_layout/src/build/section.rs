//! Sections: headings and the bodies that are not entries.

use rg_model::ItemsDisplay;
use rg_model::resolve::{
    ResolvedBody, ResolvedItem, ResolvedLanguageItem, ResolvedSection, ResolvedSkillGroup,
};
use rg_scene::{Rect, Role, SourceTarget};
use rg_theme::{HeadingStyle, TextCase};

use super::{Align, Builder, Face, Rich, Stacking, scene_color};
use crate::flow::{NodeIdx, Piece, SChild};
use crate::shaper::Origin;

/// Separates the items of a list shown in a row when they are sentences, not names.
const ITEM_LIST_SEPARATOR: char = '\u{00B7}';

impl Builder<'_> {
    /// A section, laid out with the theme of its kind when that kind does something
    /// differently from the rest of the page.
    pub(super) fn section(&mut self, root: NodeIdx, section: &ResolvedSection) {
        let page_theme = self.theme;
        let themes = self.section_themes;
        if let Some((_, own)) = themes.iter().find(|(kind, _)| kind == section.kind.name()) {
            self.theme = own;
        }
        self.section_in_theme(root, section);
        self.theme = page_theme;
    }

    fn section_in_theme(&mut self, root: NodeIdx, section: &ResolvedSection) {
        self.section_kind = Some(section.kind);
        let node = self.flow.node(Role::Section, Some(root));
        self.heading(node, section);
        match &section.body {
            ResolvedBody::Prose(text) => {
                if !self.shows(text) {
                    return;
                }
                let p = self.flow.node(Role::P, Some(node));
                let mut rich = Rich::default();
                rich.push(self.field_seg(Face::Body, text, TextCase::AsWritten), p);
                let gap = self.theme.tokens.spacing.heading_gap;
                self.paragraph(
                    &rich,
                    self.left(),
                    self.width,
                    Stacking {
                        gap,
                        keep_next: false,
                        keep_together: false,
                    },
                );
            }
            ResolvedBody::Entries(entries) => self.entries(node, section, entries),
            ResolvedBody::SkillGroups(groups) => self.skill_groups(node, section, groups),
            ResolvedBody::Languages(items) => self.languages(node, section, items),
            ResolvedBody::Items(items) => self.item_list(node, section, items),
        }
    }

    /// The section title in the theme's heading style; always kept with what follows.
    #[allow(clippy::too_many_lines)] // one match over the heading styles, clearer unsplit
    fn heading(&mut self, section_node: NodeIdx, section: &ResolvedSection) {
        let theme = self.theme;
        let t = &theme.tokens;
        let style = theme.layout.heading_style;
        let case = theme.layout.heading_case;
        let h2 = self.flow.node(Role::H2, Some(section_node));
        let mut seg = match &section.title {
            Some(title) if !title.text.is_empty() => self.field_seg(Face::Heading, title, case),
            _ => {
                let title = self.language.default_title(section.kind);
                let shown = super::apply_case(title, case);
                self.seg(
                    Face::Heading,
                    shown.clone(),
                    Origin::Source {
                        target: SourceTarget::Field {
                            field: rg_model::FieldRef::new(
                                section.id.clone(),
                                rg_model::FieldKind::SectionTitle,
                            ),
                        },
                        text: shown,
                        generated: true,
                    },
                )
            }
        };
        if style == HeadingStyle::Chip {
            seg.color = scene_color(t.colors.heading_chip_text);
        }
        let mut rich = Rich::default();
        rich.push(seg, h2);
        let left = self.left();
        let right = left + self.width;
        let rule_color = scene_color(t.colors.heading_rule);

        let mut piece = Piece {
            gap: t.spacing.section_gap,
            keep_next: true,
            ..Piece::default()
        };
        // Title inset from the start edge, and the text's own line. A language written right to
        // left starts at the right edge, and the rule, bar and chip are mirrored.
        let rtl = self.shaper.is_rtl();
        let (text_x, align, width) = match style {
            HeadingStyle::Chip if rtl => (
                left,
                Align::Left,
                Some(self.width - t.heading.chip_padding_x),
            ),
            HeadingStyle::Chip => (left + t.heading.chip_padding_x, Align::Left, None),
            HeadingStyle::Bar if rtl => (
                left,
                Align::Left,
                Some(self.width - t.heading.bar_width - t.heading.bar_gap),
            ),
            HeadingStyle::Bar => (
                left + t.heading.bar_width + t.heading.bar_gap,
                Align::Left,
                None,
            ),
            HeadingStyle::Centered => (left, Align::Center, Some(self.width)),
            HeadingStyle::Rule | HeadingStyle::Plain if rtl => {
                (left, Align::Left, Some(self.width))
            }
            HeadingStyle::Rule | HeadingStyle::Plain => (left, Align::Left, None),
        };
        let lines = self.lines(&rich, text_x, width, align);
        let Some(line) = lines.first() else {
            return;
        };
        let (text_height, text_width) = (line.height, line.width);
        let pad_y = if style == HeadingStyle::Chip {
            t.heading.chip_padding_y
        } else {
            0.0
        };
        let mut height = text_height + 2.0 * pad_y;
        self.put_lines(&mut piece, &lines[..1], pad_y);
        match style {
            HeadingStyle::Plain => {}
            HeadingStyle::Rule => {
                let (rule_x, rule_end) = if rtl {
                    (left, right - text_width - t.spacing.heading_inner_gap)
                } else {
                    (text_x + text_width + t.spacing.heading_inner_gap, right)
                };
                let rule = Rect::new(
                    rule_x,
                    (text_height - t.heading.rule_width) / 2.0,
                    (rule_end - rule_x).max(0.0),
                    t.heading.rule_width,
                );
                self.artifact_rect(&mut piece, section_node, rule, 0.0, rule_color);
            }
            HeadingStyle::Bar => {
                let bar_x = if rtl {
                    right - t.heading.bar_width
                } else {
                    left
                };
                let bar = Rect::new(bar_x, 0.0, t.heading.bar_width, text_height);
                self.artifact_rect(
                    &mut piece,
                    section_node,
                    bar,
                    0.0,
                    scene_color(t.colors.heading_bar),
                );
            }
            HeadingStyle::Chip => {
                let pill_width = text_width + 2.0 * t.heading.chip_padding_x;
                let pill_x = if rtl { right - pill_width } else { left };
                let pill = Rect::new(pill_x, 0.0, pill_width, height);
                self.artifact_rect(
                    &mut piece,
                    section_node,
                    pill,
                    t.heading.chip_radius,
                    scene_color(t.colors.heading_chip_fill),
                );
            }
            HeadingStyle::Centered => {
                let rule = Rect::new(
                    left,
                    text_height + t.spacing.heading_inner_gap,
                    self.width,
                    t.heading.rule_width,
                );
                height = rule.y + rule.height;
                self.artifact_rect(&mut piece, section_node, rule, 0.0, rule_color);
            }
        }
        piece.content_height = height;
        self.flow.pieces.push(piece);
    }

    /// "Label:  a, b, c" for every group: a line each, or a bullet each.
    fn skill_groups(
        &mut self,
        section_node: NodeIdx,
        section: &ResolvedSection,
        groups: &[ResolvedSkillGroup],
    ) {
        let bullets = section.items == ItemsDisplay::AsBullets;
        let list = bullets.then(|| self.flow.node(Role::List, Some(section_node)));
        let mut first = true;
        for group in groups {
            let parent = list.unwrap_or(section_node);
            let line_node = if bullets {
                self.flow.node(Role::ListItem, Some(parent))
            } else {
                self.flow.node(Role::P, Some(parent))
            };
            let body_node = if bullets {
                self.flow.node(Role::ListBody, Some(line_node))
            } else {
                line_node
            };
            let mut rich = Rich::default();
            let face = if bullets { Face::Bullet } else { Face::Body };
            if self.shows(&group.label) {
                rich.push(
                    self.field_seg(face, &group.label, TextCase::AsWritten),
                    body_node,
                );
                if !rich.is_empty() && !group.skills.is_empty() {
                    let separator = self.theme.layout.skills_label_separator.clone();
                    rich.push(self.glue(face, &separator), body_node);
                }
            }
            self.joined(&mut rich, face, &group.skills, body_node);
            let spacing = &self.theme.tokens.spacing;
            let gap = match (first, bullets) {
                (true, _) => spacing.heading_gap,
                (false, true) => spacing.bullet_gap,
                (false, false) => 0.0,
            };
            first = false;
            let stacking = Stacking {
                gap,
                keep_next: false,
                keep_together: false,
            };
            if bullets {
                self.bullet(&rich, line_node, self.left(), self.width, stacking);
            } else {
                self.paragraph(&rich, self.left(), self.width, stacking);
            }
        }
    }

    /// The items separated by the theme's skill separator.
    pub(super) fn joined(
        &self,
        rich: &mut Rich,
        face: Face,
        items: &[ResolvedItem],
        node: NodeIdx,
    ) {
        let separator = &self.theme.layout.skills_item_separator;
        let mut first = true;
        for item in items.iter().filter(|i| self.shows(&i.text)) {
            if !first {
                rich.push(self.glue(face, separator), node);
            }
            first = false;
            rich.push(self.field_seg(face, &item.text, TextCase::AsWritten), node);
        }
    }

    /// "English (fluent)  ·  German (native)": a row of items that wrap between items, or
    /// bullets.
    fn languages(
        &mut self,
        section_node: NodeIdx,
        section: &ResolvedSection,
        items: &[ResolvedLanguageItem],
    ) {
        let spacing = self.theme.tokens.spacing.clone();
        if section.items == ItemsDisplay::AsBullets {
            let list = self.flow.node(Role::List, Some(section_node));
            for (index, item) in items.iter().enumerate() {
                let list_item = self.flow.node(Role::ListItem, Some(list));
                let body = self.flow.node(Role::ListBody, Some(list_item));
                let rich = self.language_unit(item, body, Face::Bullet);
                let gap = if index == 0 {
                    spacing.heading_gap
                } else {
                    spacing.bullet_gap
                };
                self.bullet(
                    &rich,
                    list_item,
                    self.left(),
                    self.width,
                    Stacking {
                        gap,
                        keep_next: false,
                        keep_together: false,
                    },
                );
            }
            return;
        }
        let paragraph = self.flow.node(Role::P, Some(section_node));
        // A span per language with a separator artifact between each two, in reading order.
        let mut units = Vec::with_capacity(items.len());
        let mut separator_nodes = Vec::new();
        for (index, item) in items.iter().enumerate() {
            if index > 0 {
                separator_nodes.push(self.flow.node(Role::Artifact, Some(paragraph)));
            }
            let span = self.flow.node(Role::Span, Some(paragraph));
            units.push(self.language_unit(item, span, Face::Body));
        }
        let separator = self.theme.layout.language_separator.clone();
        let mut full = Rich::default();
        self.decor(&mut full, Face::Body, &separator, '\u{00B7}', paragraph);
        let mut trimmed = Rich::default();
        self.decor(
            &mut trimmed,
            Face::Body,
            separator.trim_end(),
            '\u{00B7}',
            paragraph,
        );
        let lines = self.flow_units(
            &units,
            &full,
            &trimmed,
            &separator_nodes,
            self.left(),
            self.width,
            Align::Left,
        );
        self.stack(
            lines,
            Stacking {
                gap: spacing.heading_gap,
                keep_next: false,
                keep_together: false,
            },
            None,
        );
    }

    fn language_unit(&self, item: &ResolvedLanguageItem, node: NodeIdx, face: Face) -> Rich {
        let mut rich = Rich::default();
        rich.push(
            self.field_seg(face, &item.language, TextCase::AsWritten),
            node,
        );
        if self.shows(&item.level) {
            rich.push(self.glue(face, " ("), node);
            rich.push(self.field_seg(face, &item.level, TextCase::AsWritten), node);
            rich.push(self.glue(face, ")"), node);
        }
        rich
    }

    /// A custom list: items in a row (separated by dots) or as bullets.
    fn item_list(
        &mut self,
        section_node: NodeIdx,
        section: &ResolvedSection,
        items: &[ResolvedItem],
    ) {
        let spacing = self.theme.tokens.spacing.clone();
        let items: Vec<&ResolvedItem> = items.iter().filter(|i| self.shows(&i.text)).collect();
        if section.items == ItemsDisplay::AsBullets {
            let list = self.flow.node(Role::List, Some(section_node));
            for (index, item) in items.iter().enumerate() {
                let list_item = self.flow.node(Role::ListItem, Some(list));
                let body = self.flow.node(Role::ListBody, Some(list_item));
                let mut rich = Rich::default();
                rich.push(
                    self.field_seg(Face::Bullet, &item.text, TextCase::AsWritten),
                    body,
                );
                let gap = if index == 0 {
                    spacing.heading_gap
                } else {
                    spacing.bullet_gap
                };
                self.bullet(
                    &rich,
                    list_item,
                    self.left(),
                    self.width,
                    Stacking {
                        gap,
                        keep_next: false,
                        keep_together: false,
                    },
                );
            }
            return;
        }
        let paragraph = self.flow.node(Role::P, Some(section_node));
        let separator = self.theme.layout.language_separator.clone();
        let mut rich = Rich::default();
        for (index, item) in items.iter().enumerate() {
            if index > 0 {
                let artifact = self.flow.node(Role::Artifact, Some(paragraph));
                self.decor(
                    &mut rich,
                    Face::Body,
                    &separator,
                    ITEM_LIST_SEPARATOR,
                    artifact,
                );
            }
            // The paragraph shows its items itself; the group keeps each in its place between
            // the separators.
            let group = self.flow.group(paragraph);
            rich.push(
                self.field_seg(Face::Body, &item.text, TextCase::AsWritten),
                group,
            );
        }
        self.paragraph(
            &rich,
            self.left(),
            self.width,
            Stacking {
                gap: spacing.heading_gap,
                keep_next: false,
                keep_together: false,
            },
        );
    }

    /// A bullet: the marker in front of the text, which is indented. `list_item` gets a Label
    /// (the marker) and expects the text's segments to be in its `ListBody` child.
    pub(super) fn bullet(
        &mut self,
        rich: &Rich,
        list_item: NodeIdx,
        x: f32,
        width: f32,
        stacking: Stacking,
    ) {
        let indent = self.theme.tokens.entry.bullet_indent;
        // In a language written right to left the marker hangs at the right.
        let rtl = self.shaper.is_rtl();
        let text_x = if rtl { x } else { x + indent };
        let lines = self.lines(rich, text_x, Some(width - indent), Align::Left);
        let range = self.stack(lines, stacking, None);
        let Some(first) = range.clone().next() else {
            return;
        };
        // The marker is a label that comes before the text in reading order: move it first.
        let label = self.flow.node(Role::Label, None);
        let list = &mut self.flow.nodes[list_item];
        list.children.insert(0, SChild::Node(label));
        let mut marker = Rich::default();
        let glyph = self.theme.layout.bullet.character();
        self.decor(&mut marker, Face::Bullet, &glyph.to_string(), glyph, label);
        let marker_lines = if rtl {
            self.lines(&marker, x + width - indent, Some(indent), Align::Left)
        } else {
            self.lines(&marker, x, None, Align::Left)
        };
        let mut piece = std::mem::take(&mut self.flow.pieces[first]);
        for line in &marker_lines {
            for &id in &line.drafts {
                piece.drafts.push(id);
            }
        }
        self.flow.pieces[first] = piece;
    }
}
