//! Building the flow of a resume: text styles, paragraphs and the blocks.
//!
//! The builder reads a resolved resume and a theme and fills a [`Flow`]; it contains no design
//! constants, every distance, size and color comes from the theme.

mod entry;
mod header;
mod hint;

pub use hint::field as field_hint;
mod section;

use std::borrow::Cow;
use std::collections::HashMap;
use std::ops::Range;

use rg_fonts::{FontId, match_face, metrics};
use rg_model::{DateStyle, FieldRef, ResolvedResume, SectionKind};
use rg_scene::{
    Color, EllipseItem, Glyph, Item, LinkItem, Point, Rect, RectItem, Role, SourceTarget, TextRun,
    TextSource,
};
use rg_theme::{EntryPart, PartColor, TextCase, Theme};

use crate::flow::{DraftId, Flow, Layer, NodeIdx, Piece};
use crate::locale::Language;
use crate::shaper::{LineHeight, Origin, Seg, Shaped, ShapedRun, Shaper};

/// The text roles of a theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Face {
    Name,
    Headline,
    Heading,
    Contacts,
    Body,
    Bullet,
    EntryTitle,
    Dates,
    Place,
    /// The description of an entry.
    Description,
    /// The keywords line of an entry.
    Keywords,
}

/// The look of one text role.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TextStyle {
    pub font: FontId,
    pub size: f32,
    pub color: Color,
    pub letter_spacing: f32,
    pub line_height: LineHeight,
}

/// Horizontal alignment inside the available width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Align {
    Left,
    Center,
}

/// The link that covers a segment.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Link {
    pub url: String,
    /// Words that link somewhere are underlined; an address shows what it is by itself.
    pub underlined: bool,
}

/// A paragraph under construction: segments with the structure node each belongs to and the
/// link, if any, that covers it.
#[derive(Debug, Default)]
pub(crate) struct Rich {
    pub segs: Vec<Seg>,
    pub nodes: Vec<NodeIdx>,
    pub links: Vec<Option<Link>>,
    /// Decoration glyphs the font lacks, drawn as dots: (segment, byte offset of the stand-in).
    pub dots: Vec<(usize, usize)>,
}

impl Rich {
    pub fn push(&mut self, seg: Seg, node: NodeIdx) -> usize {
        self.segs.push(seg);
        self.nodes.push(node);
        self.links.push(None);
        self.segs.len() - 1
    }

    pub fn push_linked(&mut self, seg: Seg, node: NodeIdx, url: String) {
        let index = self.push(seg, node);
        self.links[index] = Some(Link {
            url,
            underlined: false,
        });
    }

    pub fn is_empty(&self) -> bool {
        self.segs.iter().all(|s| s.text.is_empty())
    }
}

/// One shaped line turned into drafts, ready to become a piece or part of one.
#[derive(Debug, Clone)]
pub(crate) struct LineDraft {
    pub height: f32,
    /// Distance from the line top to the baseline.
    pub ascent: f32,
    pub width: f32,
    pub drafts: Vec<DraftId>,
}

/// What building found out about the text besides the flow.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct BuildFacts {
    /// Fields with a word wider than its line.
    pub overflowing: Vec<FieldRef>,
    /// Characters no font can print, with the text they are in.
    pub unprintable: Vec<(char, Option<SourceTarget>)>,
}

/// How the lines of a paragraph become pieces.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Stacking {
    /// Space above the first line.
    pub gap: f32,
    /// The last line stays with the next piece.
    pub keep_next: bool,
    /// Every line stays with the next (headings, entry heads): no page break inside.
    pub keep_together: bool,
}

pub(crate) struct Builder<'a> {
    pub theme: &'a Theme,
    pub language: Language,
    pub date_style: DateStyle,
    pub shaper: &'a mut Shaper,
    pub phones: &'a mut HashMap<String, String>,
    pub flow: Flow,
    /// Width between the page margins.
    pub width: f32,
    pub overflowing: Vec<FieldRef>,
    /// Characters no font can print, each with the text it is in (`None` for text the layout
    /// adds itself), once per pair, in reading order.
    pub unprintable: Vec<(char, Option<SourceTarget>)>,
    /// The field being edited: it keeps a line and an empty run while it has no text.
    pub editing: Option<FieldRef>,
    /// Empty fields show a hint (see `LayoutOptions::placeholders`).
    pub placeholders: bool,
    /// The header shows the resume's photo (see `LayoutOptions::show_photo`).
    pub photo: bool,
    /// The kind of the section being built, which names the hints of its entries.
    pub section_kind: Option<SectionKind>,
    /// The theme of each kind of section that does something differently from `theme`, by
    /// the kind's name.
    pub section_themes: &'a [(String, Theme)],
}

impl<'a> Builder<'a> {
    pub fn new(
        theme: &'a Theme,
        language: Language,
        date_style: DateStyle,
        page_width: f32,
        shaper: &'a mut Shaper,
        phones: &'a mut HashMap<String, String>,
        editing: Option<FieldRef>,
    ) -> Self {
        Self {
            theme,
            language,
            date_style,
            shaper,
            phones,
            flow: Flow::default(),
            width: page_width - 2.0 * theme.tokens.spacing.page_x,
            overflowing: Vec::new(),
            unprintable: Vec::new(),
            editing,
            placeholders: false,
            photo: false,
            section_kind: None,
            section_themes: &[],
        }
    }

