import 'package:flutter/widgets.dart';
import 'package:rg_ui/rg_ui.dart';

/// A tag as the page draws it while a line of skills is edited: a light chip with dark text and
/// a small ×, on the paper (design: `Editor / Skills tag input`, `Chip`). It is page chrome and
/// follows the zoom through [zoom]; the dark `RgTag` belongs to the application's own panels.
class PageTagChip extends StatelessWidget {
  /// A chip for [label] drawn at [zoom] (1 at 100 %).
  const PageTagChip({
    required this.label,
    required this.zoom,
    this.onRemove,
    this.selected = false,
    super.key,
  });

  /// The tag.
  final String label;

  /// The page's zoom.
  final double zoom;

  /// Removes the tag; `null` for the chip that follows the pointer while dragging.
  final VoidCallback? onRemove;

  /// Whether the keyboard has selected the chip.
  final bool selected;

  static const Color _fill = Color(0xFFEDEDF3);
  static const Color _ink = Color(0xFF2A2A33);
  static const Color _cross = Color(0xFF6B6B78);
  static const double _height = 16;
  static const double _radius = 3;
  static const double _leading = 6;
  static const double _trailing = 5;
  static const double _gap = 3;
  static const double _textSize = 10.5;
  static const double _crossSize = 7;

  /// Height of a chip at [zoom].
  static double heightAt(double zoom) => _height * zoom;

  @override
  Widget build(BuildContext context) {
    return Container(
      height: _height * zoom,
      padding: EdgeInsets.only(left: _leading * zoom, right: _trailing * zoom),
      decoration: BoxDecoration(
        color: _fill,
        borderRadius: BorderRadius.circular(_radius * zoom),
        border: selected
            ? Border.all(color: RgColors.borderFocus, width: 1.5 * zoom)
            : null,
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        spacing: _gap * zoom,
        children: [
          Text(
            label,
            maxLines: 1,
            style: RgTextStyles.small.copyWith(
              fontSize: _textSize * zoom,
              color: _ink,
              height: 1,
            ),
          ),
          Semantics(
            button: true,
            label: 'Remove $label',
            child: GestureDetector(
              behavior: HitTestBehavior.opaque,
              onTap: onRemove,
              child: SizedBox(
                width: _crossSize * zoom + 4,
                height: _height * zoom,
                child: CustomPaint(
                  painter: _CrossPainter(_cross, _crossSize * zoom),
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class _CrossPainter extends CustomPainter {
  const _CrossPainter(this.color, this.extent);

  final Color color;
  final double extent;

  @override
  void paint(Canvas canvas, Size size) {
    final paint = Paint()
      ..color = color
      ..strokeWidth = 1
      ..strokeCap = StrokeCap.round;
    final center = size.center(Offset.zero);
    final half = extent / 2 - 0.5;
    canvas
      ..drawLine(
        center + Offset(-half, -half),
        center + Offset(half, half),
        paint,
      )
      ..drawLine(
        center + Offset(-half, half),
        center + Offset(half, -half),
        paint,
      );
  }

  @override
  bool shouldRepaint(_CrossPainter oldDelegate) =>
      oldDelegate.color != color || oldDelegate.extent != extent;
}
