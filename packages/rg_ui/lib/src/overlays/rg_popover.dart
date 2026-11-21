import 'dart:math' as math;

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import '../tokens/colors.g.dart';
import '../tokens/radii.dart';
import '../tokens/shadows.dart';
import '../tokens/spacing.dart';
import 'rg_popover_controller.dart';

/// A panel anchored to a widget.
///
/// [child] is the anchor. While [controller] is open, the panel built by
/// [builder] floats in the nearest [Overlay] below the anchor, [gap] away,
/// left-aligned with it. It flips above the anchor when it does not fit below
/// and is clamped horizontally to stay [edgeMargin] inside the window.
///
/// A click outside the panel or Escape closes it: the popover hides itself,
/// returns keyboard focus to the widget that had it when the popover opened
/// (or [returnFocusTo]) and then calls [onDismiss]. Closing in code goes
/// through [RgPopoverController.hide].
class RgPopover extends StatefulWidget {
  /// Anchors the panel built by [builder] to [child].
  const RgPopover({
    required this.controller,
    required this.child,
    required this.builder,
    this.onDismiss,
    this.returnFocusTo,
    this.matchAnchorWidth = false,
    this.framed = true,
    this.padding = const EdgeInsets.all(defaultPadding),
    this.gap = defaultGap,
    super.key,
  });

  /// Padding of the panel content, 14 px in the design's popovers.
  static const double defaultPadding = 14;

  /// Distance between the anchor and the panel.
  static const double defaultGap = RgSpacing.x1;

  /// Minimum distance between the panel and the window edge.
  static const double edgeMargin = RgSpacing.x2;

  /// Opens and closes the popover.
  final RgPopoverController controller;

  /// The anchor.
  final Widget child;

  /// Builds the panel content while the popover is open.
  final WidgetBuilder builder;

  /// Called after the user dismissed the popover with an outside click or
  /// Escape.
  final VoidCallback? onDismiss;

  /// The node that gets keyboard focus when the popover closes; by default
  /// the one that had focus when it opened.
  final FocusNode? returnFocusTo;

  /// Whether the panel is exactly as wide as the anchor, as for a select.
  final bool matchAnchorWidth;

  /// Whether the popover draws the panel surface (fill, border, radius and
  /// shadow) around the content. Pass false for content that draws its own,
  /// such as [RgMenu].
  final bool framed;

  /// Space between the panel border and the content; only used when [framed].
  final EdgeInsetsGeometry padding;

  /// Distance between the anchor and the panel.
  final double gap;

  @override
  State<RgPopover> createState() => _RgPopoverState();
}

class _RgPopoverState extends State<RgPopover> {
  final OverlayPortalController _portal = OverlayPortalController();
  final GlobalKey _anchorKey = GlobalKey();
  FocusNode? _previousFocus;
  bool _showing = false;

  @override
  void initState() {
    super.initState();
    widget.controller.addListener(_sync);
    if (widget.controller.isOpen) {
      WidgetsBinding.instance.addPostFrameCallback((_) => _sync());
    }
  }