    /// Whether `text` takes part in the layout: it has text, it is the field being edited, or
    /// it shows a hint.
    pub fn shows(&self, text: &rg_model::resolve::ResolvedText) -> bool {
        !text.text.is_empty()
            || self.editing.as_ref() == Some(&text.field)
            || self.hint_of(&text.field).is_some()
    }

    /// The hint an empty `field` shows, when hints are on.
    fn hint_of(&self, field: &FieldRef) -> Option<Cow<'static, str>> {
        if !self.placeholders {
            return None;
        }
        hint::field(field.field, self.section_kind)
    }

    /// A hint in the style of `face`, standing for the empty `target`; `hint` makes its text.
    /// A translation no font can draw (no installed font has Chinese or Japanese) is shown in
    /// English.
    pub fn hint_seg(
        &self,
        face: Face,
        hint: impl Fn() -> Cow<'static, str>,
        case: TextCase,
        target: SourceTarget,
    ) -> Seg {
        let font = self.style(face).font;
        let translated = hint();
        let text = if translated
            .chars()
            .all(|ch| ch.is_whitespace() || self.shaper.can_show(font, ch))
        {
            translated
        } else {
            rg_i18n::in_english(hint)
        };
        self.seg(
            face,
            apply_case(&text, case),
            Origin::Placeholder { target },
        )
    }

    /// Whether `rich` holds only the empty text of the field being edited.
    pub fn is_placeholder(&self, rich: &Rich) -> bool {
        rich.is_empty() && self.placeholder_seg(rich).is_some()
    }

    fn placeholder_seg(&self, rich: &Rich) -> Option<usize> {
        let editing = self.editing.as_ref()?;
        rich.segs.iter().position(|seg| {
            matches!(
                &seg.origin,
                Origin::Source { target: SourceTarget::Field { field }, .. } if field == editing
            )
        })
    }

    /// Builds the whole flow for `resume`.
    pub fn build(mut self, resume: &ResolvedResume) -> (Flow, BuildFacts) {
        let root = self.flow.node(Role::Document, None);
        self.section_kind = None;
        self.header(root, resume);
        for section in &resume.sections {
            self.section(root, section);
        }
        let facts = BuildFacts {
            overflowing: self.overflowing,
            unprintable: self.unprintable,
        };
        (self.flow, facts)
    }

    pub fn left(&self) -> f32 {
        self.theme.tokens.spacing.page_x
    }

    /// The color the theme gives `part` of an entry.
    fn part_color(&self, part: EntryPart) -> rg_theme::Color {
        let colors = &self.theme.tokens.colors;
        match self.theme.part(part).color {
            Some(PartColor::Muted) => colors.muted,
            Some(PartColor::Accent) => colors.accent,
            Some(PartColor::Ink) | None => colors.ink,
        }
    }

    /// The space the theme puts above `part` of an entry.
    pub fn part_gap(&self, part: EntryPart) -> f32 {
        self.theme.part(part).gap_above.unwrap_or_default()
    }

    pub fn style(&self, face: Face) -> TextStyle {
        let t = &self.theme.tokens;
        let pick = |face: &rg_fonts::Face| match_face(face.family, face.weight, face.italic);
        let font_of = &t.fonts;
        let (font, size, color, letter_spacing, line_height) = match face {
            Face::Name => (
                pick(&font_of.name),
                t.sizes.name,
                t.colors.name,
                t.letter_spacing.name,
                LineHeight::Font,
            ),
            Face::Headline => (
                pick(&font_of.headline),
                t.sizes.headline,
                t.colors.headline,
                t.letter_spacing.headline,
                LineHeight::Font,
            ),
            Face::Heading => (
                pick(&font_of.heading),
                t.sizes.heading,
                t.colors.heading,
                t.letter_spacing.heading,
                LineHeight::Font,
            ),
            Face::Contacts => (
                pick(&font_of.contacts),
                t.sizes.contacts,
                t.colors.contacts,
                0.0,
                LineHeight::Font,
            ),
            Face::Body => (
                pick(&font_of.body),
                t.sizes.body,
                t.colors.ink,
                0.0,
                LineHeight::Multiple(t.line_heights.body),
            ),
            Face::Bullet => (
                pick(&font_of.body),
                t.sizes.body,
                self.part_color(EntryPart::Bullets),
                0.0,
                LineHeight::Multiple(t.line_heights.bullets),
            ),
            Face::EntryTitle => (
                pick(&font_of.entry_title),
                t.sizes.entry_title,
                self.part_color(EntryPart::Title),
                0.0,
                LineHeight::Font,
            ),
            Face::Dates => (
                pick(&font_of.meta),
                t.sizes.meta,
                t.colors.period,
                0.0,
                LineHeight::Font,
            ),
            Face::Place => (
                pick(&font_of.place),
                t.sizes.meta,
                self.part_color(EntryPart::Place),
                0.0,
                LineHeight::Font,
            ),
            Face::Description => (
                pick(&font_of.body),
                t.sizes.body,
                self.part_color(EntryPart::Description),
                0.0,
                LineHeight::Multiple(t.line_heights.body),
            ),
            Face::Keywords => (
                pick(&font_of.body),
                t.sizes.body,
                self.part_color(EntryPart::Keywords),
                0.0,
                LineHeight::Multiple(t.line_heights.body),
            ),
        };
        TextStyle {
            font,
            size,
            color: scene_color(color),
            letter_spacing,
            line_height,
        }
    }

    /// A segment of text that the user edits, shown in `case`.
    pub fn field_seg(
        &self,
        face: Face,
        text: &rg_model::resolve::ResolvedText,
        case: TextCase,
    ) -> Seg {
        if text.text.is_empty() && self.hint_of(&text.field).is_some() {
            let target = SourceTarget::Field {
                field: text.field.clone(),
            };
            let hint = || self.hint_of(&text.field).unwrap_or_default();
            return self.hint_seg(face, hint, case, target);
        }
        self.seg(
            face,
            apply_case(&text.text, case),
            Origin::Source {
                target: SourceTarget::Field {
                    field: text.field.clone(),
                },
                text: text.text.to_string(),
                start: 0,
                generated: false,
            },
        )
    }

    /// Adds a text that may have bold parts and links to `rich`, one segment per part.
    pub fn push_styled(
        &self,
        rich: &mut Rich,
        face: Face,
        text: &rg_model::resolve::ResolvedText,
        node: NodeIdx,
    ) {
        if !text.text.is_styled() {
            rich.push(self.field_seg(face, text, TextCase::AsWritten), node);
            return;
        }
        // Every text that takes styles is set in the body font.
        let body = &self.theme.tokens.fonts.body;
        let bold = match_face(body.family, BOLD, body.italic);
        for (range, part, style) in text.text.pieces() {
            let origin = Origin::Source {
                target: SourceTarget::Field {
                    field: text.field.clone(),
                },
                text: part.to_owned(),
                start: range.start,
                generated: false,
            };
            let mut seg = self.seg(face, part.to_owned(), origin);
            if style.bold {
                seg.font = bold;
            }
            let index = rich.push(seg, node);
            rich.links[index] = style.link.as_deref().map(|address| Link {
                url: header::web_address(address),
                underlined: true,
            });
        }
    }

    pub fn seg(&self, face: Face, text: String, origin: Origin) -> Seg {
        let style = self.style(face);
        Seg {
            text: shown(text),
            font: style.font,
            size: style.size,
            color: style.color,
            letter_spacing: style.letter_spacing,
            line_height: style.line_height,
            origin,
        }
    }

    /// Text that is part of the content but not of a field: ": ", ", ", parentheses.
    pub fn glue(&self, face: Face, text: &str) -> Seg {
        self.seg(face, text.to_owned(), Origin::Plain)
    }

    /// A decoration made of `glyph` (a separator, a bullet), possibly with spaces around it.
    /// When the font has no glyph for it the glyph is replaced by a space and recorded in
    /// `rich.dots`, so a vector dot is drawn in its place.
    pub fn decor(&self, rich: &mut Rich, face: Face, text: &str, glyph: char, node: NodeIdx) {
        let mut seg = self.seg(face, text.to_owned(), Origin::Plain);
        if !Shaper::has_glyph(seg.font, glyph)
            && let Some(offset) = text.find(glyph)
        {
            seg.text = text.replacen(glyph, " ", 1);
            let index = rich.push(seg, node);
            rich.dots.push((index, offset));
        } else {
            rich.push(seg, node);
        }
    }

    /// Shapes a paragraph and turns its lines into drafts at `x`; `width` limits the lines.
    pub fn lines(
        &mut self,
        rich: &Rich,
        x: f32,
        width: Option<f32>,
        align: Align,
    ) -> Vec<LineDraft> {
        let shaped = self.shaper.shape(&rich.segs, width);
        if shaped.lines.is_empty()
            && let Some(line) = self.placeholder_line(rich, x)
        {
            return vec![line];
        }
        self.emit(rich, &shaped, x, width, align)
    }

    /// The line of an empty field that is being edited: as tall as a line of its text would be,
    /// with an empty run that gives the caret a place and a source.
    fn placeholder_line(&mut self, rich: &Rich, x: f32) -> Option<LineDraft> {
        let index = self.placeholder_seg(rich)?;
        let seg = &rich.segs[index];
        let probe = Seg {
            text: " ".to_owned(),
            origin: Origin::Plain,
            ..seg.clone()
        };
        let shaped = self.shaper.shape(&[probe], None);
        let line = shaped.lines.first()?;
        let ascent = line.baseline - line.top;
        let descent = line.height - ascent;
        let run = Item::Text(TextRun {
            font: seg.font,
            size: seg.size,
            color: seg.color,
            origin: Point::new(x, ascent),
            ascent,
            descent,
            text: String::new(),
            glyphs: Vec::new(),
            source: text_source(seg, &(0..0)),
        });
        let draft = self.flow.draft(run, Layer::Front, rich.nodes[index]);
        Some(LineDraft {
            height: line.height,
            ascent,
            width: 0.0,
            drafts: vec![draft],
        })
    }

    /// Turns shaped lines into drafts: text runs, link areas and vector dots.
    pub fn emit(
        &mut self,
        rich: &Rich,
        shaped: &Shaped,
        x: f32,
        width: Option<f32>,
        align: Align,
    ) -> Vec<LineDraft> {
        let mut out = Vec::with_capacity(shaped.lines.len());
        self.note_unprintable(rich, shaped);
        let missing = self.missing_placeholder(rich, shaped);
        for (line_index, line) in shaped.lines.iter().enumerate() {
            let available = width.unwrap_or(line.width);
            let dx = match align {
                // A right-to-left paragraph starts at the right edge.
                Align::Left if self.shaper.is_rtl() => available - ink_right(rich, line),
                Align::Left => 0.0,
                Align::Center => ((available - line.width) / 2.0).max(0.0),
            };
            let ascent = line.baseline - line.top;
            let descent = line.height - ascent;
            let mut drafts = Vec::new();
            if width.is_some() && line.width > available + OVERFLOW_TOLERANCE {
                for run in &line.runs {
                    if let Origin::Source {
                        target: SourceTarget::Field { field },
                        ..
                    } = &rich.segs[run.seg].origin
                        && !self.overflowing.contains(field)
                    {
                        self.overflowing.push(field.clone());
                    }
                }
            }
            let mut areas: Vec<LinkArea> = Vec::new();
            for (run_index, run) in line.runs.iter().enumerate() {
                let seg = &rich.segs[run.seg];
                let origin_x = x + dx + run.x;
                let glyphs: Vec<Glyph> = run
                    .glyphs
                    .iter()
                    .map(|g| Glyph {
                        id: g.id,
                        x: x + dx + g.x,
                        dy: g.dy,
                        advance: g.advance,
                        cluster: to_u32(g.cluster.start - run.text.start)
                            ..to_u32(g.cluster.end - run.text.start),
                    })
                    .collect();
                let run_width = glyphs
                    .iter()
                    .map(|g| g.x + g.advance)
                    .fold(origin_x, f32::max)
                    - origin_x;
                let item = Item::Text(TextRun {
                    font: run.font,
                    size: seg.size,
                    color: seg.color,
                    origin: Point::new(origin_x, ascent),
                    ascent,
                    descent,
                    text: seg.text[run.text.clone()].to_owned(),
                    glyphs,
                    source: text_source(seg, &run.text),
                });
                drafts.push(self.flow.draft(item, Layer::Front, rich.nodes[run.seg]));
                if rich.links[run.seg].is_some() {
                    let rect = Rect::new(origin_x, 0.0, run_width, line.height);
                    cover_with_link(&mut areas, rich, run_index, run.seg, rect);
                }
                for &(dot_seg, offset) in &rich.dots {
                    if dot_seg != run.seg || !run.text.contains(&offset) {
                        continue;
                    }
                    let Some(glyph) = run.glyphs.iter().find(|g| g.cluster.start == offset) else {
                        continue;
                    };
                    let dot = vector_dot(seg, x + dx + glyph.x, glyph.advance, ascent);
                    drafts.push(self.flow.draft(dot, Layer::Back, rich.nodes[run.seg]));
                }
            }
            for area in areas {
                drafts.extend(self.link_drafts(
                    rich,
                    &area,
                    x + dx + ink_right(rich, line),
                    ascent,
                ));
            }
            if let Some(text) = line.text.as_ref().filter(|_| line.runs.is_empty()) {
                let origin = Point::new(x + dx, ascent);
                drafts.extend(self.blank_line_run(rich, text.start, origin, ascent, descent));
            }
            if let Some((at, offset)) = missing
                && at == line_index
            {
                let origin = Point::new(x + dx + offset, ascent);
                drafts.extend(self.empty_run(rich, origin, ascent, descent));
            }
            out.push(LineDraft {
                height: line.height,
                ascent,
                width: line.width,
                drafts,
            });
        }
        out
    }

    /// The link over `area` and its underline, which ends with the letters of the line, at
    /// `ink_right`. The underline is in no node of the structure: it is drawn as an artifact
    /// and does not come between the words around it.
    fn link_drafts(
        &mut self,
        rich: &Rich,
        area: &LinkArea,
        ink_right: f32,
        baseline: f32,
    ) -> Vec<DraftId> {
        let Some(link) = &rich.links[area.seg] else {
            return Vec::new();
        };
        let item = Item::Link(LinkItem {
            rect: area.rect,
            url: link.url.clone(),
        });
        let mut drafts = vec![self.flow.draft(item, Layer::Front, rich.nodes[area.seg])];
        let right = area.rect.right().min(ink_right);
        if link.underlined && right > area.rect.x {
            let seg = &rich.segs[area.seg];
            let font = metrics(seg.font);
            let scale = seg.size / f32::from(font.units_per_em).max(1.0);
            let underline = Item::Rect(RectItem {
                rect: Rect::new(
                    area.rect.x,
                    baseline - font.underline_position * scale,
                    right - area.rect.x,
                    font.underline_thickness * scale,
                ),
                radius: 0.0,
                fill: Some(seg.color),
                stroke: None,
            });
            let artifact = self.flow.node(Role::Artifact, None);
            drafts.push(self.flow.draft(underline, Layer::Back, artifact));
        }
        drafts
    }

    /// Remembers the characters of `shaped` that no font prints, with the text they are in.
    /// Hints are left out: a hint that cannot be drawn is shown in English.
    fn note_unprintable(&mut self, rich: &Rich, shaped: &Shaped) {
        for &(seg, ch) in &shaped.unprintable {
            let target = match &rich.segs[seg].origin {
                Origin::Source { target, .. } => Some(target.clone()),
                Origin::Placeholder { .. } => continue,
                Origin::Plain => None,
            };
            let entry = (ch, target);
            if !self.unprintable.contains(&entry) {
                self.unprintable.push(entry);
            }
        }
    }

    /// The empty run of a line that a line break left blank, at byte `at` of the paragraph:
    /// it gives the line to the field the break is in, so the caret can sit there and the
    /// field's outline and block reach down to it.
    fn blank_line_run(
        &mut self,
        rich: &Rich,
        at: usize,
        origin: Point,
        ascent: f32,
        descent: f32,
    ) -> Option<DraftId> {
        let mut start = 0;
        let mut found = None;
        for (index, seg) in rich.segs.iter().enumerate() {
            let end = start + seg.text.len();
            if (start..=end).contains(&at) && matches!(seg.origin, Origin::Source { .. }) {
                found = Some((index, at - start));
                if at < end {
                    break;
                }
            }
            start = end;
        }
        let (index, local) = found?;
        let seg = &rich.segs[index];
        let item = Item::Text(TextRun {
            font: seg.font,
            size: seg.size,
            color: seg.color,
            origin,
            ascent,
            descent,
            text: String::new(),
            glyphs: Vec::new(),
            source: text_source(seg, &(local..local)),
        });
        Some(self.flow.draft(item, Layer::Front, rich.nodes[index]))
    }

    /// The empty run of the field being edited at `origin`, on a line with the given metrics.
    fn empty_run(
        &mut self,
        rich: &Rich,
        origin: Point,
        ascent: f32,
        descent: f32,
    ) -> Option<DraftId> {
        let index = self.placeholder_seg(rich)?;
        let seg = &rich.segs[index];
        let item = Item::Text(TextRun {
            font: seg.font,
            size: seg.size,
            color: seg.color,
            origin,
            ascent,
            descent,
            text: String::new(),
            glyphs: Vec::new(),
            source: text_source(seg, &(0..0)),
        });
        Some(self.flow.draft(item, Layer::Front, rich.nodes[index]))
    }

    /// Where the empty field being edited sits among the runs of a paragraph that has other
    /// text: the line and the distance from the line's start, right after the run before it (or
    /// before the run after it). The shaper makes no run for a segment without text, so the
    /// caret would have no place.
    fn missing_placeholder(&self, rich: &Rich, shaped: &Shaped) -> Option<(usize, f32)> {
        let index = self.placeholder_seg(rich)?;
        if !rich.segs[index].text.is_empty()
            || shaped
                .lines
                .iter()
                .flat_map(|line| &line.runs)
                .any(|run| run.seg == index)
        {
            return None;
        }
        let end_of = |run: &ShapedRun| {
            run.glyphs
                .iter()
                .map(|g| g.x + g.advance)
                .fold(run.x, f32::max)
        };
        let before = shaped
            .lines
            .iter()
            .enumerate()
            .flat_map(|(at, line)| line.runs.iter().map(move |run| (at, run)))
            .rfind(|(_, run)| run.seg < index)
            .map(|(at, run)| (at, end_of(run)));
        let after = shaped
            .lines
            .iter()
            .enumerate()
            .flat_map(|(at, line)| line.runs.iter().map(move |run| (at, run)))
            .find(|(_, run)| run.seg > index)
            .map(|(at, run)| (at, run.x));
        before.or(after)
    }

    /// One piece per line. Lines stay together as `stacking` says; otherwise a paragraph of four
    /// or more lines may split with at least two lines on each side.
    pub fn stack(
        &mut self,
        lines: Vec<LineDraft>,
        stacking: Stacking,
        group: Option<usize>,
    ) -> Range<usize> {
        let first = self.flow.pieces.len();
        let count = lines.len();
        for (index, line) in lines.into_iter().enumerate() {
            let last = index + 1 == count;
            let keep_next = if last {
                stacking.keep_next
            } else {
                stacking.keep_together || index == 0 || index + 2 == count
            };
            self.flow.pieces.push(Piece {
                gap: if index == 0 { stacking.gap } else { 0.0 },
                content_height: line.height,
                keep_next,
                group,
                drafts: line.drafts,
                ..Piece::default()
            });
        }
        first..self.flow.pieces.len()
    }

    /// A paragraph of one node: shaped, wrapped to `width` and stacked.
    pub fn paragraph(
        &mut self,
        rich: &Rich,
        x: f32,
        width: f32,
        stacking: Stacking,
    ) -> Range<usize> {
        if rich.is_empty() && !self.is_placeholder(rich) {
            return 0..0;
        }
        let lines = self.lines(rich, x, Some(width), Align::Left);
        self.stack(lines, stacking, None)
    }

    /// Items one after another on lines that break only between items; `separator` follows every
    /// item but the last, and stays at the end of a line when the next item goes to the next.
    /// The separator after item `i` is drawn into `separator_nodes[i]`, so that it sits between
    /// the two items in the structure.
    #[allow(clippy::too_many_arguments)]
    pub fn flow_units(
        &mut self,
        units: &[Rich],
        separator: &Rich,
        trimmed_separator: &Rich,
        separator_nodes: &[NodeIdx],
        x: f32,
        width: f32,
        align: Align,
    ) -> Vec<LineDraft> {
        if units.is_empty() {
            return Vec::new();
        }
        let mut combined = Rich::default();
        let mut unprintable = Vec::new();
        let mut shaped_lines: Vec<crate::shaper::ShapedLine> = Vec::new();
        let mut current: Option<crate::shaper::ShapedLine> = None;
        let widths: Vec<f32> = units
            .iter()
            .map(|unit| self.shaper.shape_own_direction(&unit.segs).width())
            .collect();
        let separator_width = self.shaper.shape_own_direction(&separator.segs).width();
        for (index, unit) in units.iter().enumerate() {
            let mut line = current.take().unwrap_or_else(empty_line);
            let offset = line.width;
            let mut into = Appended {
                combined: &mut combined,
                line: &mut line,
                unprintable: &mut unprintable,
            };
            into.append(unit, self.shaper, offset, None);
            if index + 1 == units.len() {
                shaped_lines.push(line);
                break;
            }
            let next_fits = line.width + separator_width + widths[index + 1] <= width;
            let sep = if next_fits {
                separator
            } else {
                trimmed_separator
            };
            let offset = line.width;
            let node = Some(separator_nodes[index]);
            let mut into = Appended {
                combined: &mut combined,
                line: &mut line,
                unprintable: &mut unprintable,
            };
            into.append(sep, self.shaper, offset, node);
            if next_fits {
                current = Some(line);
            } else {
                shaped_lines.push(line);
            }
        }
        // Lines have their own tops: stack them.
        let mut top = 0.0;
        for line in &mut shaped_lines {
            line.top = top;
            line.baseline += top;
            top += line.height;
        }
        let shaped = Shaped {
            lines: shaped_lines,
            unprintable,
        };
        self.emit(&combined, &shaped, x, Some(width), align)
    }

    /// Puts every line's drafts into one piece one below the other from `y`; returns the end y.
    pub fn put_lines(&mut self, piece: &mut Piece, lines: &[LineDraft], mut y: f32) -> f32 {
        for line in lines {
            for &id in &line.drafts {
                self.flow.shift(id, y);
                piece.drafts.push(id);
            }
            y += line.height;
        }
        y
    }

    /// A filled rectangle attached as an artifact under `parent`, placed in `piece`.
    pub fn artifact_rect(
        &mut self,
        piece: &mut Piece,
        parent: NodeIdx,
        rect: Rect,
        radius: f32,
        fill: Color,
    ) {
        if fill.is_transparent() || rect.width <= 0.0 || rect.height <= 0.0 {
            return;
        }
        let node = self.flow.node(Role::Artifact, Some(parent));
        let id = self.flow.draft(
            Item::Rect(RectItem {
                rect,
                radius,
                fill: Some(fill),
                stroke: None,
            }),
            Layer::Back,
            node,
        );
        piece.drafts.push(id);
    }
}

