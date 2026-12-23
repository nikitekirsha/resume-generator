//! The vertical flow of a resume: pieces stacked on pages, and the scene built from them.
//!
//! Blocks are built as a list of [`Piece`]s (a line of text, a heading, the header) in reading
//! order, each with the distance above it and rules for staying with its neighbours. Pagination
//! places them on pages; assembly turns the placed pieces, the decorations that span pieces
//! (cards, timeline lines) and the structure drafts into an `rg_scene::Document`.

use rg_scene::{
    Color, Document, EllipseItem, Item, ItemRef, LineItem, Page, Rect, RectItem, Role, Size,
    Stroke, StructChild, StructNode,
};

/// Index of a node of the structure arena.
pub(crate) type NodeIdx = usize;
/// Index of a draft.
pub(crate) type DraftId = usize;

/// Paint order: backgrounds first, content (text, links) over them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Layer {
    Back,
    Front,
}

/// An item before it has a page. Its y is relative to the top of its piece.
#[derive(Debug, Clone)]
pub(crate) struct Draft {
    pub item: Item,
    pub layer: Layer,
}

/// A child of a node under construction, in reading order.
#[derive(Debug, Clone, Copy)]
pub(crate) enum SChild {
    Draft(DraftId),
    Node(NodeIdx),
}

/// A node of the structure tree under construction. Children are added in the order they are
/// read, so the order of building is the reading order.
#[derive(Debug, Clone)]
pub(crate) struct SNode {
    pub role: Role,
    /// A bookkeeping node that is not part of the structure: its children take its place in the
    /// parent. It lets text that a node shows directly be interleaved with the node's children.
    pub inline: bool,
    pub children: Vec<SChild>,
}

/// A decoration drawn behind a run of pieces and cut at page breaks.
#[derive(Debug, Clone)]
pub(crate) enum GroupKind {
    /// A rounded card.
    Card {
        x: f32,
        width: f32,
        fill: Color,
        radius: f32,
    },
    /// A vertical line with a dot at the top of the first fragment.
    Timeline { x: f32, line: Stroke, dot: Dot },
}

/// The dot of a timeline entry, centered on the line.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Dot {
    pub diameter: f32,
    pub top: f32,
    pub ring: f32,
    pub color: Color,
    pub paper: Color,
    pub filled: bool,
}

/// A group of consecutive pieces with a shared decoration.
#[derive(Debug, Clone)]
pub(crate) struct Group {
    pub kind: GroupKind,
    /// Node the decoration is attached to (as an artifact).
    pub node: NodeIdx,
}

/// One unbreakable vertical slice: a line of text, a heading, the header.
#[derive(Debug, Clone, Default)]
pub(crate) struct Piece {
    /// Space above, dropped at the top of a page.
    pub gap: f32,
    /// Height of the content.
    pub content_height: f32,
    /// Extra space inside the piece above and below its content (card padding).
    pub inset_top: f32,
    pub inset_bottom: f32,
    /// The piece stays on the same page as the next one.
    pub keep_next: bool,
    /// The decoration group the piece belongs to.
    pub group: Option<usize>,
    /// Drafts of the piece, in creation order.
    pub drafts: Vec<DraftId>,
}

impl Piece {
    fn height(&self) -> f32 {
        self.inset_top + self.content_height + self.inset_bottom
    }
}

/// Everything built before pagination.
#[derive(Debug, Default)]
pub(crate) struct Flow {
    pub drafts: Vec<Draft>,
    pub nodes: Vec<SNode>,
    pub pieces: Vec<Piece>,
    pub groups: Vec<Group>,
}

impl Flow {
    /// A node with `role`, appended as the last child of `parent` (the root has none).
    pub fn node(&mut self, role: Role, parent: Option<NodeIdx>) -> NodeIdx {
        self.push_node(role, false, parent)
    }

    /// A place in `parent` for items that the parent shows directly, between its child nodes.
    /// The items attached to it appear in the parent's children where the group was created.
    pub fn group(&mut self, parent: NodeIdx) -> NodeIdx {
        self.push_node(self.nodes[parent].role, true, Some(parent))
    }

    fn push_node(&mut self, role: Role, inline: bool, parent: Option<NodeIdx>) -> NodeIdx {
        let index = self.nodes.len();
        self.nodes.push(SNode {
            role,
            inline,
            children: Vec::new(),
        });
        if let Some(parent) = parent {
            self.nodes[parent].children.push(SChild::Node(index));
        }
        index
    }

