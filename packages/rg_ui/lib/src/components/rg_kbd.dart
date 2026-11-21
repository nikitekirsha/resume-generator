import 'package:flutter/widgets.dart';

import '../icons/rg_icon.dart';
import '../icons/rg_icons.dart';
import '../tokens/colors.g.dart';
import '../tokens/radii.dart';
import '../tokens/spacing.dart';
import '../tokens/text_styles.dart';
import 'rg_key_combo.dart';

/// One keyboard key chip showing [text] or a key [icon].
class RgKbd extends StatelessWidget {
  /// A chip with a text label such as `K` or `Ctrl`.
  const RgKbd.text(String this.text, {super.key}) : icon = null;

  /// A chip with a key icon such as [RgIcons.keyCommand].
  const RgKbd.icon(RgIcons this.icon, {super.key}) : text = null;

  /// Chip height.
  static const double height = 18;

  /// Chip minimum width.
  static const double minWidth = 18;

  /// The label, or null for an icon chip.
  final String? text;

  /// The icon, or null for a text chip.
  final RgIcons? icon;

  @override
  Widget build(BuildContext context) {
    return Semantics(
      label: (text != null ? RgKeyFace.text(text!) : RgKeyFace.icon(icon!))
          .description,
      excludeSemantics: true,
      child: Container(
        height: height,
        constraints: const BoxConstraints(minWidth: minWidth),
        padding: const EdgeInsets.symmetric(horizontal: RgSpacing.x1),
        decoration: BoxDecoration(
          color: RgColors.bgRaised,
          border: Border.all(color: RgColors.borderDefault),
          borderRadius: RgRadii.chip,
        ),
        child: Center(
          widthFactor: 1,
          child: text != null
              ? Text(
                  text!,
                  style: RgTextStyles.caption.copyWith(
                    color: RgColors.textSecondary,
                  ),
                  maxLines: 1,
                  softWrap: false,
                )
              : RgIcon(icon!, tone: RgIconTone.secondary),
        ),
      ),
    );
  }
}
