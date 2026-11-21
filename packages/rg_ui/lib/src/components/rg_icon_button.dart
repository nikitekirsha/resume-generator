import 'package:flutter/widgets.dart';

import '../icons/rg_icon.dart';
import '../icons/rg_icon_theme.dart';
import '../icons/rg_icons.dart';
import '../interaction/rg_focus_ring.dart';
import '../interaction/rg_pressable.dart';
import '../tokens/colors.g.dart';
import '../tokens/radii.dart';
import '../tokens/spacing.dart';

/// A square button that shows only an icon.
///
/// Icon-only controls must be named, so [label] is required: it is the
/// semantic label now and the tooltip text once tooltips are attached. The
/// button is disabled when [onPressed] is null. [selected] marks a toggled-on
/// state such as an open panel.
class RgIconButton extends StatelessWidget {
  /// Creates an icon button showing [icon].
  const RgIconButton({
    required this.icon,
    required this.label,
    required this.onPressed,
    this.selected = false,
    super.key,
  });

  /// The icon to show.
  final RgIcons icon;

  /// Names the action, for assistive technology and the tooltip.
  final String label;

  /// Called when the button is activated; null disables the button.
  final VoidCallback? onPressed;

  /// Whether the button is shown as selected.
  final bool selected;

  @override
  Widget build(BuildContext context) {
    return RgPressable(
      onPressed: onPressed,
      semanticLabel: label,
      selected: selected,
      mouseCursor: SystemMouseCursors.click,
      builder: (context, interaction) {
        final Color? fill;
        final RgIconTone tone;
        if (!interaction.enabled) {
          fill = null;
          tone = RgIconTone.disabled;
        } else if (interaction.pressed) {
          fill = RgColors.bgPressed;
          tone = selected ? RgIconTone.accent : RgIconTone.primary;
        } else if (selected) {
          fill = RgColors.bgSelected;
          tone = RgIconTone.accent;
        } else if (interaction.hovered) {
          fill = RgColors.bgHover;
          tone = RgIconTone.primary;
        } else {
          fill = null;
          tone = RgIconTone.secondary;
        }
        return RgFocusRing(
          visible: interaction.focusVisible,
          radius: RgRadii.controlValue,
          child: Container(
            width: RgSpacing.control,
            height: RgSpacing.control,
            alignment: Alignment.center,
            decoration: BoxDecoration(
              color: fill,
              borderRadius: RgRadii.control,
            ),
            child: RgIconTheme(tone: tone, child: RgIcon(icon)),
          ),
        );
      },
    );
  }
}
