import 'package:flutter/widgets.dart';
import 'package:rg_ui/rg_ui.dart';

/// The two small arrows beside a group's title that page through its entries. An arrow that
/// cannot go further is disabled.
class FillFormStepper extends StatelessWidget {
  /// Arrows that call [onPrevious] and [onNext]; `null` disables one.
  const FillFormStepper({
    required this.onPrevious,
    required this.onNext,
    required this.previousLabel,
    required this.nextLabel,
    super.key,
  });

  /// Side of one arrow button, from the design.
  static const double buttonSize = 22;

  /// Goes to the previous entry; `null` at the first.
  final VoidCallback? onPrevious;

  /// Goes to the next entry; `null` at the last.
  final VoidCallback? onNext;

  /// What the previous arrow is called for assistive technology.
  final String previousLabel;

  /// What the next arrow is called for assistive technology.
  final String nextLabel;

  @override
  Widget build(BuildContext context) {
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        _Arrow(icon: RgIcons.back, label: previousLabel, onPressed: onPrevious),
        _Arrow(icon: RgIcons.chevronRight, label: nextLabel, onPressed: onNext),
      ],
    );
  }
}

class _Arrow extends StatelessWidget {
  const _Arrow({
    required this.icon,
    required this.label,
    required this.onPressed,
  });

  final RgIcons icon;
  final String label;
  final VoidCallback? onPressed;

  @override
  Widget build(BuildContext context) {
    return RgPressable(
      onPressed: onPressed,
      semanticLabel: label,
      mouseCursor: SystemMouseCursors.click,
      builder: (context, interaction) {
        final tone = !interaction.enabled
            ? RgIconTone.disabled
            : interaction.hovered || interaction.pressed
            ? RgIconTone.primary
            : RgIconTone.secondary;
        return RgFocusRing(
          visible: interaction.focusVisible,
          radius: RgRadii.controlValue,
          child: Container(
            width: FillFormStepper.buttonSize,
            height: FillFormStepper.buttonSize,
            alignment: Alignment.center,
            decoration: BoxDecoration(
              color: interaction.enabled && interaction.hovered
                  ? RgColors.bgHover
                  : null,
              borderRadius: RgRadii.control,
            ),
            child: RgIcon(icon, tone: tone),
          ),
        );
      },
    );
  }
}