/// The part of a line one link covers.
struct LinkArea {
    /// The first segment it covers, which holds the link.
    seg: usize,
    /// The last run it covers.
    end_run: usize,
    rect: Rect,
}

/// Where the letters of a line end, from the paragraph's left edge: spaces at either end are
/// left out. A line with no letters ends at its width.
fn ink_right(rich: &Rich, line: &crate::shaper::ShapedLine) -> f32 {
    line.runs
        .iter()
        .flat_map(|run| {
            let text = &rich.segs[run.seg].text;
            run.glyphs.iter().filter(move |glyph| {
                text.get(glyph.cluster.clone())
                    .is_some_and(|cluster| !cluster.trim().is_empty())
            })
        })
        .map(|glyph| glyph.x + glyph.advance)
        .reduce(f32::max)
        .unwrap_or(line.width)
}

/// Covers run `run_index` of a line, at `rect`, with the link of its segment `seg`. A run right
/// after one of the same link joins its area: a bold word inside a link is part of the link.
fn cover_with_link(
    areas: &mut Vec<LinkArea>,
    rich: &Rich,
    run_index: usize,
    seg: usize,
    rect: Rect,
) {
    match areas.last_mut() {
        Some(last) if last.end_run + 1 == run_index && rich.links[last.seg] == rich.links[seg] => {
            last.rect.width = rect.right() - last.rect.x;
            last.end_run = run_index;
        }
        _ => areas.push(LinkArea {
            seg,
            end_run: run_index,
            rect,
        }),
    }
}

