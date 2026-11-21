import 'package:flutter/widgets.dart';

import '../icons/rg_icon.dart';
import '../icons/rg_icon_theme.dart';
import '../icons/rg_icons.dart';
import '../interaction/rg_focus_ring.dart';
import '../interaction/rg_pressable.dart';
import '../tokens/colors.g.dart';
import '../tokens/radii.dart';

/// A two-state checkbox.
///
/// Disabled when [onChanged] is null. The design has no disabled variant:
/// a disabled checkbox uses `border/subtle` for the box and, when checked,
/// the `bg/hover` fill with a disabled-tone check mark, like a disabled
/// primary button.
class RgCheckbox extends StatelessWidget {
  /// Creates a checkbox showing [value].
  const RgCheckbox({required this.value, required this.onChanged, super.key});

  /// Whether the box is checked.
  final bool value;

  /// Called with the new value when the user toggles the box.
  final ValueChanged<bool>? onChanged;

  static const double _size = 16;

  @override
  Widget build(BuildContext context) {
    final callback = onChanged;
    return RgPressable(
      onPressed: callback == null ? null : () => callback(!value),
      checked: value,
      isButton: false,
      mouseCursor: SystemMouseCursors.click,
      builder: (context, interaction) {
        final enabled = interaction.enabled;
        final Color fill;
        final Color? border;
        if (value) {
          fill = enabled ? RgColors.accentDefault : RgColors.bgHover;
          border = null;
        } else {
          fill = RgColors.bgInput;
          border = enabled ? RgColors.borderStrong : RgColors.borderSubtle;
        }
        return RgFocusRing(
          visible: interaction.focusVisible,
          radius: RgRadii.chipValue,
          child: Container(
            width: _size,
            height: _size,
            decoration: BoxDecoration(
              color: fill,
              borderRadius: RgRadii.chip,
              border: border == null ? null : Border.all(color: border),
            ),
            child: value
                ? RgIconTheme(
                    tone: enabled ? RgIconTone.onAccent : RgIconTone.disabled,
                    child: const RgIcon(RgIcons.check),
                  )
                : null,
          ),
        );
      },
    );
  }
}
