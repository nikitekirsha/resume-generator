//! Entries: title line, place line, description, bullets, keywords, and their styles.

use rg_model::resolve::{ResolvedEntry, ResolvedSection};
use rg_scene::{Role, SourceTarget, Stroke, ValueKind};
use rg_theme::{DatesPosition, EntryStyle, TextCase};

use super::header::web_address;
use super::{Align, Builder, Face, Rich, Stacking, scene_color};
use crate::flow::{Dot, Group, GroupKind, NodeIdx};
use crate::shaper::Origin;

/// Between a title and its organization.
const TITLE_SEPARATOR: &str = " \u{00B7} ";

/// Where an entry's content goes, after card padding, timeline line and dates column.
#[derive(Debug, Clone, Copy)]
struct Columns {
    /// Left edge and width of the whole entry (inside card padding or timeline indent).
    x: f32,
    width: f32,
    /// Left edge and width of the content under the title.
    content_x: f32,
    content_width: f32,
}

impl Builder<'_> {
    pub(super) fn entries(
        &mut self,
        section_node: NodeIdx,
        section: &ResolvedSection,
        entries: &[ResolvedEntry],
    ) {
        // The card or timeline decorates a section whose entries have more than a title line:
        // a section of bare title lines (the design's education) stays plain.
        let style = if entries.iter().any(has_body) {
            self.theme.layout.entry_style
        } else {
            EntryStyle::Plain
        };
        for (index, entry) in entries.iter().enumerate() {
            self.entry(section_node, section, entry, index, style);
        }
    }

    fn columns(&self, style: EntryStyle) -> Columns {
        let t = &self.theme.tokens;
        let (mut x, mut width) = (self.left(), self.width);
        match style {
            EntryStyle::Plain => {}
            EntryStyle::Card => {
                x += t.entry.card_padding_x;
                width -= 2.0 * t.entry.card_padding_x;
            }
            EntryStyle::Timeline => {
                // The line is part of the indent, at its left edge.
                x += t.entry.timeline_indent;
                width -= t.entry.timeline_indent;
            }
        }
        let (content_x, content_width) = if self.theme.layout.dates == DatesPosition::LeftBelowTitle
        {
            let offset = t.entry.dates_column_width + t.entry.dates_column_gap;
            (x + offset, width - offset)
        } else {
            (x, width)
        };
        Columns {
            x,
            width,
            content_x,
            content_width,
        }
    }

    #[allow(clippy::too_many_lines)] // the parts of an entry in reading order, clearer unsplit
    fn entry(
        &mut self,
        section_node: NodeIdx,
        section: &ResolvedSection,
        entry: &ResolvedEntry,
        index: usize,
        style: EntryStyle,
    ) {
        let theme = self.theme;
        let t = &theme.tokens;
        let columns = self.columns(style);
        let first_piece = self.flow.pieces.len();
        let node = self.flow.node(Role::Section, Some(section_node));
        let h3 = self.flow.node(Role::H3, Some(node));
        let gap = t.spacing.entry_gap;
        let has_more = has_body(entry);

        // Title line: "Title · Organization", dates at the right or in the left column. The
        // nodes are made in reading order: title, separator, organization, dates.
        let dates_text = self.language.format_range(&entry.dates);
        let dates_right = theme.layout.dates == DatesPosition::Right && !dates_text.is_empty();
        let mut title = Rich::default();
        if !entry.title.text.is_empty() {
            let shown = self.flow.group(h3);
            title.push(
                self.field_seg(Face::EntryTitle, &entry.title, TextCase::AsWritten),
                shown,
            );
        }
        if !entry.organization.text.is_empty() {
            if !title.is_empty() {
                let artifact = self.flow.node(Role::Artifact, Some(h3));
                self.decor(
                    &mut title,
                    Face::EntryTitle,
                    TITLE_SEPARATOR,
                    '\u{00B7}',
                    artifact,
                );
            }
            let shown = self.flow.group(h3);
            title.push(
                self.field_seg(Face::EntryTitle, &entry.organization, TextCase::AsWritten),
                shown,
            );
        }
        let mut dates = Rich::default();
        if !dates_text.is_empty() {
            let span = self.flow.node(Role::Span, Some(h3));
            dates.push(
                self.seg(
                    Face::Dates,
                    dates_text.clone(),
                    Origin::Source {
                        target: SourceTarget::Value {
                            node: entry.id.clone(),
                            value: ValueKind::Dates,
                        },
                        text: dates_text,
                        generated: true,
                    },
                ),
                span,
            );
        }
        let dates_width = if dates.is_empty() {
            0.0
        } else {
            self.shaper.shape(&dates.segs, None).width()
        };
        let title_width = if dates_right {
            columns.content_width - dates_width - t.entry.dates_column_gap
        } else {
            columns.content_width
        };
        let mut title_lines = if title.is_empty() {
            Vec::new()
        } else {
            self.lines(&title, columns.content_x, Some(title_width), Align::Left)
        };
        // Dates at the right share the title's first line, on its baseline. Dates in the column
        // on the left wait until the entry's lines exist: they go beside its second line.
        let mut left_dates = Vec::new();
        if !dates.is_empty() {
            if dates_right {
                let dates_x = columns.x + columns.width - dates_width;
                let dates_lines = self.lines(&dates, dates_x, Some(dates_width), Align::Left);
                if let Some(date_line) = dates_lines.into_iter().next() {
                    if title_lines.is_empty() {
                        title_lines.push(date_line);
                    } else {
                        let shift = title_lines[0].ascent - date_line.ascent;
                        for &id in &date_line.drafts {
                            self.flow.shift(id, shift);
                        }
                        title_lines[0].drafts.extend(date_line.drafts);
                    }
                }
            } else {
                left_dates = self.lines(
                    &dates,
                    columns.x,
                    Some(t.entry.dates_column_width),
                    Align::Left,
                );
            }
        }
        let has_more = has_more || !left_dates.is_empty();
        let head_stacking = Stacking {
            gap,
            keep_next: has_more,
            keep_together: true,
        };
        self.stack(title_lines, head_stacking, None);

        // Place line, with the entry link after it.
        let mut place = Rich::default();
        let p = self.flow.node(Role::P, Some(node));
        if !entry.place.text.is_empty() {
            let shown = self.flow.group(p);
            place.push(
                self.field_seg(Face::Place, &entry.place, TextCase::AsWritten),
                shown,
            );
        }
        if let Some(link) = &entry.link {
            if !place.is_empty() {
                let artifact = self.flow.node(Role::Artifact, Some(p));
                self.decor(
                    &mut place,
                    Face::Place,
                    TITLE_SEPARATOR,
                    '\u{00B7}',
                    artifact,
                );
            }
            let seg = self.seg(
                Face::Place,
                link.clone(),
                Origin::Source {
                    target: SourceTarget::Value {
                        node: entry.id.clone(),
                        value: ValueKind::Link,
                    },
                    text: link.clone(),
                    generated: false,
                },
            );
            let shown = self.flow.group(p);
            place.push_linked(seg, shown, web_address(link));
        }
        let inner_gap = t.spacing.entry_inner_gap;
        let has_after_place = !entry.description.text.is_empty()
            || !entry.bullets.is_empty()
            || !entry.keywords.is_empty();
        let title_exists = self.flow.pieces.len() > first_piece;
        if !place.is_empty() {
            let gap = if title_exists {
                inner_gap
            } else {
                head_stacking.gap
            };
            self.paragraph(
                &place,
                columns.content_x,
                columns.content_width,
                Stacking {
                    gap,
                    keep_next: has_after_place,
                    keep_together: true,
                },
            );
        }

        if !entry.description.text.is_empty() {
            let p = self.flow.node(Role::P, Some(node));
            let mut rich = Rich::default();
            rich.push(
                self.field_seg(Face::Body, &entry.description, TextCase::AsWritten),
                p,
            );
            self.paragraph(
                &rich,
                columns.content_x,
                columns.content_width,
                Stacking {
                    gap: inner_gap,
                    keep_next: false,
                    keep_together: false,
                },
            );
            // Keep the head with the description's first line, not with all of it.
        }

        if !entry.bullets.is_empty() {
            let list = self.flow.node(Role::List, Some(node));
            for (bullet_index, bullet) in entry.bullets.iter().enumerate() {
                let item = self.flow.node(Role::ListItem, Some(list));
                let body = self.flow.node(Role::ListBody, Some(item));
                let mut rich = Rich::default();
                rich.push(
                    self.field_seg(Face::Bullet, &bullet.text, TextCase::AsWritten),
                    body,
                );
                let gap = if bullet_index == 0 {
                    inner_gap + t.spacing.bullets_top
                } else {
                    t.spacing.bullet_gap
                };
                self.bullet(
                    &rich,
                    item,
                    columns.content_x,
                    columns.content_width,
                    Stacking {
                        gap,
                        keep_next: false,
                        keep_together: false,
                    },
                );
            }
        }

        if !entry.keywords.is_empty() {
            let p = self.flow.node(Role::P, Some(node));
            let mut rich = Rich::default();
            if let Some(label) = section
                .keywords_label
                .as_ref()
                .filter(|l| !l.text.is_empty())
            {
                rich.push(self.field_seg(Face::Body, label, TextCase::AsWritten), p);
                let separator = theme.layout.skills_label_separator.clone();
                rich.push(self.glue(Face::Body, &separator), p);
            }
            self.joined(&mut rich, Face::Body, &entry.keywords, p);
            self.paragraph(
                &rich,
                columns.content_x,
                columns.content_width,
                Stacking {
                    gap: inner_gap,
                    keep_next: false,
                    keep_together: false,
                },
            );
        }

        self.attach_left_dates(first_piece, left_dates);

        // Entries after the first start with extra space inside their own box, so that a
        // timeline line or a card covers it.
        if index > 0
            && let Some(first) = self.flow.pieces.get_mut(first_piece)
        {
            first.inset_top += t.spacing.entry_separation;
        }
        self.decorate_entry(node, index, style, first_piece);
    }

    /// Puts the dates of the left column beside the entry's second line, baselines level; an
    /// entry with no second line gets one for the dates.
    fn attach_left_dates(&mut self, first: usize, lines: Vec<super::LineDraft>) {
        for (offset, line) in lines.into_iter().enumerate() {
            let index = first + 1 + offset;
            let shift = if let Some(piece) = self.flow.pieces.get(index) {
                let baseline =
                    piece
                        .drafts
                        .iter()
                        .find_map(|&id| match &self.flow.drafts[id].item {
                            rg_scene::Item::Text(run) => Some(run.origin.y),
                            _ => None,
                        });
                baseline.map_or(0.0, |baseline| baseline - line.ascent)
            } else {
                if let Some(previous) = self.flow.pieces.last_mut() {
                    previous.keep_next = true;
                }
                self.flow.pieces.push(crate::flow::Piece {
                    content_height: line.height,
                    ..crate::flow::Piece::default()
                });
                0.0
            };
            for &id in &line.drafts {
                self.flow.shift(id, shift);
                self.flow.pieces[index].drafts.push(id);
            }
        }
    }

    /// Card padding and the group that draws the card or the timeline.
    fn decorate_entry(&mut self, node: NodeIdx, index: usize, style: EntryStyle, first: usize) {
        let t = &self.theme.tokens;
        let last = self.flow.pieces.len();
        if first >= last {
            return;
        }
        let kind = match style {
            EntryStyle::Plain => return,
            EntryStyle::Card => GroupKind::Card {
                x: self.left(),
                width: self.width,
                fill: scene_color(t.colors.card_fill),
                radius: t.entry.card_radius,
            },
            EntryStyle::Timeline => GroupKind::Timeline {
                x: self.left(),
                line: Stroke::solid(
                    t.entry.timeline_line_width,
                    scene_color(t.colors.timeline_line),
                ),
                dot: Dot {
                    diameter: t.entry.timeline_dot_diameter,
                    top: t.entry.timeline_dot_top,
                    ring: t.entry.timeline_dot_ring_width,
                    color: scene_color(t.colors.timeline_dot),
                    paper: scene_color(t.colors.paper),
                    filled: index == 0,
                },
            },
        };
        let group = self.flow.groups.len();
        self.flow.groups.push(Group { kind, node });
        for piece in &mut self.flow.pieces[first..last] {
            piece.group = Some(group);
        }
        if style == EntryStyle::Card {
            self.flow.pieces[first].inset_top += t.entry.card_padding_y;
            self.flow.pieces[last - 1].inset_bottom += t.entry.card_padding_y;
        }
    }
}

/// Whether an entry has anything under its title line.
fn has_body(entry: &ResolvedEntry) -> bool {
    !entry.place.text.is_empty()
        || entry.link.is_some()
        || !entry.description.text.is_empty()
        || !entry.bullets.is_empty()
        || !entry.keywords.is_empty()
}