/// The weight of bold parts of a text.
const BOLD: u16 = 700;

/// How far a line may exceed its width before the fields on it count as overflowing, in points.
const OVERFLOW_TOLERANCE: f32 = 0.5;

fn empty_line() -> crate::shaper::ShapedLine {
    crate::shaper::ShapedLine {
        top: 0.0,
        height: 0.0,
        baseline: 0.0,
        width: 0.0,
        text: None,
        runs: Vec::new(),
    }
}

/// A line put together from separately shaped units, with the paragraph it belongs to.
struct Appended<'a> {
    combined: &'a mut Rich,
    line: &'a mut crate::shaper::ShapedLine,
    unprintable: &'a mut Vec<(usize, char)>,
}

impl Appended<'_> {
    /// Appends the single line of `unit` to the line at `offset`, adding its segments to the
    /// paragraph, under `node` when given and under the unit's own nodes otherwise.
    fn append(
        &mut self,
        unit: &Rich,
        text_engine: &mut Shaper,
        offset: f32,
        node: Option<NodeIdx>,
    ) {
        let base = self.combined.segs.len();
        // Each unit keeps its own direction: a contact is often a number or an address.
        let shaped = text_engine.shape_own_direction(&unit.segs);
        self.unprintable
            .extend(shaped.unprintable.iter().map(|&(seg, ch)| (base + seg, ch)));
        append(self.combined, self.line, unit, shaped, offset, node);
    }
}

