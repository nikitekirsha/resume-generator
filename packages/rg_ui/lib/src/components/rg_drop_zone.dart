import 'package:flutter/widgets.dart';

import '../tokens/colors.g.dart';
import '../tokens/radii.dart';

/// The area a file is dropped on: a `bg/selected` box with a dashed `border/focus` outline that
/// centers its [child], usually an icon, a title, a hint and the buttons that do the same
/// without dragging.
class RgDropZone extends StatelessWidget {
  /// A drop zone around [child].
  const RgDropZone({
    required this.child,
    this.radius = RgRadii.dialogValue,
    super.key,
  });

  /// Width of the outline.
  static const double borderWidth = 1.5;

  /// Length of a dash and of the gap after it.
  static const List<double> dashPattern = [6, 4];

  /// What the zone says.
  final Widget child;

  /// Corner radius; the design uses 10, and 12 for the narrow zone beside the steps.
  final double radius;

  @override
  Widget build(BuildContext context) {
    return CustomPaint(
      foregroundPainter: _DashedOutline(radius: radius),
      child: DecoratedBox(
        decoration: BoxDecoration(
          color: RgColors.bgSelected,
          borderRadius: BorderRadius.circular(radius),
        ),
        child: SizedBox.expand(child: Center(child: child)),
      ),
    );
  }
}

class _DashedOutline extends CustomPainter {
  const _DashedOutline({required this.radius});

  final double radius;

  @override
  void paint(Canvas canvas, Size size) {
    const inset = RgDropZone.borderWidth / 2;
    final path = Path()
      ..addRRect(
        RRect.fromRectAndRadius(
          Rect.fromLTWH(
            inset,
            inset,
            size.width - RgDropZone.borderWidth,
            size.height - RgDropZone.borderWidth,
          ),
          Radius.circular(radius - inset),
        ),
      );
    final paint = Paint()
      ..color = RgColors.borderFocus
      ..style = PaintingStyle.stroke
      ..strokeWidth = RgDropZone.borderWidth;
    for (final metric in path.computeMetrics()) {
      var distance = 0.0;
      var index = 0;
      while (distance < metric.length) {
        final length = RgDropZone.dashPattern[index % 2];
        if (index.isEven) {
          canvas.drawPath(
            metric.extractPath(distance, distance + length),
            paint,
          );
        }
        distance += length;
        index++;
      }
    }
  }

  @override
  bool shouldRepaint(_DashedOutline oldDelegate) =>
      oldDelegate.radius != radius;
}
