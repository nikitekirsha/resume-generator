import 'package:flutter/widgets.dart';

import '../tokens/colors.g.dart';

/// Makes one row of a vertical list draggable to another place in the same list.
///
/// Every row of the list is wrapped in an [RgReorderable] with the same [group]. While a row is
/// dragged, the row under the pointer draws a 2 px accent line on the edge nearest to the
/// pointer, in the gap between rows; dropping asks [onReorder] to move the dragged value in front
/// of [value] (upper half) or in front of [next] (lower half), or to the end when [next] is
/// null. Rows of another group do not accept the drop, and a row dropped next to itself is not
/// reported.
class RgReorderable<T extends Object> extends StatefulWidget {
  /// Wraps [child], the row of [value], whose follower in the list is [next].
  const RgReorderable({
    required this.group,
    required this.value,
    required this.next,
    required this.onReorder,
    required this.feedback,
    required this.child,
    super.key,
  });

  /// Thickness of the drop indicator line.
  static const double indicatorThickness = 2;

  /// Opacity of the row left behind while it is dragged.
  static const double draggedOpacity = 0.4;

  /// Opacity of the copy of the row that follows the pointer.
  static const double feedbackOpacity = 0.85;

  /// Names the list; rows only accept drops from rows of the same group.
  final Object group;

  /// Identifies this row to [onReorder].
  final T value;

  /// The row that follows this one in the list, or null for the last row.
  final T? next;

  /// Called on a drop: move [dragged] in front of [before], or to the end when null.
  final void Function(T dragged, T? before) onReorder;

  /// The copy of the row shown under the pointer while it is dragged; it is given the width of
  /// the row.
  final Widget feedback;

  /// The row.
  final Widget child;

  @override
  State<RgReorderable<T>> createState() => _RgReorderableState<T>();
}

class _Dragged<T extends Object> {
  const _Dragged(this.group, this.value);

  final Object group;
  final T value;
}

enum _Edge { top, bottom }

class _RgReorderableState<T extends Object> extends State<RgReorderable<T>> {
  _Edge? _edge;

  bool _accepts(DragTargetDetails<_Dragged<T>> details) =>
      details.data.group == widget.group && details.data.value != widget.value;

  void _track(DragTargetDetails<_Dragged<T>> details) {
    final box = context.findRenderObject();
    if (box is! RenderBox || !box.attached) return;
    final local = box.globalToLocal(details.offset);
    final edge = local.dy < box.size.height / 2 ? _Edge.top : _Edge.bottom;
    if (edge != _edge) setState(() => _edge = edge);
  }

  void _drop(DragTargetDetails<_Dragged<T>> details) {
    final before = _edge == _Edge.top ? widget.value : widget.next;
    setState(() => _edge = null);
    if (before != details.data.value) {
      widget.onReorder(details.data.value, before);
    }
  }

  @override
  Widget build(BuildContext context) {
    return LayoutBuilder(
      builder: (context, constraints) {
        final dragged = _Dragged<T>(widget.group, widget.value);
        return DragTarget<_Dragged<T>>(
          onWillAcceptWithDetails: _accepts,
          onMove: _track,
          onLeave: (_) => setState(() => _edge = null),
          onAcceptWithDetails: _drop,
          builder: (context, candidates, rejected) => Stack(
            clipBehavior: Clip.none,
            children: [
              Draggable<_Dragged<T>>(
                data: dragged,
                dragAnchorStrategy: pointerDragAnchorStrategy,
                feedback: Opacity(
                  opacity: RgReorderable.feedbackOpacity,
                  child: SizedBox(
                    width: constraints.maxWidth,
                    child: widget.feedback,
                  ),
                ),
                childWhenDragging: Opacity(
                  opacity: RgReorderable.draggedOpacity,
                  child: widget.child,
                ),
                child: widget.child,
              ),
              if (_edge != null && candidates.isNotEmpty)
                Positioned(
                  left: 0,
                  right: 0,
                  top: _edge == _Edge.top
                      ? -RgReorderable.indicatorThickness
                      : null,
                  bottom: _edge == _Edge.bottom
                      ? -RgReorderable.indicatorThickness
                      : null,
                  height: RgReorderable.indicatorThickness,
                  child: const IgnorePointer(
                    child: ColoredBox(color: RgColors.accentDefault),
                  ),
                ),
            ],
          ),
        );
      },
    );
  }
}
