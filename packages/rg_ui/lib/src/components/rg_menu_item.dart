import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';

import '../icons/rg_icon.dart';
import '../icons/rg_icon_theme.dart';
import '../icons/rg_icons.dart';
import '../interaction/rg_pressable.dart';
import '../tokens/colors.g.dart';
import '../tokens/spacing.dart';
import '../tokens/text_styles.dart';
import 'rg_key_combo.dart';

/// The semantic kind of a menu item.
enum RgMenuItemKind {
  /// An ordinary action.
  standard,

  /// A destructive action, drawn in the danger color.
  danger,
}

/// One row of an [RgMenu]: an icon, a label and an optional shortcut hint.
///
/// The row is highlighted while hovered, pressed or reached with the arrow
/// keys. It is disabled when [onPressed] is null.
class RgMenuItem extends StatelessWidget {
  /// Creates a menu item.
  const RgMenuItem({
    required this.label,
    required this.onPressed,
    this.icon,
    this.reserveIconSpace = false,
    this.shortcut,
    this.platform,
    this.kind = RgMenuItemKind.standard,
    this.autofocus = false,
    super.key,
  });

  /// Row height.
  static const double height = RgSpacing.row;

  /// Corner radius of the highlight; the design uses 5 px for menu items.
  static const double radius = 5;

  /// The text of the item.
  final String label;

  /// Called when the item is activated; null disables the item.
  final VoidCallback? onPressed;

  /// The icon before the label, if any.
  final RgIcons? icon;

  /// Keeps the width of an icon in front of the label when [icon] is null, so
  /// labels of items with and without icons line up.
  final bool reserveIconSpace;

  /// The shortcut shown after the label as tertiary text, written for
  /// [platform] (`⌘K` on macOS, `Ctrl+K` elsewhere). Hidden when null.
  final RgKeyCombo? shortcut;

  /// The platform whose key names are used; the running platform when null.
  final TargetPlatform? platform;

  /// Whether the item is a standard or a destructive action.
  final RgMenuItemKind kind;

  /// Whether the item takes keyboard focus when the menu opens.
  final bool autofocus;

  @override
  Widget build(BuildContext context) {
    return RgPressable(
      onPressed: onPressed,
      autofocus: autofocus,
      builder: (context, interaction) {
        final highlighted =
            interaction.hovered ||
            interaction.pressed ||
            interaction.focusVisible;
        final danger = kind == RgMenuItemKind.danger;
        final Color textColor;
        final RgIconTone tone;
        if (!interaction.enabled) {
          textColor = RgColors.textDisabled;
          tone = RgIconTone.disabled;
        } else if (danger) {
          textColor = RgColors.statusDanger;
          tone = RgIconTone.danger;
        } else {
          textColor = RgColors.textPrimary;
          tone = highlighted ? RgIconTone.primary : RgIconTone.secondary;
        }
        return Container(
          height: height,
          padding: const EdgeInsets.symmetric(horizontal: RgSpacing.x2),
          decoration: BoxDecoration(
            color: highlighted ? RgColors.bgPressed : null,
            borderRadius: const BorderRadius.all(Radius.circular(radius)),
          ),
          child: RgIconTheme(
            tone: tone,
            child: Row(
              spacing: RgSpacing.x2,
              children: [
                if (icon != null)
                  RgIcon(icon!)
                else if (reserveIconSpace)
                  const SizedBox(width: 16),
                Expanded(
                  child: Text(
                    label,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: RgTextStyles.body.copyWith(color: textColor),
                  ),
                ),
                if (shortcut != null)
                  Text(
                    shortcut!.text(platform ?? defaultTargetPlatform),
                    style: RgTextStyles.caption.copyWith(
                      color: interaction.enabled
                          ? RgColors.textTertiary
                          : RgColors.textDisabled,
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
