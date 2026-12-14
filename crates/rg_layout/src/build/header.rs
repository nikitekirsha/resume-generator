//! The header: name, headline and contacts, on a block or with a rule, and the photo.

use rg_model::resolve::{ResolvedContact, ResolvedContactValue};
use rg_model::{NodeId, ResolvedResume, format_phone_international};
use rg_scene::{ImageItem, Item, LineItem, Point, Rect, Role, SourceTarget, Stroke, ValueKind};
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
        let mut inner_x = self.left() + t.header.padding_left;
        let mut inner_width = self.width - t.header.padding_left - t.header.padding_right;
        let centered = theme.layout.header_layout == HeaderLayout::Centered;
        let align = if centered { Align::Center } else { Align::Left };
        let mut piece = Piece::default();
        let mut y = t.header.padding_top;
        let mut first = true;

        // The photo is a square at the top of the header: above the centered name, or at the
        // end of the line of a left-aligned header (its start in a right-to-left language),
        // which takes its side and the gap from the text's width.
        let photo = self.photo_box(resume, inner_x, inner_width, centered);
        if let Some(rect) = photo {
            let side = rect.width + t.header.photo_gap;
            if centered {
                y += side;
            } else {
                inner_width = (inner_width - side).max(0.0);
                if self.shaper.is_rtl() {
                    inner_x += side;
                }
            }
        }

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
            let seg = self.hint_seg(Face::Contacts, hint::contacts, TextCase::AsWritten, target);
            rich.push(seg, p);
            let lines = self.lines(&rich, inner_x, Some(inner_width), align);
            y += gap_before(&mut first);
            y = self.put_lines(&mut piece, &lines, y);
        }
        if let (Some(rect), Some(file)) = (photo, &resume.header.photo) {
            // Read after the text: a parser meets the name first.
            let figure = self.flow.node(Role::Figure, Some(node));
            let item = Item::Image(ImageItem {
                rect,
                radius: t.header.photo_radius,
                image: file.file.clone(),
                alt: resume.header.name.text.clone(),
            });
            piece
                .drafts
                .push(self.flow.draft(item, Layer::Front, figure));
            // The header is never shorter than the photo beside its text.
            y = y.max(rect.bottom());
        }
        y += t.header.padding_bottom;
        piece.content_height = y;
        self.header_decoration(&mut piece, node, y);
        self.flow.pieces.push(piece);
    }

    /// Where the photo goes in the header, relative to its top, when the version shows one: a
    /// square of the theme's photo size (no wider than the header's text box), centered over
    /// the text, or at its end (its start right to left).
    fn photo_box(
        &self,
        resume: &ResolvedResume,
        inner_x: f32,
        inner_width: f32,
        centered: bool,
    ) -> Option<Rect> {
        if !self.photo || resume.header.photo.is_none() {
            return None;
        }
        let header = &self.theme.tokens.header;
        let side = header.photo_size.min(inner_width);
        if side <= 0.0 {
            return None;
        }
        let x = if centered {
            inner_x + (inner_width - side) / 2.0
        } else if self.shaper.is_rtl() {
            inner_x
        } else {
            inner_x + inner_width - side
        };
        Some(Rect::new(x, header.padding_top, side, side))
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
