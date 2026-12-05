import 'dart:math' as math;

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import '../tokens/spacing.dart';

/// Builds the content of a context menu, usually an `RgMenu`; call [close] to dismiss it, for
/// example before running the chosen action.
typedef RgContextMenuBuilder = Widget Function(
  BuildContext context,
  VoidCallback close,
);

/// An open context menu.
class RgContextMenuHandle {
  RgContextMenuHandle._(this._entry, this._onRemoved);

  final OverlayEntry _entry;
  final void Function(RgContextMenuHandle handle) _onRemoved;
  bool _isOpen = true;

  /// Whether the menu is still on screen.
  bool get isOpen => _isOpen;

  /// Dismisses the menu; does nothing when it is already closed.
  void close() {
    if (!_isOpen) return;
    _isOpen = false;
    _entry.remove();
    _entry.dispose();
    _onRemoved(this);
  }
}

/// The menu each window's overlay shows now, so that opening a menu closes the previous one.
final Expando<RgContextMenuHandle> _openMenus = Expando('open context menu');

/// Shows the menu built by [builder] with its top left corner at [position] (global
/// coordinates, usually the pointer), as the system's context menus do.
///
/// The menu flips to the other side of [position] when it does not fit and is clamped to stay
/// [edgeMargin] inside the window. Only one context menu is open in a window: opening one closes
/// the previous. A press outside the menu or Escape closes it, and keyboard focus returns to
/// where it was. Returns the handle that closes the menu in code.
RgContextMenuHandle showRgContextMenu(
  BuildContext context, {
  required Offset position,
  required RgContextMenuBuilder builder,
  double edgeMargin = RgSpacing.x2,
}) {
  final overlay = Overlay.of(context, rootOverlay: true);
  _openMenus[overlay]?.close();
  final overlayBox = overlay.context.findRenderObject();
  final local = overlayBox is RenderBox && overlayBox.attached
      ? overlayBox.globalToLocal(position)
      : position;
  final previousFocus = FocusManager.instance.primaryFocus;
  late final RgContextMenuHandle handle;
  late final OverlayEntry entry;
  entry = OverlayEntry(
    builder: (_) => _ContextMenuLayer(
      position: local,
      edgeMargin: edgeMargin,
      onDismiss: () => handle.close(),
      builder: (context) => builder(context, handle.close),
    ),
  );
  handle = RgContextMenuHandle._(entry, (closed) {
    if (_openMenus[overlay] == closed) _openMenus[overlay] = null;
    if (previousFocus != null &&
        previousFocus.canRequestFocus &&
        previousFocus.context != null) {
      previousFocus.requestFocus();
    }
  });
  _openMenus[overlay] = handle;
  overlay.insert(entry);
  return handle;
}

/// Makes [child] show a context menu where the user right-clicks it.
///
/// [onOpen] runs just before the menu opens, for example to select what the menu is about. The
/// menu is closed with the region.
class RgContextMenuRegion extends StatefulWidget {
  /// Shows the menu built by [menuBuilder] on a right click on [child].
  const RgContextMenuRegion({
    required this.child,
    required this.menuBuilder,
    this.onOpen,
    super.key,
  });

  /// The widget the menu belongs to.
  final Widget child;

  /// Builds the menu; see [showRgContextMenu].
  final RgContextMenuBuilder menuBuilder;

  /// Called when a right click opens the menu.
  final VoidCallback? onOpen;

  @override
  State<RgContextMenuRegion> createState() => _RgContextMenuRegionState();
}

class _RgContextMenuRegionState extends State<RgContextMenuRegion> {
  RgContextMenuHandle? _menu;

  void _open(TapDownDetails details) {
    widget.onOpen?.call();
    _menu = showRgContextMenu(
      context,
      position: details.globalPosition,
      builder: widget.menuBuilder,
    );
  }

  @override
  void dispose() {
    _menu?.close();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return GestureDetector(
      behavior: HitTestBehavior.translucent,
      excludeFromSemantics: true,
      onSecondaryTapDown: _open,
      child: widget.child,
    );
  }
}

class _ContextMenuLayer extends StatefulWidget {
  const _ContextMenuLayer({
    required this.position,
    required this.edgeMargin,
    required this.onDismiss,
    required this.builder,
  });

  final Offset position;
  final double edgeMargin;
  final VoidCallback onDismiss;
  final WidgetBuilder builder;

  @override
  State<_ContextMenuLayer> createState() => _ContextMenuLayerState();
}

class _ContextMenuLayerState extends State<_ContextMenuLayer> {
  @override
  void initState() {
    super.initState();
    HardwareKeyboard.instance.addHandler(_handleKey);
  }

  @override
  void dispose() {
    HardwareKeyboard.instance.removeHandler(_handleKey);
    super.dispose();
  }

  bool _handleKey(KeyEvent event) {
    if (event is KeyDownEvent &&
        event.logicalKey == LogicalKeyboardKey.escape) {
      widget.onDismiss();
      return true;
    }
    return false;
  }

  @override
  Widget build(BuildContext context) {
    return Stack(
      children: [
        // A press anywhere else closes the menu and still reaches what is under it, so a right
        // click on another card opens that card's menu at once.
        Positioned.fill(
          child: Listener(
            behavior: HitTestBehavior.translucent,
            onPointerDown: (_) => widget.onDismiss(),
          ),
        ),
        Positioned.fill(
          child: CustomSingleChildLayout(
            delegate: _ContextMenuLayout(
              position: widget.position,
              margin: widget.edgeMargin,
            ),
            child: Semantics(
              container: true,
              explicitChildNodes: true,
              child: Builder(builder: widget.builder),
            ),
          ),
        ),
      ],
    );
  }
}

/// Places the menu's top left corner at the pointer, flipping it to the left and above the
/// pointer when it would leave the window, and clamps it inside the window.
class _ContextMenuLayout extends SingleChildLayoutDelegate {
  const _ContextMenuLayout({required this.position, required this.margin});

  final Offset position;
  final double margin;

  @override
  BoxConstraints getConstraintsForChild(BoxConstraints constraints) =>
      BoxConstraints(
        maxWidth: math.max(0.0, constraints.maxWidth - 2 * margin),
        maxHeight: math.max(0.0, constraints.maxHeight - 2 * margin),
      );

  @override
  Offset getPositionForChild(Size size, Size childSize) => Offset(
    _place(position.dx, childSize.width, size.width),
    _place(position.dy, childSize.height, size.height),
  );

  double _place(double at, double extent, double available) {
    final fitsAfter = at + extent <= available - margin;
    final start = fitsAfter ? at : at - extent;
    return start.clamp(margin, math.max(margin, available - extent - margin));
  }

  @override
  bool shouldRelayout(_ContextMenuLayout oldDelegate) =>
      oldDelegate.position != position || oldDelegate.margin != margin;
}
