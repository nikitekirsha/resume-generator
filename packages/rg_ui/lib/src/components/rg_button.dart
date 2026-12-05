import 'package:flutter/widgets.dart';

import '../icons/rg_icon_theme.dart';
import '../icons/rg_icon.dart';
import '../icons/rg_icons.dart';
import '../interaction/rg_focus_ring.dart';
import '../interaction/rg_interaction.dart';
import '../interaction/rg_pressable.dart';
import '../tokens/colors.g.dart';
import '../tokens/radii.dart';
import '../tokens/spacing.dart';
import '../tokens/text_styles.dart';

/// The visual weight of an [RgButton].
enum RgButtonKind {
  /// The main action of a view, filled with the accent color.
  primary,

  /// A regular action with a raised surface and a border.
  secondary,

  /// A low-emphasis action without a surface until hovered.
  ghost,

  /// A destructive action.
  danger,
}

/// A text button with an optional leading icon.
///
/// The button is [RgSpacing.control] high and as wide as its content unless
/// its parent forces a width. It is disabled when [onPressed] is null.
///
/// Hover and disabled colors come from the button variants. There is no
/// pressed variant, so pressing uses the next step of the same
/// ramp: `accent/pressed` for primary and `bg/pressed` for ghost; secondary
/// and danger already use `bg/pressed` and `status/danger-bg` when hovered, so
/// they keep that look while pressed.
class RgButton extends StatelessWidget {
  /// Creates a button labelled [label].
  const RgButton({
    required this.label,
    required this.onPressed,
    this.kind = RgButtonKind.secondary,
    this.icon,
    this.expand = false,
    super.key,
  });

  /// The text of the button.
  final String label;

  /// Called when the button is activated; null disables the button.
  final VoidCallback? onPressed;

  /// The visual weight of the button.
  final RgButtonKind kind;

  /// An icon shown before the label.
  final RgIcons? icon;

  /// Whether the button fills the width its parent allows instead of fitting its content, as
  /// the full-width actions of the inspector do.
  final bool expand;

  static const double _iconGap = 6;
  static const double _horizontalPadding = 10;

  @override
  Widget build(BuildContext context) {
    return RgPressable(
      onPressed: onPressed,
      mouseCursor: SystemMouseCursors.click,
      builder: (context, interaction) {
        final style = _style(interaction);
        return RgFocusRing(
          visible: interaction.focusVisible,
          radius: RgRadii.controlValue,
          child: Container(
            height: RgSpacing.control,
            width: expand ? double.infinity : null,
            padding: const EdgeInsets.symmetric(horizontal: _horizontalPadding),
            decoration: BoxDecoration(
              color: style.fill,
              borderRadius: RgRadii.control,
              border: style.border == null
                  ? null
                  : Border.all(color: style.border!),
            ),
            child: RgIconTheme(
              tone: style.iconTone,
              child: Row(
                mainAxisSize: MainAxisSize.min,
                mainAxisAlignment: MainAxisAlignment.center,
                spacing: _iconGap,
                children: [
                  if (icon != null) RgIcon(icon!),
                  Flexible(
                    child: Text(
                      label,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: style.text,
                    ),
                  ),
                ],
              ),
            ),
          ),
        );
      },
    );
  }

  _ButtonStyle _style(RgInteraction state) {
    if (!state.enabled) {
      return _ButtonStyle(
        fill: kind == RgButtonKind.primary ? RgColors.bgHover : null,
        border: kind == RgButtonKind.secondary || kind == RgButtonKind.danger
            ? RgColors.borderSubtle
            : null,
        text: _textStyle(RgColors.textDisabled),
        iconTone: RgIconTone.disabled,
      );
    }
    final active = state.hovered || state.pressed;
    return switch (kind) {
      RgButtonKind.primary => _ButtonStyle(
        fill: state.pressed
            ? RgColors.accentPressed
            : active
            ? RgColors.accentHover
            : RgColors.accentDefault,
        text: _textStyle(RgColors.textOnAccent),
        iconTone: RgIconTone.onAccent,
      ),
      RgButtonKind.secondary => _ButtonStyle(
        fill: active ? RgColors.bgPressed : RgColors.bgRaised,
        border: active ? RgColors.borderStrong : RgColors.borderDefault,
        text: _textStyle(RgColors.textPrimary),
        iconTone: RgIconTone.secondary,
      ),
      RgButtonKind.ghost => _ButtonStyle(
        fill: state.pressed
            ? RgColors.bgPressed
            : state.hovered
            ? RgColors.bgHover
            : null,
        text: _textStyle(
          active ? RgColors.textPrimary : RgColors.textSecondary,
        ),
        iconTone: active ? RgIconTone.primary : RgIconTone.secondary,
      ),
      RgButtonKind.danger => _ButtonStyle(
        fill: active ? RgColors.statusDangerBg : RgColors.bgRaised,
        border: active ? RgColors.statusDanger : RgColors.borderDefault,
        text: _textStyle(RgColors.statusDanger),
        iconTone: RgIconTone.danger,
      ),
    };
  }

  TextStyle _textStyle(Color color) =>
      (kind == RgButtonKind.primary
              ? RgTextStyles.bodyStrong
              : RgTextStyles.body)
          .copyWith(color: color);
}

class _ButtonStyle {
  const _ButtonStyle({
    required this.text,
    required this.iconTone,
    this.fill,
    this.border,
  });

  final Color? fill;
  final Color? border;
  final TextStyle text;
  final RgIconTone iconTone;
}
