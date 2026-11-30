import 'package:flutter/foundation.dart';
import 'package:flutter/painting.dart';

import '../model/page_blocks.dart';
import '../model/page_picker.dart';

/// A block being dragged by its grip.
@immutable
final class BlockDrag {
  /// Dragging [block]; the drop is in front of [before], or at the end of the list.
  const BlockDrag({
    required this.block,
    required this.before,
    this.indicator,
    this.indicatorPage = 0,
  });

  /// The block.
  final PageBlock block;

  /// The sibling the block is dropped in front of; `null` drops it at the end.
  final PageBlock? before;

  /// The drop indicator: a line in points.
  final Rect? indicator;

  /// The page of the indicator.
  final int indicatorPage;

  @override
  bool operator ==(Object other) =>
      other is BlockDrag &&
      other.block == block &&
      other.before == before &&
      other.indicator == indicator &&
      other.indicatorPage == indicatorPage;

  @override
  int get hashCode => Object.hash(block, before, indicator, indicatorPage);
}

/// What the on-page controls show.
@immutable
final class PageControlsState {
  /// The state of the controls.
  const PageControlsState({
    this.blocks = PageBlocks.empty,
    this.hovered,
    this.picker,
    this.drag,
    this.ownFields = const [],
  });

  /// The blocks on the pages.
  final PageBlocks blocks;

  /// The block under the pointer.
  final PageBlock? hovered;

  /// The picker that is open.
  final PagePicker? picker;

  /// The drag in progress.
  final BlockDrag? drag;

  /// The fields whose text the open version rewrote for itself.
  final List<String> ownFields;

  /// This state with parts replaced.
  PageControlsState copyWith({
    PageBlocks? blocks,
    PageBlock? hovered,
    bool clearHovered = false,
    PagePicker? picker,
    bool clearPicker = false,
    BlockDrag? drag,
    bool clearDrag = false,
    List<String>? ownFields,
  }) => PageControlsState(
    blocks: blocks ?? this.blocks,
    hovered: clearHovered ? null : hovered ?? this.hovered,
    picker: clearPicker ? null : picker ?? this.picker,
    drag: clearDrag ? null : drag ?? this.drag,
    ownFields: ownFields ?? this.ownFields,
  );

  @override
  bool operator ==(Object other) =>
      other is PageControlsState &&
      other.blocks == blocks &&
      other.hovered == hovered &&
      other.picker == picker &&
      other.drag == drag &&
      listEquals(other.ownFields, ownFields);

  @override
  int get hashCode =>
      Object.hash(blocks, hovered, picker, drag, Object.hashAll(ownFields));
}
