import 'package:flutter/widgets.dart';

import '../interaction/rg_focus_ring.dart';
import '../interaction/rg_roving_group.dart';
import '../tokens/colors.g.dart';
import '../tokens/radii.dart';
import '../tokens/spacing.dart';
import '../tokens/text_styles.dart';
import 'radio_indicator.dart';

/// A radio presented as a card with a bold [title] and a [hint], for the
/// choices of a dialog ("Like Senior", "Everything", "A blank page"). It
/// belongs to the closest [RgRadioGroup].
///
/// The selected card has a `bg/selected` fill and a 1.5 px `border/focus`
/// outline; the others have a 1 px `border/subtle` outline.
class RgRadioCard<T> extends StatelessWidget {
  /// Creates a card for [value].
  const RgRadioCard({
    required this.value,
    required this.title,
    this.hint,
    this.enabled = true,
    super.key,
  });

  /// Diameter of the mark.
  static const double indicatorSize = 14;

  /// Border width of the mark.
  static const double indicatorBorderWidth = 1.5;

  /// Border width of the selected card.
  static const double selectedBorderWidth = 1.5;

  static const EdgeInsets _padding = EdgeInsets.symmetric(
    vertical: 10,
    horizontal: RgSpacing.x3,
  );

  /// The value the group takes when this card is picked.
  final T value;

  /// The name of the choice.
  final String title;

  /// A sentence under the title.
  final String? hint;

  /// Whether the card can be picked.
  final bool enabled;

  @override
  Widget build(BuildContext context) {
    return RgRovingItem<T>(
      value: value,
      enabled: enabled,
      asRadio: true,
      builder: (context, interaction, selected) {
        final disabled = !interaction.enabled;
        final Color border;
        if (selected && !disabled) {
          border = RgColors.borderFocus;
        } else if (interaction.hovered && !disabled) {
          border = RgColors.borderDefault;
        } else {
          border = RgColors.borderSubtle;
        }
        return RgFocusRing(
          visible: interaction.focusVisible,
          radius: RgRadii.popoverValue,
          child: Container(
            padding: _padding,
            decoration: BoxDecoration(
              color: selected && !disabled ? RgColors.bgSelected : null,
              borderRadius: RgRadii.popover,
              border: Border.all(
                color: border,
                width: selected && !disabled ? selectedBorderWidth : 1,
              ),
            ),
            child: Row(
              spacing: RgSpacing.x3,
              children: [
                RadioIndicator(
                  selected: selected,
                  interaction: interaction,
                  size: indicatorSize,
                  borderWidth: indicatorBorderWidth,
                ),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    spacing: 1,
                    children: [
                      Text(
                        title,
                        style: RgTextStyles.bodyStrong.copyWith(
                          color: disabled
                              ? RgColors.textDisabled
                              : RgColors.textPrimary,
                        ),
                      ),
                      if (hint != null)
                        Text(
                          hint!,
                          style: RgTextStyles.small.copyWith(
                            color: disabled
                                ? RgColors.textDisabled
                                : RgColors.textSecondary,
                          ),
                        ),
                    ],
                  ),
                ),
              ],
            ),
          ),
        );
      },
    );
  }
}