    /// A draft attached to `node`; its position is relative to the piece it is put in.
    pub fn draft(&mut self, item: Item, layer: Layer, node: NodeIdx) -> DraftId {
        let id = self.drafts.len();
        self.drafts.push(Draft { item, layer });
        self.nodes[node].children.push(SChild::Draft(id));
        id
    }

    /// Moves a draft down by `dy`.
    pub fn shift(&mut self, id: DraftId, dy: f32) {
        translate(&mut self.drafts[id].item, 0.0, dy);
    }
}

pub(crate) fn translate(item: &mut Item, dx: f32, dy: f32) {
    match item {
        Item::Text(run) => {
            run.origin.x += dx;
            run.origin.y += dy;
            for glyph in &mut run.glyphs {
                glyph.x += dx;
            }
        }
        Item::Rect(rect) => {
            rect.rect.x += dx;
            rect.rect.y += dy;
        }
        Item::Line(line) => {
            line.from.x += dx;
            line.from.y += dy;
            line.to.x += dx;
            line.to.y += dy;
        }
        Item::Ellipse(ellipse) => {
            ellipse.rect.x += dx;
            ellipse.rect.y += dy;
        }
        Item::Link(link) => {
            link.rect.x += dx;
            link.rect.y += dy;
        }
        Item::Image(image) => {
            image.rect.x += dx;
            image.rect.y += dy;
        }
    }
}

/// Where a piece sits.
#[derive(Debug, Clone, Copy)]
struct Placement {
    page: usize,
    top: f32,
}

/// The vertical room of a page.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Frame {
    pub size: Size,
    pub top: f32,
    pub bottom: f32,
    pub paper: Color,
}

/// Slack for float rounding when deciding whether a piece fits.
const EPSILON: f32 = 0.01;

/// Places pieces on pages in order. A piece that does not fit starts the next page together with
/// the pieces before it that must stay with it; a chain that fills a whole page is broken at the
/// overflowing piece.
fn paginate(pieces: &[Piece], frame: &Frame) -> Vec<Placement> {
    let limit = frame.size.height - frame.bottom;
    let mut placements = vec![Placement { page: 0, top: 0.0 }; pieces.len()];
    let (mut page, mut page_first, mut y) = (0, 0, frame.top);
    let mut index = 0;
    while index < pieces.len() {
        let piece = &pieces[index];
        let gap = if index == page_first { 0.0 } else { piece.gap };
        if index == page_first || y + gap + piece.height() <= limit + EPSILON {
            placements[index] = Placement { page, top: y + gap };
            y += gap + piece.height();
            index += 1;
            continue;
        }
        let mut start = index;
        while start > page_first && pieces[start - 1].keep_next {
            start -= 1;
        }
        if start == page_first {
            start = index;
        }
        page += 1;
        page_first = start;
        y = frame.top;
        index = start;
    }
    placements
}

/// Builds the document: pagination, group decorations, paint order, structure tree.
pub(crate) fn assemble(
    mut flow: Flow,
    frame: &Frame,
    lang: &str,
    title: String,
    author: String,
) -> Document {
    let placements = paginate(&flow.pieces, frame);
    let page_count = placements.last().map_or(1, |p| p.page + 1);
    let mut per_page: Vec<Vec<DraftId>> = vec![Vec::new(); page_count];

    for (index, piece) in flow.pieces.iter().enumerate() {
        let place = placements[index];
        for &id in &piece.drafts {
            translate(&mut flow.drafts[id].item, 0.0, place.top + piece.inset_top);
            per_page[place.page].push(id);
        }
    }
    decorate_groups(&mut flow, &placements, &mut per_page);
    let paper = paper_artifacts(&mut flow, frame, page_count, &mut per_page);

    // Paint order per page: backgrounds, then content; creation order inside each.
    let mut refs = vec![None; flow.drafts.len()];
    let mut pages = Vec::with_capacity(page_count);
    for (page_index, ids) in per_page.iter().enumerate() {
        let mut items = Vec::with_capacity(ids.len());
        for layer in [Layer::Back, Layer::Front] {
            for &id in ids.iter().filter(|&&id| flow.drafts[id].layer == layer) {
                refs[id] = Some(ItemRef {
                    page: u32::try_from(page_index).unwrap_or(u32::MAX),
                    item: u32::try_from(items.len()).unwrap_or(u32::MAX),
                });
                items.push(flow.drafts[id].item.clone());
            }
        }
        pages.push(Page {
            size: frame.size,
            items,
        });
    }

    let mut structure = build_structure(&flow, &refs, 0);
    if let Some(paper) = paper {
        structure
            .children
            .insert(0, StructChild::Node(build_structure(&flow, &refs, paper)));
    }
    Document {
        pages,
        structure,
        lang: lang.to_owned(),
        title,
        author,
    }
}

