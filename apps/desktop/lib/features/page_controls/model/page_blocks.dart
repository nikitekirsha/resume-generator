import 'package:flutter/foundation.dart';
import 'package:flutter/painting.dart';
import 'package:resume_generator/src/bridge/api/on_page.dart';

/// What a block of the page is.
enum PageBlockKind {
  /// The contact line.
  contacts,

  /// A section with its title.
  section,

  /// An entry of a section of entries.
  entry,

  /// A bullet of an entry.
  bullet,
}

/// A section, an entry, a bullet or the contact line on one page, across the text column; the
/// rectangle is in points from the page's top-left corner.
@immutable
final class PageBlock {
  /// Creates a block.
  const PageBlock({
    required this.node,
    required this.kind,
    required this.section,
    required this.page,
    required this.rect,
    this.body,
  });

  /// The node: `contacts`, a section, an entry or a bullet.
  final String node;

  /// What it is.
  final PageBlockKind kind;

  /// The section it belongs to.
  final String section;

  /// What a section holds; `null` for other blocks.
  final BodyKindView? body;

  /// Zero-based page index.
  final int page;

  /// The block in points.
  final Rect rect;

  /// Whether the block is a section of entries.
  bool get isEntrySection =>
      kind == PageBlockKind.section && body == BodyKindView.entries;

  @override
  bool operator ==(Object other) =>
      other is PageBlock &&
      other.node == node &&
      other.kind == kind &&
      other.page == page &&
      other.rect == rect;

  @override
  int get hashCode => Object.hash(node, kind, page, rect);
}

/// The blocks of the pages, outer ones before the ones inside them.
@immutable
final class PageBlocks {
  /// Blocks with the text column `columns` of each page (left and right, in points).
  const PageBlocks(this.blocks, this.columns);

  /// Reads what the core reports.
  factory PageBlocks.of(PageBlocksView view) => PageBlocks(
    [
      for (final block in view.blocks)
        PageBlock(
          node: block.node,
          kind: switch (block.kind) {
            BlockKindView.contacts => PageBlockKind.contacts,
            BlockKindView.section => PageBlockKind.section,
            BlockKindView.entry => PageBlockKind.entry,
            BlockKindView.bullet => PageBlockKind.bullet,
          },
          section: block.section,
          body: block.body,
          page: block.page,
          rect: Rect.fromLTWH(
            block.rect.x,
            block.rect.y,
            block.rect.width,
            block.rect.height,
          ),
        ),
    ],
    [for (final column in view.columns) (column.left, column.right)],
  );

  /// No blocks.
  static const PageBlocks empty = PageBlocks([], []);

  /// The blocks, outer before inner.
  final List<PageBlock> blocks;

  /// The left and right edge of the text column of each page.
  final List<(double, double)> columns;

  /// How far left of the column the pointer still counts as over a block: the room of the
  /// block handle.
  static const double handleReach = 48;

  /// The innermost block under [point] of [page]; the handle's room left of the column counts.
  PageBlock? at(int page, Offset point) {
    PageBlock? found;
    for (final block in blocks) {
      if (block.page != page) continue;
      final rect = block.rect;
      final inside =
          point.dx >= rect.left - handleReach &&
          point.dx <= rect.right &&
          point.dy >= rect.top &&
          point.dy <= rect.bottom;
      if (inside && (found == null || _depth(block) >= _depth(found))) {
        found = block;
      }
    }
    return found;
  }

  /// The block of [node], on its first page.
  PageBlock? of(String node) =>
      blocks.where((block) => block.node == node).firstOrNull;

  /// The blocks of [node] on every page.
  List<PageBlock> allOf(String node) => [
    for (final block in blocks)
      if (block.node == node) block,
  ];

  /// The entry that holds [bullet], or `null`.
  PageBlock? entryOf(PageBlock bullet) => blocks
      .where(
        (block) =>
            block.kind == PageBlockKind.entry &&
            block.page == bullet.page &&
            block.section == bullet.section &&
            block.rect.contains(bullet.rect.center),
      )
      .firstOrNull;

  /// The block the toolbar acts on when [block] is hovered: the entry of a bullet, the block
  /// itself otherwise. The contact line has none.
  PageBlock? targetOf(PageBlock block) => switch (block.kind) {
    PageBlockKind.bullet => entryOf(block) ?? of(block.section),
    PageBlockKind.contacts => null,
    _ => block,
  };

  /// The blocks that sit in the same list as [block]: the sections of the page, the entries
  /// of its section, the bullets of its entry; one per node, in reading order.
  List<PageBlock> siblings(PageBlock block) {
    final seen = <String>{};
    final entry = block.kind == PageBlockKind.bullet ? entryOf(block) : null;
    return [
      for (final other in blocks)
        if (other.kind == block.kind &&
            (block.kind == PageBlockKind.section ||
                other.section == block.section) &&
            (entry == null || entryOf(other)?.node == entry.node) &&
            seen.add(other.node))
          other,
    ];
  }

  int _depth(PageBlock block) => switch (block.kind) {
    PageBlockKind.section => 0,
    PageBlockKind.contacts => 1,
    PageBlockKind.entry => 1,
    PageBlockKind.bullet => 2,
  };
}
