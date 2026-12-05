import 'dart:math' as math;

import 'package:flutter/widgets.dart';

import '../tokens/colors.g.dart';
import '../tokens/radii.dart';
import '../tokens/shadows.dart';
import '../tokens/spacing.dart';
import '../tokens/text_styles.dart';

/// The side of the target a spotlight's popover is placed on.
enum RgSpotlightSide {
  /// To the right of the target.
  right,

  /// To the left of the target.
  left,

  /// Under the target.
  below,

  /// Above the target.
  above,
}

/// A coach mark: the window dimmed except for one [target], which is outlined in the accent
/// color, and a popover with an arrow that points at it (the design's interface tour).
///
/// The widget fills the box it is given and works in that box's coordinates, so [target] is a
/// rectangle relative to the spotlight itself. The popover takes the first of [sides] where it
/// fits whole; when none fits, or the target is large, it sits inside the target without an
/// arrow, and without a [target] it sits in the middle of the window. The dimmed area absorbs
/// pointer input and hides what is under it from assistive technology; the popover announces
/// itself whenever its text changes.
///
/// Keys, focus and what the buttons do belong to the caller: [leading] and [actions] are the
/// popover's footer, the leading one at the left and the actions at the right.
class RgSpotlight extends StatelessWidget {
  /// A spotlight on [target] showing [title] and [message] under the small [step] label.
  const RgSpotlight({
    required this.title,
    required this.message,
    this.target,
    this.step,
    this.leading,
    this.actions = const [],
    this.sides = _defaultSides,
    super.key,
  });

  /// Width of the popover.
  static const double popoverWidth = 340;

  /// The sides tried when the caller names none.
  static const List<RgSpotlightSide> _defaultSides = [
    RgSpotlightSide.right,
    RgSpotlightSide.left,
    RgSpotlightSide.below,
    RgSpotlightSide.above,
  ];

  /// What the popover says it is, such as "1 OF 6"; set in capitals.
  final String? step;

  /// The popover's heading.
  final String title;

  /// The popover's text.
  final String message;

  /// The rectangle to leave undimmed and outline, in this widget's coordinates; `null` dims
  /// everything.
  final Rect? target;

  /// The footer's left action, such as "Skip".
  final Widget? leading;

  /// The footer's right actions, the primary one last.
  final List<Widget> actions;

  /// The sides to try for the popover, in order of preference.
  final List<RgSpotlightSide> sides;

  @override
  Widget build(BuildContext context) {
    return BlockSemantics(
      child: Stack(
        fit: StackFit.expand,
        children: [
          GestureDetector(
            behavior: HitTestBehavior.opaque,
            excludeFromSemantics: true,
            onTap: () {},
            child: CustomPaint(painter: _DimPainter(target)),
          ),
          CustomMultiChildLayout(
            delegate: _PopoverLayout(target: target, sides: sides),
            children: [
              LayoutId(id: _Part.arrow, child: const _Arrow()),
              LayoutId(
                id: _Part.popover,
                child: _Popover(
                  step: step,
                  title: title,
                  message: message,
                  leading: leading,
                  actions: actions,
                ),
              ),
            ],
          ),
        ],
      ),
    );
  }
}

enum _Part { arrow, popover }

/// Width of the accent outline, drawn inside the target's edge.
const double _outlineWidth = 2;

const double _popoverPadding = RgSpacing.x4;
const double _popoverGap = 10;
const double _footerTopPadding = RgSpacing.x1;
const double _titleSize = 15;

/// Dims everything but the target and outlines the target inside its edge.
class _DimPainter extends CustomPainter {
  const _DimPainter(this.target);

  final Rect? target;