/// Appends the single line of the shaped `unit` to `line` at `offset`, adding its segments to
/// `combined`, under `node` when given and under the unit's own nodes otherwise.
fn append(
    combined: &mut Rich,
    line: &mut crate::shaper::ShapedLine,
    unit: &Rich,
    shaped: Shaped,
    offset: f32,
    node: Option<NodeIdx>,
) {
    let base = combined.segs.len();
    for (index, seg) in unit.segs.iter().enumerate() {
        combined.segs.push(seg.clone());
        combined.nodes.push(node.unwrap_or(unit.nodes[index]));
        combined.links.push(unit.links[index].clone());
    }
    for (seg, offset_in_seg) in &unit.dots {
        combined.dots.push((base + seg, *offset_in_seg));
    }
    let Some(shaped_line) = shaped.lines.into_iter().next() else {
        return;
    };
    for mut run in shaped_line.runs {
        run.seg += base;
        run.x += offset;
        for glyph in &mut run.glyphs {
            glyph.x += offset;
        }
        line.runs.push(run);
    }
    // All items of one line share a baseline: the largest ascent wins.
    let ascent = shaped_line.baseline - shaped_line.top;
    let descent = shaped_line.height - ascent;
    let current_ascent = line.baseline;
    let current_descent = line.height - line.baseline;
    line.baseline = current_ascent.max(ascent);
    line.height = line.baseline + current_descent.max(descent);
    line.width = offset + shaped_line.width;
}

