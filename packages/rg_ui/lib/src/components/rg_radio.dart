import 'package:flutter/widgets.dart';

import '../interaction/rg_focus_ring.dart';
import '../interaction/rg_roving_group.dart';
import '../tokens/colors.g.dart';
import '../tokens/text_styles.dart';
import 'radio_indicator.dart';

/// A radio button with a [title] and an optional [hint], for a choice in a
/// settings card. It belongs to the closest [RgRadioGroup] and is selected
/// when the group's value equals [value].
///
/// The title is regular 13 px and the hint is tertiary 12 px; for a choice
/// that needs more weight use `RgRadioCard`.
class RgRadio<T> extends StatelessWidget {
  /// Creates a radio for [value].
  const RgRadio({
    required this.value,
    required this.title,
    this.hint,
    this.enabled = true,
    super.key,
  });

  /// Diameter of the mark.
  static const double indicatorSize = 16;

  /// Space between the mark and the text.
  static const double gap = 10;

  /// The value the group takes when this radio is picked.
  final T value;

  /// The name of the choice.
  final String title;

  /// A sentence under the title.
  final String? hint;

  /// Whether the radio can be picked.
  final bool enabled;

  @override
  Widget build(BuildContext context) {
    return RgRovingItem<T>(
      value: value,
      enabled: enabled,
      asRadio: true,
      builder: (context, interaction, selected) {
        final disabled = !interaction.enabled;
        return Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: gap,
          children: [
            RgFocusRing(
              visible: interaction.focusVisible,
              radius: indicatorSize / 2,
              child: RadioIndicator(
                selected: selected,
                interaction: interaction,
                size: indicatorSize,
                borderWidth: 1,
                fill: RgColors.bgInput,
              ),
            ),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: 1,
                children: [
                  Text(
                    title,
                    style: RgTextStyles.body.copyWith(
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
                            : RgColors.textTertiary,
                      ),
                    ),
                ],
              ),
            ),
          ],
        );
      },
    );
  }
}
