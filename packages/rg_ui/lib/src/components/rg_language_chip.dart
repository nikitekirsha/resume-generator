import 'package:flutter/widgets.dart';

import '../icons/rg_icon.dart';
import '../icons/rg_icon_theme.dart';
import '../icons/rg_icons.dart';
import '../interaction/rg_focus_ring.dart';
import '../interaction/rg_pressable.dart';
import '../tokens/colors.g.dart';
import '../tokens/radii.dart';
import '../tokens/spacing.dart';
import '../tokens/text_styles.dart';

/// A chip showing a language code with a chevron, which opens a language
/// choice.
///
/// The design has a single state. Hover and pressed add the `bg/hover` and
/// `bg/pressed` fills with a primary-tone code; disabled (null [onPressed])
/// uses `border/subtle` and disabled tones.
class RgLanguageChip extends StatelessWidget {
  /// Creates a chip for the language [code], such as "EN".
  const RgLanguageChip({
    required this.code,
    required this.onPressed,
    super.key,
  });

  /// The language code shown in the chip.
  final String code;

  /// Called when the chip is activated; null disables the chip.
  final VoidCallback? onPressed;

  static const double _gap = 4;
  static const double _leadingPadding = 8;
  static const double _trailingPadding = 6;

  @override
  Widget build(BuildContext context) {
    return RgPressable(
      onPressed: onPressed,
      mouseCursor: SystemMouseCursors.click,
      builder: (context, interaction) {
        final active = interaction.hovered || interaction.pressed;
        final Color text;
        final RgIconTone tone;
        if (!interaction.enabled) {
          text = RgColors.textDisabled;
          tone = RgIconTone.disabled;
        } else if (active) {
          text = RgColors.textPrimary;
          tone = RgIconTone.secondary;
        } else {
          text = RgColors.textSecondary;
          tone = RgIconTone.tertiary;
        }
        return RgFocusRing(
          visible: interaction.focusVisible,
          radius: RgRadii.controlValue,
          child: Container(
            height: RgSpacing.controlSmall,
            padding: const EdgeInsets.only(
              left: _leadingPadding,
              right: _trailingPadding,
            ),
            decoration: BoxDecoration(
              color: interaction.pressed
                  ? RgColors.bgPressed
                  : interaction.hovered
                  ? RgColors.bgHover
                  : null,
              borderRadius: RgRadii.control,
              border: Border.all(
                color: interaction.enabled
                    ? RgColors.borderDefault
                    : RgColors.borderSubtle,
              ),
            ),
            child: RgIconTheme(
              tone: tone,
              child: Row(
                mainAxisSize: MainAxisSize.min,
                mainAxisAlignment: MainAxisAlignment.center,
                spacing: _gap,
                children: [
                  Text(
                    code,
                    maxLines: 1,
                    style: RgTextStyles.codeStrong.copyWith(color: text),
                  ),
                  const RgIcon(RgIcons.miniChevronDown),
                ],
              ),
            ),
          ),
        );
      },
    );
  }
}