  @override
  void paint(Canvas canvas, Size size) {
    final hole = target;
    final dim = Path()..addRect(Offset.zero & size);
    if (hole != null) dim.addRect(hole);
    canvas.drawPath(
      dim..fillType = PathFillType.evenOdd,
      Paint()..color = RgColors.overlayScrim,
    );
    if (hole == null) return;
    canvas.drawRect(
      hole.deflate(_outlineWidth / 2),
      Paint()
        ..color = RgColors.borderFocus
        ..style = PaintingStyle.stroke
        ..strokeWidth = _outlineWidth,
    );
  }

  @override
  bool shouldRepaint(_DimPainter oldDelegate) => oldDelegate.target != target;
}

/// Places the popover and the arrow that joins it to the target.
class _PopoverLayout extends MultiChildLayoutDelegate {
  _PopoverLayout({required this.target, required this.sides});

  final Rect? target;
  final List<RgSpotlightSide> sides;

  /// Distance between the target and the popover's edge.
  static const double _distance = 20;

  /// Keeps the popover this far from the window's edge.
  static const double _margin = RgSpacing.x2;

  /// How far from the popover's start edge the arrow points: level with the heading.
  static const double _arrowInset = 39;

  /// A target taller or wider than this is pointed at near its start, not at its middle.
  static const double _longTargetAnchor = 90;

  /// The arrow's square side; rotated by 45 degrees it is a diamond.
  static const double arrowSide = 14;

  /// Keeps the arrow clear of the popover's rounded corners.
  static const double _arrowCornerClearance = RgSpacing.x6;

  /// Where a popover inside a large target starts, from the target's top.
  static const double _insideOffset = 48;

  @override
  void performLayout(Size size) {
    final popoverSize = layoutChild(
      _Part.popover,
      BoxConstraints.loose(
        Size(size.width - _margin * 2, size.height - _margin * 2),
      ),
    );
    final placement = _place(size, popoverSize);
    positionChild(_Part.popover, placement.popover);
    // Without an arrow the diamond keeps no size, so nothing of it is drawn.
    final arrow = placement.arrowCenter;
    layoutChild(
      _Part.arrow,
      BoxConstraints.tight(
        arrow == null ? Size.zero : const Size.square(arrowSide),
      ),
    );
    positionChild(
      _Part.arrow,
      (arrow ?? Offset.zero) - const Offset(arrowSide / 2, arrowSide / 2),
    );
  }

  ({Offset popover, Offset? arrowCenter}) _place(Size area, Size popover) {
    final hole = target;
    final bounds = Offset.zero & area;
    final inner = bounds.deflate(_margin);
    if (hole == null) {
      return (
        popover: Offset(
          (area.width - popover.width) / 2,
          (area.height - popover.height) / 2,
        ),
        arrowCenter: null,
      );
    }
    for (final side in sides) {
      final placed = _beside(side, hole, popover, inner);
      if (placed != null) return placed;
    }
    final left = (hole.center.dx - popover.width / 2)
        .clamp(inner.left, math.max(inner.left, inner.right - popover.width))
        .toDouble();
    final top = (hole.top + _insideOffset)
        .clamp(inner.top, math.max(inner.top, inner.bottom - popover.height))
        .toDouble();
    return (popover: Offset(left, top), arrowCenter: null);
  }

