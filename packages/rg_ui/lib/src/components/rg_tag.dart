import 'package:flutter/widgets.dart';

import '../i18n/rg_strings.dart';
import '../icons/rg_icon.dart';
import '../icons/rg_icon_theme.dart';
import '../icons/rg_icons.dart';
import '../interaction/rg_focus_ring.dart';
import '../interaction/rg_interaction.dart';
import '../interaction/rg_pressable.dart';
import '../tokens/colors.g.dart';
import '../tokens/radii.dart';
import '../tokens/text_styles.dart';
import 'rg_tooltip.dart';

/// A removable tag, or a dashed suggestion that adds a tag when pressed.
///
/// [RgTag.new] is the default tag: a label with a close button that calls
/// [onRemove]. [RgTag.suggestion] is the dashed variant with a plus icon that
/// calls [onPressed]. Either callback being null disables the interactive
/// part.
class RgTag extends StatelessWidget {
  /// Creates a tag with a close button.
  const RgTag({required this.label, required this.onRemove, super.key})
    : onPressed = null,
      onDismiss = null,
      dismissLabel = null,
      _suggestion = false;

  /// Creates a dashed suggestion that is added when pressed.
  const RgTag.suggestion({
    required this.label,
    required this.onPressed,
    this.onDismiss,
    this.dismissLabel,
    super.key,
  }) : onRemove = null,
       _suggestion = true;

  /// The text of the tag.
  final String label;

  /// Called when the close button of a default tag is pressed.
  final VoidCallback? onRemove;

  /// Called when a suggestion is pressed.
  final VoidCallback? onPressed;

  /// Called when the cross of a suggestion is pressed, for example to stop counting a word.
  /// Without it the suggestion has no cross.
  final VoidCallback? onDismiss;

  /// What the cross does, as its tooltip and its label for assistive technology.
  final String? dismissLabel;

  final bool _suggestion;

  static const double _height = 22;
  static const double _gap = 4;
  static const double _outerPadding = 8;
  static const double _iconPadding = 6;
  static const double _borderWidth = 1;
  static const double _closeSize = 16;
  static const List<double> _dashPattern = [3, 2];

  @override
  Widget build(BuildContext context) {
    return _suggestion ? _buildSuggestion() : _buildDefault();
  }

  Widget _buildDefault() {
    return Container(
      height: _height,
      padding: const EdgeInsets.only(left: _outerPadding, right: _iconPadding),
      decoration: const BoxDecoration(
        color: RgColors.bgHover,
        borderRadius: RgRadii.chip,
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        spacing: _gap,
        children: [
          Text(
            label,
            maxLines: 1,
            style: RgTextStyles.small.copyWith(color: RgColors.textPrimary),
          ),
          RgPressable(
            onPressed: onRemove,
            semanticLabel: tr('Remove {label}', {'label': label}),
            mouseCursor: SystemMouseCursors.click,
            builder: (context, interaction) => RgFocusRing(
              visible: interaction.focusVisible,
              radius: RgRadii.chipValue,
              child: SizedBox(
                width: _closeSize,
                height: _closeSize,
                child: RgIcon(RgIcons.close, tone: _closeTone(interaction)),
              ),
            ),
          ),
        ],
      ),
    );
  }

  Widget _buildDismiss() {
    final name = dismissLabel ?? tr('Remove {label}', {'label': label});
    return RgTooltip(
      message: name,
      child: RgPressable(
        onPressed: onDismiss,
        semanticLabel: name,
        mouseCursor: SystemMouseCursors.click,
        builder: (context, interaction) => RgFocusRing(
          visible: interaction.focusVisible,
          radius: RgRadii.chipValue,
          child: SizedBox(
            width: _closeSize,
            height: _closeSize,
            child: RgIcon(RgIcons.close, tone: _closeTone(interaction)),
          ),
        ),
      ),
    );
  }

  RgIconTone _closeTone(RgInteraction interaction) {
    if (!interaction.enabled) return RgIconTone.disabled;
    return interaction.hovered || interaction.pressed
        ? RgIconTone.primary
        : RgIconTone.secondary;
  }

  Widget _buildSuggestion() {
    return RgPressable(
      onPressed: onPressed,
      mouseCursor: SystemMouseCursors.click,
      builder: (context, interaction) {
        // A suggestion that only has a cross is not dimmed: it is information, not a button.
        final enabled = interaction.enabled || onDismiss != null;
        final active =
            interaction.enabled && (interaction.hovered || interaction.pressed);
        final Color text = !enabled
            ? RgColors.textDisabled
            : active
            ? RgColors.textPrimary
            : RgColors.textSecondary;
        final RgIconTone tone = !enabled
            ? RgIconTone.disabled
            : active
            ? RgIconTone.primary
            : RgIconTone.secondary;
        return RgFocusRing(
          visible: interaction.focusVisible,
          radius: RgRadii.chipValue,
          child: CustomPaint(
            foregroundPainter: _DashedBorderPainter(
              color: enabled ? RgColors.borderStrong : RgColors.borderSubtle,
              radius: RgRadii.chipValue,
              strokeWidth: _borderWidth,
              pattern: _dashPattern,
            ),
            child: Container(
              height: _height,
              padding: EdgeInsets.only(
                left: _iconPadding + _borderWidth,
                right:
                    (onDismiss != null ? _iconPadding : _outerPadding) +
                    _borderWidth,
              ),
              child: RgIconTheme(
                tone: tone,
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  spacing: _gap,
                  children: [
                    const RgIcon(RgIcons.plus),
                    Text(
                      label,
                      maxLines: 1,
                      style: RgTextStyles.small.copyWith(color: text),
                    ),
                    if (onDismiss != null) _buildDismiss(),
                  ],
                ),
              ),
            ),
          ),
        );
      },
    );
  }
}

/// Draws a dashed rounded rectangle border inside the paint area.
class _DashedBorderPainter extends CustomPainter {
  const _DashedBorderPainter({
    required this.color,
    required this.radius,
    required this.strokeWidth,
    required this.pattern,
  });

  final Color color;
  final double radius;
  final double strokeWidth;

  /// Alternating dash and gap lengths.
  final List<double> pattern;

  @override
  void paint(Canvas canvas, Size size) {
    final inset = strokeWidth / 2;
    final path = Path()
      ..addRRect(
        RRect.fromRectAndRadius(
          Rect.fromLTWH(
            inset,
            inset,
            size.width - strokeWidth,
            size.height - strokeWidth,
          ),
          Radius.circular(radius - inset),
        ),
      );
    final paint = Paint()
      ..color = color
      ..style = PaintingStyle.stroke
      ..strokeWidth = strokeWidth;
    for (final metric in path.computeMetrics()) {
      var distance = 0.0;
      var index = 0;
      while (distance < metric.length) {
        final length = pattern[index % pattern.length];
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
  bool shouldRepaint(_DashedBorderPainter oldDelegate) =>
      oldDelegate.color != color ||
      oldDelegate.radius != radius ||
      oldDelegate.strokeWidth != strokeWidth ||
      oldDelegate.pattern != pattern;
}
