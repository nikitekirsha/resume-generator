import 'package:flutter/widgets.dart';

import '../tokens/colors.g.dart';
import '../tokens/radii.dart';
import '../tokens/text_styles.dart';

/// The meaning of an [RgBadge].
enum RgBadgeKind {
  /// No particular meaning.
  neutral,

  /// Highlights something, such as the current item.
  accent,

  /// A positive state.
  success,

  /// A state that needs attention.
  warning,

  /// A failed or dangerous state.
  danger,
}

/// A small non-interactive status label.
class RgBadge extends StatelessWidget {
  /// Creates a badge showing [label].
  const RgBadge({
    required this.label,
    this.kind = RgBadgeKind.neutral,
    super.key,
  });

  /// The text of the badge.
  final String label;

  /// The meaning of the badge, which sets its colors.
  final RgBadgeKind kind;

  static const double _height = 18;
  static const double _horizontalPadding = 6;

  @override
  Widget build(BuildContext context) {
    final (fill, text) = switch (kind) {
      RgBadgeKind.neutral => (RgColors.bgHover, RgColors.textSecondary),
      RgBadgeKind.accent => (RgColors.bgSelected, RgColors.textAccent),
      RgBadgeKind.success => (RgColors.statusSuccessBg, RgColors.statusSuccess),
      RgBadgeKind.warning => (RgColors.statusWarningBg, RgColors.statusWarning),
      RgBadgeKind.danger => (RgColors.statusDangerBg, RgColors.statusDanger),
    };
    return Container(
      height: _height,
      padding: const EdgeInsets.symmetric(horizontal: _horizontalPadding),
      decoration: BoxDecoration(color: fill, borderRadius: RgRadii.chip),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Text(
            label,
            maxLines: 1,
            style: RgTextStyles.captionStrong.copyWith(color: text),
          ),
        ],
      ),
    );
  }
}
