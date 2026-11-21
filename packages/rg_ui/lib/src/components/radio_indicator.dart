import 'package:flutter/widgets.dart';

import '../interaction/rg_interaction.dart';
import '../tokens/colors.g.dart';

/// The round mark of a radio: a ring that thickens to a 4 px accent ring when
/// selected. Shared by `RgRadio` and `RgRadioCard`, which differ in size,
/// border width and fill in the design.
///
/// Not exported.
class RadioIndicator extends StatelessWidget {
  /// Draws an indicator of [size].
  const RadioIndicator({
    required this.selected,
    required this.interaction,
    required this.size,
    required this.borderWidth,
    this.fill,
    super.key,
  });

  /// Width of the ring of a selected indicator.
  static const double selectedRingWidth = 4;

  /// Whether the radio is selected.
  final bool selected;

  /// The interaction state of the radio.
  final RgInteraction interaction;

  /// Diameter.
  final double size;

  /// Width of the ring of an unselected indicator.
  final double borderWidth;

  /// The fill inside the ring, if any.
  final Color? fill;

  @override
  Widget build(BuildContext context) {
    final enabled = interaction.enabled;
    final Color ring;
    if (selected) {
      ring = enabled ? RgColors.accentDefault : RgColors.borderStrong;
    } else if (!enabled) {
      ring = RgColors.borderSubtle;
    } else if (interaction.hovered || interaction.pressed) {
      ring = RgColors.textTertiary;
    } else {
      ring = RgColors.borderStrong;
    }
    return Container(
      width: size,
      height: size,
      decoration: BoxDecoration(
        shape: BoxShape.circle,
        color: fill,
        border: Border.all(
          color: ring,
          width: selected ? selectedRingWidth : borderWidth,
        ),
      ),
    );
  }
}