/// One part of a group on a page.
#[derive(Debug, Clone, Copy)]
struct Fragment {
    page: usize,
    top: f32,
    bottom: f32,
    /// Whether it is the group's first part, which carries the dot of a timeline.
    first: bool,
    /// Where the timeline's line starts: at the end of the entry above on the same page, so
    /// the line runs on through the gap between entries; the fragment's top otherwise.
    line_top: f32,
}

/// Cards and timeline lines: one fragment per page the group touches.
fn decorate_groups(flow: &mut Flow, placements: &[Placement], per_page: &mut [Vec<DraftId>]) {
    let on_timeline = |flow: &Flow, piece: &Piece| {
        piece
            .group
            .is_some_and(|group| matches!(flow.groups[group].kind, GroupKind::Timeline { .. }))
    };
    for group_index in 0..flow.groups.len() {
        let mut fragments: Vec<Fragment> = Vec::new();
        for (index, piece) in flow.pieces.iter().enumerate() {
            if piece.group != Some(group_index) {
                continue;
            }
            let top = placements[index].top;
            let bottom = top + piece.height();
            let page = placements[index].page;
            match fragments.last_mut() {
                Some(fragment) if fragment.page == page => fragment.bottom = bottom,
                _ => {
                    let first = fragments.is_empty();
                    // The piece above belongs to the entry before this one when it is on a
                    // timeline too: a heading stands between the entries of two sections.
                    let above = index
                        .checked_sub(1)
                        .filter(|above| first && placements[*above].page == page)
                        .map(|above| (&flow.pieces[above], placements[above].top))
                        .filter(|(piece, _)| on_timeline(flow, piece));
                    let line_top =
                        above.map_or(top, |(piece, above_top)| above_top + piece.height());
                    fragments.push(Fragment {
                        page,
                        top,
                        bottom,
                        first,
                        line_top,
                    });
                }
            }
        }
        let group = flow.groups[group_index].clone();
        for fragment in fragments {
            let page = fragment.page;
            for (item, layer) in group_items(&group.kind, &fragment) {
                let node = flow.node(Role::Artifact, Some(group.node));
                let id = flow.draft(item, layer, node);
                per_page[page].push(id);
            }
        }
    }
}

fn group_items(kind: &GroupKind, fragment: &Fragment) -> Vec<(Item, Layer)> {
    let Fragment {
        top,
        bottom,
        first,
        line_top,
        ..
    } = *fragment;
    match kind {
        GroupKind::Card {
            x,
            width,
            fill,
            radius,
        } => vec![(
            Item::Rect(RectItem {
                rect: Rect::new(*x, top, *width, bottom - top),
                radius: *radius,
                fill: Some(*fill),
                stroke: None,
            }),
            Layer::Back,
        )],
        GroupKind::Timeline { x, line, dot } => {
            // The dots start at the column's edge, where the headings start, and the line
            // runs through their middle: a dot centered on the edge would hang out of the
            // column.
            let center = x + dot.diameter.max(line.width) / 2.0;
            // The line is one from the first dot to the end of the last entry: it starts in
            // the middle of the first entry's dot and at the end of the entry above for the
            // others, and the dots lie on it.
            let starts_the_line = first && dot.filled && (line_top - top).abs() < f32::EPSILON;
            let from = if starts_the_line {
                top + dot.top + dot.diameter / 2.0
            } else {
                line_top
            };
            let mut items = vec![(
                Item::Line(LineItem {
                    from: rg_scene::Point::new(center, from),
                    to: rg_scene::Point::new(center, bottom),
                    stroke: *line,
                }),
                Layer::Back,
            )];
            if first {
                let rect = Rect::new(
                    center - dot.diameter / 2.0,
                    top + dot.top,
                    dot.diameter,
                    dot.diameter,
                );
                let item = if dot.filled {
                    EllipseItem {
                        rect,
                        fill: Some(dot.color),
                        stroke: None,
                    }
                } else {
                    // The ring is drawn centered on the edge: inset the box by half of it so the
                    // dot keeps its outer diameter.
                    let inset = dot.ring / 2.0;
                    EllipseItem {
                        rect: Rect::new(
                            rect.x + inset,
                            rect.y + inset,
                            rect.width - dot.ring,
                            rect.height - dot.ring,
                        ),
                        fill: Some(dot.paper),
                        stroke: Some(Stroke::solid(dot.ring, dot.color)),
                    }
                };
                items.push((Item::Ellipse(item), Layer::Back));
            }
            items
        }
    }
}