  @override
  void didUpdateWidget(RgPopover oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.controller != widget.controller) {
      oldWidget.controller.removeListener(_sync);
      widget.controller.addListener(_sync);
      _sync();
    }
  }

  @override
  void dispose() {
    widget.controller.removeListener(_sync);
    if (_showing) HardwareKeyboard.instance.removeHandler(_handleKey);
    super.dispose();
  }

  void _sync() {
    if (!mounted) return;
    final open = widget.controller.isOpen;
    if (open == _showing) return;
    _showing = open;
    if (open) {
      _previousFocus = FocusManager.instance.primaryFocus;
      HardwareKeyboard.instance.addHandler(_handleKey);
      _portal.show();
    } else {
      HardwareKeyboard.instance.removeHandler(_handleKey);
      _portal.hide();
      _restoreFocus();
    }
  }

  void _restoreFocus() {
    final target = widget.returnFocusTo ?? _previousFocus;
    _previousFocus = null;
    if (target != null && target.canRequestFocus && target.context != null) {
      target.requestFocus();
    }
  }

  void _dismiss() {
    widget.controller.hide();
    widget.onDismiss?.call();
  }

  bool _handleKey(KeyEvent event) {
    if (event is KeyDownEvent &&
        event.logicalKey == LogicalKeyboardKey.escape) {
      _dismiss();
      return true;
    }
    return false;
  }

  Widget _buildPanel(BuildContext overlayContext) {
    final anchor = _anchorKey.currentContext?.findRenderObject();
    final overlay = Overlay.of(overlayContext).context.findRenderObject();
    if (anchor is! RenderBox ||
        !anchor.attached ||
        overlay is! RenderBox ||
        !overlay.attached) {
      return const SizedBox.shrink();
    }
    final anchorRect =
        anchor.localToGlobal(Offset.zero, ancestor: overlay) & anchor.size;
    Widget panel = Builder(builder: widget.builder);
    if (widget.framed) {
      panel = Container(
        padding: widget.padding,
        decoration: BoxDecoration(
          color: RgColors.bgRaised,
          border: Border.all(color: RgColors.borderDefault),
          borderRadius: RgRadii.popover,
          boxShadow: RgShadows.popover,
        ),
        child: panel,
      );
    }
    return Stack(
      children: [
        Positioned.fill(
          child: GestureDetector(
            behavior: HitTestBehavior.translucent,
            onTap: _dismiss,
          ),
        ),
        Positioned.fill(
          child: CustomSingleChildLayout(
            delegate: _PopoverLayout(
              anchor: anchorRect,
              gap: widget.gap,
              matchAnchorWidth: widget.matchAnchorWidth,
            ),
            child: GestureDetector(
              behavior: HitTestBehavior.opaque,
              onTap: () {},
              child: Semantics(
                container: true,
                explicitChildNodes: true,
                child: panel,
              ),
            ),
          ),
        ),
      ],
    );
  }

  @override
  Widget build(BuildContext context) {
    return OverlayPortal(
      controller: _portal,
      overlayChildBuilder: _buildPanel,
      child: KeyedSubtree(key: _anchorKey, child: widget.child),
    );
  }
}

/// Places the panel below [anchor], above it when it does not fit, and keeps
/// it inside the window.
class _PopoverLayout extends SingleChildLayoutDelegate {
  const _PopoverLayout({
    required this.anchor,
    required this.gap,
    required this.matchAnchorWidth,
  });

  final Rect anchor;
  final double gap;
  final bool matchAnchorWidth;

  @override
  BoxConstraints getConstraintsForChild(BoxConstraints constraints) {
    const margin = RgPopover.edgeMargin;
    final maxWidth = math.max(0.0, constraints.maxWidth - 2 * margin);
    final maxHeight = math.max(0.0, constraints.maxHeight - 2 * margin);
    final width = matchAnchorWidth ? math.min(anchor.width, maxWidth) : null;
    return BoxConstraints(
      minWidth: width ?? 0,
      maxWidth: width ?? maxWidth,
      maxHeight: maxHeight,
    );
  }

  @override
  Offset getPositionForChild(Size size, Size childSize) {
    const margin = RgPopover.edgeMargin;
    final maxX = math.max(margin, size.width - childSize.width - margin);
    final x = anchor.left.clamp(margin, maxX);
    final below = anchor.bottom + gap;
    final fitsBelow = below + childSize.height <= size.height - margin;
    final above = anchor.top - gap - childSize.height;
    final y = fitsBelow || above < margin ? below : above;
    final maxY = math.max(margin, size.height - childSize.height - margin);
    return Offset(x, y.clamp(margin, maxY));
  }

  @override
  bool shouldRelayout(_PopoverLayout oldDelegate) =>
      oldDelegate.anchor != anchor ||
      oldDelegate.gap != gap ||
      oldDelegate.matchAnchorWidth != matchAnchorWidth;
}