/// A decoration dot in place of a glyph the font lacks: centered on the stand-in's advance at
/// half the font's x-height, a third of it wide.
fn vector_dot(seg: &Seg, glyph_x: f32, advance: f32, baseline: f32) -> Item {
    let font = metrics(seg.font);
    let units = f32::from(font.units_per_em).max(1.0);
    let x_height = font.x_height.unwrap_or(units / 2.0) / units * seg.size;
    let diameter = x_height / 3.0;
    Item::Ellipse(EllipseItem {
        rect: Rect::new(
            glyph_x + (advance - diameter) / 2.0,
            baseline - x_height / 2.0 - diameter / 2.0,
            diameter,
            diameter,
        ),
        fill: Some(seg.color),
        stroke: None,
    })
}

/// The source of a run: the bytes of the segment's source text that `range` of the shown text
/// stands for. Case transforms that change byte lengths ("ß" becomes "SS") map the range
/// proportionally and snap it to character boundaries of the source; hit positions inside such a
/// run are approximate. Generated text has no stored source, its range is in the shown text.
fn text_source(seg: &Seg, range: &Range<usize>) -> Option<TextSource> {
    let (target, text, start, generated) = match &seg.origin {
        Origin::Source {
            target,
            text,
            start,
            generated,
        } => (target, text, *start, generated),
        Origin::Placeholder { target } => {
            return Some(TextSource {
                target: target.clone(),
                range: 0..0,
                generated: false,
                placeholder: true,
            });
        }
        Origin::Plain => return None,
    };
    let range = if *generated || text.len() == seg.text.len() || seg.text.is_empty() {
        to_u32(start + range.start)..to_u32(start + range.end)
    } else {
        let scale = |offset: usize| {
            let scaled = (offset * text.len() + seg.text.len() / 2) / seg.text.len();
            let mut at = scaled.min(text.len());
            while !text.is_char_boundary(at) {
                at -= 1;
            }
            to_u32(start + at)
        };
        scale(range.start)..scale(range.end)
    };
    Some(TextSource {
        target: target.clone(),
        range,
        generated: *generated,
        placeholder: false,
    })
}