/// A page-sized rectangle in the paper color on every page, unless the paper is white.
fn paper_artifacts(
    flow: &mut Flow,
    frame: &Frame,
    page_count: usize,
    per_page: &mut [Vec<DraftId>],
) -> Option<NodeIdx> {
    if frame.paper == Color::WHITE {
        return None;
    }
    let node = flow.node(Role::Artifact, None);
    for ids in per_page.iter_mut().take(page_count) {
        let id = flow.draft(
            Item::Rect(RectItem {
                rect: Rect::new(0.0, 0.0, frame.size.width, frame.size.height),
                radius: 0.0,
                fill: Some(frame.paper),
                stroke: None,
            }),
            Layer::Back,
            node,
        );
        ids.insert(0, id);
    }
    Some(node)
}

fn build_structure(flow: &Flow, refs: &[Option<ItemRef>], index: NodeIdx) -> StructNode {
    let mut children = Vec::new();
    collect_children(flow, refs, index, &mut children);
    StructNode {
        role: flow.nodes[index].role,
        children,
    }
}

/// The children of a node in reading order; an inline group is replaced by its own children and
/// a node with nothing in it is dropped.
fn collect_children(
    flow: &Flow,
    refs: &[Option<ItemRef>],
    index: NodeIdx,
    out: &mut Vec<StructChild>,
) {
    for child in &flow.nodes[index].children {
        match *child {
            SChild::Draft(id) => out.extend(refs[id].map(StructChild::Item)),
            SChild::Node(node) if flow.nodes[node].inline => {
                collect_children(flow, refs, node, out);
            }
            SChild::Node(node) => {
                let built = build_structure(flow, refs, node);
                if !built.children.is_empty() {
                    out.push(StructChild::Node(built));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(gap: f32, height: f32, keep_next: bool) -> Piece {
        Piece {
            gap,
            content_height: height,
            keep_next,
            ..Piece::default()
        }
    }

    fn frame() -> Frame {
        Frame {
            size: Size::new(100.0, 100.0),
            top: 10.0,
            bottom: 10.0,
            paper: Color::WHITE,
        }
    }

    fn pages_of(pieces: &[Piece]) -> Vec<usize> {
        paginate(pieces, &frame()).iter().map(|p| p.page).collect()
    }

    #[test]
    fn pieces_stack_with_their_gaps_and_the_gap_is_dropped_at_a_page_top() {
        let pieces = [
            piece(5.0, 30.0, false),
            piece(5.0, 30.0, false),
            piece(5.0, 30.0, false),
        ];
        let placed = paginate(&pieces, &frame());
        assert_eq!(placed[0].top, 10.0);
        assert_eq!(placed[1].top, 45.0);
        // 10 + 30 + 5 + 30 + 5 + 30 = 110 > 90: the third piece starts page 2 without its gap.
        assert_eq!((placed[2].page, placed[2].top), (1, 10.0));
    }

    #[test]
    fn a_piece_kept_with_the_next_moves_to_the_next_page_with_it() {
        let pieces = [
            piece(0.0, 40.0, false),
            piece(0.0, 20.0, true),
            piece(0.0, 30.0, false),
        ];
        assert_eq!(pages_of(&pieces), [0, 1, 1]);
    }

    #[test]
    fn a_chain_that_fills_a_page_is_broken_where_it_overflows() {
        let pieces = [
            piece(0.0, 50.0, true),
            piece(0.0, 50.0, true),
            piece(0.0, 50.0, false),
        ];
        assert_eq!(pages_of(&pieces), [0, 1, 2]);
    }

    #[test]
    fn a_piece_taller_than_a_page_is_placed_alone_on_its_page() {
        let pieces = [
            piece(0.0, 10.0, false),
            piece(0.0, 200.0, false),
            piece(0.0, 10.0, false),
        ];
        assert_eq!(pages_of(&pieces), [0, 1, 2]);
    }
}