  ({Offset popover, Offset? arrowCenter})? _beside(
    RgSpotlightSide side,
    Rect hole,
    Size popover,
    Rect inner,
  ) {
    final vertical =
        side == RgSpotlightSide.right || side == RgSpotlightSide.left;
    final mainStart = switch (side) {
      RgSpotlightSide.right => hole.right + _distance,
      RgSpotlightSide.left => hole.left - _distance - popover.width,
      RgSpotlightSide.below => hole.bottom + _distance,
      RgSpotlightSide.above => hole.top - _distance - popover.height,
    };
    final mainExtent = vertical ? popover.width : popover.height;
    final innerStart = vertical ? inner.left : inner.top;
    final innerEnd = vertical ? inner.right : inner.bottom;
    if (mainStart < innerStart || mainStart + mainExtent > innerEnd) {
      return null;
    }
    final crossExtent = vertical ? popover.height : popover.width;
    final holeStart = vertical ? hole.top : hole.left;
    final holeCenter = vertical ? hole.center.dy : hole.center.dx;
    final anchor = math.min(holeCenter, holeStart + _longTargetAnchor);
    final crossMin = vertical ? inner.top : inner.left;
    final crossMax = math.max(
      crossMin,
      (vertical ? inner.bottom : inner.right) - crossExtent,
    );
    final crossStart = (anchor - _arrowInset)
        .clamp(crossMin, crossMax)
        .toDouble();
    final arrowCross = anchor
        .clamp(
          crossStart + _arrowCornerClearance,
          crossStart + crossExtent - _arrowCornerClearance,
        )
        .toDouble();
    final arrowMain = switch (side) {
      RgSpotlightSide.right => mainStart,
      RgSpotlightSide.left => mainStart + popover.width,
      RgSpotlightSide.below => mainStart,
      RgSpotlightSide.above => mainStart + popover.height,
    };
    return (
      popover: vertical
          ? Offset(mainStart, crossStart)
          : Offset(crossStart, mainStart),
      arrowCenter: vertical
          ? Offset(arrowMain, arrowCross)
          : Offset(arrowCross, arrowMain),
    );
  }

  @override
  bool shouldRelayout(_PopoverLayout oldDelegate) =>
      oldDelegate.target != target || !_sameSides(oldDelegate.sides, sides);

  static bool _sameSides(List<RgSpotlightSide> a, List<RgSpotlightSide> b) {
    if (a.length != b.length) return false;
    for (var i = 0; i < a.length; i++) {
      if (a[i] != b[i]) return false;
    }
    return true;
  }
}

/// The arrow: a raised square turned into a diamond, half hidden behind the popover.
class _Arrow extends StatelessWidget {
  const _Arrow();

  @override
  Widget build(BuildContext context) {
    return Transform.rotate(
      angle: math.pi / 4,
      child: const DecoratedBox(
        decoration: BoxDecoration(
          color: RgColors.bgRaised,
          border: Border.fromBorderSide(
            BorderSide(color: RgColors.borderDefault),
          ),
        ),
      ),
    );
  }
}

class _Popover extends StatelessWidget {
  const _Popover({
    required this.step,
    required this.title,
    required this.message,
    required this.leading,
    required this.actions,
  });

  final String? step;
  final String title;
  final String message;
  final Widget? leading;
  final List<Widget> actions;

  @override
  Widget build(BuildContext context) {
    return Semantics(
      container: true,
      liveRegion: true,
      explicitChildNodes: false,
      child: SizedBox(
        width: RgSpotlight.popoverWidth,
        child: DecoratedBox(
          decoration: BoxDecoration(
            color: RgColors.bgRaised,
            border: Border.all(color: RgColors.borderDefault),
            borderRadius: RgRadii.dialog,
            boxShadow: RgShadows.dialog,
          ),
          child: Padding(
            padding: const EdgeInsets.all(_popoverPadding),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              spacing: _popoverGap,
              children: [
                if (step != null)
                  Text(
                    step!.toUpperCase(),
                    style: RgTextStyles.groupLabel.copyWith(
                      color: RgColors.textTertiary,
                    ),
                  ),
                Text(
                  title,
                  style: RgTextStyles.dialogTitle.copyWith(
                    fontSize: _titleSize,
                    color: RgColors.textPrimary,
                  ),
                ),
                Text(
                  message,
                  style: RgTextStyles.bodyParagraph.copyWith(
                    color: RgColors.textSecondary,
                  ),
                ),
                if (leading != null || actions.isNotEmpty)
                  Padding(
                    padding: const EdgeInsets.only(top: _footerTopPadding),
                    child: Row(
                      spacing: RgSpacing.x2,
                      children: [?leading, const Spacer(), ...actions],
                    ),
                  ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
