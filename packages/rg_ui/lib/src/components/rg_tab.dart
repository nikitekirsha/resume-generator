import 'package:flutter/widgets.dart';

import '../interaction/rg_focus_ring.dart';
import '../interaction/rg_pressable.dart';
import '../tokens/colors.g.dart';
import '../tokens/radii.dart';
import '../tokens/text_styles.dart';

/// One tab of an `RgTabBar`: a label that is underlined while [selected].
class RgTab extends StatelessWidget {
  /// Creates a tab.
  const RgTab({
    required this.label,
    required this.selected,
    required this.onPressed,
    this.focusNode,
    super.key,
  });

  /// Tab height.
  static const double height = 32;

  /// Horizontal padding around the label.
  static const double horizontalPadding = 10;

  /// Thickness of the underline of the selected tab.
  static const double underlineWidth = 2;

  /// The tab text.
  final String label;

  /// Whether this is the current tab.
  final bool selected;

  /// Called when the tab is activated.
  final VoidCallback? onPressed;

  /// The focus node of the tab.
  final FocusNode? focusNode;

  @override
  Widget build(BuildContext context) {
    return RgPressable(
      onPressed: onPressed,
      focusNode: focusNode,
      selected: selected,
      mouseCursor: SystemMouseCursors.click,
      builder: (context, interaction) {
        final Color color;
        if (!interaction.enabled) {
          color = RgColors.textDisabled;
        } else if (selected) {
          color = RgColors.textPrimary;
        } else if (interaction.hovered || interaction.pressed) {
          color = RgColors.textSecondary;
        } else {
          color = RgColors.textTertiary;
        }
        return RgFocusRing(
          visible: interaction.focusVisible,
          radius: RgRadii.chipValue,
          child: Container(
            height: height,
            padding: const EdgeInsets.symmetric(horizontal: horizontalPadding),
            alignment: Alignment.center,
            decoration: selected
                ? const BoxDecoration(
                    border: Border(
                      bottom: BorderSide(
                        color: RgColors.accentDefault,
                        width: underlineWidth,
                      ),
                    ),
                  )
                : null,
            child: Text(
              label,
              maxLines: 1,
              style: (selected ? RgTextStyles.bodyStrong : RgTextStyles.body)
                  .copyWith(color: color),
            ),
          ),
        );
      },
    );
  }
}
