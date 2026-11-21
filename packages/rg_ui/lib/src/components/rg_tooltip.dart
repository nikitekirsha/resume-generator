import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import '../overlays/rg_dialog_scope.dart';
import 'rg_key_combo.dart';
import 'rg_tooltip_bubble.dart';

/// A tooltip that names the action of [child], optionally with a shortcut.
///
/// It appears after [showDelay] of hover, or at once on keyboard focus, and
/// hides on click, scroll, Escape, or when the pointer or focus leaves. When
/// another tooltip was visible within [chainWindow], it appears immediately.
/// It opens below the child, [gap] away, flips above near the bottom of the
/// window and is clamped horizontally. Inside an [RgDialog] it stays hidden
/// while a text field has focus, so it never covers what the user is typing.
/// The plain form is one line of text
/// (two at most) and the rich form is a bold [title] with a one-sentence
/// description.
class RgTooltip extends StatefulWidget {
  /// A tooltip with a text [message] and an optional [shortcut].
  const RgTooltip({
    required String this.message,
    required this.child,
    this.shortcut,
    this.platform,
    super.key,
  }) : title = null,
       description = null;

  /// A rich tooltip: a bold [title] and a [description] sentence.
  const RgTooltip.rich({
    required String this.title,
    required String this.description,
    required this.child,
    super.key,
  }) : message = null,
       shortcut = null,
       platform = null;

  /// How long the pointer must rest on the child before the tooltip appears.
  static const Duration showDelay = Duration(milliseconds: 500);

  /// After a tooltip hides, a tooltip that wants to show within this time
  /// appears without the delay.
  static const Duration chainWindow = Duration(milliseconds: 300);

  /// Maximum width of the tooltip.
  static const double maxWidth = 240;

  /// Distance between the child and the tooltip.
  static const double gap = 8;

  /// Minimum distance between the tooltip and the window edge.
  static const double edgeMargin = 8;

  /// The text of the plain form.
  final String? message;

  /// The bold line of the rich form.
  final String? title;

  /// The sentence of the rich form.
  final String? description;

  /// The shortcut chips shown after the message.
  final RgKeyCombo? shortcut;

  /// The platform used for the shortcut chips; the running one by default.
  final TargetPlatform? platform;

  /// The widget the tooltip describes.
  final Widget child;

  @override
  State<RgTooltip> createState() => _RgTooltipState();
}

class _RgTooltipState extends State<RgTooltip> {
  static Timer? _chainTimer;
  static bool _chaining = false;
  static int _mounted = 0;

  final OverlayPortalController _portal = OverlayPortalController();
  Timer? _showTimer;
  ScrollPosition? _scrollPosition;
  bool _visible = false;
  bool _suppressed = false;
  Rect _target = Rect.zero;

  @override
  void initState() {
    super.initState();
    _mounted++;
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _scrollPosition?.removeListener(_hide);
    _scrollPosition = Scrollable.maybeOf(context)?.position
      ?..addListener(_hide);
  }

  @override
  void dispose() {
    _scrollPosition?.removeListener(_hide);
    _showTimer?.cancel();
    if (_visible) HardwareKeyboard.instance.removeHandler(_handleKey);
    if (--_mounted == 0) {
      _chainTimer?.cancel();
      _chaining = false;
    }
    super.dispose();
  }

  bool get _typingInDialog {
    if (!RgDialogScope.isInside(context)) return false;
    final focus = FocusManager.instance.primaryFocus?.context;
    return focus != null &&
        (focus.widget is EditableText ||
            focus.findAncestorWidgetOfExactType<EditableText>() != null);
  }

  void _scheduleShow({required bool immediate}) {
    if (_visible || _suppressed || _typingInDialog) return;
    _showTimer?.cancel();
    if (immediate || _chaining) {
      _show();
    } else {
      _showTimer = Timer(RgTooltip.showDelay, _show);
    }
  }

  void _show() {
    _showTimer?.cancel();
    if (_visible || !mounted || _typingInDialog) return;
    final box = context.findRenderObject() as RenderBox?;
    if (box == null || !box.attached) return;
    _target = box.localToGlobal(Offset.zero) & box.size;
    HardwareKeyboard.instance.addHandler(_handleKey);
    setState(() => _visible = true);
    _portal.show();
  }

  void _hide() {
    _showTimer?.cancel();
    if (!_visible) return;
    HardwareKeyboard.instance.removeHandler(_handleKey);
    _portal.hide();
    setState(() => _visible = false);
    _chaining = true;
    _chainTimer?.cancel();
    _chainTimer = Timer(RgTooltip.chainWindow, () => _chaining = false);
  }

  bool _handleKey(KeyEvent event) {
    if (event is KeyDownEvent &&
        event.logicalKey == LogicalKeyboardKey.escape) {
      _hide();
    }
    return false;
  }

  void _handlePointerDown(PointerDownEvent event) {
    _suppressed = true;
    _hide();
  }

  Widget _buildBubble(BuildContext context) {
    final bubble = widget.message != null
        ? RgTooltipBubble.plain(
            message: widget.message!,
            shortcut: widget.shortcut,
            platform: widget.platform,
          )
        : RgTooltipBubble.rich(
            title: widget.title!,
            description: widget.description!,
          );
    return Positioned.fill(
      child: IgnorePointer(
        child: CustomSingleChildLayout(
          delegate: _TooltipLayout(_target),
          child: bubble,
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final semanticsText =
        widget.message ?? '${widget.title}. ${widget.description}';
    return Focus(
      canRequestFocus: false,
      skipTraversal: true,
      onFocusChange: (focused) {
        if (!focused) {
          _hide();
        } else if (FocusManager.instance.highlightMode ==
            FocusHighlightMode.traditional) {
          _scheduleShow(immediate: true);
        }
      },
      child: MouseRegion(
        onEnter: (_) => _scheduleShow(immediate: false),
        onExit: (_) {
          _suppressed = false;
          _hide();
        },
        child: Listener(
          onPointerDown: _handlePointerDown,
          onPointerSignal: (event) {
            if (event is PointerScrollEvent) _hide();
          },
          child: Semantics(
            tooltip: semanticsText,
            child: OverlayPortal(
              controller: _portal,
              overlayChildBuilder: _buildBubble,
              child: widget.child,
            ),
          ),
        ),
      ),
    );
  }
}

/// Places the bubble below [target], or above when it does not fit.
class _TooltipLayout extends SingleChildLayoutDelegate {
  const _TooltipLayout(this.target);

  final Rect target;

  @override
  BoxConstraints getConstraintsForChild(BoxConstraints constraints) {
    return BoxConstraints(
      maxWidth: math.min(
        RgTooltip.maxWidth,
        constraints.maxWidth - 2 * RgTooltip.edgeMargin,
      ),
      maxHeight: constraints.maxHeight,
    );
  }

  @override
  Offset getPositionForChild(Size size, Size childSize) {
    const margin = RgTooltip.edgeMargin;
    final maxX = math.max(margin, size.width - childSize.width - margin);
    final x = (target.center.dx - childSize.width / 2).clamp(margin, maxX);
    final below = target.bottom + RgTooltip.gap;
    final fitsBelow = below + childSize.height <= size.height - margin;
    final y = fitsBelow
        ? below
        : math.max(margin, target.top - RgTooltip.gap - childSize.height);
    return Offset(x, y);
  }

  @override
  bool shouldRelayout(_TooltipLayout oldDelegate) =>
      oldDelegate.target != target;
}
