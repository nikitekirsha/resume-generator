import 'package:flutter/widgets.dart';

import '../icons/rg_icon.dart';
import '../icons/rg_icons.dart';
import '../tokens/colors.g.dart';
import '../tokens/spacing.dart';
import '../tokens/text_styles.dart';

/// A centered notice that fills a region: an icon, a title, a few lines of explanation and
/// optional [actions] (the library with no resumes, a search without results, a file that
/// cannot be read).
class RgEmptyState extends StatelessWidget {
  /// A notice titled [title] with [icon] and [message].
  const RgEmptyState({
    required this.icon,
    required this.title,
    this.message,
    this.actions = const [],
    this.iconSize,
    this.iconTone = RgIconTone.secondary,
    super.key,
  });

  /// Widest the explanation grows.
  static const double messageWidth = 460;

  /// The icon above the title.
  final RgIcons icon;

  /// The headline.
  final String title;

  /// The explanation under the title.
  final String? message;

  /// Buttons under the explanation.
  final List<Widget> actions;

  /// The icon's size; its design size when null.
  final double? iconSize;

  /// The icon's tone.
  final RgIconTone iconTone;

  @override
  Widget build(BuildContext context) {
    return Column(
      mainAxisSize: MainAxisSize.min,
      spacing: RgSpacing.x2 + 2,
      children: [
        RgIcon(icon, tone: iconTone, size: iconSize ?? 28),
        Text(
          title,
          textAlign: TextAlign.center,
          style: RgTextStyles.noticeTitle.copyWith(color: RgColors.textPrimary),
        ),
        if (message != null)
          ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: messageWidth),
            child: Text(
              message!,
              textAlign: TextAlign.center,
              style: RgTextStyles.bodyLargeParagraph.copyWith(
                color: RgColors.textSecondary,
              ),
            ),
          ),
        if (actions.isNotEmpty)
          Padding(
            padding: const EdgeInsets.only(top: 6),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              spacing: RgSpacing.x2,
              children: actions,
            ),
          ),
      ],
    );
  }
}