fn to_u32(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

pub(crate) fn scene_color(color: rg_theme::Color) -> Color {
    Color {
        r: color.r,
        g: color.g,
        b: color.b,
        a: color.a,
    }
}

/// `text` in `case`.
pub(crate) fn apply_case(text: &str, case: TextCase) -> String {
    match case {
        TextCase::AsWritten => text.to_owned(),
        TextCase::Upper => text.to_uppercase(),
        TextCase::Lower => text.to_lowercase(),
    }
}

/// `text` as a page shows it: a tab, or another control character that is white space and no
/// line break, is a space, and any other control character and the byte order mark are left
/// out. Fonts have no glyphs for them, so shaped as written they would be the missing-glyph
/// box, and the PDF may not hold that box nor text that reads U+0000 or U+FEFF.
pub(crate) fn shown(text: String) -> String {
    let is_gap = |ch: char| ch.is_control() && ch.is_whitespace() && !matches!(ch, '\n' | '\r');
    let is_left_out = |ch: char| ch.is_control() && !ch.is_whitespace() || ch == '\u{FEFF}';
    if !text.chars().any(|ch| is_gap(ch) || is_left_out(ch)) {
        return text;
    }
    text.chars()
        .filter(|ch| !is_left_out(*ch))
        .map(|ch| if is_gap(ch) { ' ' } else { ch })
        .collect()
}

#[cfg(test)]
mod tests {
    use rg_fonts::{Family, find};
    use rg_scene::ValueKind;

    use super::*;

    fn arimo() -> FontId {
        find(rg_fonts::Face {
            family: Family::Arimo,
            weight: 400,
            italic: false,
        })
        .unwrap()
    }

    fn seg(shown: &str, source: &str, generated: bool) -> Seg {
        Seg {
            text: shown.to_owned(),
            font: arimo(),
            size: 10.0,
            color: Color::BLACK,
            letter_spacing: 0.0,
            line_height: LineHeight::Font,
            origin: Origin::Source {
                target: SourceTarget::Value {
                    node: rg_model::NodeId::header(),
                    value: ValueKind::Dates,
                },
                text: source.to_owned(),
                start: 0,
                generated,
            },
        }
    }

    #[test]
    fn a_case_transform_that_changes_byte_lengths_maps_the_source_range_proportionally() {
        // "straße" has 7 bytes and "STRASSE" has 7 bytes but 7 characters against 6.
        let seg = seg_of("STRASSE", "straße");
        let source = text_source(&seg, &(0..7)).unwrap();
        assert_eq!(source.range, 0..7);
        let half = text_source(&seg, &(0..4)).unwrap();
        // A range that ends inside "ß" is snapped back to a character boundary.
        assert!("straße".is_char_boundary(half.range.end as usize));
        assert_eq!(half.range.start, 0);
    }

    fn seg_of(shown: &str, source: &str) -> Seg {
        seg(shown, source, false)
    }

    #[test]
    fn a_tab_shows_as_a_space_and_other_control_characters_are_left_out() {
        assert_eq!(shown("Sales\tSep 2024".into()), "Sales Sep 2024");
        assert_eq!(shown("a\u{b}b\u{c}c\u{85}d".into()), "a b c d");
        assert_eq!(shown("\u{FEFF}Alex\0 Morgan\u{7f}".into()), "Alex Morgan");
        // Line breaks and the spaces fonts have stay as written.
        assert_eq!(
            shown("one\r\ntwo\u{a0}three".into()),
            "one\r\ntwo\u{a0}three"
        );
    }

    #[test]
    fn no_bundled_font_draws_the_missing_glyph_box_for_a_character_that_needs_no_glyph() {
        // Each between letters, so that a variation selector or a joiner has something to act on.
        let invisible: String = (0..=u32::from(char::MAX))
            .filter_map(char::from_u32)
            .filter(|ch| !rg_fonts::needs_glyph(*ch))
            .flat_map(|ch| [ch, 'a'])
            .collect();
        let mut shaper = Shaper::new();
        for font in rg_fonts::fonts() {
            let seg = Seg {
                font: font.id,
                ..seg(&shown(invisible.clone()), "", true)
            };
            let boxes: Vec<&str> = shaper
                .shape(std::slice::from_ref(&seg), None)
                .lines
                .iter()
                .flat_map(|line| &line.runs)
                .flat_map(|run| &run.glyphs)
                .filter(|glyph| glyph.id == 0)
                .map(|glyph| &seg.text[glyph.cluster.clone()])
                .collect();
            assert!(boxes.is_empty(), "{:?} {boxes:?}", font.id);
        }
    }

    #[test]
    fn generated_text_has_its_range_in_the_shown_text() {
        let seg = seg("Mar 2021", "ignored", true);
        let source = text_source(&seg, &(4..8)).unwrap();
        assert_eq!(source.range, 4..8);
        assert!(source.generated);
    }

    #[test]
    fn a_decoration_glyph_the_font_lacks_becomes_a_space_and_a_dot_to_draw() {
        let mut flow = Flow::default();
        let node = flow.node(Role::Artifact, None);
        let theme = rg_theme::builtin_by_id("standard").unwrap();
        let mut shaper = Shaper::new();
        let mut phones = HashMap::new();
        let builder = Builder::new(
            theme,
            Language::En,
            DateStyle::default(),
            595.0,
            &mut shaper,
            &mut phones,
            None,
        );
        let mut rich = Rich::default();
        // A private-use character no bundled font has, and one every font has.
        builder.decor(&mut rich, Face::Body, " \u{E000} ", '\u{E000}', node);
        builder.decor(&mut rich, Face::Body, " \u{00B7} ", '\u{00B7}', node);
        assert_eq!(rich.segs[0].text, "   ");
        assert_eq!(rich.dots, vec![(0, 1)]);
        assert_eq!(rich.segs[1].text, " \u{00B7} ");
    }
}
