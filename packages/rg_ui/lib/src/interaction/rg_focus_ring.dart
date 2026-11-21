import 'package:flutter/widgets.dart';

import '../tokens/colors.g.dart';

/// Draws the keyboard focus ring around a control.
///
/// The ring is a 1 px `border/focus` line [gap] outside the control, following
/// its corner [radius] grown by the same gap. It does not change the
/// control's size or layout.
class RgFocusRing extends StatelessWidget {
  /// Shows a ring around [child] while [visible] is true.
  const RgFocusRing({
    required this.visible,
    required this.radius,
    required this.child,
    this.gap = defaultGap,
    super.key,
  });

  /// Distance between the control's edge and the ring.
  static const double defaultGap = 2;

  /// Whether the ring is shown.
  final bool visible;

  /// Corner radius of the control.
  final double radius;

  /// Distance between the control's edge and the ring.
  final double gap;

  /// The control.
  final Widget child;

  @override
  Widget build(BuildContext context) {
    return Stack(
      clipBehavior: Clip.none,
      children: [
        child,
        if (visible)
          Positioned(
            left: -gap - 1,
            top: -gap - 1,
            right: -gap - 1,
            bottom: -gap - 1,
            child: IgnorePointer(
              child: DecoratedBox(
                decoration: BoxDecoration(
                  border: Border.all(color: RgColors.borderFocus),
                  borderRadius: BorderRadius.circular(radius + gap + 1),
                ),
              ),
            ),
          ),
      ],
    );
  }
}
