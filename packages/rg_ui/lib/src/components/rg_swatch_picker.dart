import 'dart:ui' show PathMetric;

import 'package:flutter/widgets.dart';

import '../i18n/rg_strings.dart';
import '../interaction/rg_focus_ring.dart';
import '../interaction/rg_roving_group.dart';
import '../interaction/rg_pressable.dart';
import '../tokens/colors.g.dart';
import 'rg_swatch_option.dart';
import 'rg_tooltip.dart';

/// A row of round color swatches with one selected, and an optional dashed
/// "Custom..." swatch at the end.
///
/// The selected swatch has a 1.5 px `text/primary` ring around it. Every
/// swatch is named by a tooltip and by assistive technology. Left and Right
/// select the neighbouring color and move focus to it; Tab reaches the
/// selected swatch and the custom swatch. The picker is disabled when
/// [onChanged] is null.
class RgSwatchPicker<T> extends StatelessWidget {
  /// Creates a picker showing [options] with [value] selected.
  const RgSwatchPicker({
    required this.options,
    required this.value,
    required this.onChanged,
    this.onCustom,
    this.customLabel,
    this.customSelected = false,
    this.semanticLabel,
    super.key,
  });

  /// Diameter of a swatch.
  static const double size = 20;

  /// Space between swatches.
  static const double gap = 8;

  /// Space around the row, which holds the selection ring.
  static const double padding = 3;

  /// Width of the selection ring.
  static const double ringWidth = 1.5;

  static const List<double> _dashes = [3, 2];

  /// The colors, in order.
  final List<RgSwatchOption<T>> options;

  /// The value of the selected swatch.
  final T? value;

  /// Called with the value of the swatch the user picked; null disables the
  /// picker.
  final ValueChanged<T>? onChanged;

  /// Called when the user activates the dashed custom swatch. The swatch is
  /// shown only when this is set.
  final VoidCallback? onCustom;

  /// The name of the custom swatch.
  final String? customLabel;

  /// Whether a color picked with the custom swatch is the choice: the swatch keeps its dashed
  /// outline and gets the selection ring, since the color is shown where it is picked.
  final bool customSelected;

  /// Names the choice for assistive technology.
  final String? semanticLabel;

  @override
  Widget build(BuildContext context) {
    return Semantics(
      container: true,
      explicitChildNodes: true,
      label: semanticLabel,
      child: RgRovingGroup<T>(
        value: value,
        onChanged: onChanged,
        axis: Axis.horizontal,
        child: Padding(
          padding: const EdgeInsets.all(padding),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            spacing: gap,
            children: [
              for (final option in options)
                RgTooltip(
                  message: option.name,
                  child: RgRovingItem<T>(
                    value: option.value,
                    semanticLabel: option.name,
                    builder: (context, interaction, selected) => _Swatch(
                      fill: option.color,
                      selected: selected,
                      focused: interaction.focusVisible,
                    ),
                  ),
                ),
              if (onCustom != null)
                RgTooltip(
                  message: customLabel ?? tr('Custom'),
                  child: RgPressable(
                    onPressed: onChanged == null ? null : onCustom,
                    semanticLabel: customLabel ?? tr('Custom'),
                    mouseCursor: SystemMouseCursors.click,
                    builder: (context, interaction) => _Swatch(
                      fill: null,
                      selected: customSelected,
                      focused: interaction.focusVisible,
                      hovered: interaction.hovered,
                    ),
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }
}

class _Swatch extends StatelessWidget {
  const _Swatch({
    required this.fill,
    required this.selected,
    required this.focused,
    this.hovered = false,
  });

  final Color? fill;
  final bool selected;
  final bool focused;
  final bool hovered;

  @override
  Widget build(BuildContext context) {
    const size = RgSwatchPicker.size;
    return RgFocusRing(
      visible: focused,
      radius: size / 2,
      gap: 3,
      child: SizedBox(
        width: size,
        height: size,
        child: Stack(
          clipBehavior: Clip.none,
          children: [
            Positioned.fill(
              child: fill == null
                  ? CustomPaint(
                      painter: _DashedCirclePainter(
                        hovered ? RgColors.textTertiary : RgColors.borderStrong,
                      ),
                    )
                  : DecoratedBox(
                      decoration: BoxDecoration(
                        shape: BoxShape.circle,
                        color: fill,
                      ),
                    ),
            ),
            if (selected)
              Positioned(
                left: -RgSwatchPicker.ringWidth,
                top: -RgSwatchPicker.ringWidth,
                right: -RgSwatchPicker.ringWidth,
                bottom: -RgSwatchPicker.ringWidth,
                child: DecoratedBox(
                  decoration: BoxDecoration(
                    shape: BoxShape.circle,
                    border: Border.all(
                      color: RgColors.textPrimary,
                      width: RgSwatchPicker.ringWidth,
                    ),
                  ),
                ),
              ),
          ],
        ),
      ),
    );
  }
}

/// A 1 px circle outline inside its box, drawn with a fixed dash
/// pattern (3 px dash, 2 px gap).
class _DashedCirclePainter extends CustomPainter {
  const _DashedCirclePainter(this.color);

  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    final paint = Paint()
      ..color = color
      ..style = PaintingStyle.stroke
      ..strokeWidth = 1;
    final circle = Path()
      ..addOval(Rect.fromLTWH(0, 0, size.width, size.height).deflate(0.5));
    for (final PathMetric metric in circle.computeMetrics()) {
      var distance = 0.0;
      while (distance < metric.length) {
        canvas.drawPath(
          metric.extractPath(distance, distance + RgSwatchPicker._dashes[0]),
          paint,
        );
        distance += RgSwatchPicker._dashes[0] + RgSwatchPicker._dashes[1];
      }
    }
  }

  @override
  bool shouldRepaint(_DashedCirclePainter oldDelegate) =>
      color != oldDelegate.color;
}
