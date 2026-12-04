import 'package:flutter/widgets.dart';

import '../icons/rg_icon.dart';
import '../icons/rg_icons.dart';
import '../interaction/rg_focus_ring.dart';
import '../interaction/rg_pressable.dart';
import '../tokens/colors.g.dart';
import '../tokens/radii.dart';
import '../tokens/spacing.dart';
import '../tokens/text_styles.dart';
import 'rg_kbd.dart';

/// A choice among a few big options, such as the onboarding's ways to start: an icon, a title
/// with a line under it and the key that picks it (design: `Choice`, `Choice / selected`).
class RgChoiceCard extends StatelessWidget {
  /// A card with [icon], [title] and [hint]; [keyLabel] is the key that picks it.
  const RgChoiceCard({
    required this.icon,
    required this.title,
    required this.hint,
    required this.onPressed,
    this.keyLabel,
    this.selected = false,
    super.key,
  });

  static const EdgeInsets _padding = EdgeInsets.symmetric(
    horizontal: RgSpacing.x4,
    vertical: 14,
  );

  /// The icon in front of the text.
  final RgIcons icon;

  /// The name of the choice.
  final String title;

  /// A line that says what it does.
  final String hint;

  /// The key that picks the choice, shown at the end.
  final String? keyLabel;

  /// Whether this is the chosen one.
  final bool selected;

  /// Called when the card is pressed.
  final VoidCallback? onPressed;

  @override
  Widget build(BuildContext context) {
    return RgPressable(
      onPressed: onPressed,
      semanticLabel: title,
      selected: selected,
      mouseCursor: SystemMouseCursors.click,
      builder: (context, interaction) {
        final hovered = interaction.hovered && !selected;
        return RgFocusRing(
          visible: interaction.focusVisible,
          radius: RgRadii.popoverValue,
          child: Container(
            padding: _padding,
            decoration: BoxDecoration(
              color: selected ? RgColors.bgSelected : RgColors.bgSurface,
              borderRadius: RgRadii.popover,
              border: Border.all(
                color: selected
                    ? RgColors.borderFocus
                    : hovered
                    ? RgColors.borderDefault
                    : RgColors.borderSubtle,
              ),
            ),
            child: Row(
              spacing: 14,
              children: [
                RgIcon(icon, tone: selected ? RgIconTone.accent : null),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    spacing: 2,
                    children: [
                      Text(
                        title,
                        style: RgTextStyles.cardTitle.copyWith(
                          color: RgColors.textPrimary,
                        ),
                      ),
                      Text(
                        hint,
                        style: RgTextStyles.hint.copyWith(
                          color: RgColors.textSecondary,
                        ),
                      ),
                    ],
                  ),
                ),
                if (keyLabel != null) RgKbd.text(keyLabel!),
              ],
            ),
          ),
        );
      },
    );
  }
}
