import 'package:flutter/widgets.dart';

import '../interaction/rg_focus_ring.dart';
import '../interaction/rg_pressable.dart';
import '../tokens/colors.g.dart';

/// An on/off switch.
///
/// Disabled when [onChanged] is null. The design has no disabled variant: a
/// disabled switch uses `bg/hover` for the track and `text/disabled` for the
/// knob. Only the knob moves with a short animation.
class RgSwitch extends StatelessWidget {
  /// Creates a switch showing [value].
  const RgSwitch({required this.value, required this.onChanged, super.key});

  /// Whether the switch is on.
  final bool value;

  /// Called with the new value when the user toggles the switch.
  final ValueChanged<bool>? onChanged;

  static const double _width = 28;
  static const double _height = 16;
  static const double _inset = 2;
  static const double _knob = 12;
  static const Duration _knobDuration = Duration(milliseconds: 100);

  @override
  Widget build(BuildContext context) {
    final callback = onChanged;
    return RgPressable(
      onPressed: callback == null ? null : () => callback(!value),
      toggled: value,
      isButton: false,
      mouseCursor: SystemMouseCursors.click,
      builder: (context, interaction) {
        final enabled = interaction.enabled;
        final track = !enabled
            ? RgColors.bgHover
            : value
            ? RgColors.accentDefault
            : RgColors.borderStrong;
        final knob = !enabled
            ? RgColors.textDisabled
            : value
            ? RgColors.textOnAccent
            : RgColors.textPrimary;
        return RgFocusRing(
          visible: interaction.focusVisible,
          radius: _height / 2,
          child: Container(
            width: _width,
            height: _height,
            padding: const EdgeInsets.all(_inset),
            decoration: BoxDecoration(
              color: track,
              borderRadius: BorderRadius.circular(_height / 2),
            ),
            child: AnimatedAlign(
              duration: _knobDuration,
              alignment: value ? Alignment.centerRight : Alignment.centerLeft,
              child: Container(
                width: _knob,
                height: _knob,
                decoration: BoxDecoration(color: knob, shape: BoxShape.circle),
              ),
            ),
          ),
        );
      },
    );
  }
}
