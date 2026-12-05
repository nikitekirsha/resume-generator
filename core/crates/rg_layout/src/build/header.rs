//! The header: name, headline and contacts, on a block or with a rule.

use rg_model::resolve::{ResolvedContact, ResolvedContactValue};
use rg_model::{NodeId, ResolvedResume, format_phone_international};
use rg_scene::{Item, LineItem, Point, Rect, Role, SourceTarget, Stroke, ValueKind};
use rg_theme::{HeaderLayout, HeaderRule, TextCase};

use super::{Align, Builder, Face, Rich, hint, scene_color};
use crate::flow::{Layer, NodeIdx, Piece};
use crate::shaper::Origin;

impl Builder<'_> {
    /// The header is one piece: it never splits, and it is the first thing on page one.
    pub(super) fn header(&mut self, root: NodeIdx, resume: &ResolvedResume) {
        let theme = self.theme;
        let t = &theme.tokens;
        let node = self.flow.node(Role::Section, Some(root));
        let inner_x = self.left() + t.header.padding_left;
        let inner_width = self.width - t.header.padding_left - t.header.padding_right;
        let align = if theme.layout.header_layout == HeaderLayout::Centered {
            Align::Center
        } else {
            Align::Left
        };
        let mut piece = Piece::default();
        let mut y = t.header.padding_top;
        let mut first = true;

        let gap_before = |first: &mut bool| {
            let gap = if *first { 0.0 } else { t.spacing.header_gap };
            *first = false;
            gap
        };

        let name = &resume.header.name;
        if self.shows(name) {
            let h1 = self.flow.node(Role::H1, Some(node));
            let mut rich = Rich::default();
            rich.push(self.field_seg(Face::Name, name, theme.layout.name_case), h1);
            y += gap_before(&mut first);
            let lines = self.lines(&rich, inner_x, Some(inner_width), align);
            y = self.put_lines(&mut piece, &lines, y);
        }
        let headline = &resume.header.headline;
        if self.shows(headline) {
            let p = self.flow.node(Role::P, Some(node));
            let mut rich = Rich::default();
            rich.push(
                self.field_seg(Face::Headline, headline, theme.layout.headline_case),
                p,
            );
            y += gap_before(&mut first);
            let lines = self.lines(&rich, inner_x, Some(inner_width), align);
            y = self.put_lines(&mut piece, &lines, y);
        }
        if !resume.contacts.is_empty() {
            let p = self.flow.node(Role::P, Some(node));
            let lines = self.contact_lines(&resume.contacts, p, inner_x, inner_width, align);
            y += gap_before(&mut first);
            y = self.put_lines(&mut piece, &lines, y);
        } else if self.placeholders && !resume.contacts_hidden {
            let p = self.flow.node(Role::P, Some(node));
            let mut rich = Rich::default();
            // The hint stands for the contact block: a click on it adds the first contact.
            let target = SourceTarget::Value {
                node: NodeId::contacts(),
                value: ValueKind::Email,
            };
            let seg = self.hint_seg(Face::Contacts, hint::CONTACTS, TextCase::AsWritten, target);
            rich.push(seg, p);
            let lines = self.lines(&rich, inner_x, Some(inner_width), align);
            y += gap_before(&mut first);
            y = self.put_lines(&mut piece, &lines, y);
        }
        // Hook for photos: when they are drawn, the photo box of `resume.header.photo` is
        // reserved here (beside the text block, inside the padding) and the text width reduced.
        y += t.header.padding_bottom;
        piece.content_height = y;
        self.header_decoration(&mut piece, node, y);
        self.flow.pieces.push(piece);
    }

    /// The block behind the header and the rule that closes it.
    fn header_decoration(&mut self, piece: &mut Piece, node: NodeIdx, height: f32) {
        let theme = self.theme;
        let t = &theme.tokens;
        let left = self.left();
        if theme.layout.header_layout == HeaderLayout::Block {
            self.artifact_rect(
                piece,
                node,
                Rect::new(left, 0.0, self.width, height),
                t.header.radius,
                scene_color(t.colors.header_fill),
            );
        }
        let color = scene_color(t.colors.header_rule);
        match theme.layout.header_rule {
            HeaderRule::None => {}
            HeaderRule::Left => self.artifact_rect(
                piece,
                node,
                Rect::new(left, 0.0, t.header.rule_width, height),
                0.0,
                color,
            ),
            HeaderRule::Bottom => {
                let y = height - t.header.rule_width;
                match t.header.rule_dash {
                    None => self.artifact_rect(
                        piece,
                        node,
                        Rect::new(left, y, self.width, t.header.rule_width),
                        0.0,
                        color,
                    ),
                    Some(dash) => self.dashed_rule(piece, node, y, dash, color),
                }
            }
        }
    }

    /// A dashed horizontal rule: one line item with a dash pattern, in its own artifact.
    fn dashed_rule(
        &mut self,
        piece: &mut Piece,
        parent: NodeIdx,
        y: f32,
        dash: [f32; 2],
        color: rg_scene::Color,
    ) {
        let width = self.theme.tokens.header.rule_width;
        let artifact = self.flow.node(Role::Artifact, Some(parent));
        let center = y + width / 2.0;
        let left = self.left();
        let item = Item::Line(LineItem {
            from: Point::new(left, center),
            to: Point::new(left + self.width, center),
            stroke: Stroke {
                dash: Some(dash),
                ..Stroke::solid(width, color)
            },
        });
        piece
            .drafts
            .push(self.flow.draft(item, Layer::Back, artifact));
    }

    /// The contacts as lines that break only between contacts.
    fn contact_lines(
        &mut self,
        contacts: &[ResolvedContact],
        paragraph: NodeIdx,
        x: f32,
        width: f32,
        align: Align,
    ) -> Vec<super::LineDraft> {
        // A span per contact with a separator artifact between each two, in reading order.
        let mut units = Vec::with_capacity(contacts.len());
        let mut separator_nodes = Vec::new();
        for (index, contact) in contacts.iter().enumerate() {
            if index > 0 {
                separator_nodes.push(self.flow.node(Role::Artifact, Some(paragraph)));
            }
            let span = self.flow.node(Role::Span, Some(paragraph));
            units.push(self.contact_unit(contact, span));
        }
        let separator = self.theme.layout.contact_separator.clone();
        let mut full = Rich::default();
        self.decor(&mut full, Face::Contacts, &separator, '\u{00B7}', paragraph);
        let mut trimmed = Rich::default();
        self.decor(
            &mut trimmed,
            Face::Contacts,
            separator.trim_end(),
            '\u{00B7}',
            paragraph,
        );
        self.flow_units(&units, &full, &trimmed, &separator_nodes, x, width, align)
    }

    fn contact_unit(&mut self, contact: &ResolvedContact, span: NodeIdx) -> Rich {
        let mut rich = Rich::default();
        let value = |kind: ValueKind| SourceTarget::Value {
            node: contact.id.clone(),
            value: kind,
        };
        match &contact.value {
            ResolvedContactValue::Location { text } => {
                rich.push(
                    self.field_seg(Face::Contacts, text, rg_theme::TextCase::AsWritten),
                    span,
                );
            }
            ResolvedContactValue::Email { address } => {
                let seg = self.seg(
                    Face::Contacts,
                    address.clone(),
                    Origin::Source {
                        target: value(ValueKind::Email),
                        text: address.clone(),
                        generated: false,
                    },
                );
                rich.push_linked(seg, span, format!("mailto:{address}"));
            }
            ResolvedContactValue::Phone { number, .. } => {
                let shown = self
                    .phones
                    .entry(number.clone())
                    .or_insert_with(|| format_phone_international(number))
                    .clone();
                let seg = self.seg(
                    Face::Contacts,
                    shown.clone(),
                    Origin::Source {
                        target: value(ValueKind::Phone),
                        text: shown,
                        generated: true,
                    },
                );
                rich.push_linked(seg, span, format!("tel:{number}"));
            }
            ResolvedContactValue::Link { url, .. } => {
                let seg = self.seg(
                    Face::Contacts,
                    url.clone(),
                    Origin::Source {
                        target: value(ValueKind::Link),
                        text: url.clone(),
                        generated: false,
                    },
                );
                rich.push_linked(seg, span, web_address(url));
            }
        }
        rich
    }
}

/// The URL a link opens: the text as typed, with `https://` when it has no scheme.
pub(super) fn web_address(text: &str) -> String {
    if text.contains("://") || text.starts_with("mailto:") {
        text.to_owned()
    } else {
        format!("https://{text}")
    }
}
