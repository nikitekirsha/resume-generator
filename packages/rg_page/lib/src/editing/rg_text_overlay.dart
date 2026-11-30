import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import 'package:rg_ui/rg_ui.dart';

/// Draws what editing text on a page adds to it: the active block's outline, the selection, the
/// composing underline and the caret.
///
/// Every rectangle is in points from the page's top-left corner, as the core reports them, and
/// [scale] turns points into logical pixels. The widget takes no pointer input. It is the size
/// of the page and sits over it (see `RgPageView.overlay`).
///
/// The caret blinks like the platform's does (about half a second on, half a second off) and is
/// solid for a moment after it moves, so the user can find it. [blink] turns that off.
class RgTextOverlay extends StatefulWidget {
  /// Draws the given rectangles at [scale].
  const RgTextOverlay({
    required this.scale,
    this.block,
    this.selection = const [],
    this.composing = const [],
    this.caret,
    this.blink = true,
    super.key,
  });

  /// The width of the caret in logical pixels (design: `Caret`, 1.5 px).
  static const double caretWidth = 1.5;

  /// The width of the block outline in logical pixels (design: `Focus ring`).
  static const double blockStrokeWidth = 1.5;

  /// The corner radius of the block outline.
  static const double blockRadius = 4;

  /// The opacity of the accent color inside the block outline.
  static const double blockFillOpacity = 0.1;

  /// The opacity of the accent color over selected text, the same as in `RgTextInput`.
  static const double selectionOpacity = 0.35;

  /// The thickness of the composing underline in logical pixels.
  static const double composingThickness = 1.5;

  /// How long the caret stays visible or hidden while it blinks: 530 ms on Windows, 500 ms on
  /// other platforms.
  static Duration get blinkHalfPeriod => Duration(
    milliseconds: defaultTargetPlatform == TargetPlatform.windows ? 530 : 500,
  );

  /// Logical pixels per point.
  final double scale;

  /// The outline of the block being edited.
  final Rect? block;

  /// Rectangles of the selected text.
  final List<Rect> selection;

  /// Rectangles of the text being composed by an input method.
  final List<Rect> composing;

  /// The caret; `null` hides it, as while an input method composes.
  final Rect? caret;

  /// Whether the caret blinks.
  final bool blink;

  @override
  State<RgTextOverlay> createState() => _RgTextOverlayState();
}

class _RgTextOverlayState extends State<RgTextOverlay> {
  Timer? _timer;
  bool _caretShown = true;

  @override
  void initState() {
    super.initState();
    _restartBlink();
  }

  @override
  void didUpdateWidget(RgTextOverlay oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.caret != widget.caret || oldWidget.blink != widget.blink) {
      _caretShown = true;
      _restartBlink();
    }
  }

  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }

  void _restartBlink() {
    _timer?.cancel();
    _timer = null;
    if (!widget.blink || widget.caret == null) return;
    _timer = Timer.periodic(RgTextOverlay.blinkHalfPeriod, (_) {
      setState(() => _caretShown = !_caretShown);
    });
  }

  @override
  Widget build(BuildContext context) {
    return IgnorePointer(
      child: CustomPaint(
        painter: _OverlayPainter(
          scale: widget.scale,
          block: widget.block,
          selection: widget.selection,
          composing: widget.composing,
          caret: _caretShown ? widget.caret : null,
        ),
        size: Size.infinite,
      ),
    );
  }
}

class _OverlayPainter extends CustomPainter {
  const _OverlayPainter({
    required this.scale,
    required this.block,
    required this.selection,
    required this.composing,
    required this.caret,
  });

  final double scale;
  final Rect? block;
  final List<Rect> selection;
  final List<Rect> composing;
  final Rect? caret;

  @override
  void paint(Canvas canvas, Size size) {
    const accent = RgColors.borderFocus;
    if (block case final block?) {
      final rect = _scaled(block);
      final outline = RRect.fromRectAndRadius(
        rect.deflate(RgTextOverlay.blockStrokeWidth / 2),
        const Radius.circular(RgTextOverlay.blockRadius),
      );
      canvas
        ..drawRRect(
          outline,
          Paint()
            ..color = accent.withValues(alpha: RgTextOverlay.blockFillOpacity),
        )
        ..drawRRect(
          outline,
          Paint()
            ..color = accent
            ..style = PaintingStyle.stroke
            ..strokeWidth = RgTextOverlay.blockStrokeWidth,
        );
    }
    final selectionPaint = Paint()
      ..color = accent.withValues(alpha: RgTextOverlay.selectionOpacity);
    for (final rect in selection) {
      canvas.drawRect(_scaled(rect), selectionPaint);
    }
    final underline = Paint()..color = accent;
    for (final rect in composing) {
      final scaled = _scaled(rect);
      canvas.drawRect(
        Rect.fromLTWH(
          scaled.left,
          scaled.bottom - RgTextOverlay.composingThickness,
          scaled.width,
          RgTextOverlay.composingThickness,
        ),
        underline,
      );
    }
    if (caret case final caret?) {
      final scaled = _scaled(caret);
      canvas.drawRect(
        Rect.fromLTWH(
          scaled.left - RgTextOverlay.caretWidth / 2,
          scaled.top,
          RgTextOverlay.caretWidth,
          scaled.height,
        ),
        underline,
      );
    }
  }

  Rect _scaled(Rect rect) => Rect.fromLTWH(
    rect.left * scale,
    rect.top * scale,
    rect.width * scale,
    rect.height * scale,
  );

  @override
  bool shouldRepaint(_OverlayPainter old) =>
      old.scale != scale ||
      old.block != block ||
      old.caret != caret ||
      !listEquals(old.selection, selection) ||
      !listEquals(old.composing, composing);
}
