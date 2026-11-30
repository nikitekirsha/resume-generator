import 'package:flutter/widgets.dart';

import '../icons/rg_icon.dart';
import '../icons/rg_icons.dart';
import '../interaction/rg_focus_ring.dart';
import '../interaction/rg_pressable.dart';
import '../tokens/colors.g.dart';
import '../tokens/radii.dart';
import '../tokens/spacing.dart';
import '../tokens/text_styles.dart';

/// A tile that starts something: an accent icon, a title and a one-line hint.
///
/// Tiles sit in a row and share its width, so the card fills the width it is given (give it a
/// bounded one, such as an `Expanded` child of a row) and is [height] high. Hover lifts it to `bg/hover` and a darker border; the focus ring shows on
/// keyboard focus.
class RgActionCard extends StatelessWidget {
  /// A tile with [icon], [title] and [hint] that calls [onPressed].
  const RgActionCard({
    required this.icon,
    required this.title,
    required this.hint,
    required this.onPressed,
    this.focusNode,
    super.key,
  });

  /// Height of the card in the design.
  static const double height = 89;

  /// Space between the icon and the text, and inside the card.
  static const double _padding = 14;

  /// The icon in front of the title.
  final RgIcons icon;

  /// What the tile does.
  final String title;

  /// A line about the input it takes.
  final String hint;

  /// Called when the tile is activated.
  final VoidCallback? onPressed;

  /// The focus node of the tile; one is created when null.
  final FocusNode? focusNode;

  @override
  Widget build(BuildContext context) {
    return RgPressable(
      onPressed: onPressed,
      focusNode: focusNode,
      semanticLabel: '$title. $hint',
      builder: (context, interaction) {
        return RgFocusRing(
          visible: interaction.focusVisible,
          radius: RgRadii.popoverValue,
          child: Container(
            width: double.infinity,
            height: height,
            padding: const EdgeInsets.all(_padding),
            decoration: BoxDecoration(
              color: interaction.hovered
                  ? RgColors.bgHover
                  : RgColors.bgSurface,
              borderRadius: RgRadii.popover,
              border: Border.all(
                color: interaction.hovered
                    ? RgColors.borderDefault
                    : RgColors.borderSubtle,
              ),
            ),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: RgSpacing.x2 + 2,
              children: [
                RgIcon(icon, tone: RgIconTone.accent),
                Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  spacing: 2,
                  children: [
                    Text(
                      title,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: RgTextStyles.bodyStrong.copyWith(
                        color: RgColors.textPrimary,
                      ),
                    ),
                    Text(
                      hint,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: RgTextStyles.small.copyWith(
                        color: RgColors.textTertiary,
                      ),
                    ),
                  ],
                ),
              ],
            ),
          ),
        );
      },
    );
  }
}
